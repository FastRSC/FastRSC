package fastrsc.harness.deployment;

import fastrsc.harness.compare.DivergenceReport;
import fastrsc.harness.recording.Meta;
import fastrsc.harness.recording.Recording;
import fastrsc.harness.replay.Boot;
import fastrsc.harness.replay.DataRoots;
import fastrsc.harness.replay.DeploymentTarget;
import fastrsc.harness.replay.Failures;
import fastrsc.harness.replay.Relabel;
import fastrsc.harness.replay.ReplayDriver;
import fastrsc.harness.rrec.Rec;
import fastrsc.harness.rrec.RrecWriter;
import java.io.IOException;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.List;
import java.util.Map;
import tools.jackson.databind.node.ObjectNode;

/**
 * Replays a deployment's recording (record/replay §10.11): every world booted together from its META on a fresh
 * database, then stepped as the recording was, {@link Manifest#ORDER}: each world's replay a {@link ReplayDriver}
 * taken one step at a time, the bus's step between every world's tick and any world's output, each world's BUS
 * compared with what it posted. At the end each world's tail and SAVED, in number order, then the deployment's rows.
 * The first divergence on any world stops the replay.
 */
public final class DeploymentVerifier {

    public enum Status {
        CLEAN,
        DIVERGED,
        REFUSED,
        FAILED
    }

    /** One world's replay: its outcome, and the report when it diverged. */
    public record WorldResult(int number, String file, ReplayDriver.Outcome outcome, DivergenceReport report, int savedCompared,
            List<String> notes) {

        public String line() {
            String what = switch (outcome) {
                case ReplayDriver.Outcome.Clean c -> "CLEAN    " + c.ticks() + " ticks, SAVED "
                        + (savedCompared >= 0 ? "compared (" + savedCompared + " characters)" : "not compared");
                case ReplayDriver.Outcome.Diverged d -> "DIVERGED at " + (d.tick() == Rec.NO_TICK ? "INIT" : "tick " + d.tick()) + ": "
                        + d.findings().getFirst().summary();
                case ReplayDriver.Outcome.Refused r -> "REFUSED  " + r.reason();
                case ReplayDriver.Outcome.Failed f -> "FAILED   at tick " + f.tick() + ": " + f.error();
                case null -> "NOT RUN  another world stopped the replay first";
            };
            return "world " + number + " (" + file + "): " + what;
        }
    }

    /** @param rows the replay's rows against the recording's: the tables that differ, empty when they agree */
    public record Result(Status status, String detail, List<WorldResult> worlds, List<String> rows, Manifest replayed) {

        public String text() {
            StringBuilder s = new StringBuilder();
            for (WorldResult w : worlds) {
                s.append(w.line()).append('\n');
                if (w.report() != null) {
                    s.append(w.report().text());
                }
            }
            s.append("rows: ").append(rows.isEmpty() ? (status == Status.CLEAN ? "the same" : "not compared") : String.join("; ", rows))
                    .append('\n');
            s.append(status).append(": ").append(detail).append('\n');
            return s.toString();
        }
    }

    /** The tables a relabel replay does not compare: what a token seat's login writes that its socket's did not. */
    private static final List<String> RELABEL_ROWS_LEFT_OUT = List.of("game_sessions", "session_tokens");

    /**
     * @param dataRoot the data root every world boots from; it must have the digest each world's META names
     * @param outDir where each world's replay {@code .rrec}, its report and the replay's manifest go, or null
     * @param relabel the players each world's replay plays as hosted seats ({@link Relabel}), or null for plain replays
     */
    public record Config(Path targetJar, Path dataRoot, Path outDir, Path logDir, boolean dataCheck, ReplayDriver.Options options,
            Relabel.Config relabel) {

        public Config(Path targetJar, Path dataRoot, Path outDir, Path logDir, boolean dataCheck, ReplayDriver.Options options) {
            this(targetJar, dataRoot, outDir, logDir, dataCheck, options, null);
        }
    }

    private DeploymentVerifier() {}

