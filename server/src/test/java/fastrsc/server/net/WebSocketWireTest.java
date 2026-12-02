package fastrsc.server.net;

import static org.junit.jupiter.api.Assertions.assertArrayEquals;
import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertNotNull;
import static org.junit.jupiter.api.Assertions.assertNull;
import static org.junit.jupiter.api.Assertions.assertTrue;

import java.io.InputStream;
import java.net.Socket;
import java.nio.ByteBuffer;
import java.nio.charset.StandardCharsets;
import java.util.ArrayList;
import java.util.List;
import java.util.concurrent.BlockingQueue;
import java.util.concurrent.LinkedBlockingQueue;
import java.util.concurrent.TimeUnit;
import javax.net.ssl.SSLContext;
import org.junit.jupiter.api.AfterEach;
import org.junit.jupiter.api.BeforeEach;
import org.junit.jupiter.api.Test;

/**
 * The WebSocket port as upstream's pipeline serves it (net/RSCMultiPortDecoder.java:54-67): the upgrade and its
 * refusals, binary frames as a stream, one frame per flush, the text echo, ping and close, compression, and TLS on the
 * same port; nothing above the wire tells a WebSocket connection's frames from a TCP one's.
 */
class WebSocketWireTest {

    private static final byte[] CONFIG_REQUEST = {0, 1, 19};
    private static final byte[] PACKET = {0, 3, 45, 7, 8};

    private SocketTransport transport;
    private int ws;
    private final BlockingQueue<NetEvent> events = new LinkedBlockingQueue<>();

    @BeforeEach
    void start() throws Exception {
        transport = new SocketTransport(false, line -> {});
        transport.start(0, events::add);
        ws = transport.listen(0, new WebSocketWire(WebSocketWireTest::tls));
    }

    @AfterEach
    void stop() {
        transport.close();
    }

