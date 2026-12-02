package fastrsc.server;

import static org.junit.jupiter.api.Assertions.assertNotNull;
import static org.junit.jupiter.api.Assertions.assertNull;

import fastrsc.server.model.GameWorld;
import fastrsc.server.model.Shop;
import fastrsc.server.model.player.Item;
import fastrsc.server.model.player.Player;
import java.nio.ByteBuffer;
import java.nio.file.Path;
import java.util.Map;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

/**
 * A bow's attack on a player in the wilderness: as the walk-to action reaches the victim, its trade, menu, bank and shop
 * are closed (AttackHandler.java:144-157), the shop through {@code resetShop} (Player.java:2690-2696). On a live Uranium
 * world over sockets; runs only with {@code -Dfastrsc.dataRoot}.
 */
@SuppressWarnings("try")
class RangedShopLiveTest {

    private static final int SHORTBOW = 189;
    private static final int BRONZE_ARROWS = 11;
    /** The custom client's {@code PLAYER_ATTACK}: the victim's server index. */
    private static final int PLAYER_ATTACK = 171;

    @Test
    void aShotClosesTheVictimsShop(@TempDir Path dir) throws Exception {
        try (LiveWorld live = LiveWorld.boot(dir, "uranium.conf", Map.of(), new LiveWorld.Character("archer", 10, 120, 648),
                new LiveWorld.Character("shopper", 10, 121, 648));
                LiveWorld.Client archer = live.logIn("archer");
                LiveWorld.Client shopper = live.logIn("shopper")) {
            live.ticks(2);
            int victim = live.call(() -> {
                GameWorld world = live.server.world();
                Player a = live.server.online("archer");
                Player v = live.server.online("shopper");
                int[] at = wildTiles(world);
                a.x = at[0];
                a.y = at[1];
                v.x = at[0] + 2;
                v.y = at[1];
                world.regions.moved(a);
                world.regions.moved(v);
                a.inventory.add(new Item(SHORTBOW, 1, false, true));
                a.inventory.add(new Item(BRONZE_ARROWS, 50, false, false));
                Shop shop = new Shop(false, 1000, 100, 60, 2);
                shop.addPlayer(v);
                v.shop = shop;
                return v.index;
            });
            live.ticks(3);
            archer.send(PLAYER_ATTACK, ByteBuffer.allocate(2).putShort((short) victim).array());
            LiveWorld.waitFor(() -> live.<Boolean>of("archer", a -> a.ranging()), "the archer shooting:\n" + live.log());
            assertNotNull(live.online("shopper"));
            assertNull(live.<Shop>of("shopper", v -> v.shop), "the victim's shop closed");
        }
    }

    /** Two free tiles two apart on one row at wilderness level 5 or more, the first's x and y. */
    private static int[] wildTiles(GameWorld world) {
        for (int y = 380; y < 410; y++) {
            for (int x = 200; x < 300; x++) {
                if (fastrsc.server.npc.NpcAi.wildernessLevel(x, y) >= 5 && world.traversalMask(x, y) == 0
                        && world.traversalMask(x + 1, y) == 0 && world.traversalMask(x + 2, y) == 0) {
                    return new int[] {x, y};
                }
            }
        }
        throw new AssertionError("no free tiles in the wilderness");
    }
}
