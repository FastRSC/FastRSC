package fastrsc.load;

import fastrsc.server.login.BCrypt;
import fastrsc.server.login.RsaKeys;
import fastrsc.server.login.SkillTable;
import fastrsc.server.persist.CharacterRow;
import fastrsc.world.WorldImage;
import fastrsc.world.config.ConfSettings;
import fastrsc.world.config.ConfigParser;
import fastrsc.world.config.ServerConfig;
import fastrsc.world.defs.NpcDef;
import java.io.IOException;
import java.net.InetSocketAddress;
import java.net.Socket;
import java.nio.file.Files;
import java.nio.file.Path;
import java.sql.Connection;
import java.sql.ResultSet;
import java.sql.Statement;
import java.time.Instant;
import java.util.ArrayList;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;

/**
 * One bench (design §11, phase 6): a deployment's accounts seeded into its Postgres, one JVM per realm booting that
 * realm's worlds live, then each world filled with playing clients at a login rate within its limits; once every world
 * is in and settled, measured windows. Each window writes its lines to the out directory's {@code .tsv} files; the
 * report reads them with the JVMs' flight recordings.
 *
 * <p>Given {@code --server-cpus}, the server JVMs and Postgres run on those CPUs alone (the i5 stand-in); the
 * generator, this JVM, is started on others by its caller.
 */
final class Bench {

    static final String PASSWORD = "password1";

    private final Map<String, String> opts;
    private final Path out;
    private final long memoryLimit;
    private final String cpus;

    /** One realm's JVM: its conf, its worlds, and what its clients need. */
    record Realm(String name, String conf, int worlds, String heap, ServerConfig config, Population.Rules rules, Kit kit, Mix mix) {}

    /** One world under load. */
    record World(Servers.World def, Realm realm, List<Mix.Plan> plans, List<CharacterRow> rows) {}

    Bench(Map<String, String> opts) throws IOException {
        this.opts = opts;
        this.out = Path.of(opts.get("out")).toAbsolutePath();
        this.memoryLimit = Long.parseLong(opts.getOrDefault("memory-limit", "29000000000"));
        this.cpus = opts.get("server-cpus");
        Files.createDirectories(out);
    }

    /** The corpora's embedded jar, which the bench's data roots are assembled from: {@code --reference-jar}, else the corpus's. */
    static Path referenceJar(Map<String, String> opts) {
        return Path.of(opts.getOrDefault("reference-jar", System.getProperty("user.home") + "/projects/openrsc/fastrsc-corpus/jars/"
                + fastrsc.server.DataRootManifest.SOURCE.substring(0, 9) + ".jar"));
    }

    /**
     * A data root of the bench's own, which a live boot takes (LiveCheck): one {@code DataRootTool} assembles from the
     * corpora's embedded jar with the login pair in {@code --rsa}, or a fresh one beside it, and every other entry of
     * {@code source} linked in beside its files (upstream's confs and database, for the reference's runs), but its logs and
     * the packet filter's files, which a live server writes, so the source stays as it was. One already assembled is kept.
     */
    static Path assembledRoot(Map<String, String> opts, Path source, Path into) throws IOException {
        if (!Files.exists(into.resolve(fastrsc.server.DataRootManifest.FILE))) {
            Path pair = opts.containsKey("rsa") ? Path.of(opts.get("rsa")).toAbsolutePath() : into.resolveSibling(into.getFileName() + "-pair");
            if (!Files.exists(pair.resolve("client.pem"))) {
                try {
                    fastrsc.server.login.RsaKeyTool.generate(pair, fastrsc.server.login.RsaKeyTool.BITS, new java.security.SecureRandom());
                } catch (java.security.GeneralSecurityException e) {
                    throw new IOException(e);
                }
            }
            try {
                fastrsc.server.DataRootTool.assemble(into, new fastrsc.server.DataRootTool.Sources(referenceJar(opts), pair, null, null, null));
            } catch (fastrsc.server.DataRootTool.Refused e) {
                throw new IOException(e.getMessage(), e);
            }
        }
        try (var entries = Files.list(source)) {
            for (Path e : entries.toList()) {
                String name = e.getFileName().toString();
                if (!List.of("logs", "ipbans.txt", "ipmutes.txt", "ipbans.temp", "ipmutes.temp", "client.pem", "server.pem").contains(name)
                        && !Files.exists(into.resolve(name), java.nio.file.LinkOption.NOFOLLOW_LINKS)) {
                    Files.createSymbolicLink(into.resolve(name), e);
                }
            }
        }
        return into;
    }

