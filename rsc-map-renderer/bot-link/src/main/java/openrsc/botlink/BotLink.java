// SPDX-License-Identifier: MIT
package openrsc.botlink;

import java.io.ByteArrayOutputStream;
import java.io.IOException;
import java.net.InetAddress;
import java.net.URI;
import java.net.UnknownHostException;
import java.time.Duration;
import java.util.ArrayList;
import java.util.BitSet;
import java.util.LinkedHashSet;
import java.util.List;
import java.util.Map;
import java.util.concurrent.CompletableFuture;
import java.util.concurrent.ConcurrentHashMap;
import java.util.concurrent.Executors;
import java.util.concurrent.LinkedBlockingQueue;
import java.util.concurrent.ScheduledExecutorService;
import java.util.concurrent.ScheduledFuture;
import java.util.concurrent.Semaphore;
import java.util.concurrent.ThreadLocalRandom;
import java.util.concurrent.TimeUnit;
import java.util.concurrent.TimeoutException;
import java.util.function.Consumer;
import org.jetbrains.annotations.Nullable;

/**
 * One connection to a fastrsc world's bot transport, carrying many characters as channels. {@link #connect} returns once
 * the server's WELCOME is in. A link that is lost or closed is done: every channel on it ends with
 * {@link Channel.End#LINK_LOST} and a new link is connected in its place ({@link LinkPool} does that). The server's bytes
 * after WELCOME are one zstd stream when the link offered zstd ({@link Compression}); this side's are never compressed.
 * Thread-safe.
 */
public final class BotLink implements AutoCloseable {

    /** How long without a byte from the server before the link is taken for lost. */
    static final long SILENCE_MS = 45_000;

    private static final byte[] NOTHING = new byte[0];
    private static final ScheduledExecutorService TIMERS = Executors.newScheduledThreadPool(
            1, Thread.ofPlatform().name("botlink-timers").daemon().factory());
    private static final java.util.concurrent.atomic.AtomicInteger NUMBERS =
            new java.util.concurrent.atomic.AtomicInteger();

    /**
     * How a link that still takes bytes is found broken, and lost: no PONG to its probe in {@code roundTrip}; channels
     * open and no DATA on any of them in {@code dataSilence}; no channel open, and an open waiting longer than
     * {@code openedSilence} with no OPENED of any open in that time. A probe PING goes every {@code probe}, or the
     * server's heartbeat if sooner.
     */
    public record Liveness(Duration probe, Duration roundTrip, Duration dataSilence, Duration openedSilence) {
        public static final Liveness DEFAULT = new Liveness(
                Duration.ofSeconds(5), Duration.ofSeconds(15), Duration.ofSeconds(15), Duration.ofSeconds(30));
    }

    /**
     * @param client named to the server in HELLO, for its logs
     * @param connectTimeout for the connection, the TLS or WebSocket handshake and the WELCOME
     * @param openTimeout how long {@link #open} keeps a throttled open waiting before it gives up
     * @param lingerMs how long written data waits for the server's next batch before it goes anyway
     * @param trustAnyCertificate take any TLS certificate: a local server's self-signed one
     * @param compression whether HELLO offers zstd
     */
    public record Options(
            String client,
            Duration connectTimeout,
            Duration openTimeout,
            int lingerMs,
            boolean trustAnyCertificate,
            Consumer<String> log,
            Compression compression,
            Liveness liveness) {

        public Options(
                String client,
                Duration connectTimeout,
                Duration openTimeout,
                int lingerMs,
                boolean trustAnyCertificate,
                Consumer<String> log,
                Compression compression) {
            this(
                    client,
                    connectTimeout,
                    openTimeout,
                    lingerMs,
                    trustAnyCertificate,
                    log,
                    compression,
                    Liveness.DEFAULT);
        }

        public static Options defaults(String client) {
            return new Options(
                    client, Duration.ofSeconds(15), Duration.ofMinutes(2), 5, false, s -> {}, Compression.AUTO);
        }

        public Options log(Consumer<String> l) {
            return new Options(
                    client, connectTimeout, openTimeout, lingerMs, trustAnyCertificate, l, compression, liveness);
        }

        public Options trustAnyCertificate(boolean t) {
            return new Options(client, connectTimeout, openTimeout, lingerMs, t, log, compression, liveness);
        }

        public Options openTimeout(Duration d) {
            return new Options(client, connectTimeout, d, lingerMs, trustAnyCertificate, log, compression, liveness);
        }

        public Options compression(Compression c) {
            return new Options(client, connectTimeout, openTimeout, lingerMs, trustAnyCertificate, log, c, liveness);
        }

        public Options liveness(Liveness l) {
            return new Options(client, connectTimeout, openTimeout, lingerMs, trustAnyCertificate, log, compression, l);
        }
    }

