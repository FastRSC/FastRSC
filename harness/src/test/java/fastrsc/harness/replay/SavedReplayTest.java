package fastrsc.harness.replay;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertInstanceOf;
import static org.junit.jupiter.api.Assertions.assertTrue;

import fastrsc.harness.Leases;
import fastrsc.harness.compare.Finding;
import fastrsc.harness.rrec.DigestFrame;
import fastrsc.harness.rrec.Rec;
import fastrsc.harness.rrec.RecordCodec;
import fastrsc.harness.rrec.RrecReader;
import fastrsc.harness.rrec.RrecWriter;
import java.io.IOException;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.List;
import java.util.Map;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

/**
 * The end of a replay compares the target's {@code saved()} with the recording's SAVED records. The
 * target is a stub contract that runs no world: its digest and its saved characters are files in the
 * data root, and the recording has no ticks.
 */
class SavedReplayTest {

    private static final long[] INIT = new long[16];

    static {
        for (int i = 0; i < 16; i++) {
            INIT[i] = 1000 + i;
        }
    }

    private static final List<Rec.Saved> SAVED = List.of(
            new Rec.Saved("bot_a", 0b1011, new long[] {11, 12, 13}),
            new Rec.Saved("bot_b", 0b1, new long[] {21}));

    @TempDir
    Path dir;

    /** A stub contract jar; {@code saved} adds {@code saved()}, which returns the data root's {@code saved.bin}. */
    private Path stubJar(String name, boolean saved) throws IOException {
        return StubContract.jar(dir, name, """
                    public boolean tickOnce(long timeoutMs) { return true; }
                    public byte[] digest() throws Exception { return Files.readAllBytes(root.resolve("digest.bin")); }
                """ + (saved ? "    public byte[] saved() throws Exception { return Files.readAllBytes(root.resolve(\"saved.bin\")); }\n" : ""));
    }

    /** The data root the stub reads: its INIT digest, and {@link #SAVED} as {@code saved()} encodes it. */
    private Path dataRoot() throws IOException {
        Path root = Files.createDirectories(dir.resolve("root"));
        Files.write(root.resolve("digest.bin"), RecordCodec.encodeServerDigest(new RecordCodec.ServerDigest(2, 0, 0, INIT, List.of())));
        Files.write(root.resolve("saved.bin"), RecordCodec.encodeSaved(SAVED));
        return root;
    }

    /** A recording with no ticks that {@code recordTo(null)} closed: META, INIT, SAVED, END. */
    private Path recording(String name, String endReason) throws IOException {
        Path file = dir.resolve(name);
        RrecWriter w = new RrecWriter(file, 0, RrecWriter.Options.recording());
        w.write(new Rec.Meta(Leases.META));
        w.write(new Rec.Init(new DigestFrame(0, 0, 0xFFFF, INIT, DigestFrame.Rows.NONE)));
        for (Rec.Saved s : SAVED) {
            w.write(s);
        }
        w.finish(endReason, Rec.NO_TICK, "{\"status\":\"passed\"}");
        return file;
    }

    /** A copy of {@code from} with {@code username}'s SAVED hash of {@code category} set to {@code value}. */
    static Path editSaved(Path from, Path to, String username, int category, long value) throws IOException {
        try (RrecReader r = RrecReader.open(from)) {
            RrecWriter w = new RrecWriter(to, r.header().flags(), RrecWriter.Options.recording());
            for (Rec x : r.records()) {
                switch (x) {
                    case Rec.End e -> w.finish(e.reason(), e.lastTick(), e.outcomeJson());
                    case Rec.Saved s when s.username().equals(username) -> {
                        if ((s.mask() & (1 << category)) == 0) {
                            throw new IllegalArgumentException(username + " has no hash of category " + category);
                        }
                        long[] h = s.hashes().clone();
                        h[Integer.bitCount(s.mask() & ((1 << category) - 1))] = value;
                        w.write(new Rec.Saved(username, s.mask(), h));
                    }
                    default -> w.write(x);
                }
            }
        }
        return to;
    }

    private Verifier.FileResult verify(Path jar, Path file) throws IOException {
        Verifier.Config config = new Verifier.Config(jar, List.of(dataRoot()), null, dir.resolve("logs"), null, false, false,
                ReplayDriver.Options.defaults(), Map.of(), false);
        try (Verifier v = new Verifier(config)) {
            return v.verify(file);
        }
    }

    @Test
    void theEndComparesEverySavedCharacter() throws IOException {
        Verifier.FileResult r = verify(stubJar("saved", true), recording("lease.rrec", ReplayDriver.FINISHED));
        assertEquals(Verifier.Status.CLEAN, r.status(), r.detail());
        assertTrue(r.savedCompared());
        assertTrue(r.detail().contains("SAVED compared (2 characters)"), r.detail());
    }

    @Test
    void anEditedSavedHashInACopyIsCaught() throws IOException {
        Path lease = recording("lease.rrec", ReplayDriver.FINISHED);
        Path edited = editSaved(lease, dir.resolve("edited.rrec"), "bot_a", 3, 99);
        Verifier.FileResult r = verify(stubJar("saved", true), edited);
        assertEquals(Verifier.Status.DIVERGED, r.status(), r.detail());
        Finding.Saved f = assertInstanceOf(Finding.Saved.class, r.report().findings().getFirst());
        assertEquals("bot_a", f.username());
        assertEquals(List.of("players.inv"), f.categories());
        assertEquals(1, r.report().findings().size(), r.report().text());
        assertTrue(r.report().text().contains("saved character bot_a differs: players.inv"), r.report().text());
    }

    @Test
    void aTargetWithoutSavedComparesNothingAndSaysSo() throws IOException {
        Path lease = recording("lease.rrec", ReplayDriver.FINISHED);
        Verifier.FileResult r = verify(stubJar("plain", false), editSaved(lease, dir.resolve("edited.rrec"), "bot_a", 3, 99));
        assertEquals(Verifier.Status.CLEAN, r.status(), r.detail());
        assertFalse(r.savedCompared());
        assertTrue(r.detail().contains("SAVED not compared (the target has no saved() returning byte[])"), r.detail());
    }

    @Test
    void aRecordingNotEndedByRecordToHasNoSavedToCompare() throws IOException {
        Verifier.FileResult r = verify(stubJar("saved", true), recording("stopped.rrec", "server stopped"));
        assertEquals(Verifier.Status.CLEAN, r.status(), r.detail());
        assertFalse(r.savedCompared());
        assertTrue(r.detail().contains("SAVED not compared (the recording ended \"server stopped\", not by recordTo(null))"), r.detail());
    }
}
