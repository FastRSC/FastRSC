package fastrsc.server.player;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertTrue;

import fastrsc.server.TestWorld;
import fastrsc.server.login.WorldEntry;
import fastrsc.server.model.GameWorld;
import fastrsc.server.model.GroundItem;
import fastrsc.server.model.player.Item;
import fastrsc.server.model.player.Player;
import fastrsc.server.protocol.ClientProfile;
import fastrsc.server.view.ViewUpdater;
import java.nio.charset.StandardCharsets;
import java.util.ArrayList;
import java.util.List;
import java.util.Map;
import org.junit.jupiter.api.Test;

/**
 * An item the engine adds to an inventory with no slot for it drops at the player's feet, the player's own
 * (Inventory.java:154-164). Runs only with {@code -Dfastrsc.dataRoot}.
 */
class FullInventoryAddTest {

    private static final int COINS = 10;
    private static final int BRONZE_PICKAXE = 156;
    private static final String LINE = "Your Inventory is full, the Coins drops to the ground!";

    @Test
    void theItemDropsAtThePlayersFeet() throws Exception {
        GameWorld world = TestWorld.of("uranium.conf");
        Items items = new Items(world, new WorldEntry(world, new ViewUpdater(world)));
        Player p = full(world);

        assertFalse(items.inventoryAdd(p, COINS, 50, false, true), "not added");
        assertEquals(Player.INVENTORY_SIZE, p.inventory.size());
        assertTrue(p.inventory.stream().noneMatch(i -> i.id == COINS), "no coins carried");
        List<GroundItem> dropped = at(world, p.x, p.y);
        assertEquals(1, dropped.size(), "one item on the player's tile");
        GroundItem g = dropped.get(0);
        assertEquals(COINS, g.id);
        assertEquals(50, g.amount);
        assertEquals(p.usernameHash, g.owner, "the player's own");
        assertFalse(g.npcDrop);
        assertEquals(0, p.out.take().length, "nothing sent where the conf has no line");
    }

    @Test
    void thePlayerIsToldWhereTheConfSaysSo() throws Exception {
        GameWorld world = TestWorld.of("uranium.conf", Map.of("message_full_inventory", "true"));
        Items items = new Items(world, new WorldEntry(world, new ViewUpdater(world)));
        Player p = full(world);

        assertFalse(items.inventoryAdd(p, COINS, 50, false, true));
        String sent = new String(p.out.take(), StandardCharsets.ISO_8859_1);
        assertTrue(sent.contains(LINE), sent);
        assertEquals(1, at(world, p.x, p.y).size());
    }

    private static Player full(GameWorld world) {
        Player p = TestWorld.player(world, "packed", 1, 120, 648);
        p.profile = ClientProfile.of(10010, new ClientProfile.LoginLimits(5000, 5000, 5000, 5000, 5000, 100, false), false);
        for (int i = 0; i < Player.INVENTORY_SIZE; i++) {
            p.inventory.add(new Item(BRONZE_PICKAXE, 1, false, false));
        }
        return p;
    }

    private static List<GroundItem> at(GameWorld world, int x, int y) {
        List<GroundItem> out = new ArrayList<>();
        world.ground.forEachTile((tile, list) -> {
            for (GroundItem g : list) {
                if (g.x == x && g.y == y) {
                    out.add(g);
                }
            }
        });
        return out;
    }
}
