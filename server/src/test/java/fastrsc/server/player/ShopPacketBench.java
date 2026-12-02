package fastrsc.server.player;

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
import org.junit.jupiter.api.Tag;
import org.junit.jupiter.api.Test;

/**
 * What the game thread spends on one shop packet: a stackable bought and sold back by the tens of thousands, and
 * 29 unstackables sold, a stock change each, before a crowd of viewers. Prints microseconds a packet. Runs only with
 * {@code -Dfastrsc.dataRoot}.
 */
@Tag("soak")
class ShopPacketBench {

    private static final int COINS = 10;
    private static final int BRONZE_ARROWS = 11;
    private static final int IRON_MACE = 0;

    /** A player of a 235 client, which draws every item a shop here holds. */
    private static Player player(GameWorld world, String name, int index, int x, int y) {
        Player p = TestWorld.player(world, name, index, x, y);
        p.profile = fastrsc.server.protocol.ClientProfile.of(235, fastrsc.server.protocol.ClientProfile.LoginLimits.NONE, false);
        return p;
    }

    @Test
    void packets() throws Exception {
        GameWorld world = TestWorld.of("uranium.conf");
        Settings settings = Settings.read(ConfSettings.empty(), world.config.game().gameTick(), true);
        Shops shops = new PlayerTick(world, settings, new WorldEntry(world, new ViewUpdater(world)), i -> null, p -> true, p -> {})
                .packets()
                .shops();
        Player trader = player(world, "trader", 1, 120, 648);
        trader.inventory.add(new Item(COINS, 2_000_000_000, false, false));
        Shop arrows = new Shop(true, 15000, 100, 60, 1, new Shop.Stock(BRONZE_ARROWS, 60_000));
        shops.setAccessingShop(trader, arrows);
        for (int round = 0; round < 15; round++) {
            long t0 = System.nanoTime();
            for (int k = 0; k < 20; k++) {
                shops.handle(trader, new Inbound.Shop(Inbound.Op.SHOP_BUY, BRONZE_ARROWS, 0, 0, 50_000));
                shops.handle(trader, new Inbound.Shop(Inbound.Op.SHOP_SELL, BRONZE_ARROWS, 0, 0, 50_000));
                trader.out.discard();
            }
            long t1 = System.nanoTime();
            System.out.printf("round %d: 50,000 arrows bought then sold: %.0f us a packet%n", round, (t1 - t0) / 40.0 / 1000);
        }

        Player seller = player(world, "seller", 2, 120, 648);
        Shop general = new Shop(true, 15000, 100, 60, 1);
        shops.setAccessingShop(seller, general);
        Player[] watchers = new Player[30];
        for (int i = 0; i < watchers.length; i++) {
            watchers[i] = player(world, "watcher" + i, 3 + i, 121, 648);
            shops.setAccessingShop(watchers[i], general);
        }
        for (int round = 0; round < 15; round++) {
            long spent = 0;
            for (int k = 0; k < 20; k++) {
                for (int i = 0; i < 29; i++) {
                    seller.inventory.add(new Item(IRON_MACE, 1, false, false));
                }
                long t0 = System.nanoTime();
                shops.handle(seller, new Inbound.Shop(Inbound.Op.SHOP_SELL, IRON_MACE, 0, 0, 29));
                spent += System.nanoTime() - t0;
                general.removeShopItem(IRON_MACE, 29);
                seller.out.discard();
                for (Player w : watchers) {
                    w.out.discard();
                }
            }
            System.out.printf("round %d: 29 maces sold before 30 viewers: %.0f us a packet%n", round, spent / 20.0 / 1000);
        }
    }
}
