package fastrsc.harness.rrec;

import com.github.luben.zstd.Zstd;
import fastrsc.harness.rrec.Rec.ChunkRef;
import java.io.Closeable;
import java.io.IOException;
import java.nio.ByteBuffer;
import java.nio.channels.FileChannel;
import java.nio.file.Path;
import java.nio.file.StandardOpenOption;
import java.util.ArrayList;
import java.util.List;
import java.util.zip.CRC32;

/**
 * Writes a {@code .rrec} file. A chunk closes after a TICK_END once it holds {@code maxTicks} ticks, or
 * after any record once it holds {@code maxRawBytes}. Each finished chunk is written whole, so a JVM
 * killed mid-recording leaves a file readable up to its last finished chunk. {@link #finish} writes END,
 * the chunk index and the footer; {@link #close} without it leaves a footer-less file.
 */
public final class RrecWriter implements Closeable {

    /** @param level the zstd level, for {@link Layout#CODEC_ZSTD} */
    public record Options(int codec, int level, int maxTicks, int maxRawBytes) {

        /** What a recording uses: zstd 3, 1,000 ticks or 8 MiB per chunk (design §3). */
        public static Options recording() {
            return new Options(Layout.CODEC_ZSTD, 3, 1000, 8 << 20);
        }

        public Options withCodec(int codec, int level) {
            return new Options(codec, level, maxTicks, maxRawBytes);
        }
    }

    private final FileChannel channel;
    private final Options options;
    private int flags;
    private final ByteSink chunk = new ByteSink(1 << 16);
    private final ByteSink scratch = new ByteSink(1 << 12);
    private final RecordCodec.FileContext context;
    private RecordCodec codec;
    private final List<ChunkRef> index = new ArrayList<>();
    private long chunkFirstTick = Rec.NO_TICK;
    private int chunkTicks;
    private long position;
    private boolean closed;

    /** A file in {@link Layout#FORMAT_VERSION}. */
    public RrecWriter(Path path, int flags, Options options) throws IOException {
        this(path, Layout.FORMAT_VERSION, flags, options);
    }

    /** A file whose header says {@code version}: a rewrite that copies another file's chunks. */
    RrecWriter(Path path, int version, int flags, Options options) throws IOException {
        this.channel = FileChannel.open(
                path, StandardOpenOption.WRITE, StandardOpenOption.CREATE, StandardOpenOption.TRUNCATE_EXISTING);
        this.options = options;
        this.flags = flags;
        this.context = new RecordCodec.FileContext(version);
        this.codec = new RecordCodec(context);
        writeFully(new Header(version, flags).encode());
    }

    /** Header flags to write back when the file closes. */
    public void flags(int flags) {
        this.flags = flags;
    }

    public void write(Rec r) throws IOException {
        if (r instanceof Rec.End) {
            throw new IllegalArgumentException("END is written by finish()");
        }
        append(r);
        if (r instanceof Rec.TickEnd && ++chunkTicks >= options.maxTicks()) {
            flushChunk();
        } else if (chunk.size() >= options.maxRawBytes()) {
            flushChunk();
        }
    }

    private void append(Rec r) {
        if (r instanceof Rec.TickStart t && chunkFirstTick == Rec.NO_TICK) {
            chunkFirstTick = t.tick();
        }
        codec.write(chunk, r, scratch);
    }

    /** Writes END alone in a last chunk, with the chunk index, then the footer, and closes the file. */
    public void finish(String reason, long lastTick, String outcomeJson) throws IOException {
        flushChunk();
        long endChunk = position;
        List<ChunkRef> all = new ArrayList<>(index);
        all.add(new ChunkRef(Rec.NO_TICK, endChunk));
        append(new Rec.End(reason, lastTick, outcomeJson, flags, all));
        flushChunk();
        writeFooter(endChunk, index.size());
        close();
    }

    private void flushChunk() throws IOException {
        if (chunk.size() == 0) {
            return;
        }
        byte[] raw = chunk.toByteArray();
        byte[] stored = switch (options.codec()) {
            case Layout.CODEC_NONE -> raw;
            case Layout.CODEC_ZSTD -> Zstd.compress(raw, options.level());
            default -> throw new IllegalStateException("codec " + options.codec());
        };
        index.add(new ChunkRef(chunkFirstTick, position));
        writeChunk(options.codec(), raw, stored);
        chunk.reset();
        codec = new RecordCodec(context);
        chunkFirstTick = Rec.NO_TICK;
        chunkTicks = 0;
    }

    long position() {
        return position;
    }

    void writeFooter(long endChunk, int chunks) throws IOException {
        ByteSink footer = new ByteSink(Layout.FOOTER_BYTES);
        footer.i64(endChunk).i32(chunks).bytes(Layout.MAGIC);
        writeFully(footer.toByteArray());
    }

    /** Appends one chunk of {@code raw} records stored as {@code stored}, for a rewrite that keeps chunk boundaries. */
    void writeChunk(int chunkCodec, byte[] raw, byte[] stored) throws IOException {
        CRC32 crc = new CRC32();
        crc.update(raw);
        ByteSink h = new ByteSink(Layout.CHUNK_HEADER_BYTES);
        h.u8(chunkCodec).i32(raw.length).i32(stored.length).i32((int) crc.getValue());
        writeFully(h.toByteArray());
        writeFully(stored);
    }

    private void writeFully(byte[] b) throws IOException {
        ByteBuffer buf = ByteBuffer.wrap(b);
        while (buf.hasRemaining()) {
            position += channel.write(buf, position);
        }
    }

    /** Ends the file without END: what a recorder killed mid-lease leaves, minus the partial chunk. */
    @Override
    public void close() throws IOException {
        if (closed) {
            return;
        }
        closed = true;
        try {
            flushChunk();
            ByteSink f = new ByteSink(2);
            f.u16(flags);
            channel.write(ByteBuffer.wrap(f.toByteArray()), 6);
        } finally {
            channel.close();
        }
    }
}
