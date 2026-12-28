package fastrsc.backbone;

import fastrsc.backbone.bus.Endpoint;
import fastrsc.backbone.bus.MemoryBus;
import fastrsc.backbone.bus.PgBus;
import java.sql.Connection;
import java.sql.PreparedStatement;
import java.sql.ResultSet;
import java.sql.SQLException;
import java.time.Duration;
import java.util.ArrayList;
import java.util.List;

/**
 * One deployment (design §8): the database every world shares, and the bus between them. A world registers here at
 * boot and gets its {@link WorldNode}; realms are declared before any world of theirs boots.
 *
 * <p>A world instance is up while its heartbeat is younger than {@link #expiry()}. Once older, any world's heartbeat
 * reaps it: the instance is marked down, its sessions are freed, and every world is told, so its players go offline
 * everywhere. Its characters keep their last save.
 */
public final class Deployment implements AutoCloseable {

    private final Database db;
    private final Endpoint.Bus bus;
    private final Duration expiry;
    private final Duration busRetention;
    private java.util.function.UnaryOperator<Endpoint> endpoints = java.util.function.UnaryOperator.identity();
    /** Each realm's players per host across its worlds in this JVM. */
    private final java.util.Map<String, RealmPlayersPerIp> playersPerIp = new java.util.concurrent.ConcurrentHashMap<>();

    /**
     * @param expiry how stale a world's heartbeat may grow before the world is down
     * @param busRetention how long the bus keeps a message: a world away longer starts over from a snapshot
     */
    public Deployment(Database db, Endpoint.Bus bus, Duration expiry, Duration busRetention) {
        this.db = db;
        this.bus = bus;
        this.expiry = expiry;
        this.busRetention = busRetention;
    }

    public Database db() {
        return db;
    }

    public Endpoint.Bus bus() {
        return bus;
    }

    public Duration expiry() {
        return expiry;
    }

    Duration busRetention() {
        return busRetention;
    }

    /** Every endpoint a world joins from now on as {@code wrap} makes it: a host that records what each world posts. */
    public void wrapEndpoints(java.util.function.UnaryOperator<Endpoint> wrap) {
        this.endpoints = wrap;
    }

    /** The players per host that the worlds of {@code realm} in this JVM count against {@code max_players_per_ip}. */
    RealmPlayersPerIp playersPerIp(String realm) {
        return playersPerIp.computeIfAbsent(realm, RealmPlayersPerIp::new);
    }

    /** Declares the realm {@code name}, if it is not yet. */
    public void defineRealm(String name) {
        db.tx(c -> {
            try (PreparedStatement p = c.prepareStatement("INSERT INTO realms (name) VALUES (?) ON CONFLICT DO NOTHING")) {
                p.setString(1, name);
                p.executeUpdate();
            }
            return null;
        });
    }

    /** A world number already up elsewhere. */
    public static final class WorldRunning extends RuntimeException {
        WorldRunning(int number) {
            super("world " + number + " is up elsewhere: its heartbeat is fresh");
        }
    }

