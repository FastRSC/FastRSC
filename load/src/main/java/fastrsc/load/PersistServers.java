package fastrsc.load;

import java.io.IOException;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.List;
import java.util.Map;

/**
 * The two servers of the persistence bench, each in a JVM of its own with a flight recording that traces its store's
 * calls (no stacks): the reference on MariaDB, and fastrsc's deployment on Postgres.
 */
final class PersistServers {

    private PersistServers() {}

    /** The reference's store calls and every command its MySQL driver sends, one round trip each. */
    static final String REF_SAVE = "com.openrsc.server.service.PlayerService::savePlayer";
    static final String REF_LOAD = "com.openrsc.server.service.PlayerService::loadPlayer";
    static final String REF_LOGIN = "com.openrsc.server.login.LoginRequest::processInternal";
    static final String REF_ROUND_TRIP = "com.mysql.cj.protocol.a.NativeProtocol::sendCommand";
    static final String REF_TICK = "com.openrsc.server.Server::run";
    static final String REF_NPCS = "com.openrsc.server.GameStateUpdater::processNpcs";

    /** pgjdbc's wait for a round trip's results: one call per round trip. */
    static final String PG_ROUND_TRIP = "org.postgresql.core.v3.QueryExecutorImpl::processResults";
    static final String PG_STORE = "fastrsc.backbone.store.PgCharacterStore";

    static List<String> jvm(Map<String, String> opts, Path out, String trace) {
        String heap = opts.getOrDefault("server-heap", "2g");
        List<String> cmd = new ArrayList<>(List.of(ProcessHandle.current().info().command().orElse("java"),
                "-Xms" + heap, "-Xmx" + heap, "-XX:+UseZGC", "-XX:+UseCompactObjectHeaders",
                "-XX:StartFlightRecording=filename=" + out.resolve("server.jfr") + ",settings=default,dumponexit=true,"
                        + "jdk.ExecutionSample#period=20ms,jdk.ThreadAllocationStatistics#period=1s,"
                        + "jdk.MethodTrace#filter=" + trace + ",jdk.MethodTrace#stackTrace=" + opts.getOrDefault("stacks", "false"),
                "--enable-native-access=ALL-UNNAMED", "--add-exports", "java.base/jdk.internal.vm=ALL-UNNAMED"));
        String extra = opts.get("server-jvm");
        if (extra != null && !extra.isBlank()) {
            cmd.addAll(List.of(extra.trim().split("\\s+")));
        }
        return cmd;
    }

    private static Process start(List<String> cmd, Path out, Path dir) throws IOException {
        PersistBench.log("starting " + String.join(" ", cmd));
        return new ProcessBuilder(cmd).directory(dir.toFile()).redirectErrorStream(true)
                .redirectOutput(out.resolve("server.out").toFile()).start();
    }

    /**
     * The reference jar run live, {@code com.openrsc.server.Server <conf>} in a data root of its own: the stock conf with
     * its two ports moved (and {@code auto_save} when asked), and {@code connections.conf} naming MySQL on the bench's
     * MariaDB, as upstream's live servers run.
     */
    static Process reference(Map<String, String> opts, Path out, Path source, String conf, int port, int dbPort, String autoSave)
            throws IOException {
        Path root = out.resolve("refroot");
        Files.createDirectories(root);
        try (var entries = Files.list(source)) {
            for (Path e : entries.toList()) {
                String name = e.getFileName().toString();
                if (List.of("logs", "ipbans.txt", "ipmutes.txt", "inc", "avatars").contains(name) || Files.exists(root.resolve(name))) {
                    continue;
                }
                if (name.equals(conf)) {
                    String text = Files.readString(e).replaceAll("(?m)^(\\s*)server_port:.*$", "$1server_port: " + port)
                            .replaceAll("(?m)^(\\s*)ws_server_port:.*$", "$1ws_server_port: " + (port + 1));
                    if (autoSave != null) {
                        text = text.replaceAll("(?m)^(\\s*)auto_save:.*$", "$1auto_save: " + autoSave);
                    }
                    Files.writeString(root.resolve(name), text);
                } else if (name.equals("connections.conf")) {
                    String text = Files.readString(e).replaceAll("(?m)^db_type:.*$", "db_type: mysql")
                            .replaceAll("(?m)^(\\s*)db_host:.*$", "$1db_host: 127.0.0.1:" + dbPort)
                            .replaceAll("(?m)^(\\s*)db_user:.*$", "$1db_user: " + MariadbServer.USER);
                    Files.writeString(root.resolve(name), text);
                } else {
                    Files.createSymbolicLink(root.resolve(name), e);
                }
            }
        }
        String trace = String.join(";", REF_SAVE, REF_LOAD, REF_LOGIN, REF_ROUND_TRIP, REF_TICK, REF_NPCS);
        List<String> cmd = jvm(opts, out, trace);
        cmd.addAll(List.of("-cp", Path.of(opts.get("jar")).toAbsolutePath().toString(), "com.openrsc.server.Server", conf));
        return start(cmd, out, root);
    }

    static String dbName(Path conf) throws IOException {
        java.util.regex.Matcher m = java.util.regex.Pattern.compile("(?m)^\\s*db_name:\\s*(\\S+)").matcher(Files.readString(conf));
        return m.find() ? m.group(1) : "preservation";
    }

    /**
     * The store's methods to trace: every transaction, and the calls that tell a save's (its session check), a claim's
     * (the holder's liveness) and a load's (the character read) apart.
     */
    static final String PG_TX = "fastrsc.backbone.Database::transaction";
    static final String PG_CHECK = PG_STORE + "::check";
    static final String PG_ALIVE = PG_STORE + "::alive";
    static final String PG_READ = PG_STORE + "::read";

    /** {@code fastrsc.backbone.Main} on a deployment file: one world, realm authentic, on the bench's Postgres. */
    static Process deployment(Map<String, String> opts, Path out, Path root, String conf, int port, String pgUrl, String autoSave)
            throws Exception {
        Path props = out.resolve("deployment.properties");
        Files.writeString(props, String.join("\n",
                "database.url = " + pgUrl,
                "database.user = postgres",
                "database.pool = " + opts.getOrDefault("pool", "8"),
                "bus = memory",
                "expiry_seconds = 30",
                "heartbeat_seconds = 5",
                "bus_retention_minutes = 60",
                "realms = authentic",
                "world.1.name = Bench",
                "world.1.realm = authentic",
                "world.1.data_root = " + root,
                "world.1.conf = " + conf,
                "world.1.overrides = server_port=" + port + ", server_name=Bench" + (autoSave != null ? ", auto_save=" + autoSave : ""),
                "world.1.take_over = true",
                "world.1.store_lanes = " + opts.getOrDefault("lanes", "8"),
                "world.1.lazy_autosaves = " + opts.getOrDefault("lazy-autosaves", "false"),
                "world.1.log_dir = " + out.resolve("logs"),
                ""));
        Path jar = Path.of(opts.get("jar")).toAbsolutePath();
        String trace = String.join(";", PG_TX, PG_CHECK, PG_ALIVE, PG_READ, PG_ROUND_TRIP);
        if (opts.containsKey("trace-extra")) {
            trace += ";" + opts.get("trace-extra");
        }
        List<String> cmd = jvm(opts, out, trace);
        cmd.addAll(List.of("-cp", jar.toString(), "fastrsc.backbone.Main", props.toString()));
        return start(cmd, out, root);
    }
}
