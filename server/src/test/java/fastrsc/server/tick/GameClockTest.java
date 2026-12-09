package fastrsc.server.tick;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertNotEquals;
import static org.junit.jupiter.api.Assertions.assertTrue;

import java.util.Random;
import java.util.concurrent.atomic.AtomicLong;
import org.junit.jupiter.api.Test;

/**
 * A world's two clocks: the game clock a tick's length a tick from its epoch, live and stepped alike; the wall clock the
 * host's live and the recorded one stepped.
 */
class GameClockTest {

    private static final long NOON = 1_794_657_600_000L;
    private static final int TICK = 640;
    private static final long MS = 1_000_000L;

    @Test
    void the_game_clock_counts_a_ticks_length_a_tick_from_its_epoch_live_and_stepped() {
        AtomicLong tick = new AtomicLong();
        AtomicLong wall = new AtomicLong(NOON + 123);
        GameClock live = GameClock.live(TICK, tick::get, wall::get);
        GameClock stepped = GameClock.stepped(NOON, TICK, tick::get);
        assertEquals(GameClock.GAME_EPOCH, live.game());
        assertEquals(GameClock.GAME_EPOCH, stepped.game());
        tick.set(7);
        wall.addAndGet(9_999);
        assertEquals(GameClock.GAME_EPOCH + 7 * TICK, live.game(), "whatever the wall clock did");
        assertEquals(live.game(), stepped.game());
        assertTrue(GameClock.GAME_EPOCH > 30_000L * 365 * 86_400_000, "a game time read as a date is millennia off");
    }

    @Test
    void the_wall_clock_is_the_hosts_live_and_the_recorded_one_stepped() {
        AtomicLong tick = new AtomicLong();
        AtomicLong wall = new AtomicLong(NOON + 123);
        GameClock live = GameClock.live(TICK, tick::get, wall::get);
        GameClock stepped = GameClock.stepped(NOON, TICK, tick::get);
        assertEquals(NOON + 123, live.wall());
        assertEquals(NOON, stepped.wall());
        wall.addAndGet(400);
        assertEquals(NOON + 523, live.wall(), "read as it is, within a tick too");
        tick.set(3);
        assertEquals(NOON + 523, live.wall());
        assertEquals(NOON + 3 * TICK, stepped.wall(), "the origin plus a tick's length a tick");
        assertNotEquals(stepped.game(), stepped.wall(), "two clocks, so a time read off the wrong one shows");
    }

    @Test
    void two_live_worlds_booted_at_different_times_read_one_wall_time_at_one_moment() {
        AtomicLong wall = new AtomicLong(NOON + 17 * 60_000 + 321);
        GameClock one = GameClock.live(TICK, () -> 5_000, wall::get);
        // The other boots 47 minutes later, in the next hour.
        wall.addAndGet(47 * 60_000 + 9);
        GameClock two = GameClock.live(TICK, () -> 0, wall::get);
        wall.addAndGet(90_000);
        assertEquals(one.wall(), two.wall());
    }

    /**
     * The live driver's ticks start a few ms past their due instants at random, and a tick takes a few ms more: a 5-tick
     * timer, NpcBehavior.checkCombatTimer's test (NpcBehavior.java:449-451), started at a tick fires 5 ticks on every
     * time on the game clock, where the wall clock read as each tick starts fires it 5 or 6 ticks on.
     */
    @Test
    void a_live_worlds_five_tick_timer_fires_on_its_fifth_tick_however_its_ticks_start() {
        int wobbled = 0;
        for (int seed = 0; seed < 200; seed++) {
            Random r = new Random(seed);
            AtomicLong nano = new AtomicLong(5_000 * MS + r.nextInt(10) * MS);
            long wall0 = NOON + r.nextInt(1000);
            long nano0 = nano.get();
            AtomicLong wall = new AtomicLong(wall0);
            long[] tick = {0};
            GameClock clock = GameClock.live(TICK, () -> tick[0], wall::get);
            long[] game = {0, -1};
            long[] host = {0, -1};
            LiveTicks driver = new LiveTicks(new LiveTicks.Ticks() {
                @Override
                public void tick(long dueNanos) {
                    if (tick[0] == 3) {
                        game[0] = clock.game();
                        host[0] = clock.wall();
                    } else if (tick[0] > 3) {
                        if (game[1] < 0 && clock.game() - game[0] >= (long) TICK * 5) {
                            game[1] = tick[0] - 3;
                        }
                        if (host[1] < 0 && clock.wall() - host[0] >= (long) TICK * 5) {
                            host[1] = tick[0] - 3;
                        }
                    }
                    nano.addAndGet(r.nextInt(5) * MS + r.nextInt(1_000_000));
                    wall.set(wall0 + (nano.get() - nano0) / MS);
                    tick[0]++;
                }

                @Override
                public void skip(long ticks) {
                    tick[0] += ticks;
                }

                @Override
                public long currentTick() {
                    return tick[0];
                }
            }, nano::get, TICK, line -> {});
            while (tick[0] < 12) {
                nano.addAndGet(10 * MS + r.nextInt(4) * MS + r.nextInt(1_000_000));
                wall.set(wall0 + (nano.get() - nano0) / MS);
                driver.run();
            }
            assertEquals(5, game[1], "seed " + seed);
            if (host[1] != 5) {
                wobbled++;
            }
        }
        assertTrue(wobbled > 0, "the ticks' starts wander enough that the wall clock would wobble");
    }
}
