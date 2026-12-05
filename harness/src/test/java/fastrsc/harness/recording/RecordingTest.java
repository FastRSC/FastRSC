package fastrsc.harness.recording;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertInstanceOf;
import static org.junit.jupiter.api.Assertions.assertTrue;

import fastrsc.harness.Leases;
import fastrsc.harness.rrec.DigestFrame;
import fastrsc.harness.rrec.Header;
import fastrsc.harness.rrec.Layout;
import fastrsc.harness.rrec.Rec;
import fastrsc.harness.rrec.Rec.FenceKind;
import fastrsc.harness.rrec.RrecWriter;
import java.io.IOException;
import java.nio.file.Path;
import java.util.List;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

class RecordingTest {

    @TempDir
    Path dir;

    private static Recording of(Leases l) {
        Recording r = new Recording(Path.of("mem"), new Header(Layout.FORMAT_VERSION, 0), Recording.WHOLE);
        l.records.forEach(r::accept);
        return r;
    }

    @Test
    void segmentsFollowTheFences() {
        Recording r = of(Leases.oneClient(3, k -> new byte[0]));
        ConnLog c = r.conns().get(0);
        ConnLog.Segment s0 = c.segment(0);
        assertEquals(0, s0.start());
        assertEquals(4 + 6, s0.preEnd(), "session ID and config before tick 0");
        assertEquals(10, s0.end(), "nothing during tick 0");
        ConnLog.Segment s1 = c.segment(1);
        assertEquals(10, s1.start());
        assertEquals(11, s1.preEnd(), "the login response between ticks");
        assertEquals(11 + 4 + 3, s1.end(), "79 and 248");
        ConnLog.Segment s2 = c.segment(2);
        assertEquals(s1.end(), s2.start());
        assertEquals(s2.start(), s2.preEnd(), "no fence moved: nothing between ticks");
    }

    @Test
    void inputsAfterTheLastTickAreDueBeforeTicksThatNeverRan() {
        Leases l = Leases.oneClient(2, k -> new byte[0]);
        l.add(new Rec.ConnOpen(1, 2, 3, false));
        l.add(new Rec.In(1, 4, Leases.inFrame(19)));
        l.add(new Rec.Deliver(1, 3, 3));
        Recording r = of(l);
        var after = r.dueAfter(2);
        assertEquals(List.of(3L), List.copyOf(after.keySet()));
        assertEquals(2, after.get(3L).size());
        assertTrue(r.dueAfter(Rec.NO_TICK).containsKey(0L), "a lease with no tick replays everything after INIT");
    }

    @Test
    void aFenceIsLookedUpExactly() {
        ConnLog c = of(Leases.oneClient(3, k -> new byte[0])).conns().get(0);
        assertTrue(c.fenced(0, FenceKind.PRE));
        assertTrue(!c.fenced(0, FenceKind.END), "nothing was written during tick 0");
        assertTrue(c.fenced(2, FenceKind.END));
        assertTrue(!c.fenced(2, FenceKind.PRE));
    }

    @Test
    void anUnmovedFenceKeepsTheLastOffset() {
        Leases l = new Leases().meta().init();
        l.add(new Rec.ConnOpen(0, 1, 0, false));
        l.out(0, new byte[5]);
        l.tickStart(0, 0);
        l.tickEnd(0, 1, List.of(), 0);
        l.tickStart(1, 0);
        l.tickEnd(1, 1, List.of(), 0);
        ConnLog c = of(l).conns().get(0);
        assertEquals(1, c.fences().size());
        assertEquals(5, c.offsetAt(1, FenceKind.END));
        assertEquals(0, c.segment(1).length());
    }

    @Test
    void recordsAreDueByTheirStamp() {
        Leases l = new Leases().meta().init();
        l.add(new Rec.Host("seed", List.of(5L), 0, false, "host"));
        l.add(new Rec.ConnOpen(0, 1, 0, false));
        l.tickStart(0);
        l.add(new Rec.ConnOpen(1, 2, 0, true));
        l.add(new Rec.Deliver(0, 0, 0));
        l.tickEnd(0, 1, List.of());
        l.add(new Rec.ClientClose(0, 1));
        l.tickStart(1);
        l.tickEnd(1, 1, List.of());
        Recording r = of(l);
        List<Rec> before0 = r.dueBetween(Rec.NO_TICK, 0);
        assertEquals(3, before0.size());
        assertTrue(before0.getFirst() instanceof Rec.Host);
        List<Rec> before1 = r.dueBetween(0, 1);
        assertEquals(2, before1.size(), "the in-tick connect can only be replayed before the next tick");
        assertTrue(before1.stream().anyMatch(x -> x instanceof Rec.ConnOpen o && o.conn() == 1));
    }

