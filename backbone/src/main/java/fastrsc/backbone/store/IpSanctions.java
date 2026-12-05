package fastrsc.backbone.store;

import fastrsc.backbone.Database;
import fastrsc.backbone.bus.Endpoint;
import fastrsc.backbone.bus.Message;
import fastrsc.backbone.social.Wire;
import fastrsc.server.persist.IpSanctionList;
import fastrsc.server.social.StaffOrder;
import java.io.IOException;
import java.nio.charset.Charset;
import java.nio.file.Files;
import java.nio.file.Path;
import java.sql.Connection;
import java.sql.PreparedStatement;
import java.sql.ResultSet;
import java.sql.SQLException;
import java.util.ArrayList;
import java.util.LinkedHashMap;
import java.util.LinkedHashSet;
import java.util.List;
import java.util.Map;
import java.util.Set;
import java.util.concurrent.CompletableFuture;
import java.util.concurrent.ExecutorService;
import java.util.concurrent.Executors;
import java.util.function.Consumer;

/**
 * The deployment's IP bans and IP mutes: what every world holds ({@code ip_sanctions}), for good or until a time, and
 * the hosts kept for good ({@code ip_sanction_list}), every world's where upstream keeps one world's in its memory and
 * two files (RSCPacketFilter.java:94-140, :198-323), a deliberate deviation (design §2, D-ip-sanctions-shared). A world
 * reads them as it boots and writes them one change at a time, in the order its bans and mutes ask, on a thread of its
 * own. An end is wall time, so every world reads one end for a ban for a while.
 *
 * <p>Every change of a kind (a host's ban or mute, a clear, a reload, a host a data root's file brings) locks the kind's
 * row of {@code ip_sanction_versions} and bumps its version, so the kind's changes are ordered by their commits, and
 * sends its order, with that version, to every world, the one that made it among them, inside its transaction: on
 * Postgres's bus it is on the bus exactly when it commits; on the memory bus, which has no transaction, it is queued
 * under the row's lock, before the commit, so still in the commits' order. A world applies an order only past the last
 * version of its kind it holds; a world that boots holds the version its load read.
 */
public final class IpSanctions implements IpSanctionList, AutoCloseable {

    private static final String BAN_FILE = "ipbans.txt";
    private static final String MUTE_FILE = "ipmutes.txt";

    private final Database db;
    private final Endpoint bus;
    private final int world;
    private final ExecutorService writer = Executors.newSingleThreadExecutor(Thread.ofPlatform().name("ip sanctions").daemon().factory());

    /**
     * @param bus where every change's order goes, to every world
     * @param world the world whose changes these are
     */
    public IpSanctions(Database db, Endpoint bus, int world) {
        this.db = db;
        this.bus = bus;
        this.world = world;
    }

    /** The kind's next version, its row locked until the transaction ends, so the kind's changes commit one at a time. */
    static long bump(Connection c, boolean mute) throws SQLException {
        try (PreparedStatement p = c.prepareStatement("UPDATE ip_sanction_versions SET version = version + 1 WHERE kind = ? RETURNING version")) {
            p.setString(1, kind(mute));
            try (ResultSet rs = p.executeQuery()) {
                rs.next();
                return rs.getLong(1);
            }
        }
    }

    /** The kind's version, its row share locked until the transaction ends, so no change of the kind commits meanwhile. */
    static long version(Connection c, boolean mute) throws SQLException {
        try (PreparedStatement p = c.prepareStatement("SELECT version FROM ip_sanction_versions WHERE kind = ? FOR SHARE")) {
            p.setString(1, kind(mute));
            try (ResultSet rs = p.executeQuery()) {
                rs.next();
                return rs.getLong(1);
            }
        }
    }

    /**
     * {@code o} to every world as {@code c}'s transaction commits, or, on a bus outside the database, into {@code after}
     * for {@link #ordered} to post once the commit is answered.
     */
    private void send(Connection c, List<Message> after, StaffOrder o) throws SQLException {
        Message m = order(o);
        if (!bus.postWithin(c, m)) {
            after.add(m);
        }
    }

    /** {@code o} as the message every world takes. */
    public static Message order(StaffOrder o) {
        return Message.of(Message.ALL_WORLDS, Wire.STAFF, Wire.staff(new Wire.Staff("", o)));
    }

