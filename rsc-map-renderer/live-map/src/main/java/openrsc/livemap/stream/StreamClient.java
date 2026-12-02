package openrsc.livemap.stream;

import java.io.IOException;
import java.util.ArrayList;
import java.util.List;
import java.util.concurrent.ArrayBlockingQueue;
import java.util.concurrent.BlockingQueue;
import java.util.concurrent.atomic.AtomicBoolean;
import java.util.concurrent.atomic.AtomicLong;
import org.jspecify.annotations.Nullable;
import org.slf4j.Logger;
import org.slf4j.LoggerFactory;
import org.springframework.web.socket.BinaryMessage;
import org.springframework.web.socket.CloseStatus;
import org.springframework.web.socket.WebSocketMessage;
import org.springframework.web.socket.WebSocketSession;
import org.springframework.web.socket.adapter.NativeWebSocketSession;

/** One viewer's socket, with a sender thread of its own, so a slow viewer delays nobody else. */
public final class StreamClient {

    private static final Logger LOG = LoggerFactory.getLogger(StreamClient.class);

    private static final int QUEUE_CAP = 1024;

    /** The queue's cap in characters of text and bytes of binary frames. */
    private static final long QUEUE_CHARS_CAP = 16L << 20;

    /** Subscriptions a viewer may open in a burst, and how many more it earns each second. */
    private static final double SUBSCRIBE_BURST = 32;

    private static final double SUBSCRIBES_PER_SECOND = 4;

    /**
     * How long a close frame of a status other than 1000 may take to go out, in ms. Tomcat gives it 50 by default and
     * then drops the connection without one, which the viewer sees as 1006.
     *
     * @see <a href="https://github.com/apache/tomcat/blob/11.0.21/java/org/apache/tomcat/websocket/WsSession.java#L776-L786">WsSession.sendCloseMessage</a>
     */
    private static final long CLOSE_FRAME_MS = 5_000;

    private static final String CLOSE_FRAME_PROPERTY =
            "org.apache.tomcat.websocket.ABNORMAL_SESSION_CLOSE_SEND_TIMEOUT";

    /** The sender's cue to close the socket, queued behind any frame it is sending. */
    private static final Queued CLOSE = new Queued(null, 0);

    private final WebSocketSession session;
    private final boolean authed;
    private final String peer;
    private final BlockingQueue<Queued> queue = new ArrayBlockingQueue<>(QUEUE_CAP);
    private final Thread sender;
    private final AtomicBoolean closed = new AtomicBoolean();
    private final AtomicLong queuedChars = new AtomicLong();
    private volatile CloseStatus closeWith = CloseStatus.NORMAL;
    private volatile boolean liveFrames = true;

    @Nullable
    private List<WebSocketMessage<?>> held;

    private double subscribeTokens = SUBSCRIBE_BURST;
    private long tokensAtNanos = System.nanoTime();

    /** {@code peer} is the viewer's address: anonymous viewers at one address share their caps. */
    public StreamClient(WebSocketSession session, boolean authed, String peer) {
        this.session = session;
        this.authed = authed;
        this.peer = peer;
        giveCloseFramesTime(session);
        this.sender = new Thread(this::drain, "map-stream-" + session.getId());
        this.sender.setDaemon(true);
        this.sender.start();
    }

    public boolean authed() {
        return authed;
    }

    public String peer() {
        return peer;
    }

    /** Whether the viewer may open another subscription now; each one spends a token of a slowly refilled burst. */
    synchronized boolean takeSubscribeToken() {
        long now = System.nanoTime();
        subscribeTokens =
                Math.min(SUBSCRIBE_BURST, subscribeTokens + (now - tokensAtNanos) / 1e9 * SUBSCRIBES_PER_SECOND);
        tokensAtNanos = now;
        if (subscribeTokens < 1) {
            return false;
        }
        subscribeTokens--;
        return true;
    }

    /** Whether the viewer takes the live frames; off while it is sent something else, such as a replay. */
    public boolean liveFrames() {
        return liveFrames;
    }

    public void setLiveFrames(boolean v) {
        liveFrames = v;
    }

    public boolean isOpen() {
        return !closed.get() && session.isOpen();
    }

