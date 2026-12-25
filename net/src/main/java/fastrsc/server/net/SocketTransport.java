package fastrsc.server.net;

import fastrsc.server.CheckResult;
import java.io.IOException;
import java.net.InetSocketAddress;
import java.net.ServerSocket;
import java.net.Socket;
import java.net.SocketException;
import java.net.StandardSocketOptions;
import java.nio.ByteBuffer;
import java.nio.channels.SelectionKey;
import java.nio.channels.Selector;
import java.nio.channels.ServerSocketChannel;
import java.nio.channels.SocketChannel;
import java.util.Map;
import java.util.Set;
import java.util.concurrent.ConcurrentHashMap;
import java.util.concurrent.ConcurrentLinkedQueue;
import java.util.concurrent.CountDownLatch;
import java.util.concurrent.LinkedBlockingQueue;
import java.util.concurrent.TimeUnit;
import java.util.concurrent.atomic.AtomicBoolean;
import java.util.concurrent.atomic.AtomicInteger;
import java.util.concurrent.atomic.AtomicLong;
import java.util.function.Consumer;

/**
 * The game port's plain TCP connections on non-blocking channels, each read and written by one of a few platform threads
 * shared by every transport in the JVM ({@link Shard}), as a map link's WebSocket is written ({@link ChannelLink}); the
 * other ports' connections on blocking sockets, each with a reader and a writer on virtual threads. One thread accepts per port. A connection's reader decodes frames and hands
 * them to the sink before it counts their bytes handled, so a host that waits for the count knows the frames are queued.
 * Only a test host looks connections up by client port; without one, a connection is let go once it has ended.
 *
 * <p>Each port has its {@link Wire}: the game port's is TCP, the WebSocket port's {@link WebSocketWire}. Connections of
 * every port share one accept ordinal, and nothing above the wire tells them apart.
 *
 * <p>A connection from a peer {@link TrustedPeers} trusts is taken on only once it has said who its client is: on the
 * game port its PROXY header read, on the WebSocket port its upgrade, each within {@link #PREAMBLE_MS}; until then the
 * world has not seen it. A connection to a TCP port with an {@link Opener} is taken on once the opener has read what
 * comes before its stream. Every other connection is taken on as it is accepted, its peer its client.
 *
 * <p>Either way a connection's bytes go out in the order handed over, and the game thread never waits: what the peer has
 * not taken yet waits in the connection's queue. Past {@link #MAX_QUEUED} bytes handed over and not yet taken by its
 * writer (the frame being written, and the kernel's buffer, left out) the connection goes, as {@link SocketConnection#write}
 * says (U7).
 */
public final class SocketTransport implements Transport {

    /** Flush what is queued, then close: a close the server asks for. */
    private static final byte[] CLOSE = new byte[0];
    /** Write nothing more: the connection has ended. */
    private static final byte[] ABORT = new byte[0];
    /** The most a connection may have waiting to be written: minutes of a crowded view's updates. */
    static final long MAX_QUEUED = 4L << 20;

    private final boolean hostGate;
    private final Consumer<String> log;
    /** Whose word on a connection's client is taken ({@link #trust}); upstream's, none, unless set. */
    private volatile TrustedPeers addresses = TrustedPeers.NONE;
    /** SslHandler's handshake timeout (WebSocketWire.HANDSHAKE_TIMEOUT_MS): a trusted peer's PROXY header or upgrade. */
    static final long PREAMBLE_MS = 10_000;
    private volatile long preambleMs = PREAMBLE_MS;
    /**
     * The trusted peers' connections still saying who their client is, and those an opener has yet, which {@link #close}
     * ends.
     */
    private final Set<java.io.Closeable> preambles = ConcurrentHashMap.newKeySet();
    private static final java.util.concurrent.ScheduledThreadPoolExecutor DEADLINES = deadlines();
    /** The connections every transport of the JVM holds at once, from their accept to their end. */
    static final int MOST_CONNECTIONS = 32_768;
    private static final Seats PROCESS_SEATS = new Seats(MOST_CONNECTIONS);
    private volatile Seats seats = PROCESS_SEATS;
    /** How long a connection has from its accept to its first packet that may be a login's. */
    static final long LOGIN_MS = 30_000;
    /** {@link #LOGIN_MS}; none for a test host, whose world's time is not the wall's. */
    private volatile long loginMs;

    private static java.util.concurrent.ScheduledThreadPoolExecutor deadlines() {
        java.util.concurrent.ScheduledThreadPoolExecutor e = new java.util.concurrent.ScheduledThreadPoolExecutor(1,
                r -> Thread.ofPlatform().name("proxy-preamble-deadlines").daemon().unstarted(r));
        e.setRemoveOnCancelPolicy(true);
        return e;
    }
    /**
     * Every connection a test host may still ask about, by the port it reached and its client port ({@link #hostKey}),
     * until forgotten; empty without a host gate.
     */
    private final Map<Long, Live> byClientPort = new ConcurrentHashMap<>();
    /** The connections not yet ended, which {@link #close} ends. */
    private final Set<Live> open = ConcurrentHashMap.newKeySet();
    private final java.util.List<ServerSocket> servers = new java.util.concurrent.CopyOnWriteArrayList<>();
    private ServerSocket server;
    private Consumer<NetEvent> sink;
    private final AtomicInteger nextOrdinal = new AtomicInteger();
    private volatile boolean closing;
    /** Whether this transport holds the shards, from its first plain TCP port to its close. */
    private boolean holdsShards;

    /**
     * @param hostGate whether a test host waits on connections by client port ({@link #connectionFrom}, {@link #awaitAccepted})
     * @param log where a port's failed accept is told, from its accept thread
     */
    public SocketTransport(boolean hostGate, Consumer<String> log) {
        this.hostGate = hostGate;
        this.log = log;
        this.loginMs = hostGate ? 0 : LOGIN_MS;
    }

    /**
     * The connections accepted and not yet ended, of every transport of the JVM: past {@link #MOST_CONNECTIONS} one is
     * closed as it is accepted, and the world never sees it. A deliberate deviation (design §2, D-connection-cap).
     */
    static final class Seats {
        private final int most;
        private final AtomicInteger held = new AtomicInteger();

        Seats(int most) {
            this.most = most;
        }

        /** A seat, or null while {@code most} are held. */
        Seat take() {
            if (held.incrementAndGet() > most) {
                held.decrementAndGet();
                return null;
            }
            return new Seat(this);
        }
    }

    /** A connection's place in its {@link Seats}, given back once. */
    static final class Seat {
        private final Seats seats;
        private final AtomicBoolean given = new AtomicBoolean();

        Seat(Seats seats) {
            this.seats = seats;
        }