    /**
     * Registers a new boot of world {@code number} in {@code realm}: a new instance, up from now. Refused while the
     * number is up with a fresh heartbeat, unless {@code takeOver}; a previous instance still marked up is reaped first.
     */
    public WorldNode register(int number, String name, String realm, boolean takeOver) {
        List<long[]> reaped = new ArrayList<>();
        short[] realmId = new short[1];
        long instance = db.tx(c -> {
            try (PreparedStatement p = c.prepareStatement("SELECT id FROM realms WHERE name = ?")) {
                p.setString(1, realm);
                try (ResultSet rs = p.executeQuery()) {
                    if (!rs.next()) {
                        throw new IllegalArgumentException("realm " + realm + " is not declared");
                    }
                    realmId[0] = rs.getShort(1);
                }
            }
            reaped.clear();
            try (PreparedStatement p = c.prepareStatement("SELECT instance, up, heartbeat > now() - make_interval(secs => ?)"
                    + " FROM worlds WHERE number = ? FOR UPDATE")) {
                p.setDouble(1, seconds(expiry));
                p.setInt(2, number);
                try (ResultSet rs = p.executeQuery()) {
                    if (rs.next() && rs.getBoolean(2)) {
                        if (rs.getBoolean(3) && !takeOver) {
                            throw new WorldRunning(number);
                        }
                        reaped.add(new long[] {number, rs.getLong(1)});
                    }
                }
            }
            long next;
            try (PreparedStatement p = c.prepareStatement("SELECT nextval('world_instances')"); ResultSet rs = p.executeQuery()) {
                rs.next();
                next = rs.getLong(1);
            }
            for (long[] r : reaped) {
                down(c, (int) r[0], r[1]);
            }
            // staff_edits and staff_auction name this instance: a jar that takes the website's staff edits
            // (StaffOrder.CharacterEdit) and its auction house requests (StaffOrder.AuctionDelete).
            try (PreparedStatement p = c.prepareStatement("INSERT INTO worlds (number, name, realm, instance, up, heartbeat, booted_at,"
                    + " staff_edits, staff_auction) VALUES (?, ?, ?, ?, true, now(), now(), ?, ?) ON CONFLICT (number) DO UPDATE SET"
                    + " name = EXCLUDED.name, realm = EXCLUDED.realm, instance = EXCLUDED.instance, up = true, heartbeat = now(),"
                    + " booted_at = now(), bus_batch = 0, bus_read = NULL, clan_item = 0, link = NULL, staff_edits = EXCLUDED.staff_edits,"
                    + " staff_auction = EXCLUDED.staff_auction")) {
                p.setInt(1, number);
                p.setString(2, name);
                p.setShort(3, realmId[0]);
                p.setLong(4, next);
                p.setLong(5, next);
                p.setLong(6, next);
                p.executeUpdate();
            }
            return next;
        });
        for (long[] r : reaped) {
            downAfterCommit((int) r[0], r[1]);
        }
        return new WorldNode(this, number, name, realm, realmId[0], instance, endpoints.apply(bus.join(number, instance)));
    }

    /**
     * The name of the JVM's WebSocket endpoint serving world {@code number}'s links ({@code worlds.link}), written for its
     * instance alone: a boot of the number since then keeps its own.
     */
    public void link(int number, long instance, String name) {
        db.tx(c -> {
            try (PreparedStatement p = c.prepareStatement("UPDATE worlds SET link = ? WHERE number = ? AND instance = ?")) {
                p.setString(1, name);
                p.setInt(2, number);
                p.setLong(3, instance);
                p.executeUpdate();
            }
            return null;
        });
    }

    /** A key map link tokens are signed with ({@code map_token_keys}, docs/2026-11-24-world-map.md §7.2). */
    public record MapTokenKey(long id, byte[] secret, java.time.Instant created) {}

    /**
     * The key to sign map link tokens with now: the newest, or a new one when the newest is a day old or there is none;
     * keys two days old deleted, which no token still in its lifetime names.
     */
    public MapTokenKey mapTokenKey() {
        return db.tx(c -> {
            try (PreparedStatement p = c.prepareStatement(
                    "DELETE FROM map_token_keys WHERE created < now() - interval '2 days'")) {
                p.executeUpdate();
            }
            try (PreparedStatement p = c.prepareStatement("SELECT id, secret, created FROM map_token_keys"
                    + " WHERE created > now() - interval '1 day' ORDER BY created DESC LIMIT 1");
                    ResultSet rs = p.executeQuery()) {
                if (rs.next()) {
                    return new MapTokenKey(rs.getLong(1), rs.getBytes(2), rs.getTimestamp(3).toInstant());
                }
            }
            byte[] secret = new byte[32];
            new java.security.SecureRandom().nextBytes(secret);
            try (PreparedStatement p = c.prepareStatement(
                    "INSERT INTO map_token_keys (secret) VALUES (?) RETURNING id, created")) {
                p.setBytes(1, secret);
                try (ResultSet rs = p.executeQuery()) {
                    rs.next();
                    return new MapTokenKey(rs.getLong(1), secret, rs.getTimestamp(2).toInstant());
                }
            }
        });
    }

    /** The secret of map token key {@code id}; null for a key there is not. */
    public byte[] mapTokenSecret(long id) {
        return db.tx(c -> {
            try (PreparedStatement p = c.prepareStatement("SELECT secret FROM map_token_keys WHERE id = ?")) {
                p.setLong(1, id);
                try (ResultSet rs = p.executeQuery()) {
                    return rs.next() ? rs.getBytes(1) : null;
                }
            }
        });
    }

