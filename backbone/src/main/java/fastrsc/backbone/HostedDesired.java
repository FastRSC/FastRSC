package fastrsc.backbone;

import fastrsc.backbone.store.SessionTokenRows;
import fastrsc.server.login.SessionTokens;
import fastrsc.server.net.EngineFrames;
import fastrsc.server.net.EngineLinks;
import java.security.SecureRandom;
import java.sql.Connection;
import java.sql.PreparedStatement;
import java.sql.ResultSet;
import java.sql.SQLException;
import java.sql.Statement;
import java.util.ArrayList;
import java.util.HashMap;
import java.util.HexFormat;
import java.util.List;
import java.util.Map;
import java.util.Set;
import java.util.concurrent.ArrayBlockingQueue;
import java.util.concurrent.BlockingQueue;
import java.util.function.Consumer;
import org.postgresql.PGConnection;

/**
 * The hosted bots a realm's JVM runs (docs/hosted-engine.md §12.3): the {@code hosted_bots} rows of its realm wanted
 * running on the worlds it serves, read at its start, at each ring of the doorbell ({@code fastrsc_hosted_bots},
 * V37__hosted_bots.sql) and every {@link #SWEEP_MS}, and handed to the engine's hub ({@link EngineLinks#want}), which
 * tells its engine what changed. Each bot gets a hosted token of its character's, minted here for each generation and
 * again every {@link #ROTATE_MS}, held in memory alone: a JVM started again mints them afresh. What became of each bot
 * ({@link EngineLinks.Status}) is written back to its row, of the generation it ran, with why in its owner's words
 * ({@link EngineLinks.Status#reason()}); a bot wanted on a world no engine's link serves is {@code starting} for {@link
 * #ENGINE_UNAVAILABLE}. A bot held back waits, wanted running still; one the game logged out idle waits out a back-off its
 * row keeps, which the read passes over until it ends (docs/hosted-engine.md §12.5). One its owner, its script or the
 * game ended (its stop, its logout, a fault, a ban, a kick) is wanted running no more. A lost connection is listened on
 * again. A bot whose program is of another bot API than this build's engine runs ({@code HostedBots.API})
 * is not run: the website compiles it again, migrated, as a deploy raises the API (docs/hosted-engine.md §12.4).
 * A deliberate deviation (design §2, D-hosted-engine).
 */
public final class HostedDesired implements AutoCloseable {

    static final String CHANNEL = "fastrsc_hosted_bots";
    /** How often the rows are read with no ring. */
    static final long SWEEP_MS = 10_000;
    /** How long a bot's token opens its character unused, and past each use. */
    static final long TOKEN_MS = 24 * 3600_000L;
    /** How old a bot's token gets before the next read mints it another. */
    static final long ROTATE_MS = 12 * 3600_000L;
    /** The statuses waiting to be written; past it one is dropped, and logged. */
    static final int STATUSES = 16_384;

    private static final SecureRandom RANDOM = new SecureRandom();

    /** A bot as last handed to the hub: its generation and its token, and when the token was minted. */
    private record Known(long generation, String token, long mintedMs) {}

    private final Database db;
    private final short realm;
    private final EngineLinks links;
    private final Consumer<String> log;
    private final Map<Long, Known> known = new HashMap<>();
    /** Each program's IR, by its SHA-256 in hex, of the bots last read. */
    private final Map<String, String> programs = new HashMap<>();
    /**
     * The generation of each bot as handed to the hub, which its statuses are written for, and when it was last wanted
     * (epoch ms, 0 while it is): one wanted no more is kept {@link #GONE_MS} for the statuses of its leaving.
     */
    private final Map<Long, long[]> generations = new java.util.concurrent.ConcurrentHashMap<>();

    static final long GONE_MS = 10 * 60_000L;
    /** The CLOSED code of a logout, the bot's own or its stop's ({@code EngineFrames.closedCode}). */
    private static final int CLOSED_LOGOUT = 1;
    /** The CLOSED code of the game's idle logout. */
    private static final int CLOSED_IDLE = 2;
    /** A world's {@code idle_timer} where its hub does not say: the conf's default. */
    static final long IDLE_MS = 300_000;
    /** The longest back-off of a bot logged out idle. */
    static final long IDLE_MOST_MS = 4 * 3600_000L;

    /**
     * The back-off after a bot's {@code n}th idle logout in a row, from 1, on a world whose {@code idle_timer} is
     * {@code idleMs}: the idle period, twice as long with each, to {@link #IDLE_MOST_MS}.
     */
    static long idleWaitMs(long idleMs, int n) {
        int shift = Math.clamp(n - 1, 0, 30);
        return Math.min(Math.clamp(idleMs, 0, Integer.MAX_VALUE) << shift, IDLE_MOST_MS);
    }

