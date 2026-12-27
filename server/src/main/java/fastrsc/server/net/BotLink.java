package fastrsc.server.net;

import java.io.BufferedInputStream;
import java.io.IOException;
import java.io.InputStream;
import java.util.ArrayList;
import java.util.List;
import java.util.Map;
import java.util.concurrent.ConcurrentHashMap;
import java.util.concurrent.TimeUnit;
import java.util.concurrent.atomic.AtomicBoolean;
import java.util.concurrent.atomic.AtomicInteger;

/**
 * One bot transport link (docs/bot-transport.md §3, §12.2): a connection's preamble and HELLO, its session token checked,
 * then its frames demultiplexed to its channels on the JVM's worlds. What it sends for a world waits in that world's
 * buffer, written as one batch ended by BATCH at the world's flush point (after its tick's update phase), or 5 ms after
 * the world's first write between ticks (§3.7); a frame of no world waits in the link's own. The worlds' game threads
 * write into their buffers at once, under one lock. With zstd granted, every byte after WELCOME is one zstd stream,
 * compressed and flushed a batch at a time on the writer's thread (§7).
 */
final class BotLink implements BotTransport.Opener {

    /** The link's byte stream, whichever wire carries it. */
    interface Pipe {
        /** Up to {@code len} bytes into {@code buf} at {@code off}; -1 at the end. */
        int read(byte[] buf, int off, int len) throws IOException;

        void write(byte[] b, int len) throws IOException;

        void flush() throws IOException;

        /** Closes at once: the peer is gone, or does not keep up. */
        void close();

        /**
         * Ends as the wire ends a link it closes in order: a WebSocket's Close of {@code status} (RFC 6455 §7.4.1), the
         * socket closed once the client's answers it; TCP's socket closed at once.
         */
        default void close(int status) {
            close();
        }

        /** What is written from now goes uncompressed by the wire: the link's own zstd compresses it (§7.3). */
        default void stopDeflating() {}
    }

    /** The most of a batch written as one WebSocket message: a peer's message limit is never met by a crowded tick. */
    static final int CHUNK = 256 * 1024;
    private static final long BETWEEN_TICKS_NANOS = TimeUnit.MILLISECONDS.toNanos(5);

    private static final AtomicInteger IDS = new AtomicInteger();

    final int id = IDS.incrementAndGet();
    private final BotTransport transport;
    private final Pipe pipe;
    final String host;
    final boolean tls;
    final boolean webSocket;
    volatile String client = "";
    private final Map<Integer, BotChannel> channels;
    private final AtomicInteger opensInFlight = new AtomicInteger();
    /**
     * The ids the server has sent CLOSED for and the client has not opened again: what it still sends for one, DATA or
     * CLOSE written before the CLOSED reached it, is dropped (§3.6).
     */
    private final java.util.Set<Integer> closedByServer = ConcurrentHashMap.newKeySet();

    /**
     * Guards what follows; the writer waits on {@link #wake}. Not a monitor: a writer in {@code Object.wait} here can stay
     * mounted on its carrier for every wait (JFR's pinned reason "Native or VM frame on stack", JDK 27.0.1), and a few such
     * writers hold every carrier, which stops all of the JVM's virtual threads.
     */
    private final java.util.concurrent.locks.ReentrantLock lock = new java.util.concurrent.locks.ReentrantLock();
    private final java.util.concurrent.locks.Condition wake = lock.newCondition();
    /**
     * What waits to be written of one world, or of none: its frames, when the first came, whether its flush point asked
     * for it, and how many batches of it have gone (a channel's 4 MiB is counted within one). Under {@link #lock}.
     */
    private static final class Pending {
        /** Its world; null for the link's own. */
        final BotTransport.World world;
        BotWire.Out out = new BotWire.Out(4096);
        long first;
        boolean flushAsked;
        long generation;
        /** Whether the writer was woken for what waits. */
        boolean woke;
        /** Where WELCOME ends, in the link's own: the bytes before it go uncompressed. */
        int plainUntil;

        Pending(BotTransport.World world) {
            this.world = world;
        }

        boolean due(long now) {
            return out.size() > 0 && (flushAsked || (world == null || !world.inTick()) && now - first >= BETWEEN_TICKS_NANOS);
        }
    }

