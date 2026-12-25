package fastrsc.server.net;

import static org.junit.jupiter.api.Assertions.assertArrayEquals;
import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertNotNull;
import static org.junit.jupiter.api.Assertions.assertTrue;

import com.sun.management.HotSpotDiagnosticMXBean;
import java.io.IOException;
import java.io.InputStream;
import java.lang.management.ManagementFactory;
import java.net.Socket;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.concurrent.CountDownLatch;
import java.util.concurrent.TimeUnit;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

/** {@code SocketTransport}: a connection's writer ends with it, however it ends; what each reads and writes, and when. */
class SocketTransportTest {

    @TempDir
    Path dir;

    private int dumps;

    /** Writer threads still parked or writing, from a dump that lists virtual threads too. */
    private long writers() throws IOException {
        Path f = dir.resolve("threads-" + dumps++ + ".txt");
        ManagementFactory.getPlatformMXBean(HotSpotDiagnosticMXBean.class)
                .dumpThreads(f.toString(), HotSpotDiagnosticMXBean.ThreadDumpFormat.TEXT_PLAIN);
        return Files.readAllLines(f).stream()
                .filter(l -> l.contains("SocketTransport$SocketConnection.writeLoop"))
                .count();
    }

    /** The stacks of every thread, virtual ones too, one string a thread. */
    private java.util.List<String> stacks() throws IOException {
        Path f = dir.resolve("threads-" + dumps++ + ".txt");
        ManagementFactory.getPlatformMXBean(HotSpotDiagnosticMXBean.class)
                .dumpThreads(f.toString(), HotSpotDiagnosticMXBean.ThreadDumpFormat.TEXT_PLAIN);
        return java.util.Arrays.asList(Files.readString(f).split("\n\\s*\n"));
    }

    /** Whether some thread's stack holds every one of {@code frames}. */
    private boolean atStack(String... frames) throws IOException {
        for (String s : stacks()) {
            if (java.util.Arrays.stream(frames).allMatch(s::contains)) {
                return true;
            }
        }
        return false;
    }

    /**
     * Whether {@code c}'s WebSocket writer is held in a frame: its own thread parked in the socket's write, the kernel
     * taking no more, and still there a while later. A writer only passing through a frame is in {@code sendFrame} too,
     * and a thread dump names every transport's writers by their ordinals, which each transport counts from its own start.
     */
    private static boolean writerHeld(Connection c) throws InterruptedException {
        Thread writer = SocketTransport.writer(c);
        if (!parkedInWrite(writer)) {
            return false;
        }
        Thread.sleep(100);
        return parkedInWrite(writer);
    }

    private static boolean parkedInWrite(Thread t) {
        String stack = java.util.Arrays.toString(t.getStackTrace());
        return stack.contains("NioSocketImpl.park") && stack.contains("WebSocketLink.sendFrame");
    }

    /** Waits until some thread's stack holds every one of {@code frames}. */
    private void awaitStack(String... frames) throws IOException, InterruptedException {
        long deadline = System.nanoTime() + TimeUnit.SECONDS.toNanos(5);
        while (!atStack(frames)) {
            assertTrue(System.nanoTime() < deadline, "no thread at " + java.util.Arrays.toString(frames));
            Thread.sleep(5);
        }
    }

    /** No writer thread left, and no connection the transport still holds open: a shard's has ended too. */
    private void awaitNoWriters(SocketTransport t) throws IOException, InterruptedException {
        long deadline = System.nanoTime() + TimeUnit.SECONDS.toNanos(5);
        while ((writers() > 0 || t.openByWire()[0] + t.openByWire()[1] > 0) && System.nanoTime() < deadline) {
            Thread.sleep(10);
        }
        assertEquals(0, writers());
        assertArrayEquals(new int[] {0, 0}, t.openByWire());
    }

    /**
     * No connection the transport still holds open. A connection is taken off the open list just after its Closed event
     * goes out, so a read right after that event may still count it.
     */
    private static void awaitNoneOpen(SocketTransport t) throws InterruptedException {
        long deadline = System.nanoTime() + TimeUnit.SECONDS.toNanos(5);
        while (t.openByWire()[0] + t.openByWire()[1] > 0 && System.nanoTime() < deadline) {
            Thread.sleep(5);
        }
        assertArrayEquals(new int[] {0, 0}, t.openByWire());
    }

    /**
     * Under held wakes, as the update phase hands a tick's bytes over: eighty peers, more than {@code WAKE_EVERY} on each
     * shard, are each handed two writes and the last of them a close after its writes; once the hold ends every peer reads
     * its bytes in order, then the end of the stream.
     */
    @Test
    void held_wakes_deliver_every_connection_its_bytes_in_order() throws Exception {
        SocketTransport t = new SocketTransport(true, line -> {});
        t.start(0, e -> {});
        int peers = 80;
        java.util.List<Socket> sockets = new java.util.ArrayList<>();
        java.util.List<Connection> conns = new java.util.ArrayList<>();
        try {
            for (int i = 0; i < peers; i++) {
                Socket s = new Socket("127.0.0.1", t.port());
                s.setSoTimeout(5000);
                sockets.add(s);
                conns.add(t.awaitAccepted(s.getPort(), s.getLocalPort(), 5000));
            }
            int[] perShard = new int[4];
            for (Connection c : conns) {
                perShard[SocketTransport.shardOf(c)]++;
            }
            for (int i = 0; i < perShard.length; i++) {
                assertTrue(perShard[i] == 0 || perShard[i] > SocketTransport.WAKE_EVERY, "shard " + i + " has " + perShard[i]);
            }
            SocketTransport.holdWakes();
            try {
                for (int i = 0; i < peers; i++) {
                    conns.get(i).write(new byte[] {(byte) i, 1});
                    conns.get(i).write(new byte[] {(byte) i, 2, 3});
                }
                conns.get(peers - 1).closeAfterWrites();
            } finally {
                SocketTransport.wakeHeld();
            }
            for (int i = 0; i < peers; i++) {
                byte[] got = sockets.get(i).getInputStream().readNBytes(5);
                assertArrayEquals(new byte[] {(byte) i, 1, (byte) i, 2, 3}, got, "peer " + i);
            }
            assertEquals(-1, sockets.get(peers - 1).getInputStream().read(), "the close after its writes");
        } finally {
            for (Socket s : sockets) {
                s.close();
            }
            t.close();
        }
    }

    /**
     * Under held wakes, fewer connections handed to each idle shard than wake it: the end of the hold is the only wake, and
     * every peer reads its bytes once it comes.
     */
    @Test
    void the_end_of_a_hold_wakes_the_shards_it_owes() throws Exception {
        SocketTransport t = new SocketTransport(true, line -> {});
        t.start(0, e -> {});
        int peers = 8;
        java.util.List<Socket> sockets = new java.util.ArrayList<>();
        java.util.List<Connection> conns = new java.util.ArrayList<>();
        try {
            for (int i = 0; i < peers; i++) {
                Socket s = new Socket("127.0.0.1", t.port());
                s.setSoTimeout(5000);
                sockets.add(s);
                conns.add(t.awaitAccepted(s.getPort(), s.getLocalPort(), 5000));
            }
            // The shards back in their selects, nothing left to read.
            Thread.sleep(200);
            SocketTransport.holdWakes();
            try {
                for (int i = 0; i < peers; i++) {
                    conns.get(i).write(new byte[] {(byte) i, 7});
                }
            } finally {
                SocketTransport.wakeHeld();
            }
            for (int i = 0; i < peers; i++) {
                assertArrayEquals(new byte[] {(byte) i, 7}, sockets.get(i).getInputStream().readNBytes(2), "peer " + i);
            }
        } finally {
            for (Socket s : sockets) {
                s.close();
            }
            t.close();
        }
    }

