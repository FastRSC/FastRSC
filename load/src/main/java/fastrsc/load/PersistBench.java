package fastrsc.load;

import fastrsc.server.login.BCrypt;
import fastrsc.server.login.RsaKeys;
import fastrsc.server.login.SkillTable;
import fastrsc.server.persist.CharacterRow;
import fastrsc.world.config.ConfSettings;
import fastrsc.world.config.ConfigParser;
import fastrsc.world.WorldImage;
import fastrsc.world.config.ServerConfig;
import fastrsc.world.defs.NpcDef;
import java.io.IOException;
import java.net.InetSocketAddress;
import java.net.Socket;
import java.nio.file.Files;
import java.nio.file.Path;
import java.sql.Connection;
import java.sql.DriverManager;
import java.sql.ResultSet;
import java.sql.ResultSetMetaData;
import java.sql.SQLException;
import java.sql.Statement;
import java.time.Instant;
import java.util.ArrayList;
import java.util.Collections;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.SplittableRandom;
import java.util.TreeMap;
import java.util.concurrent.ConcurrentHashMap;
import java.util.concurrent.TimeUnit;

/**
 * The persistence bench (design §7): one world of {@code --players} on the reference over MariaDB ({@code --kind
 * reference}) or on fastrsc's deployment over Postgres ({@code --kind deployment}), the same accounts and the same
 * players on both. Phases in order ({@code --phases}): {@code ramp} (logins at {@code --rate} a second) or {@code storm}
 * (every player at once, the server's login limits deciding), then a settle, {@code window} (a measured stretch under
 * the world's autosave, with {@code --churn} players a second logging out and in again), {@code shutdown} (the
 * server's stop with everyone online: the reference's {@code ::shutdown} from an administrator, fastrsc's SIGTERM).
 * What the database did in each stretch goes to {@code db-*.tsv}, the stretches to {@code phases.tsv}, every client
 * login to {@code logins.tsv}; {@link PersistReport} reads them with the flight recording.
 */
final class PersistBench {

    static final String PASSWORD = "password1";

    private final Map<String, String> opts;
    private final Path out;
    private final String kind;
    private final Path dataRoot;
    private final String conf;
    private final int port;
    private final int dbPort;
    private final List<String> phases = new ArrayList<>();
    private final Map<String, Map<String, Long>> snapshots = new LinkedHashMap<>();
    private Process server;
    private MariadbServer mariadb;
    private io.zonky.test.db.postgres.embedded.EmbeddedPostgres pg;
    private String pgUrl;
    private Path pgData;
    private String dbName;
    private final Map<String, Long> waits = new ConcurrentHashMap<>();
    private volatile boolean sampling;

    private PersistBench(Map<String, String> opts) throws IOException {
        this.opts = opts;
        this.out = Path.of(opts.get("out")).toAbsolutePath();
        this.kind = opts.getOrDefault("kind", "deployment");
        this.conf = opts.getOrDefault("conf", "uranium.conf");
        this.port = Integer.parseInt(opts.getOrDefault("port", "43320"));
        this.dbPort = Integer.parseInt(opts.getOrDefault("db-port", "43345"));
        Files.createDirectories(out);
        this.dataRoot = Bench.assembledRoot(opts, Path.of(opts.get("data-root")).toAbsolutePath(), out.resolve("root"));
    }

    static void main(Map<String, String> opts, String positional) throws Exception {
        if (opts.containsKey("micro")) {
            PersistMicro.run(opts);
            return;
        }
        if (positional != null && opts.get("out") == null) {
            report(Path.of(positional));
            return;
        }
        PersistBench b = new PersistBench(opts);
        try {
            b.run();
        } finally {
            b.close();
        }
        report(b.out);
    }

    private static void report(Path dir) throws Exception {
        String r = PersistReport.run(dir);
        Files.writeString(dir.resolve("report.md"), r);
        System.out.println(r);
    }

    static void log(String line) {
        System.out.println(Instant.now() + " " + line);
    }

