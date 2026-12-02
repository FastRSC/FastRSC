package fastrsc.harness.compare;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertInstanceOf;
import static org.junit.jupiter.api.Assertions.assertTrue;

import fastrsc.harness.Leases;
import fastrsc.harness.recording.Meta;
import fastrsc.harness.rrec.DigestFrame;
import fastrsc.harness.rrec.Rec;
import fastrsc.harness.rrec.RrecWriter;
import java.io.IOException;
import java.nio.file.Path;
import java.util.List;
import java.util.function.Function;
import java.util.function.LongFunction;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;
import tools.jackson.databind.JsonNode;

class ComparatorTest {

    @TempDir
    Path dir;

    private static final LongFunction<byte[]> BUNDLE = k -> Leases.frame(234, (int) k, 7);

    private Path write(String name, Leases l) throws IOException {
        return l.write(dir.resolve(name), RrecWriter.Options.recording());
    }

    private Path expected() throws IOException {
        return write("expected.rrec", Leases.oneClient(5, BUNDLE));
    }

    private Path actual(LongFunction<byte[]> bundle, Function<Rec, Rec> edit) throws IOException {
        Leases l = Leases.oneClient(5, bundle);
        l.records.replaceAll(edit::apply);
        return write("actual.rrec", l);
    }

    private static Function<Rec, Rec> tickEnd(long tick, Function<DigestFrame, DigestFrame> edit) {
        return r -> r instanceof Rec.TickEnd t && t.tick() == tick ? new Rec.TickEnd(edit.apply(t.digest())) : r;
    }

    @Test
    void identicalRecordingsAgree() throws IOException {
        OfflineDiff.Result r = OfflineDiff.run(expected(), actual(BUNDLE, Function.identity()), List.of());
        assertTrue(r.same());
        assertEquals(6, r.ticksCompared());
    }

    @Test
    void aDifferingByteIsPlacedInItsFrame() throws IOException {
        Path a = actual(k -> Leases.frame(234, (int) k, k == 3 ? 8 : 7), Function.identity());
        DivergenceReport report = OfflineDiff.run(expected(), a, List.of()).report();
        assertEquals(3, report.tick());
        Finding.Bytes b = assertInstanceOf(Finding.Bytes.class, report.findings().getFirst());
        assertEquals(0, b.conn());
        assertEquals(Normaliser.Part.IN_TICK, b.part());
        assertEquals(2, b.frameIndex(), "after the 79");
        assertEquals(3, b.frameCount());
        assertEquals(234, b.opcode());
        assertEquals(4, b.frameOffset(), "length, opcode, the tick byte, then the differing one");
        assertEquals(8, b.segmentOffset());
        assertTrue(b.expectedHex().contains("[07]"), b.expectedHex());
        assertTrue(b.actualHex().contains("[08]"), b.actualHex());
        assertEquals(1, report.findings().size(), "the digests agree");
    }

    @Test
    void aShorterSegmentDivergesWhereItEnds() throws IOException {
        Path a = actual(k -> k == 2 ? new byte[0] : BUNDLE.apply(k), Function.identity());
        DivergenceReport report = OfflineDiff.run(expected(), a, List.of()).report();
        assertEquals(2, report.tick());
        Finding.Bytes b = assertInstanceOf(Finding.Bytes.class, report.findings().getFirst());
        assertEquals(12, b.expectedLength());
        assertEquals(7, b.actualLength());
        assertEquals(5, b.segmentOffset(), "the 79, then the 234's length against the 248's");
        assertEquals("248 LOCKSTEP_TICK_END", b.actualFrame());
    }

    @Test
    void aBundleWithoutItsEndFrameIsNamed() throws IOException {
        Path a = write("actual.rrec", Leases.oneClient(5, BUNDLE, k -> k != 2));
        DivergenceReport report = OfflineDiff.run(expected(), a, List.of()).report();
        assertEquals(2, report.tick());
        assertTrue(report.findings().stream().anyMatch(f -> f instanceof Finding.Bundle bu
                && bu.lastFrame().equals("234 SEND_UPDATE_PLAYERS")), report.findings().toString());
    }