    /** The link's own frames: WELCOME, PING, PONG, ERROR, and OPENED refusals of no world. */
    private final Pending own = new Pending(null);
    /** Each attached world's, by its slot. */
    private Pending[] byWorld = new Pending[0];
    private BotWire.Out spare = new BotWire.Out(4096);
    private long seq;
    /** Under {@link #lock}: whether what follows WELCOME is compressed. */
    private boolean zstdOn;
    /** The window zstd was granted with, as a log; the writer's alone, as is {@link #zstd} and {@link #wire}. */
    private volatile int zstdWindowLog;
    private BotZstd zstd;
    private BotWire.Out wire;
    private boolean failing;
    /** The ERROR's code, once {@link #failing}. */
    private int failCode;
    private long lastSent = System.nanoTime();
    volatile long lastRead = System.nanoTime();
    final long opened = System.nanoTime();
    volatile boolean welcomed;
    /** HELLO's session token and its SHA-256, which every channel of the link logs in with; set before WELCOME. */
    volatile String sessionToken;
    volatile byte[] sessionHash;
    /** The user its session is of, 0 for none: whose a held OPEN of it is (D-hosted-family). */
    volatile long user;
    /** When the session token was last checked, in {@code System.nanoTime}. */
    volatile long sessionChecked = System.nanoTime();
    /** A check of the session asked within 5 s of the last, which the transport's watch makes once they have passed. */
    volatile boolean recheckDue;
    /** Its session token found to open nothing: its channels being logged out before it ends (BotTransport.recheck). */
    volatile boolean signingOut;
    /** Whether the transport counted it against its host's links; a link refused at once is not. */
    volatile boolean counted = true;
    /** Which of its host's counts holds it: pending until HELLO is taken ({@link BotTransport#admit}). */
    volatile int countedAs = BotTransport.PENDING;
    /**
     * Whether HELLO's token is a browser token the website minted (one character's): the browser client's link.
     * A deliberate deviation (design §2, D-browser-link).
     */
    volatile boolean browser;
    /** What its WebSocket upgrade said of the client; null over TCP. */
    volatile Wire.Handshake upgrade;

    /** The link as the log names it. */
    @Override
    public String label() {
        return (browser ? "browser link " : "bot link ") + id;
    }

    @Override
    public String host() {
        return host;
    }

    @Override
    public boolean tls() {
        return tls;
    }

    @Override
    public String client() {
        return client;
    }

    @Override
    public boolean browser() {
        return browser;
    }

    @Override
    public Wire.Handshake upgrade() {
        return upgrade;
    }

    /** Its session token checked again ({@link BotTransport#recheck}). */
    @Override
    public void notYours() {
        transport.recheck(this);
    }
    private final AtomicBoolean lost = new AtomicBoolean();
    private volatile boolean dead;
    /** The most this link has had waiting to be written, for the metrics. */
    private volatile long queuePeak;
    /** Why the link ended, the first cause named; logged once it has. */
    private final java.util.concurrent.atomic.AtomicReference<String> endedBy = new java.util.concurrent.atomic.AtomicReference<>();
    /** The reader's and the writer's alone; read for the metrics and the end's line. */
    private volatile long bytesIn;
    private volatile long bytesOut;
    /** When the write under way began, 0 for none; and when the last one ended. */
    private volatile long writeStarted;
    private volatile long lastWritten = opened;

    BotLink(BotTransport transport, Pipe pipe, String host, boolean tls, boolean webSocket) {
        this(transport, pipe, host, tls, webSocket, new ConcurrentHashMap<>());
    }

    /** With {@code channels} for its channel map, a concurrent one, for a test. */
    BotLink(BotTransport transport, Pipe pipe, String host, boolean tls, boolean webSocket, Map<Integer, BotChannel> channels) {
        this.channels = channels;
        this.transport = transport;
        this.pipe = pipe;
        this.host = host;
        this.tls = tls;
        this.webSocket = webSocket;
    }

    void start() {
        Thread.ofVirtual().name("bot-link-" + id + "-read").start(this::readLoop);
        Thread.ofVirtual().name("bot-link-" + id + "-write").start(this::writeLoop);
    }

