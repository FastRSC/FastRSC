package fastrsc.harness.rrec;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertNull;
import static org.junit.jupiter.api.Assertions.assertTrue;

import fastrsc.harness.Leases;
import java.io.IOException;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.List;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;
import org.junit.jupiter.params.ParameterizedTest;
import org.junit.jupiter.params.provider.ValueSource;

class FileTest {

    @TempDir
    Path dir;

    private static List<Rec> read(Path file) throws IOException {
        List<Rec> out = new ArrayList<>();
        try (RrecReader r = RrecReader.open(file)) {
            r.records().forEach(out::add);
        }
        return out;
    }

    private static Leases lease(int ticks) {
        return Leases.oneClient(ticks, k -> Leases.frame(234, (int) k, 7));
    }

    @ParameterizedTest
    @ValueSource(ints = {Layout.CODEC_NONE, Layout.CODEC_ZSTD})
    void recordsComeBackInOrderAcrossChunks(int codec) throws IOException {
        Leases l = lease(10);
        Path f = l.write(dir.resolve("a.rrec"), new RrecWriter.Options(codec, 3, 3, 1 << 20));
        List<Rec> back = read(f);
        assertEquals(l.records, back.subList(0, back.size() - 1));
        Rec.End end = (Rec.End) back.getLast();
        assertEquals("lease-end", end.reason());
        assertEquals(10, end.lastTick());
        try (RrecReader r = RrecReader.open(f)) {
            assertTrue(r.hasFooter());
            assertFalse(r.partialTail());
            assertEquals(r.chunks().size(), end.index().size());
            for (int i = 0; i < r.chunks().size(); i++) {
                ChunkInfo c = r.chunks().get(i);
                assertEquals(codec, c.codec());
                assertEquals(c.offset(), end.index().get(i).offset());
                List<Rec> chunk = r.readChunk(c);
                long first = chunk.stream().filter(x -> x instanceof Rec.TickStart).mapToLong(x -> ((Rec.TickStart) x).tick())
                        .findFirst().orElse(Rec.NO_TICK);
                assertEquals(first, end.index().get(i).firstTick(), "chunk " + i);
            }
            assertEquals(r.chunks().getLast().offset(), r.footerChunkOffset());
        }
    }

    @Test
    void aChunkClosesAtTheTickLimit() throws IOException {
        Path f = lease(10).write(dir.resolve("a.rrec"), new RrecWriter.Options(Layout.CODEC_NONE, 0, 4, 1 << 20));
        try (RrecReader r = RrecReader.open(f)) {
            assertEquals(4, r.chunks().size(), "ticks 0-3, 4-7, 8-10, then END alone");
        }
    }

    @Test
    void aChunkClosesAtTheByteLimitEvenMidTick() throws IOException {
        Leases l = lease(3);
        Path f = l.write(dir.resolve("a.rrec"), new RrecWriter.Options(Layout.CODEC_ZSTD, 3, 1000, 16));
        try (RrecReader r = RrecReader.open(f)) {
            assertTrue(r.chunks().size() > 10);
        }
        List<Rec> back = read(f);
        assertEquals(l.records, back.subList(0, back.size() - 1), "each chunk decodes on its own");
    }

    @Test
    void aFileClosedWithoutEndHasNoFooterAndReadsWhole() throws IOException {
        Leases l = lease(5);
        Path f = dir.resolve("a.rrec");
        RrecWriter w = new RrecWriter(f, Layout.FLAG_CLIENT_PACED, new RrecWriter.Options(Layout.CODEC_ZSTD, 3, 2, 1 << 20));
        for (Rec r : l.records) {
            w.write(r);
        }
        w.flags(Layout.FLAG_CLIENT_PACED | Layout.FLAG_TRUNCATED);
        w.close();
        try (RrecReader r = RrecReader.open(f)) {
            assertFalse(r.hasFooter());
            assertFalse(r.partialTail());
            assertTrue(r.header().has(Layout.FLAG_TRUNCATED));
        }
        assertEquals(l.records, read(f));
    }

