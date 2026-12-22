package fastrsc.harness.replay;

import fastrsc.harness.compare.DivergenceReport;
import fastrsc.harness.compare.DumpDiff;
import fastrsc.harness.compare.Finding;
import fastrsc.harness.recording.Meta;
import fastrsc.harness.recording.Recording;
import fastrsc.harness.rrec.Rec;
import fastrsc.harness.rrec.RrecWriter;
import java.io.IOException;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayDeque;
import java.util.ArrayList;
import java.util.Deque;
import java.util.HashMap;
import java.util.List;
import java.util.Map;
import java.util.TreeMap;
import java.util.concurrent.atomic.AtomicInteger;
import tools.jackson.databind.node.ObjectNode;

/**
 * Replays recordings into a target jar, each into a fresh server in a class loader no other replay
 * uses meanwhile, so several can run at once (record/replay design §6, determinism pass). A loader
 * hosts one replay after another, as the bot's ITs run one server after another in theirs, unless
 * {@code freshLoaders}: then each replay gets a new one, dropped after it.
 *
 * <p>A load keeps what its first server decided for the loader's life (the skill set of each, Skill.java:85-91 and
 * the target's own table), so only replays that load alike share one: the same jar, data root and boot
 * ({@link Boot#loadKey}). Idle loaders are kept up to the most replays seen running at once, the least lately
 * used closed first.
 */
public final class Verifier implements AutoCloseable {

    /**
     * @param dataRoots candidates beside each recording's own (META {@code dataRoot.path}); a recording
     *     takes the one whose digest its META names
     * @param outDir where each replay's {@code .rrec} and report go, or null
     * @param referenceJar the jar that gives the expected side's {@code dump()} through a second replay;
     *     null means the target when the target is the recorded jar
     * @param systemProperties set before the first target loads: they decide static flags at class init
     * @param relabel the players each replay plays as hosted seats ({@link Relabel}), or null for plain replays
     */
    public record Config(
            Path targetJar,
            List<Path> dataRoots,
            Path outDir,
            Path logDir,
            Path referenceJar,
            boolean dataCheck,
            boolean dumps,
            ReplayDriver.Options options,
            Map<String, String> systemProperties,
            boolean freshLoaders,
            Relabel.Config relabel) {

        public Config(Path targetJar, List<Path> dataRoots, Path outDir, Path logDir, Path referenceJar, boolean dataCheck, boolean dumps,
                ReplayDriver.Options options, Map<String, String> systemProperties, boolean freshLoaders) {
            this(targetJar, dataRoots, outDir, logDir, referenceJar, dataCheck, dumps, options, systemProperties, freshLoaders, null);
        }
    }

    public enum Status {
        CLEAN,
        DIVERGED,
        REFUSED,
        FAILED
    }

    /**
     * @param report the divergence, when there is one
     * @param confCovered the replay booted from the confs META carries (§10.8)
     * @param savedCompared the replay compared the target's {@code saved()} with the recording's SAVED records
     */
    public record FileResult(Path file, Status status, long ticks, String detail, DivergenceReport report, long millis,
            boolean confCovered, boolean savedCompared) {

        public FileResult(Path file, Status status, long ticks, String detail, DivergenceReport report, long millis,
                boolean confCovered) {
            this(file, status, ticks, detail, report, millis, confCovered, false);
        }

        public String line() {
            return String.format("%-8s %s  %s  (%d ms)", status, file, detail, millis);
        }
    }

    private final Config config;
    private final String targetSha;
    private final Map<Path, String> rootDigests = new HashMap<>();
    private final AtomicInteger loaders = new AtomicInteger();
    /** Idle loaders, the most lately released first, each by its load key. */
    private final Deque<Idle> idle = new ArrayDeque<>();
    private final AtomicInteger running = new AtomicInteger();
    private int mostRunning;
    private final Map<String, Integer> leftovers = new TreeMap<>();
    /** The Postgres server the replays' worlds keep their rows on, when a jar asks for one; else null. */
    private final StoreServer store;

