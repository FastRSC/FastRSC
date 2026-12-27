package fastrsc.backbone.embed;

import fastrsc.backbone.Database;
import fastrsc.backbone.Deployment;
import fastrsc.backbone.DeploymentHost;
import fastrsc.backbone.WorldNode;
import fastrsc.backbone.bus.Endpoint;
import fastrsc.backbone.bus.MemoryBus;
import fastrsc.backbone.bus.PgBus;
import fastrsc.server.GameServer;
import fastrsc.server.embed.Embedded;
import java.io.IOException;
import java.nio.charset.StandardCharsets;
import java.nio.file.Path;
import java.security.MessageDigest;
import java.security.NoSuchAlgorithmException;
import java.sql.Connection;
import java.sql.PreparedStatement;
import java.sql.ResultSet;
import java.sql.Statement;
import java.time.Duration;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.HexFormat;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.TreeMap;
import java.util.concurrent.TimeoutException;

/**
 * The deployment contract a lockstep host drives (record/replay §10.11): several worlds of one deployment booted in this
 * JVM on one database and one stepped bus, each world under the server contract ({@link Embedded}). Only {@code java.*}
 * types cross. Nothing moves on the bus until the host calls {@link #exchange}; no heartbeat runs, and an instance stays
 * up for a day, so no world is reaped while the host holds them.
 *
 * <p>The spec, a flat map: {@code database.url}, {@code database.user}, {@code database.password} (optional),
 * {@code database.pool}; {@code bus} ({@code memory} or {@code postgres}); {@code realms} and {@code worlds} (comma lists);
 * per world {@code world.<n>.name}, {@code .realm}, {@code .conf} (absolute, or under the data root),
 * {@code .store_lanes}, {@code .lazy_autosaves} (true by default, as a deployment's), and each override as
 * {@code world.<n>.override.<key>}. Every world boots with {@code test_capability} and {@code lockstep} on, in number
 * order.
 */
public final class EmbeddedDeployment implements AutoCloseable {

    private static final Duration UP_FOR = Duration.ofDays(1);
    private static final long CALL_MS = 60_000;

    private static final Object INIT_LOCK = new Object();
    private static Path dataRoot;
    private static Path logDir;

    private record World(int number, WorldNode node, DeploymentHost host, GameServer server, Embedded embedded, PostedTap tap) {}

    private final Deployment deployment;
    private final List<World> worlds;

    private EmbeddedDeployment(Deployment deployment, List<World> worlds) {
        this.deployment = deployment;
        this.worlds = worlds;
    }

    /** Points every world at {@code root}, upstream's working directory, and the logs at {@code logs}. */
    public static void init(String root, String logs) {
        synchronized (INIT_LOCK) {
            Path r = Path.of(root).toAbsolutePath().normalize();
            if (dataRoot != null && !dataRoot.equals(r)) {
                throw new IllegalStateException("already initialised with data root " + dataRoot + ", not " + r);
            }
            dataRoot = r;
            logDir = Path.of(logs).toAbsolutePath();
        }
    }

    public static EmbeddedDeployment start(Map<String, String> spec) throws IOException {
        Path root;
        Path logs;
        synchronized (INIT_LOCK) {
            if (dataRoot == null) {
                throw new IllegalStateException("init(dataRoot, logDir) first");
            }
            root = dataRoot;
            logs = logDir;
        }
        Database db = Database.open(Database.Config.of(required(spec, "database.url"), required(spec, "database.user"),
                spec.get("database.password"), "fastrsc-lockstep").withPool(Integer.parseInt(spec.getOrDefault("database.pool", "8"))));
        String kind = spec.getOrDefault("bus", "memory");
        Endpoint.Bus bus = switch (kind) {
            case "memory" -> new MemoryBus(Endpoint.Mode.STEPPED);
            case "postgres" -> new PgBus(db, Endpoint.Mode.STEPPED, Duration.ofMillis(200));
            default -> {
                db.close();
                throw new IllegalArgumentException("bus is memory or postgres, not " + kind);
            }
        };
        Deployment deployment = new Deployment(db, bus, UP_FOR, UP_FOR);
        Map<Integer, PostedTap> taps = new LinkedHashMap<>();
        deployment.wrapEndpoints(e -> {
            PostedTap t = new PostedTap(e);
            taps.put(e.world(), t);
            return t;
        });
        List<World> booted = new ArrayList<>();
        try {
            for (String realm : list(spec.getOrDefault("realms", ""))) {
                deployment.defineRealm(realm);
            }
            int[] numbers = list(required(spec, "worlds")).stream().mapToInt(Integer::parseInt).sorted().toArray();
            for (int n : numbers) {
                String at = "world." + n + ".";
                Map<String, String> overrides = new TreeMap<>();
                spec.forEach((k, v) -> {
                    if (k.startsWith(at + "override.")) {
                        overrides.put(k.substring((at + "override.").length()), v);
                    }
                });
                overrides.put("test_capability", "true");
                overrides.put("lockstep", "true");
                WorldNode node = deployment.register(n, required(spec, at + "name"), required(spec, at + "realm"), false);
                DeploymentHost host = new DeploymentHost(node, Integer.parseInt(spec.getOrDefault(at + "store_lanes", "4")),
                        Boolean.parseBoolean(spec.getOrDefault(at + "lazy_autosaves", "true")));
                GameServer server;
                try {
                    server = GameServer.boot(host, root, required(spec, at + "conf"), overrides, logs);
                } catch (IOException | RuntimeException e) {
                    node.close();
                    throw e;
                }
                booted.add(new World(n, node, host, server, Embedded.of(server), taps.get(n)));
            }
        } catch (IOException | RuntimeException e) {
            new EmbeddedDeployment(deployment, booted).close();
            throw e;
        }
        return new EmbeddedDeployment(deployment, List.copyOf(booted));
    }