    private void run() throws Exception {
        int players = Integer.parseInt(opts.getOrDefault("players", "2000"));
        double rate = Double.parseDouble(opts.getOrDefault("rate", "6"));
        long settle = Long.parseLong(opts.getOrDefault("settle", "60"));
        long window = Long.parseLong(opts.getOrDefault("window", "300"));
        double churn = Double.parseDouble(opts.getOrDefault("churn", "0.5"));
        String autoSave = opts.get("auto-save");
        List<String> steps = List.of(opts.getOrDefault("phases", "ramp,window,shutdown").split(","));
        ServerConfig config = ConfigParser.parse(ConfSettings.empty().read(dataRoot.resolve("connections.conf"))
                .read(dataRoot.resolve(conf)), dataRoot, conf);
        SkillTable skills = SkillTable.of(config);
        String hash = BCrypt.hashpw(PASSWORD, BCrypt.gensalt(10, fastrsc.server.rng.Streams.seeded(1).stream("bcrypt-salt", 0)));
        boolean play = opts.getOrDefault("load", "play").equals("play");
        int churners = Integer.parseInt(opts.getOrDefault("churners", "100"));
        List<CharacterRow> rows = new ArrayList<>();
        List<Mix.Plan> plans = null;
        java.util.Set<Integer> sampled = new java.util.HashSet<>();
        Population.Rules rules = null;
        if (play) {
            WorldImage image = WorldImage.build(dataRoot, config);
            Atlas atlas = new Atlas(image);
            Kit kit = new Kit(image.definitions(), skills, config.custom().wantEquipmentTab(), config.game().wantFatigue());
            NpcDef banker = image.definitions().npc(95);
            int bankerCommand = banker == null ? 0 : "bank".equalsIgnoreCase(banker.command1()) ? 1 : "bank".equalsIgnoreCase(banker.command2()) ? 2 : 0;
            rules = new Population.Rules(atlas, skills, kit.stackable(), config.bank().wantBankNotes(), config.custom().wantDropX(),
                    config.bank().rightClickBank(), config.custom().batchProgression(), config.bank().wantCustomBanks(), bankerCommand,
                    Wire.limitations(image.definitions(), skills.count()));
            List<Mix.Plan> drawn = new Mix(opts.getOrDefault("mix", Mix.DEFAULT), Double.parseDouble(opts.getOrDefault("crowding", "1.3")),
                    atlas).plans(players, 1);
            // The sampled idlers go last, so every generator client's place in its population is its plan's number,
            // which a trading partner is found by.
            List<Integer> order = new ArrayList<>();
            List<Integer> idlers = new ArrayList<>();
            for (int i = 0; i < players; i++) {
                if (idlers.size() < churners && drawn.get(i).activity() == Mix.Activity.IDLE) {
                    idlers.add(i);
                } else {
                    order.add(i);
                }
            }
            order.addAll(idlers);
            int[] at = new int[players];
            for (int k = 0; k < players; k++) {
                at[order.get(k)] = k;
            }
            plans = new ArrayList<>();
            for (int k = 0; k < players; k++) {
                Mix.Plan p = drawn.get(order.get(k));
                plans.add(new Mix.Plan(p.activity(), p.kind(), p.site(), p.partner() < 0 ? -1 : at[p.partner()]));
                rows.add(kit.row(PersistAccounts.name(k), hash, plans.get(k), 1_000_003L + k));
                if (k >= players - idlers.size()) {
                    sampled.add(k);
                }
            }
            log("plans:\n" + Mix.summary(plans));
        } else {
            PersistAccounts.Pools pools = PersistAccounts.Pools.of(
                    fastrsc.world.defs.DefinitionLoader.load(dataRoot.resolve("conf/server"), config).definitions().items());
            rows.addAll(PersistAccounts.rows(players, hash, PersistAccounts.homes(dataRoot), skills, pools, 1));
            for (int i = 0; i < players; i++) {
                sampled.add(i);
            }
        }
        int[] adminHome = {rows.getFirst().x(), rows.getFirst().y()};
        rows.add(PersistAccounts.admin(hash, adminHome, skills));
        log(kind + ": " + rows.size() + " accounts; memory " + cgroupMemory() + "; " + loadAverage());
        for (int p : new int[] {port, port + 1, dbPort}) {
            long holder = listener(p);
            if (holder >= 0) {
                throw new IllegalStateException("port " + p + " is held by pid " + holder);
            }
        }
        Path scratch = Path.of(opts.getOrDefault("scratch", System.getProperty("user.home") + "/projects/openrsc/fastrsc-data/scratch/load-persist/db"))
                .resolve(out.getFileName().toString());
        Files.createDirectories(scratch);
        if (kind.equals("reference")) {
            mariadb = MariadbServer.start(scratch, dbPort, opts.getOrDefault("db-memory", "1G"));
            dbName = PersistServers.dbName(dataRoot.resolve(conf));
            mariadb.createUpstreamSchema(dbName, dataRoot.resolve("database"));
            try (Connection c = mariadb.connect(dbName)) {
                UpstreamSeed.seed(c, rows, skills);
            }
            log("mariadb up on " + dbPort + ", pid " + mariadb.pid() + ", seeded");
            server = PersistServers.reference(opts, out, Path.of(opts.get("data-root")).toAbsolutePath(), conf, port, dbPort, autoSave);
        } else {
            pgData = scratch.resolve("pg");
            pg = io.zonky.test.db.postgres.embedded.EmbeddedPostgres.builder()
                    .setDataDirectory(pgData).setCleanDataDirectory(true)
                    .setPort(dbPort)
                    .setServerConfig("shared_buffers", opts.getOrDefault("db-memory", "1GB"))
                    .setServerConfig("max_connections", "100")
                    .setServerConfig("synchronous_commit", "on")
                    .setServerConfig("fsync", "on")
                    .setServerConfig("full_page_writes", "on")
                    .setServerConfig("shared_preload_libraries", "pg_stat_statements")
                    .setServerConfig("pg_stat_statements.track", "all")
                    .setServerConfig("pg_stat_statements.track_utility", "on")
                    .setServerConfig("pg_stat_statements.max", "5000")
                    .setServerConfig("track_io_timing", "on")
                    .setServerConfig("track_wal_io_timing", "on")
                    .start();
            pgUrl = pg.getJdbcUrl("postgres", "postgres");
            fastrsc.backbone.Database.open(fastrsc.backbone.Database.Config.of(pgUrl, "postgres", "", "bench seed")).close();
            try (Connection c = DriverManager.getConnection(pgUrl, "postgres", ""); Statement s = c.createStatement()) {
                s.execute("CREATE EXTENSION IF NOT EXISTS pg_stat_statements");
            }
            PersistAccounts.postgres(pgUrl, "postgres", "authentic", rows);
            try (Connection c = DriverManager.getConnection(pgUrl, "postgres", ""); Statement s = c.createStatement()) {
                s.execute("VACUUM ANALYZE");
                s.execute("CHECKPOINT");
            }
            log("postgres up on " + dbPort + ", pid " + dbPid() + ", seeded");
            server = PersistServers.deployment(opts, out, dataRoot, conf, port, pgUrl, autoSave);
        }
        awaitPort(240);
        long holder = listener(port);
        if (holder != server.pid()) {
            throw new IllegalStateException("port " + port + " is held by pid " + holder + ", not the server's " + server.pid());
        }
        log("server up, pid " + server.pid());
        Thread.sleep(5000);
        RsaKeys keys = RsaKeys.load(kind.equals("reference") ? Path.of(opts.get("data-root")).toAbsolutePath() : dataRoot);
        PersistLoad load = new PersistLoad("127.0.0.1", port, PASSWORD, 10010, keys.exponent(), keys.modulus());
        Population pop = play ? new Population("127.0.0.1", port, PASSWORD, 10010, keys.exponent(), keys.modulus(), rules, null) : null;
        PersistLoad.Player admin = load.add(PersistAccounts.PREFIX + "admin", adminHome[0], adminHome[1], -1);
        List<Mix.Plan> thePlans = plans;
        Starter starter = i -> {
            CharacterRow r = rows.get(i);
            if (sampled.contains(i)) {
                load.add(PersistAccounts.name(i), r.x(), r.y(), i);
            } else {
                pop.add(new Client(pop, PersistAccounts.name(i), i, thePlans.get(i), r.maxLevel(), i));
            }
        };
        java.util.function.IntSupplier online = () -> load.online() + (pop == null ? 0 : pop.online());
        startSampler();
        mark("idle", () -> Thread.sleep(20_000));
        for (String step : steps) {
            if (cgroupMemory() > Long.parseLong(opts.getOrDefault("memory-limit", "29000000000"))) {
                log("memory " + cgroupMemory() + " past the limit: stopping before " + step);
                break;
            }
            switch (step) {
                case "ramp" -> mark("ramp", () -> {
                    long start = System.nanoTime();
                    for (int i = 0; i < players; i++) {
                        starter.start(i);
                        long wait = (start + (long) ((i + 1) * 1e9 / rate) - System.nanoTime()) / 1_000_000;
                        if (wait > 0) {
                            Thread.sleep(wait);
                        }
                    }
                    awaitOnline(online, players + 1, 600);
                });
                case "storm" -> mark("storm", () -> {
                    for (int i = 0; i < players; i++) {
                        starter.start(i);
                    }
                    awaitOnline(online, players + 1, 1200);
                });
                case "window" -> {
                    mark("settle", () -> Thread.sleep(settle * 1000));
                    mark("window", () -> churn(load, window, churn));
                }
                case "shutdown" -> mark("shutdown", () -> shutdown(admin));
                default -> throw new IllegalArgumentException("phase " + step);
            }
            log(step + ": " + online.getAsInt() + " online; sampled logins " + load.logins.size() + ", refused " + load.refusals()
                    + ", unanswered " + load.unanswered + ", disconnects " + load.disconnects + ", errors " + load.errors
                    + ", memory " + cgroupMemory() + ", " + loadAverage());
            if (pop != null) {
                log("  players: logins " + pop.logins + " (" + (pop.logins.get() == 0 ? 0 : pop.loginNanos.get() / pop.logins.get() / 1_000_000)
                        + " ms mean, " + pop.loginMaxNanos.get() / 1_000_000 + " ms max), refused " + pop.refusals() + ", unanswered "
                        + pop.unanswered + ", disconnects " + pop.disconnects + ", errors " + pop.errors);
            }
        }
        sampling = false;
        if (pop != null) {
            StringBuilder a = new StringBuilder();
            pop.actions().forEach((k, v) -> a.append(k).append('\t').append(v).append('\n'));
            a.append("\nmessages\n");
            for (Map.Entry<String, Long> e : pop.topMessages(40)) {
                a.append(e.getValue()).append('\t').append(e.getKey()).append('\n');
            }
            Files.writeString(out.resolve("actions.txt"), a.toString());
        }
        List<String> lines = new ArrayList<>();
        for (long[] l : load.logins) {
            lines.add(l[0] + "\t" + l[1]);
        }
        Files.write(out.resolve("logins.tsv"), lines);
        List<String> late = new ArrayList<>();
        for (long[] l : load.timeouts) {
            late.add(l[0] + "\t" + l[1]);
        }
        Files.write(out.resolve("timeouts.tsv"), late);
        List<String> w = new ArrayList<>();
        waits.forEach((k, v) -> w.add(k + "\t" + v));
        Collections.sort(w);
        Files.write(out.resolve("waits.tsv"), w);
        load.abandon();
        if (pop != null) {
            pop.stop(1000);
        }
    }