    @Test
    void aDigestDifferenceWithEqualBytesIsNotYetVisible() throws IOException {
        Path a = actual(BUNDLE, tickEnd(2, d -> new DigestFrame(d.tick(), d.nowMs(), d.mask(), new long[] {-5}, d.rng())));
        DivergenceReport report = OfflineDiff.run(expected(), a, List.of()).report();
        assertEquals(2, report.tick());
        Finding.Digest d = assertInstanceOf(Finding.Digest.class, report.findings().getFirst());
        assertEquals(List.of("players.pos"), d.categories());
        assertTrue(d.notYetVisible());
        assertTrue(report.text().contains("not yet visible"), report.text());
    }

    @Test
    void rngCountersNameTheFirstStreamAndTheLastTickTheyAgreed() throws IOException {
        Path a = actual(BUNDLE, tickEnd(3, d -> new DigestFrame(d.tick(), d.nowMs(), d.mask(), d.hashes(),
                new DigestFrame.Rows(List.of(new DigestFrame.RngRow("npc.walk", 12, 1), new DigestFrame.RngRow("global", 0, 7))))));
        DivergenceReport report = OfflineDiff.run(expected(), a, List.of()).report();
        assertEquals(3, report.tick());
        Finding.Digest d = assertInstanceOf(Finding.Digest.class, report.findings().getFirst());
        assertTrue(d.categories().isEmpty());
        assertEquals(List.of(new Finding.RngDiff.Row("global", 0, 6L, 7L), new Finding.RngDiff.Row("npc.walk", 12, null, 1L)), d.rng());
        assertEquals(2, d.rngDiffering());
        assertEquals(2, report.rngAgreedThrough());
        assertTrue(report.text().contains("rng      first stream: global/0 6 / 7; 2 streams differ — agreed up to tick 2"),
                report.text());
        assertTrue(report.text().contains("npc.walk/12 - / 1"), report.text());
        assertEquals("global", report.json().at("/rng/first/purpose").asString(), report.json().toString());
    }

    /** A recording in format 3 keeps a summary per purpose: the stream count and the sum of its rows' terms. */
    private Path groupedExpected() throws IOException {
        Leases l = Leases.oneClient(5, BUNDLE);
        l.records.replaceAll(r -> r instanceof Rec.TickEnd t ? new Rec.TickEnd(t.digest().grouped()) : r);
        return write("grouped.rrec", l);
    }

    @Test
    void rowsAgreeWithTheSummariesOfTheSameRows() throws IOException {
        OfflineDiff.Result r = OfflineDiff.run(groupedExpected(), actual(BUNDLE, Function.identity()), List.of());
        assertTrue(r.same(), () -> r.report().text());
        assertEquals(6, r.ticksCompared());
    }

    /** One draw more on a stream, against a summarised recording: its tick and its purpose, and how to find the stream. */
    @Test
    void anExtraDrawAgainstSummariesNamesItsPurposeAndTick() throws IOException {
        Path a = actual(BUNDLE, tickEnd(3, d -> new DigestFrame(d.tick(), d.nowMs(), d.mask(), d.hashes(),
                new DigestFrame.Rows(List.of(new DigestFrame.RngRow("global", 0, 7))))));
        DivergenceReport report = OfflineDiff.run(groupedExpected(), a, List.of()).report();
        assertEquals(3, report.tick());
        Finding.Digest d = assertInstanceOf(Finding.Digest.class, report.findings().getFirst());
        assertEquals(List.of(new Finding.RngDiff.Group("global", 1, 1)), d.rng());
        assertEquals(1, d.rngDiffering());
        assertEquals(2, report.rngAgreedThrough());
        assertTrue(report.text().contains("rng      first purpose: global 1 / 1 streams, their rows differ — agreed up to tick 2"),
                report.text());
        assertTrue(report.text().contains("rrec diff the two"), report.text());
        assertEquals("global", report.json().at("/rng/first/purpose").asString(), report.json().toString());
    }

