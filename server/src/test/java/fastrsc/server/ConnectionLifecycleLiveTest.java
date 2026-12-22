package fastrsc.server;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertTrue;

import fastrsc.server.login.Logins;
import fastrsc.server.model.player.Player;
import fastrsc.server.net.NetEvent;
import fastrsc.server.protocol.Outbound;
import java.io.DataInputStream;
import java.io.IOException;
import java.io.InputStream;
import java.net.InetSocketAddress;
import java.net.Socket;
import java.nio.file.Path;
import java.util.HashSet;
import java.util.Map;
import java.util.Set;
import java.util.concurrent.CountDownLatch;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

/**
 * A connection's life as a world keeps it: counted against its host from its admission to its close, as Netty registers
 * every channel before it unregisters it (RSCConnectionHandler.java:125-151); forgotten once it has closed and nothing of
 * it waits, as upstream keeps nothing of a channel past its unregistering (World.java:895-916); and closed when the server
 * asks, whether or not its peer still reads. Needs {@code -Dfastrsc.dataRoot=<a data root>}.
 */
class ConnectionLifecycleLiveTest {

    /** A host the packet filter does not exempt, as it exempts 127.0.0.1 (RSCPacketFilter.java:399). */
    private static final String HOST = "127.0.0.2";

    /** A custom client's config request: its length, 1, and opcode 19 (RSCConnectionHandler.java:96-103). */
    private static final byte[] CONFIG_REQUEST = {0, 1, 19};
    /** A custom client's heartbeat, opcode 67 with no payload. */
    private static final byte[] HEARTBEAT = {0, 1, 67};

    /** A connection to the world from {@code host}, which reads nothing yet. */
    private static Socket from(LiveWorld world, String host, int receiveBuffer) throws IOException {
        Socket s = new Socket();
        if (receiveBuffer > 0) {
            s.setReceiveBufferSize(receiveBuffer);
        }
        s.bind(new InetSocketAddress(host, 0));
        s.connect(new InetSocketAddress("127.0.0.1", world.server.port()));
        s.setTcpNoDelay(true);
        s.setSoTimeout(15_000);
        return s;
    }

    /**
     * Returns once the closes of the connections from {@code host} at {@code ports} wait for the held game thread, each
     * behind what its transport read before it.
     */
    private static void closesWaiting(LiveWorld world, String host, Set<Integer> ports) throws Exception {
        LiveWorld.waitFor(() -> world.server.waiting(e -> e instanceof NetEvent.Closed c && c.connection().hostAddress().equals(host)
                && ports.contains(c.connection().clientPort())) == ports.size(), "the closes in the game thread's inbox");
    }

    /** Reads to the end of the stream; how many bytes came. */
    private static long drain(Socket s) throws IOException {
        InputStream in = s.getInputStream();
        byte[] b = new byte[1 << 16];
        long got = 0;
        try {
            for (int n; (n = in.read(b)) >= 0; ) {
                got += n;
            }
        } catch (java.net.SocketException e) {
            // a reset ends it too
        }
        return got;
    }

    private static int connectionCount(LiveWorld world, String host) throws Exception {
        return world.call(() -> world.server.world().packetFilter.connectionCount(host));
    }

    /**
     * Connections that open and close while the game thread is busy, so that each one's close reaches the world before its
     * admission: the host's count is as it was once they are gone, so the host is not refused for them.
     */
    @Test
    void connections_closed_before_their_admission_leave_their_hosts_count_as_it_was(@TempDir Path dir) throws Exception {
        try (LiveWorld world = LiveWorld.boot(dir, "uranium.conf",
                Map.of("max_connections_per_ip", "3", "max_connections_per_second", "100"))) {
            CountDownLatch release = world.hold().release();
            Set<Integer> ports = new HashSet<>();
            for (int i = 0; i < 5; i++) {
                Socket s = from(world, HOST, 0);
                ports.add(s.getLocalPort());
                s.close();
            }
            closesWaiting(world, HOST, ports);
            release.countDown();
            world.ticks(1);
            assertEquals(0, connectionCount(world, HOST), "the host's count once they are gone");
            try (Socket s = from(world, HOST, 0)) {
                new DataInputStream(s.getInputStream()).readFully(new byte[4]);
                assertEquals(1, connectionCount(world, HOST), "the next connection admitted, its session id sent");
            }
        }
    }

    /**
     * Connections that read their session id and close, that ask for the configs, that close before their admission with
     * or without a config request waiting, and a player's that logs out: none is held once all have closed, nor any packet
     * time of theirs.
     */
    @Test
    void every_connection_is_forgotten_once_it_has_closed(@TempDir Path dir) throws Exception {
        try (LiveWorld world = LiveWorld.boot(dir, "uranium.conf", Map.of(), new LiveWorld.Character("leaver", 10, 120, 648))) {
            for (int i = 0; i < 20; i++) {
                world.connect().close();
            }
            for (int i = 0; i < 5; i++) {
                try (Socket s = world.connect()) {
                    s.getOutputStream().write(CONFIG_REQUEST);
                    drain(s);
                }
            }
            CountDownLatch release = world.hold().release();
            Set<Integer> ports = new HashSet<>();
            for (int i = 0; i < 5; i++) {
                try (Socket s = from(world, "127.0.0.1", 0)) {
                    ports.add(s.getLocalPort());
                    if (i % 2 == 0) {
                        s.getOutputStream().write(CONFIG_REQUEST);
                    }
                }
            }
            closesWaiting(world, "127.0.0.1", ports);
            release.countDown();
            try (LiveWorld.Client c = world.logIn("leaver")) {
                world.call(() -> {
                    world.server.world().onlinePlayer.apply(Logins.usernameToHash("leaver")).unregister(Player.Force.FORCED);
                    return null;
                });
                LiveWorld.waitFor(c::closed, "the logout closes the connection");
            }
            LiveWorld.waitFor(() -> world.call(world.server::sessionsHeld) == 0, "no session held");
            assertEquals(0, world.call(() -> world.server.world().packetFilter.connectionsHeld()), "no packet times held");
            assertEquals(0, connectionCount(world, "127.0.0.1"));
        }
    }

