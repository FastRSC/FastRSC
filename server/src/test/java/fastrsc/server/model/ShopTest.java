package fastrsc.server.model;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertTrue;

import org.junit.jupiter.api.Test;

/** {@code Shop} (model/Shop.java): its restock, its stock changes and its prices. */
class ShopTest {

    private static Shop general() {
        return new Shop(true, 15000, 130, 40, 3, new Shop.Stock(21, 10), new Shop.Stock(135, 2));
    }

    @Test
    void restock_moves_base_items_one_towards_their_amount_and_sold_items_one_down() {
        Shop s = general();
        s.removeShopItem(21, 3);
        s.addShopItem(135, 4);
        s.addShopItem(1, 2);
        s.restock();
        assertEquals(8, s.getItemCount(21));
        assertEquals(5, s.getItemCount(135));
        assertEquals(1, s.getItemCount(1));
    }

    @Test
    void a_sold_item_restocked_away_skips_the_item_after_it() {
        Shop s = general();
        s.addShopItem(1, 1);
        s.addShopItem(2, 1);
        s.restock();
        assertEquals(0, s.getItemCount(1));
        assertEquals(1, s.getItemCount(2), "shopItems.remove(i) and i++ pass over the next item");
        s.restock();
        assertEquals(0, s.getItemCount(2));
        assertEquals(2, s.getShopSize());
    }

    @Test
    void a_base_item_bought_out_stays_at_none_and_a_sold_one_leaves() {
        Shop s = general();
        s.removeShopItem(135, 5);
        assertEquals(2, s.getShopSize());
        assertEquals(0, s.getItemCount(135));
        s.addShopItem(7, 2);
        s.removeShopItem(7, 2);
        assertEquals(2, s.getShopSize());
    }

    @Test
    void prices_follow_the_modifiers_and_the_stock_offset() {
        Shop s = general();
        // Buying at full stock: 130% of 2.
        assertEquals(2, s.calcItemBuyPrice(21, 2, 0, false));
        assertEquals(130, s.calcItemBuyPrice(21, 100, 0, false));
        // Each one already bought this purchase raises the next by the stock sensitivity, 3.
        assertEquals(136, s.calcItemBuyPrice(21, 100, 2, false));
        // Selling: the base stock counts one more, so the first sold is at 40%.
        assertEquals(40, s.calcItemSellPrice(21, 100, 1, false));
        assertEquals(37, s.calcItemSellPrice(21, 100, 2, false));
        // An item the shop does not keep: base stock 1 to sell against, 0 to buy against.
        assertEquals(43, s.calcItemSellPrice(500, 100, 0, false));
        assertEquals(40, s.calcItemSellPrice(500, 100, 1, false));
        // The offset stops at ±100 and the modifier at 10.
        Shop cheap = new Shop(false, 1000, 20, 20, 50, new Shop.Stock(21, 0));
        assertEquals(10, cheap.calcItemSellPrice(21, 100, 5, false));
    }

    @Test
    void the_retro_offset_is_the_shortfall_within_127() {
        Shop s = general();
        s.removeShopItem(21, 4);
        assertEquals(4, s.getRetroStockOffset(21));
        assertEquals(134, s.calcItemBuyPrice(21, 100, 0, true));
    }

    @Test
    void a_shop_holds_forty_items() {
        Shop s = general();
        for (int i = 0; i < 38; i++) {
            s.addShopItem(1000 + i, 1);
        }
        assertFalse(s.canHoldItem(2000));
        assertTrue(s.canHoldItem(21));
        assertTrue(s.shouldStock(2000));
        assertFalse(new Shop(false, 1000, 100, 100, 1, new Shop.Stock(21, 1)).shouldStock(2000));
    }

    /**
     * Jagex's cycle, a deliberate deviation (design §2, U243): the general store's 2-cycle items and a 1-cycle item, as
     * the recordings' 20 and 10 ticks, each one step on every cycle its period divides, up or down, where upstream's
     * restock steps every item at once.
     */
    @Test
    void onJagexsCycleEachItemStepsOnTheCyclesItsPeriodDivides() {
        Shop s = general();
        s.onCycle(2, 1);
        s.removeShopItem(21, 3);
        s.addShopItem(135, 3);
        int[] stock21 = new int[5];
        int[] stock135 = new int[5];
        for (int n = 1; n <= 5; n++) {
            s.cycle(n);
            stock21[n - 1] = s.getItemCount(21);
            stock135[n - 1] = s.getItemCount(135);
        }
        assertEquals(java.util.List.of(7, 8, 8, 9, 9), java.util.Arrays.stream(stock21).boxed().toList(), "21 on the even cycles");
        assertEquals(java.util.List.of(4, 3, 2, 2, 2), java.util.Arrays.stream(stock135).boxed().toList(), "135 down on every cycle");
    }

    /** A purchase from full stock does not start the wait again: the next cycle the period divides restocks it. */
    @Test
    void aPurchaseDoesNotStartTheWaitAgain() {
        Shop s = general();
        s.onCycle(2, 2);
        s.cycle(1);
        s.removeShopItem(21, 1);
        s.cycle(2);
        assertEquals(10, s.getItemCount(21), "back on the very next even cycle");
    }