    @Test
    void aFileCutAnywhereReadsUpToItsLastWholeChunk() throws IOException {
        Path whole = lease(8).write(dir.resolve("whole.rrec"), new RrecWriter.Options(Layout.CODEC_ZSTD, 3, 2, 1 << 20));
        byte[] bytes = Files.readAllBytes(whole);
        List<ChunkInfo> chunks;
        try (RrecReader r = RrecReader.open(whole)) {
            chunks = r.chunks();
        }
        Path cut = dir.resolve("cut.rrec");
        for (int len = Layout.HEADER_BYTES; len < bytes.length; len++) {
            Files.write(cut, Arrays.copyOf(bytes, len));
            int complete = 0;
            for (ChunkInfo c : chunks) {
                if (c.end() <= len) {
                    complete++;
                }
            }
            try (RrecReader r = RrecReader.open(cut)) {
                assertFalse(r.hasFooter(), "cut at " + len);
                assertEquals(complete, r.chunks().size(), "cut at " + len);
                long lastEnd = complete == 0 ? Layout.HEADER_BYTES : chunks.get(complete - 1).end();
                assertEquals(len > lastEnd, r.partialTail(), "cut at " + len);
                int n = 0;
                for (Rec ignored : r.records()) {
                    n++;
                }
                assertTrue(n >= 0);
            }
        }
    }

    @Test
    void recompressKeepsRecordsAndRewritesTheIndex() throws IOException {
        Leases l = lease(12);
        Path f = l.write(dir.resolve("a.rrec"), new RrecWriter.Options(Layout.CODEC_NONE, 0, 5, 1 << 20));
        Path z = dir.resolve("a.rrec.zst");
        Recompress.Result result = Recompress.run(f, z, 19, false);
        assertTrue(result.finished());
        assertNull(Recompress.sameRecords(f, z, false));
        List<Rec> back = read(z);
        assertEquals(l.records, back.subList(0, back.size() - 1));
        try (RrecReader r = RrecReader.open(z)) {
            assertTrue(r.hasFooter());
            Rec.End end = (Rec.End) back.getLast();
            for (int i = 0; i < r.chunks().size(); i++) {
                assertEquals(Layout.CODEC_ZSTD, r.chunks().get(i).codec());
                assertEquals(r.chunks().get(i).offset(), end.index().get(i).offset());
            }
        }
    }

    @Test
    void recompressRewritesAFormatOneFileWhoseEndChunkHoldsDigests() throws IOException {
        RecordCodec codec = new RecordCodec(new RecordCodec.FileContext(1));
        ByteSink raw = new ByteSink();
        codec.write(raw, new Rec.Meta("{\"format\":1,\"rngStreams\":[\"global\"]}"), new ByteSink());
        CodecTest.record(raw, RecordType.INIT, CodecTest.v1Digest(0, 0xFFFF, 12));
        codec.write(raw, new Rec.TickStart(7), new ByteSink());
        CodecTest.record(raw, RecordType.TICK_END, CodecTest.v1Digest(0, 0b1, 3));
        codec.write(raw, new Rec.End("lease-end", 7, "{}", 0, List.of(new Rec.ChunkRef(7, Layout.HEADER_BYTES))), new ByteSink());
        java.util.zip.CRC32 crc = new java.util.zip.CRC32();
        crc.update(raw.toByteArray());
        ByteSink file = new ByteSink().bytes(new Header(1, 0).encode())
                .u8(Layout.CODEC_NONE).i32(raw.size()).i32(raw.size()).i32((int) crc.getValue()).bytes(raw.toByteArray())
                .i64(Layout.HEADER_BYTES).i32(1).bytes(Layout.MAGIC);
        Path f = Files.write(dir.resolve("v1.rrec"), file.toByteArray());
        Path z = dir.resolve("v1.rrec.zst");
        assertTrue(Recompress.run(f, z, 3, false).finished());
        assertNull(Recompress.sameRecords(f, z, false));
        try (RrecReader r = RrecReader.open(z)) {
            assertEquals(1, r.header().formatVersion());
        }
        List<Rec> back = read(z);
        assertEquals(read(f), back);
        assertEquals(new DigestFrame.Rows(List.of(new DigestFrame.RngRow("global", 0, 15))), ((Rec.TickEnd) back.get(3)).digest().rng());
    }

    /** {@code l}'s records in a format 2 file, as the corpora before format 3 hold them. */
    private Path formatTwo(Leases l, String name) throws IOException {
        Path f = dir.resolve(name);
        RrecWriter w = new RrecWriter(f, 2, 0, new RrecWriter.Options(Layout.CODEC_NONE, 0, 5, 1 << 20));
        long last = Rec.NO_TICK;
        for (Rec r : l.records) {
            if (r instanceof Rec.TickEnd t) {
                last = t.tick();
            }
            w.write(r);
        }
        w.finish("lease-end", last, "{}");
        return f;
    }