    interface Starter {
        void start(int i);
    }

    interface Step {
        void run() throws Exception;
    }

    /** A stretch: its wall-clock span, the database's counters, the processes' CPU and I/O before and after. */
    private void mark(String name, Step step) throws Exception {
        long from = System.currentTimeMillis();
        snapshots.put(name + ".from", snapshot());
        step.run();
        long to = System.currentTimeMillis();
        if (!name.equals("shutdown")) {
            snapshots.put(name + ".to", snapshot());
        }
        phases.add(name + "\t" + from + "\t" + to);
        Files.write(out.resolve("phases.tsv"), phases);
        List<String> lines = new ArrayList<>();
        snapshots.forEach((k, m) -> m.forEach((key, v) -> lines.add(k + "\t" + key + "\t" + v)));
        Files.write(out.resolve("db-snapshots.tsv"), lines);
    }

    private void churn(PersistLoad load, long seconds, double perSecond) throws Exception {
        if (kind.equals("deployment")) {
            try (Connection c = DriverManager.getConnection(pgUrl, "postgres", ""); Statement s = c.createStatement()) {
                s.execute("SELECT pg_stat_statements_reset()");
            }
        }
        SplittableRandom r = new SplittableRandom(7);
        long end = System.currentTimeMillis() + seconds * 1000;
        long next = System.currentTimeMillis();
        while (System.currentTimeMillis() < end) {
            if (perSecond > 0 && System.currentTimeMillis() >= next) {
                load.relogRandom(r);
                next += (long) (1000 / perSecond);
            }
            Thread.sleep(50);
        }
        if (kind.equals("deployment")) {
            List<String> lines = new ArrayList<>();
            try (Connection c = DriverManager.getConnection(pgUrl, "postgres", ""); Statement s = c.createStatement();
                    ResultSet rs = s.executeQuery("SELECT calls, total_exec_time, rows, wal_bytes, shared_blks_hit, shared_blks_read,"
                            + " shared_blks_dirtied, shared_blks_written, regexp_replace(query, '\\s+', ' ', 'g') FROM pg_stat_statements"
                            + " ORDER BY total_exec_time DESC LIMIT 60")) {
                while (rs.next()) {
                    lines.add(rs.getLong(1) + "\t" + rs.getDouble(2) + "\t" + rs.getLong(3) + "\t" + rs.getLong(4) + "\t" + rs.getLong(5)
                            + "\t" + rs.getLong(6) + "\t" + rs.getLong(7) + "\t" + rs.getLong(8) + "\t" + rs.getString(9));
                }
            }
            Files.write(out.resolve("statements.tsv"), lines);
        }
    }