    /**
     * Whether a link offers zstd for the server's bytes. A server refuses a link from any host but loopback that does not
     * (ERROR {@value Wire#ERROR_COMPRESSION_REQUIRED}), and grants it to every link that does.
     */
    public enum Compression {
        /** Offered unless the server's host is a loopback address, where bandwidth is free and decoding is not. */
        AUTO,
        /** Always offered. */
        ON,
        /** Never offered: for a loopback server alone. */
        OFF;

        boolean offeredTo(URI uri) {
            return switch (this) {
                case ON -> true;
                case OFF -> false;
                case AUTO -> {
                    if (uri.getHost() == null) {
                        yield true;
                    }
                    try {
                        yield !InetAddress.getByName(uri.getHost()).isLoopbackAddress();
                    } catch (UnknownHostException e) {
                        yield true;
                    }
                }
            };
        }
    }

    /**
     * What the server said of the link and its world.
     *
     * @param heartbeatS seconds of quiet after which the server pings
     * @param holdS seconds a lost channel's player stays in the world for a reattach
     * @param configs the world's custom configs frame: a u16 length counting itself, the opcode, the body
     */
    public record Welcome(
            int protocol,
            int capabilities,
            int world,
            int maxChannels,
            int maxFrame,
            int opensInFlight,
            int heartbeatS,
            int holdS,
            byte[] configs) {}

    /**
     * One character to open: its custom client version, account name and login token, its uid, and the limitations
     * the custom login packet carries after the uid (empty for none).
     */
    public record OpenRequest(int version, String username, String token, long uid, byte[] limits) {
        @Override
        public String toString() {
            return "OpenRequest[" + username + ", version " + version + "]";
        }
    }

    /** OPENED's statuses, by their wire number. */
    public enum Status {
        OK,
        REFUSED,
        TOKEN_REJECTED,
        BOT_LIMIT,
        THROTTLED,
        NOT_TAKEN;

        static Status of(int wire) throws Wire.ProtocolException {
            if (wire < 0 || wire >= values().length) {
                throw new Wire.ProtocolException("unknown OPENED status " + wire);
            }
            return values()[wire];
        }
    }

    /** An open the server answered with anything but OK. {@link #code} is the login code a socket would have read. */
    public static final class OpenRefused extends IOException {
        private final Status status;
        private final int code;

        public OpenRefused(String username, Status status, int code) {
            super(username + ": " + status + " (login code " + code + ")");
            this.status = status;
            this.code = code;
        }

        public Status status() {
            return status;
        }

        public int code() {
            return code;
        }
    }

    /** The server ended the link with ERROR. */
    public static final class LinkError extends IOException {
        private final int code;

        public LinkError(int code, String text) {
            super("bot link error " + code + ": " + text);
            this.code = code;
        }

        public int code() {
            return code;
        }
    }

    private record Answer(
            int status,
            int code,
            long retryAfterMs,
            @Nullable Channel channel) {}

    private final URI uri;
    private final Options options;

    /** Null only while the constructor runs, which {@link #lose} may already be called in. */
    private volatile Pipe pipe;

