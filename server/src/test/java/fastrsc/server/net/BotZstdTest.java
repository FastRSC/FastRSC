package fastrsc.server.net;

import static org.junit.jupiter.api.Assertions.assertArrayEquals;
import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertNotNull;
import static org.junit.jupiter.api.Assertions.assertTrue;

import com.github.luben.zstd.ZstdDecompressCtx;
import java.io.ByteArrayInputStream;
import java.io.ByteArrayOutputStream;
import java.io.IOException;
import java.nio.ByteBuffer;
import java.util.ArrayList;
import java.util.List;
import java.util.concurrent.BlockingQueue;
import java.util.concurrent.CopyOnWriteArrayList;
import java.util.concurrent.LinkedBlockingQueue;
import java.util.concurrent.TimeUnit;
import java.util.function.Consumer;
import org.junit.jupiter.api.AfterEach;
import org.junit.jupiter.api.Test;

/**
 * A link's zstd (docs/bot-transport.md §3.3, §7) on a link whose pipe the test feeds and reads: WELCOME uncompressed, then
 * one zstd stream flushed a batch at a time, its window the client's offer capped at MAX_WINDOW_LOG; a remote HELLO offering no
 * zstd refused with ERROR 10 under {@code required}; loopback taken uncompressed; {@code off} granting none.
 * A deliberate deviation (design §2, D-bot-transport).
 */
class BotZstdTest {

    private static final int WAIT_MS = 5000;

    private final List<String> lines = new CopyOnWriteArrayList<>();
    private BotTransport transport;
    private BotTransport.World world;

    /** One link's pipe: what the test hands it to read, and each write the link made. */
    private static final class FakePipe implements BotLink.Pipe {
        final BlockingQueue<byte[]> toRead = new LinkedBlockingQueue<>();
        final BlockingQueue<byte[]> writes = new LinkedBlockingQueue<>();
        private final ByteArrayOutputStream writing = new ByteArrayOutputStream();
        private byte[] cur = new byte[0];
        private int at;
        volatile boolean closed;

        public int read(byte[] buf, int off, int len) throws IOException {
            try {
                while (at >= cur.length) {
                    cur = toRead.take();
                    at = 0;
                    if (cur.length == 0) {
                        return -1;
                    }
                }
            } catch (InterruptedException e) {
                throw new IOException(e);
            }
            int n = Math.min(len, cur.length - at);
            System.arraycopy(cur, at, buf, off, n);
            at += n;
            return n;
        }

        public void write(byte[] b, int len) {
            writing.write(b, 0, len);
        }

        public void flush() {
            writes.add(writing.toByteArray());
            writing.reset();
        }

        public void close() {
            closed = true;
            toRead.add(new byte[0]);
        }

        byte[] nextWrite() throws InterruptedException {
            byte[] w = writes.poll(WAIT_MS, TimeUnit.MILLISECONDS);
            assertNotNull(w, "a write in time");
            return w;
        }
    }

    private BotLink link(String host, boolean required, FakePipe pipe) {
        BotSettings s = new BotSettings(true, 0, 256, 32, 600, 10, 1000, 4, 2, 4, 50, 15, 64, List.of(), required, 1, 20, false, 1000);
        transport = new BotTransport(s, "test");
        world = transport.attach(new TestHooks(lines::add) {
            public int world() {
                return 1;
            }

            public byte[] configFrame() {
                return new byte[] {0, 3, 19};
            }

            public void reattach(Connection c, Consumer<Boolean> done) {
                done.accept(false);
            }
        }, e -> {}, () -> 0);
        BotLink l = new BotLink(transport, pipe, host, true, true);
        l.start();
        return l;
    }

    @AfterEach
    void close() {
        if (transport != null) {
            transport.close();
        }
    }

    /** The preamble and a HELLO offering {@code capabilities}, with {@code windowLog} when it offers zstd. */
    private static byte[] hello(int capabilities, int windowLog) {
        BotWire.Out body = new BotWire.Out(48).str("test/1").str(TestBotLink.SESSION).uv(capabilities);
        if ((capabilities & BotWire.ZSTD) != 0) {
            body.u8(windowLog);
        }
        BotWire.Out o = new BotWire.Out(64).raw(BotWire.PREAMBLE, 0, 5);
        o.frame(BotWire.control(BotWire.HELLO), body);
        return java.util.Arrays.copyOf(o.array(), o.size());
    }

