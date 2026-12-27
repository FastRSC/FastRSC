package fastrsc.server.net;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertTrue;

import java.io.ByteArrayInputStream;
import java.io.IOException;
import java.io.InterruptedIOException;
import java.util.ArrayList;
import java.util.List;
import java.util.concurrent.BlockingQueue;
import java.util.concurrent.ConcurrentHashMap;
import java.util.concurrent.CopyOnWriteArrayList;
import java.util.concurrent.CountDownLatch;
import java.util.concurrent.LinkedBlockingQueue;
import java.util.concurrent.Semaphore;
import java.util.concurrent.TimeUnit;
import java.util.function.Consumer;
import org.junit.jupiter.api.AfterEach;
import org.junit.jupiter.api.Test;

/**
 * DATA a client sent before it read the server's CLOSED of its channel, or before a reattach took the channel to another
 * link or id, is dropped as crossing it, whenever the link's reader looked the channel up: before the close, or while it
 * takes the channel out of the link. Only DATA on a channel that is still the one named and not open ends the link.
 * A deliberate deviation (design §2, D-bot-transport).
 */
class BotLinkCrossingTest {

    private final List<NetEvent> events = new CopyOnWriteArrayList<>();
    private final List<Consumer<Boolean>> reattaches = new CopyOnWriteArrayList<>();
    private BotTransport transport;
    private BotTransport.World world;

    private BotLink link() {
        return new BotLink(transport(), new BotLink.Pipe() {
            public int read(byte[] buf, int off, int len) {
                return -1;
            }

            public void write(byte[] b, int len) {}

            public void flush() {}

            public void close() {}
        }, "127.0.0.1", false, false);
    }

    private BotTransport transport() {
        if (transport == null) {
            BotSettings s = new BotSettings(true, 0, 256, 32, 600, 10, 1000, 4, 2, 4, 50, 15, 64, List.of(), true, 1, 20, false, 1000);
            transport = new BotTransport(s, "test");
            world = transport.attach(new TestHooks(x -> {}) {
                public int world() {
                    return 1;
                }

                public byte[] configFrame() {
                    return new byte[0];
                }

                public void reattach(Connection c, Consumer<Boolean> done) {
                    reattaches.add(done);
                }
            }, events::add, () -> 0);
        }
        return transport;
    }

    /**
     * A link run by its own reader and writer: its reader reads what {@link #read} queues, its writer waits for ever on
     * its first write, so all else stays pending; and the removal of channel {@code paused} from its map, once the channel
     * is out, waits until the test has had the reader read.
     */
    private final class Wired {
        final BlockingQueue<byte[]> in = new LinkedBlockingQueue<>();
        final Semaphore idle = new Semaphore(0);
        final CountDownLatch removed = new CountDownLatch(1);
        final CountDownLatch go = new CountDownLatch(1);
        final CountDownLatch closed = new CountDownLatch(1);
        final BotLink link;

        Wired(int paused) throws Exception {
            ConcurrentHashMap<Integer, BotChannel> map = new ConcurrentHashMap<>() {
                @Override
                public boolean remove(Object key, Object value) {
                    boolean out = super.remove(key, value);
                    if (out && key.equals(paused) && removed.getCount() > 0) {
                        removed.countDown();
                        try {
                            var _ = go.await(10, TimeUnit.SECONDS);
                        } catch (InterruptedException e) {
                            Thread.currentThread().interrupt();
                        }
                    }
                    return out;
                }
            };
            link = new BotLink(transport(), new BotLink.Pipe() {
                public int read(byte[] buf, int off, int len) throws IOException {
                    try {
                        byte[] next = in.poll();
                        if (next == null) {
                            idle.release();
                            next = in.take();
                        }
                        if (next.length == 0) {
                            return -1;
                        }
                        System.arraycopy(next, 0, buf, off, next.length);
                        return next.length;
                    } catch (InterruptedException e) {
                        throw new InterruptedIOException();
                    }
                }

                public void write(byte[] b, int len) throws IOException {
                    try {
                        closed.await();
                    } catch (InterruptedException e) {
                        throw new InterruptedIOException();
                    }
                }

                public void flush() {}

                public void close() {
                    closed.countDown();
                    in.add(new byte[0]);
                }
            }, "127.0.0.1", false, false, map);
            link.start();
            // The reader's first look finds nothing: its permit, taken here, would otherwise answer the read below early.
            assertTrue(idle.tryAcquire(5, TimeUnit.SECONDS), "the reader waits for its first bytes");
            BotWire.Out o = new BotWire.Out(64).raw(BotWire.PREAMBLE, 0, 5);
            o.frame(BotWire.control(BotWire.HELLO), new BotWire.Out(32).str("test/1").str(TestBotLink.SESSION).uv(0));
            read(o);
            assertTrue(link.welcomed, "welcomed");
        }

        /** Hands {@code o}'s bytes to the reader; true once it has read them all and asks for more. */
        boolean read(BotWire.Out o) throws InterruptedException {
            idle.drainPermits();
            in.add(java.util.Arrays.copyOf(o.array(), o.size()));
            return idle.tryAcquire(5, TimeUnit.SECONDS);
        }