    @Test
    void aStreamDrawnOnOneSideOnlyCountsInItsPurpose() throws IOException {
        Path a = actual(BUNDLE, tickEnd(4, d -> new DigestFrame(d.tick(), d.nowMs(), d.mask(), d.hashes(),
                new DigestFrame.Rows(List.of(new DigestFrame.RngRow("global", 0, 7), new DigestFrame.RngRow("npc-roam", 12, 1))))));
        DivergenceReport report = OfflineDiff.run(groupedExpected(), a, List.of()).report();
        assertEquals(4, report.tick());
        Finding.Digest d = assertInstanceOf(Finding.Digest.class, report.findings().getFirst());
        assertEquals(List.of(new Finding.RngDiff.Group("npc-roam", 0, 1)), d.rng());
    }

    @Test
    void aJoinOnAnotherIndexIsAControlDivergence() throws IOException {
        Path a = actual(BUNDLE, r -> r instanceof Rec.Join j ? new Rec.Join(j.conn(), j.tick(), 2) : r);
        DivergenceReport report = OfflineDiff.run(expected(), a, List.of()).report();
        assertEquals(1, report.tick());
        Finding.ConnEvent c = assertInstanceOf(Finding.ConnEvent.class, report.findings().getFirst());
        assertEquals("join", c.what());
        assertEquals("tick 1 index 2", c.actual());
    }

    @Test
    void anAdmissionBeforeAnotherTickIsAControlDivergence() throws IOException {
        Path a = actual(BUNDLE, r -> r instanceof Rec.Admit x ? new Rec.Admit(x.conn(), 1) : r);
        DivergenceReport report = OfflineDiff.run(expected(), a, List.of()).report();
        assertEquals(0, report.tick());
        Finding.ConnEvent c = assertInstanceOf(Finding.ConnEvent.class, report.findings().getFirst());
        assertEquals("admit", c.what());
    }

    @Test
    void aDifferentBootIsAnInitDivergence() throws IOException {
        Path a = actual(BUNDLE, r -> r instanceof Rec.Init i
                ? new Rec.Init(new DigestFrame(-1, 0, 0xFFFF, new long[16], DigestFrame.Rows.NONE)) : r);
        DivergenceReport report = OfflineDiff.run(expected(), a, List.of()).report();
        assertEquals(Rec.NO_TICK, report.tick());
        assertTrue(report.text().startsWith("DIVERGENCE at INIT"), report.text());
    }

    @Test
    void trailingBytesAfterTheLastTickDiverge() throws IOException {
        Leases l = Leases.oneClient(5, BUNDLE);
        l.out(0, new byte[] {1, 2});
        DivergenceReport report = OfflineDiff.run(expected(), write("actual.rrec", l), List.of()).report();
        Finding.Bytes b = assertInstanceOf(Finding.Bytes.class, report.findings().getFirst());
        assertEquals(0, b.expectedLength());
        assertEquals(2, b.actualLength());
    }