    private static List<BotWire.Frame> frames(byte[] b) throws IOException {
        ByteArrayInputStream in = new ByteArrayInputStream(b);
        List<BotWire.Frame> out = new ArrayList<>();
        for (BotWire.Frame f; (f = BotWire.read(in, BotWire.MAX_FRAME)) != null;) {
            out.add(f);
        }
        return out;
    }

    /** The first frame of {@code b}, and the length of its bytes. */
    private static int firstFrameLength(byte[] b) throws IOException {
        ByteArrayInputStream in = new ByteArrayInputStream(b);
        assertNotNull(BotWire.read(in, BotWire.MAX_FRAME));
        return b.length - in.available();
    }

    /** What {@code d} makes of {@code in}, all of it: a flushed stream decodes whole, with nothing held back. */
    private static byte[] inflate(ZstdDecompressCtx d, byte[] in, int off) {
        ByteBuffer src = ByteBuffer.allocateDirect(in.length - off).put(in, off, in.length - off).flip();
        ByteBuffer dst = ByteBuffer.allocateDirect(1 << 16);
        ByteArrayOutputStream out = new ByteArrayOutputStream();
        while (true) {
            dst.clear();
            d.decompressDirectByteBufferStream(dst, src);
            dst.flip();
            byte[] chunk = new byte[dst.remaining()];
            dst.get(chunk);
            out.writeBytes(chunk);
            if (!src.hasRemaining() && chunk.length < dst.capacity()) {
                return out.toByteArray();
            }
        }
    }

    @Test
    void a_granted_link_sends_welcome_plain_then_one_stream_flushed_a_batch_at_a_time() throws Exception {
        FakePipe pipe = new FakePipe();
        BotLink l = link("203.0.113.7", true, pipe);
        pipe.toRead.add(hello(BotWire.ZSTD, 23));
        byte[] first = pipe.nextWrite();
        int welcomeEnds = firstFrameLength(first);
        BotWire.Frame welcome = frames(java.util.Arrays.copyOf(first, welcomeEnds)).getFirst();
        assertEquals(BotWire.WELCOME, welcome.type());
        BotWire.In w = new BotWire.In(welcome.payload());
        assertEquals(BotWire.PROTOCOL, w.uv());
        assertEquals(BotWire.ZSTD, w.uv(), "zstd granted");
        assertTrue(l.compressed());
        assertEquals(0xFD2FB528, ByteBuffer.wrap(first, welcomeEnds, 4).order(java.nio.ByteOrder.LITTLE_ENDIAN).getInt(),
                "a zstd frame follows WELCOME");
        assertEquals(0, first[welcomeEnds + 4] & 0x20, "not one segment: the window is named");
        assertEquals((BotWire.MAX_WINDOW_LOG - 10) << 3, first[welcomeEnds + 5] & 0xFF, "the window capped at MAX_WINDOW_LOG, past the offered 2^23");

        try (ZstdDecompressCtx d = new ZstdDecompressCtx()) {
            List<BotWire.Frame> afterWelcome = frames(inflate(d, first, welcomeEnds));
            assertEquals(List.of(BotWire.BATCH), afterWelcome.stream().map(BotWire.Frame::type).toList(), "the batch WELCOME went in");

            BotChannel c = new BotChannel(world, 0, l, 4, "bot", new byte[32], 10010);
            l.put(4, c);
            l.openSent();
            c.write(new byte[] {0x40});
            c.joined(true);
            assertEquals(List.of(BotWire.OPENED, BotWire.BATCH), frames(inflate(d, pipe.nextWrite(), 0)).stream()
                    .map(BotWire.Frame::type).toList(), "the login's answer, between ticks");
            byte[] view = new byte[3000];
            for (int i = 0; i < view.length; i++) {
                view[i] = (byte) (i * 7 / 13);
            }
            long raw = 0;
            long sent = 0;
            for (int tick = 0; tick < 20; tick++) {
                world.tickStarted();
                c.write(view);
                world.flushPoint();
                byte[] b = pipe.nextWrite();
                List<BotWire.Frame> fs = frames(inflate(d, b, 0));
                assertEquals(2, fs.size(), "a DATA frame and BATCH, whole from this write alone");
                assertTrue(fs.get(0).data());
                assertEquals(4, fs.get(0).channel());
                assertArrayEquals(view, fs.get(0).payload(), "the channel's bytes as written");
                assertEquals(BotWire.BATCH, fs.get(1).type());
                raw += view.length + 6;
                sent += b.length;
            }
            assertTrue(sent * 10 < raw, "a tick like the last costs little: " + sent + " bytes for " + raw);
        }
    }

