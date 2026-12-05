package fastrsc.server.net;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertTrue;

import java.util.List;
import java.util.concurrent.CopyOnWriteArrayList;
import java.util.concurrent.CountDownLatch;
import java.util.concurrent.TimeUnit;
import java.util.function.Consumer;
import org.junit.jupiter.api.AfterEach;
import org.junit.jupiter.api.Test;

/**
 * How a bot link's end is told: one line naming its first cause, its lifetime, channels, bytes and last write; and a writer
 * that fails for any reason ends the link rather than leave it reading with nothing written.
 * A deliberate deviation (design §2, D-bot-transport).
 */
class BotLinkEndTest {

    private final List<String> lines = new CopyOnWriteArrayList<>();
    private final CountDownLatch pipeClosed = new CountDownLatch(1);
    private BotTransport transport;
    private BotTransport.World world;

    private BotLink link(BotLink.Pipe pipe) {
        BotSettings s = new BotSettings(true, 0, 256, 32, 600, 10, 1000, 4, 2, 4, 50, 15, 64, List.of(), true, 1, 20, false, 1000);
        transport = new BotTransport(s, "test");
        world = transport.attach(new TestHooks(lines::add) {
            public int world() {
                return 1;
            }

            public byte[] configFrame() {
                return new byte[0];
            }

            public void reattach(Connection c, Consumer<Boolean> done) {
                done.accept(false);
            }
        }, e -> {}, () -> 0);
        return new BotLink(transport, pipe, "127.0.0.1", false, false);
    }

    /** A pipe whose reads wait for its close, then end; its writes go to {@code write}. */
    private BotLink.Pipe pipe(Consumer<Integer> write) {
        return new BotLink.Pipe() {
            public int read(byte[] buf, int off, int len) throws java.io.IOException {
                try {
                    pipeClosed.await();
                } catch (InterruptedException e) {
                    throw new java.io.InterruptedIOException();
                }
                return -1;
            }

            public void write(byte[] b, int len) {
                write.accept(len);
            }

            public void flush() {}

            public void close() {
                pipeClosed.countDown();
            }
        };
    }

    @AfterEach
    void close() {
        transport.close();
    }

    private String endLine() throws InterruptedException {
        long deadline = System.nanoTime() + TimeUnit.SECONDS.toNanos(5);
        while (System.nanoTime() < deadline) {
            for (String l : lines) {
                if (l.contains(" ended after ")) {
                    return l;
                }
            }
            Thread.sleep(10);
        }
        throw new AssertionError("no end line in 5 s: " + lines);
    }

    @Test
    void a_writer_that_throws_ends_the_link_and_the_end_line_says_so() throws Exception {
        BotLink l = link(pipe(n -> {
            throw new IllegalStateException("a broken encoder");
        }));
        l.start();
        l.control(null, BotWire.PING, new BotWire.Out(10).uv(1));
        l.flushPoint(world);
        assertTrue(pipeClosed.await(5, TimeUnit.SECONDS), "the link closed");
        String line = endLine();
        assertTrue(line.matches("bot link " + l.id + " from 127\\.0\\.0\\.1 ended after \\d+ s: the writer failed:"
                + " java\\.lang\\.IllegalStateException: a broken encoder;.*"), line);
        assertEquals(1, lines.stream().filter(x -> x.contains(" ended after ")).count(), "told once");
    }

    @Test
    void a_link_killed_names_its_cause_its_channels_and_what_it_wrote() throws Exception {
        long[] written = new long[1];
        BotLink l = link(pipe(n -> written[0] += n));
        l.start();
        l.control(null, BotWire.PING, new BotWire.Out(10).uv(1));
        l.flushPoint(world);
        long deadline = System.nanoTime() + TimeUnit.SECONDS.toNanos(5);
        while (l.stats(System.nanoTime()).bytesOut() == 0 && System.nanoTime() < deadline) {
            Thread.sleep(10);
        }
        BotTransport.LinkStats stats = l.stats(System.nanoTime());
        assertEquals(written[0], stats.bytesOut());
        assertEquals(0, stats.writingNanos(), "no write under way");
        l.kill("nothing read in 45 s");
        l.kill("a second cause, not told");
        String line = endLine();
        assertTrue(line.matches("bot link \\d+ from 127\\.0\\.0\\.1 ended after \\d+ s: nothing read in 45 s; 0 channels, 0 KiB out, 0 KiB in,"
                + " last write \\d+ ms ago"), line);
    }

    /**
     * A reply queued for a world's batch just before the link fails, as an OPEN's refusal is just before the session check
     * it asks for, is written before the ERROR, which is the link's last frame; what is queued after the fail is not.
     */
    @Test
    void what_was_queued_before_a_fail_is_written_before_its_error() throws Exception {
        java.io.ByteArrayOutputStream out = new java.io.ByteArrayOutputStream();
        BotLink l = link(new BotLink.Pipe() {
            public int read(byte[] buf, int off, int len) throws java.io.IOException {
                try {
                    pipeClosed.await();
                } catch (InterruptedException e) {
                    throw new java.io.InterruptedIOException();
                }
                return -1;
            }

            public void write(byte[] b, int len) {
                synchronized (out) {
                    out.write(b, 0, len);
                }
            }

            public void flush() {}

            public void close() {
                pipeClosed.countDown();
            }
        });
        l.start();
        l.opened(world, 7, BotWire.NOT_YOURS, 3, 0);
        l.fail(BotWire.SESSION_REJECTED, "the session token no longer opens anything");
        l.opened(world, 8, BotWire.NOT_YOURS, 3, 0);
        assertTrue(pipeClosed.await(5, TimeUnit.SECONDS), "the link closed");
        byte[] written;
        synchronized (out) {
            written = out.toByteArray();
        }
        java.io.InputStream in = new java.io.ByteArrayInputStream(written);
        List<String> frames = new java.util.ArrayList<>();
        for (BotWire.Frame f; (f = BotWire.read(in, BotWire.MAX_FRAME)) != null; ) {
            if (f.data() || f.type() == BotWire.BATCH) {
                continue;
            }
            BotWire.In p = new BotWire.In(f.payload());
            frames.add(f.type() == BotWire.OPENED ? "OPENED " + p.uvInt(Integer.MAX_VALUE) + " " + p.u8()
                    : f.type() == BotWire.ERROR ? "ERROR " + p.uvInt(Integer.MAX_VALUE) : "type " + f.type());
        }
        assertEquals(List.of("OPENED 7 " + BotWire.NOT_YOURS, "ERROR " + BotWire.SESSION_REJECTED), frames);
    }
}
