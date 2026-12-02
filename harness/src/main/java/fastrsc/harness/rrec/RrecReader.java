package fastrsc.harness.rrec;

import com.github.luben.zstd.Zstd;
import java.io.Closeable;
import java.io.IOException;
import java.io.UncheckedIOException;
import java.nio.ByteBuffer;
import java.nio.channels.FileChannel;
import java.nio.file.Path;
import java.nio.file.StandardOpenOption;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.Iterator;
import java.util.List;
import java.util.NoSuchElementException;
import java.util.function.Consumer;
import java.util.zip.CRC32;

/**
 * Reads a {@code .rrec} file: the header, the chunk list, and the records chunk by chunk, so memory
 * holds one chunk at a time. A file without its footer (a recorder that never finished) reads up to
 * its last whole chunk; {@link #partialTail()} says whether bytes followed it.
 */
public final class RrecReader implements Closeable {

    private final Path path;
    private final FileChannel channel;
    private final long size;
    private final Header header;
    private final long dataEnd;
    private final long footerChunkOffset;
    private final List<ChunkInfo> chunks = new ArrayList<>();
    private final boolean partialTail;
    private final RecordCodec.FileContext context;

    private RrecReader(Path path) throws IOException {
        this.path = path;
        this.channel = FileChannel.open(path, StandardOpenOption.READ);
        try {
            this.size = channel.size();
            this.header = Header.decode(readAt(0, (int) Math.min(size, Layout.HEADER_BYTES)));
            this.context = new RecordCodec.FileContext(header.formatVersion());
            this.footerChunkOffset = findFooter();
            this.dataEnd = footerChunkOffset >= 0 ? size - Layout.FOOTER_BYTES : size;
            this.partialTail = scanChunks();
        } catch (IOException | RuntimeException e) {
            channel.close();
            throw e;
        }
    }

    public static RrecReader open(Path path) throws IOException {
        return new RrecReader(path);
    }

    public Path path() {
        return path;
    }

    public long fileSize() {
        return size;
    }

    public Header header() {
        return header;
    }

    public boolean hasFooter() {
        return footerChunkOffset >= 0;
    }

    /** The file offset of the chunk holding END, per the footer; -1 without a footer. */
    public long footerChunkOffset() {
        return footerChunkOffset;
    }

    public List<ChunkInfo> chunks() {
        return List.copyOf(chunks);
    }

    /** Whether bytes after the last whole chunk were dropped: a recorder killed mid-chunk. */
    public boolean partialTail() {
        return partialTail;
    }

    private long findFooter() throws IOException {
        if (size < Layout.HEADER_BYTES + Layout.FOOTER_BYTES + Layout.CHUNK_HEADER_BYTES) {
            return -1;
        }
        byte[] f = readAt(size - Layout.FOOTER_BYTES, Layout.FOOTER_BYTES);
        if (!Arrays.equals(f, 12, 16, Layout.MAGIC, 0, 4)) {
            return -1;
        }
        long offset = new ByteSource(f).i64();
        if (offset < Layout.HEADER_BYTES || offset + Layout.CHUNK_HEADER_BYTES > size - Layout.FOOTER_BYTES) {
            return -1;
        }
        ByteSource h = new ByteSource(readAt(offset, Layout.CHUNK_HEADER_BYTES));
        h.u8();
        h.i32();
        long stored = h.i32() & 0xFFFFFFFFL;
        return offset + Layout.CHUNK_HEADER_BYTES + stored == size - Layout.FOOTER_BYTES ? offset : -1;
    }

