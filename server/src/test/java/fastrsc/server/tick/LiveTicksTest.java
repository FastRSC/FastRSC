package fastrsc.server.tick;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertTrue;

import java.util.ArrayList;
import java.util.List;
import org.junit.jupiter.api.Test;

/** The live driver's polls on a fake monotonic clock: a tick per tick's length, whole ticks behind skipped. */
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

        @Override
        public void tick(long dueNanos) {
            due.add(dueNanos);
            run++;
            tick++;
            clock += tickCost;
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
}
