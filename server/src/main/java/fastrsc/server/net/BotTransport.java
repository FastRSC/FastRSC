package fastrsc.server.net;

import java.io.ByteArrayInputStream;
import java.io.IOException;
import java.io.InputStream;
import java.io.OutputStream;
import java.io.SequenceInputStream;
import java.net.InetAddress;
import java.net.InetSocketAddress;
import java.net.ServerSocket;
import java.net.Socket;
import java.nio.charset.StandardCharsets;
import java.util.HashMap;
import java.util.List;
import java.util.Map;
import java.util.Set;
import java.util.concurrent.ConcurrentHashMap;
import java.util.concurrent.ScheduledThreadPoolExecutor;
import java.util.concurrent.TimeUnit;
import java.util.function.Consumer;
import java.util.function.IntSupplier;
import java.util.function.Predicate;
import java.util.function.Supplier;
import javax.net.ssl.SSLContext;
import javax.net.ssl.SSLSocket;

/**
 * A world's bot transport (docs/bot-transport.md): links over the WebSocket port's subprotocol {@code fastrsc-bot.1}, and
 * over {@code bot_transport_port}'s TCP, each carrying many characters as channels, every channel a {@link Connection}
 * of its own to the world ({@link BotChannel}). It holds no game state: the world sees accepted connections, their frames
 * and their ends, as from its sockets. A deliberate deviation (design §2, D-bot-transport).
 *
 * <p>A channel opens with an account's name and a login token, never a password (§3.4): the world's login takes the token
 * in the password's place ({@code fastrsc.server.login.LoginTokens}, D-login-token) and, for a bot channel, nothing else.
 */
public final class BotTransport implements AutoCloseable {

    /** What the transport asks of its world. */
    public interface Hooks {
        int world();

        /** The custom configs frame, as the config request is answered: WELCOME's {@code configs}. */
        byte[] configFrame();

        /**
         * Between ticks on the game thread: the player of {@code c}, held or stalled, sent the full login state with its
         * views emptied; {@code done} with whether it was, false for a player leaving or gone.
         */
        void reattach(Connection c, Consumer<Boolean> done);
    }

    final BotSettings settings;
    final Consumer<NetEvent> sink;
    private final IntSupplier ordinals;
    final Consumer<String> log;
    final Hooks hooks;
    private final Supplier<SSLContext> tls;
    private final Predicate<InetAddress> trustedPeer;
    final ScheduledThreadPoolExecutor timers;

    private final Set<BotLink> links = ConcurrentHashMap.newKeySet();
    /** By host: links open, links not yet past WELCOME, channels open or held. Guarded by this. */
    private final Map<String, int[]> perHost = new HashMap<>();
    private final Map<String, Bucket> opens = new ConcurrentHashMap<>();
    private final Map<String, Bucket> handshakes = new ConcurrentHashMap<>();
    private final Bucket jvmHandshakes;
    /** The channels by account, each the newest opened for it, ended or not. */
    private final Map<String, BotChannel> byName = new ConcurrentHashMap<>();
    private volatile boolean inTick;
    private volatile boolean closing;
    private ServerSocket server;
    /** {@code public_clients_only} ({@link ClientAddresses#publicOnly}): which links may take a held channel up. */
    private volatile boolean publicOnly;

    /**
     * Under {@code public_clients_only} a link takes up only a channel whose login's address stood as its own does: one not
     * public no channel of a public login, which its login would not be let into, and a public one no operator-local
     * channel, whose player's address is recorded nowhere. Its open is refused, answered as the world answers a refused
     * login, SERVER_REJECT: a deliberate deviation (design §2, D-public-clients).
     */
    public void publicClientsOnly(boolean on) {
        this.publicOnly = on;
    }

    /** Whether a link from {@code linkHost} may take up a held channel whose login came from {@code channelHost}. */
    static boolean mayTakeUp(boolean publicOnly, String linkHost, String channelHost) {
        return !publicOnly || ClientAddresses.isPublic(linkHost) == ClientAddresses.isPublic(channelHost);
    }

