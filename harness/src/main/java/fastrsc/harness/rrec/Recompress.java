package fastrsc.harness.rrec;

import com.github.luben.zstd.Zstd;
import fastrsc.harness.rrec.Rec.ChunkRef;
import java.io.IOException;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.List;

/**
 * Rewrites a {@code .rrec} file with every chunk in zstd at a given level. Chunk boundaries and records
 * stay as they are; only END's chunk index changes, to the new offsets.
 *
 * <p>With {@code groupRng} the file is also written in format 3 with each TICK_END's RNG rows summarised per
 * purpose, as the reference's recorder writes them ({@link DigestFrame#grouped}); INIT keeps its rows and META its
 * text but for its {@code format}. A purpose's summary is a function of its rows alone, so the rewrite holds what a
 * recording of the same run in format 3 would.
 */
public final class Recompress {

    private Recompress() {}

    public record Result(int chunks, long bytesBefore, long bytesAfter, boolean finished) {}

    public static Result run(Path in, Path out, int level, boolean groupRng) throws IOException {
        try (RrecReader r = RrecReader.open(in)) {
            int from = r.header().formatVersion();
            if (groupRng && from == 1) {
                throw new FormatException(in + ": format 1 has no RNG rows to summarise");
            }
            int to = groupRng ? Layout.FORMAT_VERSION : from;
            RrecWriter.Options options = new RrecWriter.Options(Layout.CODEC_ZSTD, level, Integer.MAX_VALUE, Integer.MAX_VALUE);
            RrecWriter w = new RrecWriter(out, to, r.header().flags(), options);
            boolean finished = false;
            try {
                List<ChunkRef> index = new ArrayList<>();
                RecordCodec.FileContext context = new RecordCodec.FileContext(from);
                RecordCodec.FileContext outContext = new RecordCodec.FileContext(to);
                for (ChunkInfo c : r.chunks()) {
                    byte[] raw = r.rawChunk(c);
                    List<Rec> records = new ArrayList<>();
                    int lastAt = decode(raw, context, records);
                    long firstTick = records.stream()
                            .filter(x -> x instanceof Rec.TickStart)
                            .mapToLong(x -> ((Rec.TickStart) x).tick())
                            .findFirst()
                            .orElse(Rec.NO_TICK);
                    long offset = w.position();
                    index.add(new ChunkRef(firstTick, offset));
                    boolean last = !records.isEmpty() && records.getLast() instanceof Rec.End;
                    if (groupRng) {
                        List<Rec> grouped = new ArrayList<>(records.size());
                        for (Rec x : records) {
                            grouped.add(x instanceof Rec.End e
                                    ? new Rec.End(e.reason(), e.lastTick(), e.outcomeJson(), e.flags(), index)
                                    : grouped(x));
                        }
                        raw = encode(grouped, outContext);
                    } else if (last) {
                        Rec.End end = (Rec.End) records.getLast();
                        raw = withEnd(raw, lastAt, new Rec.End(end.reason(), end.lastTick(), end.outcomeJson(), end.flags(), index), context);
                    }
                    w.writeChunk(Layout.CODEC_ZSTD, raw, Zstd.compress(raw, level));
                    if (last) {
                        w.writeFooter(offset, index.size());
                        finished = true;
                        break;
                    }
                }
                w.close();
                return new Result(index.size(), r.fileSize(), java.nio.file.Files.size(out), finished);
            } catch (IOException | RuntimeException e) {
                w.close();
                throw e;
            }
        }
    }

    /** {@code r} as format 3 keeps it: a TICK_END's rows summarised per purpose, META naming the format. */
    static Rec grouped(Rec r) {
        return switch (r) {
            case Rec.TickEnd t -> new Rec.TickEnd(t.digest().grouped());
            case Rec.Meta m -> new Rec.Meta(withFormat(m.json()));
            default -> r;
        };
    }

    private static final String FORMAT_2 = "{\"format\":2,";

    /** The recorder writes {@code format} first: its value is swapped in place, the rest of the text kept. */
    private static String withFormat(String json) {
        return json.startsWith(FORMAT_2)
                ? "{\"format\":" + Layout.FORMAT_VERSION + "," + json.substring(FORMAT_2.length())
                : json;
    }