    /** A wait as its owner reads it, to the minute up: {@code 5m}, {@code 1h20m}, {@code 4h}. */
    static String span(long ms) {
        long m = (Math.max(ms, 0) + 59_999) / 60_000;
        long h = m / 60;
        return h == 0 ? m + "m" : m % 60 == 0 ? h + "h" : h + "h" + m % 60 + "m";
    }
    private final BlockingQueue<EngineLinks.Status> statuses = new ArrayBlockingQueue<>(STATUSES);
    private final Thread reader;
    private final Thread writer;
    private volatile boolean closed;

    private HostedDesired(Database db, short realm, EngineLinks links, Consumer<String> log) {
        this.db = db;
        this.realm = realm;
        this.links = links;
        this.log = log;
        this.reader = Thread.ofPlatform().daemon().name("hosted bots " + realm).unstarted(this::read);
        this.writer = Thread.ofVirtual().name("hosted bots " + realm + " states").unstarted(this::write);
    }

    /** The reader of realm {@code realm}'s bots for {@code links}, started. */
    public static HostedDesired start(Database db, short realm, EngineLinks links, Consumer<String> log) {
        HostedDesired d = new HostedDesired(db, realm, links, log);
        links.statuses(d::status);
        d.reader.start();
        d.writer.start();
        return d;
    }

    private void status(EngineLinks.Status s) {
        if (!statuses.offer(s)) {
            log.accept("hosted bots: a status of bot " + s.id() + " dropped: " + STATUSES + " wait to be written");
        }
    }

    private void read() {
        long backoff = 100;
        while (!closed) {
            try (Connection c = db.dedicated("hosted bots")) {
                try (Statement s = c.createStatement()) {
                    s.execute("LISTEN " + CHANNEL);
                }
                PGConnection pg = c.unwrap(PGConnection.class);
                backoff = 100;
                long next = 0;
                boolean rung = true;
                String mine = Short.toString(realm);
                while (!closed) {
                    long now = System.currentTimeMillis();
                    if (rung || now >= next) {
                        sweep(c);
                        next = System.currentTimeMillis() + SWEEP_MS;
                        rung = false;
                    }
                    var got = pg.getNotifications((int) Math.max(1, next - System.currentTimeMillis()));
                    if (got != null) {
                        for (var n : got) {
                            rung |= mine.equals(n.getParameter());
                        }
                    }
                }
            } catch (SQLException | RuntimeException e) {
                if (closed) {
                    return;
                }
                log.accept("hosted bots: listening again after " + e);
                try {
                    Thread.sleep(backoff);
                } catch (InterruptedException ie) {
                    return;
                }
                backoff = Math.min(5_000, backoff * 2);
            }
        }
    }

    /**
     * A row read: the bot's character, its user, the character's name, its world, generation and program's SHA-256, and
     * the user's address its seat logs in from.
     */
    private record Row(long id, long user, String name, int world, long generation, String program, String address) {}

    /** The most characters' names a RUN carries of a user (its {@code u16} count). */
    private static final int MINE_MOST = 0xFFFF;

    /** By user of {@code rows}, the hashes of the names of its characters, ascending: what a bot's {@code myUser} reads. */
    private static Map<Long, long[]> characters(Connection c, List<Row> rows) throws SQLException {
        Map<Long, long[]> out = new HashMap<>();
        Long[] users = rows.stream().map(Row::user).distinct().toArray(Long[]::new);
        if (users.length == 0) {
            return out;
        }
        Map<Long, List<Long>> each = new HashMap<>();
        try (PreparedStatement p = c.prepareStatement("SELECT user_id, username_hash FROM accounts WHERE user_id = ANY(?)"
                + " ORDER BY user_id, username_hash")) {
            p.setArray(1, c.createArrayOf("bigint", users));
            try (ResultSet r = p.executeQuery()) {
                while (r.next()) {
                    List<Long> l = each.computeIfAbsent(r.getLong(1), k -> new ArrayList<>());
                    if (l.size() < MINE_MOST) {
                        l.add(r.getLong(2));
                    }
                }
            }
        }
        each.forEach((u, l) -> out.put(u, l.stream().mapToLong(Long::longValue).toArray()));
        return out;
    }

