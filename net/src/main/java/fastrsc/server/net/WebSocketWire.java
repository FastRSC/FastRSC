package fastrsc.server.net;

import java.io.ByteArrayInputStream;
import java.io.ByteArrayOutputStream;
import java.io.IOException;
import java.io.InputStream;
import java.io.OutputStream;
import java.io.SequenceInputStream;
import java.net.Socket;
import java.nio.ByteBuffer;
import java.nio.CharBuffer;
import java.nio.charset.CharacterCodingException;
import java.nio.charset.CodingErrorAction;
import java.nio.charset.StandardCharsets;
import java.security.MessageDigest;
import java.security.NoSuchAlgorithmException;
import java.util.ArrayList;
import java.util.Base64;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Locale;
import java.util.Map;
import java.util.function.Supplier;
import java.util.zip.DataFormatException;
import java.util.zip.Deflater;
import java.util.zip.Inflater;
import javax.net.ssl.SSLContext;
import javax.net.ssl.SSLSocket;

/**
 * The WebSocket port's wire, as upstream's pipeline serves it (net/RSCMultiPortDecoder.java:54-67, Netty 4.1.33):
 *
 * <ul>
 *   <li>TLS where the first five bytes are a TLS record, else plain, on the one port ({@code OptionalSslHandler});
 *   <li>the HTTP upgrade on {@code /}, any case ({@code HttpRequestHandler}, {@code WebSocketServerProtocolHandler("/",
 *       "binary", true)}), or on the path {@code ws_server_path} names, for a proxy that routes by path and cannot rewrite
 *       it, a deliberate deviation (design §2, D-ws-server-path);
 *   <li>any {@code Origin}, or with {@code ws_origins} set, a browser's from those alone,
 *       a deliberate deviation (design §2, D-ws-origins);
 *   <li>{@code permessage-deflate} or {@code deflate-frame}, whichever the client offers first
 *       ({@code WebSocketServerCompressionHandler}); to a bot link {@code permessage-deflate} alone, while the links
 *       holding a compressor are fewer than {@link Options#botDeflates}'s permits, and only until its own zstd is
 *       granted ({@link Link#stopDeflating}), a deliberate deviation (design §2, D-browser-link);
 *   <li>a binary frame's payload into the stream, frame and message boundaries carrying nothing; a text message echoed
 *       upper-cased ({@code WebSocketFrameHandler}, net/WebSocketFrameHandler.java:27-39);
 *   <li>pings answered, a close echoed and the connection closed.
 * </ul>
 *
 * <p>Where Netty's pipeline breaks RFC 6455 and RFC 7692, the wire keeps to them,
 * a deliberate deviation (design §2, D-ws-close):
 * a server's close sends a Close frame and waits {@link #CLOSE_WAIT_MS} for the peer's before the socket closes, where
 * Netty's {@code channel.close()} drops TCP with none; a message fragmented across continuation frames is read as one,
 * where upstream's handler throws at the continuation (WebSocketFrameHandler.java:35-38) and an intermediary may fragment
 * a message as it likes (RFC 6455 §5.4); and {@code server_max_window_bits} under 15 is declined, which Netty grants and
 * then fails at the first frame without JZlib.
 *
 * <p>A bot link ({@link #BOT_SUBPROTOCOL}) is fastrsc's own wire, and keeps to the RFCs strictly:
 * version 13 alone, {@code Upgrade} and {@code Connection} checked, a key of 16 bytes; a text frame closes it with 1003,
 * a frame past the limit with 1009 (docs/bot-transport.md §3.1). With {@code upstream_websocket: false} it is the port's one
 * wire: any other upgrade is refused, a deliberate deviation (design §2, D-ws-bot-links-only).
 *
 * <p>Outbound, one binary frame per flush: upstream sends one per packet (net/RSCProtocolWebEncoder.java:16-20), and both
 * web clients join frames into one stream, so no client can tell.
 */
public final class WebSocketWire implements Wire {

    /** {@code HttpObjectAggregator(65536)} and the frame decoder's {@code maxFramePayloadLength}. */
    private static final int MAX_LENGTH = 65536;
    /** {@code HttpServerCodec}'s header limits: an initial line of 4096, headers of 8192. */
    private static final int MAX_HEAD = 4096 + 8192;
    private static final String GUID = "258EAFA5-E914-47DA-95CA-C5AB0DC85B11";
    private static final byte[] TAIL = {0, 0, (byte) 0xFF, (byte) 0xFF};

    private static final int CONTINUATION = 0;
    private static final int TEXT = 1;
    private static final int BINARY = 2;
    private static final int CLOSE = 8;
    private static final int PING = 9;
    private static final int PONG = 10;

    /**
     * The bot transport's subprotocol (docs/bot-transport.md §3.1), which names the transport and not its protocol, so a
     * link of another is told so.
     */
    public static final String BOT_SUBPROTOCOL = "fastrsc-bot.1";

