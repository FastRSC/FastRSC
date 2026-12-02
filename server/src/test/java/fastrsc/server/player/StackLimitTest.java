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
import java.util.ArrayList;
import java.util.List;
import org.junit.jupiter.api.Test;

/**
 * A stack at 2^31-1: an add that passes it fills the stack and opens a second with the rest, in the inventory
 * (Inventory.java:194-224) and the bank (Bank.java:110-129); a removal of more than the last slot holds goes on through
 * the earlier ones (Inventory.java:251-333). Runs only with {@code -Dfastrsc.dataRoot}.
 */
class StackLimitTest {

    private static final int COINS = 10;
    private static final int PICKAXE = 156;
    private static final int MAX = Integer.MAX_VALUE;

    @Test
    void anInventoryAddPastTheLimitOpensASecondStack() throws Exception {
        GameWorld world = TestWorld.of("uranium.conf");
        Items items = items(world);
        Player p = player(world);
        p.inventory.add(new Item(COINS, MAX - 100, false, false));

        assertTrue(items.inventoryAdd(p, COINS, 250, false, false));
        assertEquals(2, p.inventory.size());
        assertEquals(MAX, p.inventory.get(0).amount, "the first stack is full");
        assertEquals(150, p.inventory.get(1).amount, "the rest in a second");
        assertTrue(p.out.take().length > 0, "both slots are sent though the add does not send (Inventory.java:221-223)");

        assertTrue(items.inventoryAdd(p, COINS, 50, false, true));
        assertEquals(200, p.inventory.get(1).amount, "a full stack is passed over");
        assertEquals(2, p.inventory.size());
    }

    /**
     * Upstream drops the rest and leaves the first stack as it was (Inventory.java:201-211), so the 100 that would
     * have filled it are lost: a deliberate deviation (design §2, U164) fills it.
     */
    @Test
    void withNoSlotForASecondStackTheFirstIsFilledAndTheRestDrops() throws Exception {
        GameWorld world = TestWorld.of("uranium.conf");
        Items items = items(world);
        Player p = player(world);
        p.inventory.add(new Item(COINS, MAX - 100, false, false));
        while (p.inventory.size() < Player.INVENTORY_SIZE) {
            p.inventory.add(new Item(PICKAXE, 1, false, false));
        }

        assertFalse(items.inventoryAdd(p, COINS, 250, false, true), "answered as the add that dropped");
        assertEquals(MAX, p.inventory.get(0).amount, "the first stack is filled");
        assertEquals(Player.INVENTORY_SIZE, p.inventory.size());
        List<GroundItem> dropped = at(world, p.x, p.y);
        assertEquals(1, dropped.size());
        assertEquals(COINS, dropped.get(0).id);
        assertEquals(150, dropped.get(0).amount, "the rest at the player's feet: nothing lost");
        assertEquals(p.usernameHash, dropped.get(0).owner, "the player's own");
    }

    /**
     * Upstream makes the second stack without the note (Inventory.java:199), an unstackable item with an amount:
     * a deliberate deviation (design §2, U164) keeps it noted, in a slot and on the ground.
     */
    @Test
    void theRestOfANotedStackStaysNoted() throws Exception {
        GameWorld world = TestWorld.of("uranium.conf");
        Items items = items(world);
        Player p = player(world);
        p.inventory.add(new Item(PICKAXE, MAX - 100, true, false));

        assertTrue(items.inventoryAdd(p, PICKAXE, 250, true, true));
        assertEquals(2, p.inventory.size());
        assertEquals(MAX, p.inventory.get(0).amount);
        assertEquals(150, p.inventory.get(1).amount);
        assertTrue(p.inventory.get(1).noted, "the second stack is noted");

        Player full = player(world);
        full.x = 121;
        full.inventory.add(new Item(PICKAXE, MAX - 100, true, false));
        while (full.inventory.size() < Player.INVENTORY_SIZE) {
            full.inventory.add(new Item(COINS + 1, 1, false, false));
        }
        assertFalse(items.inventoryAdd(full, PICKAXE, 250, true, true));
        List<GroundItem> dropped = at(world, full.x, full.y);
        assertEquals(1, dropped.size());
        assertTrue(dropped.get(0).noted, "the dropped rest is noted");
        assertEquals(150, dropped.get(0).amount);
        assertEquals(MAX, full.inventory.get(0).amount);
    }

    @Test
    void aBankAddPastTheLimitOpensASecondStack() throws Exception {
        GameWorld world = TestWorld.of("uranium.conf");
        Items items = items(world);
        Player p = player(world);
        p.bank.add(new Item(COINS, MAX - 100, false, false));

        assertTrue(items.bankAdd(p, COINS, 250, false));
        assertEquals(2, p.bank.size());
        assertEquals(MAX, p.bank.get(0).amount);
        assertEquals(150, p.bank.get(1).amount);
        assertEquals(0, p.out.take().length, "unsent when the add does not send");
    }

    @Test
    void aRemovalGoesOnThroughTheEarlierStacks() throws Exception {
        GameWorld world = TestWorld.of("uranium.conf");
        Items items = items(world);
        Player p = player(world);
        p.inventory.add(new Item(COINS, MAX, false, false));
        p.inventory.add(new Item(PICKAXE, 1, false, false));
        p.inventory.add(new Item(COINS, 150, false, false));

        assertTrue(items.carriedRemove(p, COINS, 400, false, true));
        assertEquals(2, p.inventory.size(), "the last stack is gone");
        assertEquals(MAX - 250, p.inventory.get(0).amount, "the rest came off the first");
        assertEquals(PICKAXE, p.inventory.get(1).id);
    }

    @Test
    void aRemovalOfSeveralSingleItemsTakesThemFromTheLastDown() throws Exception {
        GameWorld world = TestWorld.of("uranium.conf");
        Items items = items(world);
        Player p = player(world);
        for (int i = 0; i < 4; i++) {
            p.inventory.add(new Item(PICKAXE, 1, false, false));
        }
        p.inventory.add(1, new Item(COINS, 5, false, false));

        assertTrue(items.carriedRemove(p, PICKAXE, 3, false, true));
        assertEquals(2, p.inventory.size());
        assertEquals(PICKAXE, p.inventory.get(0).id, "the first is kept");
        assertEquals(COINS, p.inventory.get(1).id);
        assertFalse(items.carriedRemove(p, PICKAXE, 2, false, true), "more than is held");
        assertEquals(2, p.inventory.size(), "takes nothing");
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

    private static Items items(GameWorld world) {
        return new Items(world, new WorldEntry(world, new ViewUpdater(world)));
    }

    private static Player player(GameWorld world) {
        Player p = TestWorld.player(world, "rich", 1, 120, 648);
        p.profile = ClientProfile.of(10010, new ClientProfile.LoginLimits(5000, 5000, 5000, 5000, 5000, 100, false), false);
        return p;
    }
}
