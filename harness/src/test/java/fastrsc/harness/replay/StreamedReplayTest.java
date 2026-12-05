package fastrsc.harness.replay;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertInstanceOf;
import static org.junit.jupiter.api.Assertions.assertTrue;

import fastrsc.harness.Leases;
import fastrsc.harness.compare.DivergenceReport;
import fastrsc.harness.compare.Finding;
import fastrsc.harness.rrec.DigestFrame;
import fastrsc.harness.rrec.Layout;
import fastrsc.harness.rrec.Rec;
import fastrsc.harness.rrec.RecordCodec;
import fastrsc.harness.rrec.RrecWriter;
import java.io.IOException;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.List;
import java.util.Map;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

/**
 * A replay streams its recording: the report of a divergence far into a long one still carries the
 * context either side of it. The target is a stub whose digest after its n-th tick is the data root's
 * {@code digest-n.bin}; the recording has no connections.
 */
class StreamedReplayTest {

    private static final int TICKS = 400;
    private static final long DIVERGES = 300;
    private static final long[] INIT = new long[16];

    static {
        for (int i = 0; i < 16; i++) {
            INIT[i] = 1000 + i;
        }
    }

    @TempDir
    Path dir;

    private static List<DigestFrame.RngRow> rows(long k) {
        return rows(k, Long.MAX_VALUE);
    }

    /** The rows after tick {@code k} when the target drew once more on {@code npc-roam-start/3} in tick {@code extra}. */
    private static List<DigestFrame.RngRow> rows(long k, long extra) {
        return List.of(new DigestFrame.RngRow("global", 0, k), new DigestFrame.RngRow("npc-roam", k % 7, 1),
                new DigestFrame.RngRow("npc-roam-start", 3, k + (k >= extra ? 1 : 0)),
                new DigestFrame.RngRow("npc-roam-start", 4, k));
    }

    private static long[] hashesAfter(long k) {
        long[] h = INIT.clone();
        h[0] = k == DIVERGES ? -1 : 500 + k;
        return h;
    }

    /** Ticks 1 to {@link #TICKS}, a chunk every 16, with ASYNC records near the divergence and far from it. */
    private Path recording() throws IOException {
        return recording(false);
    }

    /** {@code grouped}: each TICK_END keeps a summary per purpose, as the reference's recorder writes format 3. */
    private Path recording(boolean grouped) throws IOException {
        Path file = dir.resolve(grouped ? "grouped.rrec" : "long.rrec");
        RrecWriter w = new RrecWriter(file, 0, new RrecWriter.Options(Layout.CODEC_ZSTD, 3, 16, 1 << 20));
        w.write(new Rec.Meta(Leases.META));
        w.write(new Rec.Init(new DigestFrame(0, 0, 0xFFFF, INIT, DigestFrame.Rows.NONE)));
        for (long k = 1; k <= TICKS; k++) {
            w.write(new Rec.TickStart(k));
            if (k == DIVERGES - 20 || k == DIVERGES - 2 || k == DIVERGES + 3 || k == DIVERGES + 9) {
                w.write(new Rec.Async("fence-timeout", k, "at " + k));
            }
            if (k == DIVERGES - 1) {
                w.write(new Rec.Mark("the case before"));
            }
            DigestFrame end = new DigestFrame(k, 640 * k, 1, new long[] {500 + k}, new DigestFrame.Rows(rows(k)));
            w.write(new Rec.TickEnd(grouped ? end.grouped() : end));
        }
        w.finish("finished", TICKS, "{\"status\":\"passed\"}");
        return file;
    }

    private Path dataRoot() throws IOException {
        Path root = Files.createDirectories(dir.resolve("root"));
        Files.write(root.resolve("digest-0.bin"), RecordCodec.encodeServerDigest(new RecordCodec.ServerDigest(2, 0, 0, INIT, List.of())));
        for (long k = 1; k <= TICKS; k++) {
            Files.write(root.resolve("digest-" + k + ".bin"),
                    RecordCodec.encodeServerDigest(new RecordCodec.ServerDigest(2, k, 640 * k, hashesAfter(k), rows(k))));
        }
        return root;
    }

    private Path stubJar() throws IOException {
        return StubContract.jar(dir, "ticking", """
                    private int ticks;
                    public boolean tickOnce(long timeoutMs) { ticks++; return true; }
                    public byte[] digest() throws Exception { return Files.readAllBytes(root.resolve("digest-" + ticks + ".bin")); }
                """);
    }