    private final Wire.Reader reader = new Wire.Reader(Wire.MAX_FRAME);
    private final CompletableFuture<Welcome> welcome = new CompletableFuture<>();
    private final Map<Integer, Channel> channels = new ConcurrentHashMap<>();
    private final Map<Integer, CompletableFuture<Answer>> opening = new ConcurrentHashMap<>();
    private final Map<Integer, OpenRequest> openingRequests = new ConcurrentHashMap<>();
    private final BitSet ids = new BitSet();
    private final Object out = new Object();
    private final LinkedHashSet<Channel> dirty = new LinkedHashSet<>();
    private final LinkedBlockingQueue<byte[]> sends = new LinkedBlockingQueue<>();
    private final CompletableFuture<Throwable> lost = new CompletableFuture<>();
    private volatile @Nullable Semaphore openSlots;
    private @Nullable ScheduledFuture<?> lingering;
    private long batchSeq;
    private final int number = NUMBERS.incrementAndGet();
    private final long startedNanos = System.nanoTime();
    private volatile long lastReceivedNanos = startedNanos;
    /** The reader's alone; read racily for the log line. */
    private long bytesReceived;
    /** The last DATA, or the last OPENED OK: what {@link Liveness#dataSilence} is counted from. */
    private volatile long lastDataNanos = startedNanos;

    private volatile long lastOpenedNanos = startedNanos;
    /** When each open waiting for its OPENED was sent, by id. */
    private final Map<Integer, Long> openSince = new ConcurrentHashMap<>();

    private volatile long lastProbeNanos = startedNanos;
    /** When the probe now waiting for its PONG went, 0 for none; {@link #probeNonce} is its number. */
    private volatile long probeSentNanos;

    private volatile long probeNonce;

    private final Thread writer;
    /** The window HELLO offered to decode zstd with, as a log; 0 for none. */
    private final int zstdWindowLog;
    /** The server's zstd stream, once WELCOME grants it; the reader's alone, but for its close. */
    private volatile @Nullable ZstdIn zstd;

    private BotLink(URI uri, Options options) throws IOException {
        this.uri = uri;
        this.options = options;
        this.zstdWindowLog = options.compression().offeredTo(uri) ? Wire.ZSTD_WINDOW_LOG : 0;
        this.pipe = Pipe.open(uri, options.connectTimeout(), options.trustAnyCertificate(), new Pipe.Listener() {
            @Override
            public void bytes(byte[] b, int off, int n) {
                received(b, off, n);
            }

            @Override
            public void ended(Throwable cause) {
                lose(cause == null ? new IOException("the server closed the link") : cause);
            }
        });
        this.writer = Thread.ofVirtual().name("botlink-write").start(this::writeLoop);
        Watch.LINKS.add(this);
        if (lost.isDone()) {
            // Lost before the fields were set: lose() found them null.
            stopPipeAndWatch();
        }
    }

    private void stopPipeAndWatch() {
        Watch.LINKS.remove(this);
        Pipe p = pipe;
        if (p != null) {
            // A TLS socket's close waits for a write blocked on a full send buffer: not on the thread that found it
            // lost.
            Thread.ofVirtual().name("botlink-close").start(p::close);
        }
    }

    /**
     * Every live link's liveness, checked from one platform thread of its own: a link it cannot check is lost, and the
     * thread goes on with the others.
     */
    private static final class Watch {
        static final java.util.Set<BotLink> LINKS = ConcurrentHashMap.newKeySet();

        static {
            Thread.ofPlatform().name("botlink-watch").daemon().start(Watch::run);
        }

        private static void run() {
            while (true) {
                try {
                    Thread.sleep(200);
                } catch (InterruptedException e) {
                    return;
                }
                long now = System.nanoTime();
                for (BotLink l : List.copyOf(LINKS)) {
                    try {
                        l.watch(now);
                    } catch (Throwable t) {
                        try {
                            l.lose(t);
                        } catch (Throwable _) {
                            // A link that cannot even be lost is let go, and the watch goes on for the others.
                            LINKS.remove(l);
                        }
                    }
                }
            }
        }
    }

