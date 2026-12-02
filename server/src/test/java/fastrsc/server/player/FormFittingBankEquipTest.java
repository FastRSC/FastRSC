package fastrsc.server.player;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertNull;
import static org.junit.jupiter.api.Assertions.assertTrue;

import fastrsc.server.Settings;
import fastrsc.server.TestWorld;
import fastrsc.server.login.WorldEntry;
import fastrsc.server.model.GameWorld;
import fastrsc.server.model.player.Item;
import fastrsc.server.model.player.Player;
import fastrsc.server.protocol.ClientProfile;
import fastrsc.server.view.ViewUpdater;
import fastrsc.world.config.ConfSettings;
import org.junit.jupiter.api.Test;

/**
 * With form-fitting chainmail (Coleslaw, Cabbage) a woman equipping a chain body from the bank has it swapped for its
 * top first: one body taken from the bank, one top added, the top then equipped (Equipment.java:300-322). The add's
 * answer is dropped (:316-317), so with a full bank whose stack of bodies holds more than one, the add of the top finds
 * no slot, the body taken is lost and the equip finds no top to wear (:468-473). Refused before the swap here, nothing
 * taken: a deliberate deviation (design §2, U176). Runs only with {@code -Dfastrsc.dataRoot}.
 */
class FormFittingBankEquipTest {

    private static final int BRONZE_CHAIN_BODY = 113;
    private static final int BRONZE_CHAIN_TOP = 1530;

    private static Items items(GameWorld world) {
        Settings settings = Settings.read(ConfSettings.empty(), world.config.game().gameTick(), true);
        return new PlayerTick(world, settings, new WorldEntry(world, new ViewUpdater(world)), i -> null, p -> true, p -> {})
                .packets().items();
    }

    /** A woman on Coleslaw with two bronze chain bodies in one bank stack, the bank {@code free} slots short of full. */
    private static Player banker(GameWorld world, Items items, int free) {
        Player p = TestWorld.player(world, "wearer", 1, 120, 648);
        p.profile = ClientProfile.of(10010, new ClientProfile.LoginLimits(1289, 793, 1188, 213, 400, 13, false), false);
        p.male = false;
        p.bank.add(new Item(BRONZE_CHAIN_BODY, 2, false, false));
        for (int id = 1; p.bank.size() < items.maxBankSize() - free; id++) {
            if (id != BRONZE_CHAIN_BODY && id != BRONZE_CHAIN_TOP && items.def(id) != null) {
                p.bank.add(new Item(id, 1, false, false));
            }
        }
        return p;
    }

    private static int banked(Player p, int id) {
        return p.bank.stream().filter(i -> i.id == id).mapToInt(i -> i.amount).sum();
    }

    @Test
    void aFullBankRefusesTheSwapAndKeepsBothBodies() throws Exception {
        GameWorld world = TestWorld.of("rsccoleslaw.conf");
        Items items = items(world);
        Player p = banker(world, items, 0);

        assertFalse(items.equip(p, new Item(BRONZE_CHAIN_BODY, 1, false, false), Items.Source.BANK, true, false), "refused");

        assertEquals(2, banked(p, BRONZE_CHAIN_BODY), "both bodies still banked");
        assertEquals(0, banked(p, BRONZE_CHAIN_TOP), "no top made");
        assertNull(p.equipment[items.def(BRONZE_CHAIN_TOP).wornItemIndex()], "nothing worn");
    }

    @Test
    void aBankWithRoomSwapsTheBodyAndWearsTheTop() throws Exception {
        GameWorld world = TestWorld.of("rsccoleslaw.conf");
        Items items = items(world);
        Player p = banker(world, items, 1);

        assertTrue(items.equip(p, new Item(BRONZE_CHAIN_BODY, 1, false, false), Items.Source.BANK, true, false), "equipped");

        assertEquals(1, banked(p, BRONZE_CHAIN_BODY), "one body left in the bank");
        assertEquals(0, banked(p, BRONZE_CHAIN_TOP), "the top made is the one worn");
        assertEquals(BRONZE_CHAIN_TOP, p.equipment[items.def(BRONZE_CHAIN_TOP).wornItemIndex()].id, "the top worn");
    }
}