    /** {@link #assembledRoot}, with each conf it lacks copied from {@code confs}. */
    static Path linkedRoot(Map<String, String> opts, Path source, Path into, Path confs, List<String> needed) throws IOException {
        assembledRoot(opts, source, into);
        for (String conf : needed) {
            if (!Files.exists(into.resolve(conf))) {
                Files.copy(confs.resolve(conf), into.resolve(conf));
            }
        }
        return into;
    }

    void run() throws Exception {
        int players = Integer.parseInt(opts.getOrDefault("players", "2000"));
        double rate = Double.parseDouble(opts.getOrDefault("rate", "4"));
        long settle = Long.parseLong(opts.getOrDefault("settle", "60"));
        long window = Long.parseLong(opts.getOrDefault("window", "120"));
        int windowCount = Integer.parseInt(opts.getOrDefault("windows", "1"));
        double crowding = Double.parseDouble(opts.getOrDefault("crowding", "1.3"));
        String mixSpec = opts.getOrDefault("mix", Mix.DEFAULT);
        // Accounts for clients the bench does not drive, a real client's (docs/real-client.md): seeded into the first
        // world as admins at --guest-at, else at its first player's start, and never logged in by the bench.
        List<String> guests = opts.containsKey("guests") ? List.of(opts.get("guests").split(",")) : List.of();
        int[] guestAt = opts.containsKey("guest-at")
                ? java.util.Arrays.stream(opts.get("guest-at").split(",")).mapToInt(Integer::parseInt).toArray() : null;
        Path holdFile = opts.containsKey("hold-file") ? Path.of(opts.get("hold-file")) : null;
        Path stillFile = opts.containsKey("still-file") ? Path.of(opts.get("still-file")) : null;
        // Ports: from --port up, or the first free ones of 43300 to 43349, each checked unbound before the servers start
        // and owned by the JVM that was given it before any client connects.
        int[] portRange = opts.containsKey("port") ? new int[] {Integer.parseInt(opts.get("port")), Integer.parseInt(opts.get("port")) + 99}
                : new int[] {43300, 43349};
        java.util.Set<Integer> usedPorts = new java.util.HashSet<>();
        List<String[]> specs = new ArrayList<>();
        for (String r : opts.getOrDefault("realms", "authentic=uranium.conf:1").split(",")) {
            String[] kv = r.trim().split("[=:]");
            specs.add(kv);
        }
        Path root = linkedRoot(opts, Path.of(opts.get("data-root")).toAbsolutePath(), out.resolve("root"),
                Path.of(opts.getOrDefault("conf-dir", System.getProperty("user.home") + "/projects/openrsc/fastrsc-reference/server")),
                specs.stream().map(s -> s[1]).toList());
        String hash = BCrypt.hashpw(PASSWORD, BCrypt.gensalt(10, fastrsc.server.rng.Streams.seeded(1).stream("bcrypt-salt", 0)));
        List<Realm> realms = new ArrayList<>();
        List<World> worlds = new ArrayList<>();
        int number = 1;
        for (String[] s : specs) {
            String realmName = s[0];
            String conf = s[1];
            int count = Integer.parseInt(s[2]);
            ServerConfig config = ConfigParser.parse(ConfSettings.empty().read(root.resolve("connections.conf")).read(root.resolve(conf)),
                    root, conf);
            long t0 = System.nanoTime();
            WorldImage image = WorldImage.build(root, config);
            Atlas atlas = new Atlas(image);
            log(realmName + " (" + conf + "): atlas in " + (System.nanoTime() - t0) / 1_000_000 + " ms\n" + atlas.summary());
            SkillTable skills = SkillTable.of(config);
            Kit kit = new Kit(image.definitions(), skills, config.custom().wantEquipmentTab(), config.game().wantFatigue());
            NpcDef banker = image.definitions().npc(95);
            int bankerCommand = banker == null ? 0 : "bank".equalsIgnoreCase(banker.command1()) ? 1 : "bank".equalsIgnoreCase(banker.command2()) ? 2 : 0;
            Population.Rules rules = new Population.Rules(atlas, skills, kit.stackable(), config.bank().wantBankNotes(),
                    config.custom().wantDropX(), config.bank().rightClickBank(), config.custom().batchProgression(),
                    config.bank().wantCustomBanks(), bankerCommand, Wire.limitations(image.definitions(), skills.count()));
            String heap = opts.getOrDefault("server-heap-" + realmName, opts.getOrDefault("server-heap", count > 1 ? "5g" : "2g"));
            Realm realm = new Realm(realmName, conf, count, heap, config, rules, kit, new Mix(mixSpec, crowding, atlas));
            realms.add(realm);
            for (int w = 0; w < count; w++, number++) {
                String base = conf.substring(conf.startsWith("rsc") ? 3 : 0, conf.indexOf('.'));
                String name = Character.toUpperCase(base.charAt(0)) + base.substring(1) + number;
                int port = freePort(portRange[0], portRange[1], usedPorts);
                usedPorts.add(port);
                Servers.World def = new Servers.World(number, name, realmName, conf, port);
                List<Mix.Plan> plans = realm.mix().plans(players, number);
                List<CharacterRow> rows = new ArrayList<>();
                for (int i = 0; i < players; i++) {
                    rows.add(kit.row(account(number, i), hash, plans.get(i), number * 1_000_003L + i));
                }
                if (w == 0) {
                    for (String g : guests) {
                        rows.add(guest(kit.row(g, hash, plans.getFirst(), g.hashCode()), guestAt));
                    }
                }
                worlds.add(new World(def, realm, plans, rows));
                if (w == 0) {
                    log(name + "'s plans:\n" + Mix.summary(plans));
                }
            }
        }
        Files.writeString(out.resolve("run.txt"), "args " + opts + "\ncpus " + cpus + "\nstart " + box() + "\n");
        boolean reference = opts.getOrDefault("kind", "deployment").equals("reference");
        if (reference && worlds.size() != 1) {
            throw new IllegalArgumentException("the reference runs one world a JVM: --realms <realm>=<conf>:1");
        }
        checkMemory("before the database");
        io.zonky.test.db.postgres.embedded.EmbeddedPostgres pg = null;
        MariadbServer mariadb = null;
        Db db;
        List<Servers.Launched> jvms = new ArrayList<>();
        try {
            long t0 = System.nanoTime();
            if (reference) {
                // Upstream on MariaDB with its own schema, as its live servers run (PersistServers, MariadbServer).
                World w = worlds.getFirst();
                int dbPort = freePort(portRange[0], portRange[1], usedPorts);
                usedPorts.add(dbPort);
                int wsPort = freePort(portRange[0], portRange[1], usedPorts);
                usedPorts.add(wsPort);
                mariadb = MariadbServer.start(out.resolve("mariadb"), dbPort, opts.getOrDefault("db-memory", "1G"));
                if (cpus != null) {
                    Servers.pin(mariadb.pid(), cpus);
                }
                String dbName = PersistServers.dbName(root.resolve(w.def().conf()));
                mariadb.createUpstreamSchema(dbName, root.resolve("database"));
                try (Connection c = mariadb.connect(dbName)) {
                    UpstreamSeed.seed(c, w.rows(), w.realm().rules().skills());
                }
                db = mariadbDb(mariadb);
                log("seeded " + players + " accounts into MariaDB in " + (System.nanoTime() - t0) / 1_000_000 + " ms");
                jvms.add(Servers.reference(opts, out, w.realm().name(), root, w.def(), wsPort, dbPort, w.realm().heap(), cpus));
            } else {
                pg = Servers.postgres(opts, out.resolve("pg"), cpus);
                String url = pg.getJdbcUrl("postgres", "postgres");
                db = postgresDb(url, Servers.postmaster(pg));
                fastrsc.backbone.Database.open(fastrsc.backbone.Database.Config.of(url, "postgres", "", "bench seed")).close();
                List<Seed.Accounts> accounts = new ArrayList<>();
                for (World w : worlds) {
                    accounts.add(new Seed.Accounts(w.def().realm(), w.rows()));
                }
                Seed.postgres(url, "postgres", accounts, 6);
                vacuum(url);
                log("seeded " + worlds.size() * players + " accounts in " + (System.nanoTime() - t0) / 1_000_000 + " ms");
                boolean memoryBus = opts.containsKey("memory-bus");
                for (Realm r : realms) {
                    List<Servers.World> mine = worlds.stream().filter(w -> w.realm() == r).map(World::def).toList();
                    checkMemory("before " + r.name());
                    jvms.add(Servers.deployment(opts, out, r.name(), root, url, mine, r.heap(), cpus, memoryBus));
                }
            }
            for (World w : worlds) {
                Servers.Launched owner = null;
                for (int k = 0; k < realms.size(); k++) {
                    if (realms.get(k) == w.realm()) {
                        owner = jvms.get(k);
                    }
                }
                awaitPort(jvms, owner, w.def().port(), 900);
            }
            log("servers up: " + jvms.stream().map(j -> j.name() + " " + j.pid()).toList());
            Thread.sleep(5000);
            RsaKeys keys = RsaKeys.load(root);
            Map<World, Population> pops = new LinkedHashMap<>();
            for (World w : worlds) {
                pops.put(w, new Population("127.0.0.1", w.def().port(), PASSWORD, 10010, keys.exponent(), keys.modulus(), w.realm().rules(), null));
            }
            Probe probe = new Probe(jvms, db, pops, opts.containsKey("pg-statements"));
            probe.window("idle", 20, out);
            List<Thread> ramps = new ArrayList<>();
            for (var e : pops.entrySet()) {
                World w = e.getKey();
                Population pop = e.getValue();
                ramps.add(Thread.ofPlatform().name("ramp " + w.def().name()).start(() -> {
                    long start = System.nanoTime();
                    try {
                        for (int i = 0; i < players && !pop.stopping(); i++) {
                            pop.add(new Client(pop, account(w.def().number(), i), i, w.plans().get(i), w.rows().get(i).maxLevel(), i));
                            long due = start + (long) ((i + 1) * 1e9 / rate);
                            long wait = (due - System.nanoTime()) / 1_000_000;
                            if (wait > 0) {
                                Thread.sleep(wait);
                            }
                        }
                    } catch (InterruptedException ex) {
                        Thread.currentThread().interrupt();
                    }
                }));
            }
            boolean aborted = false;
            while (ramps.stream().anyMatch(Thread::isAlive)) {
                Thread.sleep(5000);
                if (Bench.cgroupMemory() > memoryLimit) {
                    log("memory " + cgroupMemory() + " past the limit during the ramp: stopping");
                    aborted = true;
                    break;
                }
                logProgress(pops);
            }
            long deadline = System.nanoTime() + 900_000_000_000L;
            while (!aborted && pops.values().stream().anyMatch(p -> p.online() < players * 0.99) && System.nanoTime() < deadline) {
                Thread.sleep(5000);
                logProgress(pops);
                if (cgroupMemory() > memoryLimit) {
                    aborted = true;
                }
            }
            if (!aborted && holdFile != null) {
                log("all in; holding until " + holdFile + " exists");
                boolean still = false;
                for (int s = 1; !Files.exists(holdFile) && cgroupMemory() <= memoryLimit; s++) {
                    Thread.sleep(1000);
                    if (!still && stillFile != null && Files.exists(stillFile)) {
                        pops.values().forEach(Population::standStill);
                        still = true;
                        log("standing still");
                    }
                    if (s % 30 == 0) {
                        logProgress(pops);
                    }
                }
                log("hold released");
            }
            if (!aborted) {
                log("all in; settling " + settle + " s");
                Thread.sleep(settle * 1000);
                for (int i = 0; i < windowCount && cgroupMemory() <= memoryLimit; i++) {
                    probe.window("w" + i, window, out);
                }
            }
            for (var e : pops.entrySet()) {
                Population p = e.getValue();
                log(e.getKey().def().name() + ": logins " + p.logins + " (mean " + (p.logins.get() == 0 ? 0 : p.loginNanos.get() / p.logins.get() / 1_000_000)
                        + " ms, max " + p.loginMaxNanos.get() / 1_000_000 + " ms), refused " + p.refusals() + ", unanswered " + p.unanswered
                        + ", disconnects " + p.disconnects + ", errors " + p.errors);
            }
            for (Population p : pops.values()) {
                Thread.ofVirtual().start(() -> {
                    try {
                        p.stop(60_000);
                    } catch (InterruptedException ex) {
                        Thread.currentThread().interrupt();
                    }
                });
            }
            Thread.sleep(20_000);
        } finally {
            List<String> stops = new ArrayList<>();
            for (Servers.Launched j : jvms) {
                stops.add(j.name() + "\t" + j.stop());
            }
            Files.write(out.resolve("stops.tsv"), stops);
            if (pg != null) {
                pg.close();
            }
            if (mariadb != null) {
                mariadb.close();
                deleteTree(out.resolve("mariadb"));
            }
            Files.writeString(out.resolve("run.txt"), "end " + box() + "\n", java.nio.file.StandardOpenOption.APPEND);
        }
    }

