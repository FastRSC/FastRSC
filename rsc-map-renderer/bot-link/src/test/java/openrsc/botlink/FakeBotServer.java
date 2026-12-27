// SPDX-License-Identifier: MIT
package openrsc.botlink;

import com.github.luben.zstd.ZstdOutputStreamNoFinalizer;
import java.io.ByteArrayOutputStream;
import java.io.IOException;
import java.io.InputStream;
import java.io.OutputStream;
import java.net.InetAddress;
import java.net.InetSocketAddress;
import java.net.ServerSocket;
import java.net.Socket;
import java.net.URI;
import java.util.List;
import java.util.concurrent.CompletableFuture;
import java.util.concurrent.CopyOnWriteArrayList;
import java.util.concurrent.LinkedBlockingQueue;
import java.util.concurrent.TimeUnit;

/**
 * A bot transport server on loopback for tests, speaking protocol 2 as a JVM running {@link #worlds}: it welcomes each
 * link whose HELLO names one of {@link #sessions} (else ERROR 11) and hands every frame to {@link #onFrame}. A link
 * offering zstd is granted it unless {@link #grantZstd} is off: WELCOME and the first compressed batch go in one write,
 * then every {@link Conn#send} is compressed and flushed.
 */
final class FakeBotServer implements AutoCloseable {

    /** What the test does with a frame a link sent. */
    interface Behaviour {
        void frame(Conn c, Wire.Reader.Frame f) throws IOException;
    }

    final ServerSocket server;
    final List<Conn> conns = new CopyOnWriteArrayList<>();
    final LinkedBlockingQueue<Conn> accepted = new LinkedBlockingQueue<>();
    volatile Behaviour onFrame = (c, f) -> {};
    static final String SESSION = "Abcdefghij0123456789";

    volatile java.util.Set<String> sessions = java.util.Set.of(SESSION);
    volatile List<Integer> worlds = List.of(1002);
    /** The protocol the server speaks: a preamble naming another is answered ERROR 2. */
    volatile int protocol = Wire.PROTOCOL;

    volatile int maxChannels = 256;
    volatile int opensInFlight = 32;
    volatile int heartbeatS = 15;
    volatile int holdS = 15;
    volatile byte[] configs = {0, 4, 19, 7};
    volatile boolean grantZstd = true;
    /** The window the server compresses with, as a log; 0 for the client's offer. */
    volatile int zstdWindowLog;
    /** A link offering no zstd is answered ERROR 10, as a remote host's. */
    volatile boolean requireZstd;
    /** zstd granted to a link that did not offer it, as no server should. */
    volatile boolean forceGrant;
    /** How many of the links accepted from now on leave PINGs unanswered; the rest answer each with its PONG. */
    final java.util.concurrent.atomic.AtomicInteger deafLinks = new java.util.concurrent.atomic.AtomicInteger();

    /**
     * A WebSocket link's connection outlives the client's Close until the client drops it, which pings every 20 ms find
     * out; else this side drops it on the Close.
     */
    volatile boolean wsHoldOpen;
    /** The client's Close is answered with its own status, as a WebSocket server does. */
    volatile boolean wsAnswerClose;

    final boolean webSocket;

    private final Thread acceptor;
    private volatile boolean closing;

    FakeBotServer() throws IOException {
        this(false);
    }

    /** @param webSocket the links come as WebSockets with the bot subprotocol, on {@code /ws/kimchi-1} */
    FakeBotServer(boolean webSocket) throws IOException {
        this.webSocket = webSocket;
        server = new ServerSocket();
        server.bind(new InetSocketAddress(InetAddress.getLoopbackAddress(), 0));
        acceptor = Thread.ofVirtual().start(this::acceptLoop);
    }

    URI uri() {
        return URI.create((webSocket ? "ws" : "tcp") + "://127.0.0.1:" + server.getLocalPort()
                + (webSocket ? "/ws/kimchi-1" : ""));
    }

    Conn next() throws InterruptedException {
        Conn c = accepted.poll(10, TimeUnit.SECONDS);
        if (c == null) {
            throw new AssertionError("no link in 10 s");
        }
        return c;
    }

    private void acceptLoop() {
        while (!server.isClosed()) {
            try {
                Socket s = server.accept();
                if (closing) {
                    s.close();
                    return;
                }
                Conn c = new Conn(s);
                conns.add(c);
                Thread.ofVirtual().start(c::run);
            } catch (IOException e) {
                return;
            }
        }
    }

