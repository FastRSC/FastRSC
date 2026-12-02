package fastrsc.harness.cli;

import fastrsc.harness.deployment.DeploymentVerifier;
import fastrsc.harness.deployment.LocalPostgres;
import fastrsc.harness.deployment.Manifest;
import fastrsc.harness.replay.ReplayDriver;
import java.io.IOException;
import java.io.PrintStream;
import java.nio.file.Files;
import java.nio.file.Path;
import java.time.LocalDateTime;
import java.time.format.DateTimeFormatter;
import java.util.List;
import java.util.Set;

/**
 * {@code rrec verify-deployment}: a deployment's recording (its {@value Manifest#FILE} and one file per world) replayed
 * into the worlds of a deployment jar, booted together on an empty database: an embedded Postgres of its own unless
 * {@code --database} names one.
 */
final class VerifyDeploymentCommand {

    private VerifyDeploymentCommand() {}

    static int run(List<String> argv, PrintStream out) throws IOException {
        Args args = new Args(argv, Set.of("target", "data-root", "out", "log-dir", "database", "database-user", "tick-timeout",
                "read-timeout"), Set.of("no-data-check"));
        Path target = Path.of(args.required("target"));
        if (!Files.isRegularFile(target)) {
            throw new Args.UsageException("no target jar at " + target);
        }
        if (args.positionals().size() != 1) {
            throw new Args.UsageException("verify-deployment takes one manifest, or the directory holding it");
        }
        Path manifest = Path.of(args.positionals().getFirst());
        if (Files.isDirectory(manifest)) {
            manifest = manifest.resolve(Manifest.FILE);
        }
        if (!Files.isRegularFile(manifest)) {
            throw new Args.UsageException("no deployment manifest at " + manifest);
        }
        Path dataRoot = Path.of(args.required("data-root"));
        if (!Files.isDirectory(dataRoot)) {
            throw new Args.UsageException("no data root at " + dataRoot);
        }
        Path logDir = args.path("log-dir") != null ? args.path("log-dir")
                : Path.of(System.getProperty("java.io.tmpdir"), "rrec-logs-" + System.getProperty("user.name"),
                        LocalDateTime.now().format(DateTimeFormatter.ofPattern("yyyyMMdd-HHmmss")) + "-" + ProcessHandle.current().pid());
        ReplayDriver.Options defaults = ReplayDriver.Options.defaults();
        ReplayDriver.Options options = new ReplayDriver.Options(args.number("tick-timeout", defaults.tickTimeoutMs()),
                args.number("read-timeout", defaults.readTimeoutMs()), defaults.acceptTimeoutMs(), defaults.quietMs(),
                defaults.normalisers());
        DeploymentVerifier.Config config = new DeploymentVerifier.Config(target, dataRoot, args.path("out"), logDir,
                !args.flag("no-data-check"), options);
        out.printf("verify-deployment %s against %s; server logs in %s%n", manifest, target, logDir);
        DeploymentVerifier.Result r;
        if (args.option("database") != null) {
            r = DeploymentVerifier.verify(manifest, config, args.option("database"), args.option("database-user") == null ? "postgres"
                    : args.option("database-user"));
        } else {
            try (LocalPostgres pg = LocalPostgres.start()) {
                r = DeploymentVerifier.verify(manifest, config, pg.fresh("replay"), pg.user());
            }
        }
        out.print(r.text());
        return r.status() == DeploymentVerifier.Status.CLEAN ? 0 : 1;
    }
}
