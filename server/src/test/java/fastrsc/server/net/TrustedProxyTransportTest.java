package fastrsc.server.net;

import static org.junit.jupiter.api.Assertions.assertArrayEquals;
import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertNotNull;
import static org.junit.jupiter.api.Assertions.assertNull;
import static org.junit.jupiter.api.Assertions.assertTrue;

import java.io.IOException;
import java.net.Socket;
import java.net.SocketTimeoutException;
import java.nio.charset.StandardCharsets;
import java.util.concurrent.BlockingQueue;
import java.util.concurrent.LinkedBlockingQueue;
import java.util.concurrent.TimeUnit;
import org.junit.jupiter.api.AfterEach;
import org.junit.jupiter.api.Test;

/**
 * The transport's side of a trusted proxy: a trusted peer's connection reaches the world only once it has said who its
 * client is, and the world sees that client; a peer not trusted reaches it as upstream's does, whatever it sends. A
 * deliberate deviation (design §2, D-trusted-proxies).
 */
class TrustedProxyTransportTest {

    private static final byte[] CONFIG_REQUEST = {0, 1, 19};

    private SocketTransport transport;
    private int ws;
    private final BlockingQueue<NetEvent> events = new LinkedBlockingQueue<>();
    private final BlockingQueue<String> log = new LinkedBlockingQueue<>();

    private void start(ClientAddresses rules, String path) throws IOException {
        start(rules, path, SocketTransport.PREAMBLE_MS);
    }

    /** @param preambleMs how long a trusted peer has to name its client: short for the tests of the deadline alone */
    private void start(ClientAddresses rules, String path, long preambleMs) throws IOException {
        transport = new SocketTransport(false, log::add);
        transport.trust(rules);
        transport.preambleMs(preambleMs);
        transport.start(0, events::add);
        ws = transport.listen(0, new WebSocketWire(NetFixtures::tls,
                new WebSocketWire.Options(path, java.util.Set.copyOf(rules.headers()), java.util.Set.of())));
    }

    @AfterEach
    void stop() {
        if (transport != null) {
            transport.close();
        }
    }

    private <T extends NetEvent> T next(Class<T> kind) throws InterruptedException {
        while (true) {
            NetEvent e = events.poll(10, TimeUnit.SECONDS);
            assertNotNull(e, "no " + kind.getSimpleName());
            if (kind.isInstance(e)) {
                return kind.cast(e);
            }
        }
    }

    /** No connection reaches the world in the next 300 ms. */
    private void assertNoneAccepted(String message) throws InterruptedException {
        long end = System.nanoTime() + TimeUnit.MILLISECONDS.toNanos(300);
        NetEvent e;
        while ((e = events.poll(Math.max(0, end - System.nanoTime()), TimeUnit.NANOSECONDS)) != null) {
            assertTrue(!(e instanceof NetEvent.Accepted), message);
        }
    }

    private Socket tcp() throws IOException {
        Socket s = new Socket("127.0.0.1", transport.port());
        s.setSoTimeout(5_000);
        return s;
    }

    private static void send(Socket s, byte[]... parts) throws IOException {
        for (byte[] p : parts) {
            s.getOutputStream().write(p);
        }
        s.getOutputStream().flush();
    }

    private static byte[] ascii(String s) {
        return s.getBytes(StandardCharsets.US_ASCII);
    }

    /** Whether the server ends the connection without a byte. */
    private static boolean refused(Socket s) throws IOException {
        try {
            return s.getInputStream().read() < 0;
        } catch (SocketTimeoutException e) {
            return false;
        } catch (IOException e) {
            return true;
        }
    }

    @Test
    void a_trusted_peers_proxy_header_names_the_client_the_world_sees() throws Exception {
        start(ClientAddresses.of("127.0.0.1", "", "required"), "/");
        try (Socket s = tcp()) {
            send(s, ascii("PROXY TCP4 198.51.100.7 192.168.0.10 51234 43591\r\n"), CONFIG_REQUEST);
            assertEquals("198.51.100.7", next(NetEvent.Accepted.class).connection().hostAddress());
            assertEquals(19, next(NetEvent.Read.class).frame().opcode());
        }
        try (Socket s = tcp()) {
            send(s, NetFixtures.proxyV2("2001:db8::7", "2001:db8::1", new byte[] {0x04, 0, 1, 'x'}), CONFIG_REQUEST);
            assertEquals("2001:db8:0:0:0:0:0:0", next(NetEvent.Accepted.class).connection().hostAddress(), "by its /64");
            assertEquals(19, next(NetEvent.Read.class).frame().opcode());
        }
    }