        void give() {
            if (given.compareAndSet(false, true)) {
                seats.held.decrementAndGet();
            }
        }
    }

    /** At most {@code most} connections of this transport's at once, apart from the JVM's; for a test. */
    void mostConnections(int most) {
        this.seats = new Seats(most);
    }

    /** How long a connection has to send a packet that may be a login's; for a test. */
    void loginMs(long ms) {
        this.loginMs = ms;
    }

    /**
     * Whether {@code f}, before a login, may be one: a packet of more than 10 bytes, or a forgotten password's of any
     * length.
     */
    private static boolean mayLogIn(Frame f) {
        return f.length() > 10 || f.opcode() == 4;
    }

    /**
     * Ends {@code c} once {@link #loginMs} from its accept has gone by with no packet that may be a login's, the world
     * seeing it closed. A deliberate deviation (design §2, D-login-deadline).
     */
    private void loginDeadline(Live c, long acceptedNanos) {
        long ms = loginMs;
        if (ms <= 0) {
            return;
        }
        long left = ms - TimeUnit.NANOSECONDS.toMillis(System.nanoTime() - acceptedNanos);
        DEADLINES.schedule(() -> {
            if (!c.loginSeen()) {
                c.abort();
            }
        }, Math.max(0, left), TimeUnit.MILLISECONDS);
    }

    /** Whose word on a connection's client is taken, for connections accepted from now on. */
    public void trust(TrustedPeers addresses) {
        this.addresses = addresses;
    }

    /** The address every port binds from now on; null, the default, for every interface, as upstream binds. */
    private volatile java.net.InetAddress bindAddress;

    /** Binds the ports opened from now on to {@code address} alone ({@code bind_address}); null for every interface. */
    public void bindTo(java.net.InetAddress address) {
        this.bindAddress = address;
    }

    /** Where a WebSocket upgraded with a link's subprotocol goes, its client named; null for none. */
    public interface BotLinks {
        void take(Socket socket, Wire.Link link, String host);
    }

    private volatile BotLinks botLinks;

    /**
     * WebSockets upgraded with the bot transport's subprotocol go to {@code links} (docs/bot-transport.md §3.1): every
     * WebSocket is then opened before the world sees it, as a trusted peer's is, so that one carrying links never reaches
     * the world. A deliberate deviation (design §2, D-bot-transport).
     */
    public void botLinks(BotLinks links) {
        this.botLinks = links;
    }

    /** The next accept ordinal, which every port of the world shares: a bot channel's too. */
    @Override
    public int takeOrdinal() {
        return nextOrdinal.getAndIncrement();
    }

    /** How long a trusted peer has to say who its client is; for a test. */
    void preambleMs(long ms) {
        this.preambleMs = ms;
    }

    @Override
    public void start(int port, Consumer<NetEvent> sink) throws IOException {
        start(port, sink, null);
    }

    /** {@link #start}, each connection to the port opened by {@code opener} before the host is told of it; null for none. */
    public void start(int port, Consumer<NetEvent> sink, Opener opener) throws IOException {
        this.sink = sink;
        server = bind(port, Wire.TCP, opener);
    }

    /**
     * What a TCP port reads, and answers, of each connection before the host is told of it, on a thread of the connection's
     * own: a port that serves another protocol beside the game's tells them apart here. A port with one takes its peer for
     * every connection's client.
     */
    public interface Opener {
        /**
         * Reads what comes before the game's stream, {@code socket} blocking, its timeouts the opener's: the bytes read
         * that are the stream's first, and what the host is told of the connection; null, or a throw, when the
         * connection is not the game's, which then closes.
         */
        Opened open(Socket socket) throws IOException;
    }

    /**
     * @param first the stream's bytes the opener read, which the decoder takes first
     * @param note what the host is told of the connection ({@link Connection#opened})
     */
    public record Opened(byte[] first, Object note) {}

    /** Another port, its connections through {@code wire}; after {@link #start}. The port it took. */
    public int listen(int port, Wire wire) throws IOException {
        return bind(port, wire, null).getLocalPort();
    }

    /**
     * The game port, and a WebSocket port whose links are the bot transport's ({@link #botLinks}), on a channel, so that
     * its map links have one ({@link ChannelLink}); every port holds the shards, which write those too. Another
     * WebSocket port's sockets are plain ones, upstream's wire.
     */
    private ServerSocket bind(int port, Wire wire, Opener opener) throws IOException {
        ServerSocketChannel ssc = wire == Wire.TCP || botLinks != null ? ServerSocketChannel.open() : null;
        ServerSocket ss = ssc != null ? ssc.socket() : new ServerSocket();
        ss.setReuseAddress(true);
        ss.bind(new InetSocketAddress(bindAddress, port));
        synchronized (this) {
            if (!holdsShards) {
                Shard.hold();
                holdsShards = true;
            }
        }
        servers.add(ss);
        if (wire == Wire.TCP) {
            Thread.ofVirtual().name("accept-" + ss.getLocalPort()).start(() -> acceptTcp(ssc, opener));
        } else {
            Thread.ofVirtual().name("accept-" + ss.getLocalPort()).start(() -> acceptLoop(ss, wire));
        }
        return ss;
    }

    /** The connections not yet ended: those over TCP, then those over WebSocket. Any thread. */
    public int[] openByWire() {
        int[] out = new int[2];
        for (Live c : open) {
            out[c.webSocket() ? 1 : 0]++;
        }
        return out;
    }

    @Override
    public int port() {
        return server.getLocalPort();
    }

    private void acceptLoop(ServerSocket server, Wire wire) {
        while (!closing) {
            Socket s;
            try {
                s = server.accept();
            } catch (IOException e) {
                if (!acceptAgain(server.getLocalPort(), server.isClosed(), e)) {
                    return;
                }
                continue;
            }
            long at = System.nanoTime();
            Seat seat = seats.take();
            if (seat == null) {
                closeQuietly(s);
                continue;
            }
            try {
                s.setTcpNoDelay(true);
            } catch (SocketException e) {
                // the connection is already gone; its reader sees that
            }
            if (addresses.trusts(s.getInetAddress()) || botLinks != null && wire.webSocket()) {
                Socket taken = s;
                Thread.ofVirtual().name("upgrade-" + s.getPort()).start(() -> openTrusted(taken, wire, at, seat));
                continue;
            }
            takeOn(new SocketConnection(nextOrdinal.getAndIncrement(), s, wire, TrustedPeers.host(s.getInetAddress()), null, at),
                    seat);
        }
    }

    private void takeOn(SocketConnection c, Seat seat) {
        c.seat = seat;
        accepted(c);
        loginDeadline(c, c.acceptedNanos);
        Thread.ofVirtual().name("read-" + c.ordinal).start(c::readLoop);
        c.writer.start();
        if (closing) {
            // A close of the transport while this one was taken on may have looked for it before it was open.
            c.abort();
        }
    }