    @Test
    void a_remote_hello_without_zstd_is_refused() throws Exception {
        FakePipe pipe = new FakePipe();
        BotLink l = link("203.0.113.7", true, pipe);
        pipe.toRead.add(hello(0, 0));
        List<BotWire.Frame> fs = frames(pipe.nextWrite());
        assertEquals(List.of(BotWire.ERROR, BotWire.BATCH), fs.stream().map(BotWire.Frame::type).toList(), "no WELCOME");
        BotWire.In e = new BotWire.In(fs.getFirst().payload());
        assertEquals(BotWire.COMPRESSION_REQUIRED, e.uv());
        assertTrue(e.str(1024).contains("zstd required"));
        assertFalse(l.welcomed);
        long deadline = System.nanoTime() + TimeUnit.MILLISECONDS.toNanos(WAIT_MS);
        while (!pipe.closed && System.nanoTime() < deadline) {
            Thread.sleep(10);
        }
        assertTrue(pipe.closed, "the link closed after its ERROR");
    }

    @Test
    void a_hello_of_the_name_alone_counts_as_offering_nothing() throws Exception {
        FakePipe pipe = new FakePipe();
        link("198.51.100.1", true, pipe);
        BotWire.Out o = new BotWire.Out(64).raw(BotWire.PREAMBLE, 0, 5);
        o.frame(BotWire.control(BotWire.HELLO), new BotWire.Out(48).str("old/1").str(TestBotLink.SESSION));
        pipe.toRead.add(java.util.Arrays.copyOf(o.array(), o.size()));
        BotWire.In e = new BotWire.In(frames(pipe.nextWrite()).getFirst().payload());
        assertEquals(BotWire.COMPRESSION_REQUIRED, e.uv());
    }

    @Test
    void loopback_may_go_uncompressed_or_ask_for_zstd() throws Exception {
        for (String host : List.of("127.0.0.1", "127.0.0.2", "0:0:0:0:0:0:0:1")) {
            FakePipe pipe = new FakePipe();
            BotLink l = link(host, true, pipe);
            pipe.toRead.add(hello(0, 0));
            List<BotWire.Frame> fs = frames(pipe.nextWrite());
            assertEquals(List.of(BotWire.WELCOME, BotWire.BATCH), fs.stream().map(BotWire.Frame::type).toList(), host);
            BotWire.In w = new BotWire.In(fs.getFirst().payload());
            w.uv();
            assertEquals(0, w.uv(), "nothing granted to " + host);
            assertFalse(l.compressed());
            transport.close();
        }
        FakePipe pipe = new FakePipe();
        BotLink l = link("127.0.0.1", true, pipe);
        pipe.toRead.add(hello(BotWire.ZSTD, 16));
        byte[] first = pipe.nextWrite();
        assertTrue(l.compressed(), "loopback offering zstd is granted it, as a load test may");
        int welcomeEnds = firstFrameLength(first);
        assertEquals((16 - 10) << 3, first[welcomeEnds + 5] & 0xFF, "the window the client offered, under the cap");
    }

    @Test
    void off_grants_none_and_takes_every_host_uncompressed() throws Exception {
        FakePipe pipe = new FakePipe();
        BotLink l = link("203.0.113.7", false, pipe);
        pipe.toRead.add(hello(BotWire.ZSTD, 20));
        List<BotWire.Frame> fs = frames(pipe.nextWrite());
        assertEquals(List.of(BotWire.WELCOME, BotWire.BATCH), fs.stream().map(BotWire.Frame::type).toList());
        BotWire.In w = new BotWire.In(fs.getFirst().payload());
        w.uv();
        assertEquals(0, w.uv());
        assertFalse(l.compressed());
    }

    @Test
    void a_window_below_zstds_least_is_a_protocol_error() throws Exception {
        FakePipe pipe = new FakePipe();
        link("203.0.113.7", true, pipe);
        pipe.toRead.add(hello(BotWire.ZSTD, 9));
        BotWire.In e = new BotWire.In(frames(pipe.nextWrite()).getFirst().payload());
        assertEquals(BotWire.PROTOCOL_ERROR, e.uv());
    }
}