    /** Connects to {@code uri} and returns once WELCOME is in. */
    public static BotLink connect(URI uri, Options options) throws IOException {
        BotLink link = new BotLink(uri, options);
        ByteArrayOutputStream hello = new ByteArrayOutputStream();
        hello.writeBytes(Wire.preamble());
        Wire.Out h = new Wire.Out().str(options.client());
        if (link.zstdWindowLog > 0) {
            h.uv(Wire.ZSTD).u8(link.zstdWindowLog);
        } else {
            h.uv(0);
        }
        hello.writeBytes(h.control(Wire.HELLO));
        link.enqueue(hello.toByteArray());
        try {
            Welcome w = link.welcome.get(options.connectTimeout().toMillis(), TimeUnit.MILLISECONDS);
            link.openSlots = new Semaphore(Math.max(1, w.opensInFlight()));
            options.log()
                    .accept("bot link #" + link.number + " to " + uri + " up: world " + w.world() + ", "
                            + w.maxChannels() + " channels, hold " + w.holdS() + " s"
                            + ((w.capabilities() & Wire.ZSTD) != 0 ? ", zstd" : ", uncompressed"));
            return link;
        } catch (TimeoutException e) {
            link.close();
            throw new IOException("no WELCOME from " + uri + " in " + options.connectTimeout(), e);
        } catch (java.util.concurrent.ExecutionException e) {
            link.close();
            throw e.getCause() instanceof IOException io ? io : new IOException(e.getCause());
        } catch (InterruptedException e) {
            link.close();
            Thread.currentThread().interrupt();
            throw new IOException("interrupted", e);
        }
    }

    public URI uri() {
        return uri;
    }

    public Welcome welcome() {
        return welcome.join();
    }

    /** Whether the link still runs. */
    public boolean alive() {
        return !lost.isDone();
    }

    /** Completes with the cause once the link is lost or closed. */
    public CompletableFuture<Throwable> lost() {
        return lost;
    }

    /** Channels open, and opens waiting for their answer. */
    public int load() {
        synchronized (ids) {
            return ids.cardinality();
        }
    }

    /** The port of the server the link reached, -1 unknown. */
    public int remotePort() {
        return pipe.remotePort();
    }

    public int localPort() {
        return pipe.localPort();
    }

    /**
     * Opens a channel for {@code r}, waiting out THROTTLED answers up to the open timeout: each wait is the answer's
     * {@code retry_after_ms} (at least 50 ms) and up to as long again at random, so opens throttled together retry apart;
     * near the timeout, the random part takes at most half the time the hint leaves.
     *
     * @throws OpenRefused for any other answer than OK
     * @throws IOException when the link is lost first, or the open times out
     */
    public Channel open(OpenRequest r) throws IOException {
        long deadline = System.nanoTime() + options.openTimeout().toNanos();
        Semaphore slots = openSlots;
        if (slots == null) {
            throw new IOException("link not welcomed");
        }
        while (true) {
            checkAlive();
            try {
                if (!slots.tryAcquire(Math.max(1, deadline - System.nanoTime()), TimeUnit.NANOSECONDS)) {
                    throw new IOException(r.username() + ": no open slot on the link in " + options.openTimeout());
                }
            } catch (InterruptedException e) {
                Thread.currentThread().interrupt();
                throw new IOException("interrupted", e);
            }
            Answer a;
            try {
                a = openOnce(r, deadline);
            } finally {
                slots.release();
            }
            Status s = Status.of(a.status());
            if (s == Status.OK) {
                return a.channel();
            }
            if (s != Status.THROTTLED) {
                throw new OpenRefused(r.username(), s, a.code());
            }
            long hint = Math.max(50, a.retryAfterMs());
            long left = TimeUnit.NANOSECONDS.toMillis(deadline - System.nanoTime());
            if (hint > left) {
                throw new OpenRefused(r.username(), s, a.code());
            }
            // The random part takes at most half of what the hint leaves, so the retry keeps time for its answer.
            long jitter = Math.min(hint, (left - hint) / 2);
            try {
                Thread.sleep(hint + (jitter > 0 ? ThreadLocalRandom.current().nextLong(jitter) : 0));
            } catch (InterruptedException e) {
                Thread.currentThread().interrupt();
                throw new IOException("interrupted", e);
            }
        }
    }

