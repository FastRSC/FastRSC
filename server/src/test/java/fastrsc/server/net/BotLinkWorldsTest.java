package fastrsc.server.net;

import static org.junit.jupiter.api.Assertions.assertArrayEquals;
import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertNotNull;
import static org.junit.jupiter.api.Assertions.assertNull;
import static org.junit.jupiter.api.Assertions.assertTrue;

import java.io.ByteArrayInputStream;
import java.io.ByteArrayOutputStream;
import java.io.IOException;
import java.util.ArrayList;
import java.util.HashMap;
import java.util.List;
import java.util.Map;
import java.util.Set;
import java.util.concurrent.BlockingQueue;
import java.util.concurrent.CopyOnWriteArrayList;
import java.util.concurrent.LinkedBlockingQueue;
import java.util.concurrent.TimeUnit;
import java.util.function.Consumer;
import org.junit.jupiter.api.AfterEach;
import org.junit.jupiter.api.Test;

/**
 * One link serving two worlds of a JVM (docs/launcher-tunnel.md §6, docs/bot-transport.md §12.2): WELCOME names the
 * realm and both worlds; each world's frames wait in a batch of its own, written at that world's flush point, so a
 * batch crosses characters but never worlds, though both worlds' game threads write into the link at once.
 * A deliberate deviation (design §2, D-bot-transport).
 */
class BotLinkWorldsTest {

    private final List<String> lines = new CopyOnWriteArrayList<>();
    private BotTransport transport;

