package fastrsc.server.tick;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertTrue;

import java.util.ArrayList;
import java.util.List;
import java.util.Random;
import java.util.concurrent.CountDownLatch;
import java.util.concurrent.TimeUnit;
import java.util.concurrent.atomic.AtomicLong;
import java.util.concurrent.atomic.AtomicReference;
import java.util.function.LongSupplier;
import org.junit.jupiter.api.Test;

/**
 * The live driver on a fake monotonic clock: a tick per tick's length, whole ticks behind skipped, each tick started
 * as soon as the clock reaches its due instant.
 */
class LiveTicksTest {

    private static final long MS = 1_000_000L;

    private static final class Fake implements LiveTicks.Ticks {
        long clock;
        long tick;
        int run;
        long tickCost;
        final List<Long> skips = new ArrayList<>();
        final List<Long> due = new ArrayList<>();
        final List<String> late = new ArrayList<>();
        final List<Long> startedAt = new ArrayList<>();
        final List<Long> endedAt = new ArrayList<>();
        LongSupplier costs;
        LiveTicks stopAfter;
        int stopAt;

        @Override
        public void tick(long dueNanos) {
            due.add(dueNanos);
            startedAt.add(clock);
            run++;
            tick++;
            if (costs != null) {
                tickCost = costs.getAsLong();
            }
            clock += tickCost;
            endedAt.add(clock);
            if (stopAfter != null && run == stopAt) {
                stopAfter.stop();
            }
        }

        @Override
        public void skip(long ticks) {
            skips.add(ticks);
            tick += ticks;
        }

        @Override
        public long currentTick() {
            return tick;
        }

        @Override
        public void late(long tick, long slipNanos, long durationNanos) {
            late.add(tick + " " + slipNanos / MS + " " + durationNanos / MS);
        }
    }

    @Test
    void a_poll_ticks_only_once_a_ticks_length_has_passed_since_the_anchor() {
        Fake f = new Fake();
        List<String> log = new ArrayList<>();
        LiveTicks d = new LiveTicks(f, () -> f.clock, 640, log::add);
        for (int i = 0; i < 64; i++) {
            d.run();
            f.clock += 10 * MS;
        }
        assertEquals(0, f.run, "640 ms reached at the 65th poll, not before");
        d.run();
        assertEquals(1, f.run);
        d.run();
        assertEquals(1, f.run, "the anchor moved on by one tick");
        assertTrue(log.isEmpty());
        assertEquals(List.of(640 * MS), f.due, "due a tick's length after the anchor; the poll found it at 640 ms");
    }

    @Test
    void worlds_in_slots_tick_evenly_apart_whenever_each_started_and_none_sooner_than_a_tick_after_its_start() {
        long[] starts = {7_777 * MS + 3, 7_781 * MS, 9_999_013 * MS + 1};
        long[] firstDue = new long[3];
        for (int slot = 0; slot < 3; slot++) {
            Fake f = new Fake();
            f.clock = starts[slot];
            LiveTicks d = new LiveTicks(f, () -> f.clock, 430, slot, 3, s -> {});
            while (f.run < 2) {
                d.run();
                f.clock += MS;
            }
            firstDue[slot] = f.due.getFirst();
            assertTrue(firstDue[slot] >= starts[slot] + 430 * MS, "no sooner than a tick after the start");
            assertTrue(firstDue[slot] < starts[slot] + 2 * 430 * MS);
            assertEquals(430 * MS, f.due.get(1) - f.due.get(0), "a tick's length apart, as without a slot");
            assertEquals(430 * MS * slot / 3, Math.floorMod(firstDue[slot], 430 * MS), "slot " + slot);
        }
    }

    @Test
    void a_tick_is_late_only_when_the_next_starts_more_than_a_tenth_of_a_tick_after_it_was_due() {
        Fake f = new Fake();
        List<String> log = new ArrayList<>();
        LiveTicks d = new LiveTicks(f, () -> f.clock, 640, log::add);
        f.clock = 640 * MS;
        f.tickCost = 700 * MS;
        d.run();
        assertEquals(1, f.run);
        f.tickCost = 0;
        d.run();
        assertEquals(2, f.run, "the tick after a long one runs at once");
        assertTrue(log.isEmpty(), "60 ms past its due instant, under a tenth of a tick: not late " + log);
        assertTrue(f.late.isEmpty());
        f.clock = 640 * MS * 3 + 65 * MS;
        d.run();
        assertEquals(3, f.run);
        assertEquals(List.of("Tick 1 is late: slip 65ms, took 0ms"), log, "the tick before a start 65 ms past its due instant");
        assertEquals(List.of("1 65 0"), f.late);
        assertEquals(List.of(), f.skips);
    }