    /**
     * A map link's subprotocol (docs/2026-11-24-world-map.md §7.1): the bot transport's framing for a page's live map,
     * which is never a game session. Served wherever {@link #BOT_SUBPROTOCOL} is, held to its rules, with no
     * {@code permessage-deflate}: its frames go as they were made, once for every link of an audience. Plain alone, its
     * socket's channel written by the shards ({@link ChannelLink}): one that came over TLS is refused, 403.
     * A deliberate deviation (design §2, D-map-link).
     */
    public static final String MAP_SUBPROTOCOL = "fastrsc-map.1";

    /** Whether {@code subprotocol} is a link of the bot transport's: a bot link's or a map link's. */
    public static boolean transportLink(String subprotocol) {
        return BOT_SUBPROTOCOL.equals(subprotocol) || MAP_SUBPROTOCOL.equals(subprotocol);
    }

    private final Supplier<SSLContext> tls;

    /** {@code SslHandler}'s default {@code handshakeTimeoutMillis} (Netty 4.1.33). */
    static final long HANDSHAKE_TIMEOUT_MS = 10_000;
    /** How long a Close this side sent waits for the peer's before the socket closes anyway (RFC 6455 §7.1.1). */
    public static final long CLOSE_WAIT_MS = 2_000;

    /** RFC 6455 §7.4.1's status codes this side sends. */
    public static final int NORMAL = 1000;
    public static final int GOING_AWAY = 1001;
    public static final int PROTOCOL_ERROR = 1002;
    public static final int UNSUPPORTED_DATA = 1003;
    public static final int INVALID_PAYLOAD = 1007;
    public static final int TOO_BIG = 1009;
    public static final int INTERNAL_ERROR = 1011;
    private static final java.util.concurrent.ScheduledThreadPoolExecutor DEADLINES = deadlines();

    private static java.util.concurrent.ScheduledThreadPoolExecutor deadlines() {
        java.util.concurrent.ScheduledThreadPoolExecutor e = new java.util.concurrent.ScheduledThreadPoolExecutor(1,
                r -> Thread.ofPlatform().name("tls-handshake-deadlines").daemon().unstarted(r));
        e.setRemoveOnCancelPolicy(true);
        return e;
    }

    private final long handshakeTimeoutMs;
    private final Options options;

    /**
     * What a deployment sets of the upgrade.
     *
     * @param path the request path it is served on, any case; upstream's is {@code /}
     * @param keptHeaders the headers, by lower-case name, each connection keeps for {@link TrustedPeers}; the rest
     *     are let go after the upgrade
     * @param origins the {@code Origin}s, lower case, a browser's upgrade is taken from; none for any
     * @param botTransport the subprotocol {@code fastrsc-bot.1} is offered, its links the bot transport's
     *     (docs/bot-transport.md §3.1), a deliberate deviation (design §2, D-bot-transport)
     * @param botLinksOnly an upgrade that does not ask for {@code fastrsc-bot.1} is refused: the game's own WebSocket wire
     *     is not served ({@code upstream_websocket: false}), a deliberate deviation (design §2, D-ws-bot-links-only)
     * @param botDeflates a permit for each bot link granted {@code permessage-deflate}, held until its compressor is let go
     *     ({@code bot_transport_max_deflate_links}, every port of the transport's sharing one); none, or null, grants it to
     *     no bot link. A deliberate deviation (design §2, D-browser-link).
     */
    public record Options(String path, java.util.Set<String> keptHeaders, java.util.Set<String> origins, boolean botTransport,
            boolean botLinksOnly, java.util.concurrent.Semaphore botDeflates) {

        public static final Options UPSTREAM = new Options("/", java.util.Set.of(), java.util.Set.of());

        public Options(String path, java.util.Set<String> keptHeaders, java.util.Set<String> origins) {
            this(path, keptHeaders, origins, false, false);
        }

        public Options(String path, java.util.Set<String> keptHeaders, java.util.Set<String> origins, boolean botTransport) {
            this(path, keptHeaders, origins, botTransport, false);
        }

        public Options(String path, java.util.Set<String> keptHeaders, java.util.Set<String> origins, boolean botTransport,
                boolean botLinksOnly) {
            this(path, keptHeaders, origins, botTransport, botLinksOnly, null);
        }

        public Options {
            keptHeaders = keptHeaders.stream().map(h -> h.toLowerCase(Locale.ROOT)).collect(java.util.stream.Collectors.toUnmodifiableSet());
            origins = origins.stream().map(o -> o.toLowerCase(Locale.ROOT)).collect(java.util.stream.Collectors.toUnmodifiableSet());
        }
    }

    /** @param tls the TLS context for a connection that opens with a TLS record, read as each connection arrives */
    public WebSocketWire(Supplier<SSLContext> tls) {
        this(tls, HANDSHAKE_TIMEOUT_MS, Options.UPSTREAM);
    }

    public WebSocketWire(Supplier<SSLContext> tls, Options options) {
        this(tls, HANDSHAKE_TIMEOUT_MS, options);
    }

    WebSocketWire(Supplier<SSLContext> tls, long handshakeTimeoutMs) {
        this(tls, handshakeTimeoutMs, Options.UPSTREAM);
    }

