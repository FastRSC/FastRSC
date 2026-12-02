package fastrsc.server.player;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertTrue;

import fastrsc.server.Settings;
import fastrsc.server.TestWorld;
import fastrsc.server.login.WorldEntry;
import fastrsc.server.model.GameWorld;
import fastrsc.server.model.Shop;
import fastrsc.server.model.player.Item;
import fastrsc.server.model.player.Player;
import fastrsc.server.protocol.Inbound;
import fastrsc.server.view.ViewUpdater;
import fastrsc.world.config.ConfSettings;
import java.util.SplittableRandom;
import org.junit.jupiter.api.Test;

/**
 * What a shop packet costs: a stackable bought or sold in any amount counts the stock a fixed number of times, and
 * works out a price only where it changes, at the prices upstream adds up one by one (InterfaceShopHandler.java:101-118,
 * :268-280). Runs only with {@code -Dfastrsc.dataRoot}.
 */
class ShopCostTest {

    private static final int COINS = 10;
    private static final int BRONZE_ARROWS = 11;

    /** A player of a 235 client, which draws every item a shop here holds. */
    private static Player player(GameWorld world, String name, int index, int x, int y) {
        Player p = TestWorld.player(world, name, index, x, y);
        p.profile = fastrsc.server.protocol.ClientProfile.of(235, fastrsc.server.protocol.ClientProfile.LoginLimits.NONE, false);
        return p;
    }

    private static Shops shops(GameWorld world) {
        Settings settings = Settings.read(ConfSettings.empty(), world.config.game().gameTick(), true);
        return new PlayerTick(world, settings, new WorldEntry(world, new ViewUpdater(world)), i -> null, p -> true, p -> {})
                .packets()
                .shops();
    }

    private static long carried(Player p, int id) {
        long n = 0;
        for (Item i : p.inventory) {
            if (i.id == id && !i.noted) {
                n += i.amount;
            }
        }
        return n;
    }

    /** Upstream's sum, one unit at a time: the buy modifier plus the clamped stock offset, at least 10, per unit. */
    private static long upstreamSpend(Shop s, int count, int base, int defaultPrice, int units) {
        long total = 0;
        for (int i = 0; i < units; i++) {
            int offset = Math.max(-100, Math.min(100, s.priceModifier * (base - (count - i))));
            total += (Math.max(10, s.buyModifier + offset) * defaultPrice) / 100;
        }
        return total;
    }

    @Test
    void a_stackable_bought_and_sold_by_the_tens_of_thousands_counts_the_stock_a_few_times() throws Exception {
        GameWorld world = TestWorld.of("uranium.conf");
        Shops shops = shops(world);
        Player buyer = player(world, "buyer", 1, 120, 648);
        buyer.inventory.add(new Item(COINS, 2_000_000_000, false, false));
        Shop shop = new Shop(true, 15000, 100, 60, 1, new Shop.Stock(BRONZE_ARROWS, 60_000));
        shops.setAccessingShop(buyer, shop);
        int price = world.image.definitions().item(BRONZE_ARROWS).defaultPrice();

        long reads = shop.stockReads;
        shops.handle(buyer, new Inbound.Shop(Inbound.Op.SHOP_BUY, BRONZE_ARROWS, 0, 0, 50_000));
        assertEquals(50_000, carried(buyer, BRONZE_ARROWS));
        assertEquals(10_000, shop.getItemCount(BRONZE_ARROWS));
        assertEquals(2_000_000_000L - upstreamSpend(shop, 60_000, 60_000, price, 50_000), carried(buyer, COINS));
        assertTrue(shop.stockReads - reads <= 12, "stock counted " + (shop.stockReads - reads) + " times for 50,000 bought");

        reads = shop.stockReads;
        shops.handle(buyer, new Inbound.Shop(Inbound.Op.SHOP_SELL, BRONZE_ARROWS, 0, 0, 50_000));
        assertEquals(0, carried(buyer, BRONZE_ARROWS));
        assertEquals(60_000, shop.getItemCount(BRONZE_ARROWS));
        assertTrue(shop.stockReads - reads <= 12, "stock counted " + (shop.stockReads - reads) + " times for 50,000 sold");
    }

