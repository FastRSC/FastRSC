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
 * A scripted bot transport client (docs/bot-transport.md §3) for the tests: one link over TCP or WebSocket, its control
 * frames queued as they come, each channel's custom stream cut into the server's frames (a u16 length counting itself
 * and the opcode, the opcode, the payload), and a heartbeat in every open channel each second. It offers zstd when asked
 * to, and reads the server's stream through it once WELCOME grants it.
 */
public final class TestBotLink implements AutoCloseable {

    public record Welcome(int protocol, int capabilities, int world, int maxChannels, int opensInFlight, int heartbeat, int hold,
            byte[] configs) {}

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
    private final Map<Integer, ByteArrayOutputStream> partial = new ConcurrentHashMap<>();
    private final Set<Integer> open = ConcurrentHashMap.newKeySet();
    private final AtomicInteger batches = new AtomicInteger();
    private final AtomicInteger compressedBytes = new AtomicInteger();
    private volatile boolean ended;
    private final Thread beats;

    private interface Writer {
        void write(byte[] b) throws IOException;
    }

    private TestBotLink(AutoCloseable socket, InputStream in, Writer out) {
        this.socket = socket;
        this.in = in;
        this.out = out;
        Thread.ofVirtual().start(this::readLoop);
        this.beats = Thread.ofVirtual().start(this::beatLoop);
    }

    /** Over TCP to {@code port} on loopback, from the loopback address {@code from}; the preamble and HELLO sent. */
    public static TestBotLink tcp(int port, String from) throws IOException {
        return tcp(port, from, 0);
    }

    /** As {@link #tcp(int, String)}, offering zstd with the window {@code 2^zstdWindowLog}, or nothing for 0. */
    public static TestBotLink tcp(int port, String from, int zstdWindowLog) throws IOException {
        Socket s = new Socket(InetAddress.getByName("127.0.0.1"), port, InetAddress.getByName(from), 0);
        s.setTcpNoDelay(true);
        OutputStream o = s.getOutputStream();
        TestBotLink l = new TestBotLink(s, s.getInputStream(), b -> {
            synchronized (o) {
                o.write(b);
                o.flush();
            }
        });
        l.hello(zstdWindowLog);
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
    public static TestBotLink webSocket(int port, String path) throws Exception {
        return webSocket(port, path, null, 0);
    }

    /**
     * As {@link #webSocket(int, String)}, naming {@code client} in a {@code CF-Connecting-IP} header unless null, as a
     * tunnel does, and offering zstd with the window {@code 2^zstdWindowLog}, or nothing for 0. It offers
     * {@code permessage-deflate} too, which a bot link is never granted.
     */
    public static TestBotLink webSocket(int port, String path, String client, int zstdWindowLog) throws Exception {
        WebSocketClient ws = new WebSocketClient(port, false);
        java.util.List<String> head = new java.util.ArrayList<>(java.util.List.of("GET " + path + " HTTP/1.1", "Host: localhost",
                "Upgrade: websocket", "Connection: Upgrade", "Sec-WebSocket-Key: " + WebSocketClient.key(), "Sec-WebSocket-Version: 13",
                "Sec-WebSocket-Protocol: " + BotWire.SUBPROTOCOL));
        if (client != null) {
            head.add("CF-Connecting-IP: " + client);
        }
        head.add("Sec-WebSocket-Extensions: permessage-deflate; client_max_window_bits");
        int status = ws.request(head.toArray(String[]::new));
        if (ws.response.toLowerCase(java.util.Locale.ROOT).contains("sec-websocket-extensions")) {
            throw new IOException("a bot link granted an extension: " + ws.response);
        }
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
        });
        l.hello(zstdWindowLog);
        return l;
    }

    private void hello(int zstdWindowLog) throws IOException {
        BotWire.Out body = new BotWire.Out(32).str("test/1");
        if (zstdWindowLog > 0) {
            body.uv(BotWire.ZSTD).u8(zstdWindowLog);
        } else {
            body.uv(0);
        }
        BotWire.Out o = new BotWire.Out(64);
        o.raw(BotWire.PREAMBLE, 0, 5);
        o.frame(BotWire.control(BotWire.HELLO), body);
        out.write(java.util.Arrays.copyOf(o.array(), o.size()));
    }

    public Welcome welcome(Duration within) throws InterruptedException {
        return next(Welcome.class, within);
    }

    public void open(int channel, String username, String token) throws IOException {
        send(BotWire.OPEN, new BotWire.Out(64).uv(channel).uv(10010).str(username).str(token).i64(0).bytes(new byte[0]));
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

    /** A custom client's packet on {@code channel}: a u16 length counting the opcode, the opcode, the payload. */
    public void packet(int channel, int opcode, byte... payload) throws IOException {
        byte[] p = new byte[3 + payload.length];
        p[0] = (byte) ((payload.length + 1) >> 8);
        p[1] = (byte) (payload.length + 1);
        p[2] = (byte) opcode;
        System.arraycopy(payload, 0, p, 3, payload.length);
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
                    case BotWire.OPENED -> control.add(new Opened(p.uvInt(1 << 30), p.u8(), p.u8(), p.uvInt(Integer.MAX_VALUE)));
                    case BotWire.CLOSED -> control.add(new Closed(p.uvInt(1 << 30), p.u8()));
                    case BotWire.ERROR -> control.add(new Error(p.uvInt(1 << 30), p.str(1 << 16)));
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
        int world = p.uvInt(1 << 30);
        int maxChannels = p.uvInt(1 << 30);
        p.uv();
        int opens = p.uvInt(1 << 30);
        int heartbeat = p.uvInt(1 << 30);
        int hold = p.uvInt(1 << 30);
        return new Welcome(protocol, capabilities, world, maxChannels, opens, heartbeat, hold, p.bytes(1 << 20));
    }

    private void data(int channel, byte[] b) {
        ByteArrayOutputStream buf = partial.computeIfAbsent(channel, c -> new ByteArrayOutputStream());
        buf.writeBytes(b);
        byte[] all = buf.toByteArray();
        int at = 0;
        while (all.length - at >= 3) {
            int length = (all[at] & 0xFF) << 8 | all[at + 1] & 0xFF;
            if (all.length - at < length) {
                break;
            }
            byte[] payload = java.util.Arrays.copyOfRange(all, at + 3, at + length);
            frames.computeIfAbsent(channel, c -> new LinkedBlockingQueue<>()).add(new GameFrame(all[at + 2] & 0xFF, payload));
            at += length;
        }
        buf.reset();
        buf.write(all, at, all.length - at);
    }

    private void beatLoop() {
        try {
            while (!ended) {
                Thread.sleep(1000);
                for (int c : open) {
                    packet(c, 67);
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