    @Test
    void theReportNamesConnectionInputsAndContext() throws IOException {
        Leases l = Leases.oneClient(5, k -> Leases.frame(234, (int) k, k == 3 ? 8 : 7));
        l.records.add(l.records.size() - 6, new Rec.Async("login-late", 2, "conn #0"));
        DivergenceReport report = OfflineDiff.run(expected(), write("actual.rrec", l), List.of()).report();
        String text = report.text();
        assertTrue(text.startsWith("DIVERGENCE at tick 3 — uranium, embedded1, lease \"LeasesTest#one seed=7\""), text);
        assertTrue(text.contains("conn     #0  bot  custom 10010  index 1"), text);
        assertTrue(text.contains("bytes    in-tick, frame 2/3, 234 SEND_UPDATE_PLAYERS, byte 4 of the frame"), text);
        assertTrue(text.contains("inputs   tick 3: #0 bot → 1 packets [187 WALK_TO_POINT 6 B]"), text);
        assertTrue(text.contains("inputs   tick 1: #0 bot → 1 packets [0 LOGIN 7 B]"), text);
        assertTrue(text.contains("nearby   ASYNC login-late at tick 2 (conn #0), actual side"), text);
        JsonNode json = report.json();
        assertEquals("Bytes", json.get("findings").get(0).get("kind").asString());
        assertEquals("bot", json.get("conn").get("username").asString());
        assertFalse(json.get("inputs").isEmpty());
        String serialised = Meta.JSON.writeValueAsString(json);
        assertTrue(serialised.contains("\"rngAgreedThrough\""), serialised);
    }

    @Test
    void aTwoThirtyFiveConnectionIsReportedInItsOwnProtocol() throws IOException {
        Path e = write("expected.rrec", Leases.oneAuthenticClient(5, k -> new int[] {(int) k, 7}, k -> true));
        assertTrue(OfflineDiff.run(e, write("same.rrec", Leases.oneAuthenticClient(5, k -> new int[] {(int) k, 7}, k -> true)), List.of()).same());
        Path a = write("actual.rrec", Leases.oneAuthenticClient(5, k -> new int[] {(int) k, k == 3 ? 8 : 7}, k -> true));
        DivergenceReport report = OfflineDiff.run(e, a, List.of()).report();
        String text = report.text();
        assertTrue(text.contains("conn     #0  bot  authentic 235  index 1"), text);
        assertTrue(text.contains("bytes    in-tick, frame 2/3, 234 SEND_UPDATE_PLAYERS, byte 1 of the frame"), text);
        assertTrue(text.contains("inputs   tick 3: #0 bot → 1 packets [187 WALK_TO_POINT 6 B]"), text);
        assertTrue(text.contains("inputs   tick 0: #0 bot → 1 packets [0 LOGIN 12 B]"), text);
        assertEquals(235, report.json().get("conn").get("clientVersion").asInt());

        Path unended = write("unended.rrec", Leases.oneAuthenticClient(5, k -> new int[] {(int) k, 7}, k -> k != 2));
        Finding.Bundle b = assertInstanceOf(Finding.Bundle.class, OfflineDiff.run(e, unended, List.of()).report().findings().getLast());
        assertTrue(b.summary().contains("234 SEND_UPDATE_PLAYERS"), b.summary());
    }

    /** {@code r} placed right after tick {@code tick}'s TICK_START. */
    private static Leases insertInTick(Leases l, long tick, Rec r) {
        for (int i = 0; i < l.records.size(); i++) {
            if (l.records.get(i) instanceof Rec.TickStart t && t.tick() == tick) {
                l.records.add(i + 1, r);
                return l;
            }
        }
        throw new IllegalArgumentException("no tick " + tick);
    }