    public Verifier(Config config) throws IOException {
        this.config = config;
        this.targetSha = DataRoots.sha256(config.targetJar());
        config.systemProperties().forEach(System::setProperty);
        List<Path> jars = new ArrayList<>(List.of(config.targetJar()));
        if (config.referenceJar() != null) {
            jars.add(config.referenceJar());
        }
        this.store = StoreServer.forJars(jars);
    }

    /** The Postgres server the replays' worlds keep their rows on, or null when no jar asks for one. */
    public String storeUrl() {
        return store == null ? null : store.url();
    }

    /**
     * Replays {@code file}. With fresh loaders it runs on a thread of its own: a thread-local the jar
     * sets on the thread that calls it holds its loader for as long as that thread lives.
     */
    public FileResult verify(Path file) {
        long start = System.nanoTime();
        synchronized (idle) {
            mostRunning = Math.max(mostRunning, running.incrementAndGet());
        }
        try {
            FileResult r = verifyAlone(file, start);
            coverage(file);
            return r;
        } finally {
            running.decrementAndGet();
        }
    }

    /**
     * {@code -Drrec.coverage=<dir>}, under JaCoCo's agent and one replay at a time: after each replay, the agent's
     * execution data since the one before, into {@code <dir>/<stem>.exec}, with the recording's path beside it in
     * {@code <stem>.path}. What one recording runs, for choosing a subset that runs what the whole set does.
     */
    public static final String COVERAGE = "rrec.coverage";

    private static final java.util.concurrent.atomic.AtomicLong COVERED = new java.util.concurrent.atomic.AtomicLong();

    private static void coverage(Path file) {
        String dir = System.getProperty(COVERAGE);
        if (dir == null) {
            return;
        }
        try {
            Object agent = Class.forName("org.jacoco.agent.rt.RT").getMethod("getAgent").invoke(null);
            byte[] data = (byte[]) agent.getClass().getMethod("getExecutionData", boolean.class).invoke(agent, true);
            Path d = Files.createDirectories(Path.of(dir));
            String name = String.format("%05d-%s", COVERED.incrementAndGet(), stem(file).replaceAll("[^A-Za-z0-9._-]", "_"));
            Files.write(d.resolve(name + ".exec"), data);
            Files.writeString(d.resolve(name + ".path"), file + "\n");
        } catch (ReflectiveOperationException | IOException e) {
            throw new IllegalStateException("-D" + COVERAGE + " needs JaCoCo's agent: " + e, e);
        }
    }

    private FileResult verifyAlone(Path file, long start) {
        if (!config.freshLoaders()) {
            return verifyHere(file, start);
        }
        FileResult[] result = new FileResult[1];
        Thread t = Thread.ofPlatform().name("replay " + file.getFileName()).start(() -> result[0] = verifyHere(file, start));
        try {
            t.join();
        } catch (InterruptedException e) {
            t.interrupt();
            Thread.currentThread().interrupt();
            return new FileResult(file, Status.FAILED, 0, "interrupted", null, millis(start), false);
        }
        return result[0];
    }

    private FileResult verifyHere(Path file, long start) {
        try {
            return verify(file, start);
        } catch (IOException | RuntimeException e) {
            return new FileResult(file, Status.FAILED, 0, Failures.describe(e), null, millis(start), false);
        }
    }

    private static long millis(long start) {
        return (System.nanoTime() - start) / 1_000_000;
    }