    WebSocketWire(Supplier<SSLContext> tls, long handshakeTimeoutMs, Options options) {
        this.tls = tls;
        this.handshakeTimeoutMs = handshakeTimeoutMs;
        this.options = options;
    }

    @Override
    public boolean webSocket() {
        return true;
    }

    @Override
    public Link open(Socket socket) throws IOException {
        InputStream raw = socket.getInputStream();
        byte[] first = raw.readNBytes(5);
        InputStream in;
        OutputStream out;
        boolean overTls = first.length == 5 && isTls(first);
        if (overTls) {
            // SslHandler.isEncrypted: a record's content type, 20 to 23, and major version 3.
            SSLSocket ssl = (SSLSocket) tls.get().getSocketFactory().createSocket(socket, new ByteArrayInputStream(first), true);
            ssl.setUseClientMode(false);
            // SslHandler's handshake timeout, 10 s from its handlerAdded, which OptionalSslHandler's swap at the first five
            // bytes calls (Netty 4.1.33 SslHandler.startHandshakeProcessing, applyHandshakeTimeout): past it the channel
            // closes.
            java.util.concurrent.ScheduledFuture<?> deadline = DEADLINES.schedule(() -> {
                try {
                    socket.close();
                } catch (IOException e) {
                    // already closed
                }
            }, handshakeTimeoutMs, java.util.concurrent.TimeUnit.MILLISECONDS);
            try {
                ssl.startHandshake();
            } finally {
                deadline.cancel(false);
            }
            in = ssl.getInputStream();
            out = ssl.getOutputStream();
        } else {
            in = new SequenceInputStream(new ByteArrayInputStream(first), raw);
            out = socket.getOutputStream();
        }
        Upgrade u = upgrade(in, out, overTls);
        if (u == null) {
            throw new IOException("no WebSocket upgrade");
        }
        if (MAP_SUBPROTOCOL.equals(u.subprotocol)) {
            return ChannelLink.open(socket, u.said, u.subprotocol);
        }
        return new WebSocketLink(socket, in, out, u.deflate, u.said, u.subprotocol);
    }

    private static boolean isTls(byte[] b) {
        int type = b[0] & 0xFF;
        return type >= 20 && type <= 23 && b[1] == 3;
    }

    /** What the handshake settled, and what its request said of the client. */
    private record Upgrade(Deflate deflate, Handshake said, String subprotocol) {}

    /**
     * Reads the request and answers it: 101 and the upgrade, or one of the refusals, after which the connection closes
     * (null). A request past the codec's limits is a bad request, whose URI Netty gives as {@code /bad-request}, so it is
     * answered as any other path is.
     */
    private Upgrade upgrade(InputStream in, OutputStream out, boolean tls) throws IOException {
        List<String> lines = head(in);
        String[] request = lines == null || lines.isEmpty() ? null : lines.get(0).split(" ");
        if (request == null || request.length != 3) {
            respond(out, "HTTP/1.1 200 OK\r\n\r\n");
            return null;
        }
        String method = request[0];
        String uri = request[1];
        String version = request[2];
        // HttpRequestHandler.java:18-28: any other path is a 200 with no body, then a close.
        if (!options.path().equalsIgnoreCase(uri)) {
            respond(out, version + " 200 OK\r\n\r\n");
            return null;
        }
        Map<String, String> headers = new LinkedHashMap<>();
        for (int i = 1; i < lines.size(); i++) {
            int colon = lines.get(i).indexOf(':');
            if (colon > 0) {
                headers.merge(lines.get(i).substring(0, colon).trim().toLowerCase(Locale.ROOT), lines.get(i).substring(colon + 1).trim(),
                        (a, b) -> a + "," + b);
            }
        }
        if (!method.equals("GET")) {
            respond(out, "HTTP/1.1 403 Forbidden\r\ncontent-length: 0\r\n\r\n");
            return null;
        }
        String protocols = headers.get("sec-websocket-protocol");
        String transport = options.botTransport() && protocols != null ? offered(protocols) : null;
        boolean bot = transport != null;
        boolean map = MAP_SUBPROTOCOL.equals(transport);
        if (!bot && options.botLinksOnly()) {
            String message = "this port takes the subprotocols " + BOT_SUBPROTOCOL + " and " + MAP_SUBPROTOCOL + " alone";
            respond(out, "HTTP/1.1 403 Forbidden\r\ncontent-length: " + message.length() + "\r\n\r\n" + message);
            return null;
        }
        if (map && tls) {
            String message = "map links are served plain: through a proxy that ends TLS, or from loopback";
            respond(out, "HTTP/1.1 403 Forbidden\r\ncontent-length: " + message.length() + "\r\n\r\n" + message);
            return null;
        }
        String wsVersion = headers.get("sec-websocket-version");
        if (wsVersion == null || !(wsVersion.equals("13") || !bot && (wsVersion.equals("8") || wsVersion.equals("7")))) {
            respond(out, "HTTP/1.1 426 Upgrade Required\r\nsec-websocket-version: 13\r\ncontent-length: 0\r\n\r\n");
            return null;
        }
        // A browser always names the page it runs on; another client may name none, and could name any.
        String origin = headers.get("origin");
        if (!options.origins().isEmpty() && origin != null && !options.origins().contains(origin.toLowerCase(Locale.ROOT))) {
            respond(out, "HTTP/1.1 403 Forbidden\r\ncontent-length: 0\r\n\r\n");
            return null;
        }
        String key = headers.get("sec-websocket-key");
        String bad = key == null ? "missing key" : bot ? strictRequest(headers, key) : null;
        if (bad != null) {
            String message = "not a WebSocket request: " + bad;
            respond(out, "HTTP/1.1 400 Bad Request\r\ncontent-length: " + message.length() + "\r\n\r\n" + message);
            return null;
        }
        StringBuilder response = new StringBuilder("HTTP/1.1 101 Switching Protocols\r\nupgrade: websocket\r\nconnection: upgrade\r\n");
        response.append("sec-websocket-accept: ").append(accept(key)).append("\r\n");
        String subprotocol = transport;
        if (protocols != null) {
            if (subprotocol == null) {
                for (String p : protocols.split(",")) {
                    if (p.trim().equals("binary")) {
                        subprotocol = "binary";
                        break;
                    }
                }
            }
            if (subprotocol != null) {
                response.append("sec-websocket-protocol: ").append(subprotocol).append("\r\n");
            }
        }
        Deflate deflate = null;
        String extensions = headers.get("sec-websocket-extensions");
        // A browser's bot link has no zstd, and a browser offers permessage-deflate on every WebSocket; a bot link granted
        // zstd lets its compressor go (BotLink's HELLO). A link's compression is about 300 KB off the heap, so the
        // transport holds the links granted it to a count.
        java.util.concurrent.Semaphore permits = bot ? options.botDeflates() : null;
        if (extensions != null && !map && (!bot || permits != null)) {
            for (String offer : extensions.split(",")) {
                Negotiated n = negotiate(offer.trim());
                if (n != null && (!bot || !n.deflate().perFrame)) {
                    if (bot && !permits.tryAcquire()) {
                        break;
                    }
                    response.append("sec-websocket-extensions: ").append(n.header()).append("\r\n");
                    deflate = n.deflate();
                    deflate.permits = bot ? permits : null;
                    break;
                }
            }
        }
        response.append("\r\n");
        try {
            respond(out, response.toString());
        } catch (IOException e) {
            if (deflate != null) {
                deflate.release();
            }
            throw e;
        }
        Map<String, String> kept = new LinkedHashMap<>(headers);
        kept.keySet().retainAll(options.keptHeaders());
        return new Upgrade(deflate,
                new Handshake(tls, headers.get("user-agent"), headers.get("origin"), headers.get("x-forwarded-for"), kept), subprotocol);
    }

