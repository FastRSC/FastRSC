package fastrsc.content.plugins.authentic.npcs;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertTrue;

import fastrsc.server.ContentLiveWorld;
import fastrsc.server.event.GameEvent;
import fastrsc.server.model.GameWorld;
import fastrsc.server.model.Shop;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.List;
import java.util.Map;
import java.util.function.Consumer;
import java.util.function.Function;
import java.util.function.Predicate;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

/**
 * The shops restock on Jagex's world-wide 10-tick shop cycle, each item on its own period,
 * a deliberate deviation (design §2, U243): Aubury's air runes one every 10 ticks, Bob's steel axes over his stock one
 * every 80, an item sold to a general store one every 200 from its sale, every step on the same 10-tick grid. On a live
 * Uranium world, its tick at 40 ms; needs {@code -Dfastrsc.dataRoot}. A late tick the live world skips moves its tick
 * count on and runs no cycle (LiveTicks.java), so the steps are checked against the cycles that ran.
 */
class ShopCycleLiveTest {

    private static final int AIR_RUNE = 33;
    private static final int BODY_RUNE = 36;
    private static final int STEEL_AXE = 88;
    private static final int PICKAXE = 156;
    private static final int IRON_SHORT_SWORD = 1;
    private static final Map<String, String> FAST = Map.of("game_tick", "40", "duration_tick", "640");

    private static ContentLiveWorld boot(Path dir) throws Exception {
        return ContentLiveWorld.boot(dir, "uranium.conf", FAST);
    }

    private static Shop shop(GameWorld w, Predicate<Shop> which) {
        for (Shop s : w.shops) {
            if (which.test(s)) {
                return s;
            }
        }
        throw new AssertionError("no such shop");
    }

    private static Shop aubury(GameWorld w) {
        return shop(w, s -> !s.general && s.getStock(AIR_RUNE) == 50 && s.getStock(BODY_RUNE) == 50);
    }

    private static Shop bob(GameWorld w) {
        return shop(w, s -> !s.general && s.getStock(STEEL_AXE) == 3 && s.getStock(PICKAXE) == 5);
    }

    private static Shop lumbridge(GameWorld w) {
        return shop(w, s -> s.general && "Lumbridge".equals(s.area));
    }

    /**
     * Each tick that runs, read in its event phase, before its shop cycle: the tick, the item's count, and the ticks the
     * live world had run before it.
     */
    private static final class Watch extends GameEvent {

        private final GameWorld world;
        private final Function<GameWorld, Shop> of;
        private final int id;
        final List<long[]> seen = new ArrayList<>();

        Watch(GameWorld world, Function<GameWorld, Shop> of, int id) {
            super(null, "ShopCycleLiveTest watch", Dedup.ALLOW_MULTIPLE, 1);
            this.world = world;
            this.of = of;
            this.id = id;
        }

        @Override
        protected void run() {
            seen.add(new long[] {world.tick(), of.apply(world).getItemCount(id), world.metrics.ticks()});
        }
    }

    /**
     * What the ticks from a change on did to an item: the first tick after the change, the shop cycles that ran from it,
     * each a tick a whole number of 10, and the ticks in which the item's count stepped.
     */
    private record Steps(long from, List<Long> cycles, List<Long> steps) {

        /** The cycles that ran from the change on, every {@code period}th from the {@code first}th. */
        List<Long> every(int first, int period, int count) {
            List<Long> out = new ArrayList<>();
            for (int i = first - 1; i < cycles.size() && out.size() < count; i += period) {
                out.add(cycles.get(i));
            }
            return out;
        }

        /** The cycles that ran from the change on, up to the last step, whose number {@code period} divides. */
        List<Long> dividedBy(int period) {
            return cycles.stream().filter(t -> t <= steps.getLast() && t / Shop.CYCLE_TICKS % period == 0).toList();
        }

        /** The ticks a whole number of 10, from the change to the last step, that never ran. */
        List<Long> skipped() {
            List<Long> out = new ArrayList<>();
            for (long t = (from + Shop.CYCLE_TICKS - 1) / Shop.CYCLE_TICKS * Shop.CYCLE_TICKS; !steps.isEmpty()
                    && t <= steps.getLast(); t += Shop.CYCLE_TICKS) {
                if (!cycles.contains(t)) {
                    out.add(t);
                }
            }
            return out;
        }

        @Override
        public String toString() {
            return "steps " + steps + " from tick " + from + ", cycles skipped " + skipped();
        }
    }