    /**
     * @param ordinals the accept ordinals every port of the world shares
     * @param tls the TCP port's certificate, null while it has none: plaintext from loopback alone
     * @param trustedPeer whether a peer is a trusted proxy (D-trusted-proxies), whose links count as over TLS: it
     *     terminated it
     */
    public BotTransport(BotSettings settings, Consumer<NetEvent> sink, IntSupplier ordinals, Consumer<String> log, Hooks hooks,
            Supplier<SSLContext> tls, Predicate<InetAddress> trustedPeer) {
        this.settings = settings;
        this.sink = sink;
        this.ordinals = ordinals;
        this.log = log;
        this.hooks = hooks;
        this.tls = tls;
        this.trustedPeer = trustedPeer;
        this.timers = new ScheduledThreadPoolExecutor(1, r -> Thread.ofPlatform().name("bot-transport-timers").daemon().unstarted(r));
        this.timers.setRemoveOnCancelPolicy(true);
        this.jvmHandshakes = new Bucket(settings.handshakesPerSecond(), settings.handshakesPerSecond());
        timers.scheduleAtFixedRate(this::watch, 1, 1, TimeUnit.SECONDS);
    }

    /** A token bucket: {@code burst} at most, refilled at {@code refill} a second. */
    static final class Bucket {
        private final double burst;
        private final double refill;
        private double tokens;
        private long at = System.nanoTime();

        Bucket(double burst, double refill) {
            this.burst = burst;
            this.refill = refill;
            this.tokens = burst;
        }

        private void fill() {
            long now = System.nanoTime();
            tokens = Math.min(burst, tokens + (now - at) / 1e9 * refill);
            at = now;
        }

        /** Takes one: 0, or how many ms until one is there. */
        synchronized long take() {
            fill();
            if (tokens >= 1) {
                tokens -= 1;
                return 0;
            }
            return (long) Math.ceil((1 - tokens) / refill * 1000);
        }

        /** Full again: a new bucket is the same, so nothing is lost by forgetting it. */
        synchronized boolean idle() {
            fill();
            return tokens >= burst;
        }

        synchronized void give() {
            fill();
            tokens = Math.min(burst, tokens + 1);
        }
    }

    // ---- the world's clock ----

    /** The world's tick has started: what the world writes now waits for its flush point. */
    public void tickStarted() {
        inTick = true;
    }

    /** After a tick's update phase: every link sends what it holds, one write each. */
    public void flushPoint() {
        inTick = false;
        for (BotLink l : links) {
            l.flushPoint();
        }
    }

    boolean inTick() {
        return inTick;
    }

    // ---- accepting ----

    /**
     * {@code bot_transport_port}: links over TCP, TLS sniffed on the first five bytes, on {@code address} alone
     * ({@code bind_address}), every interface for null. The port it took.
     */
    public int listen(InetAddress address, int port) throws IOException {
        ServerSocket ss = new ServerSocket();
        ss.setReuseAddress(true);
        ss.bind(new InetSocketAddress(address, port));
        server = ss;
        Thread.ofVirtual().name("bot-accept-" + ss.getLocalPort()).start(() -> {
            while (!closing) {
                Socket s;
                try {
                    s = ss.accept();
                } catch (IOException e) {
                    if (closing || ss.isClosed()) {
                        return;
                    }
                    continue;
                }
                accepted(s);
            }
        });
        return ss.getLocalPort();
    }

    public int port() {
        return server == null ? -1 : server.getLocalPort();
    }

    /** A TCP connect: rated and counted before any TLS work, then opened on a thread of its own (§3.13). */
    private void accepted(Socket s) {
        String host = ClientAddresses.host(s.getInetAddress());
        boolean exempt = settings.exempt(host);
        if (!exempt && (handshakes.computeIfAbsent(host, h -> new Bucket(settings.handshakeBurst(), 1)).take() > 0
                || jvmHandshakes.take() > 0)) {
            closeQuietly(s);
            return;
        }
        if (!reserve(host)) {
            closeQuietly(s);
            return;
        }
        Thread.ofVirtual().name("bot-open-" + s.getPort()).start(() -> {
            BotLink.Pipe pipe;
            boolean overTls;
            try {
                s.setTcpNoDelay(true);
                s.setSoTimeout(10_000);
                InputStream raw = s.getInputStream();
                byte[] first = raw.readNBytes(5);
                overTls = first.length == 5 && (first[0] & 0xFF) >= 20 && (first[0] & 0xFF) <= 23 && first[1] == 3;
                InputStream in;
                OutputStream out;
                if (overTls) {
                    SSLContext context = tls == null ? null : tls.get();
                    if (context == null) {
                        throw new IOException("no certificate");
                    }
                    SSLSocket ssl = (SSLSocket) context.getSocketFactory().createSocket(s, new ByteArrayInputStream(first), true);
                    ssl.setUseClientMode(false);
                    ssl.startHandshake();
                    in = ssl.getInputStream();
                    out = new java.io.BufferedOutputStream(ssl.getOutputStream(), 64 * 1024);
                } else {
                    in = new SequenceInputStream(new ByteArrayInputStream(first), raw);
                    out = new java.io.BufferedOutputStream(s.getOutputStream(), 64 * 1024);
                }
                s.setSoTimeout(0);
                pipe = streams(s, in, out);
                if (!overTls && !s.getInetAddress().isLoopbackAddress()) {
                    BotLink refused = new BotLink(this, pipe, host, false, false);
                    links.add(refused);
                    refused.start();
                    refused.fail(BotWire.TLS_REQUIRED, "TLS required: connect with TLS, or over WebSocket (wss://)");
                    return;
                }
            } catch (IOException | RuntimeException e) {
                release(host, true);
                closeQuietly(s);
                return;
            }
            BotLink l = new BotLink(this, pipe, host, overTls, false);
            links.add(l);
            l.start();
        });
    }