    @Test
    void a_whole_stack_bought_and_sold_works_out_a_price_only_where_it_moves() throws Exception {
        GameWorld world = TestWorld.of("uranium.conf");
        Shops shops = shops(world);
        Player buyer = player(world, "buyer", 1, 120, 648);
        buyer.inventory.add(new Item(COINS, 2_000_000_000, false, false));
        Shop shop = new Shop(true, 15000, 100, 60, 1, new Shop.Stock(BRONZE_ARROWS, 0));
        shop.addShopItem(BRONZE_ARROWS, 65_535);
        shops.setAccessingShop(buyer, shop);

        long reads = shop.priceReads;
        shops.handle(buyer, new Inbound.Shop(Inbound.Op.SHOP_BUY, BRONZE_ARROWS, 0, 0, 65_535));
        assertEquals(65_535, carried(buyer, BRONZE_ARROWS));
        // Each unit a step of the offset while it is inside its clamp (priceModifier 1: 200 of them), then one run.
        assertTrue(shop.priceReads - reads <= 3 * 205, "priced " + (shop.priceReads - reads) + " times for 65,535 bought");

        reads = shop.priceReads;
        shops.handle(buyer, new Inbound.Shop(Inbound.Op.SHOP_SELL, BRONZE_ARROWS, 0, 0, 65_535));
        assertEquals(0, carried(buyer, BRONZE_ARROWS));
        assertTrue(shop.priceReads - reads <= 2 * 205, "priced " + (shop.priceReads - reads) + " times for 65,535 sold");
    }

    /** Upstream's buy, one unit at a time: what is bought, for how many coins, until the stock or the coins run out. */
    private static long[] upstreamBuy(Shop s, Shop.Pricing pr, int defaultPrice, int amount, int coins) {
        int spent = 0;
        int bought = 0;
        for (int i = 0; i < amount; i++) {
            if (pr.count() - i < 0) {
                break;
            }
            int price = s.buyPrice(pr, defaultPrice, i, false);
            if (coins - spent < price) {
                break;
            }
            spent += price;
            bought++;
        }
        return new long[] {bought, spent};
    }

    /** Upstream's sell, one unit at a time: the coins for {@code amount}. */
    private static int upstreamSell(Shop s, Shop.Pricing pr, int defaultPrice, int amount) {
        int got = 0;
        for (int i = 1; i <= amount; i++) {
            got += s.sellPrice(pr, defaultPrice, i, false);
        }
        return got;
    }

    @Test
    void runs_of_one_price_buy_and_sell_what_upstream_does_unit_by_unit() throws Exception {
        GameWorld world = TestWorld.of("uranium.conf");
        Shops shops = shops(world);
        int price = world.image.definitions().item(BRONZE_ARROWS).defaultPrice();
        SplittableRandom r = new SplittableRandom(7);
        for (int round = 0; round < 400; round++) {
            Player p = player(world, "p" + round, 1 + round % 1000, 120, 648);
            int coins = r.nextInt(4) == 0 ? r.nextInt(5_000) : r.nextInt(2_000_000_000);
            p.inventory.add(new Item(COINS, coins, false, false));
            int base = r.nextInt(3) == 0 ? 0 : r.nextInt(70_000);
            int held = r.nextInt(65_536);
            Shop shop = new Shop(true, 15000, r.nextInt(250), r.nextInt(250), r.nextInt(4), new Shop.Stock(BRONZE_ARROWS, base));
            shop.removeShopItem(BRONZE_ARROWS, base);
            shop.addShopItem(BRONZE_ARROWS, held);
            shops.setAccessingShop(p, shop);
            int want = 1 + r.nextInt(65_535);

            long[] expect = upstreamBuy(shop, shop.pricing(BRONZE_ARROWS), price, Math.min(want, held), coins);
            shops.handle(p, new Inbound.Shop(Inbound.Op.SHOP_BUY, BRONZE_ARROWS, 0, 0, want));
            String at = "round " + round + ": base " + base + ", held " + held + ", rates " + shop.buyModifier + "/"
                    + shop.sellModifier + "/" + shop.priceModifier + ", coins " + coins + ", want " + want;
            assertEquals(expect[0], carried(p, BRONZE_ARROWS), at);
            assertEquals(coins - expect[1], carried(p, COINS), at);

            int sell = (int) Math.min(carried(p, BRONZE_ARROWS), 1 + r.nextInt(65_535));
            if (sell > 0 && shop.canHoldItem(BRONZE_ARROWS)) {
                Shop.Pricing pr = shop.pricing(BRONZE_ARROWS);
                int room = 65_535 - pr.count();
                int sold = Math.min(sell, room);
                long before = carried(p, COINS);
                int got = sold > 0 ? upstreamSell(shop, pr, price, sold) : 0;
                shops.handle(p, new Inbound.Shop(Inbound.Op.SHOP_SELL, BRONZE_ARROWS, 0, 0, sell));
                assertEquals(before + got, carried(p, COINS), at + ", sell " + sell);
            }
            shops.setAccessingShop(p, null);
        }
    }
}