    @Override
    public int channels() {
        return channels.size();
    }

    /** The link's channels now. */
    java.util.List<BotChannel> channelList() {
        return java.util.List.copyOf(channels.values());
    }

    long queuePeak() {
        return queuePeak;
    }

    /** What the metrics show of the link at {@code now}. */
    BotTransport.LinkStats stats(long now) {
        long started = writeStarted;
        return new BotTransport.LinkStats(id, channels.size(), opensInFlight.get(), queuePeak, bytesIn, bytesOut,
                started == 0 ? 0 : now - started, now - lastWritten);
    }

    /** Names why the link ends, unless a cause already has. */
    private void endedBy(String why) {
        var _ = endedBy.compareAndSet(null, why);
    }

    /** What waits to be written for {@code w}, or of no world for null, for a test. */
    byte[] pendingBytes(BotTransport.World w) {
        lock.lock();
        try {
            Pending p = w == null ? own : pending(w);
            return java.util.Arrays.copyOf(p.out.array(), p.out.size());
        } finally {
            lock.unlock();
        }
    }

    /** {@code w}'s buffer, made when its slot is new or held a world since detached. Under {@link #lock}. */
    private Pending pending(BotTransport.World w) {
        if (w.slot >= byWorld.length) {
            byWorld = java.util.Arrays.copyOf(byWorld, w.slot + 1);
        }
        Pending p = byWorld[w.slot];
        if (p == null || p.world != w) {
            p = new Pending(w);
            byWorld[w.slot] = p;
        }
        return p;
    }

    /** {@code w} detached: what waits of it dropped. */
    void forgetWorld(BotTransport.World w) {
        lock.lock();
        try {
            if (w.slot < byWorld.length && byWorld[w.slot] != null && byWorld[w.slot].world == w) {
                byWorld[w.slot] = null;
            }
        } finally {
            lock.unlock();
        }
    }

    /** The bytes waiting in every buffer. Under {@link #lock}. */
    private long waiting() {
        long n = own.out.size();
        for (Pending p : byWorld) {
            if (p != null) {
                n += p.out.size();
            }
        }
        return n;
    }

    @Override
    public int opensInFlight() {
        return opensInFlight.get();
    }

    @Override
    public boolean signingOut() {
        return signingOut;
    }

    @Override
    public String sessionToken() {
        return sessionToken;
    }

    @Override
    public byte[] sessionHash() {
        return sessionHash;
    }

    @Override
    public long user() {
        return user;
    }

    @Override
    public void openSent() {
        opensInFlight.incrementAndGet();
    }

    @Override
    public void openAnswered() {
        opensInFlight.decrementAndGet();
    }

    @Override
    public boolean has(int channel) {
        return channels.containsKey(channel);
    }

    /** Whether {@code c} is still one of its channels. */
    boolean holds(BotChannel c) {
        return channels.get(c.id) == c;
    }

    /** Whether it has ended: its socket closed. */
    boolean dead() {
        return dead;
    }

    @Override
    public void put(int channel, BotChannel c) {
        channels.put(channel, c);
    }

    /** The channel's id free again on this link, if it still names {@code c}. */
    @Override
    public void forget(int channel, BotChannel c) {
        channels.remove(channel, c);
    }

    /** The server ends channel {@code channel}, if it still names {@code c}: CLOSED with {@code reason}, after what was written. */
    @Override
    public void closeChannel(int channel, BotChannel c, int reason) {
        if (channels.get(channel) != c) {
            return;
        }
        // Marked before it goes: the reader, which looks the id up without a lock, never finds it neither open nor closed.
        closedByServer.add(channel);
        if (channels.remove(channel, c)) {
            control(c.world, BotWire.CLOSED, new BotWire.Out(8).uv(channel).u8(reason));
        }
    }

    /** An OPEN of {@code channel}: the client has its CLOSED, so what comes for the id from now on is the new channel's. */
    @Override
    public void reopened(int channel) {
        closedByServer.remove(channel);
    }

    // ---- reading ----

