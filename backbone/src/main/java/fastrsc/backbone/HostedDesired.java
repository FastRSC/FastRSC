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
import java.util.TreeSet;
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
 * ({@link EngineLinks.Status}) is written back to its row, of the generation it ran: a bot faulted, or stopped by
 * anything but its world's stop, is wanted running no more. A bot its world logged out while its script ran is parked:
 * wanted running no more, and its script kept by the engine, which a start of it (a new generation) logs in again and
 * runs on, until its row changes otherwise (a stop, a new program or world, its removal) or {@link #PARKED_MS} passes.
 * A lost connection is listened on again. A deliberate deviation (design §2, D-hosted-engine).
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
    /** How long the engine keeps a parked bot's script for a start of it. */
    static final long PARKED_MS = 3600_000L;
    /** The bots parked, by their numbers: the generation they were parked in, and when (epoch ms). */
    private final Map<Long, long[]> parked = new java.util.concurrent.ConcurrentHashMap<>();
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
        long[] g = generations.get(s.id());
        if (s.state() == EngineFrames.STATE_PARKED && g != null) {
            parked.put(s.id(), new long[] {g[0], System.currentTimeMillis()});
        } else if (s.state() != EngineFrames.STATE_PARKED) {
            parked.remove(s.id());
        }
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
     * whether it is wanted running.
     */
    private record Row(long id, long user, String name, int world, long generation, String program, boolean running) {}

    /**
     * The realm's bots wanted running read, the new tokens minted, and each world served told its bots, and its bots
     * still parked.
     */
    void sweep(Connection c) throws SQLException {
        Set<Integer> served = Set.copyOf(links.worldNumbers());
        List<Row> all = new ArrayList<>();
        try (PreparedStatement p = c.prepareStatement("SELECT h.character_id, h.user_id, a.username, h.world, h.generation, h.ir_sha256,"
                + " h.desired = 'running' FROM hosted_bots h JOIN characters ch ON ch.id = h.character_id"
                + " JOIN accounts a ON a.id = ch.account_id WHERE h.realm = ? AND (h.desired = 'running' OR h.character_id = ANY(?))"
                + " ORDER BY h.character_id")) {
            p.setShort(1, realm);
            p.setArray(2, c.createArrayOf("bigint", parked.keySet().toArray()));
            try (ResultSet r = p.executeQuery()) {
                while (r.next()) {
                    if (served.contains(r.getInt(4))) {
                        all.add(new Row(r.getLong(1), r.getLong(2), r.getString(3), r.getInt(4), r.getLong(5),
                                HexFormat.of().formatHex(r.getBytes(6)), r.getBoolean(7)));
                    }
                }
            }
        }
        long now = System.currentTimeMillis();
        List<Row> rows = new ArrayList<>();
        Map<Integer, Set<Long>> held = new HashMap<>();
        Set<Long> seen = new java.util.HashSet<>();
        for (Row row : all) {
            seen.add(row.id());
            long[] p = parked.get(row.id());
            // A row started since its bot parked is a new generation; one wanted running of the generation parked has
            // its parking not written yet.
            boolean still = p != null && p[0] == row.generation() && now - p[1] < PARKED_MS;
            if (row.running()) {
                rows.add(row);
            } else if (still) {
                held.computeIfAbsent(row.world(), w -> new TreeSet<>()).add(row.id());
            }
            if (p != null && !still) {
                parked.remove(row.id());
            }
        }
        parked.keySet().retainAll(seen);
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
            each.get(row.world()).add(new EngineLinks.Wanted(row.id(), "u" + row.user(), row.name(), k.token(), row.program(), ir));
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
            links.want(e.getKey(), e.getValue(), held.getOrDefault(e.getKey(), Set.of()));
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
                    written(c, s, generation);
                    return null;
                });
            } catch (RuntimeException e) {
                log.accept("hosted bots: the status of bot " + s.id() + " not written: " + e);
            }
        }
    }

    /** {@code s} written to its bot's row, of generation {@code generation}. */
    static void written(Connection c, EngineLinks.Status s, long generation) throws SQLException {
        String state = switch (s.state()) {
            case EngineFrames.STATE_RUNNING -> "running";
            case EngineFrames.STATE_FAULTED -> "faulted";
            default -> "stopped";
        };
        boolean stays = s.state() == EngineFrames.STATE_RUNNING || s.end() == EngineFrames.END_CLOSED
                && (s.code() == EngineFrames.CLOSED_SERVER_STOP || s.code() == EngineFrames.CLOSED_SERVER_RESTART);
        try (PreparedStatement p = c.prepareStatement("UPDATE hosted_bots SET state = ?, reason = ?, state_at = now(),"
                + " desired = CASE WHEN ? THEN desired ELSE 'stopped' END WHERE character_id = ? AND generation = ?")) {
            p.setString(1, state);
            p.setString(2, s.why().length() > 1000 ? s.why().substring(0, 1000) : s.why());
            p.setBoolean(3, stays);
            p.setLong(4, s.id());
            p.setLong(5, generation);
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