    /**
     * The host held until {@code until} (wall ms, -1 for good, 0 lifted) as a world's {@code ipBanHost} or
     * {@code ipMuteHost} holds it ({@code PacketFilter}), made outside a world: the kind's version bumped, the list kept
     * for good changed under the world's two tests (a ban for good of a host not held, or held with 0, adds it; a lift of a
     * host held with anything but 0 takes it off; RSCPacketFilter.java:198-323) and one more: a ban for good of a host held
     * for a while adds it unless it is listed, so a reload holds it still, where upstream leaves it off the file (:212)
     * and its reload lifts it, a deliberate deviation (design §2, D-sanction-reach). Then the order every world applies,
     * {@code world} its maker's (0 for none), which the caller sends.
     */
    public static StaffOrder.IpSanctioned set(Connection c, boolean mute, String host, long until, int world) throws SQLException {
        long version = bump(c, mute);
        Long held = null;
        try (PreparedStatement p = c.prepareStatement("SELECT coalesce(expires_ms, -1) FROM ip_sanctions WHERE kind = ? AND host = ?")) {
            p.setString(1, kind(mute));
            p.setString(2, host);
            try (ResultSet rs = p.executeQuery()) {
                if (rs.next()) {
                    held = rs.getLong(1);
                }
            }
        }
        StaffOrder.Listed list;
        if (until == -1) {
            boolean added = add(c, mute, host);
            list = held == null || held == 0 || added ? StaffOrder.Listed.ADDED : StaffOrder.Listed.UNTOUCHED;
        } else if (until == 0 && held != null && held != 0) {
            remove(c, mute, host);
            list = StaffOrder.Listed.REMOVED;
        } else {
            list = StaffOrder.Listed.UNTOUCHED;
        }
        hold(c, mute, host, until);
        return new StaffOrder.IpSanctioned(mute, host, until, list, version, world);
    }

    /**
     * The hosts of the kind held at wall time {@code now}, in host order, -1 for good, else the end in wall ms: read only,
     * those ended left for {@link #held(Connection, boolean, long)} to delete.
     */
    public static Map<String, Long> holding(Connection c, boolean mute, long now) throws SQLException {
        try (PreparedStatement p = c.prepareStatement("SELECT host, coalesce(expires_ms, -1) FROM ip_sanctions WHERE kind = ?"
                + " AND (expires_ms IS NULL OR expires_ms >= ?) ORDER BY host")) {
            p.setString(1, kind(mute));
            p.setLong(2, now);
            try (ResultSet rs = p.executeQuery()) {
                Map<String, Long> out = new LinkedHashMap<>();
                while (rs.next()) {
                    out.put(rs.getString(1), rs.getLong(2));
                }
                return out;
            }
        }
    }

    /** A transaction's work that sends orders ({@link #send}). */
    @FunctionalInterface
    private interface Orders<T> {
        T run(Connection c, List<Message> after) throws SQLException;
    }

    /**
     * {@code work} in one transaction ({@link Database#tx}, which may run it again), and the orders it sent on a bus
     * outside the database posted once it has committed: an attempt that failed sends none.
     */
    private <T> T ordered(Orders<T> work) {
        List<Message> after = new ArrayList<>();
        T t = db.tx(c -> {
            after.clear();
            return work.run(c, after);
        });
        after.forEach(bus::post);
        return t;
    }

    private static String kind(boolean mute) {
        return mute ? "mute" : "ban";
    }

    /** The hosts of the kind kept for good, in host order. */
    public static List<String> list(Connection c, boolean mute) throws SQLException {
        try (PreparedStatement p = c.prepareStatement("SELECT host FROM ip_sanction_list WHERE kind = ? ORDER BY host")) {
            p.setString(1, kind(mute));
            try (ResultSet rs = p.executeQuery()) {
                List<String> out = new ArrayList<>();
                while (rs.next()) {
                    out.add(rs.getString(1));
                }
                return out;
            }
        }
    }

