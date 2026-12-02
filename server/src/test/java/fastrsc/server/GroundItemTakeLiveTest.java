package fastrsc.server;

import static org.junit.jupiter.api.Assertions.assertNotNull;
import static org.junit.jupiter.api.Assertions.assertTrue;

import fastrsc.server.model.GameWorld;
import fastrsc.server.model.GroundItem;
import fastrsc.server.model.player.Player;
import fastrsc.world.spawn.SceneryLoc;
import java.nio.ByteBuffer;
import java.nio.file.Path;
import java.util.Map;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

/**
 * A ground item just over a region's west edge, beside the player, is found in its own region, a
 * deliberate deviation (design §2, U33): taken, where upstream looks in the taker's region (GroundItemTake.java:65),
 * and used on, where upstream looks in the user's (ItemUseOnGroundItem.java:48, :67). On a live world over sockets;
 * runs only with {@code -Dfastrsc.dataRoot}.
 */
class GroundItemTakeLiveTest {

    /** {@code ItemId.COINS}. */
    private static final int COINS = 10;
    /** {@code ItemId.BONES}. */
    private static final int BONES = 20;
    /** Each tile's wall bits (TileValue.traversalMask). */
    private static final int WALLS = 15;

    /** On scenery: the walk stops a tile short of it (GroundItemTake.java:50), so the taker stays in the other region. */
    @Test
    void anItemOverTheRegionEdgeIsTaken(@TempDir Path dir) throws Exception {
        try (LiveWorld live = LiveWorld.boot(dir, "uranium.conf", Map.of(), new LiveWorld.Character("taker", 10, 120, 648));
                LiveWorld.Client client = live.logIn("taker")) {
            int[] at = live.call(() -> {
                GameWorld world = live.server.world();
                for (SceneryLoc o : world.image.spawns().scenery()) {
                    var def = world.image.definitions().scenery(o.id());
                    if (o.type() == 0 && o.x() % 48 == 0 && o.y() < 944 && def.width() == 1 && def.height() == 1
                            && (world.traversalMask(o.x(), o.y()) & WALLS) == 0 && world.traversalMask(o.x() - 1, o.y()) == 0) {
                        Player p = world.onlinePlayer.apply(fastrsc.server.login.Logins.usernameToHash("taker"));
                        p.x = o.x() - 1;
                        p.y = o.y();
                        world.regions.moved(p);
                        GroundItem g = new GroundItem(COINS, 5, false, p.usernameHash, world.gameTime(), o.x(), o.y(), null);
                        world.ground.add(g);
                        world.regions.add(g);
                        return new int[] {o.x(), o.y()};
                    }
                }
                return null;
            });
            assertNotNull(at, "scenery on a region's west edge with a free tile beside it");
            assertTrue(live.call(() -> live.server.world().regions.items(fastrsc.server.model.Regions.regionOf(at[0], at[1])).stream()
                    .anyMatch(g -> g.x == at[0] && g.y == at[1] && g.id == COINS)), "placed");
            live.ticks(2);
            client.send(247, ByteBuffer.allocate(6).putShort((short) at[0]).putShort((short) at[1]).putShort((short) COINS).array());
            LiveWorld.waitFor(() -> live.of("taker", p -> p.inventory.stream().anyMatch(i -> i.id == COINS)),
                    "the coins taken from " + at[0] + ", " + at[1]);
            assertTrue(live.call(() -> live.server.world().regions.items(fastrsc.server.model.Regions.regionOf(at[0], at[1])).stream()
                    .noneMatch(g -> g.x == at[0] && g.y == at[1] && g.id == COINS)), "off the ground");
        }
    }

    /**
     * An item used on a ground item just over a region's west edge, from the tile beside it, reaches the use, a
     * deliberate deviation (design §2, U33): both lookups look in the item's own region, where upstream looks in the
     * player's (ItemUseOnGroundItem.java:48, :67) and gives up as for an item that is not there. Coins on bones reach
     * {@code Default}'s "Nothing interesting happens".
     */
    @Test
    void anItemOverTheRegionEdgeIsUsedOn(@TempDir Path dir) throws Exception {
        try (LiveWorld live = LiveWorld.boot(dir, "uranium.conf", Map.of(), new LiveWorld.Character("user", 10, 120, 648));
                LiveWorld.Client client = live.logIn("user")) {
            int[] at = live.call(() -> {
                GameWorld world = live.server.world();
                for (int y = 600; y < 700; y++) {
                    int x = 144;
                    if (world.traversalMask(x, y) == 0 && world.traversalMask(x - 1, y) == 0 && world.regions.npcAt(x, y) == null
                            && world.regions.npcAt(x - 1, y) == null) {
                        Player p = world.onlinePlayer.apply(fastrsc.server.login.Logins.usernameToHash("user"));
                        p.x = x - 1;
                        p.y = y;
                        world.regions.moved(p);
                        p.inventory.add(new fastrsc.server.model.player.Item(COINS, 1, false, false));
                        GroundItem g = new GroundItem(BONES, 1, false, p.usernameHash, world.gameTime(), x, y, null);
                        world.ground.add(g);
                        world.regions.add(g);
                        return new int[] {x, y};
                    }
                }
                return null;
            });
            assertNotNull(at, "two open tiles either side of a region's west edge");
            live.ticks(2);
            int slot = live.of("user", p -> p.inventory.size() - 1);
            client.send(53, ByteBuffer.allocate(8).putShort((short) at[0]).putShort((short) at[1]).putShort((short) slot)
                    .putShort((short) BONES).array());
            LiveWorld.waitFor(() -> client.text().contains("Nothing interesting happens"), "the coins used on the bones at " + at[0] + ", "
                    + at[1]);
        }
    }
}
