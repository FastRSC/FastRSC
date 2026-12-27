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
import java.util.function.Supplier;
import javax.net.ssl.SSLContext;
import javax.net.ssl.SSLSocket;

/**
 * A JVM's bot transport for one realm (docs/bot-transport.md, docs/launcher-tunnel.md §6): links over the JVM's WebSocket
 * endpoint ({@code fastrsc_websocket_port}, the subprotocol {@code fastrsc-bot.1} on {@code /ws/<fastrsc_websocket_name>}),
 * and over {@code bot_transport_port}'s TCP, each carrying many characters as
 * channels, every channel a {@link Connection} of its own to the world its OPEN names ({@link BotChannel}). The JVM's
 * worlds of the realm {@link #attach} to it; it holds no game state: each world sees accepted connections, their frames
 * and their ends, as from its sockets. A deliberate deviation (design §2, D-bot-transport).
 *
 * <p>A link is signed in once, by HELLO's session token, and is that token's user's: a channel opens with an account's
 * name alone, and the world's login takes the session token in the password's place ({@code
 * fastrsc.server.login.SessionTokens}, looked up for a channel's login alone), so only the user's characters open. A browser link, signed in by
 * the website's browser token of one character, is the browser client's: a player's link, held to a cap of its own per
 * host, taken uncompressed, its player counted as a socket's, a deliberate deviation (design §2, D-browser-link).
 */
public final class BotTransport implements AutoCloseable {

    /** What the transport asks of a world. */
    public interface Hooks {
        int world();

        /** The custom configs frame, as the config request is answered: WELCOME's {@code configs}. */
        byte[] configFrame();

        /**
         * Between ticks on the game thread: the player of {@code c}, held or stalled, sent the full login state with its
         * views emptied; {@code done} with whether it was, false for a player leaving or gone.
         */
        void reattach(Connection c, Consumer<Boolean> done);

        /** What the login token whose SHA-256 is {@code hash} opens now. */
        java.util.concurrent.CompletableFuture<fastrsc.server.login.SessionTokens.Opens> tokenKind(byte[] hash);

        /**
         * Between ticks on the game thread: the player of {@code c} sent an ordinary logout request, then {@code c} closed
         * once the logout phase has passed, as its client going away would close it; {@code c} closed at once without one.
         */
        void logOut(Connection c);

        /** A line of the world's log. */
        void log(String line);

        /** The world's {@code idle_timer}, in ms: a hosted-family channel's RULES (D-hosted-family). */
        int idleMs();

        /**
         * The world's {@code client_version}: the custom client's version a map control logs in at
         * (docs/2026-11-24-world-map.md §7.8). A deliberate deviation (design §2, D-map-control).
         */
        int clientVersion();

        /**
         * The limitations a map control's login carries, as the custom client at {@link #clientVersion} sends them
         * after its login (mudclient.java:15581-15605): those of a client built on the world's own definitions.
         */
        byte[] mapLimits();

        /** {@code r} on the world's game thread, after what its inbox holds: how a map control reaches the world. */
        void onGameThread(Runnable r);

        /** The custom client's version a hosted-family channel's player logs in at. D-hosted-family. */
        default int hostedClientVersion() {
            return clientVersion();
        }

        /**
         * On the game thread: the player of hosted connection {@code c} as its SEAT names it, {@code index, x, y, flags}
         * ({@link EngineFrames#WALKING}); false while it is not in the world. D-hosted-family.
         */
        default boolean self(Connection c, int[] out) {
            return false;
        }

        /** On the game thread: hosted connection {@code c}'s records those of {@code interests} from now on. */
        default void interests(Connection c, int interests) {}

        /** The world's tick. */
        default int tick() {
            return 0;
        }

        /** The slots of the world a login may take now. A world with no limit has every one free. */
        default long freeSlots() {
            return Long.MAX_VALUE;
        }

        /** The CLOSED code of hosted connection {@code c}'s close, as its player's logout gave it; 0 for none. */
        default int closedCode(Connection c) {
            return 0;
        }

        /**
         * The connection of the session of the character of {@code hash} in the world, a player logged in and not leaving;
         * null for none. Game thread.
         */
        Connection online(long hash);

        /** {@code f}, a map control's command, into {@code c}'s inbound path as a read of its own would go. Game thread. */
        void queue(Connection c, Frame f);

        /** The secret of map token key {@code id} (docs/2026-11-24-world-map.md §7.2), null for none. */
        default java.util.concurrent.CompletableFuture<byte[]> mapKey(long id) {
            return java.util.concurrent.CompletableFuture.completedFuture(null);
        }

