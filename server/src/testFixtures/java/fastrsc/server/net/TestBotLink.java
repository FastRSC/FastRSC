package fastrsc.server.net;

import java.io.ByteArrayOutputStream;
import java.io.IOException;
import java.io.InputStream;
import java.io.OutputStream;
import java.net.InetAddress;
import java.net.Socket;
import java.nio.charset.StandardCharsets;
import java.time.Duration;
import java.util.Map;
import java.util.Set;
import java.util.concurrent.BlockingQueue;
import java.util.concurrent.ConcurrentHashMap;
import java.util.concurrent.LinkedBlockingQueue;
import java.util.concurrent.TimeUnit;
import java.util.concurrent.atomic.AtomicInteger;

/**
 * A scripted bot transport client (docs/bot-transport.md §3, §12.2) for the tests: one link over TCP or WebSocket,
 * signed in by a session token, its control frames queued as they come, each channel's stream cut into the server's
 * frames by the family its OPEN named (§12.2's table), and a heartbeat in every open custom channel each second. It
 * offers zstd when asked to, and reads the server's stream through it once WELCOME grants it.
 */
public final class TestBotLink implements AutoCloseable {

    /** A session token of a login token's shape, for a transport whose hooks take every one. */
    public static final String SESSION = "Abcdefghij0123456789";

    public record Welcome(int protocol, int capabilities, String realm, java.util.List<Integer> worlds, int maxChannels,
            int opensInFlight, int heartbeat, int hold, byte[] configs) {}

    public record Opened(int channel, int status, int code, int retryAfterMs) {}

    public record Closed(int channel, int reason) {}

    public record Error(int code, String text) {}

    public record GameFrame(int opcode, byte[] payload) {}

    private static final Object END = new Object();

    private final AutoCloseable socket;
    private final InputStream in;
    private final Writer out;
    private final BlockingQueue<Object> control = new LinkedBlockingQueue<>();
    private final Map<Integer, BlockingQueue<GameFrame>> frames = new ConcurrentHashMap<>();
    /** What was read, in order: "OPENED ch status", "CLOSED ch", "ERROR code", and "DATA ch opcode" a game frame. */
    private final java.util.Queue<String> order = new java.util.concurrent.ConcurrentLinkedQueue<>();
    private final Map<Integer, ByteArrayOutputStream> partial = new ConcurrentHashMap<>();
    private final Set<Integer> open = ConcurrentHashMap.newKeySet();
    /** Each channel's framing, by the version its last OPEN named. */
    private final Map<Integer, fastrsc.server.protocol.Codecs.Framing> framings = new ConcurrentHashMap<>();
    /** The hosted-family channels, whose DATA is a hosted seat's messages, each read as a frame of its type. */
    private final Set<Integer> hosted = ConcurrentHashMap.newKeySet();
    private final AtomicInteger batches = new AtomicInteger();
    private final AtomicInteger compressedBytes = new AtomicInteger();
    /** Over a WebSocket: whether the upgrade granted permessage-deflate. */
    private volatile boolean deflate;
    /** Over a WebSocket: the data messages read with RSV1 set, and with it clear. */
    private final AtomicInteger deflatedMessages;
    private final AtomicInteger plainMessages;
    private volatile boolean ended;
    private final Thread beats;

    private interface Writer {
        void write(byte[] b) throws IOException;
    }

    private TestBotLink(AutoCloseable socket, InputStream in, Writer out) {
        this(socket, in, out, null);
    }

    /** @param messageCounts the WebSocket's data messages read compressed, then plain, as its reader counts them */
    private TestBotLink(AutoCloseable socket, InputStream in, Writer out, AtomicInteger[] messageCounts) {
        this.deflatedMessages = messageCounts == null ? new AtomicInteger() : messageCounts[0];
        this.plainMessages = messageCounts == null ? new AtomicInteger() : messageCounts[1];
        this.socket = socket;
        this.in = in;
        this.out = out;
        Thread.ofVirtual().start(this::readLoop);
        this.beats = Thread.ofVirtual().start(this::beatLoop);
    }

    /**
     * Over TCP to {@code port} on loopback, from the loopback address {@code from}; the preamble and HELLO with {@code
     * session} sent.
     */
    public static TestBotLink tcp(int port, String from, String session) throws IOException {
        return tcp(port, from, session, 0, BotWire.PROTOCOL);
    }

