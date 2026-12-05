package fastrsc.web;

import fastrsc.backbone.Database;
import fastrsc.backbone.admin.Operator;
import java.util.Map;
import java.util.concurrent.ConcurrentHashMap;
import java.util.concurrent.ScheduledExecutorService;
import java.util.concurrent.TimeUnit;
import java.util.concurrent.atomic.AtomicBoolean;
import java.util.concurrent.atomic.AtomicInteger;
import java.util.concurrent.atomic.AtomicLong;
import java.util.function.Consumer;
import java.util.function.Function;
import java.util.function.LongSupplier;
import org.jspecify.annotations.Nullable;

/**
 * The admin module as the website reaches it: the deployment the operator's tools open ({@link Operator}), opened once
 * the database answers and asked again every {@link #RETRY_NANOS} until it does, so the website serves its map with the
 * database down from its start on. Once a call finds the database out of reach, calls fail at once for {@link
 * #RETRY_NANOS}, and then one call at a time tries it again until one gets through, so an outage costs a viewer no
 * wait on the pool's timeout but the first. A call that times out waiting for one of the pool's connections, every one
 * in use, fails alone and at once ({@link Busy}), and is logged, at most a line a {@link #BUSY_LINE_NANOS}:
 *
 * <pre>database pool busy: 4 of 4 in use, 3 waiting; GET /api/site gave up after 2000 ms; longest call 8412 ms,
 * GET /api/hiscores/{realm} on http-nio-…-exec-3; 5 more since the last line</pre>
 *
 * <p>Its longest call is the oldest other call in progress, a request's by its route ({@link SlowRequests#route}),
 * another's by its thread alone. Thread-safe.
 */
final class Backend implements AutoCloseable {

    /** How long calls fail at once after one found the database out of reach, and between tries to open it. */
    static final long RETRY_NANOS = TimeUnit.SECONDS.toNanos(5);

    /** Opens the deployment; throws as {@link Operator#open} does. */
    @FunctionalInterface
    interface Opener {
        Operator open() throws Exception;
    }

    /** The most often a busy pool is logged. */
    static final long BUSY_LINE_NANOS = TimeUnit.SECONDS.toNanos(1);

    /** The database cannot be reached now: not yet, or not since a call found it out of reach. */
    static class Unavailable extends RuntimeException {
        Unavailable(String message, @Nullable Throwable cause) {
            super(message, cause, false, false);
        }
    }

    /** The database answers, and the call timed out waiting for one of the pool's connections, all in use. */
    static final class Busy extends Unavailable {
        Busy(Throwable cause) {
            super("the database's connections are all in use", cause);
        }
    }

    /** A call in progress: its request's route, or its thread's name, and when it began. */
    private record Call(String by, long sinceNanos) {}

    private final Opener opener;
    private final Consumer<Operator> opened;
    private final Consumer<String> log;
    private final Consumer<String> busyLog;
    private final LongSupplier nanos;
    private final Map<Thread, Call> calls = new ConcurrentHashMap<>();
    private final AtomicLong nextBusyLine;
    private final AtomicInteger busyUnlogged = new AtomicInteger();
    private volatile @Nullable Operator operator;
    private volatile boolean down;
    private volatile long retryAt;
    private volatile long trippedAt;
    private final AtomicBoolean trying = new AtomicBoolean();
    private volatile boolean closed;

    /**
     * @param opened told the deployment once it opens, on the thread that opened it
     * @param busyLog told each line of a busy pool
     */
    Backend(Opener opener, Consumer<Operator> opened, Consumer<String> log, Consumer<String> busyLog, LongSupplier nanos) {
        this.opener = opener;
        this.opened = opened;
        this.log = log;
        this.busyLog = busyLog;
        this.nanos = nanos;
        this.nextBusyLine = new AtomicLong(nanos.getAsLong());
    }

    /** The database answered, and refused the deployment: a wrong password, a schema newer than this jar. */
    static final class Refused extends Exception {
        Refused(Exception cause) {
            super(cause.getMessage(), cause);
        }
    }

    /**
     * Opens the deployment now; when the database cannot be reached, or cannot serve yet, again every {@link
     * #RETRY_NANOS} on {@code timer} until it opens.
     *
     * @throws Refused when the first try's database refused the deployment
     */
    void start(ScheduledExecutorService timer) throws Refused {
        try {
            open();
        } catch (Exception e) {
            if (!passing(e)) {
                throw new Refused(e);
            }
            log.accept("the database is out of reach (" + e.getMessage() + "): the map is served without it, and the"
                    + " database asked again every " + TimeUnit.NANOSECONDS.toSeconds(RETRY_NANOS) + " s");
            timer.schedule(() -> retry(timer), RETRY_NANOS, TimeUnit.NANOSECONDS);
        }
    }

    private void retry(ScheduledExecutorService timer) {
        if (closed) {
            return;
        }
        try {
            open();
            log.accept("the database answers: accounts and logins are served");
        } catch (Exception e) {
            if (!passing(e)) {
                log.accept("the deployment could not be opened, and is tried again: " + e);
            }
            timer.schedule(() -> retry(timer), RETRY_NANOS, TimeUnit.NANOSECONDS);
        }
    }