    private static void deleteTree(Path dir) throws IOException {
        if (!Files.exists(dir)) {
            return;
        }
        try (var walk = Files.walk(dir)) {
            for (Path p : walk.sorted(java.util.Comparator.reverseOrder()).toList()) {
                Files.deleteIfExists(p);
            }
        }
    }

    /** {@code row} as an admin (group 1), at {@code at} when given. */
    static CharacterRow guest(CharacterRow r, int[] at) {
        return new CharacterRow(r.id(), r.username(), r.password(), 1, at == null ? r.x() : at[0], at == null ? r.y() : at[1],
                r.createdAt(), r.lastLogin(), r.lastIp(), r.fatigue(), r.combatStyle(), r.questPoints(), r.level(), r.maxLevel(), r.xp(),
                r.inventory(), r.equipment(), r.bank(), r.cache(), r.quests(), r.kills(), r.appearance(), r.counts(), r.settings(),
                r.ironMan(), r.friends(), r.ignores(), r.presets());
    }

    static String account(int world, int i) {
        return "w" + world + "p" + i;
    }

    private static void vacuum(String url) throws Exception {
        try (Connection c = java.sql.DriverManager.getConnection(url, "postgres", ""); Statement s = c.createStatement()) {
            s.execute("VACUUM ANALYZE");
            s.execute("CHECKPOINT");
        }
    }

