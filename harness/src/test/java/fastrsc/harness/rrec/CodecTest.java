package fastrsc.harness.rrec;

import static org.junit.jupiter.api.Assertions.assertArrayEquals;
import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertNotEquals;
import static org.junit.jupiter.api.Assertions.assertThrows;

import fastrsc.harness.rrec.Rec.FenceKind;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.List;
import org.junit.jupiter.api.Test;

class CodecTest {

    @Test
    void varintsAndZigzagRoundTripAtTheEdges() {
        long[] values = {0, 1, 127, 128, 255, 16383, 16384, Integer.MAX_VALUE, -1, -64, -65, Long.MAX_VALUE, Long.MIN_VALUE};
        ByteSink s = new ByteSink(1);
        for (long v : values) {
            s.varint(v).zigzag(v);
        }
        ByteSource in = new ByteSource(s.toByteArray());
        for (long v : values) {
            assertEquals(v, in.varint());
            assertEquals(v, in.zigzag());
        }
        assertFalse(in.hasRemaining());
    }

    @Test
    void smallValuesTakeOneByte() {
        assertEquals(1, new ByteSink().varint(127).size());
        assertEquals(2, new ByteSink().varint(128).size());
        assertEquals(1, new ByteSink().zigzag(-64).size());
    }

    @Test
    void fixedWidthsAreBigEndian() {
        byte[] b = new ByteSink().u16(0x0102).i32(0x03040506).i64(0x0708090A0B0C0D0EL).toByteArray();
        assertArrayEquals(new byte[] {1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14}, b);
    }

    static List<Rec> everyType() {
        List<Rec> r = new ArrayList<>();
        r.add(new Rec.Meta("{\"format\":2,\"é\":\"ü\"}"));
        r.add(new Rec.Init(new DigestFrame(0, 1_763_064_000_000L, 0xFFFF, new long[16],
                new DigestFrame.Rows(List.of(new DigestFrame.RngRow("pid", 0, 2), new DigestFrame.RngRow("global", 0, 12),
                        new DigestFrame.RngRow("npc.walk", 512, 3), new DigestFrame.RngRow("npc.walk", -4, 1))))));
        r.add(new Rec.ConnOpen(0, 50123, 7, false));
        r.add(new Rec.Admit(0, 7));
        r.add(new Rec.Host("seed", Arrays.asList(42L, true, null, "x"), 7, false, "main"));
        r.add(new Rec.In(0, 4, new byte[] {0, 1, 19}));
        r.add(new Rec.TickStart(7));
        r.add(new Rec.OutFence(0, 7, FenceKind.PRE, 0));
        r.add(new Rec.Out(0, new byte[] {0, 3, (byte) 248}));
        r.add(new Rec.Deliver(0, 7, 3));
        r.add(new Rec.SessionId(0, 0xCAFEBABEL, 4));
        r.add(new Rec.Login(0, "bot_one", 10010, 0, null));
        r.add(new Rec.Login(1, "auth", 235, 0, new int[] {1, -2, 3, Integer.MIN_VALUE}));
        r.add(new Rec.Join(0, 7, 3));
        r.add(new Rec.ServerClose(0, 1234, 7, true));
        r.add(new Rec.PeerClose(1, 7, false));
        r.add(new Rec.ClientClose(1, 8));
        r.add(new Rec.Logout("bot_one", 5, 9, "login-executor", false));
        r.add(new Rec.Logout("bot_two", Rec.NO_TICK, 9, "game", true));
        r.add(new Rec.Hook(7));
        r.add(new Rec.Mark("==== lease: Foo#bar"));
        r.add(new Rec.Async("login-late", 6, "conn #3"));
        r.add(new Rec.Unknown(0x55, new byte[] {9, 9}));
        r.add(new Rec.TickEnd(new DigestFrame(7, 1_763_064_004_480L, 0b101, new long[] {-1L, Long.MAX_VALUE},
                new DigestFrame.Rows(List.of(new DigestFrame.RngRow("global", 0, 13),
                        new DigestFrame.RngRow("player.combat", Long.MIN_VALUE, 1))))));
        r.add(new Rec.TickStart(8));
        r.add(new Rec.OutFence(0, 3, FenceKind.END, 1234));
        r.add(new Rec.Saved("bot_one", 0b11, new long[] {4, 5}));
        r.add(new Rec.End("lease-end", 8, "{}", 6, List.of(new Rec.ChunkRef(7, 16), new Rec.ChunkRef(Rec.NO_TICK, 400))));
        return r;
    }

