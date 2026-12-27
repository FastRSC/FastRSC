package fastrsc.server.net;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertInstanceOf;
import static org.junit.jupiter.api.Assertions.assertNotNull;
import static org.junit.jupiter.api.Assertions.assertTrue;

import java.io.ByteArrayInputStream;
import java.io.ByteArrayOutputStream;
import java.io.IOException;
import java.nio.charset.StandardCharsets;
import java.util.ArrayList;
import java.util.List;
import java.util.concurrent.BlockingQueue;
import java.util.concurrent.LinkedBlockingQueue;
import java.util.concurrent.TimeUnit;
import java.util.concurrent.atomic.AtomicInteger;
import java.util.function.Consumer;
import org.junit.jupiter.api.AfterEach;
import org.junit.jupiter.api.Test;

/**
 * A hosted-family OPEN on a full world is held, not refused (docs/self-hosted-bots.md §3.3): its OPEN unanswered, it waits
 * in its world's queue, and each tick's end opens again as many as slots free, at most so many a tick, round their users
 * in turn, each user's in the order they came, each try a new connection of the world. A link closing or a CLOSE lets a
 * held one go; a world going down answers each. The twin of rust/bot-transport/tests/held_opens.rs.
 * A deliberate deviation (design §2, D-hosted-family).
 */
class HeldOpensTest {

    private static final int FULL = 14;
    private static final String[] SESSIONS = {"Abcdefghij0123456789", "Zyxwvutsrq9876543210"};

    private BotTransport transport;
    private BotTransport.World world;
    private final BlockingQueue<NetEvent> events = new LinkedBlockingQueue<>();
    private final List<Pipe> pipes = new ArrayList<>();
    private volatile long free;
    private volatile int tick;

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