    private FileResult verify(Path file, long start) throws IOException {
        Recording expected = Recording.scan(file);
        long scanned = System.nanoTime();
        String refusal = ReplayDriver.refusal(expected);
        if (refusal != null) {
            return new FileResult(file, Status.REFUSED, 0, refusal, null, millis(start), false);
        }
        List<String> notes = new ArrayList<>();
        Path dataRoot = dataRoot(expected.meta(), notes);
        if (dataRoot == null) {
            return new FileResult(file, Status.REFUSED, 0, String.join("; ", notes), null, millis(start), false);
        }
        String stem = stem(file);
        // The server keeps its log directory in a JVM-wide property (EmbeddedServer.init): one for every replay.
        Path logDir = Files.createDirectories(config.logDir());
        Boot boot = Boot.plan(expected.meta(), dataRoot, logDir.resolve("confs").resolve(stem), config.dataCheck(), Boot.Place.here());
        if (boot.refusal() != null) {
            return new FileResult(file, Status.REFUSED, 0, boot.refusal(), null, millis(start), false);
        }
        notes.addAll(boot.notes());
        boolean determinism = targetSha.equals(expected.meta().jarSha256());
        if (!determinism) {
            notes.add("the target is not the recorded jar: META reference " + expected.meta().referenceSha() + ", jar sha256 "
                    + expected.meta().jarSha256() + "; target " + targetSha);
        }
        if (!expected.hasFooter()) {
            notes.add("the recording has no footer: replayed up to its last whole chunk");
        }
        ObjectNode info = Meta.JSON.createObjectNode();
        info.put("source", file.toString());
        info.put("targetJar", config.targetJar().toString());
        info.put("targetJarSha256", targetSha);
        info.put("mode", determinism ? "determinism" : "differential");
        info.put("conf", boot.conf());
        info.put("confsSha256", boot.confsSha256());
        RrecWriter writer = config.outDir() == null ? null
                : new RrecWriter(Files.createDirectories(config.outDir()).resolve(stem + ".replay.rrec"),
                        expected.header().flags(), RrecWriter.Options.recording());
        ReplayDriver driver;
        ReplayDriver.Outcome outcome;
        String load = loadKey(config.targetJar(), dataRoot, boot);
        long acquiring = System.nanoTime();
        TargetServer target = acquire(load, config.targetJar(), dataRoot);
        long acquired = System.nanoTime();
        boolean reusable = false;
        long releasing = 0;
        try {
            driver = new ReplayDriver(expected, target, boot, config.options(), writer, info);
            if (config.relabel() != null) {
                driver.relabel(config.relabel());
            }
            outcome = driver.replay();
            notes.addAll(driver.notes());
            reusable = !(outcome instanceof ReplayDriver.Outcome.Failed);
        } finally {
            if (writer != null) {
                writer.close();
            }
            releasing = System.nanoTime();
            release(load, target, reusable);
        }
        phases(file, start, scanned, acquiring, acquired, releasing, driver.phases());
        return switch (outcome) {
            case ReplayDriver.Outcome.Clean c ->
                    new FileResult(file, Status.CLEAN, c.ticks(), c.ticks() + " ticks, " + info.get("mode").asString()
                            + ", " + savedDetail(driver) + (boot.covered() ? "" : ", conf not covered")
                            + (driver.relabelSummary() == null ? "" : "; " + driver.relabelSummary()), null, millis(start),
                            boot.covered(), driver.savedCompared() >= 0);
            case ReplayDriver.Outcome.Refused r -> new FileResult(file, Status.REFUSED, 0, r.reason(), null, millis(start), boot.covered());
            case ReplayDriver.Outcome.Failed f -> new FileResult(file, Status.FAILED, 0,
                    "at " + tickLabel(f.tick()) + ": " + f.error() + (notes.isEmpty() ? "" : "; " + String.join("; ", notes)), null, millis(start), boot.covered());
            case ReplayDriver.Outcome.Diverged d -> diverged(file, expected, driver, d, dataRoot, boot, determinism, notes, start);
        };
    }

    private FileResult diverged(Path file, Recording expected, ReplayDriver driver, ReplayDriver.Outcome.Diverged d,
            Path dataRoot, Boot boot, boolean determinism, List<String> notes, long start) throws IOException {
        List<DumpDiff.Entry> dump = null;
        if (d.actualDump() != null && config.dumps()) {
            dump = dumpDiff(expected, d.tick(), d.actualDump(), dataRoot, boot, determinism, notes);
        }
        DivergenceReport report = new DivergenceReport(file + " → " + config.targetJar(), driver.expected(), driver.actual(),
                d.tick(), d.findings(), d.rngAgreedThrough(), dump, notes);
        if (config.outDir() != null) {
            String stem = stem(file);
            Files.writeString(config.outDir().resolve(stem + ".report.txt"), report.text());
            Files.writeString(config.outDir().resolve(stem + ".report.json"),
                    Meta.JSON.writerWithDefaultPrettyPrinter().writeValueAsString(report.json()));
        }
        Finding first = d.findings().getFirst();
        return new FileResult(file, Status.DIVERGED, d.tick(), "at " + tickLabel(d.tick()) + ": " + first.summary()
                + (driver.relabelSummary() == null ? "" : "; " + driver.relabelSummary()), report, millis(start),
                boot.covered(), driver.savedCompared() >= 0);
    }

