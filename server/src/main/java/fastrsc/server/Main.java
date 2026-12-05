package fastrsc.server;

import fastrsc.world.config.ConfSettings;
import java.io.IOException;
import java.nio.file.Path;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;

/**
 * A live world. It refuses to boot with the test capability, {@code not_built=stop} or a data root that differs from its
 * manifest ({@link LiveCheck}), exiting 2 as for any setting it cannot boot with.
 *
 * <pre>
 * java -jar fastrsc-server.jar &lt;dataRoot&gt; &lt;conf&gt; [--overrides &lt;file&gt;]... [key=value]...
 * </pre>
 *
 * The data root is upstream's working directory, as {@link DataRootTool} assembles it: {@code connections.conf}, the RSA
 * pair {@code client.pem} and {@code server.pem}, {@code plugins.jar}, and the confs beside them. The world keeps its characters in the Postgres database
 * {@code store_host} and {@code store_database} name, reached as {@code store_user} with the password in
 * {@code store_password_file} ({@link Settings.Store}). Overrides replace whatever the confs set: each
 * {@code --overrides} file in order, then the {@code key=value} arguments in order. An overrides file is a conf read
 * on its own, its lines under the confs' rules ({@code YMLReader}: within the file, the first line to set a key keeps
 * it). {@code metrics_listen} ({@code host:port}, a port, or {@code off}; {@code 127.0.0.1:9460} unless set) is where the
 * JVM's metrics endpoint listens.
 */
public final class Main {

    private Main() {}

    public static void main(String[] args) throws Exception {
        Map<String, String> overrides;
        try {
            overrides = overrides(List.of(args).subList(Math.min(2, args.length), args.length));
        } catch (IllegalArgumentException e) {
            System.err.println(e.getMessage());
            overrides = null;
        }
        if (args.length < 2 || overrides == null) {
            System.err.println("usage: fastrsc-server <dataRoot> <conf> [--overrides <file>]... [key=value]...");
            System.exit(2);
        }
        Path root = Path.of(args[0]);
        java.util.concurrent.atomic.AtomicReference<GameServer> current = new java.util.concurrent.atomic.AtomicReference<>(
                boot(root, args[1], overrides));
        // A SIGTERM saves every player, a deliberate deviation (design §2, U21): upstream registers no shutdown hook.
        Runtime.getRuntime().addShutdownHook(new Thread(() -> {
            GameServer s = current.get();
            // Without a countdown the world closes at once.
            var _ = s.countDownToStop();
            s.close();
        }, "shutdown"));
        String listen = GameServer.confs(root, args[1], overrides).get("metrics_listen").orElse(fastrsc.server.ops.MetricsEndpoint.DEFAULT);
        try {
            if (fastrsc.server.ops.MetricsEndpoint.start(listen) != null) {
                System.out.println("metrics on " + listen + "/metrics");
            }
        } catch (IOException | IllegalArgumentException e) {
            System.err.println("ERROR: the metrics endpoint at " + listen + " is not started: " + e);
        }
        // Upstream's main thread (Server.java:231-241): once a second, a world whose countdown has run out is stopped, and
        // booted again when it was a restart's (Server.java:320-329); with none left the process exits (Server.java:246-248).
        while (true) {
            Thread.sleep(1000);
            GameServer s = current.get();
            if (!s.shuttingDown()) {
                continue;
            }
            boolean restart = s.restarting();
            s.close();
            if (!restart) {
                System.out.println("Exiting server process...");
                System.exit(Countdown.exitStatus());
            }
            current.set(boot(root, args[1], overrides));
        }
    }

    private static GameServer boot(Path root, String conf, Map<String, String> overrides) throws IOException {
        WorldHost host = WorldHost.onItsOwn();
        try {
            LiveCheck.check(conf, root, conf, overrides, host.hostsStore());
            LiveCheck.dataRoot(root);
        } catch (LiveCheck.Refused | fastrsc.world.config.ConfigException | IOException e) {
            host.close();
            System.err.println(e instanceof IOException ? "could not read the confs: " + e : e.getMessage());
            System.exit(2);
        }
        GameServer server;
        try {
            server = GameServer.boot(host, root, conf, overrides, root.resolve("logs"));
        } catch (IOException | RuntimeException e) {
            host.close();
            throw e;
        }
        // A world that fails fast has written whom it could; the process exits for its supervisor to start the realm again.
        server.exit = System::exit;
        server.startLiveTicks();
        System.out.println("listening on " + server.port());
        return server;
    }

    /** The overrides the arguments after the data root and conf name, in order, the last one to name a key winning. */
    static Map<String, String> overrides(List<String> args) throws IOException {
        Map<String, String> out = new LinkedHashMap<>();
        for (int i = 0; i < args.size(); i++) {
            String a = args.get(i);
            if (a.equals("--overrides")) {
                if (i + 1 == args.size()) {
                    throw new IllegalArgumentException("--overrides needs a file");
                }
                out.putAll(ConfSettings.empty().read(Path.of(args.get(++i))).values());
                continue;
            }
            int eq = a.indexOf('=');
            if (eq <= 0) {
                throw new IllegalArgumentException("not key=value: " + a);
            }
            out.put(a.substring(0, eq).trim(), a.substring(eq + 1).trim());
        }
        return out;
    }
}