    /** The bot transport's subprotocol {@code protocols} offers, a bot link's before a map link's; null for neither. */
    private static String offered(String protocols) {
        String found = null;
        for (String p : protocols.split(",")) {
            String t = p.trim();
            if (t.equals(BOT_SUBPROTOCOL)) {
                return t;
            }
            if (t.equals(MAP_SUBPROTOCOL)) {
                found = t;
            }
        }
        return found;
    }

    /**
     * What RFC 6455 §4.2.1 asks of an opening that upstream's handshaker does not check, for a bot link: a {@code Host},
     * {@code Upgrade: websocket}, a {@code Connection} naming {@code Upgrade}, and a key of 16 bytes in base64; null when
     * it has them, else what is wrong.
     */
    private static String strictRequest(Map<String, String> headers, String key) {
        if (headers.get("host") == null) {
            return "missing host";
        }
        if (!"websocket".equalsIgnoreCase(headers.getOrDefault("upgrade", "").trim())) {
            return "missing upgrade";
        }
        if (java.util.Arrays.stream(headers.getOrDefault("connection", "").split(",")).noneMatch(t -> t.trim().equalsIgnoreCase("upgrade"))) {
            return "missing connection: upgrade";
        }
        try {
            if (Base64.getDecoder().decode(key.trim()).length != 16) {
                return "a key not of 16 bytes";
            }
        } catch (IllegalArgumentException e) {
            return "a key not in base64";
        }
        return null;
    }

    private record Negotiated(String header, Deflate deflate) {}

    /**
     * One offered extension as {@code PerMessageDeflateServerExtensionHandshaker} (level 6, the client's window of 15) and
     * {@code DeflateFrameServerExtensionHandshaker} take it; null when declined. A server window under 15 is declined, as
     * RFC 7692 §7.1.2.1 has a server do with a window it cannot keep to: {@link Deflater} has none smaller, and Netty grants
     * it, then fails the connection at its first compressed frame without JZlib (D-ws-close).
     */
    private static Negotiated negotiate(String offer) {
        String[] parts = offer.split(";");
        String name = parts[0].trim();
        if (name.equals("permessage-deflate")) {
            int serverWindow = 15;
            for (int i = 1; i < parts.length; i++) {
                String[] kv = parts[i].trim().split("=", 2);
                String k = kv[0].trim();
                String v = kv.length > 1 ? kv[1].trim().replace("\"", "") : null;
                switch (k) {
                    case "client_max_window_bits", "client_no_context_takeover" -> {}
                    case "server_max_window_bits" -> {
                        try {
                            serverWindow = Integer.parseInt(v);
                        } catch (NumberFormatException e) {
                            return null;
                        }
                        if (serverWindow != 15) {
                            return null;
                        }
                    }
                    default -> {
                        return null;
                    }
                }
            }
            return new Negotiated("permessage-deflate", new Deflate(false));
        }
        if ((name.equals("x-webkit-deflate-frame") || name.equals("deflate-frame")) && parts.length == 1) {
            return new Negotiated(name, new Deflate(true));
        }
        return null;
    }

