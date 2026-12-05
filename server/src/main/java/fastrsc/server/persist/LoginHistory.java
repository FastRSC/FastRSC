package fastrsc.server.persist;

import java.util.ArrayList;
import java.util.List;
import java.util.concurrent.ArrayBlockingQueue;
import java.util.concurrent.BlockingQueue;
import java.util.concurrent.atomic.AtomicInteger;
import java.util.concurrent.atomic.AtomicLong;
import java.util.concurrent.locks.LockSupport;
import java.util.function.Consumer;
import java.util.function.Function;

/**
 * The world's login history for staff (docs/schema.md §2.2, Logs and records): a row a game session, opened at the join
 * and closed at the logout, and a row a refused login. Nothing the game reads or a player sees: the game thread only
 * enqueues an event holding what it already has (the login's and the final save's rows, the connection's facts), and
 * one thread of the writer's own drains them once a second, works out each row's figures off the game thread and hands
 * the batch to the store, as {@link GameLogWriter} does. A full queue drops the event and counts it; a batch the store
 * refuses is tried again until the store takes it or the writer closes.
 */
public final class LoginHistory implements AutoCloseable {

    /**
     * What the queue holds at most. A session's open and close each hold a character row until the drain (a few kB): at a
     * world's login rate a second's events, and in an outage of the database, when no login is answered, the closes of
     * the players online.
     */
    public static final int CAPACITY = 20_000;
    private static final int BATCH = 1_000;
    private static final long PERIOD_NS = 1_000_000_000L;
    private static final long CLOSE_WAIT_MS = 10_000;
    /** A header or name kept at most this long. */
    public static final int MAX_TEXT = 256;

    /** How a session ended, as {@code game_session_log.logout_reason} names it. */
    public enum End {
        /** The player's logout. */
        LOGOUT("logout"),
        /** Not moving past the idle limit (the movement time-out). */
        IDLE("idle"),
        /** No packet from the client for 30 s. */
        CLIENT_TIMEOUT("client_timeout"),
        /** The connection closed. */
        CONNECTION_LOST("connection_lost"),
        /** A staff kick, here or from another world or the account tools. */
        KICKED("kicked"),
        BANNED("banned"),
        /** Another world claimed the account's session. */
        SESSION_LOST("session_lost"),
        /** The server's handling of the player failed (a packet that throws, the view update, the join). */
        ERROR("error"),
        /** The world stopped, or it went down with the session open: its instance reaped or booted again. */
        SERVER_STOP("server_stop"),
        /** The world's restart countdown ran out. */
        SERVER_RESTART("server_restart"),
        /** A logout no path above asked for (a plugin's). */
        UNKNOWN("unknown");

        public final String db;

        End(String db) {
            this.db = db;
        }
    }

    /**
     * The connection a login came on: its address and port as the socket gives them, the transport, what a WebSocket's
     * handshake said (TLS, User-Agent, Origin, and an {@code X-Forwarded-For} recorded as sent, never trusted), and what
     * the client said of itself.
     *
     * @param family the protocol family the login was served as, null for a version of none
     * @param uid a custom client's uid (LoginPacketHandler.java:506), null for an authentic client
     * @param hash a custom client's map hash from its limitations, null where it sent none
     */
    public record Client(String ip, int port, boolean webSocket, Boolean tls, String userAgent, String origin, String forwardedFor,
            String family, int version, boolean android, Long uid, String hash) {}

    /** A session's key: its number in this boot of the world, and its login's wall ms. */
    public record Session(int seq, long loginMs) {}

    /** What the history keeps of a character at a session's end: from its row, or the player's position and levels alone. */
    public record Snapshot(int x, int y, Integer combat, int total, Long coins, Long wealth, Long playedMs) {}

    public sealed interface Event {}

    /** A session opened at the join; {@code row} is the character as the login loaded it. */
    public record Opened(Session session, long characterId, String username, Client client, boolean reconnect, int response,
            CharacterRow row) implements Event {}

    /**
     * A session closed at {@code logoutMs}; {@code row} is the final save's character, or null when none was made (a lost
     * session), when {@code x}, {@code y} and {@code maxLevel} stand for it.
     */
    public record Closed(Session session, long logoutMs, End end, String detail, CharacterRow row, int x, int y, int[] maxLevel)
            implements Event {}

    /** A login refused at {@code atMs}: the name as typed, the character the login read where it read one (else 0). */
    public record Refused(long atMs, String name, long characterId, Client client, boolean reconnect, int response) implements Event {}

    /** An event as the store writes it, its figures worked out. */
    public sealed interface Row {}

    public record OpenRow(Session session, long characterId, String username, Client client, boolean reconnect, int response,
            Snapshot at) implements Row {}

    public record CloseRow(Session session, long logoutMs, End end, String detail, Snapshot at) implements Row {}

    public record RefusedRow(long atMs, String name, long characterId, Client client, boolean reconnect, int response) implements Row {}

    /** Where the rows go: the store, which writes a batch in one transaction. */
    public interface Sink {
        void write(List<Row> rows) throws Exception;
    }

    /** A history that keeps nothing, for a store without its tables. */
    public static LoginHistory none() {
        return new LoginHistory(null, r -> null, line -> {});
    }