    @Test
    void a_peer_not_trusted_is_its_own_client_whatever_it_sends() throws Exception {
        start(ClientAddresses.of("10.0.0.0/8", "CF-Connecting-IP", "required"), "/");
        try (Socket s = tcp()) {
            send(s, ascii("PROXY TCP4 198.51.100.7 192.168.0.10 51234 43591\r\n"));
            assertEquals("127.0.0.1", next(NetEvent.Accepted.class).connection().hostAddress());
        }
        try (WebSocketClient c = new WebSocketClient(ws, false)) {
            assertEquals(101, upgrade(c, "/", "CF-Connecting-IP: 198.51.100.7"));
            assertEquals("127.0.0.1", next(NetEvent.Accepted.class).connection().hostAddress());
        }
    }

    @Test
    void a_trusted_peer_without_a_header_is_refused_or_its_own_client_as_set() throws Exception {
        start(ClientAddresses.of("127.0.0.1", "", "required"), "/");
        try (Socket s = tcp()) {
            send(s, CONFIG_REQUEST);
            assertTrue(refused(s), "required");
        }
        try (Socket s = tcp()) {
            send(s, ascii("PROXY TCP4 not-an-address 192.168.0.10 1 2\r\n"));
            assertTrue(refused(s), "malformed");
        }
        try (Socket s = tcp()) {
            send(s, NetFixtures.proxyV2(0, 0, new byte[0]), CONFIG_REQUEST);
            assertTrue(refused(s), "LOCAL, a health check of the proxy's own, is no player's under required");
        }
        assertNoneAccepted("the world never saw any");
        transport.close();
        events.clear();
        start(ClientAddresses.of("127.0.0.1", "", "optional"), "/");
        try (Socket s = tcp()) {
            send(s, NetFixtures.proxyV2(0, 0, new byte[0]), CONFIG_REQUEST);
            assertEquals("127.0.0.1", next(NetEvent.Accepted.class).connection().hostAddress(), "LOCAL under optional: the peer");
            assertEquals(19, next(NetEvent.Read.class).frame().opcode());
        }
        try (Socket s = tcp()) {
            byte[] packet = {0, 3, 45, 7, 8};
            send(s, CONFIG_REQUEST, packet);
            assertEquals("127.0.0.1", next(NetEvent.Accepted.class).connection().hostAddress());
            assertEquals(19, next(NetEvent.Read.class).frame().opcode(), "the byte read looking for a header reaches the world");
            NetEvent.Read r = next(NetEvent.Read.class);
            assertEquals(45, r.frame().opcode());
            assertArrayEquals(new byte[] {7, 8}, r.frame().payload());
        }
    }

    @Test
    void a_proxy_header_not_sent_in_time_is_refused() throws Exception {
        start(ClientAddresses.of("127.0.0.1", "", "required"), "/", 500);
        long t0 = System.nanoTime();
        try (Socket s = tcp()) {
            s.setSoTimeout(60_000);
            send(s, ascii("PROX"));
            assertTrue(refused(s), "slow");
            long ms = TimeUnit.NANOSECONDS.toMillis(System.nanoTime() - t0);
            assertTrue(ms >= 500, "not before its deadline, from the accept: " + ms + " ms after the connect began");
            assertEquals("refusing a connection from 127.0.0.1: no PROXY header within 500 ms", log.poll(10, TimeUnit.SECONDS),
                    "closed by its deadline");
        }
        try (Socket s = tcp()) {
            send(s, ascii("PROXY TCP4 198.51.100.7 192.168.0.10 51234"));
            assertTrue(refused(s), "a line never ended");
        }
        assertNull(events.poll(200, TimeUnit.MILLISECONDS), "the world never saw either");
    }