    @Test
    void the_peer_closing_ends_the_writer() throws Exception {
        CountDownLatch closed = new CountDownLatch(1);
        SocketTransport t = new SocketTransport(true, line -> {});
        t.start(0, e -> {
            if (e instanceof NetEvent.Closed) {
                closed.countDown();
            }
        });
        try {
            Socket s = new Socket("127.0.0.1", t.port());
            assertNotNull(t.awaitAccepted(s.getPort(), s.getLocalPort(), 5000));
            s.close();
            closed.await(5, TimeUnit.SECONDS);
            awaitNoWriters(t);
        } finally {
            t.close();
        }
    }

    /**
     * A WebSocket peer that has not finished its upgrade, TLS handshake and head both, by the preamble's deadline is
     * closed, the world seeing it accepted and closed, a deliberate deviation (design §2, D-ws-upgrade-deadline).
     */
    @Test
    void an_upgrade_not_done_in_time_closes_the_connection() throws Exception {
        CountDownLatch closed = new CountDownLatch(1);
        SocketTransport t = new SocketTransport(true, line -> {});
        t.preambleMs(300);
        t.start(0, e -> {
            if (e instanceof NetEvent.Closed) {
                closed.countDown();
            }
        });
        int port = t.listen(0, new WebSocketWire(NetFixtures::tls));
        try (Socket s = new Socket("127.0.0.1", port)) {
            s.getOutputStream().write("GET / HTTP/1.1\r\nHost: x\r\n".getBytes(java.nio.charset.StandardCharsets.US_ASCII));
            assertNotNull(t.awaitAccepted(s.getPort(), s.getLocalPort(), 5000));
            assertTrue(closed.await(5, TimeUnit.SECONDS), "closed at the deadline");
            s.setSoTimeout(5000);
            assertEquals(-1, s.getInputStream().read(), "the socket closed");
        } finally {
            t.close();
        }
    }

    /**
     * Past the most connections held at once, one is closed as it is accepted, the world never told of it; one that
     * ended gives its place back. A deliberate deviation (design §2, D-connection-cap).
     */
    @Test
    void past_the_most_connections_held_one_is_closed_as_it_is_accepted() throws Exception {
        java.util.concurrent.atomic.AtomicInteger accepted = new java.util.concurrent.atomic.AtomicInteger();
        SocketTransport t = new SocketTransport(true, line -> {});
        t.mostConnections(2);
        t.start(0, e -> {
            if (e instanceof NetEvent.Accepted) {
                accepted.incrementAndGet();
            }
        });
        Socket a = new Socket("127.0.0.1", t.port());
        try (Socket b = new Socket("127.0.0.1", t.port())) {
            assertNotNull(t.awaitAccepted(a.getPort(), a.getLocalPort(), 5000));
            assertNotNull(t.awaitAccepted(b.getPort(), b.getLocalPort(), 5000));
            try (Socket c = new Socket("127.0.0.1", t.port())) {
                c.setSoTimeout(5000);
                assertEquals(-1, c.getInputStream().read(), "the third closed as it is accepted");
            }
            assertEquals(2, accepted.get(), "the world told of the first two alone");
            a.close();
            long deadline = System.nanoTime() + TimeUnit.SECONDS.toNanos(5);
            while (t.openByWire()[0] > 1 && System.nanoTime() < deadline) {
                Thread.sleep(5);
            }
            try (Socket d = new Socket("127.0.0.1", t.port())) {
                assertNotNull(t.awaitAccepted(d.getPort(), d.getLocalPort(), 5000), "the first's place taken again");
            }
        } finally {
            a.close();
            t.close();
        }
    }

    /**
     * A connection that sends no packet that may be a login's within the deadline of its accept is closed, the world
     * seeing it closed; one that sent a login's in time stays. A deliberate deviation (design §2, D-login-deadline).
     */
    @Test
    void a_connection_with_no_login_packet_in_time_is_closed() throws Exception {
        SocketTransport t = new SocketTransport(true, line -> {});
        t.loginMs(300);
        t.start(0, e -> {});
        try (Socket idle = new Socket("127.0.0.1", t.port()); Socket login = new Socket("127.0.0.1", t.port())) {
            Connection i = t.awaitAccepted(idle.getPort(), idle.getLocalPort(), 5000);
            Connection l = t.awaitAccepted(login.getPort(), login.getLocalPort(), 5000);
            idle.getOutputStream().write(OPENING);
            login.getOutputStream().write(concat(OPENING, frame(0, new byte[20])));
            idle.setSoTimeout(5000);
            assertEquals(-1, idle.getInputStream().read(), "closed at the deadline");
            long deadline = System.nanoTime() + TimeUnit.SECONDS.toNanos(5);
            while (!i.closed() && System.nanoTime() < deadline) {
                Thread.sleep(5);
            }
            assertTrue(i.closed(), "the world sees it closed");
            Thread.sleep(600);
            assertFalse(l.closed(), "the connection that sent a login's packet stays");
        } finally {
            t.close();
        }
    }

    @Test
    void closing_the_transport_ends_every_writer() throws Exception {
        SocketTransport t = new SocketTransport(true, line -> {});
        t.start(0, e -> {});
        try (Socket a = new Socket("127.0.0.1", t.port());
                Socket b = new Socket("127.0.0.1", t.port())) {
            assertNotNull(t.awaitAccepted(a.getPort(), a.getLocalPort(), 5000));
            assertNotNull(t.awaitAccepted(b.getPort(), b.getLocalPort(), 5000));
            t.close();
            awaitNoWriters(t);
        }
    }

    @Test
    void a_close_after_writes_sends_what_was_queued_first() throws Exception {
        SocketTransport t = new SocketTransport(true, line -> {});
        t.start(0, e -> {});
        try (Socket s = new Socket("127.0.0.1", t.port())) {
            Connection c = t.awaitAccepted(s.getPort(), s.getLocalPort(), 5000);
            c.write(new byte[] {1, 2});
            c.write(new byte[] {3});
            c.closeAfterWrites();
            s.setSoTimeout(5000);
            InputStream in = s.getInputStream();
            assertArrayEquals(new byte[] {1, 2, 3}, in.readAllBytes());
            awaitNoWriters(t);
        } finally {
            t.close();
        }
    }

    /**
     * A port's opener reads before the host is told of a connection: one it answers itself and refuses never reaches the
     * host; one it opens does, its note on the connection and the bytes the opener read decoded before the rest.
     */
    @Test
    void an_opener_reads_first_and_a_connection_it_refuses_never_reaches_the_host() throws Exception {
        java.util.concurrent.BlockingQueue<NetEvent> events = new java.util.concurrent.LinkedBlockingQueue<>();
        SocketTransport t = new SocketTransport(false, line -> {});
        t.start(0, events::add, s -> {
            int b = s.getInputStream().read();
            if (b == 'X') {
                s.getOutputStream().write('N');
                return null;
            }
            return new SocketTransport.Opened(new byte[] {(byte) b}, "opened");
        });
        try {
            try (Socket s = new Socket("127.0.0.1", t.port())) {
                s.setSoTimeout(5000);
                s.getOutputStream().write('X');
                assertEquals('N', s.getInputStream().read(), "the opener's answer");
                assertEquals(-1, s.getInputStream().read(), "then the close");
            }
            try (Socket s = new Socket("127.0.0.1", t.port())) {
                s.getOutputStream().write(new byte[] {0, 1});
                s.getOutputStream().flush();
                Thread.sleep(100);
                s.getOutputStream().write(19);
                NetEvent.Accepted a = (NetEvent.Accepted) events.poll(5, TimeUnit.SECONDS);
                assertNotNull(a, "the refused connection told nothing; this one is told");
                assertEquals("opened", a.connection().opened());
                NetEvent.Read r = (NetEvent.Read) events.poll(5, TimeUnit.SECONDS);
                assertNotNull(r);
                assertEquals(19, r.frame().opcode(), "the configs request, its first byte the opener's");
            }
        } finally {
            t.close();
        }
    }

