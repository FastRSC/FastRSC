package fastrsc.server.tick;

import java.util.concurrent.Executors;
import java.util.concurrent.ScheduledExecutorService;
import java.util.concurrent.TimeUnit;
import java.util.function.Consumer;
import java.util.function.LongSupplier;

/**
 * The live tick driver, upstream's {@code Server.run} (Server.java:694-787), polled every 10 ms (:344) on the
 * monotonic clock. A poll runs a tick once a tick's length has passed since the last one's anchor; a server
 * behind by whole ticks after that skips them, its tick count and game time jumping past them unrun
 * (monitorTickPerformance and advanceTicks, :938-963, :1167-1169; audit-randomness-and-time §3). The clock
 * only schedules: game decisions read the tick count and the game time derived from it.
 */
public final class LiveTicks implements Runnable {

    /** What the driver runs on the game thread. */
    public interface Ticks {
        /**
         * One tick, the tick count advanced after it, whatever it threw; {@code dueNanos} is when it was due on the
         * driver's clock, the anchor a tick's length on, so how late it starts is its start less that.
         */
        void tick(long dueNanos);

        /** The count moved past {@code ticks} ticks that never run. */
        void skip(long ticks);

        long currentTick();

        /**
         * Tick {@code tick}, which ran for {@code durationNanos}, was late: the next one started {@code slipNanos} after it
         * was due.
         */
        default void late(long tick, long slipNanos, long durationNanos) {}
    }

    private final Ticks ticks;
    private final LongSupplier nanoClock;
    private final long gameTickMs;
    private final long gameTickNs;
    private final Consumer<String> log;
    private long lastTickTimestamp;
    private long timeLate;
    /** The last tick run and how long it ran, for the next one's start to judge; -1 before the first. */
    private long lastTick = -1;
    private long lastDurationNs;
    private ScheduledExecutorService executor;

    /** Anchored where it starts, as upstream's is (Server.java:574). */
    public LiveTicks(Ticks ticks, LongSupplier nanoClock, int gameTickMs, Consumer<String> log) {
        this.ticks = ticks;
        this.nanoClock = nanoClock;
        this.gameTickMs = gameTickMs;
        this.gameTickNs = gameTickMs * 1_000_000L;
        this.log = log;
        this.lastTickTimestamp = nanoClock.getAsLong();
    }

    /**
     * Anchored at the first instant from its start that is {@code slot} {@code slots}ths of a tick on from a whole number
     * of ticks on the clock, so that the worlds of one JVM given slots {@code 0..slots-1} start their ticks evenly apart
     * and not on top of one another, whenever each booted. The first tick still comes no sooner than a tick's length
     * after the start; which instant within the tick a world's ticks fall on no player can see.
     */
    public LiveTicks(Ticks ticks, LongSupplier nanoClock, int gameTickMs, int slot, int slots, Consumer<String> log) {
        this(ticks, nanoClock, gameTickMs, log);
        if (slots < 1 || slot < 0 || slot >= slots) {
            throw new IllegalArgumentException("slot " + slot + " of " + slots);
        }
        long phase = gameTickNs * slot / slots;
        lastTickTimestamp += Math.floorMod(phase - lastTickTimestamp, gameTickNs);
    }

    /** Polls every 10 ms on a thread of its own until {@link #stop()}. */
    public void start() {
        executor = Executors.newSingleThreadScheduledExecutor(r -> {
            Thread t = new Thread(r, "live ticks");
            t.setDaemon(false);
            return t;
        });
        executor.scheduleAtFixedRate(this, 0, 10, TimeUnit.MILLISECONDS);
    }

    public void stop() {
        if (executor != null) {
            executor.shutdownNow();
        }
    }

    /** One poll (Server.java:699-701, :762-770). */
    @Override
    public void run() {
        timeLate = nanoClock.getAsLong() - lastTickTimestamp;
        if (timeLate < gameTickNs) {
            return;
        }
        timeLate -= gameTickNs;
        if (lastTick >= 0 && timeLate * 10 > gameTickNs) {
            log.accept("Tick " + lastTick + " is late: slip " + timeLate / 1_000_000 + "ms, took " + lastDurationNs / 1_000_000 + "ms");
            ticks.late(lastTick, timeLate, lastDurationNs);
        }
        long currentTick = ticks.currentTick();
        long start = nanoClock.getAsLong();
        ticks.tick(lastTickTimestamp + gameTickNs);
        long duration = nanoClock.getAsLong() - start;
        lastTick = currentTick;
        lastDurationNs = duration;
        monitorTickPerformance(currentTick);
        lastTickTimestamp += gameTickNs;
    }

    /**
     * {@code monitorTickPerformance} (Server.java:938-963): whole ticks behind, as the poll measured before the tick,
     * skipped. Upstream also logs every tick longer than a tick's length; here a tick is late, logged at the next one's
     * start in {@link #run}, only when that start slips past its due instant by more than a tenth of a tick, so that a
     * tick a little over, after which the next still starts on time, is not.
     */
    private void monitorTickPerformance(long currentTick) {
        long ticksLate = (timeLate / 1_000_000) / gameTickMs;
        if (ticksLate >= 1) {
            lastTickTimestamp += ticksLate * gameTickNs;
            ticks.skip(ticksLate);
            log.accept("Tick " + currentTick + " " + timeLate / 1_000_000 + "ms behind. Skipping " + ticksLate);
        }
    }
}
