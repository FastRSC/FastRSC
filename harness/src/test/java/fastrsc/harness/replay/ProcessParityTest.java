package fastrsc.harness.replay;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertNotNull;
import static org.junit.jupiter.api.Assertions.assertNull;
import static org.junit.jupiter.api.Assertions.assertTrue;

import fastrsc.harness.Leases;
import fastrsc.harness.rrec.DigestFrame;
import fastrsc.harness.rrec.Rec;
import fastrsc.harness.rrec.RecordCodec;
import fastrsc.harness.rrec.RrecReader;
import fastrsc.harness.rrec.RrecWriter;
import java.io.IOException;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.List;
import java.util.Map;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

/**
 * A replay into a jar's server in a process of its own ({@link ProcessHost}, asked through {@link ProcessTarget}) ends
 * as the same replay into the jar in this JVM does: the same status, ticks, detail and report, but for the target the
 * report names. The recordings, data roots and stub contracts are the other replay tests' own; the stubs that listen
 * take the replay's connections over loopback from the other process.
 */
class ProcessParityTest {

    @TempDir
    Path dir;

    /** {@code rrec-host <jar>} as a command, on this JVM and its class path. */
    static List<String> host(Path jar) {
        return List.of(Path.of(System.getProperty("java.home"), "bin", "java").toString(),
                "--add-exports", "java.base/jdk.internal.vm=ALL-UNNAMED", "-cp", System.getProperty("java.class.path"),
                ProcessHost.class.getName(), jar.toString());
    }

    private static ReplayDriver.Options quickReads() {
        ReplayDriver.Options d = ReplayDriver.Options.defaults();
        return new ReplayDriver.Options(d.tickTimeoutMs(), 500, d.acceptTimeoutMs(), d.quietMs(), d.normalisers());
    }

    private Verifier.FileResult verify(Verifier.TargetSpec target, Path root, Path file, ReplayDriver.Options options, String logs)
            throws IOException {
        Verifier.Config config = new Verifier.Config(target, List.of(root), null, dir.resolve(logs), null, false, false, options,
                Map.of(), false);
        try (Verifier v = new Verifier(config)) {
            return v.verify(file);
        }
    }

    /** Replays {@code file} into {@code jar} both ways and holds the two results to each other; returns the process's. */
    private Verifier.FileResult same(Path jar, Path root, Path file, ReplayDriver.Options options) throws IOException {
        Verifier.TargetSpec here = new Verifier.TargetSpec.Jar(jar);
        Verifier.TargetSpec there = new Verifier.TargetSpec.Process(host(jar));
        Verifier.FileResult a = verify(here, root, file, options, "logs");
        Verifier.FileResult b = verify(there, root, file, options, "logs");
        assertEquals(a.status(), b.status(), a.detail() + " / " + b.detail());
        assertEquals(a.detail(), b.detail());
        assertEquals(a.ticks(), b.ticks());
        assertEquals(a.confCovered(), b.confCovered());
        assertEquals(a.savedCompared(), b.savedCompared());
        if (a.report() == null) {
            assertNull(b.report(), b.detail());
        } else {
            assertNotNull(b.report(), b.detail());
            String ours = a.report().text();
            String theirs = b.report().text();
            assertTrue(ours.contains(file + " → " + here + "\n"), ours);
            assertTrue(theirs.contains(file + " → " + there + "\n"), theirs);
            assertEquals(ours.replace(" → " + here + "\n", " → <target>\n"), theirs.replace(" → " + there + "\n", " → <target>\n"));
            assertEquals(a.report().json().toString().replace(" → " + here, " → <target>"),
                    b.report().json().toString().replace(" → " + there, " → <target>"));
        }
        return b;
    }

    private StreamedReplayTest streamed() throws IOException {
        StreamedReplayTest t = new StreamedReplayTest();
        t.dir = Files.createDirectories(dir.resolve("streamed"));
        return t;
    }

    @Test
    void aDigestDivergenceFarIntoARecordingReportsTheSame() throws IOException {
        StreamedReplayTest t = streamed();
        Verifier.FileResult r = same(t.stubJar(), t.dataRoot(), t.recording(), ReplayDriver.Options.defaults());
        assertEquals(Verifier.Status.DIVERGED, r.status(), r.detail());
        assertEquals(300, r.report().tick());
    }

    @Test
    void anExtraDrawAgainstSummariesReportsTheSame() throws IOException {
        StreamedReplayTest t = streamed();
        Verifier.FileResult r = same(t.stubJar(), t.dataRoot(), t.recording(true), ReplayDriver.Options.defaults());
        assertEquals(Verifier.Status.DIVERGED, r.status(), r.detail());
    }

    private AdmitReplayTest admit() throws IOException {
        AdmitReplayTest t = new AdmitReplayTest();
        t.dir = Files.createDirectories(dir.resolve("admit"));
        return t;
    }