    private void readLoop() {
        try {
            InputStream in = new BufferedInputStream(new InputStream() {
                public int read() throws IOException {
                    byte[] one = new byte[1];
                    return read(one, 0, 1) < 0 ? -1 : one[0] & 0xFF;
                }

                public int read(byte[] b, int off, int len) throws IOException {
                    int n = pipe.read(b, off, len);
                    if (n > 0) {
                        bytesIn += n;
                        transport.readBytes.add(n);
                    }
                    return n;
                }
            }, 16 * 1024);
            byte[] preamble = in.readNBytes(5);
            if (preamble.length < 5) {
                endedBy("closed by the client before its preamble");
                return;
            }
            for (int i = 0; i < 4; i++) {
                if (preamble[i] != BotWire.PREAMBLE[i]) {
                    throw new BotWire.ProtocolException(BotWire.BAD_PREAMBLE, "not a bot transport link");
                }
            }
            if (preamble[4] != BotWire.PROTOCOL) {
                throw new BotWire.ProtocolException(BotWire.UNSUPPORTED, "protocol " + preamble[4] + " is not served; "
                        + BotWire.PROTOCOL + " is: update the launcher");
            }
            BotWire.Frame hello = BotWire.read(in, BotWire.MAX_FRAME);
            if (hello == null) {
                endedBy("closed by the client before its HELLO");
                return;
            }
            if (hello.data() || hello.type() != BotWire.HELLO) {
                throw new BotWire.ProtocolException(BotWire.PROTOCOL_ERROR, "HELLO first");
            }
            BotWire.In h = new BotWire.In(hello.payload());
            client = h.str(256).replaceAll("[^\\x20-\\x7e]", "?");
            String session = h.str(64);
            long capabilities = h.more() ? h.uv() : 0;
            boolean offered = (capabilities & BotWire.ZSTD) != 0;
            int window = 0;
            if (offered) {
                window = h.u8();
                if (window < BotWire.MIN_WINDOW_LOG) {
                    throw new BotWire.ProtocolException(BotWire.PROTOCOL_ERROR, "zstd_max_window_log " + window + ", below zstd's least, "
                            + BotWire.MIN_WINDOW_LOG);
                }
            }
            byte[] hash = fastrsc.server.login.SessionTokens.digest(session);
            fastrsc.server.login.SessionTokens.Opens opens = fastrsc.server.login.SessionTokens.shaped(session)
                    ? transport.sessionKind(hash) : fastrsc.server.login.SessionTokens.Opens.of(fastrsc.server.login.SessionTokens.Kind.NONE);
            fastrsc.server.login.SessionTokens.Kind kind = opens.kind();
            // A browser has no zstd: its link, one player's, is taken without it from anywhere, compressed by its WebSocket's
            // permessage-deflate, and is held to a cap of its own per host: a deliberate deviation (design §2, D-browser-link).
            if (!offered && kind != fastrsc.server.login.SessionTokens.Kind.BROWSER && transport.settings.compressionRequired(host)) {
                // zstd required from any host but loopback: a deliberate deviation (design §2, D-bot-transport).
                throw new BotWire.ProtocolException(BotWire.COMPRESSION_REQUIRED, "zstd required: offer it in HELLO (capabilities"
                        + " bit 0 and zstd_max_window_log); only a link from loopback may go uncompressed");
            }
            if (kind == fastrsc.server.login.SessionTokens.Kind.NONE) {
                throw new BotWire.ProtocolException(BotWire.SESSION_REJECTED, "the session token is unknown, lapsed or revoked: sign"
                        + " in again");
            }
            browser = kind == fastrsc.server.login.SessionTokens.Kind.BROWSER;
            if (!transport.admit(this, browser)) {
                throw new BotWire.ProtocolException(BotWire.TOO_MANY, browser ? "too many browser links from your address"
                        : "too many links from your address: open your bots as channels of one link per JVM");
            }
            sessionToken = session;
            sessionHash = hash;
            user = opens.user();
            sessionChecked = System.nanoTime();
            boolean zstd = offered && transport.settings.compression();
            if (zstd) {
                pipe.stopDeflating();
            }
            welcome(zstd ? Math.min(window, BotWire.MAX_WINDOW_LOG) : 0);
            while (true) {
                BotWire.Frame f = BotWire.read(in, BotWire.MAX_FRAME);
                if (f == null) {
                    endedBy("closed by the client");
                    return;
                }
                lastRead = System.nanoTime();
                if (f.data()) {
                    BotChannel c = channels.get(f.channel());
                    if (c == null && closedByServer.contains(f.channel())) {
                        continue;
                    }
                    if (c == null || !c.received(this, f.channel(), f.payload())) {
                        throw new BotWire.ProtocolException(BotWire.PROTOCOL_ERROR, "DATA on channel " + f.channel() + ", not open");
                    }
                    continue;
                }
                BotWire.In p = new BotWire.In(f.payload());
                switch (f.type()) {
                    case BotWire.OPEN -> transport.open(this, p);
                    case BotWire.CLOSE -> {
                        int channel = p.uvInt(Integer.MAX_VALUE);
                        BotChannel c = channels.remove(channel);
                        if (c == null && closedByServer.contains(channel)) {
                            // Crossed the server's CLOSED, which answers it.
                            continue;
                        }
                        if (c == null) {
                            throw new BotWire.ProtocolException(BotWire.PROTOCOL_ERROR, "CLOSE of channel " + channel + ", not open");
                        }
                        c.detach(this, true);
                        control(c.world, BotWire.CLOSED, new BotWire.Out(8).uv(channel).u8(BotWire.ANSWER));
                    }
                    case BotWire.PING -> answer(BotWire.PONG, new BotWire.Out(10).uv(p.uv()));
                    case BotWire.BATCH -> {
                        long seq = p.uv();
                        // Answered here, on the link's reader, never by a world's tick: an echo, as PONG is.
                        if (p.more() && (p.uv() & BotWire.ACK_WANTED) != 0) {
                            answer(BotWire.ACK, new BotWire.Out(10).uv(seq));
                        }
                    }
                    case BotWire.PONG -> {}
                    case BotWire.ERROR -> {
                        endedBy("ended by its client: ERROR " + p.uv() + " " + p.str(1024).replaceAll("[^\\x20-\\x7e]", "?"));
                        return;
                    }
                    default -> throw new BotWire.ProtocolException(BotWire.PROTOCOL_ERROR, "control frame " + f.type() + " from a client");
                }
            }
        } catch (BotWire.ProtocolException e) {
            fail(e.code, e.getMessage());
        } catch (IOException | RuntimeException e) {
            // A close by either side; the server's names its cause first.
            endedBy("read failed: " + e);
        } finally {
            lost();
        }
    }