        /** The world's certificate for the TCP port, null while it has none: plaintext from loopback alone. */
        SSLContext tls();

        /** Whether a peer is a trusted proxy (D-trusted-proxies), whose links count as over TLS: it terminated it. */
        boolean trustedPeer(InetAddress peer);
    }

    /** The bot transports of a JVM's worlds, one a realm, which the first world of each makes. */
    public static final class Shared implements AutoCloseable {
        private final Map<String, BotTransport> byRealm = new HashMap<>();

        /** The realm's transport, made by {@code make} for the first world asking. */
        public synchronized BotTransport get(String realm, Supplier<BotTransport> make) {
            return byRealm.computeIfAbsent(realm, r -> make.get());
        }

        @Override
        public synchronized void close() {
            for (BotTransport t : byRealm.values()) {
                t.close();
            }
            byRealm.clear();
        }
    }

    /** One world of the JVM, as the transport serves it: its channels, its clock, and its slot in each link's batches. */
    public final class World implements AutoCloseable {
        final Hooks hooks;
        final Consumer<NetEvent> sink;
        final IntSupplier ordinals;
        final int number;
        /** Its batch's place in each link ({@code BotLink}), taken from the transport's while attached. */
        final int slot;
        /** The channels by account, each the newest opened for it, ended or not. */
        final Map<String, BotChannel> byName = new ConcurrentHashMap<>();
        /** Its hosted-family channels, each sent its SEAT at the flush point (D-hosted-family). */
        final java.util.Set<BotChannel> hosted = ConcurrentHashMap.newKeySet();
        private volatile boolean inTick;
        /** {@code public_clients_only} ({@link ClientAddresses#publicOnly}): which links may take a held channel up. */
        volatile boolean publicOnly;
        /** Its map controls (docs/2026-11-24-world-map.md §7.8): a deliberate deviation (design §2, D-map-control). */
        final MapControls controls = new MapControls(this);
        /** Its held OPENs' queue for a slot. */
        final SlotWaits waits = new SlotWaits();
        /** Its hosted-family channels whose OPEN found it full, each waiting for a slot, by the number it waits as. */
        private final Map<Long, BotChannel> held = new ConcurrentHashMap<>();

        private World(Hooks hooks, Consumer<NetEvent> sink, IntSupplier ordinals, int slot) {
            this.hooks = hooks;
            this.sink = sink;
            this.ordinals = ordinals;
            this.number = hooks.world();
            this.slot = slot;
        }

        public BotTransport transport() {
            return BotTransport.this;
        }

        /** Its map controls, which the world tells of its players' comings and goings. */
        public MapControls controls() {
            return controls;
        }

        /**
         * Under {@code public_clients_only} a link takes up only a channel whose login's address stood as its own does: one
         * not public no channel of a public login, which its login would not be let into, and a public one no
         * operator-local channel, whose player's address is recorded nowhere. Its open is refused, answered as the world
         * answers a refused login, SERVER_REJECT: a deliberate deviation (design §2, D-public-clients).
         */
        public void publicClientsOnly(boolean on) {
            this.publicOnly = on;
        }

        /** The world's tick has started: what it writes now waits for its flush point. */
        public void tickStarted() {
            inTick = true;
        }

        /**
         * After the world's update phase: every link sends what the world wrote as one batch, one write each. The JVM's
         * worlds tick on threads of their own (design §5), so a batch holds one world's frames.
         */
        public void flushPoint() {
            inTick = false;
            for (BotChannel c : hosted) {
                c.tickEnd(hooks);
            }
            reopenWoken(hooks.freeSlots());
            for (BotLink l : links) {
                l.flushPoint(this);
            }
        }

        boolean inTick() {
            return inTick;
        }

        /** The hosted-family channels held for a slot, for a test. */
        int held() {
            return held.size();
        }

        /**
         * {@code c}, a hosted-family channel whose OPEN found the world full, waits for a slot as {@code user}'s, its OPEN
         * unanswered: one woken and held again keeps its place. Under {@code c}.
         * A deliberate deviation (design §2, D-hosted-family).
         */
        void hold(BotChannel c, long user) {
            if (c.waiter == 0) {
                c.waiter = nextHeld.incrementAndGet();
            }
            held.put(c.waiter, c);
            waits.waitFor(c.waiter, "u" + user);
        }