    /**
     * As {@link #tcp(int, String, String)}, offering zstd with the window {@code 2^zstdWindowLog}, or nothing for 0, its
     * preamble naming {@code protocol}.
     */
    public static TestBotLink tcp(int port, String from, String session, int zstdWindowLog, int protocol) throws IOException {
        Socket s = new Socket(InetAddress.getByName("127.0.0.1"), port, InetAddress.getByName(from), 0);
        s.setTcpNoDelay(true);
        OutputStream o = s.getOutputStream();
        TestBotLink l = new TestBotLink(s, s.getInputStream(), b -> {
            synchronized (o) {
                o.write(b);
                o.flush();
            }
        });
        l.hello(session, zstdWindowLog, protocol, 0);
        return l;
    }

    /** As {@link #tcp(int, String, String)}, its HELLO asking for {@code capabilities} too. */
    public static TestBotLink tcpAsking(int port, String from, String session, int capabilities) throws IOException {
        Socket s = new Socket(InetAddress.getByName("127.0.0.1"), port, InetAddress.getByName(from), 0);
        s.setTcpNoDelay(true);
        OutputStream o = s.getOutputStream();
        TestBotLink l = new TestBotLink(s, s.getInputStream(), b -> {
            synchronized (o) {
                o.write(b);
                o.flush();
            }
        });
        l.hello(session, 0, BotWire.PROTOCOL, capabilities);
        return l;
    }

    /** A TCP connection left before its preamble: whether the server closed it within {@code within}. */
    public static boolean refusedAtAccept(int port, String from, Duration within) throws IOException {
        try (Socket s = new Socket(InetAddress.getByName("127.0.0.1"), port, InetAddress.getByName(from), 0)) {
            s.setSoTimeout((int) within.toMillis());
            return s.getInputStream().read() == -1;
        } catch (java.net.SocketTimeoutException e) {
            return false;
        } catch (java.net.SocketException e) {
            return true;
        }
    }

    /** Over a WebSocket on {@code port} with the subprotocol, at {@code path}; the preamble and HELLO sent. */
    public static TestBotLink webSocket(int port, String path, String session) throws Exception {
        return webSocket(port, path, null, session, 0);
    }

    /**
     * As {@link #webSocket(int, String)}, naming {@code client} in a {@code CF-Connecting-IP} header unless null, as a
     * tunnel does, and offering zstd with the window {@code 2^zstdWindowLog}, or nothing for 0. It offers
     * {@code permessage-deflate} as a browser does, and compresses what it sends once the upgrade grants it.
     */
    public static TestBotLink webSocket(int port, String path, String client, String session, int zstdWindowLog) throws Exception {
        return webSocket(port, path, client, session, zstdWindowLog, 0);
    }

    /** As {@link #webSocket(int, String, String)}, its HELLO asking for {@code capabilities} too. */
    public static TestBotLink webSocketAsking(int port, String path, String session, int capabilities) throws Exception {
        return webSocket(port, path, null, session, 0, capabilities);
    }