    /**
     * The hosts of the kind held at wall time {@code now}, in host order: -1 for good, else the end in wall ms. Those
     * ended before {@code now} are deleted first.
     */
    public static Map<String, Long> held(Connection c, boolean mute, long now) throws SQLException {
        try (PreparedStatement p = c.prepareStatement("DELETE FROM ip_sanctions WHERE kind = ? AND expires_ms < ?")) {
            p.setString(1, kind(mute));
            p.setLong(2, now);
            p.executeUpdate();
        }
        try (PreparedStatement p = c.prepareStatement("SELECT host, coalesce(expires_ms, -1) FROM ip_sanctions WHERE kind = ? ORDER BY host")) {
            p.setString(1, kind(mute));
            try (ResultSet rs = p.executeQuery()) {
                Map<String, Long> out = new LinkedHashMap<>();
                while (rs.next()) {
                    out.put(rs.getString(1), rs.getLong(2));
                }
                return out;
            }
        }
    }

    /** The host kept for good, where it is not; whether it was added. */
    public static boolean add(Connection c, boolean mute, String host) throws SQLException {
        try (PreparedStatement p = c.prepareStatement("INSERT INTO ip_sanction_list (kind, host) VALUES (?, ?) ON CONFLICT DO NOTHING")) {
            p.setString(1, kind(mute));
            p.setString(2, host);
            return p.executeUpdate() == 1;
        }
    }

    /** The host no longer kept for good; whether it was. */
    public static boolean remove(Connection c, boolean mute, String host) throws SQLException {
        try (PreparedStatement p = c.prepareStatement("DELETE FROM ip_sanction_list WHERE kind = ? AND host = ?")) {
            p.setString(1, kind(mute));
            p.setString(2, host);
            return p.executeUpdate() == 1;
        }
    }

    /** The host held for good ({@code until} -1), until the wall time {@code until}, or ({@code until} 0) no longer. */
    public static void hold(Connection c, boolean mute, String host, long until) throws SQLException {
        if (until == 0) {
            try (PreparedStatement p = c.prepareStatement("DELETE FROM ip_sanctions WHERE kind = ? AND host = ?")) {
                p.setString(1, kind(mute));
                p.setString(2, host);
                p.executeUpdate();
            }
            return;
        }
        try (PreparedStatement p = c.prepareStatement("INSERT INTO ip_sanctions (kind, host, expires_ms) VALUES (?, ?, ?)"
                + " ON CONFLICT (kind, host) DO UPDATE SET expires_ms = EXCLUDED.expires_ms")) {
            p.setString(1, kind(mute));
            p.setString(2, host);
            p.setObject(3, until == -1 ? null : until, java.sql.Types.BIGINT);
            p.executeUpdate();
        }
    }

    @Override
    public Held held(boolean mute, long now) {
        return db.tx(c -> {
            long version = version(c, mute);
            return new Held(held(c, mute, now), list(c, mute), version);
        });
    }

    @Override
    public CompletableFuture<Long> stored(boolean mute, String host) {
        return CompletableFuture.supplyAsync(() -> db.snapshot(c -> {
            try (PreparedStatement p = c.prepareStatement("SELECT coalesce(expires_ms, -1) FROM ip_sanctions WHERE kind = ? AND host = ?")) {
                p.setString(1, kind(mute));
                p.setString(2, host);
                try (java.sql.ResultSet rs = p.executeQuery()) {
                    return rs.next() ? rs.getLong(1) : 0L;
                }
            }
        }), writer);
    }

    @Override
    public CompletableFuture<Void> change(StaffOrder.IpSanctioned o) {
        return CompletableFuture.runAsync(() -> ordered((c, after) -> {
            long version = bump(c, o.mute());
            StaffOrder.Listed list = o.list();
            if (o.until() == -1) {
                // Every hold for good listed, whatever the world's copy of the list said, as set() lists it: a deliberate deviation (design §2, D-sanction-reach).
                list = add(c, o.mute(), o.host()) || list == StaffOrder.Listed.ADDED ? StaffOrder.Listed.ADDED : StaffOrder.Listed.UNTOUCHED;
            } else if (list == StaffOrder.Listed.REMOVED) {
                remove(c, o.mute(), o.host());
            } else if (list == StaffOrder.Listed.ADDED) {
                add(c, o.mute(), o.host());
            }
            hold(c, o.mute(), o.host(), o.until());
            send(c, after, new StaffOrder.IpSanctioned(o.mute(), o.host(), o.until(), list, version, world));
            return null;
        }), writer);
    }