    /**
     * A trusted peer's WebSocket: opened before the world sees it, so that its client is the one the upgrade's headers
     * name ({@link TrustedPeers#resolve}); refused for a header it sends malformed, or an upgrade not done in time.
     */
    private void openTrusted(Socket s, Wire wire, long at, Seat seat) {
        Wire.Link link = null;
        java.util.concurrent.ScheduledFuture<?> deadline = deadline(s);
        try {
            link = wire.open(s);
        } catch (IOException | RuntimeException e) {
            // refused, or the peer went; the socket is closed below
        } finally {
            deadline.cancel(false);
            preambles.remove(s);
        }
        String host = null;
        if (link != null && !closing) {
            Wire.Handshake h = link.handshake();
            switch (addresses.resolve(s.getInetAddress(), n -> h == null ? null : h.headers().get(n))) {
                case TrustedPeers.Resolved.Client c -> host = TrustedPeers.host(c.address());
                case TrustedPeers.Resolved.Refused r -> log.accept("refusing a WebSocket from "
                        + s.getInetAddress().getHostAddress() + ": " + r.why());
            }
        }
        if (host == null) {
            closeQuietly(s);
            seat.give();
            return;
        }
        BotLinks bots = botLinks;
        if (bots != null && WebSocketWire.transportLink(link.subprotocol())) {
            // A link is the bot transport's to bound from here on.
            seat.give();
            bots.take(s, link, host);
            return;
        }
        takeOn(new SocketConnection(nextOrdinal.getAndIncrement(), s, wire, host, link, at), seat);
    }

    /** Closes {@code c} once {@link #preambleMs} has gone by, unless cancelled; it is {@link #close}'s until then. */
    private java.util.concurrent.ScheduledFuture<?> deadline(java.io.Closeable c) {
        preambles.add(c);
        if (closing) {
            closeQuietly(c);
        }
        return DEADLINES.schedule(() -> closeQuietly(c), preambleMs, TimeUnit.MILLISECONDS);
    }

    private static void closeQuietly(java.io.Closeable c) {
        try {
            c.close();
        } catch (IOException e) {
            // closing anyway
        }
    }

    /**
     * After a failed accept on {@code port}: false once the port has closed. Else the failure is logged and the next
     * accept comes a second on, as upstream's server channel stays open after an IOException and its acceptor stops
     * reading for a second (Netty 4.1.33 AbstractNioMessageChannel.closeOnReadError, ServerBootstrapAcceptor.exceptionCaught):
     * a descriptor limit or a short memory fails an accept, not the port.
     */
    private boolean acceptAgain(int port, boolean portClosed, IOException e) {
        if (closing || portClosed) {
            return false;
        }
        log.accept("accepting on port " + port + " failed, accepting again in 1 s: " + e);
        try {
            Thread.sleep(1000);
        } catch (InterruptedException ie) {
            Thread.currentThread().interrupt();
            return false;
        }
        return true;
    }

    private void accepted(Live c) {
        open.add(c);
        sink.accept(new NetEvent.Accepted(c));
        if (hostGate) {
            synchronized (byClientPort) {
                byClientPort.put(hostKey(c.listenPort(), c.clientPort()), c);
                byClientPort.notifyAll();
            }
        }
    }

    private void acceptTcp(ServerSocketChannel server, Opener opener) {
        while (!closing) {
            SocketChannel ch;
            try {
                ch = server.accept();
            } catch (IOException e) {
                if (!acceptAgain(server.socket().getLocalPort(), !server.isOpen(), e)) {
                    return;
                }
                continue;
            }
            long at = System.nanoTime();
            Seat seat = seats.take();
            if (seat == null) {
                closeQuietly(ch);
                continue;
            }
            if (opener != null) {
                SocketChannel taken = ch;
                Thread.ofVirtual().name("open-" + ch.socket().getPort()).start(() -> open(taken, opener, at, seat));
                continue;
            }
            if (addresses.proxyProtocol() != TrustedPeers.ProxyProtocol.OFF && trustedPeer(ch)) {
                SocketChannel taken = ch;
                Thread.ofVirtual().name("proxy-" + ch.socket().getPort()).start(() -> readProxyHeader(taken, at, seat));
                continue;
            }
            takeOn(ch, null, null, null, at, seat);
        }
    }

    /** A connection to a port with an opener: taken on once {@code opener} has opened it, else closed. */
    private void open(SocketChannel ch, Opener opener, long at, Seat seat) {
        preambles.add(ch);
        if (closing) {
            closeQuietly(ch);
        }
        Opened o = null;
        try {
            o = opener.open(ch.socket());
        } catch (IOException | RuntimeException e) {
            // not the game's, or the peer went; the socket is closed below
        } finally {
            preambles.remove(ch);
        }
        if (o == null || closing) {
            closeQuietly(ch);
            seat.give();
            return;
        }
        takeOn(ch, null, o.first(), o.note(), at, seat);
    }

    private boolean trustedPeer(SocketChannel ch) {
        java.net.InetAddress peer = ch.socket().getInetAddress();
        return peer != null && addresses.trusts(peer);
    }

    /**
     * A trusted peer's connection to the game port: its PROXY header read before the world sees it, the client the one it
     * names; with none, refused when {@code proxy_protocol} requires one, else its peer is its client and the bytes read
     * looking for one are its stream's first. Refused for a header malformed or not sent in time.
     */
    private void readProxyHeader(SocketChannel ch, long at, Seat seat) {
        java.net.InetAddress peer = ch.socket().getInetAddress();
        ProxyHeader.Result r = null;
        String why = null;
        java.util.concurrent.ScheduledFuture<?> deadline = deadline(ch);
        try {
            r = ProxyHeader.read(java.nio.channels.Channels.newInputStream(ch));
        } catch (IOException | RuntimeException e) {
            why = e instanceof java.nio.channels.AsynchronousCloseException ? "no PROXY header within " + preambleMs + " ms"
                    : String.valueOf(e.getMessage());
        } finally {
            deadline.cancel(false);
            preambles.remove(ch);
        }
        String host = null;
        byte[] first = null;
        // Under public_clients_only a trusted peer names its client or is refused, under optional too, a
        // deliberate deviation (design §2, D-public-clients).
        boolean required = addresses.proxyProtocol() == TrustedPeers.ProxyProtocol.REQUIRED || addresses.publicOnly();
        switch (r) {
            case ProxyHeader.Proxied p when !addresses.admits(p.client()) ->
                    why = "a PROXY header naming " + p.client().getHostAddress() + ", not a public address (public_clients_only)";
            case ProxyHeader.Proxied p -> host = TrustedPeers.host(p.client());
            // A health check of the proxy's own, or a client it cannot name: no player's, under required.
            case ProxyHeader.Local _ when required -> why = "a PROXY header naming no client" + (addresses.publicOnly()
                    ? " (public_clients_only)" : "");
            case ProxyHeader.Local _ -> host = TrustedPeers.host(peer);
            case ProxyHeader.Absent a when !required -> {
                host = TrustedPeers.host(peer);
                first = a.read();
            }
            case ProxyHeader.Absent _ -> why = "no PROXY header" + (addresses.publicOnly() ? " (public_clients_only)" : "");
            case null -> {}
        }
        if (host == null || closing) {
            if (why != null && !closing) {
                log.accept("refusing a connection from " + peer.getHostAddress() + ": " + why);
            }
            closeQuietly(ch);
            seat.give();
            return;
        }
        takeOn(ch, host, first, null, at, seat);
    }