    /**
     * The server's stop with everyone online, then the database's counters every 250 ms until it exits: the reference's
     * {@code ::shutdown 30} (its shortest, Admins.java:877-889; upstream has no shutdown hook, so a SIGTERM saves no one),
     * fastrsc's SIGTERM, which its shutdown hook answers with everyone's final save.
     */
    private void shutdown(PersistLoad.Player admin) throws Exception {
        List<String> series = new ArrayList<>();
        long t0 = System.currentTimeMillis();
        if (kind.equals("reference")) {
            admin.command = "shutdown 30";
        } else {
            server.destroy();
        }
        long exited = -1;
        long deadline = t0 + 600_000;
        while (System.currentTimeMillis() < deadline) {
            Map<String, Long> s = snapshot();
            series.add((System.currentTimeMillis() - t0) + "\t" + s.getOrDefault("commits", 0L) + "\t" + s.getOrDefault("db.cpu", 0L)
                    + "\t" + s.getOrDefault("db.write_bytes", 0L));
            if (exited < 0 && !server.isAlive()) {
                exited = System.currentTimeMillis();
            }
            if (exited > 0 && System.currentTimeMillis() - exited > 5000) {
                break;
            }
            Thread.sleep(250);
        }
        series.addFirst("exited\t" + (exited < 0 ? -1 : exited - t0));
        if (kind.equals("deployment")) {
            try (Connection c = DriverManager.getConnection(pgUrl, "postgres", ""); Statement s = c.createStatement();
                    ResultSet rs = s.executeQuery("SELECT count(*), extract(epoch FROM max(saved_at)) * 1000 FROM characters"
                            + " WHERE saved_at >= to_timestamp(" + t0 / 1000.0 + ")")) {
                rs.next();
                series.addFirst("saved_after\t" + rs.getLong(1) + "\t" + (rs.getLong(1) == 0 ? -1 : (long) rs.getDouble(2) - t0));
            }
        }
        Files.write(out.resolve("shutdown.tsv"), series);
        snapshots.put("shutdown.to", snapshot());
    }

