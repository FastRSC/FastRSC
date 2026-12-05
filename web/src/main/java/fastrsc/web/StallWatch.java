package fastrsc.web;

import java.time.Duration;
import java.util.function.Consumer;

/**
 * Logs each time the website's process did not run for {@code stall} or more: a platform thread of its own sleeps
 * {@link #PERIOD_MS} at a time and logs when it woke that much late, one line:
 *
 * <pre>website stalled: 5120 ms, gc 40 ms</pre>
 *
 * <p>A stall with about as much {@code gc} is the collector's. One without is the process held off the CPU (its cgroup's
 * quota, the box's load, its memory paged out) or a safepoint that was not a collection.
 */
final class StallWatch implements AutoCloseable {

    static final long PERIOD_MS = 50;

    /** Sleeps {@code ms}, as {@link Thread#sleep(long)}. */
    @FunctionalInterface
    interface Sleeper {
        void sleep(long ms) throws InterruptedException;
    }

    private final Thread thread;
    private volatile boolean closed;

    StallWatch(Duration stall, Consumer<String> log) {
        this(stall, Thread::sleep, log);
    }

    StallWatch(Duration stall, Sleeper sleeper, Consumer<String> log) {
        long stallNanos = stall.toNanos();
        thread = Thread.ofPlatform().name("website stall watch").daemon().start(() -> {
            while (!closed) {
                long gc0 = SlowRequests.gcMillis();
                long t0 = System.nanoTime();
                try {
                    sleeper.sleep(PERIOD_MS);
                } catch (InterruptedException e) {
                    return;
                }
                long late = System.nanoTime() - t0 - PERIOD_MS * 1_000_000;
                if (late >= stallNanos && !closed) {
                    log.accept("website stalled: " + late / 1_000_000 + " ms, gc " + (SlowRequests.gcMillis() - gc0)
                            + " ms");
                }
            }
        });
    }

    @Override
    public void close() {
        closed = true;
        thread.interrupt();
    }
}