    /** WELCOME's body: the realm, its worlds and the link's limits, with zstd's window where it is not 0. */
    static BotWire.Out welcomeBody(BotTransport transport, int zstdWindowLog) {
        BotSettings s = transport.settings;
        java.util.List<BotTransport.World> worlds = java.util.List.copyOf(transport.worlds());
        BotWire.Out w = new BotWire.Out(512).uv(BotWire.PROTOCOL).uv(zstdWindowLog > 0 ? BotWire.ZSTD : 0).str(transport.realm)
                .uv(worlds.size());
        for (BotTransport.World x : worlds) {
            w.uv(x.number);
        }
        // The JVM's worlds are one realm's, whose configs are one (docs/launcher-tunnel.md §6). The hold is the activity
        // time-out, the most a lost channel's player stays with no packet.
        w.uv(s.maxChannels()).uv(BotWire.MAX_FRAME).uv(s.opensInFlight()).uv(s.heartbeatSeconds())
                .uv(fastrsc.server.player.PlayerEvents.CLIENT_TIMEOUT_MS / 1000)
                .bytes(worlds.isEmpty() ? new byte[0] : worlds.getFirst().hooks.configFrame());
        return w;
    }

    /** WELCOME, uncompressed; with a {@code zstdWindowLog} other than 0, every byte after it compressed with that window. */
    private void welcome(int zstdWindowLog) {
        BotWire.Out w = welcomeBody(transport, zstdWindowLog);
        welcomed = true;
        this.zstdWindowLog = zstdWindowLog;
        transport.log.accept(label() + " from " + host + " up: " + client
                + (zstdWindowLog > 0 ? ", zstd" : ", plain"));
        lock.lock();
        try {
            if (dead) {
                return;
            }
            own.out.frame(BotWire.control(BotWire.WELCOME), w);
            if (zstdWindowLog > 0) {
                zstdOn = true;
                own.plainUntil = own.out.size();
            }
            queued(own);
            own.flushAsked = true;
            wake.signalAll();
        } finally {
            lock.unlock();
        }
    }