    /** A peer that never reads: once more than MAX_QUEUED waits past what the sockets' buffers took, the connection goes. */
    @Test
    void a_peer_that_never_reads_is_dropped_past_the_queue_bound() throws Exception {
        CountDownLatch closed = new CountDownLatch(1);
        java.util.List<String> lines = new java.util.concurrent.CopyOnWriteArrayList<>();
        SocketTransport t = new SocketTransport(true, lines::add);
        t.start(0, e -> {
            if (e instanceof NetEvent.Closed) {
                closed.countDown();
            }
        });
        try (Socket s = new Socket("127.0.0.1", t.port())) {
            s.setReceiveBufferSize(4096);
            Connection c = t.awaitAccepted(s.getPort(), s.getLocalPort(), 5000);
            c.named("Slowreader");
            byte[] tick = new byte[64 * 1024];
            long deadline = System.nanoTime() + TimeUnit.SECONDS.toNanos(20);
            while (!c.closing() && System.nanoTime() < deadline) {
                c.write(tick);
                Thread.sleep(1);
            }
            assertEquals(true, c.closing(), "dropped once the writes back up");
            assertEquals(true, closed.await(5, TimeUnit.SECONDS));
            // The drop says why, whose and how much, once.
            java.util.List<String> said = lines.stream().filter(l -> l.contains("bytes queued, past")).toList();
            assertEquals(1, said.size(), lines.toString());
            assertTrue(said.getFirst().contains("(Slowreader)"), said.getFirst());
            awaitNoWriters(t);
        } finally {
            t.close();
        }
    }

    /** The same with each tick's buffer lent, as the server's flush hands it: lent bytes count toward the bound too. */
    @Test
    void a_peer_that_never_reads_is_dropped_past_the_queue_bound_when_lent() throws Exception {
        CountDownLatch closed = new CountDownLatch(1);
        SocketTransport t = new SocketTransport(true, line -> {});
        t.start(0, e -> {
            if (e instanceof NetEvent.Closed) {
                closed.countDown();
            }
        });
        try (Socket s = new Socket("127.0.0.1", t.port())) {
            s.setReceiveBufferSize(4096);
            Connection c = t.awaitAccepted(s.getPort(), s.getLocalPort(), 5000);
            long deadline = System.nanoTime() + TimeUnit.SECONDS.toNanos(20);
            while (!c.closing() && System.nanoTime() < deadline) {
                c.write(new byte[64 * 1024], 60 * 1024, b -> {});
                Thread.sleep(1);
            }
            assertEquals(true, c.closing(), "dropped once the lent writes back up");
            assertEquals(true, closed.await(5, TimeUnit.SECONDS));
            awaitNoWriters(t);
        } finally {
            t.close();
        }
    }

    /**
     * A test host's connection is the client port together with the port it reached: a client port the system hands out
     * again, to a connection to the transport's other port, names the new connection there, never the one before it.
     */
    @Test
    void a_client_port_handed_out_again_to_the_other_port_is_the_new_connection() throws Exception {
        SocketTransport t = new SocketTransport(true, line -> {});
        t.start(0, e -> {});
        int blocking = t.listen(0, BLOCKING_TCP);
        try {
            Connection first;
            int local;
            try (Socket s = new Socket()) {
                s.setReuseAddress(true);
                s.bind(new java.net.InetSocketAddress("127.0.0.1", 0));
                s.connect(new java.net.InetSocketAddress("127.0.0.1", t.port()));
                local = s.getLocalPort();
                first = t.awaitAccepted(t.port(), local, 5000);
                assertNotNull(first);
            }
            try (Socket s = new Socket()) {
                s.setReuseAddress(true);
                s.bind(new java.net.InetSocketAddress("127.0.0.1", local));
                assertEquals(null, t.awaitAccepted(blocking, local, 200), "nothing accepted from that port on the other yet");
                s.connect(new java.net.InetSocketAddress("127.0.0.1", blocking));
                Connection second = t.awaitAccepted(blocking, local, 5000);
                assertNotNull(second);
                assertTrue(second != first, "the new connection");
                assertTrue(t.connectionFrom(t.port(), local) == first, "the one before, at its own port");
            }
        } finally {
            t.close();
        }
    }

    /**
     * A connection the host is done with is forgotten once it has ended, so a later one from its client port to the same
     * port is waited for, never taken for it; one still open is not forgotten.
     */
    @Test
    void a_connection_forgotten_once_ended_is_not_found_again() throws Exception {
        SocketTransport t = new SocketTransport(true, line -> {});
        t.start(0, e -> {});
        try {
            try (Socket open = new Socket("127.0.0.1", t.port())) {
                Connection c = t.awaitAccepted(open.getPort(), open.getLocalPort(), 5000);
                t.forget(open.getPort(), open.getLocalPort());
                assertTrue(t.connectionFrom(open.getPort(), open.getLocalPort()) == c, "an open connection kept");
            }
            Connection ended;
            int local;
            try (Socket s = new Socket("127.0.0.1", t.port())) {
                local = s.getLocalPort();
                ended = t.awaitAccepted(t.port(), local, 5000);
            }
            long deadline = System.nanoTime() + TimeUnit.SECONDS.toNanos(5);
            while (!ended.closed() && System.nanoTime() < deadline) {
                Thread.sleep(5);
            }
            assertTrue(ended.closed(), "ended");
            t.forget(t.port(), local);
            assertEquals(null, t.connectionFrom(t.port(), local));
            assertEquals(null, t.awaitAccepted(t.port(), local, 200), "a later connection from the port waited for");
        } finally {
            t.close();
        }
    }

    /**
     * A connection whose peer has gone keeps nothing it is handed after, plain or lent, each lent buffer given back at once,
     * as Player.write drops a packet once the channel is closed (Player.java:694-699): a player still in the world after
     * its connection is lost is written to every tick until it leaves.
     */
    @Test
    void a_connection_that_has_ended_keeps_nothing_it_is_handed() throws Exception {
        java.util.Set<Connection> ended = java.util.concurrent.ConcurrentHashMap.newKeySet();
        SocketTransport t = new SocketTransport(true, line -> {});
        t.start(0, e -> {
            if (e instanceof NetEvent.Closed cl) {
                ended.add(cl.connection());
            }
        });
        int blocking = t.listen(0, BLOCKING_TCP);
        try {
            for (int port : new int[] {t.port(), blocking}) {
                Connection c;
                try (Socket s = new Socket("127.0.0.1", port)) {
                    c = t.awaitAccepted(s.getPort(), s.getLocalPort(), 5000);
                }
                long deadline = System.nanoTime() + TimeUnit.SECONDS.toNanos(5);
                while (!(ended.contains(c) && c.closing()) && System.nanoTime() < deadline) {
                    Thread.sleep(5);
                }
                assertTrue(ended.contains(c) && c.closing(), "ended");
                java.util.concurrent.atomic.AtomicInteger givenBack = new java.util.concurrent.atomic.AtomicInteger();
                int ticks = 100;
                for (int i = 0; i < ticks; i++) {
                    c.write(new byte[16 * 1024]);
                    c.write(new byte[16 * 1024], 12 * 1024, b -> givenBack.incrementAndGet());
                }
                assertEquals(ticks, givenBack.get(), "every lent buffer given back at once, port " + port);
                assertEquals(0, SocketTransport.kept(c), "nothing kept, port " + port);
                assertEquals(ticks * 28L * 1024, c.bytesWritten(), "still counted as handed over, port " + port);
            }
        } finally {
            t.close();
        }
    }