    @Test
    void digestsAccumulateFromInit() {
        Recording r = of(Leases.oneClient(2, k -> new byte[0]));
        DigestState s = r.digestAfter(2);
        assertEquals(502, s.hash(0));
        assertEquals(1001, s.hash(1), "unchanged since INIT");
        assertEquals(new DigestFrame.Rows(List.of(new DigestFrame.RngRow("global", 0, 5))), s.rng(), "the last span's rows");
        assertEquals(List.of(0L, 1L, 2L), r.ticks());
    }

    @Test
    void marksSitInTheTickGroupTheyLieIn() {
        Leases l = new Leases().meta().init();
        l.add(new Rec.Mark("before any tick"));
        l.tickStart(3);
        l.add(new Rec.Mark("inside 3"));
        l.tickEnd(3, 1, List.of());
        l.add(new Rec.Mark("between 3 and 4"));
        Recording r = of(l);
        List<Long> ticks = r.annotations().stream().map(Recording.Annotation::tick).toList();
        assertEquals(List.of(3L, 3L, 4L), ticks);
    }

    @Test
    void aWindowHoldsTheLastTicksAndWhatCoversTheWholeFile() throws IOException {
        Leases l = Leases.oneClient(100, k -> Leases.frame(234, (int) k, 7));
        l.add(new Rec.Host("seed", List.of(5L), 101, false, "host"));
        l.add(new Rec.Host("tickOnce", List.of(1000L), 101, false, "host"));
        Path f = l.write(dir.resolve("a.rrec"), new RrecWriter.Options(Layout.CODEC_NONE, 0, 10, 1 << 20));
        Recording whole = Recording.load(f);
        Recording w;
        try (RecordingStream s = RecordingStream.open(f, 4)) {
            assertEquals(0, s.next());
            for (long k = 1; k <= 60; k++) {
                assertEquals(k, s.next());
            }
            w = s.recording();
            assertEquals(List.of(57L, 58L, 59L, 60L), w.ticks());
            assertEquals(null, w.digestAfter(56));
            assertEquals(whole.digestAfter(60), w.digestAfter(60));
            ConnLog c = w.conns().get(0);
            ConnLog all = whole.conns().get(0);
            assertEquals(all.segment(60), c.segment(60));
            assertEquals(all.segment(57), c.segment(57));
            assertEquals(all.deliveredBefore(56), c.deliveredBefore(56));
            assertEquals(all.deliveredBefore(60), c.deliveredBefore(60));
            assertTrue(c.out().base() > 0 && c.out().base() <= c.segment(57).start() - ConnLog.CONTEXT_BYTES, "kept from before tick 57's segment");
            assertTrue(c.in().base() > 0 && c.in().base() <= c.deliveredBefore(56));
            s.readAll();
        }
        assertEquals(0, w.firstTick());
        assertEquals(100, w.lastTick());
        assertEquals(101, w.tickCount());
        assertEquals("bot", w.conns().get(0).username(), "connection events cover the whole file");
        assertEquals(whole.conns().get(0).outSize(), w.conns().get(0).outSize());
        assertEquals(whole.counts(), w.counts());
        assertEquals(List.of("seed"), w.hosts().stream().map(Rec.Host::call).toList(), "pacing calls left out");
        assertEquals(null, w.lateDue());
        assertEquals(whole.end(), Recording.scan(f).end());
    }

    @Test
    void aRecordDueBeforeATickThatEndedIsLate() throws IOException {
        Leases l = Leases.oneClient(3, k -> new byte[0]);
        l.add(new Rec.ClientClose(0, 2));
        Path f = l.write(dir.resolve("late.rrec"), RrecWriter.Options.recording());
        Rec.ClientClose late = assertInstanceOf(Rec.ClientClose.class, Recording.scan(f).lateDue());
        assertEquals(2, late.tick());
        assertEquals(null, Recording.load(f).lateDue(), "a whole recording places it anyway");
    }

    @Test
    void deliveredRangesAndInChunks() throws IOException {
        Path f = Leases.oneClient(3, k -> new byte[0]).write(dir.resolve("a.rrec"), RrecWriter.Options.recording());
        ConnLog c = Recording.load(f).conns().get(0);
        assertEquals(3, c.deliveredBefore(0));
        assertEquals(3 + 7, c.deliveredBefore(1));
        assertEquals(3 + 7 + 6, c.deliveredBefore(2));
        assertEquals(4, c.inChunks().get(0).outSeen());
        assertEquals(10, c.inChunks().get(1).outSeen());
        assertEquals(6, c.inChunks().get(2).end() - c.inChunks().get(2).start(), "the first walk");
        assertEquals("bot", c.username());
        assertEquals(1, c.join().serverIndex());
        assertEquals(new DigestFrame.RngRow("global", 0, 3), ((DigestFrame.Rows) Recording.load(f).frame(0).rng()).rows().getFirst());
    }
}