    /**
     * A WebSocket the world's port upgraded with the subprotocol {@code fastrsc-bot.1}, its client {@code host} as
     * {@link ClientAddresses} names it. Over TLS, or from a trusted proxy that terminated it, or from loopback; else
     * refused. The upgrade's thread.
     */
    public void takeWebSocket(Socket s, Wire.Link wire, String host) {
        Wire.Handshake h = wire.handshake();
        boolean secure = h != null && h.tls() || trustedPeer.test(s.getInetAddress()) || s.getInetAddress().isLoopbackAddress();
        BotLink.Pipe pipe = new BotLink.Pipe() {
            public int read(byte[] b, int off, int len) throws IOException {
                if (off == 0 && len == b.length) {
                    return wire.read(b);
                }
                byte[] t = new byte[len];
                int n = wire.read(t);
                if (n > 0) {
                    System.arraycopy(t, 0, b, off, n);
                }
                return n;
            }

            public void write(byte[] b, int len) throws IOException {
                wire.write(b, len);
            }

            public void flush() throws IOException {
                wire.flush();
            }

            public void close() {
                closeQuietly(s);
            }
        };
        if (closing) {
            closeQuietly(s);
            return;
        }
        if (!reserve(host)) {
            BotLink refused = new BotLink(this, pipe, host, secure, true);
            refused.counted = false;
            links.add(refused);
            refused.start();
            refused.fail(BotWire.TOO_MANY, "too many links from your address: open your bots as channels of one link per world");
            return;
        }
        BotLink l = new BotLink(this, pipe, host, secure, true);
        links.add(l);
        l.start();
        if (!secure) {
            l.fail(BotWire.TLS_REQUIRED, "TLS required: connect with wss://");
        }
    }

    private static BotLink.Pipe streams(Socket s, InputStream in, OutputStream out) {
        return new BotLink.Pipe() {
            public int read(byte[] b, int off, int len) throws IOException {
                return in.read(b, off, len);
            }

            public void write(byte[] b, int len) throws IOException {
                out.write(b, 0, len);
            }

            public void flush() throws IOException {
                out.flush();
            }

            public void close() {
                closeQuietly(s);
            }
        };
    }

    private static void closeQuietly(java.io.Closeable c) {
        try {
            c.close();
        } catch (IOException e) {
            // closing anyway
        }
    }

    // ---- per-host counts ----

    /** A link from {@code host} counted, open and pending, unless past either cap. */
    private synchronized boolean reserve(String host) {
        int[] c = perHost.computeIfAbsent(host, h -> new int[3]);
        if (!settings.exempt(host) && (c[0] >= settings.maxLinksPerIp() || c[1] >= settings.maxPendingPerIp())) {
            if (c[0] == 0 && c[2] == 0) {
                perHost.remove(host);
            }
            return false;
        }
        c[0]++;
        c[1]++;
        return true;
    }

    private synchronized void release(String host, boolean pending) {
        int[] c = perHost.get(host);
        if (c == null) {
            return;
        }
        c[0]--;
        if (pending) {
            c[1]--;
        }
        if (c[0] <= 0 && c[2] <= 0) {
            perHost.remove(host);
        }
    }

    synchronized void welcomed(BotLink l) {
        int[] c = perHost.get(l.host);
        if (c != null && l.counted) {
            c[1]--;
        }
    }

    void linkLost(BotLink l) {
        if (links.remove(l) && l.counted) {
            release(l.host, !l.welcomed);
        }
    }

