package fastrsc.backbone;

import fastrsc.server.CheckResult;
import java.util.function.Consumer;

/**
 * How work of the deployment's that runs off the game thread (the bus's writer and reader, the clan writer, the
 * heartbeat) meets a failure. The database out of reach is an outage, waited out: logged as it starts, once a minute
 * while it lasts and as it ends. Any other failure is the work's own, which trying again would only repeat: it is
 * never retried, but settled by the caller and logged once. Nothing fails silently.
 */
public final class Outage {

    private static final long REMIND_NANOS = 60_000_000_000L;

    private final String what;
    private volatile Consumer<String> log;
    private int failures;
    private long remindAt;

    /** @param what the work, as its log lines name it */
    public Outage(String what, Consumer<String> log) {
        this.what = what;
        this.log = log;
    }

    /** Where the lines go: the world's log once it has one. */
    public void log(Consumer<String> log) {
        this.log = log;
    }

    public void line(String text) {
        log.accept(what + ": " + text);
    }

    /**
     * Whether {@code e} is the database out of reach: the connection failing (SQL state class 08, or none), the server
     * shutting down or not yet taking connections (57P01 to 57P03), an idle session timed out (57P05), or out of
     * resources (class 53, connections included); not a dropped database (57P04).
     */
    public static boolean outOfReach(Throwable e) {
        return fastrsc.server.persist.Unreachable.is(e);
    }

    /**
     * {@code e} met: true when it is an outage to wait out, logged as it starts and once a minute after; false for any
     * other failure, which is the caller's to settle.
     */
    @CheckResult
    public synchronized boolean waitOut(RuntimeException e) {
        if (!outOfReach(e)) {
            return false;
        }
        long now = System.nanoTime();
        if (failures++ == 0) {
            line("the database is out of reach, waiting: " + e);
            remindAt = now + REMIND_NANOS;
        } else if (now - remindAt >= 0) {
            line("the database is still out of reach after " + failures + " tries: " + e);
            remindAt = now + REMIND_NANOS;
        }
        return true;
    }

    /** The work went through: an outage it waited out is logged as over. */
    public synchronized void reached() {
        if (failures > 0) {
            line("the database is reached again, after " + failures + " failed tries");
            failures = 0;
        }
    }
}
