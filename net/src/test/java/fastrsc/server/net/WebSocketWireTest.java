package fastrsc.server.net;

import static org.junit.jupiter.api.Assertions.assertArrayEquals;
import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertNotNull;
import static org.junit.jupiter.api.Assertions.assertNull;
import static org.junit.jupiter.api.Assertions.assertTrue;

import java.net.Socket;
import java.nio.ByteBuffer;
import java.nio.charset.StandardCharsets;
import java.util.ArrayList;
import java.util.List;
import java.util.concurrent.BlockingQueue;
import java.util.concurrent.LinkedBlockingQueue;
import java.util.concurrent.TimeUnit;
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
        ws = transport.listen(0, new WebSocketWire(NetFixtures::tls));
    }

    @AfterEach
    void stop() {
        transport.close();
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

    /**
     * The logout's {@code writeAndFlush(...).addListener(CLOSE)} (ActionSender.java:1146) on a WebSocket: what was queued
     * before the close, some of it before the upgrade was even answered, arrives whole and in order in binary frames, then
     * a Close of 1000, and the stream ends once the client's Close answers it; plain, over TLS, and deflated. The Close is
     * a deliberate deviation (design §2, D-ws-close).
     */
    @Test
    void a_close_after_writes_sends_what_was_queued_first_then_ends_the_stream() throws Exception {
        for (String how : new String[] {"plain", "tls", "deflate"}) {
            try (WebSocketClient c = new WebSocketClient(ws, how.equals("tls"))) {
                Connection conn = next(NetEvent.Accepted.class).connection();
                java.io.ByteArrayOutputStream expected = new java.io.ByteArrayOutputStream();
                List<byte[]> given = new java.util.concurrent.CopyOnWriteArrayList<>();
                for (int i = 0; i < 300; i++) {
                    byte[] b = new byte[1 + i * 37 % 4000];
                    for (int j = 0; j < b.length; j++) {
                        b[j] = (byte) (i * 31 + j);
                    }
                    if (i % 3 == 0) {
                        byte[] lent = java.util.Arrays.copyOf(b, b.length + 9);
                        conn.write(lent, b.length, given::add);
                    } else {
                        conn.write(b);
                    }
                    expected.write(b, 0, b.length);
                    if (i == 100) {
                        assertEquals(101, c.upgrade(WebSocketClient.key(), how.equals("deflate") ? "permessage-deflate" : null),
                                how);
                    }
                }
                conn.closeAfterWrites();
                java.io.ByteArrayOutputStream got = new java.io.ByteArrayOutputStream();
                WebSocketClient.Frame f;
                while ((f = c.read()).opcode() != 8) {
                    assertEquals(2, f.opcode(), how + ": binary frames, then the Close");
                    got.write(f.payload(), 0, f.payload().length);
                }
                assertArrayEquals(new byte[] {3, (byte) 0xE8}, f.payload(), how);
                c.send(8, f.payload());
                assertNull(c.read(), how + ": the end once the Close is answered");
                assertArrayEquals(expected.toByteArray(), got.toByteArray(), how + ": every byte, in order, then the end");
                assertEquals(how.equals("deflate"), c.deflate, how);
                assertEquals(100, given.size(), how + ": every lent buffer given back");
                next(NetEvent.Closed.class);
            }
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
        int port = transport.listen(0, new WebSocketWire(NetFixtures::tls,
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
        int port = transport.listen(0, new WebSocketWire(NetFixtures::tls,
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

    /**
     * {@code upstream_websocket: false}: an upgrade that does not ask for the bot transport's subprotocol refused, 403 with a line
     * saying why and a close, whatever else it offers; a bot link's taken.
     * A deliberate deviation (design §2, D-ws-bot-links-only).
     */
    @Test
    void a_plain_upgrade_is_refused_where_bot_links_alone_are_taken() throws Exception {
        BlockingQueue<Wire.Link> links = new LinkedBlockingQueue<>();
        transport.botLinks((socket, link, host) -> links.add(link));
        int port = transport.listen(0, new WebSocketWire(NetFixtures::tls,
                new WebSocketWire.Options("/", java.util.Set.of(), java.util.Set.of(), true, true)));
        String key = "Sec-WebSocket-Key: " + WebSocketClient.key();
        for (String[] plain : new String[][] {{"GET / HTTP/1.1", key, "Sec-WebSocket-Version: 13"},
                {"GET / HTTP/1.1", key, "Sec-WebSocket-Version: 13", "Sec-WebSocket-Protocol: binary"},
                {"GET / HTTP/1.1", key, "Sec-WebSocket-Version: 8"}}) {
            try (WebSocketClient c = new WebSocketClient(port, false)) {
                assertEquals(403, c.request(plain), String.join(", ", plain));
                String body = new String(c.in.readAllBytes(), StandardCharsets.US_ASCII);
                assertTrue(body.contains(WebSocketWire.BOT_SUBPROTOCOL), body);
            }
        }
        try (WebSocketClient c = new WebSocketClient(port, false)) {
            assertEquals(101, c.request("GET / HTTP/1.1", "Host: x", "Upgrade: websocket", "Connection: Upgrade", key,
                    "Sec-WebSocket-Version: 13", "Sec-WebSocket-Protocol: " + WebSocketWire.BOT_SUBPROTOCOL));
            assertNotNull(links.poll(10, TimeUnit.SECONDS), "a bot link taken");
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

    /**
     * RFC 6455's protocol errors, each closed with 1002 (§7.4.1): an unmasked frame (§5.1), a continuation with no message
     * begun and a new message inside a fragmented one (§5.4), a reserved opcode (§5.2), a fragmented or long control frame
     * (§5.5), a compressed frame with no extension (§5.2), and a Close whose body is one byte or a status no endpoint sends
     * (§7.4). WebSocket08FrameDecoder's checks, but for the continuation, a deliberate deviation (design §2, D-ws-close).
     */
    @Test
    void a_protocol_error_is_closed_with_1002() throws Exception {
        List<java.util.function.Consumer<WebSocketClient>> errors = List.of(
                c -> send(c, true, 2, CONFIG_REQUEST, false),
                c -> send(c, true, 0, CONFIG_REQUEST, true),
                c -> {
                    send(c, false, 2, new byte[] {0}, true);
                    send(c, true, 2, new byte[] {1, 19}, true);
                },
                c -> send(c, true, 3, CONFIG_REQUEST, true),
                c -> send(c, false, 9, new byte[] {1}, true),
                c -> send(c, true, 9, new byte[126], true),
                c -> {
                    try {
                        c.send(true, 2, CONFIG_REQUEST, true, false, true);
                    } catch (java.io.IOException e) {
                        throw new java.io.UncheckedIOException(e);
                    }
                },
                c -> send(c, true, 8, new byte[] {3}, true),
                c -> send(c, true, 8, WebSocketClient.closeBody(1005, ""), true),
                c -> send(c, true, 8, WebSocketClient.closeBody(999, ""), true),
                c -> send(c, true, 8, WebSocketClient.closeBody(2000, ""), true),
                c -> send(c, true, 8, new byte[] {3, (byte) 0xE8, (byte) 0xC3, 0x28}, true));
        for (int i = 0; i < errors.size(); i++) {
            try (WebSocketClient c = new WebSocketClient(ws, false)) {
                assertEquals(101, c.upgrade(WebSocketClient.key(), null));
                next(NetEvent.Accepted.class);
                errors.get(i).accept(c);
                WebSocketClient.Frame close = c.read();
                assertEquals(8, close.opcode(), "case " + i);
                assertArrayEquals(new byte[] {3, (byte) 0xEA}, close.payload(), "case " + i);
                assertNull(c.read(), "case " + i);
                next(NetEvent.Closed.class);
            }
        }
    }

    /**
     * A message fragmented across continuation frames, as an intermediary may split one (RFC 6455 §5.4), is read as one,
     * a ping between its fragments answered (§5.5); a fragmented text message is echoed whole. Upstream's handler throws
     * at the continuation (WebSocketFrameHandler.java:35-38): a deliberate deviation (design §2, D-ws-close).
     */
    @Test
    void a_fragmented_message_is_read_as_one_with_control_frames_between() throws Exception {
        try (WebSocketClient c = new WebSocketClient(ws, false)) {
            assertEquals(101, c.upgrade(WebSocketClient.key(), null));
            next(NetEvent.Accepted.class);
            byte[] all = concat(CONFIG_REQUEST, PACKET);
            c.send(false, 2, java.util.Arrays.copyOfRange(all, 0, 2), true, false, false);
            c.send(9, new byte[] {9});
            WebSocketClient.Frame pong = c.read();
            assertEquals(10, pong.opcode());
            assertArrayEquals(new byte[] {9}, pong.payload());
            c.send(false, 0, java.util.Arrays.copyOfRange(all, 2, 5), true, false, false);
            c.send(true, 0, java.util.Arrays.copyOfRange(all, 5, all.length), true, false, false);
            assertEquals("19 [] 3", describe(next(NetEvent.Read.class).frame()));
            assertEquals("45 [7, 8] 5", describe(next(NetEvent.Read.class).frame()));
            c.send(false, 1, "hé".getBytes(StandardCharsets.UTF_8), true, false, false);
            c.send(true, 0, "llo".getBytes(StandardCharsets.UTF_8), true, false, false);
            WebSocketClient.Frame text = c.read();
            assertEquals(1, text.opcode());
            assertEquals("HÉLLO", new String(text.payload(), StandardCharsets.UTF_8));
        }
        // permessage-deflate: the message compressed once, split anywhere, RSV1 on its first frame alone (RFC 7692 §6.1).
        try (WebSocketClient c = new WebSocketClient(ws, false)) {
            assertEquals(101, c.upgrade(WebSocketClient.key(), "permessage-deflate"));
            next(NetEvent.Accepted.class);
            byte[] z = c.deflated(concat(CONFIG_REQUEST, PACKET));
            c.send(false, 2, java.util.Arrays.copyOfRange(z, 0, 3), true, false, true);
            c.send(true, 0, java.util.Arrays.copyOfRange(z, 3, z.length), true, false, false);
            assertEquals("19 [] 3", describe(next(NetEvent.Read.class).frame()));
            assertEquals("45 [7, 8] 5", describe(next(NetEvent.Read.class).frame()));
        }
    }

    /**
     * A server's close sends a Close of 1000 and waits for the client's (RFC 6455 §7.1.1); a client that never answers has
     * its socket closed {@link WebSocketWire#CLOSE_WAIT_MS} on, where Netty's {@code channel.close()} drops TCP with no
     * Close: a deliberate deviation (design §2, D-ws-close).
     */
    @Test
    void a_close_the_client_never_answers_ends_at_the_close_wait() throws Exception {
        try (WebSocketClient c = new WebSocketClient(ws, false)) {
            assertEquals(101, c.upgrade(WebSocketClient.key(), null));
            Connection conn = next(NetEvent.Accepted.class).connection();
            // Accepted comes at the accept, and the 101 before the server's reader holds the link: its Pong is the sign
            // the upgrade is done on its side, else the close is one before the upgrade, which sends no Close.
            c.send(9, new byte[] {1});
            assertEquals(10, c.read().opcode());
            long start = System.nanoTime();
            conn.close();
            WebSocketClient.Frame close = c.read();
            assertEquals(8, close.opcode());
            assertArrayEquals(new byte[] {3, (byte) 0xE8}, close.payload());
            c.send(2, CONFIG_REQUEST);
            assertNull(c.read(), "nothing more, data after the Close dropped");
            long ms = TimeUnit.NANOSECONDS.toMillis(System.nanoTime() - start);
            assertTrue(ms >= WebSocketWire.CLOSE_WAIT_MS - 100 && ms < WebSocketWire.CLOSE_WAIT_MS + 3000, ms + " ms");
            next(NetEvent.Closed.class);
        }
    }

    /** {@code server_max_window_bits} under 15 declines the offer, which Netty grants and then fails. D-ws-close. */
    @Test
    void a_server_window_under_15_declines_the_offer() throws Exception {
        try (WebSocketClient c = new WebSocketClient(ws, false)) {
            assertEquals(101, c.upgrade(WebSocketClient.key(), "permessage-deflate; server_max_window_bits=10"));
            assertFalse(c.response.contains("sec-websocket-extensions"), c.response);
        }
        try (WebSocketClient c = new WebSocketClient(ws, false)) {
            assertEquals(101, c.upgrade(WebSocketClient.key(), "permessage-deflate; server_max_window_bits=15"));
            assertTrue(c.response.contains("sec-websocket-extensions: permessage-deflate\r\n"), c.response);
        }
    }

    /**
     * A bot link keeps to RFC 6455 with none of upstream's leniency (docs/bot-transport.md §3.1): its upgrade needs version
     * 13, {@code Host}, {@code Upgrade}, {@code Connection} and a 16-byte key; a text message closes it with 1003, a frame
     * past the limit with 1009, a Close with a reason not in UTF-8 with 1007; and its server's close sends the status
     * given. A deliberate deviation (design §2, D-bot-transport).
     */
    @Test
    void a_bot_link_keeps_to_the_rfc() throws Exception {
        BlockingQueue<Wire.Link> links = new LinkedBlockingQueue<>();
        transport.botLinks((socket, link, host) -> links.add(link));
        int port = transport.listen(0, new WebSocketWire(NetFixtures::tls,
                new WebSocketWire.Options("/", java.util.Set.of(), java.util.Set.of(), true)));
        String key = "Sec-WebSocket-Key: " + WebSocketClient.key();
        String bot = "Sec-WebSocket-Protocol: " + WebSocketWire.BOT_SUBPROTOCOL;
        String[][] refused = {
                {"426", "GET / HTTP/1.1", "Host: x", "Upgrade: websocket", "Connection: Upgrade", key, "Sec-WebSocket-Version: 8", bot},
                {"400", "GET / HTTP/1.1", "Upgrade: websocket", "Connection: Upgrade", key, "Sec-WebSocket-Version: 13", bot},
                {"400", "GET / HTTP/1.1", "Host: x", "Connection: Upgrade", key, "Sec-WebSocket-Version: 13", bot},
                {"400", "GET / HTTP/1.1", "Host: x", "Upgrade: websocket", key, "Sec-WebSocket-Version: 13", bot},
                {"400", "GET / HTTP/1.1", "Host: x", "Upgrade: websocket", "Connection: Upgrade", "Sec-WebSocket-Key: c2hvcnQ=",
                        "Sec-WebSocket-Version: 13", bot}};
        for (String[] r : refused) {
            try (WebSocketClient c = new WebSocketClient(port, false)) {
                assertEquals(Integer.parseInt(r[0]), c.request(java.util.Arrays.copyOfRange(r, 1, r.length)), r[r.length - 2]);
            }
        }
        record Case(java.util.function.Consumer<WebSocketClient> send, int status) {}
        List<Case> cases = List.of(
                new Case(c -> send(c, true, 1, "hi".getBytes(StandardCharsets.UTF_8), true), WebSocketWire.UNSUPPORTED_DATA),
                new Case(c -> send(c, true, 2, new byte[70_000], true), WebSocketWire.TOO_BIG),
                new Case(c -> send(c, true, 8, new byte[] {3, (byte) 0xE8, (byte) 0xC3, 0x28}, true), WebSocketWire.INVALID_PAYLOAD));
        for (Case k : cases) {
            try (WebSocketClient c = new WebSocketClient(port, false)) {
                assertEquals(101, c.request("GET / HTTP/1.1", "Host: x", "Upgrade: websocket", "Connection: Upgrade", key,
                        "Sec-WebSocket-Version: 13", bot));
                Wire.Link link = links.poll(10, TimeUnit.SECONDS);
                assertNotNull(link);
                Thread reader = Thread.ofVirtual().start(() -> {
                    try {
                        var _ = link.read(new byte[100]);
                    } catch (java.io.IOException e) {
                        // ended
                    }
                });
                k.send().accept(c);
                WebSocketClient.Frame close = c.read();
                assertEquals(8, close.opcode());
                assertArrayEquals(WebSocketClient.closeBody(k.status(), ""), close.payload(), "status " + k.status());
                reader.join(10_000);
            }
        }
        try (WebSocketClient c = new WebSocketClient(port, false)) {
            assertEquals(101, c.request("GET / HTTP/1.1", "Host: x", "Upgrade: websocket", "Connection: Upgrade", key,
                    "Sec-WebSocket-Version: 13", bot));
            Wire.Link link = links.poll(10, TimeUnit.SECONDS);
            assertNotNull(link);
            assertTrue(link.close(WebSocketWire.GOING_AWAY));
            WebSocketClient.Frame close = c.read();
            assertArrayEquals(WebSocketClient.closeBody(WebSocketWire.GOING_AWAY, ""), close.payload());
        }
    }

    /**
     * A bot link is granted {@code permessage-deflate} alone, never {@code deflate-frame}, while a permit is free: its
     * messages compressed in one context, what its client compresses read; past the permits its upgrade grants none. A
     * link's permit is given back when it stops deflating, its later messages sent with RSV1 clear, or when it ends; with
     * no permits a bot link is granted none.
     * A deliberate deviation (design §2, D-browser-link).
     */
    @Test
    void a_bot_link_is_granted_permessage_deflate_while_a_permit_is_free() throws Exception {
        BlockingQueue<Wire.Link> links = new LinkedBlockingQueue<>();
        transport.botLinks((socket, link, host) -> links.add(link));
        java.util.concurrent.Semaphore permits = new java.util.concurrent.Semaphore(1);
        int port = transport.listen(0, new WebSocketWire(NetFixtures::tls,
                new WebSocketWire.Options("/", java.util.Set.of(), java.util.Set.of(), true, false, permits)));
        String offer = "x-webkit-deflate-frame, permessage-deflate; client_max_window_bits";
        byte[] reply = "the same bytes, twice, so the second is mostly a back reference".getBytes(StandardCharsets.US_ASCII);
        try (WebSocketClient a = botClient(port, offer); WebSocketClient b = botClient(port, offer)) {
            assertTrue(a.response.contains("sec-websocket-extensions: permessage-deflate\r\n"), a.response);
            assertFalse(b.response.contains("sec-websocket-extensions"), b.response);
            Wire.Link la = links.poll(10, TimeUnit.SECONDS);
            assertNotNull(la);
            assertNotNull(links.poll(10, TimeUnit.SECONDS));
            int[] sizes = new int[2];
            for (int i = 0; i < 2; i++) {
                la.write(reply);
                la.flush();
                WebSocketClient.Frame f = a.read();
                assertTrue(f.compressed());
                assertArrayEquals(reply, f.payload());
                sizes[i] = f.wireLength();
            }
            assertTrue(sizes[1] < sizes[0] / 2, "the second message refers back to the first: " + sizes[0] + ", " + sizes[1]);
            a.deflate = true;
            a.send(2, PACKET);
            byte[] got = new byte[PACKET.length];
            assertEquals(PACKET.length, la.read(got));
            assertArrayEquals(PACKET, got);
            la.stopDeflating();
            la.write(reply);
            la.flush();
            WebSocketClient.Frame plain = a.read();
            assertFalse(plain.compressed());
            assertArrayEquals(reply, plain.payload());
            a.send(2, PACKET);
            assertEquals(PACKET.length, la.read(got));
            assertArrayEquals(PACKET, got);
        }
        Wire.Link lc;
        try (WebSocketClient c = botClient(port, offer)) {
            assertTrue(c.response.contains("sec-websocket-extensions: permessage-deflate\r\n"), "the stopped link's permit back: " + c.response);
            lc = links.poll(10, TimeUnit.SECONDS);
            assertNotNull(lc);
        }
        assertEquals(-1, lc.read(new byte[10]));
        assertEquals(1, permits.availablePermits(), "the ended link's permit back");
        int none = transport.listen(0, new WebSocketWire(NetFixtures::tls,
                new WebSocketWire.Options("/", java.util.Set.of(), java.util.Set.of(), true, false, null)));
        try (WebSocketClient d = botClient(none, offer)) {
            assertFalse(d.response.contains("sec-websocket-extensions"), d.response);
        }
    }

    private static WebSocketClient botClient(int port, String extensions) throws Exception {
        WebSocketClient c = new WebSocketClient(port, false);
        assertEquals(101, c.request("GET / HTTP/1.1", "Host: x", "Upgrade: websocket", "Connection: Upgrade",
                "Sec-WebSocket-Key: " + WebSocketClient.key(), "Sec-WebSocket-Version: 13",
                "Sec-WebSocket-Protocol: " + WebSocketWire.BOT_SUBPROTOCOL, "Sec-WebSocket-Extensions: " + extensions));
        return c;
    }

    private static void send(WebSocketClient c, boolean fin, int opcode, byte[] payload, boolean masked) {
        try {
            c.send(fin, opcode, payload, masked, false, false);
        } catch (java.io.IOException e) {
            throw new java.io.UncheckedIOException(e);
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
        int port = transport.listen(0, new WebSocketWire(NetFixtures::tls, 300));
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