    private static String savedDetail(ReplayDriver driver) {
        return driver.savedCompared() >= 0
                ? "SAVED compared (" + driver.savedCompared() + (driver.savedCompared() == 1 ? " character)" : " characters)")
                : "SAVED not compared (" + driver.savedSkipped() + ")";
    }

    private static String tickLabel(long tick) {
        return tick == Rec.NO_TICK ? "INIT" : "tick " + tick;
    }

    /** The expected side's dump at {@code tick}, from a second replay into the reference, diffed. */
    private List<DumpDiff.Entry> dumpDiff(Recording expected, long tick, String actualDump, Path dataRoot, Boot boot,
            boolean determinism, List<String> notes) {
        Path reference = config.referenceJar() != null ? config.referenceJar() : determinism ? config.targetJar() : null;
        if (reference == null) {
            notes.add("no expected dump: the target is not the recorded jar, and no --reference was given");
            return null;
        }
        TargetServer t = null;
        boolean reusable = false;
        String load = loadKey(reference, dataRoot, boot);
        try {
            t = acquire(load, reference, dataRoot);
            ObjectNode info = Meta.JSON.createObjectNode();
            info.put("purpose", "expected dump at tick " + tick);
            String expectedDump = new ReplayDriver(expected, t, boot, config.options(), null, info).driveToAndDump(tick);
            reusable = true;
            List<DumpDiff.Entry> diff = DumpDiff.diff(Meta.JSON.readTree(expectedDump), Meta.JSON.readTree(actualDump), 50);
            boolean sameJar = DataRoots.sha256(reference).equals(targetSha);
            if (sameJar) {
                notes.add(diff.isEmpty()
                        ? "a second replay of the same jar gives the same dump at tick " + tick
                                + ": the state the recording digested is not one a replay reaches"
                        : "dump: a second replay of the same jar (expected) against this one (actual): the replays differ");
            } else {
                notes.add("dump: " + reference + " (expected) against the target (actual), both replayed");
            }
            return diff;
        } catch (IOException | RuntimeException e) {
            notes.add("expected dump failed: " + Failures.describe(e));
            return null;
        } finally {
            if (t != null) {
                release(load, t, reusable);
            }
        }
    }

    /**
     * {@code -Drrec.phases=<file>}: one tab-separated line per replay, in milliseconds: the recording's scan, the plan
     * and data-root check, the loader (its classes and {@code init}, or an idle one taken), the target's boot, its ticks,
     * the harness between ticks (input, output, the comparison), the tail and SAVED, the stop and release.
     */
    public static final String PHASES = "rrec.phases";

    private static void phases(Path file, long start, long scanned, long acquiring, long acquired, long releasing,
            ReplayDriver.Phases p) {
        String to = System.getProperty(PHASES);
        if (to == null) {
            return;
        }
        long ms = 1_000_000;
        long now = System.nanoTime();
        String line = String.join("\t", file.toString(), Long.toString((scanned - start) / ms),
                Long.toString((acquiring - scanned) / ms), Long.toString((acquired - acquiring) / ms), Long.toString(p.bootMs()),
                Long.toString(p.ticksMs()), Long.toString(p.harnessMs()), Long.toString(p.tailMs()),
                Long.toString((now - releasing) / ms)) + "\n";
        synchronized (PHASES) {
            try {
                Files.writeString(Path.of(to), line, java.nio.file.StandardOpenOption.CREATE, java.nio.file.StandardOpenOption.APPEND);
            } catch (IOException e) {
                throw new java.io.UncheckedIOException(e);
            }
        }
    }

    private record Idle(String load, TargetServer target) {}

    /** What decides a load of {@code jar}: the jar, the data root, and the boot's confs and overrides. */
    private static String loadKey(Path jar, Path dataRoot, Boot boot) {
        return jar + "|" + dataRoot + "|" + boot.loadKey();
    }