    private Answer openOnce(OpenRequest r, long deadline) throws IOException {
        int id;
        synchronized (ids) {
            id = ids.nextClearBit(0);
            ids.set(id);
        }
        CompletableFuture<Answer> answer = new CompletableFuture<>();
        opening.put(id, answer);
        openingRequests.put(id, r);
        openSince.put(id, System.nanoTime());
        if (lost.isDone()) {
            answer.completeExceptionally(lost.join());
        }
        sendControl(new Wire.Out()
                .uv(id)
                .uv(r.version())
                .str(r.username())
                .str(r.token())
                .i64(r.uid())
                .bytes(r.limits())
                .control(Wire.OPEN));
        Answer a;
        try {
            a = answer.get(Math.max(1, deadline - System.nanoTime()), TimeUnit.NANOSECONDS);
        } catch (TimeoutException e) {
            if (answer.completeExceptionally(e)) {
                // The id stays taken until its late answer frees it (OPENED below).
                throw new IOException(r.username() + ": no OPENED in " + options.openTimeout(), e);
            }
            // The answer, or the link's loss, came in just as the wait ended.
            try {
                a = answer.join();
            } catch (java.util.concurrent.CompletionException ce) {
                throw ce.getCause() instanceof IOException io ? io : new IOException(ce.getCause());
            }
        } catch (java.util.concurrent.ExecutionException e) {
            throw e.getCause() instanceof IOException io ? io : new IOException(e.getCause());
        } catch (InterruptedException e) {
            Thread.currentThread().interrupt();
            throw new IOException("interrupted", e);
        } finally {
            opening.remove(id);
            openingRequests.remove(id);
            openSince.remove(id);
        }
        if (a.status() != Status.OK.ordinal()) {
            free(id);
        }
        return a;
    }

    private void checkAlive() throws IOException {
        if (lost.isDone()) {
            Throwable t = lost.join();
            throw t instanceof IOException io ? io : new IOException("bot link lost: " + t, t);
        }
    }

    private void free(int id) {
        synchronized (ids) {
            ids.clear(id);
        }
    }

    void closeChannel(Channel c) {
        if (c.isEnded() || !alive()) {
            return;
        }
        sendControl(new Wire.Out().uv(c.id()).control(Wire.CLOSE));
    }

    /** {@code c} has bytes to send: they go with the server's next batch, or after the linger. */
    void dirty(Channel c) {
        synchronized (out) {
            dirty.add(c);
            if (lingering == null) {
                lingering = TIMERS.schedule(this::flush, options.lingerMs(), TimeUnit.MILLISECONDS);
            }
        }
    }

    private void sendControl(byte[] frame) {
        synchronized (out) {
            ByteArrayOutputStream b = drainDirty(false);
            b.writeBytes(frame);
            enqueue(b.toByteArray());
        }
    }

    /** Sends every channel's held bytes now, ended by a BATCH. */
    void flush() {
        synchronized (out) {
            ByteArrayOutputStream b = drainDirty(true);
            if (b.size() > 0) {
                enqueue(b.toByteArray());
            }
        }
    }

    private ByteArrayOutputStream drainDirty(boolean batch) {
        ByteArrayOutputStream b = new ByteArrayOutputStream();
        if (lingering != null) {
            lingering.cancel(false);
            lingering = null;
        }
        boolean any = false;
        for (Channel c : dirty) {
            byte[] data = c.takePending();
            if (c.isEnded()) {
                // The server closed it, or the link went: what it still held is dropped, not sent on a dead id.
                continue;
            }
            int max = maxFrame();
            for (int at = 0; at < data.length; at += max) {
                b.writeBytes(Wire.frame(Wire.dataHead(c.id()), data, at, Math.min(max, data.length - at)));
                any = true;
            }
        }
        dirty.clear();
        if (any && batch) {
            b.writeBytes(new Wire.Out().uv(batchSeq++).control(Wire.BATCH));
        }
        return b;
    }

    private int maxFrame() {
        Welcome w = welcome.getNow(null);
        return w == null ? Wire.MAX_FRAME : Math.min(Wire.MAX_FRAME, w.maxFrame());
    }

    private void enqueue(byte[] bytes) {
        if (bytes.length > 0 && !lost.isDone()) {
            sends.add(bytes);
        }
    }

    private void writeLoop() {
        try {
            while (true) {
                byte[] next = sends.take();
                if (next == NOTHING) {
                    return;
                }
                pipe.send(next);
            }
        } catch (IOException e) {
            lose(e);
        } catch (InterruptedException e) {
            Thread.currentThread().interrupt();
        }
    }