    @Test
    void a_trusted_peers_websocket_names_its_client_in_its_headers() throws Exception {
        start(ClientAddresses.of("127.0.0.1", "CF-Connecting-IP X-Forwarded-For", "off"), "/ws/7");
        try (WebSocketClient c = new WebSocketClient(ws, false)) {
            assertEquals(101, upgrade(c, "/ws/7", "CF-Connecting-IP: 198.51.100.7", "X-Forwarded-For: 203.0.113.1"));
            Connection conn = next(NetEvent.Accepted.class).connection();
            assertEquals("198.51.100.7", conn.hostAddress());
            assertTrue(conn.webSocket());
            c.send(2, CONFIG_REQUEST);
            assertEquals(19, next(NetEvent.Read.class).frame().opcode());
        }
        try (WebSocketClient c = new WebSocketClient(ws, true)) {
            assertEquals(101, upgrade(c, "/WS/7", "X-Forwarded-For: 1.1.1.1, 2001:db8::7, 127.0.0.1"));
            assertEquals("2001:db8:0:0:0:0:0:0", next(NetEvent.Accepted.class).connection().hostAddress(), "over TLS too, by its /64");
        }
        try (WebSocketClient c = new WebSocketClient(ws, false)) {
            assertEquals(101, upgrade(c, "/ws/7"));
            assertEquals("127.0.0.1", next(NetEvent.Accepted.class).connection().hostAddress(), "no header: the peer");
        }
        try (WebSocketClient c = new WebSocketClient(ws, false)) {
            assertEquals(101, upgrade(c, "/ws/7", "CF-Connecting-IP: 198.51.100.7, garbage"));
            assertTrue(c.in.read() < 0, "a malformed header is refused");
        }
        try (WebSocketClient c = new WebSocketClient(ws, false)) {
            assertEquals(101, upgrade(c, "/ws/7", "CF-Connecting-IP: 127.0.0.1"));
            assertTrue(c.in.read() < 0, "a header naming a trusted address alone is refused");
        }
        try (WebSocketClient c = new WebSocketClient(ws, false)) {
            assertEquals(200, upgrade(c, "/", "CF-Connecting-IP: 198.51.100.7"), "another path: upstream's 200 and close");
        }
        assertNoneAccepted("the world never saw the last three");
    }

    @Test
    void a_trusted_peers_websocket_upgrade_not_done_in_time_is_refused() throws Exception {
        start(ClientAddresses.of("127.0.0.1", "CF-Connecting-IP", "off"), "/", 500);
        try (Socket s = tcp(ws)) {
            send(s, ascii("GET / HTTP/1.1\r\nHost: x\r\n"));
            assertTrue(refused(s));
        }
        assertNull(events.poll(200, TimeUnit.MILLISECONDS), "the world never saw it");
    }