    @Override
    public CompletableFuture<Void> cleared(boolean mute) {
        return CompletableFuture.runAsync(() -> ordered((c, after) -> {
            long version = bump(c, mute);
            try (PreparedStatement p = c.prepareStatement("DELETE FROM ip_sanctions WHERE kind = ?")) {
                p.setString(1, kind(mute));
                p.executeUpdate();
            }
            send(c, after, new StaffOrder.IpSanctionsCleared(mute, version));
            return null;
        }), writer);
    }

    @Override
    public CompletableFuture<Void> reloaded(boolean mute) {
        return CompletableFuture.runAsync(() -> ordered((c, after) -> {
            long version = bump(c, mute);
            // The holds for good made the list's; a timed one stays, a deliberate deviation (design §2, D-sanction-reach).
            try (PreparedStatement p = c.prepareStatement("DELETE FROM ip_sanctions WHERE kind = ? AND expires_ms IS NULL")) {
                p.setString(1, kind(mute));
                p.executeUpdate();
            }
            try (PreparedStatement p = c.prepareStatement(
                    "INSERT INTO ip_sanctions (kind, host, expires_ms) SELECT kind, host, NULL FROM ip_sanction_list WHERE kind = ?"
                            + " ON CONFLICT (kind, host) DO UPDATE SET expires_ms = NULL")) {
                p.setString(1, kind(mute));
                p.executeUpdate();
            }
            send(c, after, new StaffOrder.IpSanctionsReloaded(mute, version));
            return null;
        }), writer);
    }

    /**
     * A data root's {@code ipbans.txt} and {@code ipmutes.txt}, an upstream world's or a world on its own's, taken into
     * the store: each line a host for good, trimmed as upstream reads it (RSCPacketFilter.java:107-109), an empty one
     * passed over. Each host of a file is taken once ({@code ip_sanction_imports}): a host a staff command has lifted
     * since, or one the operator takes off the file, stays as the store has it, and a host added to the file is taken at
     * the next boot. A host new to the list is held for good, and every world told as of a change. The files are left as
     * they are, and a world of a deployment makes none. A file that cannot be read is logged and passed over.
     */
    public void importFiles(Path dataRoot, Consumer<String> log) {
        importFile(dataRoot.resolve(BAN_FILE), false, log);
        importFile(dataRoot.resolve(MUTE_FILE), true, log);
    }

    private void importFile(Path file, boolean mute, Consumer<String> log) {
        if (!Files.isRegularFile(file)) {
            return;
        }
        byte[] bytes;
        try {
            bytes = Files.readAllBytes(file);
        } catch (IOException e) {
            log.accept("could not read " + file + ": " + e);
            return;
        }
        Set<String> hosts = new LinkedHashSet<>();
        for (String line : new String(bytes, Charset.defaultCharset()).split("\\R")) {
            if (!line.isBlank()) {
                hosts.add(line.trim());
            }
        }
        if (hosts.isEmpty()) {
            return;
        }
        List<String> fresh = new ArrayList<>();
        List<String> added = ordered((c, after) -> {
            fresh.clear();
            List<String> n = new ArrayList<>();
            try (PreparedStatement p = c.prepareStatement("INSERT INTO ip_sanction_imports (kind, host) VALUES (?, ?) ON CONFLICT DO NOTHING")) {
                for (String host : hosts) {
                    p.setString(1, kind(mute));
                    p.setString(2, host);
                    if (p.executeUpdate() == 1) {
                        fresh.add(host);
                        // Held by its key, as a world holds a line it reads, a deliberate deviation (design §2, D-ipv6-sanction-prefix).
                        String key = fastrsc.server.net.ClientAddresses.sanctionKey(host);
                        String held = key != null ? key : host;
                        if (add(c, mute, held)) {
                            hold(c, mute, held, -1);
                            send(c, after, new StaffOrder.IpSanctioned(mute, held, -1, StaffOrder.Listed.ADDED, bump(c, mute), world));
                            n.add(held);
                        }
                    }
                }
            }
            return n;
        });
        if (!fresh.isEmpty()) {
            log.accept("Took the " + fresh.size() + " IP " + kind(mute) + (fresh.size() == 1 ? "" : "s") + " of " + file.toAbsolutePath()
                    + " not taken before into the deployment's store, " + added.size() + " of them new to it; the file is left as it is");
        }
    }

    /** No more changes are taken; those asked for are made first. */
    @Override
    public void close() {
        writer.close();
    }
}