    private void logProgress(Map<World, Population> pops) {
        StringBuilder b = new StringBuilder("online");
        for (var e : pops.entrySet()) {
            b.append(' ').append(e.getKey().def().name()).append('=').append(e.getValue().online()).append('/').append(e.getValue().started());
        }
        log(b + ", memory " + cgroupMemory() / (1 << 20) + " MB, " + loadavg());
    }

    private void checkMemory(String at) {
        long m = cgroupMemory();
        if (m > memoryLimit) {
            throw new IllegalStateException("memory " + m + " past the limit " + at);
        }
    }

    /**
     * The measurements around a window: per JVM its CPU and resident memory, Postgres's CPU, memory and I/O, this JVM's
     * CPU, the box's load and the cgroup's memory, and per world what its clients received and did.
     */
    static final class Probe {
        private final List<Servers.Launched> jvms;
        private final long postmaster;
        private final Db db;
        private final Map<World, Population> pops;
        /** Whether each window's statements are written (--pg-statements): calls, rows and time per statement. */
        private final boolean statements;

        Probe(List<Servers.Launched> jvms, Db db, Map<World, Population> pops, boolean statements) {
            this.jvms = jvms;
            this.postmaster = db.pid();
            this.db = db;
            this.pops = pops;
            this.statements = statements;
        }