    private final Sink sink;
    private final Function<CharacterRow, Snapshot> snapshot;
    private final Consumer<String> log;
    private final BlockingQueue<Event> queue = new ArrayBlockingQueue<>(CAPACITY);
    private final Thread thread;
    private final AtomicLong pending = new AtomicLong();
    private final AtomicInteger flushing = new AtomicInteger();
    private final AtomicLong dropped = new AtomicLong();
    private volatile boolean closing;
    /** The game thread's: the next session's number. */
    private int sessions;

    /**
     * @param snapshot a character row's position, levels, coins, wealth and play time, worked out on the writer's thread
     */
    public LoginHistory(Sink sink, Function<CharacterRow, Snapshot> snapshot, Consumer<String> log) {
        this.sink = sink;
        this.snapshot = snapshot;
        this.log = log;
        this.thread = sink == null ? null : Thread.ofVirtual().name("login history").start(this::run);
    }

    /** Whether events are kept. */
    public boolean keeps() {
        return thread != null;
    }

    /** The next session's key, logged in at {@code loginMs}. Game thread. */
    public Session next(long loginMs) {
        return new Session(++sessions, loginMs);
    }

    /** The event for the store; dropped and counted in the log when the queue is full or the writer closed. Any thread. */
    public void add(Event e) {
        if (thread == null || closing) {
            return;
        }
        pending.incrementAndGet();
        if (!queue.offer(e)) {
            pending.decrementAndGet();
            long n = dropped.incrementAndGet();
            if (n == 1 || n % 1_000 == 0) {
                log.accept("login history: the queue is full, " + n + " events dropped");
            }
        }
    }

    private void run() {
        List<Event> taken = new ArrayList<>(BATCH);
        List<Row> batch = new ArrayList<>(BATCH);
        long backoff = 1_000;
        long next = System.nanoTime() + PERIOD_NS;
        while (true) {
            if (batch.isEmpty()) {
                long wait = next - System.nanoTime();
                if (wait > 0 && !closing && flushing.get() == 0) {
                    LockSupport.parkNanos(this, wait);
                    continue;
                }
                queue.drainTo(taken, BATCH);
                for (Event e : taken) {
                    try {
                        batch.add(row(e));
                    } catch (RuntimeException ex) {
                        pending.decrementAndGet();
                        log.accept("login history: an event could not be read, dropped: " + ex);
                    }
                }
                taken.clear();
                if (batch.isEmpty()) {
                    if (closing) {
                        return;
                    }
                    next = System.nanoTime() + PERIOD_NS;
                    LockSupport.parkNanos(this, PERIOD_NS);
                    continue;
                }
                if (queue.isEmpty()) {
                    next = System.nanoTime() + PERIOD_NS;
                }
            }
            try {
                sink.write(batch);
                pending.addAndGet(-batch.size());
                batch.clear();
                backoff = 1_000;
            } catch (Exception e) {
                if (closing) {
                    log.accept("login history: " + (batch.size() + queue.size()) + " events not written at close: " + e);
                    pending.addAndGet(-batch.size() - queue.size());
                    queue.clear();
                    batch.clear();
                    continue;
                }
                log.accept("login history: the store refused " + batch.size() + " events, trying again in " + backoff + " ms: " + e);
                try {
                    Thread.sleep(backoff);
                } catch (InterruptedException ignored) {
                    // Closing: one more try, then the events go.
                }
                backoff = Math.min(backoff * 2, 30_000);
            }
        }
    }

    /** {@code e} with its figures worked out, its character rows let go. */
    private Row row(Event e) {
        return switch (e) {
            case Opened o -> new OpenRow(o.session(), o.characterId(), o.username(), o.client(), o.reconnect(), o.response(),
                    o.row() == null ? null : snapshot.apply(o.row()));
            case Closed c -> new CloseRow(c.session(), c.logoutMs(), c.end(), c.detail(), c.row() != null ? snapshot.apply(c.row())
                    : new Snapshot(c.x(), c.y(), null, total(c.maxLevel()), null, null, null));
            case Refused r -> new RefusedRow(r.atMs(), r.name(), r.characterId(), r.client(), r.reconnect(), r.response());
        };
    }

    /** The sum of {@code maxLevel}, the total level. */
    public static int total(int[] maxLevel) {
        int t = 0;
        for (int m : maxLevel) {
            t += m;
        }
        return t;
    }

    /** {@code s} cut to {@link #MAX_TEXT} characters; null stays null. */
    public static String cut(String s) {
        return s == null || s.length() <= MAX_TEXT ? s : s.substring(0, MAX_TEXT);
    }

    /** Waits until every event added so far is written or dropped, the writer draining at once; for tests. */
    public void flush() {
        if (thread == null) {
            return;
        }
        flushing.incrementAndGet();
        try {
            while (pending.get() > 0 && thread.isAlive()) {
                LockSupport.unpark(thread);
                try {
                    Thread.sleep(5);
                } catch (InterruptedException e) {
                    Thread.currentThread().interrupt();
                    return;
                }
            }
        } finally {
            flushing.decrementAndGet();
        }
    }

    /** Writes what is queued, waiting up to ten seconds, then stops. */
    @Override
    public void close() {
        if (thread == null) {
            return;
        }
        closing = true;
        LockSupport.unpark(thread);
        try {
            if (!thread.join(java.time.Duration.ofMillis(CLOSE_WAIT_MS))) {
                thread.interrupt();
                thread.join(java.time.Duration.ofMillis(CLOSE_WAIT_MS));
            }
        } catch (InterruptedException e) {
            Thread.currentThread().interrupt();
        }
    }
}