    /** Whether the link's bytes after WELCOME are compressed, for a test. */
    boolean compressed() {
        return zstdWindowLog > 0;
    }

    /**
     * Ends the link with ERROR: what was queued for it before, its worlds' frames among them, written first, then the
     * ERROR, then the link closed; anything queued after is dropped, so the ERROR is its last frame. Any thread.
     */
    void fail(int code, String text) {
        lock.lock();
        try {
            if (failing || dead) {
                return;
            }
            failing = true;
            failCode = code;
            for (Pending p : byWorld) {
                if (p != null && p.out.size() > 0) {
                    p.flushAsked = true;
                }
            }
            BotWire.Out e = new BotWire.Out(64 + text.length()).uv(code).str(text);
            if (own.out.size() == 0) {
                own.first = System.nanoTime();
            }
            own.out.frame(BotWire.control(BotWire.ERROR), e);
            own.flushAsked = true;
            wake.signalAll();
        } finally {
            lock.unlock();
        }
        endedBy("ERROR " + code + " " + text);
        transport.timers.schedule(() -> kill(), 5, TimeUnit.SECONDS);
    }

    /** The socket closed for {@code why}: the reader ends, and with it the link. */
    void kill(String why) {
        endedBy(why);
        kill();
    }

    /** The socket closed: the reader ends, and with it the link. */
    void kill() {
        end(-1);
    }

    /** Ended in order for {@code why}, the wire's close saying {@code status}: the reader ends, and with it the link. */
    private void end(String why, int status) {
        endedBy(why);
        end(status);
    }

    private void end(int status) {
        dead = true;
        if (status < 0) {
            pipe.close();
        } else {
            pipe.close(status);
        }
        lock.lock();
        try {
            wake.signalAll();
        } finally {
            lock.unlock();
        }
    }

    /** The link has ended: its channels detached in id order, as every socket lost at once. */
    private void lost() {
        if (!lost.compareAndSet(false, true)) {
            return;
        }
        boolean erring;
        lock.lock();
        try {
            erring = failing;
        } finally {
            lock.unlock();
        }
        // A failing link closes once its writer has written the ERROR, or at fail's timer: not before.
        if (!erring) {
            kill();
        }
        List<Map.Entry<Integer, BotChannel>> held = new ArrayList<>(channels.entrySet());
        held.sort(Map.Entry.comparingByKey());
        channels.clear();
        for (Map.Entry<Integer, BotChannel> e : held) {
            e.getValue().detach(this, false);
        }
        transport.linkLost(this);
        long now = System.nanoTime();
        long started = writeStarted;
        transport.log.accept(label() + " from " + host + " ended after " + TimeUnit.NANOSECONDS.toSeconds(now - opened) + " s: "
                + (endedBy.get() == null ? "lost" : endedBy.get()) + "; " + held.size() + " channels, " + bytesOut / 1024 + " KiB out, "
                + bytesIn / 1024 + " KiB in, last write " + TimeUnit.NANOSECONDS.toMillis(now - lastWritten) + " ms ago"
                + (started == 0 ? "" : ", a write under way " + TimeUnit.NANOSECONDS.toMillis(now - started) + " ms"));
    }

    // ---- writing ----

    /** A control frame in {@code w}'s batch, or the link's own for null, in order with every frame before it there. */
    void control(BotTransport.World w, int type, BotWire.Out body) {
        lock.lock();
        try {
            if (dead || failing) {
                return;
            }
            Pending p = w == null ? own : pending(w);
            if (p.out.size() == 0) {
                p.first = System.nanoTime();
            }
            p.out.frame(BotWire.control(type), body);
            queued(p);
        } finally {
            lock.unlock();
        }
    }

    /** A control frame of the link's own, written at once after what waits there: an answer the client times. */
    private void answer(int type, BotWire.Out body) {
        lock.lock();
        try {
            if (dead || failing) {
                return;
            }
            if (own.out.size() == 0) {
                own.first = System.nanoTime();
            }
            own.out.frame(BotWire.control(type), body);
            own.flushAsked = true;
            queued(own);
            wake.signalAll();
        } finally {
            lock.unlock();
        }
    }