        void window(String name, long seconds, Path out) throws Exception {
            long[] cpu0 = new long[jvms.size()];
            for (int i = 0; i < jvms.size(); i++) {
                cpu0[i] = cpuTicks(jvms.get(i).pid(), false);
            }
            long pgCpu0 = cpuTicks(postmaster, true);
            long selfCpu0 = cpuTicks(ProcessHandle.current().pid(), false);
            long[] pg0 = db.stats();
            if (statements) {
                db.resetStatements();
            }
            Map<World, long[]> view0 = new LinkedHashMap<>();
            pops.forEach((w, p) -> view0.put(w, p.inView()));
            Map<World, Long> bytes0 = new LinkedHashMap<>();
            Map<World, Long> logins0 = new LinkedHashMap<>();
            pops.forEach((w, p) -> logins0.put(w, p.logins.get()));
            Map<World, Map<String, Long>> acts0 = new LinkedHashMap<>();
            pops.forEach((w, p) -> {
                bytes0.put(w, p.bytesIn.sum());
                acts0.put(w, p.actions());
            });
            Map<String, long[]> sched0 = threads();
            String box0 = box();
            long from = System.currentTimeMillis();
            Thread.sleep(seconds * 1000);
            long to = System.currentTimeMillis();
            double s = (to - from) / 1000.0;
            String box1 = box();
            List<String> sched = new ArrayList<>();
            threads().forEach((k, v) -> {
                long[] a = sched0.get(k);
                if (a != null && v[0] > a[0]) {
                    sched.add(name + "\t" + k + "\t" + (v[0] - a[0]) + "\t" + (v[1] - a[1]));
                }
            });
            append(out.resolve("schedstat.tsv"), sched);
            List<String> procs = new ArrayList<>();
            for (int i = 0; i < jvms.size(); i++) {
                long pid = jvms.get(i).pid();
                procs.add(name + "\t" + jvms.get(i).name() + "\t" + f((cpuTicks(pid, false) - cpu0[i]) / 100.0 / s) + "\t" + rssKb(pid) / 1024);
            }
            long[] pg1 = db.stats();
            procs.add(name + "\t" + db.name() + "\t" + f((cpuTicks(postmaster, true) - pgCpu0) / 100.0 / s) + "\t" + pssKb(postmaster) / 1024);
            procs.add(name + "\tgenerator\t" + f((cpuTicks(ProcessHandle.current().pid(), false) - selfCpu0) / 100.0 / s) + "\t"
                    + rssKb(ProcessHandle.current().pid()) / 1024);
            append(out.resolve("processes.tsv"), procs);
            if (statements) {
                List<String> st = new ArrayList<>();
                for (String l : db.statements()) {
                    st.add(name + "\t" + f(s) + "\t" + l);
                }
                append(out.resolve("statements.tsv"), st);
            }
            append(out.resolve("postgres.tsv"), List.of(name + "\t" + f(s) + "\t" + (pg1[0] - pg0[0]) + "\t" + (pg1[1] - pg0[1]) + "\t"
                    + (pg1[2] - pg0[2]) + "\t" + (pg1[3] - pg0[3]) + "\t" + (pg1[4] - pg0[4]) + "\t" + (pg1[5] - pg0[5])));
            List<String> lines = new ArrayList<>();
            List<String> acts = new ArrayList<>();
            pops.forEach((w, p) -> {
                lines.add(name + "\t" + w.def().name() + "\t" + w.realm().name() + "\t" + from + "\t" + to + "\t" + p.online() + "\t"
                        + (p.bytesIn.sum() - bytes0.get(w)) + "\t" + w.realm().config().game().gameTick() + "\t"
                        + (p.logins.get() - logins0.get(w)));
                Map<String, Long> before = acts0.get(w);
                p.actions().forEach((k, v) -> acts.add(name + "\t" + w.def().name() + "\t" + k + "\t" + (v - before.getOrDefault(k, 0L))));
            });
            append(out.resolve("windows.tsv"), lines);
            List<String> views = new ArrayList<>();
            pops.forEach((w, p) -> {
                long[] a = p.inView();
                long[] b0 = view0.get(w);
                StringBuilder vb = new StringBuilder(name + "\t" + w.def().name());
                for (int i = 0; i < a.length; i++) {
                    vb.append('\t').append(a[i] - b0[i]);
                }
                views.add(vb.toString());
            });
            append(out.resolve("inview.tsv"), views);
            append(out.resolve("actions.tsv"), acts);
            List<String> msgs = new ArrayList<>();
            for (var e : pops.entrySet()) {
                for (var m : e.getValue().topMessages(40)) {
                    msgs.add(name + "\t" + e.getKey().def().name() + "\t" + m.getValue() + "\t" + m.getKey());
                }
                break;
            }
            append(out.resolve("messages.tsv"), msgs);
            append(out.resolve("box.tsv"), List.of(name + "\t" + box0 + "\t" + box1));
            log("window " + name + ": " + procs + " " + lines);
        }

