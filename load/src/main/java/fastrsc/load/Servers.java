package fastrsc.load;

import java.io.IOException;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.List;
import java.util.Map;
import java.util.concurrent.TimeUnit;

/**
 * The servers under load: one Postgres for the deployment, and one JVM per realm booting its worlds with
 * {@code fastrsc.backbone.Main}. Each JVM has an explicit heap, generational ZGC, compact object headers (design §5) and
 * a flight recording of the run (execution samples every 10 ms, each thread's allocation every second). Given a CPU
 * list, the JVMs start under {@code taskset} and Postgres's processes are moved onto it once up; the processes it forks
 * later inherit it.
 */
final class Servers {

    private Servers() {}

    /** A server running, how to find its memory, and how to stop it. */
    record Launched(String name, Process process) {
        long pid() {
            return process.pid();
        }

        /** SIGTERM, which the server's shutdown hook answers with everyone's save. */
        long stop() throws Exception {
            long t0 = System.nanoTime();
            process.destroy();
            if (!process.waitFor(600, TimeUnit.SECONDS)) {
                Bench.log(name + " did not stop in 600 s: killed");
                process.destroyForcibly().waitFor();
            }
            long ms = (System.nanoTime() - t0) / 1_000_000;
            Bench.log(name + " exited with " + process.exitValue() + " after " + ms + " ms");
            return ms;
        }
    }

    /**
     * The deployment's Postgres: embedded, its data under {@code dir}, settings as {@code deploy/postgresql.conf}'s. pglz
     * stands in for its lz4, which zonky's binaries are built without: about lz4's WAL, at more of Postgres's CPU
     * (docs/schema.md §3.3).
     */
    static io.zonky.test.db.postgres.embedded.EmbeddedPostgres postgres(Map<String, String> opts, Path dir, String cpus) throws Exception {
        var builder = io.zonky.test.db.postgres.embedded.EmbeddedPostgres.builder();
        if (opts.containsKey("pg-statements")) {
            builder.setServerConfig("shared_preload_libraries", "pg_stat_statements");
        }
        var pg = builder
                .setDataDirectory(dir).setCleanDataDirectory(true)
                .setServerConfig("shared_buffers", opts.getOrDefault("pg-shared-buffers", "512MB"))
                .setServerConfig("max_connections", "120")
                .setServerConfig("work_mem", "4MB")
                .setServerConfig("max_wal_size", "4GB")
                .setServerConfig("checkpoint_timeout", "15min")
                .setServerConfig("wal_compression", "pglz")
                .setServerConfig("default_toast_compression", "pglz")
                .setServerConfig("synchronous_commit", opts.getOrDefault("pg-synchronous-commit", "on"))
                .setServerConfig("track_io_timing", "on")
                .setServerConfig("track_wal_io_timing", "on")
                .start();
        if (cpus != null) {
            pin(postmaster(pg), cpus);
        }
        return pg;
    }

    /** The postmaster's pid: the parent of the backends, read from {@code postmaster.pid}'s first line. */
    static long postmaster(io.zonky.test.db.postgres.embedded.EmbeddedPostgres pg) throws IOException {
        try (var c = pg.getPostgresDatabase().getConnection(); var s = c.createStatement();
                var rs = s.executeQuery("SELECT setting FROM pg_settings WHERE name = 'data_directory'")) {
            rs.next();
            return Long.parseLong(Files.readAllLines(Path.of(rs.getString(1)).resolve("postmaster.pid")).getFirst().trim());
        } catch (java.sql.SQLException e) {
            throw new IOException(e);
        }
    }

    /** Every thread of the process and of its descendants onto {@code cpus}. */
    static void pin(long pid, String cpus) throws Exception {
        List<Long> all = new ArrayList<>();
        all.add(pid);
        ProcessHandle.of(pid).ifPresent(h -> h.descendants().forEach(d -> all.add(d.pid())));
        for (long p : all) {
            new ProcessBuilder("taskset", "-a", "-cp", cpus, Long.toString(p)).redirectErrorStream(true)
                    .redirectOutput(ProcessBuilder.Redirect.DISCARD).start().waitFor();
        }
    }

    static List<String> jvm(Map<String, String> opts, Path jfr, String heap, String cpus) {
        List<String> cmd = new ArrayList<>();
        if (cpus != null) {
            cmd.addAll(List.of("taskset", "-c", cpus));
        }
        cmd.addAll(List.of(ProcessHandle.current().info().command().orElse("java"),
                "-Xms" + heap, "-Xmx" + heap, "-XX:+UseZGC", "-XX:+UseCompactObjectHeaders",
                // The repository on the data volume beside the recording, the root disk being nearly full.
                "-XX:FlightRecorderOptions=repository=" + jfr.resolveSibling(jfr.getFileName() + ".repo"),
                "-XX:StartFlightRecording=filename=" + jfr + ",settings=default,dumponexit=true,maxsize=6g,"
                        + "jdk.ExecutionSample#period=10ms,jdk.ThreadAllocationStatistics#period=1s",
                "--enable-native-access=ALL-UNNAMED", "--add-exports", "java.base/jdk.internal.vm=ALL-UNNAMED"));
        String extra = opts.get("server-jvm");
        if (extra != null && !extra.isBlank()) {
            cmd.addAll(List.of(extra.trim().split("\\s+")));
        }
        return cmd;
    }

    /** One world of a deployment file. */
    record World(int number, String name, String realm, String conf, int port) {}