    @Override
    /**
     * Stops listening and drops every link. A virtual thread's accept can still take a connection the kernel queued
     * after the server socket's close returned: the accept loop ends first, dropping any such, so no link outlives it.
     */
    public void close() throws IOException {
        closing = true;
        server.close();
        try {
            acceptor.join();
        } catch (InterruptedException e) {
            Thread.currentThread().interrupt();
            throw new IOException("interrupted", e);
        }
        for (Conn c : conns) {
            c.drop();
        }
    }

    final class Conn {
        final Socket socket;
        OutputStream out;
        final LinkedBlockingQueue<Wire.Reader.Frame> frames = new LinkedBlockingQueue<>();
        volatile String client;
        volatile String session;
        volatile long capabilities;
        volatile int offeredWindowLog;
        private ZstdOutputStreamNoFinalizer zstd;
        private final ByteArrayOutputStream compressed = new ByteArrayOutputStream();
        /** A WebSocket link's stream from the client, its Close status kept. */
        volatile WsStreams.In ws;
        /** When the connection ended, by {@link System#nanoTime}: dropped here, or found dropped by the client. */
        final CompletableFuture<Long> gone = new CompletableFuture<>();
        /** Leaves PINGs unanswered. A link's PINGs never reach {@link #frames} or {@link #onFrame}. */
        final boolean deaf = deafLinks.getAndUpdate(n -> Math.max(0, n - 1)) > 0;

        Conn(Socket socket) throws IOException {
            this.socket = socket;
            this.out = socket.getOutputStream();
        }

        void run() {
            try (InputStream raw = socket.getInputStream()) {
                InputStream in = raw;
                if (webSocket) {
                    ws = WsStreams.accept(raw, socket.getOutputStream());
                    ws.holdOpen = wsHoldOpen;
                    if (wsAnswerClose) {
                        ws.onClose = p -> wsFrame(8, p);
                    }
                    in = ws;
                    out = new WsStreams.Out(socket.getOutputStream());
                }
                byte[] pre = in.readNBytes(5);
                if (pre.length < 5 || !java.util.Arrays.equals(pre, 0, 4, Wire.preamble(), 0, 4)) {
                    send(new Wire.Out().uv(1).str("bad preamble").control(Wire.ERROR));
                    drop();
                    return;
                }
                if (pre[4] != protocol) {
                    send(new Wire.Out()
                            .uv(Wire.ERROR_UNSUPPORTED)
                            .str("protocol " + pre[4] + " is not served")
                            .control(Wire.ERROR));
                    drop();
                    return;
                }
                Wire.Reader r = new Wire.Reader(Wire.MAX_FRAME);
                byte[] buf = new byte[8192];
                int n;
                while ((n = in.read(buf)) > 0) {
                    r.feed(buf, 0, n, f -> {
                        if (!f.data() && f.type() == Wire.HELLO) {
                            Wire.In h = new Wire.In(f.payload());
                            client = h.str();
                            session = h.str();
                            capabilities = h.uv();
                            boolean offered = (capabilities & Wire.ZSTD) != 0;
                            offeredWindowLog = offered ? h.u8() : 0;
                            if (!offered && requireZstd) {
                                send(new Wire.Out()
                                        .uv(Wire.ERROR_COMPRESSION_REQUIRED)
                                        .str("zstd required")
                                        .control(Wire.ERROR));
                                drop();
                                return;
                            }
                            if (!sessions.contains(session)) {
                                send(new Wire.Out()
                                        .uv(Wire.ERROR_SESSION_REJECTED)
                                        .str("the session token is unknown, lapsed or revoked")
                                        .control(Wire.ERROR));
                                drop();
                                return;
                            }
                            boolean grant = (offered || forceGrant) && grantZstd;
                            Wire.Out w = new Wire.Out()
                                    .uv(Wire.PROTOCOL)
                                    .uv(grant ? Wire.ZSTD : 0)
                                    .str("Kimchi")
                                    .uv(worlds.size());
                            for (int world : worlds) {
                                w.uv(world);
                            }
                            byte[] welcome = w.uv(maxChannels)
                                    .uv(Wire.MAX_FRAME)
                                    .uv(opensInFlight)
                                    .uv(heartbeatS)
                                    .uv(holdS)
                                    .bytes(configs)
                                    .control(Wire.WELCOME);
                            if (grant) {
                                compress(welcome, zstdWindowLog > 0 ? zstdWindowLog : offeredWindowLog);
                            } else {
                                send(welcome);
                            }
                            accepted.add(this);
                            return;
                        }
                        if (!f.data() && f.type() == Wire.PING) {
                            if (!deaf) {
                                send(new Wire.Out()
                                        .uv(new Wire.In(f.payload()).uv())
                                        .control(Wire.PONG));
                            }
                            return;
                        }
                        frames.add(f);
                        onFrame.frame(this, f);
                    });
                }
                if (ws != null && ws.holdOpen) {
                    pingUntilGone();
                }
            } catch (IOException e) {
                // the link went
            } finally {
                gone.complete(System.nanoTime());
            }
        }