    /** The database's own counters (all numeric), its processes' CPU ticks and bytes written, and the server's CPU. */
    private Map<String, Long> snapshot() throws SQLException {
        Map<String, Long> m = new TreeMap<>();
        m.put("wall", System.currentTimeMillis());
        if (mariadb != null) {
            for (Map.Entry<String, Long> e : mariadb.status().entrySet()) {
                m.put("my." + e.getKey(), e.getValue());
            }
            m.put("commits", m.getOrDefault("my.Com_commit", 0L));
        } else if (pg != null) {
            try (Connection c = DriverManager.getConnection(pgUrl, "postgres", ""); Statement s = c.createStatement()) {
                numeric(s, "SELECT * FROM pg_stat_database WHERE datname = 'postgres'", "pg.db.", m, null);
                numeric(s, "SELECT * FROM pg_stat_wal", "pg.wal.", m, null);
                numeric(s, "SELECT * FROM pg_stat_io", "pg.io.", m, "object");
                numeric(s, "SELECT * FROM pg_stat_user_tables", "pg.t.", m, "relname");
                numeric(s, "SELECT * FROM pg_stat_checkpointer", "pg.ckpt.", m, null);
            }
            m.put("commits", m.getOrDefault("pg.db.xact_commit", 0L));
        }
        Map<Long, String> apps = new java.util.HashMap<>();
        if (pg != null) {
            try (Connection c = DriverManager.getConnection(pgUrl, "postgres", ""); Statement st = c.createStatement();
                    ResultSet rs = st.executeQuery("SELECT pid, coalesce(nullif(application_name, ''), backend_type) FROM pg_stat_activity")) {
                while (rs.next()) {
                    apps.put(rs.getLong(1), rs.getString(2).replaceAll("\\d+", "N"));
                }
            }
        }
        long[] cpuIo = dbCpuIo(m, apps);
        m.put("db.cpu", cpuIo[0]);
        m.put("db.write_bytes", cpuIo[1]);
        m.put("db.read_bytes", cpuIo[2]);
        if (server != null && server.isAlive()) {
            m.put("server.cpu", cpuTicks(server.pid(), false));
            m.put("server.rss_kb", rssKb(server.pid()));
        }
        return m;
    }