    private static TestBotLink webSocket(int port, String path, String client, String session, int zstdWindowLog, int capabilities)
            throws Exception {
        WebSocketClient ws = new WebSocketClient(port, false);
        java.util.List<String> head = new java.util.ArrayList<>(java.util.List.of("GET " + path + " HTTP/1.1", "Host: localhost",
                "Upgrade: websocket", "Connection: Upgrade", "Sec-WebSocket-Key: " + WebSocketClient.key(), "Sec-WebSocket-Version: 13",
                "Sec-WebSocket-Protocol: " + BotWire.SUBPROTOCOL));
        if (client != null) {
            head.add("CF-Connecting-IP: " + client);
        }
        head.add("Sec-WebSocket-Extensions: x-webkit-deflate-frame, permessage-deflate; client_max_window_bits");
        int status = ws.request(head.toArray(String[]::new));
        String response = ws.response.toLowerCase(java.util.Locale.ROOT);
        boolean deflate = response.contains("sec-websocket-extensions: permessage-deflate\r\n");
        if (!deflate && response.contains("sec-websocket-extensions")) {
            throw new IOException("a bot link granted an extension other than permessage-deflate: " + ws.response);
        }
        ws.deflate = deflate;
        AtomicInteger[] counts = new AtomicInteger[] {new AtomicInteger(), new AtomicInteger()};
        if (status != 101 || !ws.response.toLowerCase(java.util.Locale.ROOT).contains("sec-websocket-protocol: " + BotWire.SUBPROTOCOL)) {
            throw new IOException("upgrade answered " + status + ": " + ws.response);
        }
        InputStream messages = new InputStream() {
            private byte[] cur = new byte[0];
            private int at;

            public int read() throws IOException {
                while (at >= cur.length) {
                    WebSocketClient.Frame f = ws.read();
                    if (f == null || f.opcode() == 8) {
                        return -1;
                    }
                    if (f.opcode() == 2) {
                        cur = f.payload();
                        at = 0;
                        counts[f.compressed() ? 0 : 1].incrementAndGet();
                    }
                }
                return cur[at++] & 0xFF;
            }

            /** What is left of the current message, at most {@code len}: never waits for a message past the first byte. */
            @Override
            public int read(byte[] b, int off, int len) throws IOException {
                if (len == 0) {
                    return 0;
                }
                int first = read();
                if (first < 0) {
                    return -1;
                }
                b[off] = (byte) first;
                int n = Math.min(len - 1, cur.length - at);
                System.arraycopy(cur, at, b, off + 1, n);
                at += n;
                return n + 1;
            }
        };
        TestBotLink l = new TestBotLink(ws, messages, b -> {
            synchronized (ws) {
                ws.send(2, b);
            }
        }, counts);
        l.deflate = deflate;
        l.hello(session, zstdWindowLog, BotWire.PROTOCOL, capabilities);
        return l;
    }

    /** Over a WebSocket: whether the upgrade granted permessage-deflate. */
    public boolean deflate() {
        return deflate;
    }

    /** Over a WebSocket: the data messages read so far with RSV1 set, compressed by permessage-deflate. */
    public int deflatedMessages() {
        return deflatedMessages.get();
    }

    /** Over a WebSocket: the data messages read so far with RSV1 clear. */
    public int plainMessages() {
        return plainMessages.get();
    }

    private void hello(String session, int zstdWindowLog, int protocol, int capabilities) throws IOException {
        BotWire.Out body = new BotWire.Out(64).str("test/1").str(session);
        if (zstdWindowLog > 0) {
            body.uv(BotWire.ZSTD | capabilities).u8(zstdWindowLog);
        } else {
            body.uv(capabilities);
        }
        BotWire.Out o = new BotWire.Out(96);
        o.raw(BotWire.PREAMBLE, 0, 4).u8(protocol);
        o.frame(BotWire.control(BotWire.HELLO), body);
        out.write(java.util.Arrays.copyOf(o.array(), o.size()));
    }

    public Welcome welcome(Duration within) throws InterruptedException {
        return next(Welcome.class, within);
    }

    /** An OPEN of {@code username} on {@code world} as a client of {@code version}, whose family frames the channel. */
    public void open(int channel, int world, int version, String username) throws IOException {
        open(channel, world, version, username, -1);
    }

    /** An OPEN with {@code flags} after its limits; -1 for none sent. */
    public void open(int channel, int world, int version, String username, int flags) throws IOException {
        fastrsc.server.protocol.ClientProfile.Family f = fastrsc.server.protocol.ClientProfile.Family.of(version);
        framings.put(channel, f == null ? fastrsc.server.protocol.Codecs.Framing.CUSTOM : fastrsc.server.protocol.Codecs.channelFraming(f));
        partial.remove(channel);
        BotWire.Out o = new BotWire.Out(64).uv(channel).uv(world).uv(version).str(username).i64(0).bytes(new byte[0]);
        if (flags >= 0) {
            o.uv(flags);
        }
        send(BotWire.OPEN, o);
    }

    /** A hosted-family OPEN (docs/self-hosted-bots.md §3.2): version 20001, its limits the seat's {@code interests}. */
    public void openHosted(int channel, int world, String username, int interests) throws IOException {
        openWith(channel, world, HostedFamily.VERSION, username, new byte[] {(byte) (interests >> 8), (byte) interests});
    }

