package fastrsc.server.player;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertSame;

import fastrsc.server.Settings;
import fastrsc.server.TestWorld;
import fastrsc.server.login.WorldEntry;
import fastrsc.server.model.GameWorld;
import fastrsc.server.model.Regions;
import fastrsc.server.model.player.Item;
import fastrsc.server.model.player.Player;
import fastrsc.server.protocol.ClientProfile;
import fastrsc.server.protocol.Inbound;
import fastrsc.server.view.ViewUpdater;
import fastrsc.world.config.ConfSettings;
import java.util.Arrays;
import java.util.Objects;
import org.junit.jupiter.api.Test;

/**
 * An unequip from the equipment tab whose removal finds nothing gives nothing: {@code Equipment.unequipItem} answers false
 * when {@code remove} answers -1 (Equipment.java:214, :241), and {@code remove} looks for the worn item by its item id
 * (:118-125), which every equip makes anew (:93-97). A remove request names the item worn when the packet came
 * (ItemUnequip.java:31-89), and its plugin runs in the event pass after the packets (PluginHandler.java:232-305), so an
 * equip of a second item of the id queued before it has put a new item in the slot by then. Likewise
 * {@code CarriedItems.remove} answers -1 for more of a worn item than is worn (CarriedItems.java:114-123). Runs only with
 * {@code -Dfastrsc.dataRoot}.
 */
class UnequipRemovesNothingTest {

    private static final int BRONZE_DAGGER = 62;
    private static final int WEAPON = 4;

    private static PlayerTick tick(GameWorld world) {
        Settings settings = Settings.read(ConfSettings.empty(), world.config.game().gameTick(), true);
        return new PlayerTick(world, settings, new WorldEntry(world, new ViewUpdater(world)), i -> null, p -> true, p -> {});
    }

    /** A player on a tab world wielding a bronze dagger, a second in its pack, its client knowing the items. */
    private static Player twoDaggers(GameWorld world) {
        Player p = TestWorld.player(world, "wielder", 1, 120, 648);
        p.profile = ClientProfile.of(10010, new ClientProfile.LoginLimits(1289, 793, 1188, 213, 400, 13, false), false);
        p.equipment[WEAPON] = new Item(BRONZE_DAGGER, 1, false, false);
        p.inventory.add(new Item(BRONZE_DAGGER, 1, false, false));
        return p;
    }

    /** The player's bronze daggers: carried, worn, banked, and on the ground where they would fall. */
    private static long daggers(GameWorld world, Player p) {
        return p.inventory.stream().filter(i -> i.id == BRONZE_DAGGER).count()
                + Arrays.stream(p.equipment).filter(Objects::nonNull).filter(i -> i.id == BRONZE_DAGGER).count()
                + p.bank.stream().filter(i -> i.id == BRONZE_DAGGER).mapToLong(i -> i.amount).sum()
                + world.regions.items(Regions.regionOf(p.x, p.y)).stream().filter(g -> g.id == BRONZE_DAGGER && !g.removed).count();
    }

    @Test
    void anEquipThenAnUnequipOfTheSlotInOneTickKeepsTwoDaggers() throws Exception {
        for (Inbound.Op unequip : new Inbound.Op[] {Inbound.Op.ITEM_UNEQUIP_FROM_EQUIPMENT, Inbound.Op.ITEM_REMOVE_TO_BANK}) {
            GameWorld world = TestWorld.of("rsccoleslaw.conf");
            PlayerTick tick = tick(world);
            Player p = twoDaggers(world);

            tick.packets().handle(p, new Inbound.Equip(Inbound.Op.ITEM_EQUIP_FROM_INVENTORY, 0));
            tick.packets().handle(p, new Inbound.Equip(unequip, WEAPON));
            world.events.runPlayer(p);

            assertEquals(BRONZE_DAGGER, p.equipment[WEAPON].id, unequip + ": the second dagger is wielded");
            assertEquals(2, daggers(world, p), unequip + ": two daggers, as before");
        }
    }

    @Test
    void anUnequipOfAnItemNotTheWornOneChangesNothing() throws Exception {
        GameWorld world = TestWorld.of("rsccoleslaw.conf");
        Items items = tick(world).packets().items();
        Player p = TestWorld.player(world, "wielder", 1, 120, 648);
        Item worn = new Item(BRONZE_DAGGER, 1, false, false);
        p.equipment[WEAPON] = worn;
        for (Items.Source to : new Items.Source[] {Items.Source.EQUIPMENT, Items.Source.BANK}) {
            assertFalse(items.unequip(p, new Item(BRONZE_DAGGER, 1, false, false), to, true, false), to + ": refused");
            assertSame(worn, p.equipment[WEAPON]);
            assertEquals(1, daggers(world, p), to + ": nothing given");
        }
    }

    @Test
    void aRemoveOfTwoWhereOneIsWornAndOneCarriedTakesNothing() throws Exception {
        GameWorld world = TestWorld.of("rsccoleslaw.conf");
        Items items = tick(world).packets().items();
        Player p = twoDaggers(world);
        assertFalse(items.carriedRemove(p, BRONZE_DAGGER, 2, false, true), "not enough in either");
        assertEquals(2, daggers(world, p));
    }
}