    private static String required(Map<String, String> spec, String key) {
        String v = spec.get(key);
        if (v == null || v.isBlank()) {
            throw new IllegalArgumentException("the deployment spec needs " + key);
        }
        return v.trim();
    }

    private static List<String> list(String v) {
        return Arrays.stream(v.split(",")).map(String::trim).filter(s -> !s.isEmpty()).toList();
    }

    /** The worlds' numbers, in the order every step takes them. */
    public int[] worlds() {
        return worlds.stream().mapToInt(World::number).toArray();
    }

    /** World {@code number} under the server contract. */
    public Object world(int number) {
        return find(number).embedded();
    }

    private World find(int number) {
        for (World w : worlds) {
            if (w.number() == number) {
                return w;
            }
        }
        throw new IllegalArgumentException("no world " + number);
    }

    /**
     * The bus's step, between every world's tick and the next tick of any (design §8, Timing): each world in number order
     * sends what changed in its players and writes everything it posted, then each world in number order reads what
     * is on the bus for it, to apply at its next tick boundary. Returns, per world in number order, what it posted since
     * the last exchange ({@link PostedTap#take}'s encoding).
     */
    public List<byte[]> exchange() throws TimeoutException {
        List<byte[]> posted = new ArrayList<>();
        for (World w : worlds) {
            w.server().call(() -> w.host().backbone().flush(), CALL_MS).join();
            posted.add(w.tap().take());
        }
        for (World w : worlds) {
            w.server().call(() -> w.host().backbone().catchUp(), CALL_MS).join();
        }
        return posted;
    }

    /** The tables whose ids concurrent writers take in the order they commit. */
    private static final java.util.Set<String> RACED_IDS = java.util.Set.of("cache_keys", "staff_actions", "abuse_reports");
    /**
     * The game log's chunks, compared as their lines: which lines share a chunk is which drain of the world's log writer
     * took them, a wall-clock second's, so the chunks' rows, ids and bounds differ between two runs of the same lines.
     */
    private static final String CHUNKS = "game_log_chunks";
    private static final String LINES = "game_log";
    private static final List<String> LINE_COLUMNS = List.of("at_ws", "world", "kind", "actor", "target", "message", "detail");
    /**
     * The login history's tables, left out: staff's record of sessions and refused logins, which its writer drains on a
     * thread of its own a second at a time, holding nothing a player sees or a save writes, and each character's last
     * world, which the sessions' rows keep.
     */
    private static final java.util.Set<String> UNDIGESTED = java.util.Set.of("game_session_log", "login_refusals",
            "character_last_world");
    /**
     * The website's public handles, by table: random draws of the database's (V21), as unguessable as a website session's
     * id, which only the website shows and no world reads, so no player's bytes or save depend on them. Unique and not
     * null by the schema.
     */
    private static final Map<String, String> RANDOM_COLUMNS = Map.of("users", "handle", "session_tokens", "handle");

    /**
     * Columns drawn from a clock, by table: a session token's times (the database's, NOW_MS), as a timestamp column is;
     * and a hand-over's pairing, the world's audit log's number, which starts from the boot's wall clock
     * ({@code AuditLog.number}) so that a later boot's are higher.
     */
    private static final Map<String, List<String>> CLOCK_COLUMNS = Map.of("session_tokens",
            List.of("created_ms", "last_used_ms", "expires_ms"), "handovers", List.of("pairing"));

    /** Columns that hold a place on the bus, an id of its messages, by table: what the bus's tables are, apart. */
    private static final Map<String, List<String>> BUS_COLUMNS = Map.of("accounts", List.of("socials_version"));