    /**
     * Takes {@code ch} on: its client {@code host}, the peer when null; {@code first} the stream's bytes already read, when
     * any, which go to the world first; {@code opened} what its opener said of it; {@code at} when it was accepted.
     */
    private void takeOn(SocketChannel ch, String host, byte[] first, Object opened, long at, Seat seat) {
        TcpConnection c;
        try {
            ch.configureBlocking(false);
            // The kernel sizes the socket buffers, where upstream sets 10,000 bytes each way (Server.java:510-511,
            // :537-538, :553-554): timing only, as write's hold-back is (U7).
            try {
                ch.setOption(StandardSocketOptions.TCP_NODELAY, true);
            } catch (IOException e) {
                // the connection is already gone; its shard sees that
            }
            c = new TcpConnection(nextOrdinal.getAndIncrement(), ch, host, opened, at);
        } catch (IOException e) {
            try {
                ch.close();
            } catch (IOException ignored) {
                // closing anyway
            }
            seat.give();
            return;
        }
        c.seat = seat;
        accepted(c);
        loginDeadline(c, at);
        if (first != null && first.length > 0 && !c.first(first)) {
            c.end();
        } else if (!c.shard.join(c)) {
            // The shards stopped while it was taken on, so none will end it.
            c.end();
        } else if (closing) {
            // A close of the transport while it was taken on may have looked for it before it was open.
            c.abort();
        }
    }

    private static long hostKey(int listenPort, int clientPort) {
        return (long) listenPort << 32 | (clientPort & 0xFFFFFFFFL);
    }

    @Override
    public Connection connectionFrom(int listenPort, int clientPort) {
        requireHostGate();
        return byClientPort.get(hostKey(listenPort, clientPort));
    }

    @Override
    public java.util.Collection<? extends Connection> hostConnections() {
        requireHostGate();
        return byClientPort.values();
    }

    @Override
    public Connection awaitAccepted(int listenPort, int clientPort, long timeoutMs) throws InterruptedException {
        requireHostGate();
        long deadline = System.nanoTime() + TimeUnit.MILLISECONDS.toNanos(timeoutMs);
        long key = hostKey(listenPort, clientPort);
        synchronized (byClientPort) {
            while (true) {
                Live c = byClientPort.get(key);
                if (c != null) {
                    return c;
                }
                long left = deadline - System.nanoTime();
                if (left <= 0) {
                    return null;
                }
                TimeUnit.NANOSECONDS.timedWait(byClientPort, left);
            }
        }
    }

    @Override
    public void forget(int listenPort, int clientPort) {
        requireHostGate();
        byClientPort.computeIfPresent(hostKey(listenPort, clientPort), (k, c) -> c.closed() ? null : c);
    }

    @Override
    public void close() {
        closing = true;
        for (ServerSocket ss : servers) {
            try {
                ss.close();
            } catch (IOException e) {
                // closing anyway
            }
        }
        for (java.io.Closeable c : preambles) {
            closeQuietly(c);
        }
        for (Live c : open) {
            c.abort();
        }
        synchronized (this) {
            if (holdsShards) {
                holdsShards = false;
                Shard.release();
            }
        }
    }

    private void requireHostGate() {
        if (!hostGate) {
            throw new IllegalStateException("connections are looked up by client port only for a test host");
        }
    }

    /**
     * From now until {@link #wakeHeld} on this thread, bytes and closes it hands over wake their shard only once every
     * {@link #WAKE_EVERY} connections handed to that shard, not at each: a game thread's update phase hands one connection
     * after another, and a shard drains its list sooner than the next comes, so each would wake it. What is handed waits
     * at most for the next wake or the shard's own next turn; nothing handed is reordered or held past {@code wakeHeld}.
     */
    public static void holdWakes() {
        HELD.get().on = true;
    }

    /** Ends {@link #holdWakes}: each shard handed a connection since its last wake is woken now. */
    public static void wakeHeld() {
        Held h = HELD.get();
        h.on = false;
        for (int i = 0; i < h.pending.length; i++) {
            if (h.pending[i] > 0) {
                h.pending[i] = 0;
                Shard s = h.shards[i];
                h.shards[i] = null;
                s.wake();
            }
        }
    }

    /** Connections a shard is handed under {@link #holdWakes} between two wakes, at most. */
    static final int WAKE_EVERY = 16;

    private static final ThreadLocal<Held> HELD = ThreadLocal.withInitial(Held::new);

    /** A thread's held wakes: by shard index, the connections handed since that shard's last wake, and the shard. */
    private static final class Held {
        boolean on;
        final int[] pending = new int[Shard.COUNT];
        final Shard[] shards = new Shard[Shard.COUNT];
    }

    /** The shard that reads and writes {@code c}, a game port connection; for a test. */
    static int shardOf(Connection c) {
        return ((TcpConnection) c).shard.index;
    }

    /** How many transports hold the shards; for a test. */
    static int shardHolders() {
        return Shard.holders();
    }

    /** Whether {@code c}'s shard is part way through writing it, the kernel having taken no more: for a test. */
    static boolean midWrite(Connection c) {
        SelectionKey k = ((TcpConnection) c).key;
        return k != null && k.isValid() && (k.interestOps() & SelectionKey.OP_WRITE) != 0;
    }

    /** How many writes {@code c} keeps to write, of either kind of connection; for a test. */
    static int kept(Connection c) {
        return c instanceof TcpConnection t ? t.out.size() : ((SocketConnection) c).out.size();
    }

    /** The writer thread of {@code c}, a connection a thread of its own writes; for a test. */
    static Thread writer(Connection c) {
        return ((SocketConnection) c).writer;
    }

    /** The capacity of the WebSocket writer's buffer of {@code c}, a WebSocket connection; for a test. */
    static int heldCapacity(Connection c) {
        return WebSocketWire.heldCapacity(((SocketConnection) c).link);
    }