    /** {@link #everyType} and a TICK_END whose rows are summarised per purpose, as format 3 writes it. */
    static List<Rec> everyTypeGrouped() {
        List<Rec> r = everyType();
        r.add(r.size() - 1, new Rec.TickStart(9));
        r.add(r.size() - 1, new Rec.TickEnd(new DigestFrame(9, 1_763_064_005_760L, 0b10, new long[] {3},
                new DigestFrame.Groups(List.of(new DigestFrame.RngGroup("npc-roam-start", 2873, 0x8000_0000_0000_0001L),
                        new DigestFrame.RngGroup("npc-roam", 361, -2))))));
        return r;
    }

    private static List<Rec> roundTrip(List<Rec> in, int version) {
        ByteSink out = new ByteSink();
        ByteSink scratch = new ByteSink();
        RecordCodec enc = new RecordCodec(new RecordCodec.FileContext(version));
        for (Rec r : in) {
            enc.write(out, r, scratch);
        }
        ByteSource src = new ByteSource(out.toByteArray());
        RecordCodec dec = new RecordCodec(new RecordCodec.FileContext(version));
        List<Rec> back = new ArrayList<>();
        while (src.hasRemaining()) {
            back.add(dec.read(src));
        }
        return back;
    }

    @Test
    void everyRecordTypeRoundTrips() {
        assertEquals(3, Layout.FORMAT_VERSION);
        assertEquals(everyTypeGrouped(), roundTrip(everyTypeGrouped(), 3));
    }

    /** The corpora recorded before format 3 hold rows in every digest: they still read and rewrite as they were. */
    @Test
    void formatTwoRoundTripsWithItsRows() {
        assertEquals(everyType(), roundTrip(everyType(), 2));
        RecordCodec enc = new RecordCodec(new RecordCodec.FileContext(2));
        Rec grouped = new Rec.TickEnd(new DigestFrame(1, 0, 0, new long[0], new DigestFrame.Groups(List.of())));
        assertThrows(FormatException.class, () -> enc.write(new ByteSink(), grouped, new ByteSink()));
    }

    /** Format 2's digest has its rows right after the hashes; format 3's has a form byte first. */
    @Test
    void formatThreeMarksTheRngPartsForm() {
        DigestFrame rows = new DigestFrame(4, 640, 0, new long[0],
                new DigestFrame.Rows(List.of(new DigestFrame.RngRow("npc-roam", 1358, 42))));
        ByteSink v2 = new ByteSink();
        new RecordCodec(new RecordCodec.FileContext(2)).write(v2, new Rec.TickEnd(rows), new ByteSink());
        ByteSink v3 = new ByteSink();
        new RecordCodec(new RecordCodec.FileContext(3)).write(v3, new Rec.TickEnd(rows), new ByteSink());
        ByteSink head = new ByteSink().zigzag(4).zigzag(640).varint(0);
        ByteSink body = new ByteSink().varint(1).string("npc-roam").varint(1).zigzag(1358).varint(42);
        assertArrayEquals(new ByteSink().u8(RecordType.TICK_END.code).varint(head.size() + body.size())
                .bytes(head.toByteArray()).bytes(body.toByteArray()).toByteArray(), v2.toByteArray());
        assertArrayEquals(new ByteSink().u8(RecordType.TICK_END.code).varint(head.size() + 1 + body.size())
                .bytes(head.toByteArray()).u8(RecordCodec.RNG_ROWS).bytes(body.toByteArray()).toByteArray(), v3.toByteArray());

        ByteSink g = new ByteSink();
        new RecordCodec(new RecordCodec.FileContext(3)).write(g, new Rec.TickEnd(rows.grouped()), new ByteSink());
        ByteSink groups = new ByteSink().u8(RecordCodec.RNG_GROUPS).varint(1).string("npc-roam").varint(1).i64(0x9041c777f6ce8848L);
        assertArrayEquals(new ByteSink().u8(RecordType.TICK_END.code).varint(head.size() + groups.size())
                .bytes(head.toByteArray()).bytes(groups.toByteArray()).toByteArray(), g.toByteArray());
    }

    /** The worked example of record/replay §10.6, which the reference's RngGroupsTest pins too. */
    @Test
    void aRowsTermIsItsCategory13Hash() {
        assertEquals(0x9041c777f6ce8848L, new DigestFrame.RngRow("npc-roam", 1358, 42).term());
    }