    /** The realm's bots wanted running read, the new tokens minted, and each world served told its bots. */
    void sweep(Connection c) throws SQLException {
        Set<Integer> served = Set.copyOf(links.worldNumbers());
        List<Row> rows = new ArrayList<>();
        try (PreparedStatement p = c.prepareStatement("SELECT h.character_id, h.user_id, a.username, h.world, h.generation, h.ir_sha256,"
                + " h.address FROM hosted_bots h JOIN characters ch ON ch.id = h.character_id JOIN accounts a ON a.id = ch.account_id"
                + " WHERE h.realm = ? AND h.desired = 'running' AND h.api = ? AND (h.idle_until IS NULL OR h.idle_until <= now()"
                + " OR h.idle_generation <> h.generation) ORDER BY h.character_id")) {
            p.setShort(1, realm);
            p.setInt(2, fastrsc.backbone.admin.HostedBots.API);
            try (ResultSet r = p.executeQuery()) {
                while (r.next()) {
                    if (served.contains(r.getInt(4))) {
                        rows.add(new Row(r.getLong(1), r.getLong(2), r.getString(3), r.getInt(4), r.getLong(5),
                                HexFormat.of().formatHex(r.getBytes(6)), r.getString(7)));
                    }
                }
            }
        }
        Set<String> wanted = new java.util.HashSet<>();
        for (Row row : rows) {
            wanted.add(row.program());
            if (!programs.containsKey(row.program())) {
                try (PreparedStatement p = c.prepareStatement("SELECT ir FROM hosted_bots WHERE character_id = ? AND ir_sha256 = ?")) {
                    p.setLong(1, row.id());
                    p.setBytes(2, HexFormat.of().parseHex(row.program()));
                    try (ResultSet r = p.executeQuery()) {
                        if (r.next()) {
                            programs.put(row.program(), r.getString(1));
                        }
                    }
                }
            }
        }
        programs.keySet().retainAll(wanted);
        long now = System.currentTimeMillis();
        Map<Long, Known> fresh = new HashMap<>();
        for (Row row : rows) {
            Known k = known.get(row.id());
            if (k == null || k.generation() != row.generation() || now - k.mintedMs() >= ROTATE_MS) {
                String token = SessionTokens.mint(RANDOM);
                if (!SessionTokenRows.keepHosted(c, row.name(), realm, token, TOKEN_MS, TOKEN_MS)) {
                    continue;
                }
                k = new Known(row.generation(), token, now);
            }
            fresh.put(row.id(), k);
        }
        known.clear();
        known.putAll(fresh);
        Map<Long, long[]> mine = characters(c, rows);
        Map<Integer, List<EngineLinks.Wanted>> each = new HashMap<>();
        for (int w : served) {
            each.put(w, new ArrayList<>());
        }
        for (Row row : rows) {
            Known k = known.get(row.id());
            String ir = programs.get(row.program());
            if (k == null || ir == null) {
                continue;
            }
            each.get(row.world()).add(new EngineLinks.Wanted(row.id(), "u" + row.user(), row.name(), k.token(), row.program(), ir,
                    mine.getOrDefault(row.user(), new long[0]), row.address()));
            generations.put(row.id(), new long[] {row.generation(), 0});
        }
        for (var it = generations.entrySet().iterator(); it.hasNext(); ) {
            var e = it.next();
            long[] g = e.getValue();
            if (!known.containsKey(e.getKey()) && g[1] == 0) {
                e.setValue(new long[] {g[0], now});
            } else if (g[1] != 0 && now - g[1] > GONE_MS) {
                it.remove();
            }
        }
        for (Map.Entry<Integer, List<EngineLinks.Wanted>> e : each.entrySet()) {
            links.want(e.getKey(), e.getValue());
        }
        unserved(c, served);
    }

    /** Why a bot wanted running is not: no engine's link serves its world. */
    static final String ENGINE_UNAVAILABLE = "Engine unavailable";

    /**
     * The bots wanted running on the worlds of {@code served} that no engine's link serves, their rows {@code starting}
     * for {@link #ENGINE_UNAVAILABLE}: their seats wait for an engine, as their owners read. An engine's STATUS says what
     * became of each once one serves it.
     */
    private void unserved(Connection c, Set<Integer> served) throws SQLException {
        List<Integer> none = new ArrayList<>();
        for (int w : served) {
            if (!links.served(w)) {
                none.add(w);
            }
        }
        if (none.isEmpty()) {
            return;
        }
        try (PreparedStatement p = c.prepareStatement("UPDATE hosted_bots SET state = 'starting', reason = ?, state_at = now()"
                + " WHERE realm = ? AND desired = 'running' AND world = ANY(?) AND (state <> 'starting' OR reason <> ?)"
                + " AND (idle_until IS NULL OR idle_until <= now() OR idle_generation <> generation)")) {
            p.setString(1, ENGINE_UNAVAILABLE);
            p.setShort(2, realm);
            p.setArray(3, c.createArrayOf("integer", none.toArray()));
            p.setString(4, ENGINE_UNAVAILABLE);
            p.executeUpdate();
        }
    }

