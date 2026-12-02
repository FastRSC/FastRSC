package openrsc.bot.core.net;

import io.netty.buffer.ByteBuf;
import io.netty.buffer.Unpooled;
import java.io.DataInputStream;
import java.io.EOFException;
import java.io.IOException;
import java.io.OutputStream;
import java.net.Socket;
import java.util.concurrent.LinkedBlockingQueue;
import java.util.concurrent.ScheduledExecutorService;
import java.util.concurrent.ScheduledFuture;
import java.util.concurrent.TimeUnit;
import java.util.concurrent.atomic.AtomicBoolean;
import java.util.concurrent.locks.ReentrantLock;
import java.util.function.LongSupplier;
import openrsc.bot.core.runtime.Threads;
import openrsc.bot.core.world.Opcode;
import openrsc.bot.core.world.PacketDispatcher;
import org.jetbrains.annotations.Nullable;
import org.slf4j.Logger;
import org.slf4j.LoggerFactory;

public final class Connection implements AutoCloseable {

    private static final Logger LOG = LoggerFactory.getLogger(Connection.class);

    private static final int HEARTBEAT_INTERVAL_S = 5;

    /**
     * Wall-clock idle after which a game-clock connection still beats, checked every 5 s: under the 30 s a
     * server on the wall clock allows a silent client.
     *
     * @see <a href="https://gitlab.com/openrsc/openrsc/-/blob/273e630b6/server/src/com/openrsc/server/GameStateUpdater.java#L116">GameStateUpdater.updateTimeouts</a>
     */
    private static final int WALL_BACKSTOP_S = 20;

    private static final int MAX_INBOUND_QUEUE = 8192;

    private final String name;
    private final Endpoint endpoint;
    private final DataInputStream in;
    private final OutputStream out;
    private volatile long bytesWritten;

    private final ReentrantLock writeLock = new ReentrantLock();
    private final LinkedBlockingQueue<InboundEvent> inbound = new LinkedBlockingQueue<>(MAX_INBOUND_QUEUE);
    private final AtomicBoolean closed = new AtomicBoolean();
    private final TickArrival tickArrival = new TickArrival();

    private volatile long lastSentNanos;
    private volatile @Nullable LongSupplier gameClock;
    private long idleSinceGameMs;
    private long bytesAtLastCheck;
    private volatile Thread readerThread;
    private volatile ScheduledFuture<?> heartbeatTask;

    public Connection(String name, Socket socket) throws IOException {
        this(name, Endpoint.of(socket));
    }

    public Connection(String name, Endpoint endpoint) throws IOException {
        this.name = name;
        this.endpoint = endpoint;
        this.in = new DataInputStream(endpoint.in());
        this.out = endpoint.out();
        this.lastSentNanos = System.nanoTime();
    }

    public boolean isClosed() {
        return closed.get();
    }

    public LinkedBlockingQueue<InboundEvent> inbound() {
        return inbound;
    }

    public int localPort() {
        return endpoint.localPort();
    }

    public TickArrival.Summary tickArrival() {
        return tickArrival.last();
    }

    public void setReadTimeout(int millis) throws IOException {
        endpoint.readTimeout(millis);
    }

    public int readRawByte() throws IOException {
        return in.readUnsignedByte();
    }

    public byte[] readRawBytes(int n) throws IOException {
        byte[] buf = new byte[n];
        in.readFully(buf);
        return buf;
    }

    public long bytesWritten() {
        return bytesWritten;
    }

    public int serverPort() {
        return endpoint.serverPort();
    }

    private static final java.util.concurrent.atomic.AtomicLong SESSION_IDS =
            new java.util.concurrent.atomic.AtomicLong();

    private final long sessionId = SESSION_IDS.incrementAndGet();

    public long sessionId() {
        return sessionId;
    }

    @SuppressWarnings("NonAtomicVolatileUpdate")
    public void send(ByteBuf framed) throws IOException {
        byte[] tmp = new byte[framed.readableBytes()];
        framed.readBytes(tmp);
        if (LOG.isDebugEnabled()) {
            logOutbound(tmp);
        }
        writeLock.lock();
        try {
            out.write(tmp);
            out.flush();
            bytesWritten += tmp.length;
            lastSentNanos = System.nanoTime();
        } finally {
            writeLock.unlock();
        }
    }

    private void logOutbound(byte[] tmp) {
        if (tmp.length < 3) {
            LOG.debug("[{}] OUT raw {}B: {}", name, tmp.length, hex(tmp, 0, tmp.length));
            return;
        }
        int opcode = tmp[2] & 0xFF;
        LOG.debug("[{}] OUT opcode={} len={} payload=[{}]", name, opcode, tmp.length - 3, hex(tmp, 3, tmp.length));
    }

    private static String hex(byte[] b, int from, int to) {
        StringBuilder sb = new StringBuilder((to - from) * 3);
        for (int i = from; i < to; i++) {
            if (sb.length() > 0) {
                sb.append(' ');
            }
            sb.append(Character.forDigit((b[i] >> 4) & 0xF, 16));
            sb.append(Character.forDigit(b[i] & 0xF, 16));
        }
        return sb.toString();
    }