    /**
     * Under public_clients_only the world never sees a trusted peer's connection that names no public client: a WebSocket
     * with no header or one naming an address not public, a game port connection with no PROXY header, a LOCAL one or one
     * naming an address not public, under optional as under required; each refusal logged with its reason. A trusted peer
     * under proxy_protocol off, and a peer not trusted, are their own clients still: their logins are the gate.
     * A deliberate deviation (design §2, D-public-clients).
     */
    @Test
    void public_clients_only_refuses_a_trusted_peer_naming_no_public_client() throws Exception {
        java.util.List<String> lines = java.util.Collections.synchronizedList(new java.util.ArrayList<>());
        for (String mode : new String[] {"required", "optional"}) {
            lines.clear();
            transport = new SocketTransport(false, lines::add);
            transport.trust(ClientAddresses.of("127.0.0.1", "CF-Connecting-IP", mode, true, ""));
            transport.start(0, events::add);
            ws = transport.listen(0, new WebSocketWire(NetFixtures::tls,
                    new WebSocketWire.Options("/", java.util.Set.of("cf-connecting-ip"), java.util.Set.of())));
            try (Socket s = tcp()) {
                send(s, CONFIG_REQUEST);
                assertTrue(refused(s), mode + ": no PROXY header");
            }
            try (Socket s = tcp()) {
                send(s, NetFixtures.proxyV2(0, 0, new byte[0]), CONFIG_REQUEST);
                assertTrue(refused(s), mode + ": LOCAL");
            }
            try (Socket s = tcp()) {
                send(s, ascii("PROXY TCP4 192.168.1.5 192.168.0.10 51234 43591\r\n"), CONFIG_REQUEST);
                assertTrue(refused(s), mode + ": a private client");
            }
            try (WebSocketClient c = new WebSocketClient(ws, false)) {
                assertEquals(101, upgrade(c, "/"));
                assertTrue(c.in.read() < 0, mode + ": a WebSocket naming no client");
            }
            try (WebSocketClient c = new WebSocketClient(ws, false)) {
                assertEquals(101, upgrade(c, "/", "CF-Connecting-IP: 10.1.2.3"));
                assertTrue(c.in.read() < 0, mode + ": a WebSocket naming a private client");
            }
            assertNoneAccepted("the world never saw one");
            try (Socket s = tcp()) {
                send(s, ascii("PROXY TCP4 5.6.7.8 192.168.0.10 51234 43591\r\n"), CONFIG_REQUEST);
                assertEquals("5.6.7.8", next(NetEvent.Accepted.class).connection().hostAddress(), mode + ": a public client");
            }
            try (WebSocketClient c = new WebSocketClient(ws, false)) {
                assertEquals(101, upgrade(c, "/", "CF-Connecting-IP: 2a01:4f8:1:2:3:4:5:6"));
                assertEquals("2a01:4f8:1:2:0:0:0:0", next(NetEvent.Accepted.class).connection().hostAddress(), mode);
            }
            assertEquals(java.util.List.of("refusing a connection from 127.0.0.1: no PROXY header (public_clients_only)",
                    "refusing a connection from 127.0.0.1: a PROXY header naming no client (public_clients_only)",
                    "refusing a connection from 127.0.0.1: a PROXY header naming 192.168.1.5, not a public address"
                            + " (public_clients_only)",
                    "refusing a WebSocket from 127.0.0.1: it names no client by cf-connecting-ip (public_clients_only)",
                    "refusing a WebSocket from 127.0.0.1: its cf-connecting-ip header names 10.1.2.3, not a public address"
                            + " (public_clients_only)"), java.util.List.copyOf(lines), mode);
            transport.close();
            events.clear();
        }
        start(ClientAddresses.of("127.0.0.1", "CF-Connecting-IP", "off", true, ""), "/");
        try (Socket s = tcp()) {
            send(s, CONFIG_REQUEST);
            assertEquals("127.0.0.1", next(NetEvent.Accepted.class).connection().hostAddress(),
                    "proxy_protocol off: the game port takes no word, the peer is its client");
        }
    }

    /** bind_address: the ports listen on that address alone. A deliberate deviation (design §2, D-public-clients). */
    @Test
    void a_bound_transport_listens_on_its_address_alone() throws Exception {
        java.net.InetAddress other = null;
        for (java.net.NetworkInterface n : java.util.Collections.list(java.net.NetworkInterface.getNetworkInterfaces())) {
            for (java.net.InetAddress a : java.util.Collections.list(n.getInetAddresses())) {
                if (a instanceof java.net.Inet4Address && !a.isLoopbackAddress() && n.isUp()) {
                    other = a;
                }
            }
        }
        org.junit.jupiter.api.Assumptions.assumeTrue(other != null, "an address other than loopback");
        transport = new SocketTransport(false, line -> {});
        transport.bindTo(java.net.InetAddress.ofLiteral("127.0.0.1"));
        transport.start(0, events::add);
        ws = transport.listen(0, new WebSocketWire(NetFixtures::tls,
                new WebSocketWire.Options("/", java.util.Set.of(), java.util.Set.of())));
        for (int port : new int[] {transport.port(), ws}) {
            try (Socket s = new Socket("127.0.0.1", port)) {
                assertTrue(s.isConnected());
            }
            java.net.InetAddress elsewhere = other;
            org.junit.jupiter.api.Assertions.assertThrows(java.net.ConnectException.class, () -> new Socket(elsewhere, port).close(),
                    "not on " + elsewhere.getHostAddress());
        }
    }

    private Socket tcp(int port) throws IOException {
        Socket s = new Socket("127.0.0.1", port);
        s.setSoTimeout(5_000);
        return s;
    }

    private static int upgrade(WebSocketClient c, String path, String... extra) throws IOException {
        String[] lines = new String[6 + extra.length];
        lines[0] = "GET " + path + " HTTP/1.1";
        lines[1] = "Host: localhost";
        lines[2] = "Upgrade: websocket";
        lines[3] = "Connection: Upgrade";
        lines[4] = "Sec-WebSocket-Key: " + WebSocketClient.key();
        lines[5] = "Sec-WebSocket-Version: 13";
        System.arraycopy(extra, 0, lines, 6, extra.length);
        return c.request(lines);
    }
}