    @Override
    public void held(BotTransport.World w, int channel) {
        control(w, BotWire.HELD, new BotWire.Out(8).uv(channel));
    }

    @Override
    public void opened(BotTransport.World w, int channel, int status, int code, int retryAfterMs) {
        control(w, BotWire.OPENED, new BotWire.Out(16).uv(channel).u8(status).u8(code).uv(retryAfterMs));
    }

    /** {@code c}'s bytes as DATA on {@code channel}; past a socket's 4 MiB queued, the channel dropped instead. Under {@code c}. */
    @Override
    public void data(BotChannel c, int channel, byte[] b, int off, int len) {
        boolean drop = false;
        lock.lock();
        try {
            if (dead || failing) {
                return;
            }
            Pending p = pending(c.world);
            if (p.out.size() == 0) {
                p.first = System.nanoTime();
            }
            if (c.queuedOn != this || c.queuedBatch != p.generation) {
                c.queuedOn = this;
                c.queuedBatch = p.generation;
                c.queuedBytes = 0;
            }
            c.queuedBytes += len;
            // U7's bound on one socket (SocketTransport.MAX_QUEUED): the channel goes as a lost connection, what it had
            // waiting with it, and the link's other channels play on.
            if (c.queuedBytes > SocketTransport.MAX_QUEUED && channels.get(channel) == c) {
                // Marked before it goes, as in closeChannel.
                closedByServer.add(channel);
                drop = channels.remove(channel, c);
            }
            if (drop) {
                int dropped = p.out.dropData(channel);
                transport.log.accept(label() + " from " + host + " channel " + channel + ": " + c.queuedBytes + " bytes queued, past "
                        + SocketTransport.MAX_QUEUED + ": dropped as lost, " + dropped + " bytes with it");
                c.queuedBytes = 0;
                p.out.frame(BotWire.control(BotWire.CLOSED), new BotWire.Out(8).uv(channel).u8(BotWire.LINK_RULES));
            } else {
                p.out.data(channel, b, off, len);
            }
            queued(p);
        } finally {
            lock.unlock();
        }
        if (drop) {
            c.detach(this, false);
        }
    }

    /** {@code p} written to; the writer woken for its first frame. Under {@link #lock}. */
    private void queued(Pending p) {
        if (!p.woke) {
            p.woke = true;
            wake.signalAll();
        }
        long waiting = waiting();
        if (waiting > queuePeak) {
            queuePeak = waiting;
        }
        long bound = Math.max(4L << 20, (long) transport.settings.queueKibPerPlayer() * 1024 * channels.size());
        if (waiting > bound && !dead) {
            // A link's worth of U7's bound: the link goes, every channel as lost.
            endedBy(waiting + " bytes queued, past " + bound + ": dropped");
            dead = true;
            own.out.reset();
            for (Pending x : byWorld) {
                if (x != null) {
                    x.out.reset();
                }
            }
            Thread.ofVirtual().start(() -> {
                pipe.close();
                lost();
            });
        }
    }

    /** {@code w}'s flush point: what waits of it goes as one batch. */
    void flushPoint(BotTransport.World w) {
        lock.lock();
        try {
            if (w.slot < byWorld.length && byWorld[w.slot] != null && byWorld[w.slot].world == w && byWorld[w.slot].out.size() > 0) {
                byWorld[w.slot].flushAsked = true;
                wake.signalAll();
            }
        } finally {
            lock.unlock();
        }
    }

    /**
     * The buffer to write next: the link's own first, then the worlds' in slot order; null for none due. Once the link is
     * failing, the worlds' first, as what they hold was queued before the ERROR in its own. Under {@link #lock}.
     */
    private Pending due(long now) {
        if (own.due(now) && !(failing && worldsWaiting())) {
            return own;
        }
        for (Pending p : byWorld) {
            if (p != null && p.due(now)) {
                return p;
            }
        }
        return null;
    }

    /** Whether a world's buffer holds frames. Under {@link #lock}. */
    private boolean worldsWaiting() {
        for (Pending p : byWorld) {
            if (p != null && p.out.size() > 0) {
                return true;
            }
        }
        return false;
    }