    private void write() {
        while (!closed) {
            EngineLinks.Status s;
            try {
                s = statuses.take();
            } catch (InterruptedException e) {
                return;
            }
            long[] g = generations.get(s.id());
            if (g == null) {
                continue;
            }
            long generation = g[0];
            try {
                db.idempotent(c -> {
                    written(c, s, generation, links.idleMs(s.world(), IDLE_MS));
                    return null;
                });
            } catch (RuntimeException e) {
                log.accept("hosted bots: the status of bot " + s.id() + " not written: " + e);
            }
        }
    }

    /**
     * {@code s} written to its bot's row, of generation {@code generation}, on a world whose {@code idle_timer} is
     * {@code idleMs}. One the game logged out idle waits out its back-off ({@link #idleWaitMs}) in its row: its
     * {@code n}th idle logout in a row of its generation, the run broken by a stay in its world of twice {@code idleMs}.
     */
    static void written(Connection c, EngineLinks.Status s, long generation, long idleMs) throws SQLException {
        // A bot held back is wanted running still, starting for why it waits; one its owner stopped meanwhile is
        // stopped (docs/hosted-engine.md §12.5). Any other stop or fault is for good.
        boolean waits = EngineLinks.Status.hold(s.state(), s.end(), s.code(), s.why()) != null;
        String state = s.state() == EngineFrames.STATE_RUNNING ? "running" : waits ? "starting" : switch (s.state()) {
            case EngineFrames.STATE_FAULTED -> "faulted";
            default -> "stopped";
        };
        boolean stays = s.state() == EngineFrames.STATE_RUNNING || waits;
        // A logout its owner asked for, by a stop, is no reason they need told; nor what it waited for as they stopped it.
        boolean asked = s.state() == EngineFrames.STATE_STOPPED && s.end() == EngineFrames.END_CLOSED && s.code() == CLOSED_LOGOUT
                || waits;
        boolean idle = s.state() == EngineFrames.STATE_STOPPED && s.end() == EngineFrames.END_CLOSED && s.code() == CLOSED_IDLE;
        String reason = s.reason();
        int n = 0;
        long wait = 0;
        if (idle) {
            try (PreparedStatement p = c.prepareStatement("SELECT CASE WHEN idle_generation = generation AND online_at > now()"
                    + " - ?::bigint * interval '1 millisecond' THEN idle_logouts ELSE 0 END FROM hosted_bots WHERE character_id = ?"
                    + " AND generation = ?")) {
                p.setLong(1, 2 * Math.clamp(idleMs, 0, Integer.MAX_VALUE));
                p.setLong(2, s.id());
                p.setLong(3, generation);
                try (ResultSet r = p.executeQuery()) {
                    if (!r.next()) {
                        return;
                    }
                    int was = r.getInt(1);
                    n = was == Integer.MAX_VALUE ? was : was + 1;
                }
            }
            wait = idleWaitMs(idleMs, n);
            reason = reason + " (retry in " + span(wait) + ")";
        }
        // The status its script last set stays with a bot stopped, until it runs again.
        String last = s.state() == EngineFrames.STATE_RUNNING ? null : s.notes();
        try (PreparedStatement p = c.prepareStatement("UPDATE hosted_bots SET state = CASE WHEN ? AND desired = 'stopped'"
                + " THEN 'stopped' ELSE ? END, reason = CASE WHEN ? AND desired = 'stopped'"
                + " THEN '' ELSE ? END, state_at = now(), desired = CASE WHEN ? THEN desired ELSE 'stopped' END,"
                + " last_status = ?, online_at = CASE WHEN ? AND state <> 'running' THEN now() ELSE online_at END,"
                + " idle_logouts = CASE WHEN ? THEN ? ELSE idle_logouts END,"
                + " idle_until = CASE WHEN ? THEN now() + ?::bigint * interval '1 millisecond' ELSE idle_until END,"
                + " idle_generation = CASE WHEN ? THEN generation ELSE idle_generation END WHERE character_id = ? AND generation = ?")) {
            p.setBoolean(1, waits);
            p.setString(2, state);
            p.setBoolean(3, asked);
            p.setString(4, reason.length() > 1000 ? reason.substring(0, 1000) : reason);
            p.setBoolean(5, stays);
            p.setString(6, last);
            p.setBoolean(7, s.state() == EngineFrames.STATE_RUNNING);
            p.setBoolean(8, idle);
            p.setInt(9, n);
            p.setBoolean(10, idle);
            p.setLong(11, wait);
            p.setBoolean(12, idle);
            p.setLong(13, s.id());
            p.setLong(14, generation);
            p.executeUpdate();
        }
    }

    @Override
    public void close() {
        closed = true;
        reader.interrupt();
        writer.interrupt();
    }
}