        /** Waiter {@code n} waits no more: let in, refused, or gone with its link. */
        void unhold(long n) {
            if (n == 0) {
                return;
            }
            held.remove(n);
            waits.done(n);
        }

        /** The held OPENs woken at this tick's end, {@code free} the slots a login may take: each opened again. */
        private void reopenWoken(long free) {
            for (long n : waits.wake(hooks.tick(), free)) {
                BotChannel c = held.remove(n);
                if (c != null) {
                    reopen(this, c);
                } else {
                    unhold(n);
                }
            }
        }

        /** The world stops: its channels closed by the server, and opens of it answered NO_WORLD from now on. */
        @Override
        public void close() {
            worlds.remove(number, this);
            for (BotChannel c : java.util.List.copyOf(byName.values())) {
                c.close();
            }
            // Its held OPENs answered as an OPEN of a world not up: the client opens them again once it is.
            for (BotChannel c : java.util.List.copyOf(held.values())) {
                c.letGo(BotWire.NO_WORLD, 24);
            }
            held.clear();
            waits.clear();
            for (BotLink l : links) {
                l.forgetWorld(this);
            }
            synchronized (BotTransport.this) {
                slots.clear(slot);
            }
        }
    }

    final BotSettings settings;
    final String realm;
    /** The log of a world attached, the first by number, which outlives none of them. */
    final Consumer<String> log = line -> {
        World w = first();
        if (w != null) {
            w.hooks.log(line);
        }
    };
    final ScheduledThreadPoolExecutor timers;
    /**
     * The links of every WebSocket port of the transport that may hold a {@code permessage-deflate} compressor, one
     * permit each (§12.9). A deliberate deviation (design §2, D-browser-link).
     */
    public final java.util.concurrent.Semaphore deflates;

    private final Set<BotLink> links = ConcurrentHashMap.newKeySet();
    /** The worlds attached, by number. */
    private final Map<Integer, World> worlds = new java.util.concurrent.ConcurrentSkipListMap<>();
    /** The batch slots the worlds attached hold. Guarded by this. */
    private final java.util.BitSet slots = new java.util.BitSet();
    /** By host, each count at its index below. Guarded by this. */
    private final Map<String, int[]> perHost = new HashMap<>();
    /** Links not yet past HELLO, whose kind is not known. */
    static final int PENDING = 0;
    /** Links past HELLO signed in by a sign-in's session. */
    private static final int BOT_LINKS = 1;
    /** Links past HELLO signed in by a browser token. */
    private static final int BROWSER_LINKS = 2;
    /** Bot links' channels open or held. */
    private static final int BOT_CHANNELS = 3;
    private final Map<String, Bucket> opens = new ConcurrentHashMap<>();
    private final Map<String, Bucket> handshakes = new ConcurrentHashMap<>();
    private final Bucket jvmHandshakes;
    private volatile boolean closing;
    /** The last number a held OPEN waits as. */
    private final java.util.concurrent.atomic.AtomicLong nextHeld = new java.util.concurrent.atomic.AtomicLong();
    private ServerSocket server;
    /** The JVM's WebSocket endpoint, once {@link #listenWebSocket} opened it; guarded by this. */
    private SocketTransport webSockets;
    private int webSocketPort = -1;
    private String endpointName;

    /** Whether a link from {@code linkHost} may take up a held channel whose login came from {@code channelHost}. */
    static boolean mayTakeUp(boolean publicOnly, String linkHost, String channelHost) {
        return !publicOnly || ClientAddresses.isPublic(linkHost) == ClientAddresses.isPublic(channelHost);
    }

    /**
     * @param settings the switches of the first world of the realm to boot on the JVM
     * @param realm the realm whose worlds attach, which WELCOME names
     */
    public BotTransport(BotSettings settings, String realm) {
        this.settings = settings;
        this.realm = realm;
        this.timers = new ScheduledThreadPoolExecutor(1, r -> Thread.ofPlatform().name("bot-transport-timers").daemon().unstarted(r));
        this.timers.setRemoveOnCancelPolicy(true);
        this.jvmHandshakes = new Bucket(settings.handshakesPerSecond(), settings.handshakesPerSecond());
        this.deflates = new java.util.concurrent.Semaphore(settings.maxDeflateLinks());
        timers.scheduleAtFixedRate(this::watch, 1, 1, TimeUnit.SECONDS);
        this.maps = new MapLinks(this);
    }

    /** The transport's map links and their hub (docs/2026-11-24-world-map.md §7). */
    private final MapLinks maps;