    /** An idle loader of the same load, or a new one. */
    private TargetServer acquire(String load, Path jar, Path dataRoot) throws IOException {
        if (!config.freshLoaders()) {
            synchronized (idle) {
                for (java.util.Iterator<Idle> i = idle.iterator(); i.hasNext();) {
                    Idle e = i.next();
                    if (e.load().equals(load)) {
                        i.remove();
                        return e.target();
                    }
                }
            }
        }
        return TargetServer.load(jar, dataRoot, Files.createDirectories(config.logDir()), "rrec-" + loaders.incrementAndGet());
    }

    /**
     * Stops the replay's server; keeps the loader for the next replay of its load unless the run went wrong in it, and
     * closes the least lately used idle loaders past the most replays seen at once.
     */
    private void release(String load, TargetServer t, boolean reusable) {
        try {
            t.stop();
        } catch (RuntimeException e) {
            reusable = false;
        }
        if (!reusable || config.freshLoaders()) {
            closeTarget(t);
            return;
        }
        List<TargetServer> evicted = new ArrayList<>();
        synchronized (idle) {
            idle.push(new Idle(load, t));
            while (idle.size() > Math.max(1, mostRunning)) {
                evicted.add(idle.removeLast().target());
            }
        }
        evicted.forEach(this::closeTarget);
    }

    private void closeTarget(TargetServer t) {
        try {
            t.close();
        } finally {
            synchronized (leftovers) {
                for (TargetServer.Leftover l : t.leftovers()) {
                    String kind = (l.virtual() ? "virtual " : "") + l.thread().replaceAll("\\d+", "N") + " at " + l.frame()
                            + (l.ended() ? "" : ", still running");
                    leftovers.merge(kind, 1, Integer::sum);
                }
            }
        }
    }

    /**
     * The threads running a target's code that its loader's close found and interrupted, by kind, as
     * "count × name at frame": threads the target should have ended in stop(). A kind marked "still
     * running" did not end, and keeps its loader in memory.
     */
    public List<String> leftovers() {
        synchronized (leftovers) {
            List<String> out = new ArrayList<>();
            leftovers.forEach((kind, n) -> out.add(n + " × " + kind));
            return out;
        }
    }

    @Override
    public void close() {
        try {
            synchronized (idle) {
                for (Idle e : idle) {
                    closeTarget(e.target());
                }
                idle.clear();
            }
        } finally {
            if (store != null) {
                store.close();
            }
        }
    }

    private Path dataRoot(Meta meta, List<String> notes) throws IOException {
        List<Path> candidates = new ArrayList<>(config.dataRoots());
        if (meta.dataRootPath() != null && java.nio.file.Files.isDirectory(Path.of(meta.dataRootPath()))) {
            candidates.add(Path.of(meta.dataRootPath()));
        }
        if (candidates.isEmpty()) {
            notes.add("no data root: META's " + meta.dataRootPath() + " is gone and no --data-root was given");
            return null;
        }
        String want = meta.dataRootDigest();
        if (want == null) {
            notes.add("META has no data-root digest: using " + candidates.getFirst());
            return candidates.getFirst();
        }
        List<String> seen = new ArrayList<>();
        for (Path root : candidates) {
            String digest = rootDigest(root);
            if (digest.equals(want)) {
                return root;
            }
            seen.add(root + " " + digest);
        }
        if (!config.dataCheck()) {
            notes.add("data-root digest " + want + " matches no data root (" + String.join(", ", seen) + "): using "
                    + candidates.getFirst() + " anyway");
            return candidates.getFirst();
        }
        notes.add("data-root digest " + want + " matches no data root: " + String.join(", ", seen));
        return null;
    }

    private synchronized String rootDigest(Path root) throws IOException {
        String d = rootDigests.get(root);
        if (d == null) {
            d = DataRoots.digest(root);
            rootDigests.put(root, d);
        }
        return d;
    }

    /** The file name without {@code .rrec} or {@code .rrec.zst}. */
    public static String stem(Path file) {
        String name = file.getFileName().toString();
        for (String suffix : List.of(".rrec.zst", ".rrec")) {
            if (name.endsWith(suffix)) {
                return name.substring(0, name.length() - suffix.length());
            }
        }
        return name;
    }
}