    /** Replays the deployment recorded at {@code manifestFile} on the empty database at {@code databaseUrl}. */
    public static Result verify(Path manifestFile, Config config, String databaseUrl, String databaseUser) throws IOException {
        Manifest manifest = Manifest.read(manifestFile);
        Path dir = manifestFile.toAbsolutePath().getParent();
        String rootDigest = DataRoots.digest(config.dataRoot());
        List<Recording> recordings = new ArrayList<>();
        List<Boot> boots = new ArrayList<>();
        List<Recorder.WorldSpec> specs = new ArrayList<>();
        Files.createDirectories(config.logDir());
        for (Manifest.World w : manifest.worlds()) {
            Recording r = Recording.scan(dir.resolve(w.file()));
            String refusal = ReplayDriver.refusal(r);
            if (refusal == null && config.dataCheck() && !rootDigest.equals(r.meta().dataRootDigest())) {
                refusal = "the data root's digest " + rootDigest + " is not META's " + r.meta().dataRootDigest();
            }
            Boot boot = refusal != null ? null
                    : Boot.plan(r.meta(), config.dataRoot(), config.logDir().resolve("confs").resolve("world" + w.number()),
                            config.dataCheck(), Boot.Place.here());
            if (refusal == null && boot.refusal() != null) {
                refusal = boot.refusal();
            }
            if (refusal != null) {
                return new Result(Status.REFUSED, "world " + w.number() + ": " + refusal, List.of(), List.of(), null);
            }
            recordings.add(r);
            boots.add(boot);
            specs.add(new Recorder.WorldSpec(w.number(), w.name(), w.realm(), boot.conf(), boot.overrides(), w.storeLanes()));
        }
        String targetSha = DataRoots.sha256(config.targetJar());
        List<WorldResult> results = new ArrayList<>();
        List<ReplayDriver> drivers = new ArrayList<>();
        List<ReplayDriver.Stepped> steps = new ArrayList<>();
        List<RrecWriter> writers = new ArrayList<>();
        DeploymentTarget target = DeploymentTarget.load(config.targetJar(), config.dataRoot(), config.logDir(),
                "replay-" + manifest.label() + "-" + System.nanoTime());
        Manifest replayed = null;
        List<String> rowsDiffer = List.of();
        Status status;
        String detail;
        try {
            target.start(Recorder.spec(databaseUrl, databaseUser, manifest.bus(), manifest.realms(), specs));
            for (int i = 0; i < manifest.worlds().size(); i++) {
                Manifest.World w = manifest.worlds().get(i);
                Recording r = recordings.get(i);
                ObjectNode info = Meta.JSON.createObjectNode();
                info.put("source", dir.resolve(w.file()).toString());
                info.put("targetJar", config.targetJar().toString());
                info.put("targetJarSha256", targetSha);
                info.put("mode", targetSha.equals(r.meta().jarSha256()) ? "determinism" : "differential");
                info.put("conf", boots.get(i).conf());
                info.put("confsSha256", boots.get(i).confsSha256());
                info.put("deployment", manifestFile.toString());
                RrecWriter writer = config.outDir() == null ? null
                        : new RrecWriter(Files.createDirectories(config.outDir()).resolve(Recorder.file(w.number())), r.header().flags(),
                                RrecWriter.Options.recording());
                writers.add(writer);
                ReplayDriver d = new ReplayDriver(r, target.world(w.number()), boots.get(i), config.options(), writer, info);
                if (config.relabel() != null) {
                    d.relabel(config.relabel());
                }
                drivers.add(d);
                steps.add(d.stepped());
            }
            ReplayDriver.Outcome stop = run(steps, target);
            for (int i = 0; i < steps.size(); i++) {
                ReplayDriver.Stepped s = steps.get(i);
                ReplayDriver d = drivers.get(i);
                Manifest.World w = manifest.worlds().get(i);
                DivergenceReport report = s.outcome() instanceof ReplayDriver.Outcome.Diverged dv
                        ? new DivergenceReport(dir.resolve(w.file()) + " → " + config.targetJar(), d.expected(), d.actual(), dv.tick(),
                                dv.findings(), dv.rngAgreedThrough(), null, d.notes())
                        : null;
                results.add(new WorldResult(w.number(), w.file(), s.outcome(), report, d.savedCompared(), d.notes()));
                if (report != null && config.outDir() != null) {
                    Files.writeString(config.outDir().resolve("world" + w.number() + ".report.txt"), report.text());
                }
            }
            if (stop == null) {
                Map<String, Manifest.Table> rows = Manifest.rows(target.rows());
                Map<String, Manifest.Table> recordedRows = new java.util.TreeMap<>(manifest.rows());
                Map<String, Manifest.Table> replayedRows = new java.util.TreeMap<>(rows);
                if (config.relabel() != null) {
                    // A token seat's login keeps its hosted token and claims its session by it, where the socket's claimed it
                    // by its password: the relabel replay holds the rest of the rows the same.
                    recordedRows.keySet().removeAll(RELABEL_ROWS_LEFT_OUT);
                    replayedRows.keySet().removeAll(RELABEL_ROWS_LEFT_OUT);
                }
                rowsDiffer = Manifest.rowsDiffer(recordedRows, replayedRows);
                List<Manifest.World> files = manifest.worlds();
                replayed = new Manifest(manifest.bus(), manifest.realms(), files, manifest.ticks(), rows, manifest.label());
                if (config.outDir() != null) {
                    replayed.write(config.outDir());
                }
                status = rowsDiffer.isEmpty() ? Status.CLEAN : Status.DIVERGED;
                detail = rowsDiffer.isEmpty() ? manifest.worlds().size() + " worlds, " + manifest.ticks() + " ticks each, bytes, digests,"
                        + " bus, saved characters and rows the same" + (config.relabel() == null ? ""
                                : " (" + String.join(" and ", RELABEL_ROWS_LEFT_OUT) + " not compared: relabelled)")
                        : "the deployment's rows differ";
            } else {
                status = switch (stop) {
                    case ReplayDriver.Outcome.Diverged d -> Status.DIVERGED;
                    case ReplayDriver.Outcome.Refused r -> Status.REFUSED;
                    default -> Status.FAILED;
                };
                detail = "stopped by world " + results.stream().filter(r -> r.outcome() == stop).findFirst().map(WorldResult::number)
                        .orElse(-1);
            }
        } catch (RuntimeException e) {
            status = Status.FAILED;
            detail = Failures.describe(e);
        } finally {
            for (ReplayDriver.Stepped s : steps) {
                s.close();
            }
            for (RrecWriter w : writers) {
                if (w != null) {
                    w.close();
                }
            }
            target.close();
        }
        return new Result(status, detail, results, rowsDiffer, replayed);
    }