        /**
         * Every thread of each JVM, keyed by JVM and thread id: the nanoseconds it ran and waited on a run queue
         * ({@code /proc/<pid>/task/<tid>/schedstat}). The report names the threads from the recording's thread ids, as a
         * long thread name's comm is cut to its first and last characters.
         */
        private Map<String, long[]> threads() {
            Map<String, long[]> out = new LinkedHashMap<>();
            for (Servers.Launched j : jvms) {
                java.io.File[] tasks = new java.io.File("/proc/" + j.pid() + "/task").listFiles();
                if (tasks == null) {
                    continue;
                }
                for (java.io.File t : tasks) {
                    try {
                        String[] f = Files.readString(t.toPath().resolve("schedstat")).trim().split(" ");
                        out.put(j.name() + "\t" + t.getName(), new long[] {Long.parseLong(f[0]), Long.parseLong(f[1])});
                    } catch (IOException | RuntimeException e) {
                        // gone
                    }
                }
            }
            return out;
        }

    }

    /**
     * The deployment's database for the probe: its process (CPU with its children, PSS) and six counters, each a total
     * since it started: log bytes (Postgres's WAL, InnoDB's redo), bytes written and read, commits, rows inserted, rows
     * updated or deleted.
     */
    interface Db {
        String name();

        long pid();