    /** Sums each numeric column, keyed by {@code prefix}, the row's {@code by} column when given, and the column. */
    private static void numeric(Statement s, String sql, String prefix, Map<String, Long> m, String by) throws SQLException {
        try (ResultSet rs = s.executeQuery(sql)) {
            ResultSetMetaData md = rs.getMetaData();
            while (rs.next()) {
                String key = by == null ? prefix : prefix + rs.getString(by) + ".";
                for (int i = 1; i <= md.getColumnCount(); i++) {
                    int t = md.getColumnType(i);
                    if (t == java.sql.Types.BIGINT || t == java.sql.Types.INTEGER || t == java.sql.Types.NUMERIC
                            || t == java.sql.Types.DOUBLE || t == java.sql.Types.REAL || t == java.sql.Types.SMALLINT) {
                        double v = rs.getDouble(i);
                        if (!rs.wasNull()) {
                            m.merge(key + md.getColumnName(i), Math.round(v * (t == java.sql.Types.DOUBLE ? 1000 : 1)), Long::sum);
                        }
                    }
                }
            }
        }
    }

    /**
     * The database's wait states every 200 ms: Postgres's client backends by state and wait event (lock, I/O, WAL),
     * MariaDB's connections by command and state; counted into {@code waits.tsv}.
     */
    private void startSampler() {
        sampling = true;
        Thread.ofPlatform().daemon().name("db sampler").start(() -> {
            try (Connection c = pg != null ? DriverManager.getConnection(pgUrl, "postgres", "") : mariadb.connect("");
                    Statement s = c.createStatement()) {
                while (sampling) {
                    String sql = pg != null
                            ? "SELECT coalesce(state, '-') || ' ' || coalesce(wait_event_type, '-') || ':' || coalesce(wait_event, '-')"
                                    + " FROM pg_stat_activity WHERE backend_type = 'client backend' AND pid <> pg_backend_pid()"
                                    + " AND application_name NOT LIKE 'PostgreSQL JDBC%'"
                            : "SHOW PROCESSLIST";
                    try (ResultSet rs = s.executeQuery(sql)) {
                        while (rs.next()) {
                            if (pg != null) {
                                waits.merge(rs.getString(1), 1L, Long::sum);
                            } else if (!"SHOW PROCESSLIST".equalsIgnoreCase(rs.getString("Info"))) {
                                waits.merge(rs.getString("Command") + " " + rs.getString("State"), 1L, Long::sum);
                            }
                        }
                    }
                    waits.merge("samples", 1L, Long::sum);
                    Thread.sleep(200);
                }
            } catch (Exception e) {
                log("sampler: " + e);
            }
        });
    }