    /**
     * The deployment's rows, JSON {@code {"<table>":{"rows":n,"sha256":"<hex>"},…}} by table name: every table of the
     * schema but {@code schema_migrations}, a partitioned table whole under its own name and its partitions not apart
     * (they are named by date), each row's columns but its timestamps (the database's clock: heartbeats, claim and save
     * times, posting times, a session token's times in milliseconds), a hand-over's pairing (the boot's clock), an account's place on the bus its socials stand at (the bus's ids) and the public handles of users and session
     * tokens (its random draws) as text, tab-separated with {@code \N} for null, the rows sorted by every column in order byte by byte, each line ended by LF. A cache key is its name: {@code cache_keys}' ids are taken in the order the
     * worlds' store lanes first write each key, which they race for, so that table's ids are left out too; as are those of
     * {@code staff_actions} and {@code abuse_reports}, which each world's game log writer inserts on a thread of its own,
     * in no fixed order with the other worlds' writers and the account changes. {@code game_log_chunks} is its lines,
     * as the view {@code game_log} gives them, under that name. The login history's tables are not among them.
     */
    public String rows() {
        return deployment.db().tx(c -> {
            StringBuilder out = new StringBuilder("{");
            List<String> tables = new ArrayList<>(tables(c));
            tables.removeAll(UNDIGESTED);
            if (tables.remove(CHUNKS)) {
                tables.add(LINES);
                tables.sort(java.util.Comparator.naturalOrder());
            }
            for (String table : tables) {
                List<String> columns = table.equals(LINES) ? new ArrayList<>(LINE_COLUMNS) : columns(c, table);
                if (RACED_IDS.contains(table)) {
                    columns.remove("id");
                }
                columns.remove(RANDOM_COLUMNS.get(table));
                columns.removeAll(CLOCK_COLUMNS.getOrDefault(table, List.of()));
                columns.removeAll(BUS_COLUMNS.getOrDefault(table, List.of()));
                MessageDigest sha = sha256();
                long n = 0;
                if (!columns.isEmpty()) {
                    StringBuilder q = new StringBuilder("SELECT * FROM (SELECT ");
                    StringBuilder order = new StringBuilder(" ORDER BY ");
                    for (int i = 0; i < columns.size(); i++) {
                        q.append(i == 0 ? "" : ", ").append(text(columns.get(i))).append(" c").append(i);
                        order.append(i == 0 ? "" : ", ").append('c').append(i).append(" COLLATE \"C\"");
                    }
                    q.append(" FROM \"").append(table).append("\" t) r").append(order);
                    try (Statement s = c.createStatement(); ResultSet rs = s.executeQuery(q.toString())) {
                        while (rs.next()) {
                            StringBuilder line = new StringBuilder();
                            for (int i = 1; i <= columns.size(); i++) {
                                String v = rs.getString(i);
                                line.append(i == 1 ? "" : "\t").append(v == null ? "\\N" : v);
                            }
                            sha.update(line.append('\n').toString().getBytes(StandardCharsets.UTF_8));
                            n++;
                        }
                    }
                }
                out.append(out.length() == 1 ? "" : ",").append('"').append(table).append("\":{\"rows\":").append(n)
                        .append(",\"sha256\":\"").append(HexFormat.of().formatHex(sha.digest())).append("\"}");
            }
            return out.append('}').toString();
        });
    }

    /** Column {@code name} of the row {@code t} as text; a {@code cache_key} array as its keys' names, in its order. */
    private static String text(String name) {
        String column = "t.\"" + name + '"';
        return name.equals("cache_key") ? "CASE WHEN " + column + " IS NULL THEN NULL ELSE ARRAY(SELECT k.name FROM unnest(" + column
                + ") WITH ORDINALITY u (id, o) JOIN cache_keys k ON k.id = u.id ORDER BY u.o)::text END" : column + "::text";
    }

    private static List<String> tables(Connection c) throws java.sql.SQLException {
        List<String> out = new ArrayList<>();
        try (Statement s = c.createStatement(); ResultSet rs = s.executeQuery("SELECT c.relname FROM pg_class c"
                + " JOIN pg_namespace n ON n.oid = c.relnamespace WHERE n.nspname = current_schema() AND c.relkind IN ('r', 'p')"
                + " AND NOT c.relispartition AND c.relname <> 'schema_migrations' ORDER BY c.relname COLLATE \"C\"")) {
            while (rs.next()) {
                out.add(rs.getString(1));
            }
        }
        return out;
    }

    private static List<String> columns(Connection c, String table) throws java.sql.SQLException {
        List<String> out = new ArrayList<>();
        try (PreparedStatement p = c.prepareStatement("SELECT column_name FROM information_schema.columns WHERE table_schema ="
                + " current_schema() AND table_name = ? AND data_type NOT LIKE 'timestamp%' ORDER BY ordinal_position")) {
            p.setString(1, table);
            try (ResultSet rs = p.executeQuery()) {
                while (rs.next()) {
                    out.add(rs.getString(1));
                }
            }
        }
        return out;
    }

    private static MessageDigest sha256() {
        try {
            return MessageDigest.getInstance("SHA-256");
        } catch (NoSuchAlgorithmException e) {
            throw new IllegalStateException(e);
        }
    }

    /** Every world stopped, last first: its final saves, then its instance down; then the bus and the database. */
    @Override
    public void close() {
        for (World w : worlds.reversed()) {
            try {
                w.server().close();
            } finally {
                w.node().close();
            }
        }
        deployment.close();
    }
}