    @Test
    void aConnectionAcrossTheProcessesIsAdmittedInThePassItsAdmitNames() throws IOException {
        AdmitReplayTest t = admit();
        Path jar = t.stubJar();
        Path root = t.dataRoot();
        for (long admitted = 2; admitted <= 3; admitted++) {
            Verifier.FileResult r = same(jar, root, t.recording(admitted), quickReads());
            assertEquals(Verifier.Status.CLEAN, r.status(), r.detail() + (r.report() == null ? "" : "\n" + r.report().text()));
            assertEquals(3, r.ticks());
        }
    }

    /** A copy of {@code from} with the first byte of connection {@code conn}'s first OUT record changed. */
    private static Path editOut(Path from, Path to, int conn) throws IOException {
        try (RrecReader r = RrecReader.open(from)) {
            RrecWriter w = new RrecWriter(to, r.header().flags(), RrecWriter.Options.recording());
            boolean edited = false;
            for (Rec x : r.records()) {
                if (x instanceof Rec.End e) {
                    w.finish(e.reason(), e.lastTick(), e.outcomeJson());
                } else if (x instanceof Rec.Out o && o.conn() == conn && !edited) {
                    byte[] b = o.bytes().clone();
                    b[0] ^= 0x40;
                    w.write(new Rec.Out(conn, b));
                    edited = true;
                } else {
                    w.write(x);
                }
            }
            assertTrue(edited, "the recording has an OUT on connection " + conn);
        }
        return to;
    }

    @Test
    void aByteDivergenceOnAConnectionReportsTheSame() throws IOException {
        AdmitReplayTest t = admit();
        Path edited = editOut(t.recording(2), t.dir.resolve("edited.rrec"), 0);
        Verifier.FileResult r = same(t.stubJar(), t.dataRoot(), edited, quickReads());
        assertEquals(Verifier.Status.DIVERGED, r.status(), r.detail());
    }

    @Test
    void inputAndClientClosesAcrossTheProcessesReplayTheSame() throws IOException {
        PassCloseReplayTest t = new PassCloseReplayTest();
        t.dir = Files.createDirectories(dir.resolve("pass"));
        Path jar = t.stubJar();
        Path root = t.dataRoot();
        for (Path file : List.of(t.recording("answered.rrec", true), t.closedBeforeThePass("closed.rrec"), t.recording("unanswered.rrec", false))) {
            Verifier.FileResult r = same(jar, root, file, quickReads());
            assertEquals(Verifier.Status.CLEAN, r.status(), file + ": " + r.detail() + (r.report() == null ? "" : "\n" + r.report().text()));
        }
    }

    private SavedReplayTest saved() throws IOException {
        SavedReplayTest t = new SavedReplayTest();
        t.dir = Files.createDirectories(dir.resolve("saved"));
        return t;
    }

    @Test
    void savedCharactersCompareTheSame() throws IOException {
        SavedReplayTest t = saved();
        Path jar = t.stubJar("saved", true);
        Path root = t.dataRoot();
        Path lease = t.recording("lease.rrec", ReplayDriver.FINISHED);
        Verifier.FileResult clean = same(jar, root, lease, ReplayDriver.Options.defaults());
        assertEquals(Verifier.Status.CLEAN, clean.status(), clean.detail());
        assertTrue(clean.detail().contains("SAVED compared (2 characters)"), clean.detail());
        Verifier.FileResult diverged = same(jar, root, SavedReplayTest.editSaved(lease, t.dir.resolve("edited.rrec"), "bot_a", 3, 99),
                ReplayDriver.Options.defaults());
        assertEquals(Verifier.Status.DIVERGED, diverged.status(), diverged.detail());
        Verifier.FileResult stopped = same(jar, root, t.recording("stopped.rrec", "server stopped"), ReplayDriver.Options.defaults());
        assertTrue(stopped.detail().contains("SAVED not compared (the recording ended \"server stopped\""), stopped.detail());
    }

    @Test
    void aTargetWithoutSavedSaysSoTheSame() throws IOException {
        SavedReplayTest t = saved();
        Verifier.FileResult r = same(t.stubJar("plain", false), t.dataRoot(), t.recording("lease.rrec", ReplayDriver.FINISHED),
                ReplayDriver.Options.defaults());
        assertTrue(r.detail().contains("SAVED not compared (the target has no saved() returning byte[])"), r.detail());
    }

    private static final long[] INIT = new long[16];

    static {
        for (int i = 0; i < 16; i++) {
            INIT[i] = 1000 + i;
        }
    }