    private long dbPid() {
        if (mariadb != null) {
            return mariadb.pid();
        }
        try {
            return Long.parseLong(Files.readAllLines(pgData.resolve("postmaster.pid")).getFirst().trim());
        } catch (IOException | RuntimeException e) {
            return -1;
        }
    }

    /**
     * CPU ticks (exited children's too), bytes written and read, of the database's processes; each process's bytes
     * written into {@code m} by its title too.
     */
    private long[] dbCpuIo(Map<String, Long> m, Map<Long, String> apps) {
        long pid = dbPid();
        if (pid < 0) {
            return new long[3];
        }
        long cpu = cpuTicks(pid, true);
        long w = 0;
        long r = 0;
        for (long p : tree(pid)) {
            try {
                String title = Files.readString(Path.of("/proc/" + p + "/cmdline")).replace('\0', ' ').trim();
                title = apps.containsKey(p) && title.contains("127.0.0.1(") ? "client " + apps.get(p)
                        : title.contains("127.0.0.1(") ? "client backend" : title.startsWith("postgres: ") ? title.substring(10)
                        : title.contains("mariadbd") ? "mariadbd" : title.contains("postgres") ? "postmaster" : title;
                for (String l : Files.readAllLines(Path.of("/proc/" + p + "/io"))) {
                    if (l.startsWith("write_bytes:")) {
                        long v = Long.parseLong(l.substring(12).trim());
                        w += v;
                        m.merge("proc." + title + ".write_bytes", v, Long::sum);
                    } else if (l.startsWith("read_bytes:")) {
                        r += Long.parseLong(l.substring(11).trim());
                    }
                }
            } catch (IOException | RuntimeException e) {
                // gone
            }
        }
        return new long[] {cpu, w, r};
    }

