package fastrsc.server.net;

import com.github.luben.zstd.ZstdOutputStreamNoFinalizer;
import java.io.IOException;
import java.io.OutputStream;

/**
 * A link's zstd stream, server to client (docs/bot-transport.md §7): every byte the link sends after WELCOME, as one zstd
 * frame that is never ended, flushed at the end of each batch so the client can decode the whole batch at once. Its window
 * spans the batches, which is what makes a tick's views, alike from bot to bot and tick to tick, cheap. One thread at a
 * time: the link's writer. Closed with the link, which frees its native memory.
 */
public final class BotZstd implements AutoCloseable {

    private final ZstdOutputStreamNoFinalizer z;
    private BotWire.Out into;

    /**
     * @param level zstd's level, {@code bot_transport_zstd_level}
     * @param windowLog the window a client decodes with is 2 to this, {@link BotWire#MIN_WINDOW_LOG} to
     *     {@link BotWire#MAX_WINDOW_LOG}
     */
    public BotZstd(int level, int windowLog) throws IOException {
        if (windowLog < BotWire.MIN_WINDOW_LOG || windowLog > BotWire.MAX_WINDOW_LOG) {
            throw new IllegalArgumentException("a window log of " + windowLog);
        }
        z = new ZstdOutputStreamNoFinalizer(new OutputStream() {
            @Override
            public void write(int b) {
                into.u8(b);
            }

            @Override
            public void write(byte[] b, int off, int len) {
                into.raw(b, off, len);
            }
        });
        z.setLevel(level);
        z.setWindowLog(windowLog);
    }

    /** {@code len} bytes of {@code b} from {@code off}, compressed and flushed, appended to {@code out}. */
    public void compress(byte[] b, int off, int len, BotWire.Out out) throws IOException {
        into = out;
        try {
            z.write(b, off, len);
            z.flush();
        } finally {
            into = null;
        }
    }

    @Override
    public void close() {
        into = new BotWire.Out(64);
        try {
            z.closeWithoutClosingParentStream();
        } catch (IOException e) {
            // its native memory is freed whatever the end of the frame did
        } finally {
            into = null;
        }
    }
}