    @Test
    void aDivergenceFarIntoTheRecordingKeepsItsContext() throws IOException {
        Verifier.Config config = new Verifier.Config(stubJar(), List.of(dataRoot()), null, dir.resolve("logs"), null, false, false,
                ReplayDriver.Options.defaults(), Map.of(), false);
        Verifier.FileResult r;
        try (Verifier v = new Verifier(config)) {
            r = v.verify(recording());
        }
        assertEquals(Verifier.Status.DIVERGED, r.status(), r.detail());
        DivergenceReport report = r.report();
        assertEquals(DIVERGES, report.tick());
        Finding.Digest d = assertInstanceOf(Finding.Digest.class, report.findings().getFirst());
        assertEquals(List.of("players.pos"), d.categories());
        assertEquals(DIVERGES, report.rngAgreedThrough(), "the streams drew alike");
        String text = report.text();
        assertTrue(text.contains("nearby   ASYNC fence-timeout at tick " + (DIVERGES - 2) + " (at " + (DIVERGES - 2) + ")"), text);
        assertTrue(text.contains("nearby   MARK at tick " + (DIVERGES - 1) + ": the case before"), text);
        assertTrue(text.contains("nearby   ASYNC fence-timeout at tick " + (DIVERGES + 3)), "read past the divergence: " + text);
        assertFalse(text.contains("at tick " + (DIVERGES - 20)), text);
        assertFalse(text.contains("at tick " + (DIVERGES + 9)), text);
        assertEquals(DIVERGES + DivergenceReport.CONTEXT_TICKS, report.expected().lastTick());
        assertTrue(report.expected().ticks().size() <= DivergenceReport.WINDOW, "the recording held its window only");
        assertTrue(report.actual().ticks().size() <= DivergenceReport.WINDOW);
        assertEquals(1, report.expected().firstTick());
    }

    /**
     * The target draws once more on one stream at {@link #DIVERGES}, and its state agrees: against a recording that
     * keeps only summaries the replay stops there, naming the purpose; the stream is the rows' business.
     */
    @Test
    void anExtraDrawAgainstSummariesIsCaughtAtItsTickAndPurpose() throws IOException {
        Path root = dataRoot();
        for (long k = DIVERGES; k <= TICKS; k++) {
            long[] agreeing = INIT.clone();
            agreeing[0] = 500 + k;
            Files.write(root.resolve("digest-" + k + ".bin"), RecordCodec.encodeServerDigest(
                    new RecordCodec.ServerDigest(2, k, 640 * k, agreeing, rows(k, DIVERGES))));
        }
        Verifier.Config config = new Verifier.Config(stubJar(), List.of(root), null, dir.resolve("logs"), null, false, false,
                ReplayDriver.Options.defaults(), Map.of(), false);
        Verifier.FileResult r;
        try (Verifier v = new Verifier(config)) {
            r = v.verify(recording(true));
        }
        assertEquals(Verifier.Status.DIVERGED, r.status(), r.detail());
        DivergenceReport report = r.report();
        assertEquals(DIVERGES, report.tick());
        Finding.Digest d = assertInstanceOf(Finding.Digest.class, report.findings().getFirst());
        assertTrue(d.categories().isEmpty(), d.categories().toString());
        assertEquals(List.of(new Finding.RngDiff.Group("npc-roam-start", 2, 2)), d.rng());
        assertEquals(DIVERGES - 1, report.rngAgreedThrough());
        assertTrue(report.text().contains("first purpose: npc-roam-start 2 / 2 streams, their rows differ"), report.text());
    }

    @Test
    void aCleanReplayOfSummariesCountsEveryTick() throws IOException {
        Path root = dataRoot();
        long[] agreeing = INIT.clone();
        agreeing[0] = 500 + DIVERGES;
        Files.write(root.resolve("digest-" + DIVERGES + ".bin"), RecordCodec.encodeServerDigest(
                new RecordCodec.ServerDigest(2, DIVERGES, 640 * DIVERGES, agreeing, rows(DIVERGES))));
        Verifier.Config config = new Verifier.Config(stubJar(), List.of(root), null, dir.resolve("logs"), null, false, false,
                ReplayDriver.Options.defaults(), Map.of(), false);
        try (Verifier v = new Verifier(config)) {
            Verifier.FileResult r = v.verify(recording(true));
            assertEquals(Verifier.Status.CLEAN, r.status(), r.detail());
            assertEquals(TICKS, r.ticks());
        }
    }

    @Test
    void aCleanReplayCountsEveryTick() throws IOException {
        Path root = dataRoot();
        long[] agreeing = INIT.clone();
        agreeing[0] = 500 + DIVERGES;
        Files.write(root.resolve("digest-" + DIVERGES + ".bin"), RecordCodec.encodeServerDigest(
                new RecordCodec.ServerDigest(2, DIVERGES, 640 * DIVERGES, agreeing, rows(DIVERGES))));
        Verifier.Config config = new Verifier.Config(stubJar(), List.of(root), null, dir.resolve("logs"), null, false, false,
                ReplayDriver.Options.defaults(), Map.of(), false);
        try (Verifier v = new Verifier(config)) {
            Verifier.FileResult r = v.verify(recording());
            assertEquals(Verifier.Status.CLEAN, r.status(), r.detail());
            assertEquals(TICKS, r.ticks());
        }
    }
}