    /** Whether {@code c} is still registered with its shard's selector; for a test. */
    static boolean registered(Connection c) {
        SelectionKey k = ((TcpConnection) c).key;
        return k != null && k.isValid();
    }

    /** A buffer lent to the writer: its first {@code length} bytes to send, then given back to {@code sent}. */
    private record Lent(byte[] buf, int length, java.util.function.Consumer<byte[]> sent) {}

    /**
     * What a shard reads and writes: a non-blocking channel registered with its selector, its key's attachment. Each
     * method but {@link #listed} is the shard's alone.
     */
    interface Member {
        /** Whether it waits in its shard's list of members to see to. Any thread. */
        AtomicBoolean listed();

        void register(Selector selector);

        /** Writes what waits as far as the kernel takes it, or ends it. */
        void serve();

        /** Its channel is readable: {@code b} the shard's buffer. */
        void read(ByteBuffer b);

        void end();
    }

    /** A connection the transport ends at its close. */
    private interface Live extends Connection {
        void abort();

        /** Whether it has sent a packet that may be a login's. */
        boolean loginSeen();

        /** The port of the transport's the connection reached. */
        int listenPort();
    }

    private final class SocketConnection implements Live {
        final int ordinal;
        final Socket socket;
        final int clientPort;
        final int listenPort;
        final AtomicLong handled = new AtomicLong();
        final AtomicLong written = new AtomicLong();
        /** Bytes handed over and not yet taken by the writer. */
        final AtomicLong queued = new AtomicLong();
        volatile boolean closeAsked;
        /** What the writer has to send, in order: whole arrays, and {@link Lent} buffers. */
        final LinkedBlockingQueue<Object> out = new LinkedBlockingQueue<>();
        final FrameDecoder decoder = new FrameDecoder();
        volatile boolean closed;
        final AtomicBoolean aborted = new AtomicBoolean();
        /** Its place in the connections held, given back as it is aborted; null for none. */
        volatile Seat seat;
        volatile boolean loginSeen;

        @Override
        public boolean loginSeen() {
            return loginSeen;
        }

        private void seen(Frame f) {
            if (!loginSeen && mayLogIn(f)) {
                loginSeen = true;
            }
        }
        /** The player it carries, once one has joined on it; for the log. */
        volatile String player;

        @Override
        public void named(String player) {
            this.player = player;
        }

        /** Past {@link #MAX_QUEUED}: the connection goes, with a line saying so, which a close for any other reason has not. */
        private void overflowed() {
            if (!aborted.get()) {
                log.accept("closing connection " + ordinal + " of " + hostAddress() + ":" + clientPort + " ("
                        + (player == null ? "no player" : player) + "): " + queued.get() + " bytes queued, past " + MAX_QUEUED);
            }
            abort();
        }
        volatile boolean joined;
        final Wire wire;
        /** The wire's link, once the reader has opened it; null if it failed. */
        volatile Wire.Link link;
        final CountDownLatch opened = new CountDownLatch(1);
        final Thread writer;
        final CountDownLatch writerDone = new CountDownLatch(1);

        final String hostAddress;
        final long acceptedNanos;

        /**
         * @param hostAddress its client's address
         * @param link its wire's link, when it was opened before the world saw it; else its reader opens it
         * @param acceptedNanos when its socket was accepted
         */
        SocketConnection(int ordinal, Socket socket, Wire wire, String hostAddress, Wire.Link link, long acceptedNanos) {
            this.ordinal = ordinal;
            this.acceptedNanos = acceptedNanos;
            this.socket = socket;
            this.clientPort = socket.getPort();
            this.listenPort = socket.getLocalPort();
            this.wire = wire;
            this.hostAddress = hostAddress;
            this.writer = Thread.ofVirtual().name("write-" + ordinal).unstarted(this::writeLoop);
            if (link != null) {
                this.link = link;
                opened.countDown();
            }
        }

        @Override
        public boolean webSocket() {
            return wire.webSocket();
        }

        @Override
        public Wire.Handshake handshake() {
            Wire.Link l = link;
            return l == null ? null : l.handshake();
        }

        @Override
        public int ordinal() {
            return ordinal;
        }

        @Override
        public int clientPort() {
            return clientPort;
        }

        @Override
        public int listenPort() {
            return listenPort;
        }

        @Override
        public String hostAddress() {
            return hostAddress;
        }

        @Override
        public long acceptedNanos() {
            return acceptedNanos;
        }

        @Override
        public long bytesHandled() {
            return handled.get();
        }

        @Override
        public boolean closed() {
            return closed;
        }

        @Override
        public void write(byte[] bytes) {
            if (bytes.length > 0) {
                written.addAndGet(bytes.length);
                // Nothing more is written once it has ended, so nothing is kept: Player.write drops a packet once the
                // channel is closed (Player.java:694-699).
                if (aborted.get()) {
                    return;
                }
                // A peer that stops reading holds every tick's bytes here, each tick's going out as the kernel takes
                // it; a logout's last ticks and confirm follow the backlog until the close. Past MAX_QUEUED the
                // connection goes, as a dropped one does, a deliberate deviation (design §2, U7).
                if (queued.addAndGet(bytes.length) > MAX_QUEUED) {
                    overflowed();
                    return;
                }
                out.add(bytes);
            }
        }

        @Override
        public void write(byte[] buf, int length, java.util.function.Consumer<byte[]> sent) {
            if (length > 0) {
                written.addAndGet(length);
                if (aborted.get()) {
                    sent.accept(buf);
                    return;
                }
                if (queued.addAndGet(length) > MAX_QUEUED) {
                    overflowed();
                    sent.accept(buf);
                    return;
                }
                out.add(new Lent(buf, length, sent));
            } else {
                sent.accept(buf);
            }
        }

        @Override
        public long bytesWritten() {
            return written.get();
        }

        @Override
        public boolean closing() {
            return closeAsked || aborted.get();
        }

        @Override
        public void closeAfterWrites() {
            closeAsked = true;
            out.add(CLOSE);
        }

        @Override
        public void close() {
            closeAfterWrites();
            if (link == null) {
                // The wire still opening (a TLS handshake, an HTTP upgrade), which the writer waits for: nothing has gone
                // out, so the socket goes now, as channelRegistered's refusal closes the channel at once
                // (RSCConnectionHandler.java:129-133).
                abort();
            } else if (!aborted.get()) {
                Thread.ofVirtual().name("close-" + ordinal).start(this::closeAtOnce);
            }
        }