    @Test
    void aDivergenceFarIntoALongLeaseKeepsItsContext() throws IOException {
        long at = 150;
        Leases e = Leases.oneClient(200, BUNDLE);
        Leases a = Leases.oneClient(200, k -> Leases.frame(234, (int) k, k == at ? 8 : 7));
        for (Leases l : List.of(e, a)) {
            insertInTick(l, at - 20, new Rec.Async("fence-timeout", at - 20, "far before"));
            insertInTick(l, at - 3, new Rec.Async("fence-timeout", at - 3, "before"));
            insertInTick(l, at + 4, new Rec.Async("fence-timeout", at + 4, "after"));
        }
        DivergenceReport report = OfflineDiff.run(write("e.rrec", e), write("a.rrec", a), List.of()).report();
        assertEquals(at, report.tick());
        Finding.Bytes b = assertInstanceOf(Finding.Bytes.class, report.findings().getFirst());
        assertEquals(2, b.frameIndex());
        assertTrue(b.expectedHex().startsWith("… ") && b.expectedHex().contains("[07]"), b.expectedHex());
        assertEquals(32, b.expectedHex().substring(0, b.expectedHex().indexOf('[')).split(" ").length - 1,
                "32 bytes before the differing one, though the window let go of the stream's start");
        String text = report.text();
        assertTrue(text.contains("conn     #0  bot  custom 10010  index 1"), text);
        for (long t = at; t >= at - 3; t--) {
            assertTrue(text.contains("inputs   tick " + t + ": #0 bot → 1 packets [187 WALK_TO_POINT 6 B]"), text);
        }
        assertTrue(text.contains("nearby   ASYNC fence-timeout at tick " + (at - 3) + " (before)"), text);
        assertTrue(text.contains("nearby   ASYNC fence-timeout at tick " + (at + 4) + " (after)"), text);
        assertFalse(text.contains("far before"), text);
        assertTrue(report.expected().conns().get(0).out().base() > 0, "the outbound stream's start was let go");
        assertTrue(report.expected().conns().get(0).in().base() > 0, "and the inbound stream's");
        assertTrue(report.expected().ticks().size() <= DivergenceReport.WINDOW);
    }

    @Test
    void savedCharactersCompareAsTheFilesClose() throws IOException {
        Leases e = Leases.oneClient(2, BUNDLE).add(new Rec.Saved("bot", 0b1010, new long[] {1, 9}));
        Leases a = Leases.oneClient(2, BUNDLE).add(new Rec.Saved("bot", 0b1010, new long[] {1, 8}));
        DivergenceReport report = OfflineDiff.run(write("e.rrec", e), write("a.rrec", a), List.of()).report();
        Finding.Saved s = assertInstanceOf(Finding.Saved.class, report.findings().getFirst());
        assertEquals(List.of("players.inv"), s.categories());
        Leases none = Leases.oneClient(2, BUNDLE);
        Finding.Saved missing = assertInstanceOf(Finding.Saved.class,
                OfflineDiff.run(write("e.rrec", e), write("n.rrec", none), List.of()).report().findings().getFirst());
        assertFalse(missing.actualHas());
    }

    @Test
    void dumpsDiffByEntityKey() {
        JsonNode e = Meta.JSON.readTree("""
                {"players.inv":[{"key":"bot_cook","slots":[[349,1]]},{"key":"other","slots":[]}]}""");
        JsonNode a = Meta.JSON.readTree("""
                {"players.inv":[{"key":"other","slots":[]},{"key":"bot_cook","slots":[[350,1]]}]}""");
        List<DumpDiff.Entry> d = DumpDiff.diff(e, a, 10);
        assertEquals(List.of(new DumpDiff.Entry("players.inv/bot_cook/slots/0/0", "349", "350")), d);
    }

    @Test
    void rngRowsAndGroundTilesDiffByTheirKeys() {
        JsonNode e = Meta.JSON.readTree("""
                {"rng":[{"purpose":"global","owner":0,"counter":5},{"purpose":"npc.walk","owner":3,"counter":2}],
                 "ground":[{"x":120,"y":648,"items":[{"id":20,"owner":0}]}]}""");
        JsonNode a = Meta.JSON.readTree("""
                {"rng":[{"purpose":"npc.walk","owner":3,"counter":3}],
                 "ground":[{"x":121,"y":648,"items":[]},{"x":120,"y":648,"items":[{"id":20,"owner":0}]}]}""");
        assertEquals(List.of(
                new DumpDiff.Entry("rng/global,0", "{\"purpose\":\"global\",\"owner\":0,\"counter\":5}", "absent"),
                new DumpDiff.Entry("rng/npc.walk,3/counter", "2", "3"),
                new DumpDiff.Entry("ground/121,648", "absent", "{\"x\":121,\"y\":648,\"items\":[]}")),
                DumpDiff.diff(e, a, 10));
    }
}