    /** The request's head, its lines up to the blank one; null past the codec's limits or at the end of the stream. */
    private static List<String> head(InputStream in) throws IOException {
        ByteArrayOutputStream line = new ByteArrayOutputStream();
        List<String> lines = new ArrayList<>();
        int total = 0;
        while (true) {
            int b = in.read();
            if (b < 0 || ++total > MAX_HEAD) {
                return null;
            }
            if (b == '\n') {
                String s = line.toString(StandardCharsets.ISO_8859_1);
                if (s.endsWith("\r")) {
                    s = s.substring(0, s.length() - 1);
                }
                line.reset();
                if (s.isEmpty()) {
                    if (lines.isEmpty()) {
                        continue;
                    }
                    return lines;
                }
                lines.add(s);
            } else {
                line.write(b);
            }
        }
    }

    private static void respond(OutputStream out, String response) throws IOException {
        out.write(response.getBytes(StandardCharsets.ISO_8859_1));
        out.flush();
    }

    static String accept(String key) {
        try {
            byte[] sha = MessageDigest.getInstance("SHA-1").digest((key + GUID).getBytes(StandardCharsets.US_ASCII));
            return Base64.getEncoder().encodeToString(sha);
        } catch (NoSuchAlgorithmException e) {
            throw new IllegalStateException(e);
        }
    }

    /**
     * The compression a handshake settled, context kept across messages both ways: {@code permessage-deflate}'s a message
     * at a time, its RSV1 on the first frame alone and the flush's tail put back at the message's end (RFC 7692 §7.2.2);
     * {@code deflate-frame}'s a frame at a time. The compressor, about 240 KB off the heap with its window of 2^15, is
     * made at the first message sent and ended, as the decompressor is, once the reader ends; the decompressor's 32 KiB
     * window is made at the first compressed message read.
     */
    private static final class Deflate {
        final boolean perFrame;
        /** Null until the first message, and once let go. Under this object's lock. */
        private Deflater deflater;
        private final Inflater inflater = new Inflater(true);
        /** The messages sent from now go uncompressed, the compressor let go. Under this object's lock. */
        private boolean outOff;
        private boolean released;
        /** The bot links' permit this compressor holds, given back as it goes; null for another link's. */
        java.util.concurrent.Semaphore permits;
        /** What the message being read has inflated to so far. Reader's. */
        int inflated;

        Deflate(boolean perFrame) {
            this.perFrame = perFrame;
        }

        /**
         * Sends every message from now uncompressed, which RFC 7692 §6.1 lets a sender do message by message, and lets
         * the compressor go; what the peer sends is still read either way.
         */
        synchronized void stopCompressing() {
            if (outOff) {
                return;
            }
            outOff = true;
            if (deflater != null) {
                deflater.end();
                deflater = null;
            }
            if (permits != null) {
                permits.release();
                permits = null;
            }
        }

        /** Ends both ways, the native memory freed at once. */
        void release() {
            stopCompressing();
            synchronized (this) {
                if (!released) {
                    released = true;
                    inflater.end();
                }
            }
        }

        /** {@code b}'s message compressed, the flush's tail taken off; null once messages go uncompressed. */
        synchronized byte[] compress(byte[] b, int off, int len) {
            if (outOff) {
                return null;
            }
            if (deflater == null) {
                deflater = new Deflater(6, true);
            }
            deflater.setInput(b, off, len);
            ByteArrayOutputStream out = new ByteArrayOutputStream(len / 2 + 16);
            byte[] buf = new byte[4096];
            int n;
            do {
                n = deflater.deflate(buf, 0, buf.length, Deflater.SYNC_FLUSH);
                out.write(buf, 0, n);
            } while (n == buf.length);
            byte[] c = out.toByteArray();
            // The flush's empty block, which the receiver puts back.
            if (c.length >= 4 && c[c.length - 4] == 0 && c[c.length - 3] == 0 && c[c.length - 2] == -1 && c[c.length - 1] == -1) {
                return java.util.Arrays.copyOf(c, c.length - 4);
            }
            return c;
        }