    /** Two users' links on one world, each signed in by a session of its own. */
    private void start() throws Exception {
        BotSettings s = new BotSettings(true, 0, 256, 32, 600, 10, 1000, 4, 2, 4, 50, 15, 64, List.of(), true, 1, 20, false, 1000);
        transport = new BotTransport(s, "test");
        AtomicInteger ordinals = new AtomicInteger();
        world = transport.attach(new TestHooks(line -> {}) {
            public int world() {
                return 1;
            }

            public byte[] configFrame() {
                return new byte[0];
            }

            public void reattach(Connection c, Consumer<Boolean> done) {
                done.accept(false);
            }

            public int tick() {
                return tick;
            }

            public long freeSlots() {
                return free;
            }
        }, events::add, ordinals::getAndIncrement);
        for (String session : SESSIONS) {
            Pipe pipe = new Pipe();
            BotLink l = new BotLink(transport, pipe, "127.0.0.1", true, false);
            l.start();
            BotWire.Out o = new BotWire.Out(64).raw(BotWire.PREAMBLE, 0, 5);
            o.frame(BotWire.control(BotWire.HELLO), new BotWire.Out(48).str("test/1").str(session).uv(0));
            pipe.toRead.add(java.util.Arrays.copyOf(o.array(), o.size()));
            assertEquals(BotWire.WELCOME, frames(pipe.writes.poll(10, TimeUnit.SECONDS)).getFirst().type());
            pipes.add(pipe);
        }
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

    private static byte[] control(int kind, BotWire.Out body) {
        BotWire.Out o = new BotWire.Out(64);
        o.frame(BotWire.control(kind), body);
        return java.util.Arrays.copyOf(o.array(), o.size());
    }

    private static byte[] open(int channel, String name) {
        return control(BotWire.OPEN, new BotWire.Out(64).uv(channel).uv(1).uv(HostedFamily.VERSION).str(name).i64(0)
                .bytes(new byte[] {0, (byte) 0xFF}));
    }

    private NetEvent next() throws InterruptedException {
        NetEvent e = events.poll(10, TimeUnit.SECONDS);
        assertNotNull(e, "an event in time");
        return e;
    }

    /** The world's next login: its connection and the name it logs in. */
    private Connection login(StringBuilder name) throws InterruptedException {
        Connection c = assertInstanceOf(NetEvent.Accepted.class, next()).connection();
        byte[] p = assertInstanceOf(NetEvent.Read.class, next()).frame().payload();
        int end = 5;
        while (p[end] != '\n') {
            end++;
        }
        name.append(new String(p, 5, end - 5, StandardCharsets.ISO_8859_1));
        return c;
    }

    private String login(int answer) throws InterruptedException {
        StringBuilder name = new StringBuilder();
        login(name).write(new byte[] {(byte) answer});
        return name.toString();
    }

    /** Link {@code link} opens {@code name} as channel {@code channel}, which the world answers full and closes. */
    private int held(int link, int channel, String name) throws InterruptedException {
        pipes.get(link).toRead.add(open(channel, name));
        StringBuilder got = new StringBuilder();
        Connection c = login(got);
        assertEquals(name, got.toString());
        c.write(new byte[] {FULL});
        c.close();
        assertInstanceOf(NetEvent.Closed.class, next());
        return c.ordinal();
    }

    private void tick(long slots) {
        free = slots;
        tick++;
        world.tickStarted();
        world.flushPoint();
    }

    /** The OPENED frames link {@code link} has written: each channel's id and status. */
    private List<List<Integer>> opened(int link) throws Exception {
        List<List<Integer>> out = new ArrayList<>();
        for (byte[] w; (w = pipes.get(link).writes.poll(50, TimeUnit.MILLISECONDS)) != null;) {
            for (BotWire.Frame f : frames(w)) {
                if (!f.data() && f.type() == BotWire.OPENED) {
                    BotWire.In p = new BotWire.In(f.payload());
                    out.add(List.of((int) p.uv(), p.u8(), p.u8()));
                }
            }
        }
        return out;
    }

    private void noLogin() throws InterruptedException {
        NetEvent e = events.poll(100, TimeUnit.MILLISECONDS);
        assertFalse(e instanceof NetEvent.Accepted, "no login");
    }

    @Test
    void a_full_worlds_held_opens_get_its_slots_round_their_users_each_users_in_the_order_they_came() throws Exception {
        start();
        List<Integer> first = List.of(held(0, 0, "a1"), held(0, 1, "a2"), held(0, 2, "a3"), held(1, 0, "b1"), held(1, 1, "b2"));
        assertEquals(5, world.held());
        assertTrue(opened(0).isEmpty() && opened(1).isEmpty(), "no OPEN answered while held");
        tick(0);
        noLogin();
        List<String> order = new ArrayList<>();
        List<Integer> ordinals = new ArrayList<>();
        for (int i = 0; i < 5; i++) {
            tick(1);
            StringBuilder name = new StringBuilder();
            Connection c = login(name);
            ordinals.add(c.ordinal());
            c.write(new byte[] {0x40});
            order.add(name.toString());
        }
        assertEquals(List.of("a1", "b1", "a2", "b2", "a3"), order, "round the users, the one with more no more often");
        assertTrue(ordinals.stream().noneMatch(first::contains), "each try a new connection: " + first + " then " + ordinals);
        assertEquals(0, world.held());
        assertEquals(List.of(0, 1, 2), opened(0).stream().map(o -> o.get(0)).toList(), "each held OPEN answered once in");
    }

    @Test
    void a_held_open_is_told_held_and_leaves_the_links_opens_in_flight() throws Exception {
        start();
        held(0, 3, "a1");
        tick(0);
        List<Integer> told = new ArrayList<>();
        for (byte[] w; (w = pipes.get(0).writes.poll(200, TimeUnit.MILLISECONDS)) != null;) {
            for (BotWire.Frame f : frames(w)) {
                assertFalse(!f.data() && f.type() == BotWire.OPENED, "no OPENED while held");
                if (!f.data() && f.type() == BotWire.HELD) {
                    told.add((int) new BotWire.In(f.payload()).uv());
                }
            }
        }
        assertEquals(List.of(3), told, "HELD of its channel, once");
        assertEquals(1, world.held());
    }

    @Test
    void a_held_open_refused_full_again_keeps_its_place_and_no_user_waits_for_ever() throws Exception {
        start();
        for (int n = 0; n < 20; n++) {
            held(0, n, "a" + n);
        }
        held(1, 0, "b1");
        tick(1);
        StringBuilder name = new StringBuilder();
        Connection c = login(name);
        assertEquals("a0", name.toString());
        c.write(new byte[] {FULL});
        c.close();
        assertInstanceOf(NetEvent.Closed.class, next());
        assertEquals(21, world.held());
        tick(1);
        assertEquals("b1", login(0x40), "the other user's turn, behind twenty of one user's");
        tick(1);
        assertEquals("a0", login(0x40), "then its own again, first of its user's");
    }

    @Test
    void slots_open_at_most_so_many_held_opens_a_tick() throws Exception {
        start();
        for (int n = 0; n < SlotWaits.WAKES_A_TICK + 3; n++) {
            held(0, n, "a" + n);
        }
        tick(1000);
        for (int i = 0; i < SlotWaits.WAKES_A_TICK; i++) {
            login(0x40);
        }
        noLogin();
        tick(1000);
        for (int i = 0; i < 3; i++) {
            login(0x40);
        }
    }

    @Test
    void a_held_open_goes_with_its_link_or_its_close() throws Exception {
        start();
        held(0, 0, "a1");
        held(1, 0, "b1");
        held(1, 1, "b2");
        pipes.get(0).toRead.add(new byte[0]);
        long deadline = System.nanoTime() + TimeUnit.SECONDS.toNanos(10);
        while (world.held() != 2 && System.nanoTime() < deadline) {
            Thread.sleep(5);
        }
        assertEquals(2, world.held(), "its link's held OPEN let go");
        pipes.get(1).toRead.add(control(BotWire.CLOSE, new BotWire.Out(8).uv(0)));
        while (world.held() != 1 && System.nanoTime() < deadline) {
            Thread.sleep(5);
        }
        assertEquals(1, world.held(), "a CLOSE lets it go");
        tick(10);
        assertEquals("b2", login(0x40), "only the one still held is opened again");
        noLogin();
        assertFalse(world.waits.waits(1), "out of the queue");
    }

    @Test
    void a_world_going_down_answers_its_held_opens() throws Exception {
        start();
        held(0, 0, "a1");
        world.close();
        assertEquals(List.of(List.of(0, BotWire.NO_WORLD, BotTransport.code(HostedFamily.VERSION, 24))), opened(0));
        assertEquals(0, world.held());
    }
}