    /**
     * {@code change} made to the shop between ticks, then the ticks run until the item's count reaches {@code until} or
     * {@code ticks} pass, each step one up or down.
     */
    private static Steps steps(ContentLiveWorld live, Function<GameWorld, Shop> of, int id, Consumer<Shop> change, int until,
            int ticks) throws Exception {
        long[] start = new long[3];
        Watch watch = live.call(w -> {
            Watch on = new Watch(w, of, id);
            change.accept(of.apply(w));
            w.events.add(on);
            start[0] = w.tick();
            start[1] = of.apply(w).getItemCount(id);
            start[2] = w.metrics.ticks();
            return on;
        });
        long[] last;
        do {
            Thread.sleep(10);
            last = live.call(w -> watch.seen.isEmpty() ? null : watch.seen.getLast());
        } while (last == null || last[1] != until && last[0] < start[0] + ticks);
        List<long[]> seen = live.call(w -> {
            watch.stop();
            return List.copyOf(watch.seen);
        });
        List<Long> cycles = new ArrayList<>();
        List<Long> steps = new ArrayList<>();
        long count = start[1];
        for (int i = 0; i < seen.size(); i++) {
            long[] s = seen.get(i);
            assertEquals(start[2] + i, s[2], "every tick that ran watched, tick " + s[0]);
            if (s[1] != count) {
                assertEquals(1, Math.abs(s[1] - count), "one at a time: " + s[1] + " after " + count + " at tick " + s[0]);
                // Read before the tick's cycle, a step shows on the tick that runs after the one that took it.
                steps.add(i == 0 ? -1 : seen.get(i - 1)[0]);
                count = s[1];
            }
            if (s[0] % Shop.CYCLE_TICKS == 0) {
                cycles.add(s[0]);
            }
        }
        Steps out = new Steps(start[0], cycles, steps);
        assertEquals(until, count, "the count reached at tick " + seen.getLast()[0] + ", " + out);
        return out;
    }

    /**
     * Every shop of an authentic plugin is on the cycle; the custom plugins' shops, at OpenPK's 500 ms or stocking
     * custom items (ids past the authentic 1,289), stay on upstream's event.
     */
    @Test
    void everyAuthenticShopTheWorldLoadsIsOnTheCycle(@TempDir Path dir) throws Exception {
        try (ContentLiveWorld live = boot(dir)) {
            List<String> off = live.call(w -> {
                List<String> o = new ArrayList<>();
                for (Shop s : w.shops) {
                    if (!s.onCycle() && s.respawnRate != 500 && s.getShopItem(0).id <= 1289) {
                        o.add(s.area + " " + s.respawnRate + " " + s.getShopItem(0).id);
                    }
                }
                return o;
            });
            assertEquals(List.of(), off, "shops on upstream's event");
            assertEquals(1, (int) live.<Integer>call(w -> aubury(w).cycles(2)), "air runes: 10 ticks");
            assertEquals(8, (int) live.<Integer>call(w -> bob(w).cycles(3)), "steel axes: 80 ticks");
            assertEquals(2, (int) live.<Integer>call(w -> lumbridge(w).cycles(0)), "a general store's pot: 20 ticks");
        }
    }

    /** The air runes step back on every cycle from the purchase on, each on the world's 10-tick grid. */
    @Test
    void aubury_sAirRunesComeBackOneEveryTenTicks(@TempDir Path dir) throws Exception {
        try (ContentLiveWorld live = boot(dir)) {
            live.ticks(2);
            Steps s = steps(live, ShopCycleLiveTest::aubury, AIR_RUNE, shop -> shop.removeShopItem(AIR_RUNE, 5), 50, 120);
            assertEquals(5, s.steps().size(), "one at a time: " + s);
            assertEquals(s.every(1, 1, 5), s.steps(), "on each cycle that ran: " + s);
        }
    }

    /** The axes over stock go on the cycles whose number 8 divides, every 80 ticks of the grid. */
    @Test
    void steelAxesOverBob_sStockGoOneEveryEightyTicks(@TempDir Path dir) throws Exception {
        try (ContentLiveWorld live = boot(dir)) {
            live.ticks(2);
            Steps s = steps(live, ShopCycleLiveTest::bob, STEEL_AXE, shop -> shop.addShopItem(STEEL_AXE, 2), 3, 200);
            assertEquals(2, s.steps().size(), "one at a time: " + s);
            assertEquals(s.dividedBy(8), s.steps(), "on each cycle that ran whose number 8 divides: " + s);
        }
    }

    /** The sold item goes on the 20th cycle that ran from its sale, then on every 20th, 200 ticks of the grid apart. */
    @Test
    void anItemSoldToAGeneralStoreGoesOneEveryTwoHundredTicksFromItsSale(@TempDir Path dir) throws Exception {
        try (ContentLiveWorld live = boot(dir)) {
            live.ticks(2);
            Steps s = steps(live, ShopCycleLiveTest::lumbridge, IRON_SHORT_SWORD, shop -> shop.addShopItem(IRON_SHORT_SWORD, 2),
                    0, 450);
            assertEquals(2, s.steps().size(), "one at a time: " + s);
            assertEquals(s.every(Shop.SOLD_CYCLES, Shop.SOLD_CYCLES, 2), s.steps(), "every 20th cycle that ran: " + s);
        }
    }
}