    /**
     * A WebSocket peer that falls behind and catches up: the backlog goes as one frame, and the writer's buffer that held
     * it is let go once it has gone, so a connection that once backed up keeps no more than a tick's worth for good.
     */
    @Test
    void a_websocket_writer_lets_a_backlogs_buffer_go_once_it_has_gone() throws Exception {
        SocketTransport t = new SocketTransport(true, line -> {});
        t.start(0, e -> {});
        int port = t.listen(0, new WebSocketWire(NetFixtures::tls));
        try (WebSocketClient ws = new WebSocketClient(port, false)) {
            assertEquals(101, ws.upgrade(WebSocketClient.key(), null));
            Connection c = t.awaitAccepted(ws.socket.getPort(), ws.socket.getLocalPort(), 5000);
            byte[] tick = new byte[64 * 1024];
            // Past what the kernel takes on loopback, until the writer is held in a frame the peer has not read.
            boolean held = false;
            for (int i = 0; i < 160 && !(held = writerHeld(c)); i++) {
                c.write(tick);
                Thread.sleep(5);
            }
            assertTrue(held, "the writer held in a frame");
            // A backlog behind it, which the writer gathers into one frame once the peer reads.
            for (int i = 0; i < 16; i++) {
                c.write(tick);
            }
            assertTrue(!c.closing(), "under the bound");
            long read = 0;
            int largest = 0;
            while (read < c.bytesWritten()) {
                WebSocketClient.Frame f = ws.read();
                assertNotNull(f, "the stream ended at " + read + " of " + c.bytesWritten());
                read += f.payload().length;
                largest = Math.max(largest, f.payload().length);
            }
            assertTrue(largest >= 16 * tick.length, "the backlog went as one frame: " + largest);
            long deadline = System.nanoTime() + TimeUnit.SECONDS.toNanos(5);
            while (SocketTransport.heldCapacity(c) > WebSocketWire.HELD_KEPT && System.nanoTime() < deadline) {
                Thread.sleep(5);
            }
            assertTrue(SocketTransport.heldCapacity(c) <= WebSocketWire.HELD_KEPT,
                    "the backlog's buffer let go: " + SocketTransport.heldCapacity(c));
        } finally {
            t.close();
        }
    }

    /**
     * A peer that reads only once a backlog has built: what the kernel would not take waits in order behind the frame the
     * writer has in hand, so every byte arrives whole and in the order handed over, plain and lent alike, each lent
     * buffer given back once written, and the close after it: a logout's confirm reaches a client that was behind,
     * a deliberate deviation (design §2, U7).
     */
    @Test
    void a_peer_that_reads_late_gets_every_byte_in_the_order_handed_over() throws Exception {
        SocketTransport t = new SocketTransport(true, line -> {});
        t.start(0, e -> {});
        try (Socket s = new Socket("127.0.0.1", t.port())) {
            Connection c = t.awaitAccepted(s.getPort(), s.getLocalPort(), 5000);
            java.io.ByteArrayOutputStream expected = new java.io.ByteArrayOutputStream();
            java.util.concurrent.atomic.AtomicInteger givenBack = new java.util.concurrent.atomic.AtomicInteger();
            int lent = 0;
            int i = 0;
            boolean backlog = false;
            // Lent frames until some wait behind one the kernel would not take whole, once both sockets' buffers are full;
            // then a mix of both kinds.
            for (int extra = -1; extra != 0 && expected.size() < (12 << 20); i++) {
                int n = 1 + (i * 7919) % 6_000;
                byte[] b = new byte[n + 16];
                for (int k = 0; k < n; k++) {
                    b[k] = (byte) (i * 31 + k);
                }
                expected.write(b, 0, n);
                if (extra < 0 || i % 2 == 1) {
                    lent++;
                    c.write(b, n, x -> givenBack.incrementAndGet());
                } else {
                    c.write(java.util.Arrays.copyOf(b, n));
                }
                if (extra < 0 && lent - givenBack.get() > 8) {
                    Thread.sleep(50);
                    if (lent - givenBack.get() > 8) {
                        backlog = true;
                        extra = 100;
                    }
                } else if (extra > 0) {
                    extra--;
                }
            }
            assertTrue(backlog, "frames waited behind one the kernel would not take");
            assertEquals(false, c.closing(), "under the bound");
            c.closeAfterWrites();
            s.setSoTimeout(30_000);
            assertArrayEquals(expected.toByteArray(), s.getInputStream().readAllBytes());
            assertEquals(lent, givenBack.get(), "every lent buffer given back once written");
        } finally {
            t.close();
        }
    }

    /**
     * A peer that stops reading among others that read, on connections dealt out to the shards in turn so that at least
     * one reader shares its shard: the callers' writes never wait, every reader gets every byte meanwhile, and the stalled
     * peer goes at the handover that takes what waits past the frame in hand beyond MAX_QUEUED, as SocketConnection drops
     * it (U7).
     */
    @Test
    void a_stalled_peer_holds_up_neither_the_others_nor_the_caller_and_goes_at_the_bound() throws Exception {
        CountDownLatch closed = new CountDownLatch(1);
        SocketTransport t = new SocketTransport(true, line -> {});
        java.util.Set<Connection> ended = java.util.concurrent.ConcurrentHashMap.newKeySet();
        t.start(0, e -> {
            if (e instanceof NetEvent.Closed cl) {
                ended.add(cl.connection());
                closed.countDown();
            }
        });
        java.util.List<Socket> sockets = new java.util.ArrayList<>();
        try {
            Socket stalled = new Socket("127.0.0.1", t.port());
            stalled.setReceiveBufferSize(4096);
            sockets.add(stalled);
            Connection stalledConn = t.awaitAccepted(stalled.getPort(), stalled.getLocalPort(), 5000);
            java.util.List<Connection> readers = new java.util.ArrayList<>();
            java.util.List<java.util.concurrent.atomic.AtomicLong> got = new java.util.ArrayList<>();
            for (int i = 0; i < 8; i++) {
                Socket s = new Socket("127.0.0.1", t.port());
                sockets.add(s);
                readers.add(t.awaitAccepted(s.getPort(), s.getLocalPort(), 5000));
                java.util.concurrent.atomic.AtomicLong n = new java.util.concurrent.atomic.AtomicLong();
                got.add(n);
                InputStream in = s.getInputStream();
                Thread.ofPlatform().daemon().start(() -> {
                    byte[] b = new byte[1 << 16];
                    try {
                        int r;
                        while ((r = in.read(b)) > 0) {
                            n.addAndGet(r);
                        }
                    } catch (IOException e) {
                        // closed at the end
                    }
                });
            }
            assertTrue(readers.stream().anyMatch(r -> SocketTransport.shardOf(r) == SocketTransport.shardOf(stalledConn)),
                    "a reader shares the stalled peer's shard");
            byte[] tick = new byte[16 * 1024];
            long slowest = 0;
            long handedAtDrop = -1;
            long deadline = System.nanoTime() + TimeUnit.SECONDS.toNanos(30);
            while (System.nanoTime() < deadline && handedAtDrop < 0) {
                long start = System.nanoTime();
                boolean before = stalledConn.closing();
                stalledConn.write(tick);
                if (!before && stalledConn.closing()) {
                    handedAtDrop = stalledConn.bytesWritten();
                }
                for (Connection r : readers) {
                    r.write(tick);
                }
                slowest = Math.max(slowest, System.nanoTime() - start);
                Thread.sleep(2);
            }
            assertTrue(handedAtDrop > SocketTransport.MAX_QUEUED, "dropped at a handover, past the bound: " + handedAtDrop);
            assertTrue(handedAtDrop <= SocketTransport.MAX_QUEUED + (16L << 20), "not long after it: " + handedAtDrop);
            assertTrue(slowest < TimeUnit.MILLISECONDS.toNanos(200), "the writes never waited: " + slowest / 1_000_000 + " ms");
            assertEquals(true, closed.await(5, TimeUnit.SECONDS));
            assertTrue(ended.contains(stalledConn) && ended.size() == 1, "only the stalled peer ended");
            long wait = System.nanoTime() + TimeUnit.SECONDS.toNanos(10);
            for (int i = 0; i < readers.size(); i++) {
                while (got.get(i).get() < readers.get(i).bytesWritten() && System.nanoTime() < wait) {
                    Thread.sleep(5);
                }
                assertEquals(readers.get(i).bytesWritten(), got.get(i).get(), "reader " + i + " got every byte");
            }
        } finally {
            t.close();
            for (Socket s : sockets) {
                s.close();
            }
        }
    }