        /**
         * Netty's close for a writer that blocks: the writer writes on toward the close, and once it is parked short of it,
         * in a write the kernel will not take, what is left is dropped. Parked at two looks a millisecond apart, so that a
         * moment's wait for a lock is not taken for it.
         */
        private void closeAtOnce() {
            try {
                boolean parked = false;
                while (!aborted.get() && !writerDone.await(1, TimeUnit.MILLISECONDS)) {
                    boolean now = writer.getState() == Thread.State.WAITING;
                    if (parked && now) {
                        abort();
                    }
                    parked = now;
                }
            } catch (InterruptedException e) {
                abort();
            }
        }

        @Override
        public void joined(boolean joined) {
            this.joined = joined;
        }

        @Override
        public void authentic(fastrsc.server.protocol.Isaac in, FrameReader.OpcodeCheck check) {
            decoder.authentic(in, check);
        }

        @Override
        public void plain(FrameReader.Framing framing) {
            decoder.plain(framing);
        }

        @Override
        public FrameDecoder.Client client() {
            return decoder.client();
        }

        void readLoop() {
            byte[] buf = new byte[8192];
            try {
                Wire.Link in = link;
                if (in == null) {
                    // The upgrade, TLS handshake and head both, is done within the preamble's deadline or the
                    // connection closes, a deliberate deviation (design §2, D-ws-upgrade-deadline).
                    java.util.concurrent.ScheduledFuture<?> deadline = wire.webSocket() ? deadline(socket) : null;
                    try {
                        in = wire.open(socket);
                        link = in;
                    } finally {
                        if (deadline != null) {
                            deadline.cancel(false);
                            preambles.remove(socket);
                        }
                        opened.countDown();
                    }
                }
                int n;
                while ((n = in.read(buf)) > 0) {
                    decoder.feed(buf, n, joined, f -> {
                        seen(f);
                        sink.accept(new NetEvent.Read(this, f));
                        handled.addAndGet(f.wireBytes());
                    });
                    if (decoder.broken()) {
                        // RSCConnectionHandler.exceptionCaught closes the channel (RSCConnectionHandler.java:217-220).
                        break;
                    }
                }
            } catch (IOException e) {
                // the peer or the server closed it
            } finally {
                // The event goes out before the flag: a connection seen closed has its Closed in the sink already, which a
                // lockstep host's wait for input relies on (GameServer.awaitInput).
                sink.accept(new NetEvent.Closed(this));
                closed = true;
                synchronized (byClientPort) {
                    byClientPort.notifyAll();
                }
                // Netty, without half-closure, closes the channel at the peer's end of stream and fails what
                // was still to be written (Server.java:508-511 sets no ALLOW_HALF_CLOSURE): so does this.
                abort();
            }
        }

        /**
         * Writes what is handed over, once the wire is open; a flush whenever nothing more is waiting. A close after the
         * writes ends a WebSocket with its Close, the socket then the wire's to close, the reader reading on to the peer's
         * Close: a deliberate deviation (design §2, D-ws-close).
         */
        void writeLoop() {
            boolean wireCloses = false;
            try {
                opened.await();
                Wire.Link o = link;
                if (o == null) {
                    return;
                }
                while (true) {
                    Object next = out.take();
                    queued.addAndGet(-(next instanceof Lent lent ? lent.length : ((byte[]) next).length));
                    if (next == ABORT) {
                        break;
                    }
                    if (next == CLOSE) {
                        o.flush();
                        wireCloses = !aborted.get() && o.close(WebSocketWire.NORMAL);
                        break;
                    }
                    if (next instanceof Lent l) {
                        o.write(l.buf, l.length);
                        l.sent.accept(l.buf);
                    } else {
                        o.write((byte[]) next);
                    }
                    if (out.isEmpty()) {
                        o.flush();
                    }
                }
            } catch (IOException | InterruptedException e) {
                // gone
            } finally {
                writerDone.countDown();
                if (!wireCloses) {
                    abort();
                }
                out.clear();
            }
        }

        /** Closes the socket once and wakes the writer, which writes nothing more. */
        @Override
        public void abort() {
            if (!aborted.compareAndSet(false, true)) {
                return;
            }
            try {
                socket.close();
            } catch (IOException e) {
                // already closed
            }
            out.add(ABORT);
            open.remove(this);
            if (seat != null) {
                seat.give();
            }
        }
    }

    /**
     * A plain TCP connection on a non-blocking channel, read and written by its {@link Shard}. What is handed over waits
     * in {@link #out}, in order; the shard writes each item as far as the kernel takes it, and the item it is writing
     * stays at the head until the kernel has taken all of it, so a later one never goes ahead of it.
     */
    private final class TcpConnection implements Live, Member {
        final int ordinal;
        final SocketChannel channel;
        final int clientPort;
        final int listenPort;
        final String hostAddress;
        final Shard shard;
        final AtomicLong handled = new AtomicLong();
        final AtomicLong written = new AtomicLong();
        /** Bytes handed over and not yet taken by the shard: the item it is writing is taken. */
        final AtomicLong queued = new AtomicLong();
        volatile boolean closeAsked;
        /** A {@link #close}, not a close after writes, was asked for. */
        volatile boolean closeNow;
        final ConcurrentLinkedQueue<Object> out = new ConcurrentLinkedQueue<>();
        final FrameDecoder decoder = new FrameDecoder();
        volatile boolean closed;
        final AtomicBoolean aborted = new AtomicBoolean();
        /** Its place in the connections held, given back as it is aborted; null for none. */
        volatile Seat seat;
        volatile boolean loginSeen;

        @Override
        public boolean loginSeen() {
            return loginSeen;
        }

        private void seen(Frame f) {
            if (!loginSeen && mayLogIn(f)) {
                loginSeen = true;
            }
        }
        /** The player it carries, once one has joined on it; for the log. */
        volatile String player;

        @Override
        public void named(String player) {
            this.player = player;
        }

        /** Past {@link #MAX_QUEUED}: the connection goes, with a line saying so, which a close for any other reason has not. */
        private void overflowed() {
            if (!aborted.get()) {
                log.accept("closing connection " + ordinal + " of " + hostAddress() + ":" + clientPort + " ("
                        + (player == null ? "no player" : player) + "): " + queued.get() + " bytes queued, past " + MAX_QUEUED);
            }
            abort();
        }
        final AtomicBoolean ended = new AtomicBoolean();
        volatile boolean joined;
        /** What its port's opener said of it; null for none. */
        final Object opened;
        final long acceptedNanos;
        /** Whether it waits in its shard's queue of connections to see to. */
        final AtomicBoolean listed = new AtomicBoolean();

        @Override
        public AtomicBoolean listed() {
            return listed;
        }
        // The shard's own: its registration, the item it is writing and that item's bytes not yet taken.
        SelectionKey key;
        Object head;
        ByteBuffer headBytes;