    private synchronized int botChannels(String host) {
        int[] c = perHost.get(host);
        return c == null ? 0 : c[2];
    }

    private synchronized void channelCounted(String host, int delta) {
        int[] c = perHost.computeIfAbsent(host, h -> new int[3]);
        c[2] += delta;
        if (c[0] <= 0 && c[2] <= 0) {
            perHost.remove(host);
        }
    }

    /** A channel ended: its host's count down, and it no longer the one its account is looked up by. */
    void ended(BotChannel c) {
        byName.remove(c.name, c);
        if (c.counted.compareAndSet(true, false)) {
            channelCounted(c.host, -1);
        }
    }

    /** A refused open's bucket token given back, so a swarm's refusals cost its host nothing (§5.1). */
    void refund(String host) {
        Bucket b = opens.get(host);
        if (b != null) {
            b.give();
        }
    }

    private long swept = System.nanoTime();

    /** Hellos overdue and links silent too long, closed, once a second; full buckets forgotten, once a minute. */
    private void watch() {
        long now = System.nanoTime();
        if (now - swept > TimeUnit.MINUTES.toNanos(1)) {
            swept = now;
            opens.values().removeIf(Bucket::idle);
            handshakes.values().removeIf(Bucket::idle);
        }
        long silence = TimeUnit.SECONDS.toNanos(3L * settings.heartbeatSeconds());
        for (BotLink l : links) {
            if (!l.welcomed && now - l.opened > TimeUnit.SECONDS.toNanos(10)) {
                l.kill("no HELLO in 10 s");
            } else if (now - l.lastRead > silence) {
                l.kill("nothing read in " + TimeUnit.NANOSECONDS.toSeconds(silence) + " s");
            }
        }
    }

    // ---- opening ----

    /** An OPEN on {@code l}: refused, reattached, or handed to the world as its login. Link reader. */
    void open(BotLink l, BotWire.In p) throws BotWire.ProtocolException {
        int channel = p.uvInt(Integer.MAX_VALUE >> 1);
        int version = p.uvInt(Integer.MAX_VALUE);
        String username = p.str(64);
        String token = p.str(64);
        long uid = p.i64();
        byte[] limits = p.bytes(1024);
        l.reopened(channel);
        if (l.has(channel)) {
            throw new BotWire.ProtocolException(BotWire.PROTOCOL_ERROR, "a second OPEN of channel " + channel);
        }
        if (l.channels() >= settings.maxChannels()) {
            l.opened(channel, BotWire.BOT_LIMIT, 6, 0);
            return;
        }
        // The custom family alone: the 235 family's channel is not built.
        if (version < 10000) {
            l.opened(channel, BotWire.NOT_TAKEN, 5, 0);
            return;
        }
        String name = sanitize(username);
        if (name.isEmpty() || name.length() > 20 || !fastrsc.server.login.LoginTokens.shaped(token)) {
            l.opened(channel, BotWire.TOKEN_REJECTED, 3, 0);
            return;
        }
        if (l.opensInFlight() >= settings.opensInFlight()) {
            l.opened(channel, BotWire.THROTTLED, 7, 50);
            return;
        }
        boolean exempt = settings.exempt(l.host);
        if (!exempt) {
            long wait = opens.computeIfAbsent(l.host, h -> new Bucket(settings.openBurst(), settings.openRefill())).take();
            if (wait > 0) {
                l.opened(channel, BotWire.THROTTLED, 7, (int) Math.min(wait, Integer.MAX_VALUE));
                return;
            }
        }
        byte[] hash = fastrsc.server.login.LoginTokens.digest(token);
        BotChannel held = byName.get(name);
        if (held != null && !mayTakeUp(publicOnly, l.host, held.host)) {
            // Refused as the login would be, and the held channel left the one a reattach finds.
            refund(l.host);
            log.accept("bot link " + l.id + " from " + l.host + ": refusing the reattach of " + name + ", whose login was from "
                    + (ClientAddresses.isPublic(held.host) ? "a public address" : "an address not public") + " (public_clients_only)");
            l.opened(channel, BotWire.REFUSED, 8, 0);
            return;
        }
        if (held != null && held.tryReattach(l, channel, hash)) {
            return;
        }
        if (!exempt && botChannels(l.host) >= settings.maxPlayersPerIp()) {
            refund(l.host);
            l.opened(channel, BotWire.BOT_LIMIT, 6, 0);
            return;
        }
        BotChannel c = new BotChannel(this, ordinals.getAsInt(), l, channel, name, hash);
        l.openSent();
        l.put(channel, c);
        // An older channel of the account stays until it leaves; the newer is what a reattach finds, and the world answers
        // it as a second login of the account.
        byName.put(name, c);
        channelCounted(l.host, 1);
        c.start(loginFrame(version, username, token, uid, limits));
    }