    /** A wire that is plain TCP but reached through the blocking reader and writer, as the WebSocket port's connections are. */
    private static final Wire BLOCKING_TCP = new Wire() {
        @Override
        public Link open(Socket socket) throws IOException {
            return Wire.TCP.open(socket);
        }

        @Override
        public boolean webSocket() {
            return false;
        }
    };

    /** The process's limit on open files, read and set through libc ({@code RLIMIT_NOFILE}, 7 on Linux). */
    private static final class OpenFiles {
        private static final int RLIMIT_NOFILE = 7;
        private static final java.lang.foreign.Linker LINKER = java.lang.foreign.Linker.nativeLinker();
        private static final java.lang.invoke.MethodHandle GET = handle("getrlimit");
        private static final java.lang.invoke.MethodHandle SET = handle("setrlimit");

        @SuppressWarnings("restricted")
        private static java.lang.invoke.MethodHandle handle(String name) {
            return LINKER.downcallHandle(LINKER.defaultLookup().find(name).orElseThrow(), java.lang.foreign.FunctionDescriptor.of(
                    java.lang.foreign.ValueLayout.JAVA_INT, java.lang.foreign.ValueLayout.JAVA_INT, java.lang.foreign.ValueLayout.ADDRESS));
        }

        /** {soft, hard}. */
        static long[] get() throws Throwable {
            try (java.lang.foreign.Arena a = java.lang.foreign.Arena.ofConfined()) {
                java.lang.foreign.MemorySegment r = a.allocate(16);
                assertEquals(0, (int) GET.invokeExact(RLIMIT_NOFILE, r));
                return new long[] {r.get(java.lang.foreign.ValueLayout.JAVA_LONG, 0), r.get(java.lang.foreign.ValueLayout.JAVA_LONG, 8)};
            }
        }

        static void set(long soft, long hard) throws Throwable {
            try (java.lang.foreign.Arena a = java.lang.foreign.Arena.ofConfined()) {
                java.lang.foreign.MemorySegment r = a.allocate(16);
                r.set(java.lang.foreign.ValueLayout.JAVA_LONG, 0, soft);
                r.set(java.lang.foreign.ValueLayout.JAVA_LONG, 8, hard);
                assertEquals(0, (int) SET.invokeExact(RLIMIT_NOFILE, r));
            }
        }
    }

    /**
     * An accept that fails, here for want of a file descriptor (EMFILE), as a flood or a low {@code LimitNOFILE} makes
     * it: each port's accept thread logs it and accepts again once the descriptors are back, as upstream's server channel
     * stays open and accepts again a second later (Server.java:497-514, :540-554; Netty 4.1.33
     * AbstractNioMessageChannel.closeOnReadError, ServerBootstrapAcceptor.exceptionCaught). The connections that waited in
     * the backlog meanwhile are accepted.
     */
    @Test
    void an_accept_that_fails_leaves_both_ports_accepting() throws Throwable {
        org.junit.jupiter.api.Assumptions.assumeTrue(Files.isDirectory(Path.of("/proc/self/fd")), "Linux");
        java.util.List<String> logged = new java.util.concurrent.CopyOnWriteArrayList<>();
        SocketTransport t = new SocketTransport(true, logged::add);
        t.start(0, e -> {});
        int blocking = t.listen(0, BLOCKING_TCP);
        try (Socket warmTcp = new Socket("127.0.0.1", t.port()); Socket warmBlocking = new Socket("127.0.0.1", blocking);
                java.nio.channels.SocketChannel a = java.nio.channels.SocketChannel.open();
                java.nio.channels.SocketChannel b = java.nio.channels.SocketChannel.open()) {
            // Every class each port's accept and connection need, loaded: a class read from the build's directories needs
            // a descriptor too.
            assertNotNull(t.awaitAccepted(warmTcp.getPort(), warmTcp.getLocalPort(), 5000));
            assertNotNull(t.awaitAccepted(warmBlocking.getPort(), warmBlocking.getLocalPort(), 5000));
            long[] limit = OpenFiles.get();
            OpenFiles.set(limit[0], limit[1]);
            try {
                OpenFiles.set(0, limit[1]);
                a.connect(new java.net.InetSocketAddress("127.0.0.1", t.port()));
                b.connect(new java.net.InetSocketAddress("127.0.0.1", blocking));
                Thread.sleep(300);
            } finally {
                OpenFiles.set(limit[0], limit[1]);
            }
            assertNotNull(t.awaitAccepted(a.socket().getPort(), a.socket().getLocalPort(), 5000), "the game port accepts again");
            assertNotNull(t.awaitAccepted(b.socket().getPort(), b.socket().getLocalPort(), 5000), "the other port accepts again");
            for (int port : new int[] {t.port(), blocking}) {
                assertTrue(logged.stream().anyMatch(l -> l.startsWith("accepting on port " + port + " failed") && l.contains("Too many open files")),
                        "port " + port + "'s failure logged: " + logged);
            }
        } finally {
            t.close();
        }
    }

    /**
     * A connection the accept thread is taking on while its transport closes, the shards held on by another transport: the
     * close finds it not yet open, and it is ended all the same, its peer's stream ended and the world told.
     */
    @Test
    void a_connection_accepted_while_its_transport_closes_is_ended_with_it() throws Exception {
        Class<?> shards = Class.forName("fastrsc.server.net.SocketTransport$Shard");
        SocketTransport other = new SocketTransport(true, line -> {});
        other.start(0, e -> {});
        CountDownLatch closed = new CountDownLatch(1);
        SocketTransport t = new SocketTransport(true, line -> {});
        t.start(0, e -> {
            if (e instanceof NetEvent.Closed) {
                closed.countDown();
            }
        });
        try (Socket s = new Socket()) {
            Thread closer;
            synchronized (shards) {
                s.connect(new java.net.InetSocketAddress("127.0.0.1", t.port()));
                // The accept thread has the connection and waits for the shards' lock to be dealt one.
                awaitStack("\"accept-" + t.port() + "\"", "SocketTransport$Shard.next");
                closer = Thread.ofPlatform().start(t::close);
                // The close has ended every connection open, then waits for the same lock to let the shards go.
                long deadline = System.nanoTime() + TimeUnit.SECONDS.toNanos(5);
                while (closer.getState() != Thread.State.BLOCKED && System.nanoTime() < deadline) {
                    Thread.sleep(1);
                }
                assertEquals(Thread.State.BLOCKED, closer.getState(), "the close waits to let the shards go");
            }
            closer.join(5000);
            s.setSoTimeout(5000);
            assertEquals(-1, s.getInputStream().read(), "the peer's stream ends");
            assertTrue(closed.await(5, TimeUnit.SECONDS), "the world is told");
            awaitNoneOpen(t);
        } finally {
            t.close();
            other.close();
        }
    }