    public MapLinks maps() {
        return maps;
    }

    /**
     * A world of the realm served from now on: its channels' connections handed to {@code sink}, their ordinals from
     * {@code ordinals}, the accept ordinals every port of the world shares.
     */
    public World attach(Hooks hooks, Consumer<NetEvent> sink, IntSupplier ordinals) {
        int slot;
        synchronized (this) {
            slot = slots.nextClearBit(0);
            slots.set(slot);
        }
        World w = new World(hooks, sink, ordinals, slot);
        World was = worlds.putIfAbsent(w.number, w);
        if (was != null) {
            synchronized (this) {
                slots.clear(slot);
            }
            throw new IllegalStateException("world " + w.number + " is attached to the bot transport already");
        }
        return w;
    }

    /** The worlds attached, by number. */
    java.util.Collection<World> worlds() {
        return worlds.values();
    }

    /** World {@code number}, attached; null for none. */
    World world(int number) {
        return worlds.get(number);
    }

    /**
     * The first world attached, by number, null for none: whose store, log, certificate and trusted proxies the transport
     * uses for what is no one world's. A JVM's worlds of a realm share them.
     */
    private World first() {
        java.util.Iterator<World> it = worlds.values().iterator();
        return it.hasNext() ? it.next() : null;
    }

    World firstWorld() {
        return first();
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

    // ---- accepting ----

    /**
     * {@code bot_transport_port}: links over TCP, TLS sniffed on the first five bytes, on {@code address} alone
     * ({@code bind_address}), every interface for null. The port it took.
     */
    public synchronized int listen(InetAddress address, int port) throws IOException {
        if (server != null) {
            return server.getLocalPort();
        }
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

    public synchronized int port() {
        return server == null ? -1 : server.getLocalPort();
    }

    /**
     * {@code fastrsc_websocket_port}: the JVM's one WebSocket port for links, every world of the transport served there,
     * on {@code address} alone ({@code bind_address}), every interface for null. It serves the upgrade on {@code
     * /ws/<name>} alone, with the subprotocol {@code fastrsc-bot.1} alone, every other upgrade refused 403; TLS where a
     * connection opens with a TLS record, by the first world's certificate, else plain. {@code peers} and {@code origins}
     * are the opening world's {@code trusted_proxies} with {@code client_address_headers}, and {@code ws_origins}.
     * Opened once: a later call returns the port already open. The port it took.
     */
    public synchronized int listenWebSocket(InetAddress address, int port, String name, TrustedPeers peers,
            java.util.Collection<String> headers, java.util.Collection<String> origins) throws IOException {
        if (webSockets != null) {
            return webSocketPort;
        }
        SocketTransport t = new SocketTransport(false, log);
        t.trust(peers);
        t.bindTo(address);
        t.botLinks(this::takeWebSocket);
        Supplier<SSLContext> tls = () -> {
            World w = first();
            SSLContext context = w == null ? null : w.hooks.tls();
            if (context == null) {
                throw new IllegalStateException("no certificate for TLS on the WebSocket endpoint");
            }
            return context;
        };
        int bound = t.listen(port, new WebSocketWire(tls, new WebSocketWire.Options(BotSettings.endpointPath(name),
                Set.copyOf(headers), Set.copyOf(origins), true, true, deflates)));
        webSockets = t;
        webSocketPort = bound;
        endpointName = name;
        return bound;
    }

    /** The JVM's WebSocket endpoint's port; -1 while none is open. */
    public synchronized int webSocketPort() {
        return webSocketPort;
    }

    /** The JVM's WebSocket endpoint's name ({@code fastrsc_websocket_name}); null while none is open. */
    public synchronized String endpointName() {
        return endpointName;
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
        if (!reserve(host, false)) {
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
                    World w = first();
                    SSLContext context = w == null ? null : w.hooks.tls();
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
                release(host, PENDING);
                closeQuietly(s);
                return;
            }
            BotLink l = new BotLink(this, pipe, host, overTls, false);
            links.add(l);
            l.start();
        });
    }