    /**
     * The custom client's login packet in its plain mode (LoginPacketHandler.java:476-535): not reconnecting, the version,
     * the name, the token in the password's place, the uid, then the client's limitations as it sent them; framed as the
     * custom client frames it, a u16 length counting the opcode.
     */
    static byte[] loginFrame(int version, String username, String token, long uid, byte[] limits) {
        java.io.ByteArrayOutputStream b = new java.io.ByteArrayOutputStream(64 + limits.length);
        b.write(0);
        b.write(version >>> 24);
        b.write(version >>> 16);
        b.write(version >>> 8);
        b.write(version);
        b.writeBytes(username.getBytes(StandardCharsets.ISO_8859_1));
        b.write('\n');
        if (version >= 10010 && version != 10069) {
            b.write(0);
        }
        b.writeBytes(token.getBytes(StandardCharsets.ISO_8859_1));
        b.write('\n');
        for (int i = 7; i >= 0; i--) {
            b.write((int) (uid >>> (i * 8)));
        }
        b.writeBytes(limits);
        byte[] payload = b.toByteArray();
        byte[] frame = new byte[3 + payload.length];
        int length = 1 + payload.length;
        frame[0] = (byte) (length >> 8);
        frame[1] = (byte) length;
        frame[2] = 0;
        System.arraycopy(payload, 0, frame, 3, payload.length);
        return frame;
    }

    /** The login's sanitizing (Logins.sanitize), lower case: an account's one name for a reattach. */
    static String sanitize(String username) {
        if (username.indexOf('\n') >= 0 || username.indexOf('\r') >= 0) {
            return "";
        }
        return username.replaceAll("[^=,\\da-zA-Z\\s]|(?<!,)\\s", " ").trim().toLowerCase(java.util.Locale.ROOT);
    }

    /** Links open, for a test and the metrics. */
    public int links() {
        return links.size();
    }

    /** Bytes every link has read and written, as sent, since the world started. */
    final java.util.concurrent.atomic.LongAdder readBytes = new java.util.concurrent.atomic.LongAdder();
    final java.util.concurrent.atomic.LongAdder writtenBytes = new java.util.concurrent.atomic.LongAdder();

    /**
     * One open link: its channels and opens not yet answered, the most it has had waiting to be written, its bytes read
     * and written, how long the write under way has taken (0 for none), and how long since a write ended.
     */
    record LinkStats(int id, int channels, int opensInFlight, long queuePeak, long bytesIn, long bytesOut, long writingNanos,
            long sinceWriteNanos) {}

    /**
     * The open links together, for the metrics, which label no series by link: links come and go by the hundred, each
     * with an id of its own. Channels and opens in flight summed and the most channels on one link; the rest the most of
     * any link; bytes every link's since the world started.
     */
    public record LinkTotals(int links, int channels, int channelsMax, int opensInFlight, long queuePeakMax, long writingNanosMax,
            long sinceWriteNanosMax, long readBytes, long writtenBytes) {}

    public LinkTotals linkTotals() {
        long now = System.nanoTime();
        int n = 0;
        int channels = 0;
        int channelsMax = 0;
        int opens = 0;
        long peak = 0;
        long writing = 0;
        long since = 0;
        for (BotLink l : links) {
            LinkStats s = l.stats(now);
            n++;
            channels += s.channels();
            channelsMax = Math.max(channelsMax, s.channels());
            opens += s.opensInFlight();
            peak = Math.max(peak, s.queuePeak());
            writing = Math.max(writing, s.writingNanos());
            since = Math.max(since, s.sinceWriteNanos());
        }
        return new LinkTotals(n, channels, channelsMax, opens, peak, writing, since, readBytes.sum(), writtenBytes.sum());
    }

    @Override
    public void close() {
        closing = true;
        if (server != null) {
            closeQuietly(server);
        }
        for (BotLink l : links) {
            l.fail(BotWire.STOPPING, "the world is stopping");
        }
        timers.schedule(() -> {
            for (BotLink l : links) {
                l.kill();
            }
        }, 2, TimeUnit.SECONDS);
        timers.schedule(timers::shutdown, 3, TimeUnit.SECONDS);
    }
}