    /**
     * The pid holding a listening TCP socket on {@code port}, from {@code /proc/net/tcp} and {@code tcp6} and the
     * processes' descriptors; -1 when nothing listens there.
     */
    static long listener(int port) throws IOException {
        java.util.Set<String> inodes = new java.util.HashSet<>();
        for (String table : List.of("/proc/net/tcp", "/proc/net/tcp6")) {
            for (String l : Files.readAllLines(Path.of(table))) {
                String[] f = l.trim().split("\\s+");
                if (f.length > 9 && f[3].equals("0A") && f[1].endsWith(":" + String.format("%04X", port))) {
                    inodes.add("socket:[" + f[9] + "]");
                }
            }
        }
        if (inodes.isEmpty()) {
            return -1;
        }
        try (var procs = Files.list(Path.of("/proc"))) {
            for (Path p : procs.toList()) {
                String pid = p.getFileName().toString();
                if (!pid.chars().allMatch(Character::isDigit)) {
                    continue;
                }
                try (var fds = Files.list(p.resolve("fd"))) {
                    for (Path fd : fds.toList()) {
                        try {
                            if (inodes.contains(Files.readSymbolicLink(fd).toString())) {
                                return Long.parseLong(pid);
                            }
                        } catch (IOException e) {
                            // closed meanwhile
                        }
                    }
                } catch (IOException | SecurityException e) {
                    // not ours to read
                }
            }
        }
        return -2;
    }

    static long cgroupMemory() {
        try {
            return Long.parseLong(Files.readString(Path.of("/sys/fs/cgroup/memory.current")).trim());
        } catch (IOException | NumberFormatException e) {
            return 0;
        }
    }

    static String loadAverage() {
        try {
            return "load " + Files.readString(Path.of("/proc/loadavg")).trim();
        } catch (IOException e) {
            return "load ?";
        }
    }

    static long rssKb(long pid) {
        try {
            for (String l : Files.readAllLines(Path.of("/proc/" + pid + "/status"))) {
                if (l.startsWith("VmRSS:")) {
                    return Long.parseLong(l.replaceAll("[^0-9]", ""));
                }
            }
        } catch (IOException e) {
            // gone
        }
        return 0;
    }

    /** utime + stime of the process and its descendants, and with {@code children} its waited-for children's too. */
    static long cpuTicks(long pid, boolean children) {
        long total = 0;
        for (long p : tree(pid)) {
            try {
                String stat = Files.readString(Path.of("/proc/" + p + "/stat"));
                String[] f = stat.substring(stat.lastIndexOf(')') + 2).split(" ");
                total += Long.parseLong(f[11]) + Long.parseLong(f[12]);
                if (children && p == pid) {
                    total += Long.parseLong(f[13]) + Long.parseLong(f[14]);
                }
            } catch (IOException | RuntimeException e) {
                // gone
            }
        }
        return total;
    }

    private static List<Long> tree(long pid) {
        List<Long> out = new ArrayList<>();
        out.add(pid);
        ProcessHandle.of(pid).ifPresent(h -> h.descendants().forEach(d -> out.add(d.pid())));
        return out;
    }

    private void awaitOnline(java.util.function.IntSupplier online, int target, long seconds) throws InterruptedException {
        long deadline = System.nanoTime() + seconds * 1_000_000_000L;
        while (online.getAsInt() < target * 0.99 && System.nanoTime() < deadline) {
            Thread.sleep(500);
        }
    }

    private void awaitPort(int seconds) throws Exception {
        long deadline = System.nanoTime() + seconds * 1_000_000_000L;
        while (System.nanoTime() < deadline) {
            if (!server.isAlive()) {
                throw new IllegalStateException("the server exited with " + server.exitValue());
            }
            try (Socket s = new Socket()) {
                s.connect(new InetSocketAddress("127.0.0.1", port), 500);
                return;
            } catch (IOException e) {
                Thread.sleep(500);
            }
        }
        throw new IllegalStateException("the server never listened on " + port);
    }

    private void close() {
        sampling = false;
        try {
            if (server != null && server.isAlive()) {
                server.destroy();
                if (!server.waitFor(300, TimeUnit.SECONDS)) {
                    server.destroyForcibly().waitFor();
                }
            }
        } catch (InterruptedException e) {
            Thread.currentThread().interrupt();
        }
        try {
            if (mariadb != null) {
                mariadb.close();
            }
            if (pg != null) {
                pg.close();
            }
        } catch (Exception e) {
            log("closing the database: " + e);
        }
    }
}