    /** Ticks 1 to {@code ticks} with no connections, each tick's digest the boot's. */
    private Path quiet(String name, int ticks) throws IOException {
        Path file = dir.resolve(name);
        RrecWriter w = new RrecWriter(file, 0, RrecWriter.Options.recording());
        w.write(new Rec.Meta(Leases.META));
        w.write(new Rec.Init(new DigestFrame(0, 0, 0xFFFF, INIT, DigestFrame.Rows.NONE)));
        for (long k = 1; k <= ticks; k++) {
            w.write(new Rec.TickStart(k));
            w.write(new Rec.TickEnd(new DigestFrame(k, 640 * k, 0, new long[0], DigestFrame.Rows.NONE)));
        }
        w.finish("lease-end", ticks, "{\"status\":\"passed\"}");
        return file;
    }

    /**
     * A stub that has a log file and whose third tick does {@code third}; its digest after tick k is the data root's
     * {@code digest-k.bin}.
     */
    private Path thirdTickJar(String name, String third) throws IOException {
        return StubContract.jar(dir, name, """
                    private int ticks;
                    public boolean tickOnce(long timeoutMs) throws Exception {
                        if (++ticks == 3) {
                            %s
                        }
                        return true;
                    }
                    public byte[] digest() throws Exception { return Files.readAllBytes(root.resolve("digest-" + ticks + ".bin")); }
                    public String logFile() { return root.resolve("server.log").toString(); }
                """.formatted(third));
    }

    private Path quietRoot() throws IOException {
        Path root = Files.createDirectories(dir.resolve("quiet-root"));
        for (long k = 0; k <= 5; k++) {
            Files.write(root.resolve("digest-" + k + ".bin"),
                    RecordCodec.encodeServerDigest(new RecordCodec.ServerDigest(2, k, 640 * k, INIT, List.of())));
        }
        Files.writeString(root.resolve("server.log"), "Tick 1\nTick 2\n");
        return root;
    }

    @Test
    void aCallThatThrowsInTheServerFailsTheReplayInTheSameWords() throws IOException {
        Path root = quietRoot();
        Path file = quiet("quiet.rrec", 5);
        Verifier.FileResult unchecked = same(thirdTickJar("unchecked", "throw new IllegalStateException(\"the world is gone\");"), root, file,
                ReplayDriver.Options.defaults());
        assertEquals(Verifier.Status.FAILED, unchecked.status(), unchecked.detail());
        assertTrue(unchecked.detail().startsWith("at tick 3: java.lang.IllegalStateException: the world is gone; "), unchecked.detail());
        assertTrue(unchecked.detail().endsWith("; target log: " + root.resolve("server.log")), unchecked.detail());
        Verifier.FileResult checked = same(
                thirdTickJar("checked", "throw new java.io.IOException(\"no world\", new IllegalArgumentException(\"no conf\"));"), root, file,
                ReplayDriver.Options.defaults());
        assertTrue(checked.detail().startsWith("at tick 3: fastrsc.harness.replay.TargetServer$TargetException: tickOnce failed in the"
                + " target: java.io.IOException: no world; caused by java.lang.IllegalArgumentException: no conf; "), checked.detail());
    }

    @Test
    void aTickThatDoesNotRunDivergesTheSame() throws IOException {
        Verifier.FileResult r = same(thirdTickJar("late", "return false;"), quietRoot(), quiet("quiet.rrec", 5), ReplayDriver.Options.defaults());
        assertEquals(Verifier.Status.DIVERGED, r.status(), r.detail());
        assertEquals(3, r.report().tick());
    }

    /** One process hosts one replay after another, as one loader does; with fresh loaders each replay has its own. */
    @Test
    void aProcessHostsOneReplayAfterAnother() throws IOException {
        SavedReplayTest t = saved();
        Path jar = t.stubJar("saved", true);
        Path lease = t.recording("lease.rrec", ReplayDriver.FINISHED);
        Path edited = SavedReplayTest.editSaved(lease, t.dir.resolve("edited.rrec"), "bot_a", 3, 99);
        for (boolean fresh : new boolean[] {false, true}) {
            Path logs = dir.resolve("logs-" + fresh);
            Verifier.Config config = new Verifier.Config(new Verifier.TargetSpec.Process(host(jar)), List.of(t.dataRoot()), null, logs, null,
                    false, false, ReplayDriver.Options.defaults(), Map.of(), fresh);
            List<Verifier.Status> statuses = new ArrayList<>();
            try (Verifier v = new Verifier(config)) {
                for (Path file : List.of(lease, edited, lease)) {
                    statuses.add(v.verify(file).status());
                }
            }
            assertEquals(List.of(Verifier.Status.CLEAN, Verifier.Status.DIVERGED, Verifier.Status.CLEAN), statuses);
            try (var files = Files.list(logs)) {
                long processes = files.filter(f -> f.getFileName().toString().endsWith(".stderr.log")).count();
                assertEquals(fresh ? 4 : 2, processes, "the one that says what the target is, then one for all or one each");
            }
        }
    }
}