    /**
     * A close to a peer that reads, once its wire is open (its first frame read): what was written before it, which the
     * kernel takes at once, arrives first, each wire.
     */
    @Test
    void a_close_sends_what_the_kernel_takes_at_once_first() throws Exception {
        Seen seen = new Seen();
        SocketTransport t = new SocketTransport(true, line -> {});
        t.start(0, seen);
        int blocking = t.listen(0, BLOCKING_TCP);
        try {
            for (int port : new int[] {t.port(), blocking}) {
                try (Socket s = new Socket("127.0.0.1", port)) {
                    Connection c = t.awaitAccepted(s.getPort(), s.getLocalPort(), 5000);
                    s.getOutputStream().write(OPENING);
                    seen.await(c, 1);
                    assertEquals(1, seen.of(c).size(), "its first frame read");
                    c.write(new byte[] {1, 2});
                    c.write(new byte[] {3});
                    c.close();
                    s.setSoTimeout(5000);
                    assertArrayEquals(new byte[] {1, 2, 3}, s.getInputStream().readAllBytes(), "port " + port);
                }
            }
            awaitNoWriters(t);
        } finally {
            t.close();
        }
    }

    /**
     * A close the server asks for on a connection whose peer has stopped reading, its kernel buffers full and more waiting:
     * the connection ends at once, what the peer would not take dropped, as Netty's close fails what the outbound buffer
     * holds (AbstractChannel.AbstractUnsafe.close). A close after writes would wait on it for good.
     */
    @Test
    void a_close_on_a_peer_that_takes_no_more_ends_the_connection() throws Exception {
        CountDownLatch closed = new CountDownLatch(1);
        SocketTransport t = new SocketTransport(true, line -> {});
        t.start(0, e -> {
            if (e instanceof NetEvent.Closed) {
                closed.countDown();
            }
        });
        try (Socket s = new Socket()) {
            s.setReceiveBufferSize(4096);
            s.connect(new java.net.InetSocketAddress("127.0.0.1", t.port()));
            Connection c = t.awaitAccepted(s.getPort(), s.getLocalPort(), 5000);
            c.named("Slowreader");
            byte[] tick = new byte[64 * 1024];
            long deadline = System.nanoTime() + TimeUnit.SECONDS.toNanos(10);
            while (!SocketTransport.midWrite(c) && System.nanoTime() < deadline) {
                c.write(tick);
                Thread.sleep(5);
            }
            assertTrue(SocketTransport.midWrite(c), "part way through a write");
            c.write(tick);
            assertTrue(!c.closing(), "under the bound");
            c.close();
            assertTrue(closed.await(5, TimeUnit.SECONDS), "ended");
            awaitNoneOpen(t);
        } finally {
            t.close();
        }
    }

    /** The same on a connection of the blocking reader and writer, whose writer is held in a write the kernel will not take. */
    @Test
    void a_close_on_a_peer_that_takes_no_more_ends_a_blocking_connection() throws Exception {
        CountDownLatch closed = new CountDownLatch(1);
        SocketTransport t = new SocketTransport(true, line -> {});
        t.start(0, e -> {
            if (e instanceof NetEvent.Closed) {
                closed.countDown();
            }
        });
        int port = t.listen(0, BLOCKING_TCP);
        try (Socket s = new Socket()) {
            s.setReceiveBufferSize(4096);
            s.connect(new java.net.InetSocketAddress("127.0.0.1", port));
            Connection c = t.awaitAccepted(s.getPort(), s.getLocalPort(), 5000);
            c.named("Slowreader");
            byte[] tick = new byte[64 * 1024];
            String[] held = {"\"write-" + c.ordinal() + "\"", "SocketConnection.writeLoop", "NioSocketImpl"};
            // Up to 10 MiB, past what the kernel takes on loopback (tcp_wmem's largest send buffer, 4 MiB by default),
            // the writer keeping up meanwhile, so that little is queued once it is held.
            for (int i = 0; i < 160 && !atStack(held); i++) {
                c.write(tick);
                Thread.sleep(5);
            }
            assertTrue(atStack(held), "the writer held in a write");
            c.write(tick);
            assertTrue(!c.closing(), "under the bound");
            c.close();
            assertTrue(closed.await(5, TimeUnit.SECONDS), "ended");
            awaitNoWriters(t);
        } finally {
            t.close();
        }
    }

    /** The opcode of a probe's frames, whose payload is the time it sent them. */
    private static final int STAMP = 70;

    /** A custom frame: a u16 length counting the opcode, then the opcode and the payload (RSCProtocolDecoder.java:325-340). */
    private static byte[] frame(int opcode, byte[] payload) {
        int length = 1 + payload.length;
        byte[] b = new byte[2 + length];
        b[0] = (byte) (length >> 8);
        b[1] = (byte) length;
        b[2] = (byte) opcode;
        System.arraycopy(payload, 0, b, 3, payload.length);
        return b;
    }

    /** A first frame the decoder reads as a custom client's, however it is split, which every peer here opens with. */
    private static final byte[] OPENING = frame(50, new byte[] {1, 2, 3, 4});

    private static String key(Frame f) {
        return f.opcode() + ":" + f.payload().length + ":" + java.util.Arrays.hashCode(f.payload());
    }

    private record Decoded(java.util.List<String> frames, long handled, boolean broken, boolean stalled) {}

    /** What a decoder of its own makes of {@code stream} read {@code chunk} bytes at a time, as the blocking reader fed it. */
    private static Decoded decoded(byte[] stream, int chunk) {
        FrameDecoder d = new FrameDecoder();
        java.util.List<String> frames = new java.util.ArrayList<>();
        long[] handled = {0};
        for (int at = 0; at < stream.length && !d.broken(); at += chunk) {
            int n = Math.min(chunk, stream.length - at);
            d.feed(java.util.Arrays.copyOfRange(stream, at, at + n), n, false, f -> {
                frames.add(key(f));
                handled[0] += f.wireBytes();
            });
        }
        return new Decoded(frames, handled[0], d.broken(), d.stalled());
    }

    /** {@code stream} decoded alike byte by byte and whole, so the reads it arrives in cannot change what is expected. */
    private static Decoded expected(byte[] stream) {
        Decoded bytewise = decoded(stream, 1);
        assertEquals(decoded(stream, stream.length), bytewise, "the stream decodes alike however it is read");
        return bytewise;
    }

    private static byte[] concat(byte[]... parts) {
        java.io.ByteArrayOutputStream b = new java.io.ByteArrayOutputStream();
        for (byte[] p : parts) {
            b.writeBytes(p);
        }
        return b.toByteArray();
    }

    /** What the transport hands its sink, by connection; a probe's frames as the worst time each took to arrive. */
    private static final class Seen implements java.util.function.Consumer<NetEvent> {
        final java.util.Map<Connection, java.util.List<String>> frames = new java.util.concurrent.ConcurrentHashMap<>();
        final java.util.Set<Connection> ended = java.util.concurrent.ConcurrentHashMap.newKeySet();
        final java.util.Map<Connection, java.util.concurrent.atomic.AtomicLong> worst = new java.util.concurrent.ConcurrentHashMap<>();
        final java.util.Map<Connection, java.util.concurrent.atomic.AtomicInteger> stamped = new java.util.concurrent.ConcurrentHashMap<>();

        @Override
        public void accept(NetEvent e) {
            switch (e) {
                case NetEvent.Read r -> {
                    Frame f = r.frame();
                    if (f.opcode() == STAMP && f.payload().length == 8) {
                        long late = System.nanoTime() - java.nio.ByteBuffer.wrap(f.payload()).getLong();
                        worst.computeIfAbsent(r.connection(), k -> new java.util.concurrent.atomic.AtomicLong())
                                .accumulateAndGet(late, Math::max);
                        stamped.computeIfAbsent(r.connection(), k -> new java.util.concurrent.atomic.AtomicInteger())
                                .incrementAndGet();
                    } else {
                        frames.computeIfAbsent(r.connection(), k -> java.util.Collections.synchronizedList(new java.util.ArrayList<>()))
                                .add(key(f));
                    }
                }
                case NetEvent.Closed c -> ended.add(c.connection());
                default -> {}
            }
        }