        /**
         * @param hostAddress its client's address; null for its peer's
         * @param opened what its port's opener said of it; null for none
         * @param acceptedNanos when it was accepted
         */
        TcpConnection(int ordinal, SocketChannel channel, String hostAddress, Object opened, long acceptedNanos) throws IOException {
            this.ordinal = ordinal;
            this.acceptedNanos = acceptedNanos;
            this.channel = channel;
            Socket s = channel.socket();
            this.clientPort = s.getPort();
            this.listenPort = s.getLocalPort();
            this.hostAddress = hostAddress != null ? hostAddress : TrustedPeers.host(s.getInetAddress());
            this.opened = opened;
            this.shard = Shard.next();
        }

        @Override
        public Object opened() {
            return opened;
        }

        /**
         * The stream's first bytes, read before it joined its shard, as {@link #read} takes what the peer sends; false
         * when they broke the decoder, and the connection is to end. Before the join, so no shard reads it meanwhile.
         */
        boolean first(byte[] b) {
            decoder.feed(b, b.length, joined, f -> {
                seen(f);
                sink.accept(new NetEvent.Read(this, f));
                handled.addAndGet(f.wireBytes());
            });
            return !decoder.broken();
        }

        @Override
        public int ordinal() {
            return ordinal;
        }

        @Override
        public int clientPort() {
            return clientPort;
        }

        @Override
        public int listenPort() {
            return listenPort;
        }

        @Override
        public String hostAddress() {
            return hostAddress;
        }

        @Override
        public long acceptedNanos() {
            return acceptedNanos;
        }

        @Override
        public long bytesHandled() {
            return handled.get();
        }

        @Override
        public boolean closed() {
            return closed;
        }

        @Override
        public void write(byte[] bytes) {
            if (bytes.length > 0) {
                written.addAndGet(bytes.length);
                // As SocketConnection.write: nothing kept once it has ended, and past MAX_QUEUED the connection goes (U7).
                if (aborted.get()) {
                    return;
                }
                if (queued.addAndGet(bytes.length) > MAX_QUEUED) {
                    overflowed();
                    return;
                }
                hand(bytes);
            }
        }

        @Override
        public void write(byte[] buf, int length, Consumer<byte[]> sent) {
            if (length > 0) {
                written.addAndGet(length);
                if (aborted.get()) {
                    sent.accept(buf);
                    return;
                }
                if (queued.addAndGet(length) > MAX_QUEUED) {
                    overflowed();
                    sent.accept(buf);
                    return;
                }
                hand(new Lent(buf, length, sent));
            } else {
                sent.accept(buf);
            }
        }

        private void hand(Object item) {
            out.add(item);
            shard.see(this);
        }

        @Override
        public long bytesWritten() {
            return written.get();
        }

        @Override
        public boolean closing() {
            return closeAsked || aborted.get();
        }

        @Override
        public void closeAfterWrites() {
            closeAsked = true;
            hand(CLOSE);
        }

        @Override
        public void close() {
            closeNow = true;
            closeAfterWrites();
        }

        @Override
        public void joined(boolean joined) {
            this.joined = joined;
        }

        @Override
        public void authentic(fastrsc.server.protocol.Isaac in, FrameReader.OpcodeCheck check) {
            decoder.authentic(in, check);
        }

        @Override
        public void plain(FrameReader.Framing framing) {
            decoder.plain(framing);
        }

        @Override
        public FrameDecoder.Client client() {
            return decoder.client();
        }

        /** Closes the channel once; its shard then ends it, after any read under way. Any thread. */
        @Override
        public void abort() {
            if (!aborted.compareAndSet(false, true)) {
                return;
            }
            try {
                channel.close();
            } catch (IOException e) {
                // already closed
            }
            open.remove(this);
            if (seat != null) {
                seat.give();
            }
            shard.see(this);
        }

        // ---- the shard's ----

        @Override
        public void register(Selector selector) {
            try {
                key = channel.register(selector, SelectionKey.OP_READ, this);
            } catch (IOException | RuntimeException e) {
                end();
                return;
            }
            serve();
        }

        /**
         * Writes what is handed over as far as the kernel takes it; ends it once aborted, once it reaches a close, or once
         * the kernel takes no more after a {@link #close}.
         */
        @Override
        public void serve() {
            if (aborted.get()) {
                end();
                return;
            }
            try {
                while (true) {
                    if (head == null) {
                        Object next = out.poll();
                        if (next == null) {
                            interest(false);
                            return;
                        }
                        queued.addAndGet(-(next instanceof Lent lent ? lent.length : ((byte[]) next).length));
                        if (next == CLOSE) {
                            // Everything handed over before it is written: SocketConnection.writeLoop's flush and close.
                            end();
                            return;
                        }
                        head = next;
                        headBytes = next instanceof Lent l ? ByteBuffer.wrap(l.buf, 0, l.length) : ByteBuffer.wrap((byte[]) next);
                    }
                    channel.write(headBytes);
                    if (headBytes.hasRemaining()) {
                        if (closeNow) {
                            end();
                        } else {
                            interest(true);
                        }
                        return;
                    }
                    if (head instanceof Lent l) {
                        l.sent.accept(l.buf);
                    }
                    head = null;
                    headBytes = null;
                }
            } catch (IOException | RuntimeException e) {
                end();
            }
        }

        private void interest(boolean write) {
            int ops = SelectionKey.OP_READ | (write ? SelectionKey.OP_WRITE : 0);
            if (key != null && key.isValid() && key.interestOps() != ops) {
                key.interestOps(ops);
            }
        }

        /** What the peer sent, as SocketConnection.readLoop takes it: frames to the sink, then their bytes counted. */
        @Override
        public void read(ByteBuffer b) {
            try {
                // Read whenever the peer sends, the game's inbox having no bound, as Netty reads on; up to 8 buffers a
                // turn, so a flood takes turns with the shard's other connections.
                for (int reads = 0; reads < 8; reads++) {
                    b.clear();
                    int n = channel.read(b);
                    if (n < 0) {
                        end();
                        return;
                    }
                    if (n == 0) {
                        return;
                    }
                    decoder.feed(b.array(), n, joined, f -> {
                        seen(f);
                        sink.accept(new NetEvent.Read(this, f));
                        handled.addAndGet(f.wireBytes());
                    });
                    if (decoder.broken()) {
                        // RSCConnectionHandler.exceptionCaught closes the channel (RSCConnectionHandler.java:217-220).
                        end();
                        return;
                    }
                    if (n < b.capacity()) {
                        return;
                    }
                }
            } catch (IOException | RuntimeException e) {
                end();
            }
        }