        /** A half-closed connection takes the pings; one the client dropped refuses the second after its drop. */
        private void pingUntilGone() {
            try {
                while (true) {
                    wsFrame(9, new byte[0]);
                    Thread.sleep(20);
                }
            } catch (IOException e) {
                // gone
            } catch (InterruptedException e) {
                Thread.currentThread().interrupt();
            }
        }

        /** {@code welcome} sent plain, then every byte compressed: a BATCH first, in the same write as WELCOME. */
        private synchronized void compress(byte[] welcome, int windowLog) throws IOException {
            ZstdOutputStreamNoFinalizer z = new ZstdOutputStreamNoFinalizer(compressed);
            z.setLevel(1);
            z.setWindowLog(windowLog);
            zstd = z;
            compressed.writeBytes(welcome);
            send(new Wire.Out().uv(0).control(Wire.BATCH));
        }

        synchronized void send(byte[] b) throws IOException {
            send(b, 0, b.length);
        }

        synchronized void send(byte[] b, int off, int len) throws IOException {
            ZstdOutputStreamNoFinalizer z = zstd;
            if (z == null) {
                out.write(b, off, len);
                out.flush();
                return;
            }
            z.write(b, off, len);
            z.flush();
            out.write(compressed.toByteArray());
            out.flush();
            compressed.reset();
        }

        /** A WebSocket frame of {@code opcode} straight onto the socket: a Close, a text message. */
        synchronized void wsFrame(int opcode, byte[] payload) throws IOException {
            socket.getOutputStream().write(WsStreams.frame(opcode, payload));
            socket.getOutputStream().flush();
        }

        void opened(int channel, int status, int code, long retryMs) throws IOException {
            send(new Wire.Out().uv(channel).u8(status).u8(code).uv(retryMs).control(Wire.OPENED));
        }

        void data(int channel, byte[] b) throws IOException {
            send(Wire.frame(Wire.dataHead(channel), b));
        }

        void batch(long seq) throws IOException {
            send(new Wire.Out().uv(seq).control(Wire.BATCH));
        }

        void ack(long seq) throws IOException {
            send(new Wire.Out().uv(seq).control(Wire.ACK));
        }

        void closed(int channel, int reason) throws IOException {
            send(new Wire.Out().uv(channel).u8(reason).control(Wire.CLOSED));
        }

        Wire.Reader.Frame take() throws InterruptedException {
            Wire.Reader.Frame f = frames.poll(10, TimeUnit.SECONDS);
            if (f == null) {
                throw new AssertionError("no frame in 10 s");
            }
            return f;
        }

        void drop() {
            try {
                socket.close();
            } catch (IOException ignored) {
                // gone already
            }
            synchronized (this) {
                if (zstd != null) {
                    try {
                        zstd.close();
                    } catch (IOException ignored) {
                        // freed whatever its last bytes did
                    }
                    zstd = null;
                }
            }
        }
    }

    /**
     * The world's side of reattach: OPEN answered OK, code 64, its player then in the world, but one flagged
     * {@link Wire#REATTACH_ONLY} whose player is not answered REFUSED, code 3.
     */
    static Behaviour holding(java.util.Set<String> players) {
        return (c, f) -> {
            if (!f.data() && f.type() == Wire.OPEN) {
                Open o = Open.of(f);
                if (o.reattachOnly() && !players.contains(o.username())) {
                    c.opened(o.channel(), BotLink.Status.REFUSED.ordinal(), 3, 0);
                    return;
                }
                players.add(o.username());
                c.opened(o.channel(), 0, 64, 0);
            }
        };
    }

    /** OPEN's fields; {@code flags} -1 when the frame ends after the limits. */
    record Open(int channel, int world, int version, String username, long uid, byte[] limits, long flags) {
        static Open of(Wire.Reader.Frame f) throws IOException {
            Wire.In in = new Wire.In(f.payload());
            int channel = in.uvInt();
            int world = in.uvInt();
            int version = in.uvInt();
            String username = in.str();
            long uid = in.i64();
            byte[] limits = in.bytes();
            long flags = in.remaining() > 0 ? in.uv() : -1;
            if (in.remaining() > 0) {
                throw new Wire.ProtocolException("OPEN runs on past its flags");
            }
            return new Open(channel, world, version, username, uid, limits, flags);
        }

        boolean reattachOnly() {
            return flags > 0 && (flags & Wire.REATTACH_ONLY) != 0;
        }
    }
}