        java.util.List<String> of(Connection c) {
            return java.util.List.copyOf(frames.getOrDefault(c, java.util.List.of()));
        }

        void await(Connection c, int frames) throws InterruptedException {
            long deadline = System.nanoTime() + TimeUnit.SECONDS.toNanos(20);
            while (of(c).size() < frames && System.nanoTime() < deadline) {
                Thread.sleep(5);
            }
        }
    }

    /** A peer that sends a frame stamped with the time every few milliseconds, until it is stopped. */
    private static final class Probe {
        final Socket socket;
        final Connection connection;
        volatile boolean stop;
        final Thread thread;

        Probe(SocketTransport t) throws Exception {
            socket = new Socket("127.0.0.1", t.port());
            socket.setTcpNoDelay(true);
            connection = t.awaitAccepted(socket.getPort(), socket.getLocalPort(), 5000);
            java.io.OutputStream out = socket.getOutputStream();
            out.write(OPENING);
            thread = Thread.ofPlatform().daemon().start(() -> {
                try {
                    while (!stop) {
                        out.write(frame(STAMP, java.nio.ByteBuffer.allocate(8).putLong(System.nanoTime()).array()));
                        Thread.sleep(5);
                    }
                } catch (IOException | InterruptedException e) {
                    // the probe's checks find it short
                }
            });
        }
    }

    /** Probes until every shard {@code peers} are on has one, so that each peer shares its shard with a probe. */
    private static java.util.List<Probe> probesBeside(SocketTransport t, java.util.List<Connection> peers) throws Exception {
        java.util.Set<Integer> wanted = new java.util.HashSet<>();
        for (Connection c : peers) {
            wanted.add(SocketTransport.shardOf(c));
        }
        java.util.Set<Integer> covered = new java.util.HashSet<>();
        java.util.List<Probe> probes = new java.util.ArrayList<>();
        for (int i = 0; i < 32 && !covered.containsAll(wanted); i++) {
            Probe p = new Probe(t);
            probes.add(p);
            covered.add(SocketTransport.shardOf(p.connection));
        }
        assertTrue(covered.containsAll(wanted), "a probe on every peer's shard");
        return probes;
    }

    private static void checkProbes(Seen seen, java.util.List<Probe> probes) throws Exception {
        for (Probe p : probes) {
            p.stop = true;
            p.thread.join(5000);
        }
        Thread.sleep(200);
        for (Probe p : probes) {
            int stamped = seen.stamped.getOrDefault(p.connection, new java.util.concurrent.atomic.AtomicInteger()).get();
            long worst = seen.worst.getOrDefault(p.connection, new java.util.concurrent.atomic.AtomicLong()).get();
            assertTrue(stamped >= 50, "the probe on shard " + SocketTransport.shardOf(p.connection) + " was read: " + stamped);
            assertTrue(worst < TimeUnit.MILLISECONDS.toNanos(500),
                    "the probe on shard " + SocketTransport.shardOf(p.connection) + " waited at worst " + worst / 1_000_000 + " ms");
            assertTrue(!seen.ended.contains(p.connection), "the probe stayed");
        }
    }

    /**
     * Today's reader puts no deadline on a plain TCP connection, and drops one only where the decoder breaks: a peer that
     * sends a byte at a time is read as any other, one that sends the largest length a frame can say is held until the
     * frame is whole and then read, one that never speaks is held, one whose head reads as a length of zero is held with
     * nothing more read (U5), and one whose bytes upstream's decoder throws on is closed. Under the shards each gets the
     * frames, count and end a decoder of its own gives the same bytes, and none holds up a probe on its shard.
     */
    @Test
    void hostile_peers_are_read_as_the_blocking_reader_read_them_and_hold_up_no_one_on_their_shard() throws Exception {
        Seen seen = new Seen();
        SocketTransport t = new SocketTransport(true, line -> {});
        t.start(0, seen);
        java.util.List<Socket> sockets = new java.util.ArrayList<>();
        java.util.List<Probe> probes = java.util.List.of();
        try {
            java.util.function.Function<Socket, Connection> accepted = s -> {
                try {
                    sockets.add(s);
                    s.setTcpNoDelay(true);
                    return t.awaitAccepted(s.getPort(), s.getLocalPort(), 5000);
                } catch (Exception e) {
                    throw new AssertionError(e);
                }
            };
            Socket dribbler = new Socket("127.0.0.1", t.port());
            Socket prefix = new Socket("127.0.0.1", t.port());
            Socket silent = new Socket("127.0.0.1", t.port());
            Socket stall = new Socket("127.0.0.1", t.port());
            Socket broken = new Socket("127.0.0.1", t.port());
            Connection dribblerConn = accepted.apply(dribbler);
            Connection prefixConn = accepted.apply(prefix);
            Connection silentConn = accepted.apply(silent);
            Connection stallConn = accepted.apply(stall);
            Connection brokenConn = accepted.apply(broken);
            probes = probesBeside(t, java.util.List.of(dribblerConn, prefixConn, silentConn, stallConn, brokenConn));

            java.util.List<byte[]> parts = new java.util.ArrayList<>();
            parts.add(OPENING);
            for (int i = 0; i < 40; i++) {
                byte[] payload = new byte[i % 13 + (i % 3 == 0 ? 300 : 0)];
                java.util.Arrays.fill(payload, (byte) i);
                parts.add(frame(80 + i % 7, payload));
            }
            byte[] dribbled = concat(parts.toArray(byte[][]::new));
            byte[] prefixHead = concat(OPENING, new byte[] {(byte) 0xFF, (byte) 0xFF, 60});
            byte[] prefixRest = new byte[0xFFFF - 1];
            java.util.Arrays.fill(prefixRest, (byte) 9);
            byte[] stalled = concat(OPENING, new byte[] {0, 0}, new byte[70_000]);
            byte[] throwsOn = {(byte) 0xA0, 0, 1};
            Decoded dribbledWants = expected(dribbled);
            Decoded prefixHeadWants = expected(prefixHead);
            Decoded prefixWants = expected(concat(prefixHead, prefixRest));
            Decoded stalledWants = expected(stalled);
            Decoded brokenWants = expected(throwsOn);
            assertEquals(41, dribbledWants.frames().size());
            assertEquals(1, prefixHeadWants.frames().size());
            assertEquals(2, prefixWants.frames().size());
            assertTrue(stalledWants.stalled() && stalledWants.frames().size() == 1, "a zero length past the largest frame stalls");
            assertTrue(brokenWants.broken() && brokenWants.frames().isEmpty(), "upstream's decoder throws on it");

            Thread dribbling = Thread.ofPlatform().daemon().start(() -> {
                try {
                    java.io.OutputStream out = dribbler.getOutputStream();
                    for (byte b : dribbled) {
                        out.write(b);
                        Thread.sleep(1);
                    }
                } catch (IOException | InterruptedException e) {
                    // the frames' check finds it short
                }
            });
            prefix.getOutputStream().write(prefixHead);
            stall.getOutputStream().write(stalled);
            broken.getOutputStream().write(throwsOn);
            dribbling.join(60_000);

            assertEquals(prefixHeadWants.frames(), seen.of(prefixConn), "the largest length waits for its frame");
            assertTrue(!seen.ended.contains(prefixConn), "and is held meanwhile");
            prefix.getOutputStream().write(prefixRest);
            seen.await(prefixConn, 2);
            seen.await(dribblerConn, 41);

            assertEquals(dribbledWants.frames(), seen.of(dribblerConn), "a byte at a time");
            assertEquals(dribbledWants.handled(), dribblerConn.bytesHandled());
            assertEquals(prefixWants.frames(), seen.of(prefixConn), "the largest frame, whole");
            assertEquals(prefixWants.handled(), prefixConn.bytesHandled());
            assertEquals(stalledWants.frames(), seen.of(stallConn), "nothing past a zero length");
            assertEquals(stalledWants.handled(), stallConn.bytesHandled());
            assertEquals(java.util.List.of(), seen.of(silentConn));
            assertEquals(java.util.List.of(), seen.of(brokenConn));
            assertEquals(java.util.Set.of(brokenConn), new java.util.HashSet<>(seen.ended), "only the stream that broke was closed");
            checkProbes(seen, probes);

            silent.close();
            long deadline = System.nanoTime() + TimeUnit.SECONDS.toNanos(5);
            while (!seen.ended.contains(silentConn) && System.nanoTime() < deadline) {
                Thread.sleep(5);
            }
            assertTrue(seen.ended.contains(silentConn), "the silent peer's close is seen");
        } finally {
            for (Probe p : probes) {
                p.stop = true;
                p.socket.close();
            }
            t.close();
            for (Socket s : sockets) {
                s.close();
            }
        }
    }