    /** An OPEN of {@code version} whose limits are {@code limits}, as no client of its own would send them. */
    public void openWith(int channel, int world, int version, String username, byte[] limits) throws IOException {
        partial.remove(channel);
        if (version == HostedFamily.VERSION) {
            hosted.add(channel);
        }
        send(BotWire.OPEN, new BotWire.Out(64).uv(channel).uv(world).uv(version).str(username).i64(0).bytes(limits));
    }

    /** A hosted seat's message on {@code channel}: its u32 length, its type and its body. */
    public void message(int channel, int type, byte... body) throws IOException {
        raw(channel, EngineFrames.frame(type, body));
    }

    /** {@code b} as {@code channel}'s DATA, whatever it holds. */
    public void raw(int channel, byte[] b) throws IOException {
        BotWire.Out o = new BotWire.Out(b.length + 8);
        o.data(channel, b, 0, b.length);
        out.write(java.util.Arrays.copyOf(o.array(), o.size()));
    }

    /** A frame of the link's own of {@code type}, its body {@code body}, whatever it holds. */
    public void control(int type, byte[] body) throws IOException {
        BotWire.Out o = new BotWire.Out(body.length + 8);
        o.frame(BotWire.control(type), new BotWire.Out(body.length + 1).raw(body, 0, body.length));
        out.write(java.util.Arrays.copyOf(o.array(), o.size()));
    }

    /** {@code b} on the link as it is. */
    public void bytes(byte[] b) throws IOException {
        out.write(b);
    }

    public void closeChannel(int channel) throws IOException {
        open.remove(channel);
        send(BotWire.CLOSE, new BotWire.Out(8).uv(channel));
    }

    private void send(int type, BotWire.Out body) throws IOException {
        BotWire.Out o = new BotWire.Out(body.size() + 8);
        o.frame(BotWire.control(type), body);
        out.write(java.util.Arrays.copyOf(o.array(), o.size()));
    }

    /**
     * A client's packet on {@code channel}, framed as its family's: the custom client's and 38's and 69's a u16 length
     * counting the opcode, the opcode, the payload; the authentic frame with its opcode in the clear for the rest, a
     * one-byte length below 160 with the payload's last byte before the opcode.
     */
    public void packet(int channel, int opcode, byte... payload) throws IOException {
        byte[] p;
        int n = payload.length + 1;
        if (framings.getOrDefault(channel, fastrsc.server.protocol.Codecs.Framing.CUSTOM) != fastrsc.server.protocol.Codecs.Framing.CLEAR) {
            p = new byte[2 + n];
            p[0] = (byte) (n >> 8);
            p[1] = (byte) n;
            p[2] = (byte) opcode;
            System.arraycopy(payload, 0, p, 3, payload.length);
        } else if (n >= 160) {
            p = new byte[2 + n];
            p[0] = (byte) (n / 256 + 160);
            p[1] = (byte) n;
            p[2] = (byte) opcode;
            System.arraycopy(payload, 0, p, 3, payload.length);
        } else if (n == 1) {
            p = new byte[] {1, (byte) opcode};
        } else {
            p = new byte[1 + n];
            p[0] = (byte) n;
            p[1] = payload[payload.length - 1];
            p[2] = (byte) opcode;
            System.arraycopy(payload, 0, p, 3, payload.length - 1);
        }
        BotWire.Out o = new BotWire.Out(p.length + 8);
        o.data(channel, p, 0, p.length);
        out.write(java.util.Arrays.copyOf(o.array(), o.size()));
    }

    /** The answer to an open of {@code channel}; once OK, the channel is heartbeaten. */
    public Opened opened(int channel, Duration within) throws InterruptedException {
        Opened o = next(Opened.class, within, x -> x.channel() == channel);
        if (o != null && o.status() == BotWire.OK) {
            open.add(channel);
        }
        return o;
    }

    public Closed closed(int channel, Duration within) throws InterruptedException {
        Closed c = next(Closed.class, within, x -> x.channel() == channel);
        if (c != null) {
            open.remove(channel);
        }
        return c;
    }

    public Error error(Duration within) throws InterruptedException {
        return next(Error.class, within);
    }

    /** The next game frame of {@code channel}; null if none in time. */
    public GameFrame frame(int channel, Duration within) throws InterruptedException {
        return frames.computeIfAbsent(channel, c -> new LinkedBlockingQueue<>()).poll(within.toMillis(), TimeUnit.MILLISECONDS);
    }