    public void startPacketReader() {
        if (readerThread != null) {
            throw new IllegalStateException("packet reader already started");
        }
        Thread t = Threads.named("conn-reader-" + name).start(this::readerLoop);
        this.readerThread = t;
    }

    public void startHeartbeat(ScheduledExecutorService scheduler) {
        if (heartbeatTask != null) {
            throw new IllegalStateException("heartbeat already started");
        }
        this.heartbeatTask = scheduler.scheduleAtFixedRate(
                this::heartbeatTick, HEARTBEAT_INTERVAL_S, HEARTBEAT_INTERVAL_S, TimeUnit.SECONDS);
    }

    /**
     * Times the heartbeat on {@code gameMs}, a clock in ms that the caller's ticks advance: from then on
     * {@link #heartbeatIfIdle} beats after 5 s of it without a send, and the wall-clock task only after
     * 20 to 25 s of wall time without one.
     *
     * @throws IllegalStateException when a game clock is already set
     */
    public void heartbeatOn(LongSupplier gameMs) {
        if (gameClock != null) {
            throw new IllegalStateException("game clock already set");
        }
        idleSinceGameMs = gameMs.getAsLong();
        bytesAtLastCheck = bytesWritten;
        gameClock = gameMs;
    }

    /**
     * Sends a heartbeat when nothing was sent for 5 s of the {@link #heartbeatOn} clock, counted from the
     * call that last saw a send; without a game clock does nothing. Called by one thread, once per tick.
     */
    public void heartbeatIfIdle() {
        LongSupplier game = gameClock;
        if (game == null) {
            return;
        }
        long now = game.getAsLong();
        if (bytesWritten != bytesAtLastCheck) {
            bytesAtLastCheck = bytesWritten;
            idleSinceGameMs = now;
        } else if (now - idleSinceGameMs >= TimeUnit.SECONDS.toMillis(HEARTBEAT_INTERVAL_S)) {
            beat();
            bytesAtLastCheck = bytesWritten;
            idleSinceGameMs = now;
        }
    }

    private void heartbeatTick() {
        long idle = gameClock == null ? HEARTBEAT_INTERVAL_S : WALL_BACKSTOP_S;
        if (System.nanoTime() - lastSentNanos < TimeUnit.SECONDS.toNanos(idle)) {
            return;
        }
        beat();
    }

    private void beat() {
        try {
            if (closed.get()) {
                return;
            }
            ByteBuf p = Unpooled.buffer(3);
            p.writeShort(1);
            p.writeByte(Opcode.OPCODE_HEARTBEAT.wire());
            send(p);
        } catch (IOException e) {
            LOG.debug("[{}] heartbeat send failed: {}", name, e.toString());
            close("heartbeat failed", e);
        } catch (RuntimeException e) {
            LOG.warn("[{}] heartbeat tick threw", name, e);
        }
    }

    private void readerLoop() {
        try {
            while (!closed.get()) {
                int length = in.readUnsignedShort() - 2;
                if (length <= 0 || length > 100_000) {
                    throw new IOException("invalid packet length " + (length + 2));
                }
                byte[] body = new byte[length];
                in.readFully(body);
                int opcode = body[0] & 0xFF;
                if (PacketDispatcher.beginsTickBundle(opcode)) {
                    TickArrival.Summary s = tickArrival.note(System.nanoTime());
                    if (s != null) {
                        LOG.info(
                                "[{}] tick arrival: p50={}ms p95={}ms max={}ms late={}/{} (>1.5x p50)"
                                        + " totalLate={}/{} localPort={}",
                                name,
                                s.p50Ms(),
                                s.p95Ms(),
                                s.maxMs(),
                                s.late(),
                                s.gaps(),
                                s.totalLate(),
                                s.totalGaps(),
                                endpoint.localPort());
                    }
                }
                ByteBuf payload = Unpooled.wrappedBuffer(body, 1, body.length - 1);
                if (!inbound.offer(new InboundEvent.Packet(opcode, payload))) {
                    throw new IOException("inbound queue overflow; consumer stalled");
                }
            }
        } catch (EOFException eof) {
            close("eof", null);
        } catch (IOException ioe) {
            close("io: " + ioe.getMessage(), ioe);
        } catch (Throwable t) {
            LOG.warn("[{}] reader threw", name, t);
            close("reader exception", t);
        } finally {
            close("reader exited", null);
        }
    }

    @Override
    public void close() {
        close("local close", null);
    }

    public void close(String reason, Throwable cause) {
        if (!closed.compareAndSet(false, true)) {
            return;
        }
        if (heartbeatTask != null) {
            heartbeatTask.cancel(false);
        }
        // Closing an endpoint that is already broken is exactly the case close() exists to handle, and the
        // Disconnected sentinel below tells the consumer everything it needs.
        endpoint.close();
        InboundEvent disconnect = new InboundEvent.Disconnected(reason, cause);
        while (!inbound.offer(disconnect)) {
            if (inbound.poll() == null) {
                break;
            }
        }
    }
}