    /**
     * A WebSocket the JVM's endpoint upgraded with the subprotocol {@code fastrsc-bot.1} or {@code fastrsc-map.1}, its
     * client {@code host} as {@link ClientAddresses} names it. Over TLS (a bot link's alone), or from a trusted proxy that
     * terminated it, or from loopback; else refused. The upgrade's thread.
     */
    public void takeWebSocket(Socket s, Wire.Link wire, String host) {
        Wire.Handshake h = wire.handshake();
        World first = first();
        boolean secure = h != null && h.tls() || first != null && first.hooks.trustedPeer(s.getInetAddress())
                || s.getInetAddress().isLoopbackAddress();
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

            public void close(int status) {
                if (!wire.close(status)) {
                    closeQuietly(s);
                }
            }

            public void stopDeflating() {
                wire.stopDeflating();
            }
        };
        if (closing) {
            if (wire instanceof ChannelLink map) {
                map.abort();
            }
            closeQuietly(s);
            return;
        }
        if (wire instanceof ChannelLink map) {
            maps.take(map, host, secure);
            return;
        }
        if (!reserve(host, true)) {
            BotLink refused = new BotLink(this, pipe, host, secure, true);
            refused.counted = false;
            links.add(refused);
            refused.start();
            refused.fail(BotWire.TOO_MANY, "too many links from your address");
            return;
        }
        BotLink l = new BotLink(this, pipe, host, secure, true);
        l.upgrade = h;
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

    private int[] counts(String host) {
        return perHost.computeIfAbsent(host, h -> new int[4]);
    }

    private void forgetIfNone(String host, int[] c) {
        if (c[PENDING] <= 0 && c[BOT_LINKS] <= 0 && c[BROWSER_LINKS] <= 0 && c[BOT_CHANNELS] <= 0) {
            perHost.remove(host);
        }
    }

    /**
     * A link from {@code host} counted as pending, unless past the host's pending links or past the links its kind could
     * be: over TCP a bot link's cap, every link pending counted as one; over WebSocket, where a browser's link comes too,
     * both caps together. Its kind is known at HELLO ({@link #admit}).
     */
    private synchronized boolean reserve(String host, boolean webSocket) {
        int[] c = counts(host);
        int room = webSocket ? settings.maxLinksPerIp() + settings.maxBrowserLinksPerIp() : settings.maxLinksPerIp();
        int held = c[PENDING] + c[BOT_LINKS] + (webSocket ? c[BROWSER_LINKS] : 0);
        if (!settings.exempt(host) && (held >= room || c[PENDING] >= settings.maxPendingPerIp())) {
            forgetIfNone(host, c);
            return false;
        }
        c[PENDING]++;
        return true;
    }

    /**
     * A link's HELLO taken: counted as a browser link or a bot link from here, unless its host holds as many of that kind
     * as it may; false, and the link still pending, when it does.
     */
    synchronized boolean admit(BotLink l, boolean browser) {
        if (!l.counted) {
            return true;
        }
        int[] c = counts(l.host);
        int kind = browser ? BROWSER_LINKS : BOT_LINKS;
        if (!settings.exempt(l.host) && c[kind] >= (browser ? settings.maxBrowserLinksPerIp() : settings.maxLinksPerIp())) {
            return false;
        }
        c[PENDING]--;
        c[kind]++;
        l.countedAs = kind;
        return true;
    }

    private synchronized void release(String host, int kind) {
        int[] c = perHost.get(host);
        if (c == null) {
            return;
        }
        c[kind]--;
        forgetIfNone(host, c);
    }

    void linkLost(BotLink l) {
        if (links.remove(l) && l.counted) {
            release(l.host, l.countedAs);
        }
    }

    private synchronized int botChannels(String host) {
        int[] c = perHost.get(host);
        return c == null ? 0 : c[BOT_CHANNELS];
    }

    private synchronized void channelCounted(String host, int delta) {
        int[] c = counts(host);
        c[BOT_CHANNELS] += delta;
        forgetIfNone(host, c);
    }

