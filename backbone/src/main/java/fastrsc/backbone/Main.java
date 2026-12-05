package fastrsc.backbone;

import fastrsc.server.LiveCheck;
import fastrsc.world.config.ConfigException;
import java.io.IOException;
import java.nio.file.Path;

/**
 * The worlds of one JVM of a deployment, live, on the deployment's Postgres.
 *
 * <pre>
 * java -jar fastrsc-deployment.jar &lt;deployment.properties&gt;
 * </pre>
 *
 * {@link DeploymentConfig} reads the file. Every world it lists is checked before any boots ({@link LiveCheck}: no test
 * capability, no {@code not_built=stop}), and each data root against its manifest; a config that fails exits 2, as a
 * usage error does. A world on its own, on a Postgres database it names, is {@code fastrsc-server.jar}'s.
 */
public final class Main {

    private Main() {}

    public static void main(String[] args) throws Exception {
        if (args.length != 1) {
            System.err.println("usage: fastrsc-deployment <deployment.properties>");
            System.exit(2);
        }
        DeploymentConfig config = null;
        try {
            config = DeploymentConfig.read(Path.of(args[0]));
            for (DeploymentConfig.World w : config.worlds()) {
                LiveCheck.check("world " + w.number() + " (" + w.name() + ")", w.dataRoot(), w.conf(), w.overrides(), true);
            }
            for (Path root : new java.util.LinkedHashSet<>(config.worlds().stream().map(DeploymentConfig.World::dataRoot).toList())) {
                LiveCheck.dataRoot(root);
            }
        } catch (LiveCheck.Refused | ConfigException | IllegalArgumentException | IOException e) {
            System.err.println(e instanceof IOException ? "could not read the config: " + e : e.getMessage());
            System.exit(2);
        }
        // A world that fails fast has written whom it could; the process exits, the others stopping with their saves.
        Worlds worlds = Worlds.boot(config, System::exit);
        // A SIGTERM saves every player, a deliberate deviation (design §2, U21): upstream registers no shutdown hook.
        Runtime.getRuntime().addShutdownHook(new Thread(worlds::close, "shutdown"));
        // Every world stopped by its countdown, none to boot again: the process exits (Server.java:246-248), with the
        // status its unit starts again after the daily shutdown.
        worlds.watch(() -> {
            System.out.println("Exiting server process...");
            System.exit(fastrsc.server.Countdown.exitStatus());
        });
        for (Worlds.World w : worlds.worlds()) {
            System.out.println("world " + w.config().number() + " (" + w.config().name() + ") listening on " + w.server().port());
        }
        metrics(config.metricsListen());
    }

    /** This JVM's metrics endpoint; one that cannot listen is logged, and the worlds run on without it. */
    static fastrsc.server.ops.MetricsEndpoint metrics(String listen) {
        try {
            fastrsc.server.ops.MetricsEndpoint m = fastrsc.server.ops.MetricsEndpoint.start(listen);
            if (m != null) {
                System.out.println("metrics on " + listen + "/metrics");
            }
            return m;
        } catch (IOException e) {
            System.err.println("ERROR: the metrics endpoint at " + listen + " is not started: " + e);
            return null;
        }
    }
}