        long[] stats();

        /** Starts counting statements afresh, where the database counts them. */
        default void resetStatements() {}

        /** The statements run since the reset, the most called first: calls, rows, ms executing, the query. */
        default List<String> statements() {
            return List.of();
        }
    }

    static Db postgresDb(String url, long postmaster) {
        return new Db() {
            public String name() {
                return "postgres";
            }

            public long pid() {
                return postmaster;
            }

            public void resetStatements() {
                try (Connection c = java.sql.DriverManager.getConnection(url, "postgres", ""); Statement s = c.createStatement()) {
                    s.execute("CREATE EXTENSION IF NOT EXISTS pg_stat_statements");
                    s.execute("SELECT pg_stat_statements_reset()");
                } catch (Exception e) {
                    log("pg statements: " + e);
                }
            }

            public List<String> statements() {
                List<String> out = new ArrayList<>();
                try (Connection c = java.sql.DriverManager.getConnection(url, "postgres", ""); Statement s = c.createStatement();
                        ResultSet rs = s.executeQuery("SELECT calls, rows, total_exec_time, regexp_replace(query, '\\s+', ' ', 'g')"
                                + " FROM pg_stat_statements ORDER BY calls DESC LIMIT 60")) {
                    while (rs.next()) {
                        out.add(rs.getLong(1) + "\t" + rs.getLong(2) + "\t" + f(rs.getDouble(3)) + "\t" + rs.getString(4));
                    }
                } catch (Exception e) {
                    log("pg statements: " + e);
                }
                return out;
            }

            public long[] stats() {
                try (Connection c = java.sql.DriverManager.getConnection(url, "postgres", ""); Statement s = c.createStatement()) {
                    long[] v = new long[6];
                    try (ResultSet rs = s.executeQuery("SELECT wal_bytes FROM pg_stat_wal")) {
                        rs.next();
                        v[0] = rs.getLong(1);
                    }
                    try (ResultSet rs = s.executeQuery("SELECT coalesce(sum(write_bytes), 0), coalesce(sum(read_bytes), 0) FROM pg_stat_io")) {
                        rs.next();
                        v[1] = rs.getLong(1);
                        v[2] = rs.getLong(2);
                    }
                    try (ResultSet rs = s.executeQuery("SELECT sum(xact_commit), sum(tup_inserted), sum(tup_updated) + sum(tup_deleted)"
                            + " FROM pg_stat_database")) {
                        rs.next();
                        v[3] = rs.getLong(1);
                        v[4] = rs.getLong(2);
                        v[5] = rs.getLong(3);
                    }
                    return v;
                } catch (Exception e) {
                    log("pg stats: " + e);
                    return new long[6];
                }
            }
        };
    }

    /** MariaDB's {@code SHOW GLOBAL STATUS}: the redo log, InnoDB's data written and read, commits and its row counts. */
    static Db mariadbDb(MariadbServer m) {
        return new Db() {
            public String name() {
                return "mariadb";
            }

            public long pid() {
                return m.pid();
            }

            public long[] stats() {
                try {
                    Map<String, Long> st = m.status();
                    return new long[] {st.getOrDefault("Innodb_os_log_written", 0L), st.getOrDefault("Innodb_data_written", 0L),
                        st.getOrDefault("Innodb_data_read", 0L), st.getOrDefault("Handler_commit", 0L),
                        st.getOrDefault("Innodb_rows_inserted", 0L),
                        st.getOrDefault("Innodb_rows_updated", 0L) + st.getOrDefault("Innodb_rows_deleted", 0L)};
                } catch (Exception e) {
                    log("mariadb stats: " + e);
                    return new long[6];
                }
            }
        };
    }

    private static void append(Path f, List<String> lines) throws IOException {
        Files.write(f, lines, java.nio.file.StandardOpenOption.CREATE, java.nio.file.StandardOpenOption.APPEND);
    }

    private static String f(double v) {
        return String.format("%.3f", v);
    }

    /** The box's load average and the cgroup's memory. */
    static String box() {
        return loadavg() + "\tmemory.current " + cgroupMemory() / (1 << 20) + " MB";
    }

    static String loadavg() {
        try {
            String[] f = Files.readString(Path.of("/proc/loadavg")).trim().split("\\s+");
            return "load " + f[0] + " " + f[1] + " " + f[2];
        } catch (IOException e) {
            return "load ?";
        }
    }