    /** How long until a buffer not yet due is due by its 5 ms, at least 1 ms; {@code otherwise} with none waiting. */
    private long untilDue(long now, long otherwise) {
        long least = Long.MAX_VALUE;
        if (own.out.size() > 0) {
            least = BETWEEN_TICKS_NANOS - (now - own.first);
        }
        for (Pending p : byWorld) {
            if (p != null && p.out.size() > 0) {
                least = Math.min(least, BETWEEN_TICKS_NANOS - (now - p.first));
            }
        }
        return least == Long.MAX_VALUE ? otherwise : Math.max(least, 1_000_000);
    }

    private void writeLoop() {
        long heartbeat = TimeUnit.SECONDS.toNanos(transport.settings.heartbeatSeconds());
        try {
            while (true) {
                BotWire.Out out;
                boolean closeAfter;
                int plain;
                lock.lock();
                try {
                    Pending p;
                    while (true) {
                        if (dead) {
                            return;
                        }
                        long now = System.nanoTime();
                        p = due(now);
                        if (p != null) {
                            break;
                        }
                        if (waiting() == 0 && welcomed && now - lastSent >= heartbeat) {
                            own.out.frame(BotWire.control(BotWire.PING), new BotWire.Out(10).uv(now & 0x7FFFFFFF));
                            p = own;
                            break;
                        }
                        long waitNanos = untilDue(now, heartbeat - (now - lastSent));
                        var _ = wake.await(Math.max(1, TimeUnit.NANOSECONDS.toMillis(waitNanos)), TimeUnit.MILLISECONDS);
                    }
                    p.out.frame(BotWire.control(BotWire.BATCH), new BotWire.Out(10).uv(seq++));
                    out = p.out;
                    p.out = spare;
                    spare = out;
                    p.flushAsked = false;
                    p.woke = false;
                    p.generation++;
                    // An ERROR is the link's last frame, in its own buffer.
                    closeAfter = failing && p == own;
                    plain = zstdOn ? p.plainUntil : -1;
                    p.plainUntil = 0;
                    lastSent = System.nanoTime();
                } finally {
                    lock.unlock();
                }
                byte[] b = out.array();
                int size = out.size();
                if (plain >= 0) {
                    if (zstd == null) {
                        zstd = new BotZstd(transport.settings.zstdLevel(), zstdWindowLog);
                        wire = new BotWire.Out(4096);
                    }
                    wire.reset();
                    wire.raw(b, 0, plain);
                    zstd.compress(b, plain, size - plain, wire);
                    b = wire.array();
                    size = wire.size();
                }
                writeStarted = System.nanoTime();
                if (webSocket) {
                    for (int at = 0; at < size; at += CHUNK) {
                        int n = Math.min(CHUNK, size - at);
                        pipe.write(at == 0 ? b : java.util.Arrays.copyOfRange(b, at, at + n), n);
                        pipe.flush();
                    }
                } else {
                    pipe.write(b, size);
                    pipe.flush();
                }
                lastWritten = System.nanoTime();
                writeStarted = 0;
                bytesOut += size;
                transport.writtenBytes.add(size);
                out.reset();
                if (wire != null && wire.array().length > 1 << 20) {
                    wire = new BotWire.Out(4096);
                }
                if (out.array().length > 1 << 20) {
                    lock.lock();
                    try {
                        spare = new BotWire.Out(4096);
                    } finally {
                        lock.unlock();
                    }
                }
                if (closeAfter) {
                    end("its ERROR written", failCode == BotWire.STOPPING ? WebSocketWire.GOING_AWAY : WebSocketWire.NORMAL);
                    return;
                }
            }
        } catch (IOException e) {
            kill("write failed: " + e);
        } catch (InterruptedException e) {
            Thread.currentThread().interrupt();
            kill("the writer interrupted");
        } catch (RuntimeException | Error e) {
            // Whatever ends the writer ends the link: a link that reads on and never writes holds its players unseen.
            end("the writer failed: " + e, WebSocketWire.INTERNAL_ERROR);
            throw e;
        } finally {
            if (zstd != null) {
                zstd.close();
            }
        }
    }
}