    /** Every world one step at a time; the first outcome that ends a world's replay early, or null when all reached the end. */
    private static ReplayDriver.Outcome run(List<ReplayDriver.Stepped> steps, DeploymentTarget target) {
        for (ReplayDriver.Stepped s : steps) {
            ReplayDriver.Outcome o = s.open();
            if (o != null) {
                return o;
            }
        }
        while (true) {
            long k = steps.getFirst().next();
            for (ReplayDriver.Stepped s : steps) {
                if (s.next() != k) {
                    throw new IllegalStateException("the worlds' recordings are not on one tick axis: tick " + k + " against " + s.next());
                }
            }
            if (k == Rec.NO_TICK) {
                break;
            }
            for (ReplayDriver.Stepped s : steps) {
                ReplayDriver.Outcome o = s.between();
                if (o != null) {
                    return o;
                }
            }
            for (ReplayDriver.Stepped s : steps) {
                ReplayDriver.Outcome o = s.tick();
                if (o != null) {
                    return o;
                }
            }
            List<byte[]> posted = target.exchange();
            for (int i = 0; i < steps.size(); i++) {
                ReplayDriver.Outcome o = steps.get(i).after(posted.get(i));
                if (o != null) {
                    return o;
                }
            }
        }
        for (ReplayDriver.Stepped s : steps) {
            ReplayDriver.Outcome o = s.end();
            if (!(o instanceof ReplayDriver.Outcome.Clean)) {
                return o;
            }
        }
        return null;
    }
}