        /** One frame's bytes of a compressed message, the last with the message's end. */
        synchronized byte[] decompress(byte[] b, boolean last) throws IOException {
            if (released) {
                throw new IOException("the link has ended");
            }
            inflater.setInput(last ? concat(b, TAIL) : b);
            ByteArrayOutputStream out = new ByteArrayOutputStream(b.length * 3 + 16);
            byte[] buf = new byte[4096];
            try {
                while (true) {
                    int n = inflater.inflate(buf);
                    if (n > 0) {
                        out.write(buf, 0, n);
                        inflated += n;
                        // A message inflated past MAX_LENGTH is refused, a deliberate deviation (design §2, U6).
                        if (inflated > MAX_LENGTH) {
                            throw new IOException("a message past " + MAX_LENGTH + " bytes");
                        }
                    } else if (inflater.needsInput() || inflater.finished()) {
                        break;
                    }
                }
            } catch (DataFormatException e) {
                throw new IOException(e);
            }
            if (last) {
                inflated = 0;
            }
            return out.toByteArray();
        }

        private static byte[] concat(byte[] a, byte[] b) {
            byte[] c = java.util.Arrays.copyOf(a, a.length + b.length);
            System.arraycopy(b, 0, c, a.length, b.length);
            return c;
        }
    }

    /**
     * The most of the writer's buffer always kept from one flush to the next: a tick's frames, not a backlog's. A larger
     * one is kept while the flush before needed a quarter of it, a link's steady load: one past this every tick (a bot
     * link's batch) is framed in place without growing the buffer again.
     */
    static final int HELD_KEPT = 64 * 1024;

    /** A frame's header room: 2 bytes, 4 with a 16-bit length, 10 with a 64-bit one. */
    private static final int HEAD = 10;

    /** A writer's buffer: the header's room, then what is held until the flush, which frames it in place. */
    private static final class Held {
        byte[] buf = new byte[HEAD + 4096];
        int end = HEAD;

        synchronized int capacity() {
            return buf.length - HEAD;
        }

        synchronized int size() {
            return end - HEAD;
        }

        synchronized void write(byte[] b, int length) {
            if (end + length > buf.length) {
                buf = java.util.Arrays.copyOf(buf, Math.max(buf.length * 2, end + length));
            }
            System.arraycopy(b, 0, buf, end, length);
            end += length;
        }
    }

    /**
     * Writes the header of an unmasked, final frame of {@code length} bytes just before {@code at} in {@code b}, and
     * returns where it starts: the first byte, then the length in 7 bits, or 126 and 16 bits, or 127 and 64 bits.
     */
    private static int header(byte[] b, int at, int first, int length) {
        if (length < 126) {
            b[at - 1] = (byte) length;
            b[at - 2] = (byte) first;
            return at - 2;
        }
        if (length < 65536) {
            b[at - 1] = (byte) length;
            b[at - 2] = (byte) (length >> 8);
            b[at - 3] = 126;
            b[at - 4] = (byte) first;
            return at - 4;
        }
        long len = length;
        for (int i = 0; i < 8; i++) {
            b[at - 1 - i] = (byte) (len >> (i * 8));
        }
        b[at - 9] = 127;
        b[at - 10] = (byte) first;
        return at - 10;
    }

    /**
     * One unmasked, final binary frame: {@code head}'s first {@code headLength} bytes, then {@code body}'s {@code length}
     * from {@code offset}, whole, as the server sends a message.
     */
    public static byte[] binary(byte[] head, int headLength, byte[] body, int offset, int length) {
        int n = headLength + length;
        int h = n < 126 ? 2 : n < 65536 ? 4 : 10;
        byte[] b = new byte[h + n];
        header(b, h, 0x80 | BINARY, n);
        System.arraycopy(head, 0, b, h, headLength);
        System.arraycopy(body, offset, b, h + headLength, length);
        return b;
    }

    /** {@link #binary(byte[], int, byte[], int, int)} of {@code b}'s first {@code length} bytes. */
    public static byte[] binary(byte[] b, int length) {
        return binary(b, length, b, 0, 0);
    }

    /** A link of {@code socket}'s frames read from {@code in} and written to {@code out}, uncompressed. */
    static WebSocketLink uncompressed(Socket socket, InputStream in, OutputStream out, Handshake said, String subprotocol) {
        return new WebSocketLink(socket, in, out, null, said, subprotocol);
    }

    /** The capacity of the writer's buffer of {@code link}, a WebSocket link; for a test. */
    static int heldCapacity(Link link) {
        return ((WebSocketLink) link).held.capacity();
    }

    /**
     * The frames after the upgrade. The reader answers control frames, so writes are serialized on the output. Once a
     * Close has gone either way no data frame is sent, and data read is dropped (RFC 6455 §5.5.1); the socket closes once
     * both Closes have gone, or {@link #CLOSE_WAIT_MS} after this side's.
     */
    static final class WebSocketLink implements Link {
        final Socket socket;
        final InputStream in;
        final OutputStream out;
        final Deflate deflate;
        /** A bot link: text is refused, and a frame past the limit closes with 1009. */
        final boolean bot;
        /** A binary frame's payload not yet handed to the reader. */
        byte[] pending = new byte[0];
        int pendingAt;
        /** What the writer holds until its flush; a backlog's buffer is let go once it has gone, not kept for good. */
        volatile Held held = new Held();
        /** The size of the last flush's frame, before compression. */
        int lastFlush;
        /** The opcode of the message whose fragments are being read; 0 between messages. Reader's. */
        int message;
        boolean messageCompressed;
        /** A fragmented text message so far. Reader's. */
        ByteArrayOutputStream text;
        final java.util.concurrent.atomic.AtomicBoolean closeSent = new java.util.concurrent.atomic.AtomicBoolean();
        volatile boolean closeRead;