    /** A link's pipe: what it is handed to read, and each write it made. */
    private static final class Pipe implements BotLink.Pipe {
        final BlockingQueue<byte[]> toRead = new LinkedBlockingQueue<>();
        final BlockingQueue<byte[]> writes = new LinkedBlockingQueue<>();
        private final ByteArrayOutputStream writing = new ByteArrayOutputStream();
        private byte[] cur = new byte[0];
        private int at;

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
            toRead.add(new byte[0]);
        }
    }

    private BotTransport.World attach(int number) {
        return transport.attach(new TestHooks(lines::add) {
            public int world() {
                return number;
            }

            public byte[] configFrame() {
                return new byte[] {0, 3, 19};
            }

            public void reattach(Connection c, Consumer<Boolean> done) {
                done.accept(false);
            }
        }, e -> {}, () -> 0);
    }

    @AfterEach
    void close() {
        transport.close();
    }

    private static List<BotWire.Frame> frames(byte[] b) throws IOException {
        ByteArrayInputStream in = new ByteArrayInputStream(b);
        List<BotWire.Frame> out = new ArrayList<>();
        for (BotWire.Frame f; (f = BotWire.read(in, BotWire.MAX_FRAME)) != null;) {
            out.add(f);
        }
        return out;
    }

    private static byte[] hello() {
        BotWire.Out o = new BotWire.Out(64).raw(BotWire.PREAMBLE, 0, 5);
        o.frame(BotWire.control(BotWire.HELLO), new BotWire.Out(48).str("test/1").str(TestBotLink.SESSION).uv(0));
        return java.util.Arrays.copyOf(o.array(), o.size());
    }

    /** A channel of {@code w} opened on {@code l} as {@code id}, answered OK and joined. */
    private static BotChannel open(BotTransport.World w, BotLink l, int id) {
        BotChannel c = new BotChannel(w, id, l, id, "bot" + id, new byte[32], 10010);
        l.put(id, c);
        l.openSent();
        c.write(new byte[] {0x40});
        c.joined(true);
        return c;
    }

    /** Each batch written from now until {@code n} have come: the channels of its DATA frames, and their bytes. */
    private static List<Map<Integer, Integer>> batches(Pipe pipe, int n) throws Exception {
        List<Map<Integer, Integer>> out = new ArrayList<>();
        while (out.size() < n) {
            byte[] w = pipe.writes.poll(10, TimeUnit.SECONDS);
            assertNotNull(w, "a write in time, " + out.size() + " of " + n);
            Map<Integer, Integer> batch = new HashMap<>();
            for (BotWire.Frame f : frames(w)) {
                if (f.data()) {
                    batch.merge(f.channel(), f.payload().length, Integer::sum);
                } else if (f.type() == BotWire.BATCH) {
                    out.add(batch);
                    batch = new HashMap<>();
                }
            }
        }
        return out;
    }

    @Test
    void a_link_names_both_worlds_and_flushes_each_at_its_own_flush_point() throws Exception {
        BotSettings s = new BotSettings(true, 0, 256, 32, 600, 10, 1000, 4, 2, 4, 50, 15, 64, List.of(), true, 1, 20, false, 1000);
        transport = new BotTransport(s, "kimchi");
        BotTransport.World one = attach(1);
        BotTransport.World two = attach(2);
        Pipe pipe = new Pipe();
        BotLink l = new BotLink(transport, pipe, "127.0.0.1", true, false);
        l.start();
        pipe.toRead.add(hello());
        List<BotWire.Frame> first = frames(pipe.writes.poll(10, TimeUnit.SECONDS));
        BotWire.In w = new BotWire.In(first.getFirst().payload());
        assertEquals(BotWire.WELCOME, first.getFirst().type());
        assertEquals(BotWire.PROTOCOL, w.uv());
        assertEquals(0, w.uv(), "no zstd asked, none granted");
        assertEquals("kimchi", w.str(64), "the realm");
        assertEquals(2, w.uv(), "two worlds");
        assertEquals(1, w.uv());
        assertEquals(2, w.uv());

        BotChannel a = open(one, l, 1);
        BotChannel b = open(two, l, 2);
        batches(pipe, 2);
        one.tickStarted();
        two.tickStarted();
        a.write(new byte[100]);
        b.write(new byte[200]);
        assertNull(pipe.writes.poll(100, TimeUnit.MILLISECONDS), "nothing goes while both worlds tick");
        one.flushPoint();
        assertEquals(List.of(Map.of(1, 100)), batches(pipe, 1), "world 1's flush point sends world 1's frames alone");
        assertNull(pipe.writes.poll(100, TimeUnit.MILLISECONDS), "world 2's wait for its own");
        b.write(new byte[50]);
        two.flushPoint();
        assertEquals(List.of(Map.of(2, 250)), batches(pipe, 1));
    }

    @Test
    void a_client_batch_that_asks_is_answered_at_once_with_its_number_while_its_world_ticks() throws Exception {
        BotSettings s = new BotSettings(true, 0, 256, 32, 600, 10, 1000, 4, 2, 4, 50, 15, 64, List.of(), true, 1, 20, false, 1000);
        transport = new BotTransport(s, "kimchi");
        BotTransport.World one = attach(1);
        Pipe pipe = new Pipe();
        BotLink l = new BotLink(transport, pipe, "127.0.0.1", true, false);
        l.start();
        pipe.toRead.add(hello());
        pipe.writes.poll(10, TimeUnit.SECONDS);
        BotChannel a = open(one, l, 1);
        batches(pipe, 1);
        one.tickStarted();
        a.write(new byte[100]);
        BotWire.Out unasked = new BotWire.Out(16);
        unasked.frame(BotWire.control(BotWire.BATCH), new BotWire.Out(10).uv(299));
        pipe.toRead.add(java.util.Arrays.copyOf(unasked.array(), unasked.size()));
        assertNull(pipe.writes.poll(200, TimeUnit.MILLISECONDS), "a batch that does not ask is not answered");
        BotWire.Out batch = new BotWire.Out(16);
        batch.frame(BotWire.control(BotWire.BATCH), new BotWire.Out(10).uv(300).uv(BotWire.ACK_WANTED));
        long sent = System.nanoTime();
        pipe.toRead.add(java.util.Arrays.copyOf(batch.array(), batch.size()));
        byte[] w = pipe.writes.poll(10, TimeUnit.SECONDS);
        long ms = TimeUnit.NANOSECONDS.toMillis(System.nanoTime() - sent);
        assertNotNull(w, "an answer");
        List<BotWire.Frame> got = frames(w);
        assertEquals(List.of(BotWire.ACK, BotWire.BATCH), got.stream().map(f -> f.data() ? -1 : f.type()).toList(),
                "the ACK alone in the link's own batch, the world's frames waiting for its flush point");
        assertEquals(300, new BotWire.In(got.getFirst().payload()).uv(), "the client's batch number");
        assertTrue(ms < 1000, "at once, not at the world's flush point: " + ms + " ms");
        one.flushPoint();
        assertEquals(List.of(Map.of(1, 100)), batches(pipe, 1));
    }

    @Test
    void two_worlds_writing_at_once_never_share_a_batch() throws Exception {
        BotSettings s = new BotSettings(true, 0, 256, 32, 600, 10, 1000, 4, 2, 4, 50, 15, 64, List.of(), true, 1, 20, false, 1000);
        transport = new BotTransport(s, "kimchi");
        BotTransport.World one = attach(1);
        BotTransport.World two = attach(2);
        Pipe pipe = new Pipe();
        BotLink l = new BotLink(transport, pipe, "127.0.0.1", true, false);
        l.start();
        pipe.toRead.add(hello());
        assertNotNull(pipe.writes.poll(10, TimeUnit.SECONDS));
        List<BotChannel> ofOne = List.of(open(one, l, 0), open(one, l, 1));
        List<BotChannel> ofTwo = List.of(open(two, l, 2), open(two, l, 3));
        batches(pipe, 2);
        int ticks = 200;
        List<Thread> games = new ArrayList<>();
        for (Object[] g : new Object[][] {{one, ofOne}, {two, ofTwo}}) {
            BotTransport.World world = (BotTransport.World) g[0];
            @SuppressWarnings("unchecked")
            List<BotChannel> cs = (List<BotChannel>) g[1];
            games.add(Thread.ofPlatform().start(() -> {
                for (int t = 0; t < ticks; t++) {
                    world.tickStarted();
                    for (BotChannel c : cs) {
                        c.write(new byte[10 + t % 7]);
                    }
                    world.flushPoint();
                }
            }));
        }
        for (Thread t : games) {
            t.join();
        }
        Map<Integer, Integer> total = new HashMap<>();
        int expected = 0;
        for (int t = 0; t < ticks; t++) {
            expected += 10 + t % 7;
        }
        long deadline = System.nanoTime() + TimeUnit.SECONDS.toNanos(10);
        while (!total.equals(Map.of(0, expected, 1, expected, 2, expected, 3, expected)) && System.nanoTime() < deadline) {
            byte[] w = pipe.writes.poll(1, TimeUnit.SECONDS);
            if (w == null) {
                continue;
            }
            Set<Integer> worlds = new java.util.HashSet<>();
            for (BotWire.Frame f : frames(w)) {
                if (f.data()) {
                    worlds.add(f.channel() < 2 ? 1 : 2);
                    total.merge(f.channel(), f.payload().length, Integer::sum);
                }
            }
            assertTrue(worlds.size() <= 1, "a batch of one world's channels: " + worlds);
        }
        assertEquals(Map.of(0, expected, 1, expected, 2, expected, 3, expected), total, "every byte written, once");
        assertArrayEquals(new byte[0], l.pendingBytes(one));
    }
}