    /**
     * Today's reader hands each frame to the sink, the game's unbounded inbox (GameServer.java's {@code inbox}), and reads
     * on, whether or not the game has taken any: it never stops reading. Under the shards a peer's flood is read whole while
     * the sink keeps everything and nothing takes it, its writes never wait on the server, and a probe on its shard is
     * still read in turn.
     */
    @Test
    void a_flood_is_read_while_nothing_takes_it_and_holds_up_no_one_on_its_shard() throws Exception {
        Seen seen = new Seen();
        SocketTransport t = new SocketTransport(true, line -> {});
        t.start(0, seen);
        java.util.List<Probe> probes = java.util.List.of();
        try (Socket flood = new Socket("127.0.0.1", t.port())) {
            Connection floodConn = t.awaitAccepted(flood.getPort(), flood.getLocalPort(), 5000);
            probes = probesBeside(t, java.util.List.of(floodConn));
            byte[] big = frame(61, new byte[0xFFFF - 1]);
            java.io.OutputStream out = flood.getOutputStream();
            out.write(OPENING);
            int[] sent = {0};
            // For two seconds at least, and 32 MiB at least, far past what the sockets' buffers hold.
            Thread flooding = Thread.ofPlatform().daemon().start(() -> {
                long until = System.nanoTime() + TimeUnit.SECONDS.toNanos(2);
                try {
                    while (sent[0] < 512 || System.nanoTime() < until) {
                        big[3] = (byte) sent[0];
                        out.write(big);
                        sent[0]++;
                    }
                } catch (IOException e) {
                    sent[0] = -1;
                }
            });
            flooding.join(30_000);
            assertTrue(!flooding.isAlive() && sent[0] >= 512, "the flood was never kept waiting: " + sent[0] + " frames");
            seen.await(floodConn, sent[0] + 1);
            assertEquals(sent[0] + 1, seen.of(floodConn).size(), "every frame handed over");
            assertEquals(OPENING.length + (long) sent[0] * big.length, floodConn.bytesHandled());
            assertTrue(!seen.ended.contains(floodConn), "the flood stays");
            checkProbes(seen, probes);
        } finally {
            for (Probe p : probes) {
                p.stop = true;
                p.socket.close();
            }
            t.close();
        }
    }

    /**
     * The shards run while a transport holds them, so that a class loader that held worlds is let go once they close:
     * with two transports open they serve the second after the first has closed, and stop once the second has.
     */
    @Test
    void the_shards_stop_once_the_last_transport_holding_them_closes() throws Exception {
        int before = SocketTransport.shardHolders();
        SocketTransport a = new SocketTransport(true, line -> {});
        SocketTransport b = new SocketTransport(true, line -> {});
        a.start(0, e -> {});
        b.start(0, e -> {});
        try (Socket s = new Socket("127.0.0.1", a.port()); Socket u = new Socket("127.0.0.1", b.port())) {
            assertEquals(before + 2, SocketTransport.shardHolders());
            assertNotNull(a.awaitAccepted(s.getPort(), s.getLocalPort(), 5000));
            Connection d = b.awaitAccepted(u.getPort(), u.getLocalPort(), 5000);
            java.util.List<Thread> shards = Thread.getAllStackTraces().keySet().stream()
                    .filter(th -> th.getName().startsWith("tcp shard")).toList();
            assertTrue(!shards.isEmpty(), "shards running");
            a.close();
            assertEquals(before + 1, SocketTransport.shardHolders());
            d.write(new byte[] {7});
            u.setSoTimeout(5000);
            assertEquals(7, u.getInputStream().read(), "the other transport's connection still served");
            b.close();
            assertEquals(before, SocketTransport.shardHolders());
            assertEquals(-1, u.getInputStream().read(), "its connection ended");
            if (before == 0) {
                for (Thread th : shards) {
                    th.join(5000);
                    assertTrue(!th.isAlive(), th.getName() + " stopped");
                }
            }
        } finally {
            a.close();
            b.close();
        }
    }

    /**
     * A close of the transport while its shard is part way through writing a connection, more queued behind, its peer
     * reading nothing: the connection ends as an abort ended it before, closed, its queue dropped and its peer's stream
     * ended after what the kernel had taken, and its shard holds it no longer.
     */
    @Test
    void closing_the_transport_mid_write_ends_the_connection_and_its_shard_lets_it_go() throws Exception {
        int before = SocketTransport.shardHolders();
        CountDownLatch closed = new CountDownLatch(1);
        SocketTransport t = new SocketTransport(true, line -> {});
        t.start(0, e -> {
            if (e instanceof NetEvent.Closed) {
                closed.countDown();
            }
        });
        try (Socket s = new Socket("127.0.0.1", t.port())) {
            Connection c = t.awaitAccepted(s.getPort(), s.getLocalPort(), 5000);
            byte[] tick = new byte[256 * 1024];
            long deadline = System.nanoTime() + TimeUnit.SECONDS.toNanos(10);
            // Read once a turn: the kernel's buffers grow as they fill, so the shard can finish a write it was part way
            // through and be part way through the next only after more is handed over.
            boolean mid = false;
            while (!mid && System.nanoTime() < deadline) {
                c.write(tick);
                Thread.sleep(5);
                mid = SocketTransport.midWrite(c);
            }
            assertTrue(mid, "part way through a write");
            c.write(tick);
            c.write(tick);
            assertTrue(!c.closing(), "under the bound");
            java.util.List<Thread> shards = Thread.getAllStackTraces().keySet().stream()
                    .filter(th -> th.getName().startsWith("tcp shard")).toList();
            t.close();
            assertTrue(closed.await(5, TimeUnit.SECONDS), "closed");
            // The Closed event goes out before the connection says it is closed and before its key is cancelled
            // (TcpConnection.end), so both are awaited.
            long ended = System.nanoTime() + TimeUnit.SECONDS.toNanos(5);
            while ((!c.closed() || SocketTransport.registered(c)) && System.nanoTime() < ended) {
                Thread.sleep(1);
            }
            assertTrue(c.closed());
            assertTrue(!SocketTransport.registered(c), "no longer registered with its shard");
            awaitNoneOpen(t);
            s.setSoTimeout(5000);
            long got = 0;
            try {
                InputStream in = s.getInputStream();
                byte[] b = new byte[1 << 16];
                for (int n; (n = in.read(b)) >= 0; ) {
                    got += n;
                }
            } catch (java.net.SocketException e) {
                // a reset ends it too
            }
            assertTrue(got < c.bytesWritten(), "what was queued dropped: " + got + " of " + c.bytesWritten());
            if (before == 0) {
                for (Thread th : shards) {
                    th.join(5000);
                    assertTrue(!th.isAlive(), th.getName() + " stopped");
                }
            }
        } finally {
            t.close();
        }
    }
}