        final Handshake said;
        final String subprotocol;

        WebSocketLink(Socket socket, InputStream in, OutputStream out, Deflate deflate, Handshake said, String subprotocol) {
            this.socket = socket;
            this.in = in;
            this.out = out;
            this.deflate = deflate;
            this.said = said;
            this.subprotocol = subprotocol;
            this.bot = transportLink(subprotocol);
        }

        @Override
        public String subprotocol() {
            return subprotocol;
        }

        @Override
        public Handshake handshake() {
            return said;
        }

        @Override
        public int read(byte[] buf) throws IOException {
            return read(buf, 0, buf.length);
        }

        int read(byte[] buf, int off, int len) throws IOException {
            while (pendingAt >= pending.length) {
                byte[] next;
                try {
                    next = nextBinary();
                } catch (IOException | RuntimeException e) {
                    released();
                    throw e;
                }
                if (next == null) {
                    released();
                    return -1;
                }
                pending = next;
                pendingAt = 0;
            }
            int n = Math.min(len, pending.length - pendingAt);
            System.arraycopy(pending, pendingAt, buf, off, n);
            pendingAt += n;
            return n;
        }

        /**
         * The next binary frame's payload, the control frames and text before it answered; null once the connection is to
         * end, a Close having gone this side's way where the RFC asks for one.
         */
        private byte[] nextBinary() throws IOException {
            while (true) {
                int b0 = in.read();
                if (b0 < 0) {
                    return null;
                }
                int b1 = readByte();
                boolean fin = (b0 & 0x80) != 0;
                int rsv = (b0 >> 4) & 7;
                int opcode = b0 & 0x0F;
                boolean masked = (b1 & 0x80) != 0;
                long length = b1 & 0x7F;
                if (length == 126) {
                    length = readByte() << 8 | readByte();
                } else if (length == 127) {
                    length = 0;
                    for (int i = 0; i < 8; i++) {
                        length = length << 8 | readByte();
                    }
                }
                boolean control = opcode >= 8;
                boolean compressed = (rsv & 4) != 0;
                // WebSocket08FrameDecoder's protocol violations, each answered with a close of 1002; and RFC 6455 §5.4's
                // and RFC 7692 §6.1's for a fragmented message: a continuation with no message begun, a new message
                // before the last ended, RSV1 past a permessage-deflate message's first frame.
                if (!masked || (rsv & 3) != 0 || (compressed && (deflate == null || control
                        || opcode == CONTINUATION && !deflate.perFrame)) || (control && (!fin || length > 125))
                        || (opcode > 2 && opcode < 8) || opcode > 10 || length < 0
                        || opcode == CONTINUATION && message == 0 || (opcode == BINARY || opcode == TEXT) && message != 0) {
                    return fail(PROTOCOL_ERROR);
                }
                if (length > MAX_LENGTH) {
                    return fail(bot ? TOO_BIG : PROTOCOL_ERROR);
                }
                byte[] mask = in.readNBytes(4);
                byte[] payload = in.readNBytes((int) length);
                if (mask.length < 4 || payload.length < length) {
                    return null;
                }
                for (int i = 0; i < payload.length; i++) {
                    payload[i] ^= mask[i & 3];
                }
                if (control) {
                    if (opcode == CLOSE) {
                        return closeRead(payload);
                    }
                    if (opcode == PING && !closeSent.get()) {
                        sendFrame(PONG, ByteBuffer.wrap(payload));
                    }
                    continue;
                }
                if (opcode != CONTINUATION) {
                    message = opcode;
                    messageCompressed = compressed;
                }
                int kind = message;
                if (fin) {
                    message = 0;
                }
                if (deflate != null && (deflate.perFrame ? compressed : messageCompressed)) {
                    payload = deflate.decompress(payload, deflate.perFrame || fin);
                }
                if (closeSent.get()) {
                    continue;
                }
                if (kind == BINARY) {
                    return payload;
                }
                if (bot) {
                    return fail(UNSUPPORTED_DATA);
                }
                if (text == null) {
                    text = new ByteArrayOutputStream();
                }
                text.write(payload, 0, payload.length);
                if (text.size() > MAX_LENGTH) {
                    return fail(PROTOCOL_ERROR);
                }
                if (!fin) {
                    continue;
                }
                byte[] whole = text.toByteArray();
                text = null;
                String t;
                try {
                    t = utf8(whole);
                } catch (CharacterCodingException e) {
                    // Utf8FrameValidator: an invalid text frame closes with 1007.
                    return fail(INVALID_PAYLOAD);
                }
                // WebSocketFrameHandler.java:28-31: the text sent back upper-cased.
                sendFrame(TEXT, StandardCharsets.UTF_8.encode(CharBuffer.wrap(t.toUpperCase(Locale.US))));
            }
        }