    /**
     * {@code fastrsc.backbone.Main} on a deployment file of its own: the given worlds on the deployment's database and
     * Postgres's bus (more than one JVM shares the deployment).
     */
    static Launched deployment(Map<String, String> opts, Path out, String name, Path root, String url, List<World> worlds,
            String heap, String cpus, boolean memoryBus) throws IOException {
        List<String> lines = new ArrayList<>(List.of(
                "database.url = " + url,
                "database.user = postgres",
                "database.pool = " + opts.getOrDefault("pool", Integer.toString(Math.max(8, 4 * worlds.size()))),
                "bus = " + (memoryBus ? "memory" : "postgres"),
                "expiry_seconds = 60",
                "heartbeat_seconds = 5",
                "bus_retention_minutes = 60",
                "realms = authentic, cabbage"));
        for (World w : worlds) {
            String at = "world." + w.number() + ".";
            // --feed-token <file>: each world's feed on, on 127.0.0.1 at --feed-port (44000) plus its number.
            String feed = opts.containsKey("feed-token") ? ", world_feed=" + (Integer.parseInt(opts.getOrDefault("feed-port", "44000"))
                    + w.number()) + ", world_feed_token_file=" + Path.of(opts.get("feed-token")).toAbsolutePath() : "";
            lines.addAll(List.of(at + "name = " + w.name(), at + "realm = " + w.realm(), at + "data_root = " + root,
                    at + "conf = " + w.conf(), at + "overrides = server_port=" + w.port() + feed, at + "take_over = true",
                    at + "store_lanes = " + opts.getOrDefault("store-lanes", "8"), at + "log_dir = " + out.resolve("logs-" + w.name())));
        }
        lines.add("");
        Path props = out.resolve(name + ".properties");
        Files.write(props, lines);
        List<String> cmd = jvm(opts, out.resolve(name + ".jfr"), heap, cpus);
        cmd.addAll(List.of("-cp", Path.of(opts.get("jar")).toAbsolutePath().toString(), "fastrsc.backbone.Main", props.toString()));
        Bench.log("starting " + String.join(" ", cmd));
        Process p = new ProcessBuilder(cmd).directory(root.toFile()).redirectErrorStream(true)
                .redirectOutput(out.resolve(name + ".out").toFile()).start();
        return new Launched(name, p);
    }

    /**
     * The reference's tick, a call of {@code Server.run} holding an NPC pass (Server.java:695-770), and the phases it
     * benches once a tick, traced as methods without stacks: a tick is a poll that holds an NPC pass. Tracing
     * {@code Server.bench} would flood the recording with every event and packet it also times (GameTickEvent.java:44,
     * Player.java:2474-2483).
     */
    static final String REFERENCE_TICK = "com.openrsc.server.Server::run";
    static final String[] REFERENCE_PHASES = {
        "com.openrsc.server.event.rsc.handler.GameEventHandler::processNonPlayerEvents",
        "com.openrsc.server.GameStateUpdater::processNpcs",
        "com.openrsc.server.GameStateUpdater::executePidlessCatching",
        "com.openrsc.server.model.world.World::processGlobalMessageQueue",
        "com.openrsc.server.GameStateUpdater::doCleanup",
    };

    /**
     * The reference jar (upstream with the harness's patches, off live) run live, {@code com.openrsc.server.Server
     * <conf>} in a data root of its own: the stock conf with its two ports moved, and {@code connections.conf} naming
     * MySQL on the bench's MariaDB, as upstream's live servers run.
     */
    static Launched reference(Map<String, String> opts, Path out, String name, Path source, World w, int wsPort, int dbPort,
            String heap, String cpus) throws IOException {
        Path root = out.resolve("refroot");
        Files.createDirectories(root);
        try (var entries = Files.list(source)) {
            for (Path e : entries.toList()) {
                String n = e.getFileName().toString();
                if (List.of("logs", "ipbans.txt", "ipmutes.txt", "inc", "avatars").contains(n) || Files.exists(root.resolve(n))) {
                    continue;
                }
                if (n.equals(w.conf())) {
                    Files.writeString(root.resolve(n), Files.readString(e)
                            .replaceAll("(?m)^(\\s*)server_port:.*$", "$1server_port: " + w.port())
                            .replaceAll("(?m)^(\\s*)ws_server_port:.*$", "$1ws_server_port: " + wsPort));
                } else if (n.equals("connections.conf")) {
                    Files.writeString(root.resolve(n), Files.readString(e).replaceAll("(?m)^db_type:.*$", "db_type: mysql")
                            .replaceAll("(?m)^(\\s*)db_host:.*$", "$1db_host: 127.0.0.1:" + dbPort)
                            .replaceAll("(?m)^(\\s*)db_user:.*$", "$1db_user: " + MariadbServer.USER));
                } else {
                    Files.createSymbolicLink(root.resolve(n), e);
                }
            }
        }
        List<String> cmd = jvm(opts, out.resolve(name + ".jfr"), heap, cpus);
        StringBuilder trace = new StringBuilder(REFERENCE_TICK);
        for (String ph : REFERENCE_PHASES) {
            trace.append(';').append(ph);
        }
        for (int i = 0; i < cmd.size(); i++) {
            if (cmd.get(i).startsWith("-XX:StartFlightRecording=")) {
                cmd.set(i, cmd.get(i) + ",jdk.MethodTrace#filter=" + trace + ",jdk.MethodTrace#stackTrace=false");
            }
        }
        cmd.addAll(List.of("-cp", Path.of(opts.get("ref-jar")).toAbsolutePath().toString(), "com.openrsc.server.Server", w.conf()));
        Bench.log("starting " + String.join(" ", cmd));
        Process p = new ProcessBuilder(cmd).directory(root.toFile()).redirectErrorStream(true)
                .redirectOutput(out.resolve(name + ".out").toFile()).start();
        return new Launched(name, p);
    }
}