    @Test
    void aFormatTwoFileStillReadsWithItsRows() throws IOException {
        Leases l = lease(12);
        Path f = formatTwo(l, "v2.rrec");
        try (RrecReader r = RrecReader.open(f)) {
            assertEquals(2, r.header().formatVersion());
        }
        List<Rec> back = read(f);
        assertEquals(l.records, back.subList(0, back.size() - 1));
        assertTrue(back.stream().allMatch(r -> !(r instanceof Rec.TickEnd t) || t.digest().rng() instanceof DigestFrame.Rows));
    }

    /**
     * {@code recompress --rng-groups}: a format 2 file becomes format 3 with each TICK_END's rows summarised, INIT's
     * kept, every other record as it was; read back against the source summarised the same way.
     */
    @Test
    void recompressSummarisesAFormatTwoFilesTickEnds() throws IOException {
        Leases l = lease(12);
        Path f = formatTwo(l, "v2.rrec");
        Path g = dir.resolve("v3.rrec");
        assertTrue(Recompress.run(f, g, 19, true).finished());
        assertNull(Recompress.sameRecords(f, g, true));
        assertEquals("chunk 0 differs", Recompress.sameRecords(f, g, false));
        try (RrecReader r = RrecReader.open(g)) {
            assertEquals(3, r.header().formatVersion());
            assertEquals(Layout.CODEC_ZSTD, r.chunks().getFirst().codec());
        }
        List<Rec> back = read(g);
        List<Rec> want = new ArrayList<>();
        for (Rec r : l.records) {
            want.add(switch (r) {
                case Rec.TickEnd t -> new Rec.TickEnd(t.digest().grouped());
                case Rec.Meta m -> new Rec.Meta(m.json().replace("{\"format\":2,", "{\"format\":3,"));
                default -> r;
            });
        }
        assertEquals(want, back.subList(0, back.size() - 1));
        assertTrue(((Rec.Meta) back.getFirst()).json().startsWith("{\"format\":3,"));
        assertTrue(((Rec.Init) back.get(1)).digest().rng() instanceof DigestFrame.Rows);

        Leases other = lease(12);
        other.records.replaceAll(r -> r instanceof Rec.TickEnd t && t.tick() == 7
                ? new Rec.TickEnd(new DigestFrame(7, t.digest().nowMs(), t.digest().mask(), t.digest().hashes(),
                        new DigestFrame.Rows(List.of(new DigestFrame.RngRow("global", 0, 11)))))
                : r);
        assertTrue(Recompress.sameRecords(formatTwo(other, "other.rrec"), g, true).contains("TICK_END"));
    }

    @Test
    void recompressOfAnUnfinishedFileStaysFooterless() throws IOException {
        Path f = dir.resolve("a.rrec");
        RrecWriter w = new RrecWriter(f, 0, new RrecWriter.Options(Layout.CODEC_NONE, 0, 2, 1 << 20));
        for (Rec r : lease(4).records) {
            w.write(r);
        }
        w.close();
        Path z = dir.resolve("b.rrec");
        assertFalse(Recompress.run(f, z, 19, false).finished());
        assertNull(Recompress.sameRecords(f, z, false));
        try (RrecReader r = RrecReader.open(z)) {
            assertFalse(r.hasFooter());
        }
    }

    @Test
    void aCorruptChunkFailsItsCrc() throws IOException {
        Path f = lease(3).write(dir.resolve("a.rrec"), new RrecWriter.Options(Layout.CODEC_NONE, 0, 1000, 1 << 20));
        byte[] bytes = Files.readAllBytes(f);
        int at = Layout.HEADER_BYTES + Layout.CHUNK_HEADER_BYTES + 20;
        bytes[at] ^= 1;
        Files.write(f, bytes);
        try (RrecReader r = RrecReader.open(f)) {
            FormatException e = org.junit.jupiter.api.Assertions.assertThrows(FormatException.class, () -> r.readChunk(r.chunks().getFirst()));
            assertTrue(e.getMessage().contains("CRC"), e.getMessage());
        }
    }

    @Test
    void anUnknownRecordTypeSurvives() throws IOException {
        Path f = dir.resolve("a.rrec");
        RrecWriter w = new RrecWriter(f, 0, RrecWriter.Options.recording());
        w.write(new Rec.Unknown(0x66, new byte[] {1, 2, 3}));
        w.finish("x", 0, "{}");
        assertEquals(new Rec.Unknown(0x66, new byte[] {1, 2, 3}), read(f).getFirst());
    }
}