    /** The next game frame of {@code channel} of {@code opcode}, those before it dropped; null if none in time. */
    public GameFrame await(int channel, int opcode, Duration within) throws InterruptedException {
        long deadline = System.nanoTime() + within.toNanos();
        while (System.nanoTime() < deadline) {
            GameFrame f = frame(channel, Duration.ofMillis(100));
            if (f != null && f.opcode() == opcode) {
                return f;
            }
        }
        return null;
    }

    /** Every game frame of {@code channel} queued so far dropped. */
    public void drain(int channel) {
        frames.computeIfAbsent(channel, c -> new LinkedBlockingQueue<>()).clear();
    }

    public int batches() {
        return batches.get();
    }

    /** The bytes the server has sent through zstd so far, as they came over the wire. */
    public int compressedBytes() {
        return compressedBytes.get();
    }

    /** What was read so far, in order ({@link #order}'s entries). */
    public java.util.List<String> order() {
        return java.util.List.copyOf(order);
    }

    public boolean ended() {
        return ended;
    }

    private <T> T next(Class<T> type, Duration within) throws InterruptedException {
        return next(type, within, x -> true);
    }

    private <T> T next(Class<T> type, Duration within, java.util.function.Predicate<T> match) throws InterruptedException {
        long deadline = System.nanoTime() + within.toNanos();
        java.util.List<Object> other = new java.util.ArrayList<>();
        try {
            while (true) {
                long left = deadline - System.nanoTime();
                if (left <= 0) {
                    return null;
                }
                Object o = control.poll(left, TimeUnit.NANOSECONDS);
                if (o == null) {
                    return null;
                }
                if (o == END) {
                    other.add(o);
                    return null;
                }
                if (type.isInstance(o) && match.test(type.cast(o))) {
                    return type.cast(o);
                }
                other.add(o);
            }
        } finally {
            java.util.List<Object> rest = new java.util.ArrayList<>(other);
            control.drainTo(rest);
            control.addAll(rest);
        }
    }

    private void readLoop() {
        InputStream from = in;
        try {
            while (true) {
                BotWire.Frame f = BotWire.read(from, BotWire.MAX_FRAME);
                if (f == null) {
                    return;
                }
                if (f.data()) {
                    data(f.channel(), f.payload());
                    continue;
                }
                BotWire.In p = new BotWire.In(f.payload());
                switch (f.type()) {
                    case BotWire.WELCOME -> {
                        Welcome w = welcome(p);
                        if ((w.capabilities() & BotWire.ZSTD) != 0) {
                            InputStream counted = new java.io.FilterInputStream(in) {
                                @Override
                                public int read(byte[] b, int off, int len) throws IOException {
                                    int n = super.read(b, off, len);
                                    compressedBytes.addAndGet(Math.max(0, n));
                                    return n;
                                }
                            };
                            from = new java.io.BufferedInputStream(new com.github.luben.zstd.ZstdInputStreamNoFinalizer(counted), 8192);
                        }
                        control.add(w);
                    }
                    case BotWire.OPENED -> {
                        Opened o = new Opened(p.uvInt(1 << 30), p.u8(), p.u8(), p.uvInt(Integer.MAX_VALUE));
                        order.add("OPENED " + o.channel() + " " + o.status());
                        control.add(o);
                    }
                    case BotWire.CLOSED -> {
                        Closed c = new Closed(p.uvInt(1 << 30), p.u8());
                        order.add("CLOSED " + c.channel());
                        control.add(c);
                    }
                    case BotWire.ERROR -> {
                        Error e = new Error(p.uvInt(1 << 30), p.str(1 << 16));
                        order.add("ERROR " + e.code());
                        control.add(e);
                    }
                    case BotWire.BATCH -> batches.incrementAndGet();
                    case BotWire.PING -> send(BotWire.PONG, new BotWire.Out(10).uv(p.uv()));
                    default -> {}
                }
            }
        } catch (IOException e) {
            // ended
        } finally {
            ended = true;
            control.add(END);
        }
    }