    /** A channel ended: its host's count down, and it no longer the one its account is looked up by. */
    void ended(BotChannel c) {
        c.world.byName.remove(c.name, c);
        c.world.hosted.remove(c);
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
            } else if (l.welcomed && (l.recheckDue || now - l.sessionChecked > TimeUnit.SECONDS.toNanos(SESSION_CHECK_SECONDS))) {
                recheck(l);
            }
        }
    }

    /** How often a link's session token is checked again while it is up. */
    static final int SESSION_CHECK_SECONDS = 60;

    /**
     * What the session token whose SHA-256 is {@code hash} opens now, asked of an attached world's store. Blocks: a link's
     * reader alone asks it so.
     */
    fastrsc.server.login.SessionTokens.Opens sessionKind(byte[] hash) throws IOException {
        World w = first();
        if (w == null) {
            throw new BotWire.ProtocolException(BotWire.STOPPING, "no world is up on this JVM");
        }
        try {
            return w.hooks.tokenKind(hash).get(10, TimeUnit.SECONDS);
        } catch (InterruptedException e) {
            Thread.currentThread().interrupt();
            throw new IOException(e);
        } catch (java.util.concurrent.ExecutionException | java.util.concurrent.TimeoutException e) {
            throw new IOException("the session token could not be checked: " + e, e);
        }
    }

    /**
     * {@code l}'s session token checked again, at most once in 5 s, one asked sooner made once those have passed: a link whose
     * token no longer opens anything (revoked by its user, its sign-out, "log out everywhere", or lapsed) is signed out.
     * Each of its channels' players is sent an ordinary logout request and its connection closed two ticks later, as a
     * client's logout button and then its going away would ({@link Hooks#logOut}), never kicked: no way out of a fight. The
     * link ends with ERROR 11 once each of those channels has closed, so the logout or the refusal its world sent, and its
     * CLOSED, go first; or after {@link #SIGN_OUT_BACKSTOP_MS} with a world that never closed one. It waits neither for a
     * fight nor for the unregister, which a closed connection's player goes through on its own. While it waits an OPEN is
     * refused NOT_YOURS, as the world's login refuses the token. Revoking a token logs out the characters it logged in the
     * same way (the store's {@code game_sessions.token_hash}); this ends the link that would open them again.
     * A deliberate deviation (design §2, D-self-service-logout).
     */
    void recheck(BotLink l) {
        long now = System.nanoTime();
        if (l.sessionHash == null || l.signingOut) {
            return;
        }
        if (now - l.sessionChecked < TimeUnit.SECONDS.toNanos(5)) {
            l.recheckDue = true;
            return;
        }
        l.recheckDue = false;
        l.sessionChecked = now;
        World w = first();
        if (w == null) {
            return;
        }
        w.hooks.tokenKind(l.sessionHash).whenComplete((kind, e) -> {
            if (e == null && kind.kind() == fastrsc.server.login.SessionTokens.Kind.NONE && !l.signingOut) {
                l.signingOut = true;
                java.util.List<BotChannel> open = l.channelList();
                for (BotChannel c : open) {
                    if (c.held()) {
                        // A held OPEN has no player to log out: refused as the login now refuses the token.
                        c.letGo(BotWire.NOT_YOURS, 3);
                    } else {
                        c.world.hooks.logOut(c);
                    }
                }
                failOnceClosed(l, open, System.nanoTime() + TimeUnit.MILLISECONDS.toNanos(SIGN_OUT_BACKSTOP_MS));
            }
        });
    }

    /** How long a signed-out link waits for its worlds to close its channels before it ends regardless, a world stuck. */
    static final long SIGN_OUT_BACKSTOP_MS = 5_000;

    /** {@code l} ended with ERROR 11 once none of {@code open} is its channel, or at {@code deadline}; looked at every 20 ms. */
    private void failOnceClosed(BotLink l, java.util.List<BotChannel> open, long deadline) {
        if (l.dead()) {
            return;
        }
        if (open.stream().noneMatch(l::holds) || System.nanoTime() - deadline >= 0) {
            l.fail(BotWire.SESSION_REJECTED, "the session token no longer opens anything: sign in again");
            return;
        }
        timers.schedule(() -> failOnceClosed(l, open, deadline), 20, TimeUnit.MILLISECONDS);
    }

    // ---- opening ----

    /**
     * The byte a client of {@code version} is answered {@code response} with, as the login's answer translates it
     * (LoginRequest.java:133-135): {@code translateNewToOld} from 93 to 204, its retro table below 93, else as it is.
     */
    static int code(int version, int response) {
        return version > 204 ? response : version < 93 ? fastrsc.server.login.Logins.retroCode(response)
                : fastrsc.server.login.Logins.legacyCode(response);
    }

    /**
     * What opens channels (§4): a launcher link, or a host's link in memory ({@link MemoryLink}), each signed in by a
     * session.
     */
    interface Opener extends BotChannel.Carrier {
        /** An OPEN of {@code channel}: what comes for the id from now on is the new channel's. */
        void reopened(int channel);

        /** Whether {@code channel} is open. */
        boolean has(int channel);

        /** Its channels open now. */
        int channels();

        /** Its opens handed to a world, their answer not yet come. */
        int opensInFlight();

        /** Whether its session opens nothing now. */
        boolean signingOut();

        /** The session token it was signed in with, and its digest. */
        String sessionToken();

        byte[] sessionHash();

        /** The user whose session signed it in; 0 for none. */
        long user();
    }

    /** An OPEN on {@code l}: refused, reattached, or handed to its world as its login. Link reader. */
    void open(Opener l, BotWire.In p) throws BotWire.ProtocolException {
        int channel = p.uvInt(Integer.MAX_VALUE >> 1);
        int number = p.uvInt(Integer.MAX_VALUE);
        int version = p.uvInt(Integer.MAX_VALUE);
        String username = p.str(64);
        long uid = p.i64();
        byte[] limits = p.bytes(1024);
        boolean reattachOnly = p.more() && (p.uv() & BotWire.REATTACH_ONLY) != 0;
        l.reopened(channel);
        if (l.has(channel)) {
            throw new BotWire.ProtocolException(BotWire.PROTOCOL_ERROR, "a second OPEN of channel " + channel);
        }
        // A hosted-family channel's limits are its u16 interests, and no more: a trusted seat's token or address, which a
        // launcher link never carries, is the link's protocol error (D-hosted-family).
        boolean hosted = version == HostedFamily.VERSION;
        if (hosted && limits.length != 2) {
            throw new BotWire.ProtocolException(BotWire.PROTOCOL_ERROR, "a hosted-family OPEN with " + limits.length + " bytes of limits");
        }
        int interests = hosted ? ((limits[0] & 0xFF) << 8) | (limits[1] & 0xFF) : 0;
        fastrsc.server.protocol.ClientProfile.Family family = hosted ? fastrsc.server.protocol.ClientProfile.Family.CUSTOM
                : fastrsc.server.protocol.ClientProfile.Family.of(version);
        if (family == null) {
            l.opened(null, channel, BotWire.NOT_TAKEN, 5, 0);
            return;
        }
        World w = worlds.get(number);
        if (w == null) {
            // WORLD_DOES_NOT_ACCEPT_NEW_PLAYERS (LoginResponse.java).
            l.opened(null, channel, BotWire.NO_WORLD, code(version, 24), 0);
            return;
        }
        if (l.signingOut()) {
            // Its token opens nothing now (recheck): refused as the world's login refuses it.
            l.opened(w, channel, BotWire.NOT_YOURS, code(version, 3), 0);
            return;
        }
        if (l.channels() >= settings.maxChannels()) {
            l.opened(w, channel, BotWire.BOT_LIMIT, code(version, 6), 0);
            return;
        }
        String name = sanitize(username);
        if (name.isEmpty() || name.length() > 20) {
            l.opened(w, channel, BotWire.NOT_YOURS, code(version, 3), 0);
            return;
        }
        if (l.opensInFlight() >= settings.opensInFlight()) {
            l.opened(w, channel, BotWire.THROTTLED, code(version, 7), 50);
            return;
        }
        boolean exempt = settings.exempt(l.host());
        if (!exempt) {
            long wait = opens.computeIfAbsent(l.host(), h -> new Bucket(settings.openBurst(), settings.openRefill())).take();
            if (wait > 0) {
                l.opened(w, channel, BotWire.THROTTLED, code(version, 7), (int) Math.min(wait, Integer.MAX_VALUE));
                return;
            }
        }
        BotChannel held = w.byName.get(name);
        if (held != null && !mayTakeUp(w.publicOnly, l.host(), held.host)) {
            // Refused as the login would be, and the held channel left the one a reattach finds.
            refund(l.host());
            log.accept(l.label() + " from " + l.host() + ": refusing the reattach of " + name + ", whose login was from "
                    + (ClientAddresses.isPublic(held.host) ? "a public address" : "an address not public") + " (public_clients_only)");
            l.opened(w, channel, BotWire.REFUSED, code(version, 8), 0);
            return;
        }
        if (held != null && held.tryReattach(l, channel, l.sessionHash(), family, hosted, interests)) {
            return;
        }
        if (reattachOnly) {
            // No player of the link's to take up: the JVM that held it is gone, or the world let it go at the activity
            // time-out. A direct client's connection would have ended with it, so its relay ends rather than logging in
            // afresh; a code other than 4, which a reopen waits out as the player leaving.
            refund(l.host());
            l.opened(w, channel, BotWire.REFUSED, code(version, 0), 0);
            return;
        }
        // A browser link's player is held to max_players_per_ip as a socket's is, by the world's login, not to the bot cap.
        if (!l.browser() && !exempt && botChannels(l.host()) >= settings.maxPlayersPerIp()) {
            refund(l.host());
            l.opened(w, channel, BotWire.BOT_LIMIT, code(version, 6), 0);
            return;
        }
        BotChannel c = new BotChannel(w, w.ordinals.getAsInt(), l, channel, name, l.sessionHash(), version, interests);
        if (hosted) {
            c.asked(new BotChannel.Asked(username, l.sessionToken(), uid, interests, l.user()));
        }
        l.openSent();
        l.put(channel, c);
        if (hosted) {
            w.hosted.add(c);
        }
        // An older channel of the account stays until it leaves; the newer is what a reattach finds, and the world answers
        // it as a second login of the account.
        w.byName.put(name, c);
        if (l.browser()) {
            c.counted.set(false);
        } else {
            channelCounted(l.host(), 1);
        }
        if (hosted) {
            // Its player the custom client's at the world's own limits, as a trusted seat's (D-hosted-family).
            c.start(loginFrame(w.hooks.hostedClientVersion(), username, l.sessionToken(), uid, w.hooks.mapLimits()));
        } else {
            c.start(loginFrame(version, username, l.sessionToken(), uid,
                    family == fastrsc.server.protocol.ClientProfile.Family.CUSTOM ? limits : new byte[0]));
        }
    }

    /** A launcher link in memory, numbered {@code number}, for a host (bot-transport §6.5). */
    public MemoryLink memoryLink(int number) {
        return new MemoryLink(this, number);
    }

    /**
     * A held OPEN of {@code w} woken by a free slot: opened again as a new connection of its world, a new ordinal its own,
     * logged in as its OPEN asked, each try counted as an open in flight and against its host's bot players. Answered
     * BOT_LIMIT where its host has taken its bot players meanwhile. Game thread.
     * A deliberate deviation (design §2, D-hosted-family).
     */
    void reopen(World w, BotChannel held) {
        BotChannel.Carrier carrier = held.heldBy();
        if (carrier == null) {
            return;
        }
        boolean browser = carrier.browser();
        if (!browser && !settings.exempt(held.host) && botChannels(held.host) >= settings.maxPlayersPerIp()) {
            held.letGo(BotWire.BOT_LIMIT, 6);
            return;
        }
        BotChannel c = held.reopened();
        if (c == null) {
            return;
        }
        BotChannel.Asked asked = c.opening();
        w.hosted.add(c);
        w.byName.put(c.name, c);
        if (browser) {
            c.counted.set(false);
        } else {
            channelCounted(c.host, 1);
        }
        c.start(loginFrame(w.hooks.hostedClientVersion(), asked.username(), asked.token(), asked.uid(), w.hooks.mapLimits()));
    }

    /**
     * A session the map starts (docs/2026-11-24-world-map.md §7.8): a channel carried by {@code m}, logged in as the custom
     * client at the world's {@code client_version} with no credential of its own ({@code Logins}' map login), counted in
     * no host's bot channels. Null for a world whose {@code client_version} is no custom client's.
     * A deliberate deviation (design §2, D-map-control).
     */
    static BotChannel startMap(World w, BotChannel.Carrier m, String name, String account) {
        int version = w.hooks.clientVersion();
        if (fastrsc.server.protocol.ClientProfile.Family.of(version) != fastrsc.server.protocol.ClientProfile.Family.CUSTOM) {
            return null;
        }
        BotChannel c = new BotChannel(w, w.ordinals.getAsInt(), m, 0, account, new byte[0], version);
        c.counted.set(false);
        c.start(loginFrame(version, name, "", 0, w.hooks.mapLimits()));
        return c;
    }

    /**
     * The custom client's login packet in its plain mode (LoginPacketHandler.java:476-535), whatever the family: not
     * reconnecting, the version, the name, the session token in the password's place, the uid, then a custom client's
     * limitations as it sent them; framed as the custom client frames it, a u16 length counting the opcode. The world's
     * login reads a bot channel's login so whatever its version ({@code Logins.submitBot}).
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
        SocketTransport ws;
        synchronized (this) {
            ws = webSockets;
        }
        if (ws != null) {
            ws.close();
        }
        maps.close();
        for (BotLink l : links) {
            l.fail(BotWire.STOPPING, "the server is stopping");
        }
        timers.schedule(() -> {
            for (BotLink l : links) {
                l.kill();
            }
        }, 2, TimeUnit.SECONDS);
        timers.schedule(timers::shutdown, 3, TimeUnit.SECONDS);
    }
}