    static long cgroupMemory() {
        try {
            return Long.parseLong(Files.readString(Path.of("/sys/fs/cgroup/memory.current")).trim());
        } catch (IOException | NumberFormatException e) {
            return 0;
        }
    }

    /** VmRSS of the process, kB. */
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

    /** The proportional set of a process and its descendants, kB: shared memory (Postgres's buffers) counted once. */
    static long pssKb(long pid) {
        long total = 0;
        for (long p : tree(pid)) {
            try {
                for (String l : Files.readAllLines(Path.of("/proc/" + p + "/smaps_rollup"))) {
                    if (l.startsWith("Pss:")) {
                        total += Long.parseLong(l.replaceAll("[^0-9]", ""));
                    }
                }
            } catch (IOException e) {
                // gone
            }
        }
        return total;
    }

    /**
     * utime + stime of the process, in clock ticks; with {@code children}, its descendants' too and the reaped
     * children's (cutime + cstime), as Postgres's backends come and go.
     */
    static long cpuTicks(long pid, boolean children) {
        long total = 0;
        for (long p : children ? tree(pid) : List.of(pid)) {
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

    /**
     * Waits for {@code port} to be listened on by {@code owner}'s process, which a connection alone cannot tell: another
     * session's server on the port would take this bench's clients. Throws if another process holds it, or a JVM exits.
     */
    private static void awaitPort(List<Servers.Launched> jvms, Servers.Launched owner, int port, int seconds) throws Exception {
        long deadline = System.nanoTime() + seconds * 1_000_000_000L;
        while (System.nanoTime() < deadline) {
            for (Servers.Launched j : jvms) {
                if (!j.process().isAlive()) {
                    throw new IllegalStateException(j.name() + " exited with " + j.process().exitValue());
                }
            }
            long holder = listener(port);
            if (holder == owner.pid()) {
                return;
            }
            if (holder > 0) {
                throw new IllegalStateException("port " + port + " is held by pid " + holder + ", not " + owner.name() + "'s " + owner.pid());
            }
            Thread.sleep(500);
        }
        throw new IllegalStateException(owner.name() + " never listened on " + port);
    }

    /** The first port from {@code from} to {@code to} that nothing listens on and this process can bind, not in {@code taken}. */
    static int freePort(int from, int to, java.util.Set<Integer> taken) throws IOException {
        for (int p = from; p <= to; p++) {
            if (taken.contains(p) || listener(p) != 0) {
                continue;
            }
            try (java.net.ServerSocket s = new java.net.ServerSocket()) {
                s.bind(new InetSocketAddress(p));
                return p;
            } catch (IOException e) {
                // taken meanwhile
            }
        }
        throw new IOException("no free port from " + from + " to " + to);
    }

    /**
     * The pid of the process with a socket listening on {@code port} (any address), from {@code /proc/net/tcp} and
     * {@code tcp6} and each process's descriptors; 0 when nothing listens, -1 when something does that no readable
     * process holds.
     */
    static long listener(int port) throws IOException {
        java.util.Set<String> inodes = new java.util.HashSet<>();
        for (String table : List.of("/proc/net/tcp", "/proc/net/tcp6")) {
            Path t = Path.of(table);
            if (!Files.exists(t)) {
                continue;
            }
            for (String line : Files.readAllLines(t)) {
                String[] f = line.trim().split("\\s+");
                if (f.length < 10 || !f[3].equals("0A")) {
                    continue;
                }
                String local = f[1];
                int at = local.lastIndexOf(':');
                if (at > 0 && Integer.parseInt(local.substring(at + 1), 16) == port) {
                    inodes.add("socket:[" + f[9] + "]");
                }
            }
        }
        if (inodes.isEmpty()) {
            return 0;
        }
        try (var procs = Files.list(Path.of("/proc"))) {
            for (Path proc : procs.toList()) {
                String name = proc.getFileName().toString();
                if (!name.chars().allMatch(Character::isDigit)) {
                    continue;
                }
                try (var fds = Files.list(proc.resolve("fd"))) {
                    for (Path fd : fds.toList()) {
                        try {
                            if (inodes.contains(Files.readSymbolicLink(fd).toString())) {
                                return Long.parseLong(name);
                            }
                        } catch (IOException e) {
                            // closed meanwhile
                        }
                    }
                } catch (IOException | SecurityException e) {
                    // not ours to read, or gone
                }
            }
        }
        return -1;
    }

    static void log(String line) {
        System.out.println(Instant.now() + " " + line);
    }
}