    @Test
    void groupsSumTheirRowsTermsAndAddUpToCategory13() {
        List<DigestFrame.RngRow> rows = List.of(new DigestFrame.RngRow("npc-roam-start", 1, 40),
                new DigestFrame.RngRow("npc-roam-start", 2, 41), new DigestFrame.RngRow("npc-roam", 2, 9),
                new DigestFrame.RngRow("pid-shuffle", 0, 1999));
        List<DigestFrame.RngGroup> groups = new DigestFrame.Rows(rows).groups();
        assertEquals(List.of(new DigestFrame.RngGroup("npc-roam", 1, rows.get(2).term()),
                new DigestFrame.RngGroup("npc-roam-start", 2, rows.get(0).term() + rows.get(1).term()),
                new DigestFrame.RngGroup("pid-shuffle", 1, rows.get(3).term())), groups);
        long category = 0;
        for (DigestFrame.RngRow r : rows) {
            category += r.term();
        }
        assertEquals(category, groups.stream().mapToLong(DigestFrame.RngGroup::sum).sum());
    }

    /** One more draw on one stream moves its counter, and so its purpose's sum; the other purposes keep theirs. */
    @Test
    void anExtraDrawChangesItsPurposesSumOnly() {
        List<DigestFrame.RngRow> rows = new ArrayList<>(List.of(new DigestFrame.RngRow("npc-roam-start", 1, 40),
                new DigestFrame.RngRow("npc-roam-start", 2, 41), new DigestFrame.RngRow("npc-roam", 2, 9)));
        List<DigestFrame.RngGroup> before = new DigestFrame.Rows(rows).groups();
        rows.set(1, new DigestFrame.RngRow("npc-roam-start", 2, 42));
        List<DigestFrame.RngGroup> after = new DigestFrame.Rows(rows).groups();
        assertEquals(before.get(0), after.get(0));
        assertEquals(before.get(1).streams(), after.get(1).streams());
        assertNotEquals(before.get(1).sum(), after.get(1).sum());
    }

    @Test
    void ticksAreDeltasFromTheLastTickStart() {
        ByteSink out = new ByteSink();
        ByteSink scratch = new ByteSink();
        RecordCodec enc = new RecordCodec(new RecordCodec.FileContext());
        enc.write(out, new Rec.TickStart(100_000), scratch);
        int before = out.size();
        enc.write(out, new Rec.Hook(100_000), scratch);
        assertEquals(3, out.size() - before, "type, length, and a one-byte zero delta");
        before = out.size();
        enc.write(out, new Rec.Hook(99_999), scratch);
        assertEquals(3, out.size() - before, "a negative delta is one byte too");
    }

    @Test
    void aRecordOverrunningItsChunkIsAnError() {
        byte[] b = {0x32, 10, 'a'};
        assertThrows(FormatException.class, () -> new RecordCodec(new RecordCodec.FileContext()).read(new ByteSource(b)));
    }

    /** A format 1 record as its recorder wrote it: type, length, payload. */
    static void record(ByteSink out, RecordType type, ByteSink payload) {
        out.u8(type.code).varint(payload.size()).bytes(payload.toByteArray());
    }

    /** Format 1 digest: tick delta, nowMs, mask, hashes, then each META stream's draws in the span. */
    static ByteSink v1Digest(long tickDelta, int mask, long... draws) {
        ByteSink s = new ByteSink().zigzag(tickDelta).zigzag(640).varint(mask);
        for (int i = 0; i < Integer.bitCount(mask); i++) {
            s.i64(i);
        }
        s.varint(draws.length);
        for (long d : draws) {
            s.varint(d);
        }
        return s;
    }