    /**
     * Queues a frame for this viewer's own sender thread and never waits: a viewer whose backlog passes the queue's
     * frame or size cap is dropped, its socket closed on another thread, so a slow viewer costs nobody else time. A
     * binary frame may be offered to many viewers: each sends it from a buffer of its own.
     */
    public boolean offer(WebSocketMessage<?> msg) {
        synchronized (this) {
            if (held == null) {
                return enqueue(msg);
            }
            if (held.size() >= QUEUE_CAP) {
                dropSlow();
                return false;
            }
            held.add(msg);
            return !closed.get();
        }
    }

    /** Keeps every frame offered from now on back until {@link #release}, for a seed built after its base was taken. */
    public synchronized void hold() {
        if (held == null) {
            held = new ArrayList<>();
        }
    }

    /** Queues {@code first}, then the frames held back since {@link #hold}, and lets frames through again. */
    public synchronized void release(List<? extends WebSocketMessage<?>> first) {
        List<WebSocketMessage<?>> later = held == null ? List.of() : held;
        held = null;
        for (WebSocketMessage<?> m : first) {
            enqueue(m);
        }
        for (WebSocketMessage<?> m : later) {
            enqueue(m);
        }
    }

    /** A frame queued and its size as it was offered, which its send does not change; no frame for {@link #CLOSE}. */
    private record Queued(@Nullable WebSocketMessage<?> msg, int size) {}

    private boolean enqueue(WebSocketMessage<?> msg) {
        if (closed.get()) {
            return false;
        }
        int chars = msg.getPayloadLength();
        if (queuedChars.addAndGet(chars) <= QUEUE_CHARS_CAP && queue.offer(new Queued(msg, chars))) {
            return true;
        }
        queuedChars.addAndGet(-chars);
        dropSlow();
        return false;
    }

    private void dropSlow() {
        LOG.info("stream client {}: outbound queue full — dropping slow viewer", session.getId());
        if (shut()) {
            Thread.ofVirtual()
                    .name("map-stream-close-" + session.getId())
                    .start(() -> closeSession(CloseStatus.NORMAL));
        }
    }

    public void close() {
        close(CloseStatus.NORMAL);
    }

    /**
     * Closes the socket with {@code status}, dropping what is queued; a socket closed already is left as it is. The
     * close frame goes out from the sender thread, after the frame it is sending, so the caller never waits on the
     * viewer and the frame is never cut short.
     */
    public void close(CloseStatus status) {
        if (!closed.compareAndSet(false, true)) {
            return;
        }
        closeWith = status;
        queue.clear();
        queuedChars.set(0);
        if (!queue.offer(CLOSE)) {
            sender.interrupt();
            closeSession(status);
        }
    }

    /**
     * Gives a close frame of {@code session} the time to go out that a frame of the stream has, for a close of a socket
     * that no stream client sends on.
     */
    public static void giveCloseFramesTime(WebSocketSession session) {
        try {
            if (session instanceof NativeWebSocketSession n
                    && n.getNativeSession() instanceof jakarta.websocket.Session s) {
                s.getUserProperties().put(CLOSE_FRAME_PROPERTY, CLOSE_FRAME_MS);
            }
        } catch (IllegalStateException closedAlready) {
            // Nothing to give time to.
        }
    }

    private boolean shut() {
        if (!closed.compareAndSet(false, true)) {
            return false;
        }
        queue.clear();
        queuedChars.set(0);
        sender.interrupt();
        return true;
    }

    private void closeSession(CloseStatus status) {
        try {
            session.close(status);
        } catch (IOException | RuntimeException ignored) {
            // Already closed / transport gone — nothing to release.
        }
    }

    /**
     * The frame with a buffer of this send's own: the container reads a binary frame's buffer as it sends it, and one
     * frame may be offered to every viewer.
     */
    private static WebSocketMessage<?> own(WebSocketMessage<?> msg) {
        return msg instanceof BinaryMessage b ? new BinaryMessage(b.getPayload().duplicate(), b.isLast()) : msg;
    }

    private void drain() {
        try {
            while (true) {
                Queued q = queue.take();
                WebSocketMessage<?> msg = q.msg();
                if (msg == null) {
                    break;
                }
                queuedChars.addAndGet(-q.size());
                if (!closed.get()) {
                    session.sendMessage(own(msg));
                }
            }
        } catch (InterruptedException e) {
            // Dropped as a slow viewer: the socket is closed on another thread.
            return;
        } catch (IOException | RuntimeException e) {
            // Connection died mid-send (tab closed, network drop); the container's close callback tears down the rest.
            closed.set(true);
        }
        closeSession(closeWith);
    }
}