    /**
     * Null when {@code b} holds the same chunks of the same records as {@code a}, END's chunk index aside, and with
     * {@code groupRng} once {@code a}'s are summarised as {@link #run} does; otherwise what differs.
     */
    public static String sameRecords(Path a, Path b, boolean groupRng) throws IOException {
        try (RrecReader x = RrecReader.open(a); RrecReader y = RrecReader.open(b)) {
            if (x.header().flags() != y.header().flags()) {
                return "header flags differ";
            }
            if (x.chunks().size() != y.chunks().size()) {
                return x.chunks().size() + " chunks, then " + y.chunks().size();
            }
            RecordCodec.FileContext cx = new RecordCodec.FileContext(x.header().formatVersion());
            RecordCodec.FileContext cy = new RecordCodec.FileContext(y.header().formatVersion());
            for (int i = 0; i < x.chunks().size(); i++) {
                if (groupRng) {
                    List<Rec> rx = new ArrayList<>();
                    List<Rec> ry = new ArrayList<>();
                    decode(x.rawChunk(x.chunks().get(i)), cx, rx);
                    decode(y.rawChunk(y.chunks().get(i)), cy, ry);
                    if (rx.size() != ry.size()) {
                        return "chunk " + i + ": " + rx.size() + " records, then " + ry.size();
                    }
                    for (int j = 0; j < rx.size(); j++) {
                        Rec p = rx.get(j);
                        Rec q = ry.get(j);
                        boolean same = p instanceof Rec.End e && q instanceof Rec.End f
                                ? withoutIndex(e).equals(withoutIndex(f))
                                : grouped(p).equals(q);
                        if (!same) {
                            return "chunk " + i + " record " + j + " differs: " + p.type();
                        }
                    }
                    continue;
                }
                byte[] rx = withoutIndex(x.rawChunk(x.chunks().get(i)), cx);
                byte[] ry = withoutIndex(y.rawChunk(y.chunks().get(i)), cy);
                if (!java.util.Arrays.equals(rx, ry)) {
                    return "chunk " + i + " differs";
                }
            }
            return null;
        }
    }

    private static Rec.End withoutIndex(Rec.End e) {
        return new Rec.End(e.reason(), e.lastTick(), e.outcomeJson(), e.flags(), List.of());
    }

    private static byte[] withoutIndex(byte[] raw, RecordCodec.FileContext context) {
        List<Rec> records = new ArrayList<>();
        int lastAt = decode(raw, context, records);
        if (records.isEmpty() || !(records.getLast() instanceof Rec.End end)) {
            return raw;
        }
        return withEnd(raw, lastAt, withoutIndex(end), context);
    }

    /** Decodes {@code raw} into {@code out}; returns where its last record starts. */
    private static int decode(byte[] raw, RecordCodec.FileContext context, List<Rec> out) {
        ByteSource in = new ByteSource(raw);
        RecordCodec codec = new RecordCodec(context);
        int last = 0;
        while (in.hasRemaining()) {
            last = in.position();
            out.add(codec.read(in));
        }
        return last;
    }

    private static byte[] encode(List<Rec> records, RecordCodec.FileContext context) {
        ByteSink out = new ByteSink(1 << 16);
        ByteSink scratch = new ByteSink(1 << 12);
        RecordCodec codec = new RecordCodec(context);
        for (Rec r : records) {
            codec.write(out, r, scratch);
        }
        return out.toByteArray();
    }

    /**
     * {@code raw} up to {@code at}, then {@code end}: the records before END keep their bytes, so a
     * format 1 chunk, whose digests this writer cannot encode, is rewritten too.
     */
    private static byte[] withEnd(byte[] raw, int at, Rec.End end, RecordCodec.FileContext context) {
        ByteSink out = new ByteSink(raw.length + 64);
        out.bytes(raw, 0, at);
        new RecordCodec(context).write(out, end, new ByteSink());
        return out.toByteArray();
    }
}
