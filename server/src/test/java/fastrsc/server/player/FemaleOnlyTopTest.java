package fastrsc.server.player;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertNull;
import static org.junit.jupiter.api.Assertions.assertTrue;

import fastrsc.server.TestWorld;
import fastrsc.server.login.WorldEntry;
import fastrsc.server.model.GameWorld;
import fastrsc.server.model.player.Item;
import fastrsc.server.model.player.Player;
import fastrsc.server.protocol.ClientProfile;
import fastrsc.server.protocol.Inbound;
import fastrsc.server.view.ViewUpdater;
import fastrsc.world.defs.ItemDef;
import org.junit.jupiter.api.Test;

/**
 * A woman made a man at the appearance screen has her female-only top taken off, and the change goes on
 * (PlayerAppearanceUpdater.java:68-95). Runs only with {@code -Dfastrsc.dataRoot}.
 */
class FemaleOnlyTopTest {

    private static final int PICKAXE = 156;
    /** A man of the first head and body, every colour the first. */
    private static final Inbound.PlayerAppearance MALE =
            new Inbound.PlayerAppearance(Inbound.Op.PLAYER_APPEARANCE_CHANGE, 1, 0, 1, 2, 3, 4, 5, 0, -1, -1, -1, -1);

    @Test
    void withoutTheEquipmentTabTheWieldedTopIsUnwielded() throws Exception {
        GameWorld world = TestWorld.of("uranium.conf");
        Items items = new Items(world, new WorldEntry(world, new ViewUpdater(world)));
        Player p = woman(world);
        int top = femaleOnlyTop(world);
        p.inventory.add(new Item(PICKAXE, 1, false, false));
        Item worn = new Item(top, 1, false, true);
        p.inventory.add(worn);

        new NewPlayer(world, new WorldEntry(world, new ViewUpdater(world)), items).appearance(p, MALE);

        assertFalse(worn.wielded, "the top is taken off");
        assertEquals(2, p.inventory.size(), "and stays carried");
        assertChanged(p);
    }

    @Test
    void onTheEquipmentTabTheTopGoesToTheInventory() throws Exception {
        GameWorld world = TestWorld.of("rsccabbage.conf");
        Items items = new Items(world, new WorldEntry(world, new ViewUpdater(world)));
        Player p = woman(world);
        int top = femaleOnlyTop(world);
        p.equipment[1] = new Item(top, 1, false, true);

        new NewPlayer(world, new WorldEntry(world, new ViewUpdater(world)), items).appearance(p, MALE);

        assertNull(p.equipment[1], "the body slot is empty");
        assertEquals(1, p.inventory.size());
        assertEquals(top, p.inventory.get(0).id, "the top is carried");
        assertFalse(p.inventory.get(0).wielded);
        assertChanged(p);
    }

    @Test
    void withAFullInventoryTheTopGoesToTheBank() throws Exception {
        GameWorld world = TestWorld.of("rsccabbage.conf");
        Items items = new Items(world, new WorldEntry(world, new ViewUpdater(world)));
        Player p = woman(world);
        int top = femaleOnlyTop(world);
        p.equipment[1] = new Item(top, 1, false, true);
        for (int i = 0; i < Player.INVENTORY_SIZE; i++) {
            p.inventory.add(new Item(PICKAXE, 1, false, false));
        }

        new NewPlayer(world, new WorldEntry(world, new ViewUpdater(world)), items).appearance(p, MALE);

        assertNull(p.equipment[1], "the body slot is empty");
        assertEquals(Player.INVENTORY_SIZE, p.inventory.size());
        assertEquals(1, p.bank.size());
        assertEquals(top, p.bank.get(0).id, "the top is banked");
        assertChanged(p);
    }

    private static void assertChanged(Player p) {
        assertTrue(p.male, "a man");
        assertFalse(p.changingAppearance, "the screen is closed");
        assertEquals(3, p.hairColour);
        assertEquals(4, p.topColour);
        assertEquals(5, p.trouserColour);
    }

    private static Player woman(GameWorld world) {
        Player p = TestWorld.player(world, "changer", 1, 120, 648);
        p.profile = ClientProfile.of(10010, new ClientProfile.LoginLimits(5000, 5000, 5000, 5000, 5000, 100, false), false);
        p.male = false;
        p.changingAppearance = true;
        p.lastLogin = 1;
        return p;
    }

    private static int femaleOnlyTop(GameWorld world) {
        for (int id = 0; id < 2000; id++) {
            ItemDef d = world.image.definitions().item(id);
            if (d != null && d.isFemaleOnly() && d.isWearable() && d.wornItemIndex() == 1) {
                return id;
            }
        }
        throw new AssertionError("no female-only top among the items");
    }
}