    private boolean scanChunks() throws IOException {
        long pos = Layout.HEADER_BYTES;
        while (pos + Layout.CHUNK_HEADER_BYTES <= dataEnd) {
            ByteSource h = new ByteSource(readAt(pos, Layout.CHUNK_HEADER_BYTES));
            int codec = h.u8();
            long raw = h.i32() & 0xFFFFFFFFL;
            long stored = h.i32() & 0xFFFFFFFFL;
            int crc = h.i32();
            if (pos + Layout.CHUNK_HEADER_BYTES + stored > dataEnd || stored > Integer.MAX_VALUE || raw > Integer.MAX_VALUE) {
                break;
            }
            // A writer never writes an empty chunk: what follows a footer-less file's last chunk may be a cut footer.
            boolean plausible = stored > 0 && raw > 0
                    && (codec == Layout.CODEC_ZSTD || (codec == Layout.CODEC_NONE && stored == raw));
            if (!plausible) {
                break;
            }
            chunks.add(new ChunkInfo(chunks.size(), pos, codec, (int) stored, (int) raw, crc));
            pos += Layout.CHUNK_HEADER_BYTES + stored;
        }
        return pos < dataEnd;
    }

    private byte[] readAt(long pos, int len) throws IOException {
        ByteBuffer buf = ByteBuffer.allocate(len);
        while (buf.hasRemaining()) {
            int n = channel.read(buf, pos + buf.position());
            if (n < 0) {
                throw new FormatException(path + ": unexpected end of file at " + (pos + buf.position()));
            }
        }
        return buf.array();
    }

    /** The stored bytes of {@code c} exactly as they lie in the file. */
    public byte[] storedChunk(ChunkInfo c) throws IOException {
        return readAt(c.offset() + Layout.CHUNK_HEADER_BYTES, c.storedBytes());
    }

    /** The decoded records bytes of {@code c}. */
    public byte[] rawChunk(ChunkInfo c) throws IOException {
        byte[] stored = storedChunk(c);
        byte[] raw = switch (c.codec()) {
            case Layout.CODEC_NONE -> stored;
            case Layout.CODEC_ZSTD -> {
                try {
                    yield Zstd.decompress(stored, c.rawBytes());
                } catch (RuntimeException e) {
                    throw new FormatException(path + ": chunk " + c.index() + " does not decompress", e);
                }
            }
            default -> throw new FormatException(path + ": chunk " + c.index() + " has unknown codec " + c.codec());
        };
        if (raw.length != c.rawBytes()) {
            throw new FormatException(path + ": chunk " + c.index() + " holds " + raw.length + " B, its header says " + c.rawBytes());
        }
        CRC32 crc = new CRC32();
        crc.update(raw);
        if ((int) crc.getValue() != c.crc32()) {
            throw new FormatException(path + ": chunk " + c.index() + " fails its CRC");
        }
        return raw;
    }

    /**
     * The records of {@code c}. A format 1 file's RNG totals run from its first chunk on, so its chunks
     * read right in order only.
     */
    public List<Rec> readChunk(ChunkInfo c) throws IOException {
        List<Rec> out = new ArrayList<>();
        decodeChunk(rawChunk(c), context, out::add);
        return out;
    }

    static void decodeChunk(byte[] raw, RecordCodec.FileContext context, Consumer<Rec> sink) {
        ByteSource in = new ByteSource(raw);
        RecordCodec codec = new RecordCodec(context);
        while (in.hasRemaining()) {
            sink.accept(codec.read(in));
        }
    }

    /**
     * Every record of every whole chunk, in file order. Memory holds one chunk's bytes at a time, and
     * each record is decoded as it is asked for.
     */
    public Iterable<Rec> records() {
        return () -> new Iterator<>() {
            private int next;
            private ByteSource current = new ByteSource(new byte[0]);
            private RecordCodec codec;

            @Override
            public boolean hasNext() {
                while (!current.hasRemaining() && next < chunks.size()) {
                    try {
                        current = new ByteSource(rawChunk(chunks.get(next++)));
                    } catch (IOException e) {
                        throw new UncheckedIOException(e);
                    }
                    codec = new RecordCodec(context);
                }
                return current.hasRemaining();
            }

            @Override
            public Rec next() {
                if (!hasNext()) {
                    throw new NoSuchElementException();
                }
                return codec.read(current);
            }
        };
    }

    @Override
    public void close() throws IOException {
        channel.close();
    }
}