    /** A custom client logged in from 127.0.0.1 with a small receive buffer, which reads nothing. */
    private static Socket loggedInNotReading(LiveWorld world, String name) throws Exception {
        Socket s = from(world, "127.0.0.1", 4096);
        DataInputStream in = new DataInputStream(s.getInputStream());
        in.readFully(new byte[4]);
        s.getOutputStream().write(world.loginFrame(name));
        int answer = in.read();
        assertTrue((answer & 0x40) != 0, name + " logged in: " + answer);
        LiveWorld.waitFor(() -> world.online(name) != null, name + " in the world");
        return s;
    }

    /**
     * 1 MiB more for {@code name} than the kernel's largest send buffer, in ticks of 40,000 messages, so that some waits in
     * the transport while its client reads nothing, under the bound of 4 MiB waiting; how many bytes, at the least.
     */
    private static long backlog(LiveWorld world, String name) throws Exception {
        long sendBuffer = 4L << 20;
        Path wmem = Path.of("/proc/sys/net/ipv4/tcp_wmem");
        if (java.nio.file.Files.isReadable(wmem)) {
            try (java.io.BufferedReader r = java.nio.file.Files.newBufferedReader(wmem)) {
                sendBuffer = Long.parseLong(r.readLine().trim().split("\\s+")[2]);
            }
        }
        int n = (int) ((sendBuffer + (1L << 20)) / 66);
        for (int from = 0; from < n; from += 40_000) {
            int count = Math.min(40_000, n - from);
            world.call(() -> {
                Player p = world.server.world().onlinePlayer.apply(Logins.usernameToHash(name));
                for (int i = 0; i < count; i++) {
                    p.send(new Outbound.ServerMessage(0, 0, "backlog " + "-".repeat(55)));
                }
                return null;
            });
            world.ticks(2);
        }
        return n * 66L;
    }

    /**
     * A kicked player whose client reads nothing, more waiting for it than the kernel takes: its logout's close, which
     * waits for what was written before it (ActionSender.java:1146), is forced once the logout's 2.5 s have passed
     * (World.java:895-916), so the connection ends and is forgotten.
     */
    @Test
    void a_logout_whose_client_reads_nothing_is_closed_once_its_wait_is_over(@TempDir Path dir) throws Exception {
        try (LiveWorld world = LiveWorld.boot(dir, "uranium.conf", Map.of(), new LiveWorld.Character("frozen", 10, 120, 648));
                Socket s = loggedInNotReading(world, "frozen")) {
            long handed = backlog(world, "frozen");
            long[] freed = {0};
            Player frozen = world.call(() -> {
                Player p = world.server.world().onlinePlayer.apply(Logins.usernameToHash("frozen"));
                p.unregister(Player.Force.FORCED);
                // The logout's wait counts from its tick, this one or one after it.
                freed[0] = world.server.world().tick() + (long) Math.ceil(2500.0 / world.server.world().config.game().gameTick());
                return p;
            });
            LiveWorld.waitFor(() -> world.online("frozen") == null, "frozen logged out");
            // Nothing but the logout's wait closes the connection of a player gone from the world whose client reads nothing.
            LiveWorld.waitFor(() -> world.call(() -> frozen.connectionClosed), "the connection closed");
            assertTrue(world.tick() >= freed[0], "not before the logout's wait is over, at tick " + freed[0]);
            LiveWorld.waitFor(() -> world.call(world.server::sessionsHeld) == 0, "and forgotten");
            assertTrue(drain(s) < handed, "what the kernel took before the close, then the end of the stream");
        }
    }

    /**
     * A player whose client reads nothing, more waiting for it than the kernel takes, then sends packets past
     * {@code max_packets_per_second}: the packet filter's refusal closes the connection at once
     * (RSCConnectionHandler.java:110-115), so the player is asked to leave as at any close (:148-150) and does.
     */
    @Test
    void a_flooding_client_that_reads_nothing_is_closed_and_leaves(@TempDir Path dir) throws Exception {
        try (LiveWorld world = LiveWorld.boot(dir, "uranium.conf", Map.of("max_packets_per_second", "10"),
                new LiveWorld.Character("flooder", 10, 120, 648));
                Socket s = loggedInNotReading(world, "flooder")) {
            long handed = backlog(world, "flooder");
            byte[] flood = new byte[HEARTBEAT.length * 30];
            for (int i = 0; i < 30; i++) {
                System.arraycopy(HEARTBEAT, 0, flood, i * HEARTBEAT.length, HEARTBEAT.length);
            }
            Player flooder = world.call(() -> world.server.world().onlinePlayer.apply(Logins.usernameToHash("flooder")));
            s.getOutputStream().write(flood);
            LiveWorld.waitFor(() -> world.online("flooder") == null, "the flooder leaves");
            assertTrue(world.log().contains("not allowed for player flooder"), "the refusal logged");
            // Its connection's close, not its 30 s without a packet, which asks it to leave with the connection open.
            assertTrue(world.call(() -> flooder.connectionClosed), "it left as its connection closed");
            assertTrue(drain(s) < handed, "what the kernel took before the close, then the end of the stream");
        }
    }
}
