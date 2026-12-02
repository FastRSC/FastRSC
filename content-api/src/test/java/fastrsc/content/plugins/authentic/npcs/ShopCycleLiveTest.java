package fastrsc.content.plugins.authentic.npcs;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertTrue;

import fastrsc.server.ContentLiveWorld;
import fastrsc.server.model.GameWorld;
import fastrsc.server.model.Shop;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.List;
import java.util.Map;
import java.util.function.Predicate;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

/**
 * The shops restock on Jagex's world-wide 10-tick shop cycle, each item on its own period,
 * a deliberate deviation (design §2, U243): Aubury's air runes one every 10 ticks, Bob's steel axes over his stock one
 * every 80, an item sold to a general store one every 200 from its sale, every step on the same 10-tick grid, where
 * upstream steps a shop's every item at once on its own rate (Shop.java:72-100, ShopRestockEvent.java:11-14): Aubury's
 * 3,000 ms, Bob's 15,000 and a general store's 12,400. On a live Uranium world, its tick at 40 ms; runs only with
 * {@code -Dfastrsc.dataRoot}.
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
     * The ticks at which the item's count changed, from back-to-back reads between ticks until it reaches {@code until}
     * or {@code ticks} pass; a change seen after a read was missed is left out, so every tick listed is exact.
     */
    private static List<Long> steps(ContentLiveWorld live, java.util.function.Function<GameWorld, Shop> of, int id,
            int until, int ticks) throws Exception {
        List<Long> out = new ArrayList<>();
        long[] last = live.call(w -> new long[] {w.tick(), of.apply(w).getItemCount(id)});
        long end = last[0] + ticks;
        while (last[1] != until && last[0] < end) {
            long[] now = live.call(w -> new long[] {w.tick(), of.apply(w).getItemCount(id)});
            if (now[1] != last[1] && now[0] == last[0] + 1) {
                out.add(now[0]);
            } else if (now[1] != last[1]) {
                out.add(-1L);
            }
            last = now;
        }
        assertEquals(until, last[1], "the count reached at tick " + last[0] + ", steps " + out);
        return out;
    }

    /** The steps seen exactly: each a whole number of {@code period} ticks after the first. */
    private static void spaced(List<Long> steps, int period, int atLeast) {
        List<Long> exact = steps.stream().filter(t -> t >= 0).toList();
        assertTrue(exact.size() >= atLeast, "steps seen exactly: " + steps);
        for (long t : exact) {
            assertEquals(0, (t - exact.getFirst()) % period, "steps " + steps + " on a " + period + "-tick grid");
        }
        for (int i = 1; i < steps.size(); i++) {
            if (steps.get(i) >= 0 && steps.get(i - 1) >= 0) {
                assertEquals(period, steps.get(i) - steps.get(i - 1), "steps " + steps);
            }
        }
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

    @Test
    void aubury_sAirRunesComeBackOneEveryTenTicks(@TempDir Path dir) throws Exception {
        try (ContentLiveWorld live = boot(dir)) {
            live.ticks(2);
            live.call(w -> {
                aubury(w).removeShopItem(AIR_RUNE, 5);
                return null;
            });
            List<Long> steps = steps(live, ShopCycleLiveTest::aubury, AIR_RUNE, 50, 120);
            assertEquals(5, steps.size(), "one at a time: " + steps);
            spaced(steps, 10, 3);
            // Read between ticks, a step shows on the tick after the one that took it.
            for (long t : steps) {
                assertTrue(t < 0 || t % 10 == 1, "on the world's grid: " + steps);
            }
        }
    }

    @Test
    void steelAxesOverBob_sStockGoOneEveryEightyTicks(@TempDir Path dir) throws Exception {
        try (ContentLiveWorld live = boot(dir)) {
            live.ticks(2);
            live.call(w -> {
                bob(w).addShopItem(STEEL_AXE, 2);
                return null;
            });
            List<Long> steps = steps(live, ShopCycleLiveTest::bob, STEEL_AXE, 3, 200);
            assertEquals(2, steps.size(), "one at a time: " + steps);
            spaced(steps, 80, 2);
        }
    }

    @Test
    void anItemSoldToAGeneralStoreGoesOneEveryTwoHundredTicksFromItsSale(@TempDir Path dir) throws Exception {
        try (ContentLiveWorld live = boot(dir)) {
            live.ticks(2);
            long sold = live.call(w -> {
                lumbridge(w).addShopItem(IRON_SHORT_SWORD, 2);
                return w.tick();
            });
            List<Long> steps = steps(live, ShopCycleLiveTest::lumbridge, IRON_SHORT_SWORD, 0, 450);
            assertEquals(2, steps.size(), "one at a time: " + steps);
            spaced(steps, 200, 2);
            long first = steps.getFirst();
            assertTrue(first < 0 || (first - sold >= 190 && first - sold <= 201),
                "the first " + (first - sold) + " ticks after the sale");
        }
    }
}