    /**
     * Whether {@code e} is the database out of reach or not serving yet: its connection lost, or a server starting,
     * shutting down or out of connections (SQL state classes 57P and 53).
     */
    static boolean passing(Throwable e) {
        if (Database.connectionLost(e)) {
            return true;
        }
        for (Throwable t = e; t != null; t = t.getCause()) {
            if (t instanceof java.sql.SQLException s && s.getSQLState() != null
                    && (s.getSQLState().startsWith("57P") || s.getSQLState().startsWith("53"))) {
                return true;
            }
        }
        return false;
    }

    private synchronized void open() throws Exception {
        if (operator != null || closed) {
            return;
        }
        Operator op = opener.open();
        operator = op;
        opened.accept(op);
    }

    /**
     * Whether a call would be made now: the deployment is open, and no call found the database out of reach in the last
     * {@link #RETRY_NANOS}.
     */
    boolean available() {
        return operator != null && (!down || nanos.getAsLong() - retryAt >= 0);
    }

    /**
     * {@code work} on the deployment. Throws {@link Unavailable} without running it while the deployment is not open or
     * calls are failing at once, and in place of the failure of a call that finds the database out of reach; throws
     * {@link Busy} in place of a call's timeout on the pool, which leaves the calls after it to run.
     */
    <T> T call(Function<Operator, T> work) {
        Operator op = operator;
        if (op == null) {
            throw new Unavailable("the database has not answered since the website started", null);
        }
        boolean probe = false;
        long started = nanos.getAsLong();
        if (down) {
            if (nanos.getAsLong() - retryAt < 0 || !trying.compareAndSet(false, true)) {
                throw new Unavailable("the database was out of reach moments ago", null);
            }
            probe = true;
        }
        long called = System.nanoTime();
        Thread me = Thread.currentThread();
        String route = SlowRequests.route();
        Call outer = calls.put(me, new Call(route == null ? me.getName() : route, called));
        try {
            T t = work.apply(op);
            // A call begun before the last failure says nothing of the database since.
            if (probe || started - trippedAt > 0) {
                down = false;
            }
            return t;
        } catch (Database.DatabaseException e) {
            Database.PoolTimeout timeout = poolTimeout(e);
            if (timeout != null) {
                busy(timeout, me);
                throw new Busy(e);
            }
            if (passing(e)) {
                long now = nanos.getAsLong();
                trippedAt = now;
                retryAt = now + RETRY_NANOS;
                down = true;
                throw new Unavailable("the database is out of reach", e);
            }
            throw e;
        } finally {
            SlowRequests.database(System.nanoTime() - called);
            if (outer == null) {
                calls.remove(me);
            } else {
                calls.put(me, outer);
            }
            if (probe) {
                trying.set(false);
            }
        }
    }

    private static Database.@Nullable PoolTimeout poolTimeout(Throwable e) {
        for (Throwable t = e; t != null; t = t.getCause()) {
            if (t instanceof Database.PoolTimeout p) {
                return p;
            }
        }
        return null;
    }

    /** Logs the pool's timeout of {@code me}'s call, unless a line went less than {@link #BUSY_LINE_NANOS} ago. */
    private void busy(Database.PoolTimeout timeout, Thread me) {
        long now = nanos.getAsLong();
        long next = nextBusyLine.get();
        if (now - next < 0 || !nextBusyLine.compareAndSet(next, now + BUSY_LINE_NANOS)) {
            busyUnlogged.incrementAndGet();
            return;
        }
        StringBuilder s = new StringBuilder("database pool busy: ").append(timeout.inUse()).append(" of ")
                .append(timeout.size()).append(" in use, ").append(timeout.waiting()).append(" waiting; ")
                .append(calls.get(me).by()).append(" gave up after ").append(timeout.waited().toMillis()).append(" ms");
        Map.Entry<Thread, Call> longest = null;
        for (Map.Entry<Thread, Call> c : calls.entrySet()) {
            if (c.getKey() != me && (longest == null || c.getValue().sinceNanos() - longest.getValue().sinceNanos() < 0)) {
                longest = c;
            }
        }
        if (longest != null) {
            s.append("; longest call ").append(TimeUnit.NANOSECONDS.toMillis(System.nanoTime() - longest.getValue().sinceNanos()))
                    .append(" ms, ").append(longest.getValue().by());
            if (!longest.getValue().by().equals(longest.getKey().getName())) {
                s.append(" on ").append(longest.getKey().getName());
            }
        }
        int more = busyUnlogged.getAndSet(0);
        if (more > 0) {
            s.append("; ").append(more).append(" more since the last line");
        }
        busyLog.accept(s.toString());
    }

    @Override
    public synchronized void close() {
        closed = true;
        Operator op = operator;
        operator = null;
        if (op != null) {
            op.close();
        }
    }
}