    /** Each world's JVM endpoint name, by number: the worlds whose last boot published one ({@link #link}). */
    public java.util.Map<Integer, String> links() {
        return db.tx(c -> {
            java.util.Map<Integer, String> out = new java.util.TreeMap<>();
            try (PreparedStatement p = c.prepareStatement("SELECT number, link FROM worlds WHERE link IS NOT NULL");
                    ResultSet rs = p.executeQuery()) {
                while (rs.next()) {
                    out.put(rs.getInt(1), rs.getString(2));
                }
            }
            return out;
        });
    }

    /**
     * Marks the instance down inside {@code c}'s transaction: its sessions freed, each freed session's character no
     * longer held at the freed epoch (docs/schema.md §2.3), the login history's sessions it left open closed, and, on a
     * bus in this database, the world-down written. Lock order everywhere: worlds, then sessions, then characters, then
     * the bus.
     */
    void down(Connection c, int world, long instance) throws SQLException {
        try (PreparedStatement p = c.prepareStatement("UPDATE worlds SET up = false WHERE number = ? AND instance = ?")) {
            p.setInt(1, world);
            p.setLong(2, instance);
            p.executeUpdate();
        }
        closeHistory(c, world, instance);
        try (PreparedStatement p = c.prepareStatement("WITH f AS (UPDATE game_sessions SET world = NULL, instance = NULL"
                + " WHERE world = ? AND instance = ? RETURNING account_id, realm, epoch)"
                + " UPDATE characters ch SET holder = 0 FROM f WHERE ch.account_id = f.account_id AND ch.realm = f.realm"
                + " AND ch.holder = f.epoch")) {
            p.setInt(1, world);
            p.setLong(2, instance);
            p.executeUpdate();
        }
        if (bus instanceof PgBus) {
            PgBus.worldDown(c, world, instance);
        }
    }

    /**
     * The login history's sessions the instance left open (V6__login_history.sql): its stop's own closes were written
     * before it, so these are a crash's, a kill's or a partition's, closed at the instance's last heartbeat, the database's
     * clock, as {@code server_stop}, {@code logout_estimated}.
     */
    static void closeHistory(Connection c, int world, long instance) throws SQLException {
        try (PreparedStatement p = c.prepareStatement("UPDATE game_session_log SET logout_ms = greatest(login_ms, coalesce((SELECT"
                + " (extract(epoch FROM heartbeat) * 1000)::bigint FROM worlds WHERE number = ? AND instance = ?),"
                + " (extract(epoch FROM now()) * 1000)::bigint)), logout_reason = 'server_stop', logout_estimated = true"
                + " WHERE world = ? AND instance = ? AND logout_ms IS NULL")) {
            p.setInt(1, world);
            p.setLong(2, instance);
            p.setInt(3, world);
            p.setLong(4, instance);
            p.executeUpdate();
        }
    }

    /**
     * The instance reaped as a heartbeat reaps it ({@link WorldNode#reap}), in a transaction of its own, when it is still
     * up with a heartbeat older than the expiry, tested under its row's lock: what a claim of a session the instance
     * holds does first, so that every save the instance makes after it is refused, not only the claimed character's,
     * and no group of its commits one member alone. Whether it was reaped; a fresh instance never is.
     */
    public boolean reapStale(int world, long instance) {
        boolean reaped = db.tx(c -> {
            try (PreparedStatement p = c.prepareStatement("SELECT 1 FROM worlds WHERE number = ? AND instance = ? AND up"
                    + " AND heartbeat < now() - make_interval(secs => ?) FOR UPDATE")) {
                p.setInt(1, world);
                p.setLong(2, instance);
                p.setDouble(3, seconds(expiry));
                try (ResultSet rs = p.executeQuery()) {
                    if (!rs.next()) {
                        return false;
                    }
                }
            }
            down(c, world, instance);
            return true;
        });
        if (reaped) {
            downAfterCommit(world, instance);
        }
        return reaped;
    }

    /** On a bus outside the database, the world-down once the transaction that marked it has committed. */
    void downAfterCommit(int world, long instance) {
        if (bus instanceof MemoryBus m) {
            m.worldDown(world, instance);
        }
    }

    static double seconds(Duration d) {
        return d.toMillis() / 1000.0;
    }

    @Override
    public void close() {
        bus.close();
        db.close();
    }
}