        /** The ERROR frames waiting to be written: the link's own failures. */
        List<String> errors() throws IOException {
            ByteArrayInputStream b = new ByteArrayInputStream(link.pendingBytes(null));
            List<String> out = new ArrayList<>();
            for (BotWire.Frame f; (f = BotWire.read(b, Integer.MAX_VALUE)) != null;) {
                if (!f.data() && f.type() == BotWire.ERROR) {
                    BotWire.In p = new BotWire.In(f.payload());
                    out.add(p.uv() + " " + p.str(1024));
                }
            }
            return out;
        }

        void close() {
            link.kill();
        }
    }

    private static BotWire.Out data(int channel, byte... payload) {
        return new BotWire.Out(16).frame(channel << 1, new BotWire.Out(8).raw(payload, 0, payload.length));
    }

    @AfterEach
    void close() {
        transport.close();
    }

    /** A channel opened on {@code l} as {@code id}, answered OK and joined. */
    private BotChannel open(BotLink l, int id) {
        BotChannel c = new BotChannel(world, id, l, id, "bot", new byte[32], 10010);
        l.put(id, c);
        l.openSent();
        c.write(new byte[] {0x40});
        c.joined(true);
        return c;
    }

    private long reads() {
        return events.stream().filter(e -> e instanceof NetEvent.Read).count();
    }

    @Test
    void data_on_an_open_channel_is_read() throws Exception {
        BotLink a = link();
        BotChannel c = open(a, 3);
        assertTrue(c.received(a, 3, new byte[] {0, 1, 67}));
        assertEquals(1, reads());
    }

    @Test
    void data_crossing_a_reattach_to_another_link_is_dropped_on_the_old_one() throws Exception {
        BotLink a = link();
        BotLink b = link();
        BotChannel c = open(a, 3);
        assertTrue(c.tryReattach(b, 7, new byte[32], fastrsc.server.protocol.ClientProfile.Family.CUSTOM, false, 0));
        assertFalse(a.has(3), "gone from the old link");
        assertTrue(c.received(a, 3, new byte[] {0, 1, 67}), "the old link's reader looked it up first: dropped, not an error");
        assertEquals(0, reads());
        assertFalse(c.received(b, 7, new byte[] {0, 1, 67}), "on the new id before its OPENED: not open");
        reattaches.getFirst().accept(true);
        assertTrue(c.received(a, 3, new byte[] {0, 1, 67}), "the old link's, once the reattach is done: dropped");
        assertEquals(0, reads());
        assertTrue(c.received(b, 7, new byte[] {0, 1, 67}));
        assertEquals(1, reads());
    }

    @Test
    void data_crossing_a_server_close_is_dropped() throws Exception {
        BotLink a = link();
        BotChannel c = open(a, 3);
        c.close();
        assertFalse(a.has(3));
        assertTrue(c.received(a, 3, new byte[] {0, 1, 67}), "looked up before the close: dropped");
        assertEquals(0, reads());
    }

    @Test
    void data_the_reader_finds_no_channel_for_while_a_server_close_takes_it_out_is_dropped() throws Exception {
        Wired w = new Wired(3);
        try {
            BotChannel c = open(w.link, 3);
            Thread closer = Thread.ofVirtual().start(c::close);
            assertTrue(w.removed.await(5, TimeUnit.SECONDS), "the close took the channel out");
            try {
                assertTrue(w.read(data(3, (byte) 0, (byte) 1, (byte) 67)), "the reader read the DATA");
            } finally {
                w.go.countDown();
            }
            closer.join(5_000);
            assertEquals(List.of(), w.errors(), "the link plays on");
            assertEquals(0, reads());
            assertTrue(w.read(data(3, (byte) 0, (byte) 1, (byte) 67)), "and after the close");
            assertEquals(List.of(), w.errors());
        } finally {
            w.close();
        }
    }

    @Test
    void data_the_reader_finds_no_channel_for_while_the_queue_bound_drops_it_is_dropped() throws Exception {
        Wired w = new Wired(3);
        try {
            List<BotChannel> cs = new ArrayList<>();
            for (int i = 0; i < 100; i++) {
                cs.add(open(w.link, i));
            }
            Thread writer = Thread.ofVirtual().start(() -> {
                // Until the bound drops it, whatever the writer took before it stalled.
                for (int i = 0; i < 160 && w.removed.getCount() > 0; i++) {
                    cs.get(3).write(new byte[64 * 1024]);
                }
            });
            assertTrue(w.removed.await(10, TimeUnit.SECONDS), "past 4 MiB the channel is dropped");
            try {
                assertTrue(w.read(data(3, (byte) 0, (byte) 1, (byte) 67)), "the reader read the DATA");
            } finally {
                w.go.countDown();
            }
            writer.join(5_000);
            assertEquals(List.of(), w.errors(), "the link plays on");
            assertEquals(BotChannel.State.DETACHED, cs.get(3).state);
        } finally {
            w.close();
        }
    }

    @Test
    void data_before_the_login_is_answered_is_not_open() throws Exception {
        BotLink a = link();
        BotChannel c = new BotChannel(world, 5, a, 5, "bot", new byte[32], 10010);
        a.put(5, c);
        assertFalse(c.received(a, 5, new byte[] {0, 1, 67}));
    }
}