    @Test
    void formatOneDrawsReadAsRunningTotals() {
        ByteSink out = new ByteSink();
        record(out, RecordType.META, new ByteSink().string("{\"format\":1,\"rngStreams\":[\"global\",\"pid\"]}"));
        record(out, RecordType.INIT, v1Digest(0, 0xFFFF, 12, 2));
        record(out, RecordType.TICK_START, new ByteSink().varint(7));
        record(out, RecordType.TICK_END, v1Digest(0, 0b1, 1, 0));
        record(out, RecordType.TICK_START, new ByteSink().varint(8));
        record(out, RecordType.TICK_END, v1Digest(0, 0b1, 4, 1));
        RecordCodec dec = new RecordCodec(new RecordCodec.FileContext(1));
        ByteSource src = new ByteSource(out.toByteArray());
        List<List<DigestFrame.RngRow>> rows = new ArrayList<>();
        while (src.hasRemaining()) {
            switch (dec.read(src)) {
                case Rec.Init i -> rows.add(((DigestFrame.Rows) i.digest().rng()).rows());
                case Rec.TickEnd t -> rows.add(((DigestFrame.Rows) t.digest().rng()).rows());
                default -> {}
            }
        }
        assertEquals(List.of(
                List.of(new DigestFrame.RngRow("global", 0, 12), new DigestFrame.RngRow("pid", 0, 2)),
                List.of(new DigestFrame.RngRow("global", 0, 13), new DigestFrame.RngRow("pid", 0, 2)),
                List.of(new DigestFrame.RngRow("global", 0, 17), new DigestFrame.RngRow("pid", 0, 3))), rows);
    }

    @Test
    void formatOneDigestsAreNotWritten() {
        RecordCodec enc = new RecordCodec(new RecordCodec.FileContext(1));
        Rec end = new Rec.TickEnd(new DigestFrame(1, 0, 0, new long[0], DigestFrame.Rows.NONE));
        assertThrows(FormatException.class, () -> enc.write(new ByteSink(), end, new ByteSink()));
    }

    @Test
    void rowsAreGroupedByPurposeWithOwnerDeltas() {
        List<DigestFrame.RngRow> rows = new DigestFrame.Rows(List.of(
                new DigestFrame.RngRow("npc.walk", 7, 300), new DigestFrame.RngRow("global", 0, 5),
                new DigestFrame.RngRow("npc.walk", -2, 1))).rows();
        ByteSink s = new ByteSink();
        RecordCodec.writeRows(s, rows);
        ByteSink expected = new ByteSink().varint(2)
                .string("global").varint(1).zigzag(0).varint(5)
                .string("npc.walk").varint(2).zigzag(-2).varint(1).zigzag(9).varint(300);
        assertArrayEquals(expected.toByteArray(), s.toByteArray());
        assertEquals(rows, RecordCodec.readRows(new ByteSource(s.toByteArray())));
    }

    @Test
    void aServerDigestIsTheWholeState() {
        long[] hashes = new long[16];
        hashes[15] = -7;
        List<DigestFrame.RngRow> rows = List.of(new DigestFrame.RngRow("global", 0, 51203),
                new DigestFrame.RngRow("npc.walk", -1, 2), new DigestFrame.RngRow("npc.walk", 3, 9));
        RecordCodec.ServerDigest d = new RecordCodec.ServerDigest(2, 1843, 1_763_064_000_000L, hashes, rows);
        RecordCodec.ServerDigest back = RecordCodec.parseServerDigest(RecordCodec.encodeServerDigest(d));
        assertEquals(2, back.version());
        assertEquals(1843, back.tick());
        assertArrayEquals(hashes, back.hashes());
        assertEquals(rows, back.rng());
        ByteSink v1 = new ByteSink().u8(1).varint(1843).zigzag(0).u8(16);
        for (long h : hashes) {
            v1.i64(h);
        }
        v1.varint(1).string("global").varint(51203);
        assertEquals(List.of(new DigestFrame.RngRow("global", 0, 51203)), RecordCodec.parseServerDigest(v1.toByteArray()).rng());
        DigestFrame f = new DigestFrame(1, 0, 0x8001, new long[] {5, 6}, DigestFrame.Rows.NONE);
        assertEquals(6L, f.hash(15));
        assertEquals(null, f.hash(1));
    }

    /** The bytes the reference's SavedCharactersTest pins for {@code EmbeddedServer.saved()}. */
    @Test
    void savedIsACountThenEachSavedPayload() {
        byte[] bytes = new ByteSink().u8(2)
                .string("bot one").u8(0x89).u8(0x01).i64(0x0102030405060708L).i64(-1).i64(0x10)
                .string("b").u8(0)
                .toByteArray();
        List<Rec.Saved> saved = RecordCodec.parseSaved(bytes);
        assertEquals(List.of(new Rec.Saved("bot one", 0x89, new long[] {0x0102030405060708L, -1, 0x10}),
                new Rec.Saved("b", 0, new long[0])), saved);
        assertArrayEquals(bytes, RecordCodec.encodeSaved(saved));
        assertThrows(FormatException.class, () -> RecordCodec.parseSaved(Arrays.copyOf(bytes, bytes.length + 1)));
    }
}