    private static Welcome welcome(BotWire.In p) throws BotWire.ProtocolException {
        int protocol = p.uvInt(1 << 30);
        int capabilities = p.uvInt(1 << 30);
        String realm = p.str(64);
        java.util.List<Integer> worlds = new java.util.ArrayList<>();
        for (int i = p.uvInt(1024); i > 0; i--) {
            worlds.add(p.uvInt(1 << 30));
        }
        int maxChannels = p.uvInt(1 << 30);
        p.uv();
        int opens = p.uvInt(1 << 30);
        int heartbeat = p.uvInt(1 << 30);
        int hold = p.uvInt(1 << 30);
        return new Welcome(protocol, capabilities, realm, java.util.List.copyOf(worlds), maxChannels, opens, heartbeat, hold,
                p.bytes(1 << 20));
    }

    private void data(int channel, byte[] b) {
        ByteArrayOutputStream buf = partial.computeIfAbsent(channel, c -> new ByteArrayOutputStream());
        buf.writeBytes(b);
        byte[] all = buf.toByteArray();
        if (hosted.contains(channel)) {
            int at = 0;
            while (all.length - at >= 4) {
                int n = (all[at] & 0xFF) << 24 | (all[at + 1] & 0xFF) << 16 | (all[at + 2] & 0xFF) << 8 | all[at + 3] & 0xFF;
                if (all.length - at - 4 < n) {
                    break;
                }
                order.add("DATA " + channel + " " + (all[at + 4] & 0xFF));
                frames.computeIfAbsent(channel, c -> new LinkedBlockingQueue<>())
                        .add(new GameFrame(all[at + 4] & 0xFF, java.util.Arrays.copyOfRange(all, at + 5, at + 4 + n)));
                at += 4 + n;
            }
            buf.reset();
            buf.write(all, at, all.length - at);
            return;
        }
        fastrsc.server.protocol.Codecs.Framing framing = framings.getOrDefault(channel, fastrsc.server.protocol.Codecs.Framing.CUSTOM);
        int at = 0;
        while (all.length - at >= 2) {
            int head;
            int length;
            if (framing == fastrsc.server.protocol.Codecs.Framing.CLEAR) {
                length = all[at] & 0xFF;
                head = 1;
                if (length >= 160) {
                    length = (length - 160) * 256 + (all[at + 1] & 0xFF);
                    head = 2;
                }
            } else {
                length = (all[at] & 0xFF) << 8 | all[at + 1] & 0xFF;
                head = 2;
                // The custom client's server frames count their own length's two bytes.
                if (framing == fastrsc.server.protocol.Codecs.Framing.CUSTOM) {
                    length -= 2;
                }
            }
            if (length <= 0 || all.length - at - head < length) {
                break;
            }
            byte[] frame = java.util.Arrays.copyOfRange(all, at + head, at + head + length);
            if (framing == fastrsc.server.protocol.Codecs.Framing.CLEAR && head == 1 && length > 1) {
                // Below 160 the payload's last byte comes first.
                byte last = frame[0];
                System.arraycopy(frame, 1, frame, 0, length - 1);
                frame[length - 1] = last;
            }
            order.add("DATA " + channel + " " + (frame[0] & 0xFF));
            frames.computeIfAbsent(channel, c -> new LinkedBlockingQueue<>())
                    .add(new GameFrame(frame[0] & 0xFF, java.util.Arrays.copyOfRange(frame, 1, length)));
            at += head + length;
        }
        buf.reset();
        buf.write(all, at, all.length - at);
    }

    private void beatLoop() {
        try {
            while (!ended) {
                Thread.sleep(1000);
                for (int c : open) {
                    if (hosted.contains(c)) {
                        message(c, HostedFamily.COMMAND, (byte) fastrsc.server.protocol.HostedDecoder.HEARTBEAT);
                    } else if (framings.getOrDefault(c, fastrsc.server.protocol.Codecs.Framing.CUSTOM) == fastrsc.server.protocol.Codecs.Framing.CUSTOM) {
                        packet(c, 67);
                    }
                }
            }
        } catch (InterruptedException | IOException e) {
            // ended
        }
    }

    /** The link dropped at once, as a lost connection: no CLOSE, no logout. */
    public void cut() throws IOException {
        open.clear();
        try {
            socket.close();
        } catch (IOException e) {
            throw e;
        } catch (Exception e) {
            throw new IOException(e);
        }
    }

    @Override
    public void close() throws IOException {
        cut();
        beats.interrupt();
    }

    /** {@code text}'s bytes, for a payload. */
    public static byte[] line(String text) {
        return (text + "\n").getBytes(StandardCharsets.ISO_8859_1);
    }
}
