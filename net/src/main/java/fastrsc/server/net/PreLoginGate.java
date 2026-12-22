package fastrsc.server.net;

import java.util.concurrent.Future;
import java.util.concurrent.ScheduledThreadPoolExecutor;
import java.util.concurrent.TimeUnit;

/**
 * What a connection with no player has read, as its IO reads it, and the session id its timer sends; the world's ports
 * and the launcher's share it, so a client gets its session id at the same time from either.
 *
 * <p>Which frames the game thread is handed: upstream's channel read sends a short packet with no player nowhere
 * (RSCConnectionHandler.java:94-107), so one that changes nothing in the pre-login read ({@code PreLogin.read}) is
 * dropped here and never queued for the game thread. What every frame read changes, the session id no longer to be sent
 * (RSCConnectionHandler.java:67), the connection's first frame changes; a session request of a 196 to 204 client
 * (RSCConnectionHandler.java:76-93) changes something the first time only.
 *
 * <p>The session id: upstream starts a thread when the channel becomes active, at its accept, which sleeps
 * {@code session_id_sender_timer} ms of wall time, then makes the id the connection's and writes it: eight bytes once a
 * session request was read, four when nothing was read, else nothing (RSCConnectionHandler.java:37-46,
 * RSCSessionIdSender.java:26-44). Here a timer of the gate's from the accept does that, on no game thread, the id given
 * by its owner ({@link #id}); one given after the timer has run goes at once.
 *
 * <p>One a connection. {@link #passes} on its IO thread; the rest on any. Its methods hold the gate's lock, which the
 * owner may hold too, to keep what it hands on from {@link #passes} and {@link Decided} in one order.
 */
public final class PreLoginGate {

    /** {@code session_id_sender_timer}'s default (ServerConfiguration.java:437). */
    public static final int SESSION_ID_MS = 640;

    /** Every gate's timer, on one thread. */
    private static final ScheduledThreadPoolExecutor TIMERS = timers();

    private static ScheduledThreadPoolExecutor timers() {
        ScheduledThreadPoolExecutor e = new ScheduledThreadPoolExecutor(1,
                r -> Thread.ofPlatform().name("session ids").daemon().unstarted(r));
        e.setRemoveOnCancelPolicy(true);
        return e;
    }

    /** Where a gate's timer is set: {@code timer} run at {@code deadlineNanos} ({@link System#nanoTime}). */
    public interface Timers {
        Future<?> schedule(PreLoginGate gate, Runnable timer, long deadlineNanos);
    }

    private static final Timers WALL = (g, timer, deadline) -> TIMERS.schedule(timer, deadline - System.nanoTime(), TimeUnit.NANOSECONDS);

    private static volatile Timers timers = WALL;

    /** Sets the gates' timers with {@code t} from here, a test's that runs them when it chooses; null for the wall clock's. */
    public static void timers(Timers t) {
        timers = t == null ? WALL : t;
    }

    /** The timer has run and the id is the connection's ({@code att.sessionId}, RSCSessionIdSender.java:29). */
    public interface Decided {
        /** Under the gate's lock, once. */
        void decided(int id);
    }

    private boolean read;
    private boolean sessionRequest;

    /** The connection the session id goes to; null for a gate that sends none. */
    private final Connection connection;
    private final Decided decided;
    private Future<?> timer;
    private boolean due;
    private boolean given;
    private int id;
    /** Sent or cancelled: nothing more of the session id. */
    private boolean done;
    private int sessionId = -1;

    /** A gate that sends no session id: a lockstep world's, whose game thread sends it, or a bot channel's. */
    public PreLoginGate() {
        this(null, null);
        done = true;
    }

    private PreLoginGate(Connection connection, Decided decided) {
        this.connection = connection;
        this.decided = decided;
    }

    /**
     * A gate whose timer sends {@code connection} its session id {@code timerMs} after {@code acceptedNanos}
     * ({@link System#nanoTime}), once its owner has given the id.
     */
    public static PreLoginGate sendingSessionId(Connection connection, long acceptedNanos, int timerMs, Decided decided) {
        PreLoginGate g = new PreLoginGate(connection, decided);
        synchronized (g) {
            g.timer = timers.schedule(g, g::timerRan, acceptedNanos + TimeUnit.MILLISECONDS.toNanos(timerMs));
        }
        return g;
    }

    /** Whether the game thread is handed {@code f}. */
    public synchronized boolean passes(Frame f) {
        if (f.joined()) {
            return true;
        }
        if (!read) {
            read = true;
            sessionRequest = sessionRequest(f);
            return true;
        }
        if (f.opcode() == 19 && f.length() < 2 || f.length() > 10 || f.opcode() == 4) {
            return true;
        }
        if (!sessionRequest && sessionRequest(f)) {
            sessionRequest = true;
            return true;
        }
        return false;
    }

    private static boolean sessionRequest(Frame f) {
        return f.length() == 2 && f.opcode() == 32 && f.payload().length > 0 && f.payload()[0] >= 0 && f.payload()[0] <= 31;
    }

    /** The session id the timer sends: {@code Functions.random(0, Integer.MAX_VALUE - 1)}'s (RSCSessionIdSender.java:28). */
    public synchronized void id(int id) {
        if (given) {
            throw new IllegalStateException("a connection has one session id");
        }
        given = true;
        this.id = id;
        if (due) {
            send();
        }
    }

    private synchronized void timerRan() {
        due = true;
        if (given) {
            send();
        }
    }

    private void send() {
        if (done) {
            return;
        }
        done = true;
        sessionId = id;
        byte[] b = {(byte) (id >> 24), (byte) (id >> 16), (byte) (id >> 8), (byte) id};
        if (sessionRequest) {
            connection.write(new byte[] {0, 0, 0, 0, b[0], b[1], b[2], b[3]});
        } else if (!read) {
            connection.write(b);
        }
        decided.decided(id);
    }

    /** The connection is gone: no session id from here. */
    public synchronized void cancel() {
        done = true;
        if (timer != null) {
            timer.cancel(false);
        }
    }

    /** The connection's session id once the timer has made it so; -1 before, which no id is. */
    public synchronized int sessionId() {
        return sessionId;
    }

    /** Whether a frame with no player has been read: the session id then goes as eight bytes after a session request, else not at all. */
    public synchronized boolean read() {
        return read;
    }

    /** Whether the timer has yet to send the session id. */
    public synchronized boolean pending() {
        return !done;
    }
}
