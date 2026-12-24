package fastrsc.harness.cli;

import fastrsc.harness.replay.Failures;
import fastrsc.harness.replay.Relabel;
import fastrsc.harness.replay.ReplayDriver;
import fastrsc.harness.replay.Verifier;
import java.io.IOException;
import java.io.OutputStream;
import java.io.PrintStream;
import java.nio.file.Files;
import java.nio.file.Path;
import java.time.LocalDateTime;
import java.time.format.DateTimeFormatter;
import java.util.ArrayList;
import java.util.Collections;
import java.util.EnumMap;
import java.util.List;
import java.util.Map;
import java.util.Random;
import java.util.Set;
import java.util.concurrent.CompletionService;
import java.util.concurrent.ExecutionException;
import java.util.concurrent.ExecutorCompletionService;
import java.util.concurrent.ExecutorService;
import java.util.concurrent.Executors;

/**
 * {@code rrec verify}: each recording replayed into a fresh server of the target, several at once. The target is a
 * contract jar, loaded into this JVM, or {@code process:<executable>}, started with each {@code --target-arg} and asked
 * over its standard streams ({@link fastrsc.harness.replay.ControlProtocol}).
 */
final class VerifyCommand {

    /**
     * The reference's {@code Recorder.DIGEST} reads this at class init: it keeps a digest per tick, and
     * the running hashes behind it, without recording.
     */
    static final Map<String, String> TARGET_PROPERTIES = Map.of("openrsc.record.digest", "true");

    /**
     * With {@code --live-view}, fastrsc's {@code Embedded.LIVE_VIEW_PROPERTY}: its worlds run the view without the self-checks
     * of the test capability, on the per-epoch caches a live world serves from.
     */
    static final Map<String, String> LIVE_VIEW_PROPERTIES = Map.of("openrsc.record.digest", "true", "fastrsc.view.live", "true");

    private VerifyCommand() {}

    /** {@code --target}'s jar, or its process with {@code --target-arg}'s arguments. */
    static Verifier.TargetSpec target(String name, List<String> arguments) {
        if (name.startsWith(Verifier.TargetSpec.PREFIX)) {
            Path executable = Path.of(name.substring(Verifier.TargetSpec.PREFIX.length()));
            if (!Files.isExecutable(executable) || Files.isDirectory(executable)) {
                throw new Args.UsageException("no target executable at " + executable);
            }
            List<String> command = new ArrayList<>(List.of(executable.toAbsolutePath().toString()));
            command.addAll(arguments);
            return new Verifier.TargetSpec.Process(command);
        }
        if (!arguments.isEmpty()) {
            throw new Args.UsageException("--target-arg goes with --target " + Verifier.TargetSpec.PREFIX + "<executable>");
        }
        Path jar = Path.of(name);
        if (!Files.isRegularFile(jar)) {
            throw new Args.UsageException("no target jar at " + jar);
        }
        return new Verifier.TargetSpec.Jar(jar);
    }

