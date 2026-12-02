// SPDX-License-Identifier: MIT
package openrsc.botlink;

import com.github.luben.zstd.ZstdBufferDecompressingStreamNoFinalizer;
import java.io.IOException;
import java.nio.ByteBuffer;

/**
 * The server's zstd stream, decoded as its bytes arrive, in pieces of any size. Its frames may ask for no more window
 * than the link offered, so a server cannot make it hold more; what it decodes is handed on {@link #CHUNK} bytes at a
 * time, so one small piece that decodes to a great deal is never held whole. One per link, fed by its reader alone;
 * {@link #close}, from any thread, frees its native memory once no feed is under way.
 */
final class ZstdIn implements AutoCloseable {

    /** The most decoded bytes handed on at once. */
    static final int CHUNK = 64 * 1024;

    /** Where decoded bytes go. */
    @FunctionalInterface
    interface Sink {
        void accept(byte[] b, int off, int n) throws IOException;
    }

    private static final class Stream extends ZstdBufferDecompressingStreamNoFinalizer {
        Stream() {
            super(ByteBuffer.allocate(0));
        }

        void from(ByteBuffer b) {
            source = b;
        }

        boolean more() {
            return source.hasRemaining();
        }
    }

    private final Stream stream = new Stream();
    private final byte[] out = new byte[CHUNK];
    private final ByteBuffer outBuf = ByteBuffer.wrap(out);
    private boolean closed;

    /** @param windowLogMax the window offered in HELLO, as a log: a frame needing more fails the link */
    ZstdIn(int windowLogMax) throws IOException {
        try {
            stream.setLongMax(windowLogMax);
        } catch (IOException | RuntimeException e) {
            stream.close();
            throw e;
        }
    }

    /** Decodes {@code n} bytes of {@code b} from {@code off}, handing on all they decode to. */
    synchronized void feed(byte[] b, int off, int n, Sink sink) throws IOException {
        if (closed) {
            throw new IOException("the link's zstd stream is closed");
        }
        ByteBuffer in = ByteBuffer.wrap(b, off, n);
        stream.from(in);
        while (true) {
            int before = in.position();
            outBuf.clear();
            int got = stream.read(outBuf);
            if (got > 0) {
                sink.accept(out, 0, got);
            }
            // An output buffer left short with the input all taken means zstd has handed out all it can so far.
            if ((got < out.length && !stream.more()) || (got == 0 && in.position() == before)) {
                break;
            }
        }
        if (!stream.hasRemaining()) {
            throw new Wire.ProtocolException("the server's zstd stream ended; it never ends while the link runs");
        }
    }

    @Override
    public synchronized void close() {
        closed = true;
        stream.close();
    }
}