    static SSLContext tls() {
        try (InputStream cert = WebSocketWireTest.class.getResourceAsStream("cert.pem");
                InputStream key = WebSocketWireTest.class.getResourceAsStream("key.pem")) {
            return Tls.context(cert.readAllBytes(), key.readAllBytes());
        } catch (Exception e) {
            throw new IllegalStateException(e);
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

    @Test
    void the_upgrade_is_answered_as_netty_answers_it() throws Exception {
        try (WebSocketClient c = new WebSocketClient(ws, false)) {
            String key = "dGhlIHNhbXBsZSBub25jZQ==";
            assertEquals(101, c.upgrade(key, null));
            assertTrue(c.response.contains("sec-websocket-accept: s3pPLMBiTxaQ9kYGzzhZRbK+xOo=\r\n"), c.response);
            assertTrue(c.response.contains("sec-websocket-protocol: binary\r\n"), c.response);
            assertTrue(c.response.contains("upgrade: websocket\r\n"), c.response);
        }
    }

    @Test
    void a_request_that_is_no_upgrade_is_refused_and_closed() throws Exception {
        try (WebSocketClient c = new WebSocketClient(ws, false)) {
            assertEquals(200, c.request("GET /index.html HTTP/1.1", "Host: localhost"));
            assertEquals(-1, c.in.read());
        }
        try (WebSocketClient c = new WebSocketClient(ws, false)) {
            assertEquals(403, c.request("POST / HTTP/1.1", "Sec-WebSocket-Key: " + WebSocketClient.key(), "Sec-WebSocket-Version: 13"));
            assertEquals(-1, c.in.read());
        }
        try (WebSocketClient c = new WebSocketClient(ws, false)) {
            assertEquals(426, c.request("GET / HTTP/1.1", "Sec-WebSocket-Key: " + WebSocketClient.key(), "Sec-WebSocket-Version: 12"));
            assertTrue(c.response.contains("sec-websocket-version: 13"), c.response);
        }
        try (WebSocketClient c = new WebSocketClient(ws, false)) {
            assertEquals(400, c.request("GET / HTTP/1.1", "Sec-WebSocket-Version: 13"));
        }
        // The path is matched ignoring case (HttpRequestHandler.java:19).
        try (WebSocketClient c = new WebSocketClient(ws, false)) {
            assertEquals(101, c.request("GET / HTTP/1.1", "Sec-WebSocket-Key: " + WebSocketClient.key(), "Sec-WebSocket-Version: 13"));
            assertFalse(c.response.contains("sec-websocket-protocol"), "no subprotocol offered, none selected");
        }
    }

    /**
     * {@code ws_server_path}: the upgrade on the path set, any case, and {@code /} then answered as upstream answers any
     * other path. A deliberate deviation (design §2, D-ws-server-path).
     */
    @Test
    void the_upgrade_is_served_on_the_path_set_alone() throws Exception {
        int port = transport.listen(0, new WebSocketWire(WebSocketWireTest::tls,
                new WebSocketWire.Options("/ws/1001", java.util.Set.of(), java.util.Set.of())));
        try (WebSocketClient c = new WebSocketClient(port, false)) {
            assertEquals(101, c.request("GET /WS/1001 HTTP/1.1", "Sec-WebSocket-Key: " + WebSocketClient.key(), "Sec-WebSocket-Version: 13"));
            next(NetEvent.Accepted.class);
        }
        for (String other : new String[] {"/", "/ws/1001/", "/ws/1001?x=1", "/ws/1002"}) {
            try (WebSocketClient c = new WebSocketClient(port, false)) {
                assertEquals(200, c.request("GET " + other + " HTTP/1.1", "Sec-WebSocket-Key: " + WebSocketClient.key(),
                        "Sec-WebSocket-Version: 13"), other);
                assertTrue(c.in.read() < 0, other + " closes");
            }
        }
    }

    /**
     * {@code ws_origins}: a browser's upgrade from a page of another origin refused, 403 and a close, one naming none taken.
     * A deliberate deviation (design §2, D-ws-origins).
     */
    @Test
    void the_upgrade_is_refused_from_an_origin_not_listed() throws Exception {
        int port = transport.listen(0, new WebSocketWire(WebSocketWireTest::tls,
                new WebSocketWire.Options("/", java.util.Set.of(), java.util.Set.of("https://Play.Example.org"))));
        for (String[] t : new String[][] {{"https://play.example.org", "101"}, {"https://evil.example", "403"}, {null, "101"}}) {
            try (WebSocketClient c = new WebSocketClient(port, false)) {
                int status = t[0] == null
                        ? c.request("GET / HTTP/1.1", "Sec-WebSocket-Key: " + WebSocketClient.key(), "Sec-WebSocket-Version: 13")
                        : c.request("GET / HTTP/1.1", "Origin: " + t[0], "Sec-WebSocket-Key: " + WebSocketClient.key(),
                                "Sec-WebSocket-Version: 13");
                assertEquals(Integer.parseInt(t[1]), status, String.valueOf(t[0]));
                if (status == 403) {
                    assertTrue(c.in.read() < 0, "closed");
                }
            }
        }
    }

    /** The same frames over TCP and over WebSocket, the latter split across frames anyhow; and the same bytes back. */
    @Test
    void binary_frames_carry_the_stream_and_a_flush_goes_as_one_frame() throws Exception {
        byte[] reply = new byte[300];
        for (int i = 0; i < reply.length; i++) {
            reply[i] = (byte) i;
        }
        List<String> tcpFrames = new ArrayList<>();
        try (Socket s = new Socket("127.0.0.1", transport.port())) {
            s.setSoTimeout(10_000);
            Connection conn = next(NetEvent.Accepted.class).connection();
            assertFalse(conn.webSocket());
            s.getOutputStream().write(concat(CONFIG_REQUEST, PACKET));
            tcpFrames.add(describe(next(NetEvent.Read.class).frame()));
            tcpFrames.add(describe(next(NetEvent.Read.class).frame()));
            conn.write(reply);
            assertArrayEquals(reply, s.getInputStream().readNBytes(reply.length));
        }
        List<String> wsFrames = new ArrayList<>();
        try (WebSocketClient c = new WebSocketClient(ws, false)) {
            assertEquals(101, c.upgrade(WebSocketClient.key(), null));
            Connection conn = next(NetEvent.Accepted.class).connection();
            assertTrue(conn.webSocket());
            byte[] all = concat(CONFIG_REQUEST, PACKET);
            c.send(2, new byte[] {all[0]});
            c.send(2, java.util.Arrays.copyOfRange(all, 1, 4));
            c.send(2, java.util.Arrays.copyOfRange(all, 4, all.length));
            wsFrames.add(describe(next(NetEvent.Read.class).frame()));
            wsFrames.add(describe(next(NetEvent.Read.class).frame()));
            conn.write(reply);
            WebSocketClient.Frame f = c.read();
            assertEquals(2, f.opcode());
            assertArrayEquals(reply, f.payload());
        }
        assertEquals(tcpFrames, wsFrames);
        assertEquals(List.of("19 [] 3", "45 [7, 8] 5"), wsFrames);
    }

    @Test
    void pings_are_answered_text_is_echoed_and_a_close_is_echoed_and_closes() throws Exception {
        try (WebSocketClient c = new WebSocketClient(ws, false)) {
            assertEquals(101, c.upgrade(WebSocketClient.key(), null));
            next(NetEvent.Accepted.class);
            c.send(9, new byte[] {1, 2, 3});
            WebSocketClient.Frame pong = c.read();
            assertEquals(10, pong.opcode());
            assertArrayEquals(new byte[] {1, 2, 3}, pong.payload());
            c.send(1, "héllo, world".getBytes(StandardCharsets.UTF_8));
            WebSocketClient.Frame text = c.read();
            assertEquals(1, text.opcode());
            assertEquals("HÉLLO, WORLD", new String(text.payload(), StandardCharsets.UTF_8));
            c.send(8, ByteBuffer.allocate(2).putShort((short) 1000).array());
            WebSocketClient.Frame close = c.read();
            assertEquals(8, close.opcode());
            assertArrayEquals(new byte[] {3, (byte) 0xE8}, close.payload());
            assertNull(c.read());
            next(NetEvent.Closed.class);
        }
    }

    @Test
    void an_unmasked_or_continuation_frame_closes_the_connection() throws Exception {
        try (WebSocketClient c = new WebSocketClient(ws, false)) {
            assertEquals(101, c.upgrade(WebSocketClient.key(), null));
            next(NetEvent.Accepted.class);
            c.send(2, CONFIG_REQUEST, false, false);
            WebSocketClient.Frame close = c.read();
            assertEquals(8, close.opcode());
            assertArrayEquals(new byte[] {3, (byte) 0xEA}, close.payload());
            next(NetEvent.Closed.class);
        }
        try (WebSocketClient c = new WebSocketClient(ws, false)) {
            assertEquals(101, c.upgrade(WebSocketClient.key(), null));
            next(NetEvent.Accepted.class);
            c.send(0, CONFIG_REQUEST);
            assertNull(c.read());
            next(NetEvent.Closed.class);
        }
    }

    @Test
    void permessage_deflate_is_granted_and_keeps_its_context_both_ways() throws Exception {
        try (WebSocketClient c = new WebSocketClient(ws, false)) {
            assertEquals(101, c.upgrade(WebSocketClient.key(), "permessage-deflate; client_max_window_bits, x-webkit-deflate-frame"));
            assertTrue(c.response.contains("sec-websocket-extensions: permessage-deflate\r\n"), c.response);
            Connection conn = next(NetEvent.Accepted.class).connection();
            c.send(2, CONFIG_REQUEST);
            c.send(2, PACKET);
            assertEquals("19 [] 3", describe(next(NetEvent.Read.class).frame()));
            assertEquals("45 [7, 8] 5", describe(next(NetEvent.Read.class).frame()));
            byte[] reply = "the same bytes, twice, so the second is mostly a back reference".getBytes(StandardCharsets.US_ASCII);
            for (int i = 0; i < 2; i++) {
                conn.write(reply);
                WebSocketClient.Frame f = c.read();
                assertTrue(f.compressed());
                assertArrayEquals(reply, f.payload());
            }
        }
        // An unknown parameter declines the offer, and the next offer is taken.
        try (WebSocketClient c = new WebSocketClient(ws, false)) {
            assertEquals(101, c.upgrade(WebSocketClient.key(), "permessage-deflate; server_no_context_takeover, deflate-frame"));
            assertTrue(c.response.contains("sec-websocket-extensions: deflate-frame\r\n"), c.response);
        }
    }

    @Test
    void tls_and_plain_share_the_port() throws Exception {
        for (boolean tls : new boolean[] {true, false}) {
            try (WebSocketClient c = new WebSocketClient(ws, tls)) {
                assertEquals(101, c.upgrade(WebSocketClient.key(), null));
                Connection conn = next(NetEvent.Accepted.class).connection();
                c.send(2, concat(CONFIG_REQUEST, PACKET));
                assertEquals("19 [] 3", describe(next(NetEvent.Read.class).frame()));
                assertEquals("45 [7, 8] 5", describe(next(NetEvent.Read.class).frame()));
                conn.write(PACKET);
                assertArrayEquals(PACKET, c.read().payload());
            }
            next(NetEvent.Closed.class);
        }
    }

    /**
     * A TLS record's first five bytes and nothing more: the handshake's deadline (SslHandler's 10 s, here shortened) closes
     * the connection, as Netty's handshake timeout closes the channel.
     */
    @Test
    void a_tls_handshake_that_never_finishes_is_closed_at_its_deadline() throws Exception {
        int port = transport.listen(0, new WebSocketWire(WebSocketWireTest::tls, 300));
        try (Socket s = new Socket("127.0.0.1", port)) {
            s.setSoTimeout(10_000);
            next(NetEvent.Accepted.class);
            s.getOutputStream().write(new byte[] {22, 3, 1, 0, 50});
            s.getOutputStream().flush();
            long start = System.nanoTime();
            next(NetEvent.Closed.class);
            assertTrue(System.nanoTime() - start >= TimeUnit.MILLISECONDS.toNanos(250), "not before the deadline");
            assertEquals(-1, s.getInputStream().read());
        }
    }

    /**
     * A connection the filter refuses is closed at once, as channelRegistered closes it (RSCConnectionHandler.java:129-133),
     * though its upgrade has not come.
     */
    @Test
    void a_close_before_the_upgrade_ends_the_connection_at_once() throws Exception {
        try (Socket s = new Socket("127.0.0.1", ws)) {
            s.setSoTimeout(10_000);
            Connection conn = next(NetEvent.Accepted.class).connection();
            s.getOutputStream().write("GET / HTTP/1.1\r\n".getBytes(StandardCharsets.US_ASCII));
            s.getOutputStream().flush();
            conn.close();
            assertEquals(-1, s.getInputStream().read());
            next(NetEvent.Closed.class);
        }
    }

    private static String describe(Frame f) {
        return f.opcode() + " " + java.util.Arrays.toString(f.payload()) + " " + f.wireBytes();
    }

    private static byte[] concat(byte[] a, byte[] b) {
        byte[] c = java.util.Arrays.copyOf(a, a.length + b.length);
        System.arraycopy(b, 0, c, a.length, b.length);
        return c;
    }
}
