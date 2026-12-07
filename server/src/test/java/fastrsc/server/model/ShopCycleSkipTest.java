package fastrsc.server.model;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertTrue;

import fastrsc.server.TestWorld;
import java.util.ArrayList;
import java.util.List;
import java.util.Random;
import org.junit.jupiter.api.Test;

/**
 * The world's shop cycle counts the ticks that run, a deliberate deviation (design §2, U243): a tick the live driver
 * skips is not counted, so no cycle is lost and each later one comes as many ticks later; a world that never skips
 * takes cycle tick / 10 on every tick a whole number of 10. Needs {@code -Dfastrsc.dataRoot}.
 */
class ShopCycleSkipTest {

    private static final int RUNE = 33;
    private static final int AXE = 88;
    private static final int SOLD = 1;

    /** How many ticks the live driver skips after the tick {@code tick}, the {@code ran}th to run from 0. */
    private interface Skips {
        long after(long tick, long ran);
    }

    /** A tick as the stock stood after its shop cycle: the tick, the ticks run before it, and the three items' counts. */
    private record Seen(long tick, long ran, int runes, int axes, int sold) {}

    /**
     * A world with a shop on the cycle, its runes a 1-cycle item and its axes an 8-cycle one, three ticks run; then five
     * runes bought, two axes sold over its stock and two of an item it does not stock sold to it; then {@code ticks}
     * ticks run as the live driver runs them, the cycle in each, the count advanced, and as many skipped after each as
     * {@code skip} gives for it.
     */
    private static List<Seen> run(int ticks, Skips skip) throws Exception {
        GameWorld world = TestWorld.of("uranium.conf");
        Shop shop = new Shop(false, 5000, 100, 70, 3, new Shop.Stock(RUNE, 50), new Shop.Stock(AXE, 3));
        shop.onCycle(1, 8);
        world.registerShop(shop);
        for (int i = 0; i < 3; i++) {
            world.shopCycle();
            world.advanceTick();
        }
        shop.removeShopItem(RUNE, 5);
        shop.addShopItem(AXE, 2);
        shop.addShopItem(SOLD, 2);
        List<Seen> out = new ArrayList<>();
        for (int i = 0; i < ticks; i++) {
            long tick = world.tick();
            long ran = world.ticksRun();
            world.shopCycle();
            out.add(new Seen(tick, ran, shop.getItemCount(RUNE), shop.getItemCount(AXE), shop.getItemCount(SOLD)));
            world.advanceTick();
            long k = skip.after(tick, ran);
            if (k > 0) {
                world.skipTicks(k);
            }
        }
        return out;
    }

    /** Each tick in which {@code count} changed, by {@code by} from the tick before it, as {@code at} gives it. */
    private static List<Long> steps(List<Seen> seen, java.util.function.ToIntFunction<Seen> count, int from, int by,
            java.util.function.ToLongFunction<Seen> at) {
        List<Long> out = new ArrayList<>();
        int was = from;
        for (Seen s : seen) {
            int now = count.applyAsInt(s);
            if (now != was) {
                assertEquals(by, now - was, "one at a time at tick " + s.tick());
                out.add(at.applyAsLong(s));
                was = now;
            }
        }
        return out;
    }

    @Test
    void withoutSkipsTheCycleIsEveryTickAWholeNumberOfTen() throws Exception {
        List<Seen> seen = run(450, (t, r) -> 0);
        assertEquals(List.of(10L, 20L, 30L, 40L, 50L), steps(seen, Seen::runes, 45, 1, Seen::tick), "runes");
        assertEquals(List.of(80L, 160L), steps(seen, Seen::axes, 5, -1, Seen::tick), "axes on the cycles 8 divides");
        assertEquals(List.of(200L, 400L), steps(seen, Seen::sold, 2, -1, Seen::tick), "the sold item's 20th cycles");
    }

    /**
     * Skips of one to three ticks after a fifth of the ticks, a tick a whole number of 10 among them over and over, and
     * longer ones of 10, 35 and 9 ticks: every step comes on the same count of ticks that ran as without them.
     */
    @Test
    void aSkippedTickLosesNoCycleAndEachComesAsManyTicksLater() throws Exception {
        Random random = new Random(243);
        List<Long> cycleTicksSkipped = new ArrayList<>();
        long[] longest = {0};
        Skips skip = (t, r) -> {
            long k = r == 57 ? 10 : r == 140 ? 35 : r == 301 ? 9 : random.nextInt(5) == 0 ? 1 + random.nextInt(3) : 0;
            for (long s = t + 1; s <= t + k; s++) {
                if (s % Shop.CYCLE_TICKS == 0) {
                    cycleTicksSkipped.add(s);
                }
            }
            longest[0] = Math.max(longest[0], k);
            return k;
        };
        List<Seen> seen = run(450, skip);
        assertTrue(cycleTicksSkipped.size() >= 10, "ticks a whole number of 10 skipped: " + cycleTicksSkipped);
        assertEquals(35, longest[0], "a skip over three of them");
        assertEquals(List.of(10L, 20L, 30L, 40L, 50L), steps(seen, Seen::runes, 45, 1, Seen::ran),
                "runes on every cycle, every 10th tick that ran");
        assertEquals(List.of(80L, 160L), steps(seen, Seen::axes, 5, -1, Seen::ran), "axes on the cycles 8 divides");
        assertEquals(List.of(200L, 400L), steps(seen, Seen::sold, 2, -1, Seen::ran),
                "the sold item on its 20th cycle and the 20th after, 200 ticks that ran apart");
    }
}
