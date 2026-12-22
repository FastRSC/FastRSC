package fastrsc.server.persist;

import java.util.ArrayList;
import java.util.List;
import java.util.concurrent.ArrayBlockingQueue;
import java.util.concurrent.BlockingQueue;
import java.util.concurrent.atomic.AtomicInteger;
import java.util.concurrent.atomic.AtomicLong;
import java.util.concurrent.locks.LockSupport;
import java.util.function.Consumer;

/**
 * Upstream's game logger (MySqlGameLogger.java), which a full queue makes throw into the game (U23): here a queue bounded
 * in rows and in bytes whose {@link #add} never throws or waits, drained once a second by one thread in batches into the
 * store. A row added while the queue is full is dropped and counted, and the next batch written after drops carries one
 * generic row saying how many rows and bytes were dropped; a batch the store refuses is tried again until the store takes
 * it or the writer closes.
 */
public final class GameLogWriter implements AutoCloseable {

    /** Upstream's queue holds 10,000 (MySqlGameLogger.java:37); this one a few seconds of a full world's chat. */
    public static final int CAPACITY = 100_000;
    /** What the queued rows may hold, by {@link #bytes}: a flood of the longest lines stops here, not at the row count. */
    public static final long MAX_BYTES = 64L << 20;
    private static final int BATCH = 1_000;
    /**
     * Upstream's logger runs every 50 ms (MySqlGameLogger.java:59); this one drains a second's rows at a time, a
     * transaction a second a world (docs/schema.md §3.5). A backlog past one batch is written without waiting.
     */
    private static final long PERIOD_NS = 1_000_000_000L;
    private static final long CLOSE_WAIT_MS = 10_000;

    /** Where the rows go: the store, which writes a batch in one transaction. */
    public interface Sink {
        void write(List<GameLogRow> rows) throws Exception;
    }

    /** A writer that keeps nothing, for a store without the log tables. */
    public static GameLogWriter none() {
        return new GameLogWriter(null, java.util.Set.of(), line -> {});
    }

    private final Sink sink;
    /** The clock its seconds are counted on, {@link System#nanoTime}'s but in a test. */
    private final java.util.function.LongSupplier nanos;
    /** The tables {@code game_logs} keeps; a row of any other is dropped as it is added. */
    private final java.util.Set<GameLogRow.Table> kept;
    private final Consumer<String> log;
    private final BlockingQueue<GameLogRow> queue = new ArrayBlockingQueue<>(CAPACITY);
    private final Thread thread;
    /** Rows added and not yet written or dropped. */
    private final AtomicLong pending = new AtomicLong();
    /** Callers of {@link #flush} waiting: while any is, the writer drains without waiting for the second. */
    private final AtomicInteger flushing = new AtomicInteger();
    private volatile boolean closing;
    private long dropped;
    /** The queued rows' {@link #bytes}. */
    private final AtomicLong queuedBytes = new AtomicLong();
    /** Rows and bytes dropped since the last marker row was written. */
    private long droppedRows;
    private long droppedBytes;
    /**
     * What sees every row as it is added, whatever {@code game_logs} keeps: the world feed's chat
     * ({@code FeedRecorder#logged}); null for nothing. Set before the world's first tick.
     */
    public Consumer<GameLogRow> tap;

    public GameLogWriter(Sink sink, java.util.Set<GameLogRow.Table> kept, Consumer<String> log) {
        this(sink, kept, log, System::nanoTime);
    }

    /** A writer whose seconds are counted on {@code nanos}: a test's clock, which it moves on. */
    public GameLogWriter(Sink sink, java.util.Set<GameLogRow.Table> kept, Consumer<String> log, java.util.function.LongSupplier nanos) {
        this.sink = sink;
        this.nanos = nanos;
        this.kept = java.util.Set.copyOf(kept);
        this.log = log;
        this.thread = sink == null || kept.isEmpty() ? null : Thread.ofVirtual().name("game logs").start(this::run);
    }

    /**
     * The row for the store; dropped when its table is not kept, and dropped and counted in the log when the queue is
     * full or the writer closed.
     */
    public void add(GameLogRow row) {
        if (tap != null) {
            tap.accept(row);
        }
        if (thread == null || closing || !kept.contains(row.table())) {
            return;
        }
        long size = bytes(row);
        pending.incrementAndGet();
        if (queuedBytes.addAndGet(size) > MAX_BYTES || !queue.offer(row)) {
            queuedBytes.addAndGet(-size);
            pending.decrementAndGet();
            long n;
            synchronized (this) {
                n = ++dropped;
                droppedRows++;
                droppedBytes += size;
            }
            if (n == 1 || n % 10_000 == 0) {
                log.accept("game logs: the queue is full, " + n + " rows dropped");
            }
        }
    }

    private void run() {
        List<GameLogRow> batch = new ArrayList<>(BATCH);
        long backoff = 1_000;
        long next = nanos.getAsLong() + PERIOD_NS;
        while (true) {
            if (batch.isEmpty()) {
                long wait = next - nanos.getAsLong();
                if (wait > 0 && !closing && flushing.get() == 0) {
                    LockSupport.parkNanos(this, wait);
                    continue;
                }
                queue.drainTo(batch, BATCH);
                long taken = 0;
                for (GameLogRow r : batch) {
                    taken += bytes(r);
                }
                queuedBytes.addAndGet(-taken);
                marker(batch);
                if (batch.isEmpty()) {
                    if (closing) {
                        return;
                    }
                    next = nanos.getAsLong() + PERIOD_NS;
                    // A flush still waiting wakes this every few milliseconds.
                    LockSupport.parkNanos(this, PERIOD_NS);
                    continue;
                }
                if (queue.isEmpty()) {
                    next = nanos.getAsLong() + PERIOD_NS;
                }
            }
            try {
                sink.write(batch);
                pending.addAndGet(-batch.size());
                batch.clear();
                backoff = 1_000;
            } catch (Exception e) {
                if (closing) {
                    log.accept("game logs: " + (batch.size() + queue.size()) + " rows not written at close: " + e);
                    queue.drainTo(batch);
                    pending.addAndGet(-batch.size());
                    batch.clear();
                    continue;
                }
                log.accept("game logs: the store refused " + batch.size() + " rows, trying again in " + backoff + " ms: " + e);
                try {
                    Thread.sleep(backoff);
                } catch (InterruptedException ignored) {
                    // Closing: one more try, then the rows go.
                }
                backoff = Math.min(backoff * 2, 30_000);
            }
        }
    }

    /** A row's size as the queue counts it: its strings' characters at two bytes, and 16 for any other value or field. */
    static long bytes(GameLogRow row) {
        long n = 48;
        for (Object v : row.values()) {
            n += v instanceof String s ? 2L * s.length() : 16;
        }
        return n;
    }

    /** After drops, a generic row in {@code batch} saying how many rows and bytes, when the generic table is kept. */
    private void marker(List<GameLogRow> batch) {
        long rows;
        long bytes;
        synchronized (this) {
            rows = droppedRows;
            bytes = droppedBytes;
            if (rows == 0 || !kept.contains(GameLogRow.Table.GENERIC_LOGS)) {
                return;
            }
            droppedRows = 0;
            droppedBytes = 0;
        }
        pending.incrementAndGet();
        batch.add(GameLogRow.of(GameLogRow.Table.GENERIC_LOGS, System.currentTimeMillis() / 1000, 0, 0,
                "game logs: the queue was full, " + rows + " rows of " + bytes + " bytes dropped"));
    }

    /** Waits until every row added so far is written or dropped, the writer draining at once; for tests and the final save. */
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