        private static String utf8(byte[] b) throws CharacterCodingException {
            return StandardCharsets.UTF_8.newDecoder().onMalformedInput(CodingErrorAction.REPORT)
                    .onUnmappableCharacter(CodingErrorAction.REPORT).decode(ByteBuffer.wrap(b)).toString();
        }

        /**
         * The peer's Close: its body checked as WebSocket08FrameDecoder checks it (no lone byte; no status under 1000, of
         * 1004 to 1006 or of 1012 to 2999; a reason in UTF-8), a bad one closed with 1002; a good one echoed, as the
         * handshaker echoes it, unless this side's went first. The socket then closes.
         */
        private byte[] closeRead(byte[] payload) throws IOException {
            closeRead = true;
            if (payload.length == 1) {
                return fail(PROTOCOL_ERROR);
            }
            if (payload.length >= 2) {
                int status = (payload[0] & 0xFF) << 8 | payload[1] & 0xFF;
                if (status <= 999 || status >= 1004 && status <= 1006 || status >= 1012 && status <= 2999) {
                    return fail(PROTOCOL_ERROR);
                }
                try {
                    utf8(java.util.Arrays.copyOfRange(payload, 2, payload.length));
                } catch (CharacterCodingException e) {
                    // RFC 6455 §7.4.1's 1007 on a bot link; WebSocket08FrameDecoder's protocol violation else.
                    return fail(bot ? INVALID_PAYLOAD : PROTOCOL_ERROR);
                }
            }
            if (closeSent.compareAndSet(false, true)) {
                sendFrame(CLOSE, ByteBuffer.wrap(payload));
            }
            closeQuietly(socket);
            return null;
        }

        /** Closes with {@code status} for what the peer sent, and ends the stream. */
        private byte[] fail(int status) {
            if (closeSent.compareAndSet(false, true)) {
                try {
                    sendFrame(CLOSE, ByteBuffer.allocate(2).putShort(0, (short) status));
                } catch (IOException e) {
                    // the peer is gone already
                }
            }
            return null;
        }

        /** The reader's end, which every link's end comes to once its socket closes: the compression's memory freed. */
        private void released() {
            if (deflate != null) {
                deflate.release();
            }
        }

        @Override
        public void stopDeflating() {
            if (deflate != null) {
                deflate.stopCompressing();
            }
        }

        @Override
        public boolean close(int status) {
            if (closeRead) {
                closeQuietly(socket);
                return true;
            }
            var _ = DEADLINES.schedule(() -> closeQuietly(socket), CLOSE_WAIT_MS, java.util.concurrent.TimeUnit.MILLISECONDS);
            if (!closeSent.compareAndSet(false, true)) {
                return true;
            }
            // A writer blocked on a peer that does not read holds the output: the Close waits behind it, the deadline
            // closing the socket under both.
            Thread.ofVirtual().name("ws-close").start(() -> {
                try {
                    sendFrame(CLOSE, ByteBuffer.allocate(2).putShort(0, (short) status));
                } catch (IOException e) {
                    closeQuietly(socket);
                }
            });
            return true;
        }

        private int readByte() throws IOException {
            int b = in.read();
            if (b < 0) {
                throw new IOException("the stream ended inside a frame header");
            }
            return b;
        }

        /** One unmasked, final frame, a data frame compressed when the handshake settled it. */
        private void sendFrame(int opcode, ByteBuffer payload) throws IOException {
            int length = payload.remaining();
            byte[] p = new byte[HEAD + length];
            payload.get(p, HEAD, length);
            sendFrame(opcode, p, length);
        }

        /**
         * {@link #sendFrame(int, ByteBuffer)} of {@code b}'s {@code length} bytes from {@link #HEAD}, framed in place. A
         * message is compressed under the output's lock: the peer inflates messages in the order they were deflated.
         */
        private void sendFrame(int opcode, byte[] b, int length) throws IOException {
            synchronized (out) {
                int rsv = 0;
                byte[] c = deflate != null && opcode < 8 && length > 0 ? deflate.compress(b, HEAD, length) : null;
                if (c != null) {
                    b = new byte[HEAD + c.length];
                    System.arraycopy(c, 0, b, HEAD, c.length);
                    length = c.length;
                    rsv = 0x40;
                }
                int start = header(b, HEAD, 0x80 | rsv | opcode, length);
                out.write(b, start, HEAD + length - start);
                out.flush();
            }
        }

        @Override
        public void write(byte[] b, int length) {
            held.write(b, length);
        }

        @Override
        public void flush() throws IOException {
            Held h = held;
            int size = h.size();
            if (size == 0) {
                return;
            }
            try {
                if (!closeSent.get()) {
                    sendFrame(BINARY, h.buf, size);
                }
            } finally {
                if (h.capacity() > Math.max(HELD_KEPT, 4L * lastFlush)) {
                    held = new Held();
                } else {
                    h.end = HEAD;
                }
                lastFlush = size;
            }
        }
    }

    private static void closeQuietly(Socket s) {
        try {
            s.close();
        } catch (IOException e) {
            // closing anyway
        }
    }
}