        /**
         * SocketConnection.readLoop's end, once: closed, then the channel too. Netty, without half-closure, closes the
         * channel at the peer's end of stream and fails what was still to be written (Server.java:508-511 sets no
         * ALLOW_HALF_CLOSURE): so does this.
         */
        @Override
        public void end() {
            if (!ended.compareAndSet(false, true)) {
                return;
            }
            // The event goes out before the flag, as SocketConnection.readLoop's does: a connection seen closed has its
            // Closed in the sink already (GameServer.awaitInput).
            sink.accept(new NetEvent.Closed(this));
            closed = true;
            synchronized (byClientPort) {
                byClientPort.notifyAll();
            }
            abort();
            if (key != null) {
                key.cancel();
            }
            head = null;
            headBytes = null;
            out.clear();
        }
    }

    /**
     * A platform thread with a selector, which reads and writes the plain TCP connections and map links it was given
     * ({@link Member}), every transport's in the JVM, dealt out among a few of them in turn. A shard is woken at most once while
     * it is not yet awake; the game thread hands a tick's bytes over under {@link #holdWakes}, so a tick of frames costs
     * each shard a wakeup every {@link #WAKE_EVERY} connections, not one a connection. The shards run while a transport
     * holds them: once the last lets go they end what they still have and stop, so a class loader that held a world is
     * let go too.
     */
    static final class Shard {
        private static final int COUNT = Math.max(1, Math.min(4, Runtime.getRuntime().availableProcessors()));
        private static Shard[] all;
        private static int holders;
        private static int dealt;

        static synchronized void hold() {
            holders++;
        }

        static synchronized void release() {
            if (--holders == 0 && all != null) {
                for (Shard s : all) {
                    if (s != null) {
                        s.stop();
                    }
                }
                all = null;
            }
        }

        static synchronized int holders() {
            return holders;
        }

        /** The next shard in turn, made on first use; only while a transport holds the shards. */
        static synchronized Shard next() throws IOException {
            if (holders == 0) {
                throw new IOException("the transport has closed");
            }
            if (all == null) {
                all = new Shard[COUNT];
            }
            int i = Math.floorMod(dealt++, COUNT);
            if (all[i] == null) {
                all[i] = new Shard(i);
            }
            return all[i];
        }

        final int index;
        private volatile boolean stopping;
        private final Selector selector;
        private final ConcurrentLinkedQueue<Member> joining = new ConcurrentLinkedQueue<>();
        private final ConcurrentLinkedQueue<Member> listed = new ConcurrentLinkedQueue<>();
        private final AtomicBoolean woken = new AtomicBoolean();
        private final ByteBuffer readBuffer = ByteBuffer.allocate(8192);
        /** Members to see to at a time ({@link #later}), in the order asked, which is their times' at one delay. */
        private final ConcurrentLinkedQueue<Later> later = new ConcurrentLinkedQueue<>();
        /** How many wait in {@link #later}: the first of an empty list wakes the shard to time its select by it. */
        private final AtomicInteger laters = new AtomicInteger();

        private record Later(Member member, long at) {}

        private Shard(int i) throws IOException {
            index = i;
            selector = Selector.open();
            Thread.ofPlatform().daemon().name("tcp shard " + i).start(this::run);
        }

        /**
         * Takes {@code c} on; false once the shards are stopping, their last pass perhaps over, so that {@code c} is the
         * caller's to end. Under the lock {@link #release} stops them under, so a join that comes first is in that pass.
         */
        @CheckResult
        boolean join(Member c) {
            synchronized (Shard.class) {
                if (stopping) {
                    return false;
                }
                joining.add(c);
            }
            wake();
            return true;
        }

        /** {@code c} has bytes handed over, a close asked for, or has been aborted. Any thread. */
        void see(Member c) {
            if (c.listed().compareAndSet(false, true)) {
                listed.add(c);
                Held h = HELD.get();
                if (!h.on) {
                    wake();
                } else if (h.shards[index] != null && h.shards[index] != this) {
                    // Another generation of shards since the hold began: the old one's wake is owed now.
                    h.shards[index].wake();
                    h.shards[index] = this;
                    h.pending[index] = 1;
                } else if (++h.pending[index] >= WAKE_EVERY) {
                    h.pending[index] = 0;
                    h.shards[index] = null;
                    wake();
                } else {
                    h.shards[index] = this;
                }
            }
        }

        /**
         * {@code c} to be seen to at {@code at} ({@link System#nanoTime}), unless it is sooner; each asks at the same delay
         * from its asking, so the list is in time order. Any thread.
         */
        void later(Member c, long at) {
            later.add(new Later(c, at));
            if (laters.getAndIncrement() == 0) {
                wake();
            }
        }

        private void wake() {
            if (woken.compareAndSet(false, true)) {
                selector.wakeup();
            }
        }

        private void stop() {
            stopping = true;
            selector.wakeup();
        }

        private void run() {
            while (!stopping) {
                try {
                    woken.set(false);
                    Later next = later.peek();
                    long wait = next == null ? 0 : next.at - System.nanoTime();
                    if (!joining.isEmpty() || !listed.isEmpty() || next != null && wait <= 0) {
                        selector.selectNow();
                    } else if (next != null) {
                        selector.select(Math.max(1, TimeUnit.NANOSECONDS.toMillis(wait + 999_999)));
                    } else {
                        selector.select();
                    }
                    Member c;
                    while ((c = joining.poll()) != null) {
                        c.register(selector);
                    }
                    while ((c = listed.poll()) != null) {
                        c.listed().set(false);
                        c.serve();
                    }
                    long now = System.nanoTime();
                    for (Later l; (l = later.peek()) != null && l.at - now <= 0; ) {
                        later.poll();
                        laters.decrementAndGet();
                        l.member.serve();
                    }
                    for (SelectionKey k : selector.selectedKeys()) {
                        Member t = (Member) k.attachment();
                        if (!k.isValid()) {
                            t.end();
                            continue;
                        }
                        int ready = k.readyOps();
                        if ((ready & SelectionKey.OP_READ) != 0) {
                            t.read(readBuffer);
                        }
                        if ((ready & SelectionKey.OP_WRITE) != 0 && k.isValid()) {
                            t.serve();
                        }
                    }
                    selector.selectedKeys().clear();
                } catch (Throwable t) {
                    // A connection's failure ends it alone (serve, read); nothing else may end the shard.
                    selector.selectedKeys().clear();
                }
            }
            // Every transport has closed, and aborted what it had open: those still to be seen to end here.
            Member c;
            while ((c = joining.poll()) != null) {
                c.end();
            }
            later.clear();
            while ((c = listed.poll()) != null) {
                c.end();
            }
            for (SelectionKey k : java.util.List.copyOf(selector.keys())) {
                ((Member) k.attachment()).end();
            }
            try {
                selector.close();
            } catch (IOException e) {
                // stopping anyway
            }
        }
    }
}