    /** The watch's check of this link at {@code now}: lost when silent or broken (see {@link Liveness}). */
    private void watch(long now) {
        Liveness l = options.liveness();
        if (now - lastReceivedNanos > TimeUnit.MILLISECONDS.toNanos(SILENCE_MS)) {
            lose(new IOException("nothing from the server in " + SILENCE_MS / 1000 + " s"));
            return;
        }
        if (!welcome.isDone() || welcome.isCompletedExceptionally()) {
            return;
        }
        long sent = probeSentNanos;
        if (sent != 0 && now - sent > l.roundTrip().toNanos()) {
            lose(new IOException("no PONG in " + seconds(l.roundTrip().toNanos())));
            return;
        }
        if (!channels.isEmpty() && now - lastDataNanos > l.dataSilence().toNanos()) {
            lose(new IOException("no DATA on any of " + channels.size() + " channels in "
                    + seconds(l.dataSilence().toNanos())));
            return;
        }
        long silence = l.openedSilence().toNanos();
        // With channels open, DATA shows the link alive and the server's logins merely slow.
        if (channels.isEmpty() && now - lastOpenedNanos > silence) {
            for (long since : openSince.values()) {
                if (now - since > silence) {
                    lose(new IOException(
                            "no OPENED in " + seconds(silence) + ", " + openSince.size() + " opens waiting"));
                    return;
                }
            }
        }
        long every = Math.min(
                l.probe().toNanos(),
                TimeUnit.SECONDS.toNanos(Math.max(1, welcome.join().heartbeatS())));
        if (sent == 0 && now - lastProbeNanos >= every) {
            long nonce = probeNonce + 1;
            probeNonce = nonce;
            probeSentNanos = now;
            lastProbeNanos = now;
            sendControl(new Wire.Out().uv(nonce).control(Wire.PING));
        }
    }

    private static String seconds(long nanos) {
        return TimeUnit.NANOSECONDS.toSeconds(nanos) + " s";
    }

    private void received(byte[] b, int off, int n) {
        lastReceivedNanos = System.nanoTime();
        bytesReceived += n;
        try {
            ZstdIn z = zstd;
            if (z != null) {
                z.feed(b, off, n, this::decoded);
                return;
            }
            reader.feed(b, off, n, this::frame);
            z = zstd;
            if (z != null) {
                // WELCOME granted zstd: what came after it in these bytes is the stream's start.
                byte[] rest = reader.takeRest();
                z.feed(rest, 0, rest.length, this::decoded);
            }
        } catch (IOException | RuntimeException e) {
            if (!(e instanceof LinkError)) {
                sendControl(new Wire.Out()
                        .uv(3)
                        .str(e.getMessage() == null ? e.toString() : e.getMessage())
                        .control(Wire.ERROR));
            }
            lose(e);
        }
    }

    private void decoded(byte[] b, int off, int n) throws IOException {
        reader.feed(b, off, n, this::frame);
    }