    static int run(List<String> argv, PrintStream out, PrintStream err) throws IOException {
        Args args = new Args(argv,
                Set.of("target", "target-arg", "data-root", "jobs", "out", "log-dir", "reference", "shuffle", "tick-timeout", "read-timeout",
                        "relabel", "relabel-seed", "relabel-allow", "relabel-interests"),
                Set.of("no-data-check", "no-dump", "fresh-loaders", "live-view"));
        Verifier.TargetSpec target = target(args.required("target"), args.all("target-arg"));
        List<Path> roots = args.all("data-root").stream().map(Path::of).toList();
        for (Path r : roots) {
            if (!Files.isDirectory(r)) {
                throw new Args.UsageException("no data root at " + r);
            }
        }
        List<Path> files = new ArrayList<>(Rrec.recordings(args.positionals()));
        if (args.option("shuffle") != null) {
            Collections.shuffle(files, new Random(args.number("shuffle", 0)));
        }
        int jobs = (int) Math.max(1, args.number("jobs", Math.min(files.size(), 2)));
        if (jobs > 1 && System.getProperty(Verifier.COVERAGE) != null) {
            throw new Args.UsageException("-D" + Verifier.COVERAGE + " splits the agent's data by replay: --jobs 1");
        }
        Path logDir = args.path("log-dir") != null ? args.path("log-dir")
                : Path.of(System.getProperty("java.io.tmpdir"), "rrec-logs-" + System.getProperty("user.name"),
                        LocalDateTime.now().format(DateTimeFormatter.ofPattern("yyyyMMdd-HHmmss")) + "-" + ProcessHandle.current().pid());
        Files.createDirectories(logDir);
        ReplayDriver.Options defaults = ReplayDriver.Options.defaults();
        ReplayDriver.Options options = new ReplayDriver.Options(
                args.number("tick-timeout", defaults.tickTimeoutMs()),
                args.number("read-timeout", defaults.readTimeoutMs()),
                defaults.acceptTimeoutMs(),
                defaults.quietMs(),
                defaults.normalisers());
        Relabel.Config relabel = null;
        if (args.option("relabel") != null) {
            java.util.Map<String, String> allowed = new java.util.TreeMap<>();
            for (String a : args.all("relabel-allow")) {
                try {
                    var e = Relabel.Config.allowance(a);
                    allowed.put(e.getKey(), e.getValue());
                } catch (IllegalArgumentException e) {
                    throw new Args.UsageException(e.getMessage());
                }
            }
            try {
                String interests = args.option("relabel-interests");
                relabel = new Relabel.Config(Relabel.Selection.parse(args.option("relabel"), args.number("relabel-seed", 1)), allowed,
                        interests == null ? Relabel.ALL_INTERESTS : Relabel.Config.interests(interests));
            } catch (IllegalArgumentException e) {
                throw new Args.UsageException(e.getMessage());
            }
        } else if (args.option("relabel-seed") != null || !args.all("relabel-allow").isEmpty() || args.option("relabel-interests") != null) {
            throw new Args.UsageException("--relabel-seed, --relabel-allow and --relabel-interests go with --relabel");
        }
        Verifier.Config config = new Verifier.Config(target, roots, args.path("out"), logDir, args.path("reference"),
                !args.flag("no-data-check"), !args.flag("no-dump"), options,
                args.flag("live-view") ? LIVE_VIEW_PROPERTIES : TARGET_PROPERTIES, args.flag("fresh-loaders"), relabel);
        out.printf("verify %d recording(s) against %s, %d at a time; server logs in %s%n", files.size(), target, jobs, logDir);

        Map<Verifier.Status, Integer> totals = new EnumMap<>(Verifier.Status.class);
        int uncovered = 0;
        int unsaved = 0;
        PrintStream savedOut = System.out;
        PrintStream savedErr = System.err;
        OutputStream serverOutput = Files.newOutputStream(logDir.resolve("stdout.log"));
        PrintStream servers = new PrintStream(serverOutput, true);
        // The servers print to the JVM's stdout from their own threads; keep that out of the report.
        System.setOut(servers);
        System.setErr(servers);
        ExecutorService pool = Executors.newFixedThreadPool(jobs);
        Verifier verifier;
        try {
            verifier = new Verifier(config);
        } catch (IOException | RuntimeException e) {
            pool.shutdownNow();
            System.setOut(savedOut);
            System.setErr(savedErr);
            servers.close();
            if (e instanceof fastrsc.harness.replay.ProcessTarget.Gone gone) {
                err.println("rrec: " + gone.getMessage());
                return 1;
            }
            throw e;
        }
        if (verifier.storeUrl() != null) {
            out.println("the worlds keep their rows on an embedded Postgres, " + verifier.storeUrl());
        }
        try {
            CompletionService<Verifier.FileResult> done = new ExecutorCompletionService<>(pool);
            for (Path f : files) {
                done.submit(() -> verifier.verify(f));
            }
            for (int i = 0; i < files.size(); i++) {
                Verifier.FileResult r = done.take().get();
                totals.merge(r.status(), 1, Integer::sum);
                boolean replayed = r.status() == Verifier.Status.CLEAN || r.status() == Verifier.Status.DIVERGED;
                if (replayed && !r.confCovered()) {
                    uncovered++;
                }
                if (replayed && !r.savedCompared()) {
                    unsaved++;
                }
                out.println(r.line());
                if (r.report() != null) {
                    out.println(r.report().text());
                }
            }
        } catch (InterruptedException e) {
            Thread.currentThread().interrupt();
            err.println("rrec: interrupted");
            return 1;
        } catch (ExecutionException e) {
            err.println("rrec: " + Failures.describe(e.getCause()));
            return 1;
        } finally {
            try {
                verifier.close();
            } finally {
                pool.shutdownNow();
                System.setOut(savedOut);
                System.setErr(savedErr);
                servers.close();
            }
        }
        out.println("total: " + totals);
        if (Boolean.getBoolean(fastrsc.harness.replay.ReplayDriver.WORLD_FEED)
                || Boolean.getBoolean(fastrsc.harness.replay.ReplayDriver.WORLD_FEED_WATCH)) {
            out.println("world feed: on in " + fastrsc.harness.replay.ReplayDriver.FEEDS_ON.get() + " replay(s), silent in "
                    + fastrsc.harness.replay.ReplayDriver.FEEDS_SILENT.get());
        }
        if (Boolean.getBoolean(fastrsc.harness.replay.ReplayDriver.WORLD_FEED_WATCH)) {
            out.println("world feed watched in " + fastrsc.harness.replay.ReplayDriver.FEEDS_WATCHED.get() + " replay(s)");
        }
        List<String> leftovers = verifier.leftovers();
        if (!leftovers.isEmpty()) {
            out.println("warning: the target left threads running past stop(), interrupted as their loaders closed: "
                    + String.join("; ", leftovers));
        }
        if (uncovered > 0) {
            out.println("warning: " + uncovered + " recording(s) carry no confs in META: each booted conf.base from disk under its"
                    + " recorded settings, so its conf is not covered");
        }
        if (unsaved > 0) {
            out.println("warning: SAVED not compared for " + unsaved + " recording(s): their saved characters went unchecked;"
                    + " each line or report says why");
        }
        return totals.keySet().stream().allMatch(s -> s == Verifier.Status.CLEAN) ? 0 : 1;
    }
}
