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
 *   <li>any {@code Origin} upstream's handshaker takes, or with {@code ws_origins} set, a browser's from those alone,
 *       a deliberate deviation (design §2, D-ws-origins);
 *   <li>{@code permessage-deflate} or {@code deflate-frame}, whichever the client offers first
 *       ({@code WebSocketServerCompressionHandler}), but to a bot link, whose own zstd is its compression;
 *   <li>a binary frame's payload into the stream, frame boundaries carrying nothing; a text frame echoed upper-cased; a
 *       continuation frame closing the connection ({@code WebSocketFrameHandler}, net/WebSocketFrameHandler.java:27-39);
 *   <li>pings answered, a close echoed and the connection closed.
 * </ul>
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

    private final Supplier<SSLContext> tls;

    /** {@code SslHandler}'s default {@code handshakeTimeoutMillis} (Netty 4.1.33). */
    static final long HANDSHAKE_TIMEOUT_MS = 10_000;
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
     * @param keptHeaders the headers, by lower-case name, each connection keeps for {@link ClientAddresses}; the rest
     *     are let go after the upgrade
     * @param origins the {@code Origin}s, lower case, a browser's upgrade is taken from; none for any, upstream's
     * @param botTransport the subprotocol {@code fastrsc-bot.1} is offered, its links the bot transport's
     *     (docs/bot-transport.md §3.1), a deliberate deviation (design §2, D-bot-transport)
     */
    public record Options(String path, java.util.Set<String> keptHeaders, java.util.Set<String> origins, boolean botTransport) {

        public static final Options UPSTREAM = new Options("/", java.util.Set.of(), java.util.Set.of());

        public Options(String path, java.util.Set<String> keptHeaders, java.util.Set<String> origins) {
            this(path, keptHeaders, origins, false);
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
        return new WebSocketLink(in, out, u.deflate, u.said, u.subprotocol);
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
        String wsVersion = headers.get("sec-websocket-version");
        if (wsVersion == null || !(wsVersion.equals("13") || wsVersion.equals("8") || wsVersion.equals("7"))) {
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
        if (key == null) {
            String message = "not a WebSocket request: missing key";
            respond(out, "HTTP/1.1 400 Bad Request\r\ncontent-length: " + message.length() + "\r\n\r\n" + message);
            return null;
        }
        StringBuilder response = new StringBuilder("HTTP/1.1 101 Switching Protocols\r\nupgrade: websocket\r\nconnection: upgrade\r\n");
        response.append("sec-websocket-accept: ").append(accept(key)).append("\r\n");
        String protocols = headers.get("sec-websocket-protocol");
        String subprotocol = null;
        if (protocols != null) {
            for (String p : protocols.split(",")) {
                if (options.botTransport() && p.trim().equals(BotWire.SUBPROTOCOL)) {
                    subprotocol = BotWire.SUBPROTOCOL;
                    break;
                }
            }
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
        // A bot link's compression is its own zstd stream (docs/bot-transport.md §7): deflate over it would only cost.
        if (extensions != null && !BotWire.SUBPROTOCOL.equals(subprotocol)) {
            for (String offer : extensions.split(",")) {
                Negotiated n = negotiate(offer.trim());
                if (n != null) {
                    response.append("sec-websocket-extensions: ").append(n.header()).append("\r\n");
                    deflate = n.deflate();
                    break;
                }
            }
        }
        response.append("\r\n");
        respond(out, response.toString());
        Map<String, String> kept = new LinkedHashMap<>(headers);
        kept.keySet().retainAll(options.keptHeaders());
        return new Upgrade(deflate,
                new Handshake(tls, headers.get("user-agent"), headers.get("origin"), headers.get("x-forwarded-for"), kept), subprotocol);
    }

    private record Negotiated(String header, Deflate deflate) {}

    /**
     * One offered extension as {@code PerMessageDeflateServerExtensionHandshaker} (level 6, the client's window of 15, a
     * server window of 8 to 15 granted) and {@code DeflateFrameServerExtensionHandshaker} take it; null when declined.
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
                        if (serverWindow < 8 || serverWindow > 15) {
                            return null;
                        }
                    }
                    default -> {
                        return null;
                    }
                }
            }
            String header = serverWindow == 15 ? "permessage-deflate" : "permessage-deflate; server_max_window_bits=" + serverWindow;
            return new Negotiated(header, new Deflate(serverWindow == 15));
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
     * The compression a handshake settled, context kept across messages both ways. A server window under 15 needs JZlib,
     * which upstream does not ship, so such a connection fails at its first compressed frame.
     */
    private static final class Deflate {
        final boolean usable;
        final Deflater deflater = new Deflater(6, true);
        final Inflater inflater = new Inflater(true);

        Deflate(boolean usable) {
            this.usable = usable;
        }

        byte[] compress(byte[] b, int off, int len) throws IOException {
            if (!usable) {
                throw new IOException("a server window under 15 needs JZlib");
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

        byte[] decompress(byte[] b) throws IOException {
            if (!usable) {
                throw new IOException("a server window under 15 needs JZlib");
            }
            inflater.setInput(concat(b, TAIL));
            ByteArrayOutputStream out = new ByteArrayOutputStream(b.length * 3 + 16);
            byte[] buf = new byte[4096];
            try {
                while (true) {
                    int n = inflater.inflate(buf);
                    if (n > 0) {
                        out.write(buf, 0, n);
                        // A deliberate deviation (design §2, U6): upstream's handler inflates with no bound on Netty
                        // 4.1.33 (RSCMultiPortDecoder.java:59).
                        if (out.size() > MAX_LENGTH) {
                            throw new IOException("a message past " + MAX_LENGTH + " bytes");
                        }
                    } else if (inflater.needsInput() || inflater.finished()) {
                        break;
                    }
                }
            } catch (DataFormatException e) {
                throw new IOException(e);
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

    /** The capacity of the writer's buffer of {@code link}, a WebSocket link; for a test. */
    static int heldCapacity(Link link) {
        return ((WebSocketLink) link).held.capacity();
    }

    /** The frames after the upgrade. The reader answers control frames, so writes are serialized on the output. */
    private static final class WebSocketLink implements Link {
        final InputStream in;
        final OutputStream out;
        final Deflate deflate;
        /** A binary frame's payload not yet handed to the reader. */
        byte[] pending = new byte[0];
        int pendingAt;
        /** What the writer holds until its flush; a backlog's buffer is let go once it has gone, not kept for good. */
        volatile Held held = new Held();
        /** The size of the last flush's frame, before compression. */
        int lastFlush;

        final Handshake said;
        final String subprotocol;

        WebSocketLink(InputStream in, OutputStream out, Deflate deflate, Handshake said, String subprotocol) {
            this.in = in;
            this.out = out;
            this.deflate = deflate;
            this.said = said;
            this.subprotocol = subprotocol;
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
            while (pendingAt >= pending.length) {
                byte[] next = nextBinary();
                if (next == null) {
                    return -1;
                }
                pending = next;
                pendingAt = 0;
            }
            int n = Math.min(buf.length, pending.length - pendingAt);
            System.arraycopy(pending, pendingAt, buf, 0, n);
            pendingAt += n;
            return n;
        }

        /** The next binary frame's payload, the control and text frames before it answered; null once the connection is to end. */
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
                // WebSocket08FrameDecoder's protocol violations, each answered with a close of 1002.
                if (!masked || (rsv & 3) != 0 || (compressed && (deflate == null || control)) || (control && (!fin || length > 125))
                        || (opcode > 2 && opcode < 8) || opcode > 10 || length > MAX_LENGTH || length < 0) {
                    sendClose(1002);
                    return null;
                }
                byte[] mask = in.readNBytes(4);
                byte[] payload = in.readNBytes((int) length);
                if (mask.length < 4 || payload.length < length) {
                    return null;
                }
                for (int i = 0; i < payload.length; i++) {
                    payload[i] ^= mask[i & 3];
                }
                if (compressed) {
                    payload = deflate.decompress(payload);
                }
                switch (opcode) {
                    case BINARY -> {
                        return payload;
                    }
                    case TEXT -> {
                        String text;
                        try {
                            text = StandardCharsets.UTF_8.newDecoder().onMalformedInput(CodingErrorAction.REPORT)
                                    .onUnmappableCharacter(CodingErrorAction.REPORT).decode(ByteBuffer.wrap(payload)).toString();
                        } catch (CharacterCodingException e) {
                            // Utf8FrameValidator: an invalid text frame closes with 1007.
                            sendClose(1007);
                            return null;
                        }
                        // WebSocketFrameHandler.java:28-31: the text sent back upper-cased.
                        sendFrame(TEXT, StandardCharsets.UTF_8.encode(CharBuffer.wrap(text.toUpperCase(Locale.US))));
                    }
                    case PING -> sendFrame(PONG, ByteBuffer.wrap(payload));
                    case PONG -> {}
                    case CLOSE -> {
                        // The handshaker's close: the frame back, then the channel closed.
                        sendFrame(CLOSE, ByteBuffer.wrap(payload));
                        return null;
                    }
                    default -> {
                        // A continuation is no frame WebSocketFrameHandler takes: it throws and the channel closes.
                        return null;
                    }
                }
            }
        }

        private int readByte() throws IOException {
            int b = in.read();
            if (b < 0) {
                throw new IOException("the stream ended inside a frame header");
            }
            return b;
        }

        private void sendClose(int status) throws IOException {
            sendFrame(CLOSE, ByteBuffer.allocate(2).putShort(0, (short) status));
        }

        /** One unmasked, final frame, a data frame compressed when the handshake settled it. */
        private void sendFrame(int opcode, ByteBuffer payload) throws IOException {
            int length = payload.remaining();
            byte[] p = new byte[HEAD + length];
            payload.get(p, HEAD, length);
            sendFrame(opcode, p, length);
        }

        /** {@link #sendFrame(int, ByteBuffer)} of {@code b}'s {@code length} bytes from {@link #HEAD}, framed in place. */
        private void sendFrame(int opcode, byte[] b, int length) throws IOException {
            int rsv = 0;
            if (deflate != null && opcode < 8 && length > 0) {
                byte[] c = deflate.compress(b, HEAD, length);
                b = new byte[HEAD + c.length];
                System.arraycopy(c, 0, b, HEAD, c.length);
                length = c.length;
                rsv = 0x40;
            }
            int start = header(b, HEAD, 0x80 | rsv | opcode, length);
            synchronized (out) {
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
                sendFrame(BINARY, h.buf, size);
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
}