    /**
     * An item sold to the shop goes one every 20 cycles counted from its first sale, a later sale not starting the count
     * again, where upstream's restock takes one on every run; one leaving at none does not pass over the next item.
     */
    @Test
    void aSoldItemGoesOneEveryTwentyCyclesFromItsSale() {
        Shop s = general();
        s.onCycle(2, 2);
        s.addShopItem(1, 1);
        for (int n = 1; n <= 5; n++) {
            s.cycle(n);
        }
        s.addShopItem(2, 2);
        for (int n = 6; n <= 19; n++) {
            s.cycle(n);
        }
        s.addShopItem(1, 1);
        assertEquals(2, s.getItemCount(1));
        s.cycle(20);
        assertEquals(1, s.getItemCount(1), "its twentieth cycle since the first sale");
        assertEquals(2, s.getItemCount(2));
        for (int n = 21; n <= 24; n++) {
            s.cycle(n);
        }
        assertEquals(2, s.getItemCount(2));
        s.cycle(25);
        assertEquals(1, s.getItemCount(2), "the twentieth since its own sale");
        for (int n = 26; n <= 40; n++) {
            s.cycle(n);
        }
        assertEquals(0, s.getItemCount(1));
        assertEquals(3, s.getShopSize(), "item 1 gone");
        for (int n = 41; n <= 45; n++) {
            s.cycle(n);
        }
        assertEquals(0, s.getItemCount(2));
        assertEquals(2, s.getShopSize());
    }

    /** Another area's copy of a shop on the cycle is on it too, with the same periods. */
    @Test
    void aCopyKeepsTheCycle() {
        Shop s = general();
        s.onCycle(2, 1);
        Shop copy = new Shop(s, "Varrock", 51);
        assertTrue(copy.onCycle());
        assertEquals(1, copy.cycles(1));
        assertFalse(general().onCycle());
    }

    /** Upstream's {@code getStockBuyOffset} and {@code getStockOffset} as they read the shop (Shop.java:316-346). */
    private static int upstreamBuy(Shop s, Shop.Stock[] base, int id, int dp, int totalBought) {
        int baseStock = 0;
        for (Shop.Stock b : base) {
            if (b.id == id) {
                baseStock = b.amount;
            }
        }
        int offset = Math.max(-100, Math.min(100, s.priceModifier * (baseStock - (s.getItemCount(id) - totalBought))));
        return (Math.max(10, s.buyModifier + offset) * dp) / 100;
    }

    private static int upstreamSell(Shop s, Shop.Stock[] base, int id, int dp, int totalRemoved) {
        int baseStock = 1;
        for (Shop.Stock b : base) {
            if (b.id == id) {
                baseStock = b.amount + 1;
            }
        }
        int offset = Math.max(-100, Math.min(100, s.priceModifier * (baseStock - (s.getItemCount(id) + totalRemoved))));
        return (Math.max(10, s.sellModifier + offset) * dp) / 100;
    }

    /** A price read from the stock counted once is the price of the stock counted for each one, every way it is asked. */
    @Test
    void prices_at_a_counted_stock_are_upstreams() {
        java.util.Random r = new java.util.Random(13);
        for (int round = 0; round < 300; round++) {
            Shop.Stock[] base = {new Shop.Stock(1, r.nextInt(50)), new Shop.Stock(2, r.nextInt(5)), new Shop.Stock(1, r.nextInt(50))};
            Shop.Stock[] copy = {new Shop.Stock(1, base[0].amount), new Shop.Stock(2, base[1].amount), new Shop.Stock(1, base[2].amount)};
            Shop s = new Shop(true, 1000, 20 + r.nextInt(200), 10 + r.nextInt(100), r.nextInt(12), copy);
            for (int k = 0; k < 4; k++) {
                int id = 1 + r.nextInt(3);
                if (r.nextBoolean()) {
                    s.addShopItem(id, 1 + r.nextInt(300));
                } else {
                    s.removeShopItem(id, 1 + r.nextInt(30));
                }
            }
            for (int id = 1; id <= 3; id++) {
                Shop.Pricing pr = s.pricing(id);
                int dp = 1 + r.nextInt(5000);
                for (int t = 0; t < 400; t += 1 + r.nextInt(7)) {
                    assertEquals(upstreamBuy(s, base, id, dp, t), s.buyPrice(pr, dp, t, false), "buy " + round + "/" + id + "/" + t);
                    assertEquals(upstreamSell(s, base, id, dp, t), s.sellPrice(pr, dp, t, false), "sell " + round + "/" + id + "/" + t);
                    int retro = s.getRetroStockOffset(id);
                    assertEquals((Math.max(10, s.buyModifier + retro) * dp) / 100, s.buyPrice(pr, dp, t, true));
                    assertEquals((Math.max(10, s.sellModifier + retro) * dp) / 100, s.sellPrice(pr, dp, t, true));
                }
            }
        }
    }
}