    private void frame(Wire.Reader.Frame f) throws IOException {
        if (f.data()) {
            lastDataNanos = System.nanoTime();
            Channel c = channels.get(f.channel());
            if (c != null) {
                c.received(f.payload());
            }
            return;
        }
        Wire.In in = new Wire.In(f.payload());
        switch (f.type()) {
            case Wire.WELCOME -> {
                Welcome w = new Welcome(
                        in.uvInt(),
                        in.uvInt(),
                        in.uvInt(),
                        in.uvInt(),
                        in.uvInt(),
                        in.uvInt(),
                        in.uvInt(),
                        in.uvInt(),
                        in.bytes());
                if ((w.capabilities() & Wire.ZSTD) != 0) {
                    if (zstd != null) {
                        throw new Wire.ProtocolException("a second WELCOME");
                    }
                    if (zstdWindowLog == 0) {
                        throw new Wire.ProtocolException("zstd granted, not offered");
                    }
                    zstd = new ZstdIn(zstdWindowLog);
                    reader.pause();
                    if (lost.isDone()) {
                        closeZstd();
                    }
                }
                welcome.complete(w);
            }
            case Wire.OPENED -> {
                int id = in.uvInt();
                int status = in.u8();
                int code = in.u8();
                long retry = in.uv();
                long now = System.nanoTime();
                lastOpenedNanos = now;
                Channel c = null;
                if (status == Status.OK.ordinal()) {
                    OpenRequest r = openingRequests.get(id);
                    c = new Channel(this, id, r == null ? "?" : r.username(), code);
                    if (channels.isEmpty()) {
                        lastDataNanos = now;
                    }
                    channels.put(id, c);
                }
                CompletableFuture<Answer> a = opening.get(id);
                if (a == null || !a.complete(new Answer(status, code, retry, c))) {
                    if (c != null) {
                        // An OK for an open given up on: the character is let go as a lost connection, and the
                        // server's CLOSED frees the id.
                        closeChannel(c);
                    } else {
                        free(id);
                    }
                }
            }
            case Wire.CLOSED -> {
                int id = in.uvInt();
                int reason = in.u8();
                Channel c = channels.remove(id);
                if (c != null) {
                    Channel.End why = switch (reason) {
                        case Wire.CLOSED_ANSWER -> Channel.End.CLOSED;
                        case Wire.CLOSED_LINK_RULES -> Channel.End.LINK_RULES;
                        case Wire.CLOSED_TAKEN_OVER -> Channel.End.TAKEN_OVER;
                        default -> Channel.End.CLOSED_BY_SERVER;
                    };
                    if (why == Channel.End.TAKEN_OVER) {
                        options.log()
                                .accept("bot link: " + c.username() + " was taken over by another open of"
                                        + " the account; not reopening it");
                    }
                    c.end(why);
                }
                // After the end: no bytes of the old channel may go out on the id once it is reused.
                free(id);
            }
            case Wire.BATCH -> flush();
            case Wire.PING -> sendControl(new Wire.Out().uv(in.uv()).control(Wire.PONG));
            case Wire.PONG -> {
                if (in.uv() == probeNonce) {
                    probeSentNanos = 0;
                }
            }
            case Wire.HELLO -> {}
            case Wire.ERROR -> {
                int code = in.uvInt();
                String text = in.str();
                options.log().accept("bot link to " + uri + " ended by the server: error " + code + ": " + text);
                throw new LinkError(code, text);
            }
            default -> {
                // An unknown control frame is skipped: a newer server's addition.
            }
        }
    }

    private void lose(Throwable cause) {
        if (!lost.complete(cause)) {
            return;
        }
        int channelsOpen = channels.size();
        int opensWaiting = opening.size();
        stopPipeAndWatch();
        welcome.completeExceptionally(cause);
        sends.clear();
        sends.add(NOTHING);
        IOException io = cause instanceof IOException e ? e : new IOException("bot link lost: " + cause, cause);
        for (CompletableFuture<Answer> a : opening.values()) {
            a.completeExceptionally(io);
        }
        List<Channel> open = new ArrayList<>(channels.values());
        open.sort(java.util.Comparator.comparingInt(Channel::id));
        channels.clear();
        for (Channel c : open) {
            c.end(Channel.End.LINK_LOST);
        }
        synchronized (ids) {
            ids.clear();
        }
        if (!(cause instanceof ClosedByUs)) {
            long up = System.nanoTime() - startedNanos;
            options.log()
                    .accept("bot link #" + number + " to " + uri + " lost after " + TimeUnit.NANOSECONDS.toSeconds(up)
                            + " s (" + channelsOpen + " channels, " + opensWaiting + " opens waiting, "
                            + bytesReceived / 1024 + " KiB in): " + cause.getMessage());
        }
        closeZstd();
    }

    private void closeZstd() {
        ZstdIn z = zstd;
        if (z != null) {
            z.close();
        }
    }

    private static final class ClosedByUs extends IOException {
        ClosedByUs() {
            super("closed by this side");
        }
    }

    /** Ends the link. Its channels end as lost: their players are held on the server. */
    @Override
    public void close() {
        synchronized (out) {
            ByteArrayOutputStream b = drainDirty(true);
            enqueue(b.toByteArray());
        }
        sends.add(NOTHING);
        try {
            writer.join(1000);
        } catch (InterruptedException e) {
            Thread.currentThread().interrupt();
        }
        lose(new ClosedByUs());
    }
}