    @Test
    void a_poll_late_by_whole_ticks_skips_them_and_a_long_tick_is_logged() {
        Fake f = new Fake();
        List<String> log = new ArrayList<>();
        LiveTicks d = new LiveTicks(f, () -> f.clock, 640, log::add);
        f.clock = 640 * MS * 3 + 5 * MS;
        d.run();
        assertEquals(1, f.run);
        assertEquals(640 * MS, f.due.getFirst(), "due at 640 ms, run 1,285 ms late");
        assertEquals(List.of(2L), f.skips, "two whole ticks behind once this one ran");
        assertEquals(3, f.tick);
        d.run();
        assertEquals(1, f.run, "the anchor is past the skipped ticks");
        f.tickCost = 720 * MS;
        f.clock = 640 * MS * 4;
        d.run();
        assertEquals(2, f.run);
        f.tickCost = 0;
        d.run();
        assertEquals(3, f.run, "the long tick left the next one due at once");
        assertEquals("Tick 3 is late: slip 80ms, took 720ms", log.get(log.size() - 1), "logged at the next start: " + log);
        assertEquals("3 80 720", f.late.getLast());
        assertEquals(List.of(2L), f.skips, "80 ms behind is no whole tick");
    }

    @Test
    void the_driver_sleeps_until_a_tick_is_due_and_runs_it_at_the_first_clock_reading_at_or_past_that() {
        Fake f = new Fake();
        f.clock = 3_000 * MS + 17;
        LiveTicks d = new LiveTicks(f, () -> f.clock, 640, 1, 4, s -> {});
        f.stopAfter = d;
        f.stopAt = 200;
        Random r = new Random(1);
        f.costs = () -> r.nextInt(10) == 0 ? 650 * MS : r.nextInt(30) * MS;
        List<Long> parks = new ArrayList<>();
        d.drive(nanos -> {
            assertTrue(nanos > 0 && nanos < 2 * 640 * MS, "parks only for the time left to the due instant: " + nanos);
            parks.add(nanos);
            f.clock += r.nextInt(4) == 0 ? nanos / 2 : nanos + r.nextInt(2_000_000);
        });
        assertEquals(200, f.run, "stop() ends the driver after the tick it was called in");
        int heldUp = 0;
        for (int i = 0; i < f.run; i++) {
            long due = f.due.get(i);
            long started = f.startedAt.get(i);
            if (i > 0) {
                assertEquals(640 * MS, due - f.due.get(i - 1), "anchored on the last due instant, not its finish");
            }
            if (i > 0 && f.endedAt.get(i - 1) >= due) {
                assertEquals(f.endedAt.get(i - 1), started, "tick " + i + ", already due, runs at once");
                heldUp++;
            } else {
                assertTrue(started >= due, "tick " + i + " started " + (due - started) + " ns before it was due");
                assertTrue(started - due < 2 * MS, "tick " + i + " started " + (started - due) + " ns late");
            }
        }
        assertTrue(heldUp > 0);
        assertEquals(List.of(), f.skips);
        assertTrue(parks.size() > f.run, "an early wake parks again: " + parks.size());
    }

    @Test
    void a_tick_already_due_runs_without_a_park_and_whole_ticks_behind_are_still_skipped() {
        Fake f = new Fake();
        LiveTicks d = new LiveTicks(f, () -> f.clock, 640, s -> {});
        f.stopAfter = d;
        f.stopAt = 3;
        f.clock = 640 * MS * 3 + 5 * MS;
        f.tickCost = 700 * MS;
        List<Long> parks = new ArrayList<>();
        d.drive(nanos -> {
            parks.add(nanos);
            f.clock += nanos;
        });
        assertEquals(List.of(2L), f.skips, "two whole ticks behind before the first one ran");
        assertEquals(List.of(640 * MS, 640 * MS * 4, 640 * MS * 5), f.due);
        assertEquals(List.of(), parks, "each tick ran past the next one's due instant");
    }

    @Test
    void the_driver_is_a_non_daemon_thread_named_live_ticks_that_stop_ends() throws InterruptedException {
        AtomicReference<Thread> ran = new AtomicReference<>();
        AtomicLong tick = new AtomicLong();
        CountDownLatch three = new CountDownLatch(3);
        LiveTicks d = new LiveTicks(new LiveTicks.Ticks() {
            @Override
            public void tick(long dueNanos) {
                assertTrue(System.nanoTime() >= dueNanos);
                ran.set(Thread.currentThread());
                tick.incrementAndGet();
                three.countDown();
            }

            @Override
            public void skip(long ticks) {
                tick.addAndGet(ticks);
            }

            @Override
            public long currentTick() {
                return tick.get();
            }
        }, System::nanoTime, 20, s -> {});
        d.start();
        assertTrue(three.await(10, TimeUnit.SECONDS));
        Thread t = ran.get();
        assertEquals("live ticks", t.getName());
        assertFalse(t.isDaemon());
        d.stop();
        t.join(TimeUnit.SECONDS.toMillis(10));
        assertFalse(t.isAlive(), "stop() ends the driver's thread");
    }
}
