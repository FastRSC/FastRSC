package fastrsc.server.player;

import static org.junit.jupiter.api.Assertions.assertArrayEquals;
import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;

import fastrsc.server.Settings;
import fastrsc.server.TestWorld;
import fastrsc.server.login.WorldEntry;
import fastrsc.server.model.GameWorld;
import fastrsc.server.model.player.Item;
import fastrsc.server.model.player.Player;
import fastrsc.server.protocol.Codecs;
import fastrsc.server.protocol.Generator;
import fastrsc.server.protocol.Inbound;
import fastrsc.server.protocol.Outbound;
import fastrsc.server.protocol.Outbox;
import fastrsc.server.view.ViewUpdater;
import fastrsc.world.config.ConfSettings;
import java.util.ArrayList;
import java.util.List;
import org.junit.jupiter.api.Test;

/**
 * A ring whose appearance is no morph's, wielded from the inventory on a world without the equipment tab, between a
 * wielded helmet and a wielded sword: leaving the morph puts back what is wielded in the shown slots and skips the ring's
 * own slot, as the equipment tab's pass does, a deliberate deviation (design §2, U253). The wield's plugin finishes, the
 * ring stays wielded, the helmet and the sword are shown over the player's own look, and the equipment stats are sent.
 * Needs {@code -Dfastrsc.dataRoot}.
 */
class PlainRingWieldTest {

    /** {@code ItemId.DWARVEN_RING}: wear slot 13, appearance 0. */
    private static final int DWARVEN_RING = 1320;
    /** {@code ItemId.LARGE_IRON_HELMET}, wear slot 0 and appearance 14, and {@code IRON_SHORT_SWORD}, wear slot 4 and appearance 49. */
    private static final int LARGE_IRON_HELMET = 6;
    private static final int LARGE_IRON_HELMET_APPEARANCE = 14;
    private static final int IRON_SHORT_SWORD = 1;
    private static final int IRON_SHORT_SWORD_APPEARANCE = 49;

    @Test
    void aPlainRingWieldedFromTheInventoryFinishesItsPluginAndStaysWielded() throws Exception {
        GameWorld world = TestWorld.of("uranium.conf");
        assertFalse(world.config.custom().wantEquipmentTab(), "a world without the equipment tab");
        Settings settings = Settings.read(ConfSettings.empty(), world.config.game().gameTick(), true);
        WorldEntry entry = new WorldEntry(world, new ViewUpdater(world));
        PlayerTick tick = new PlayerTick(world, settings, entry, i -> null, p -> true, p -> {});
        Player p = TestWorld.player(world, "ringed", 1, 120, 648);
        p.inventory.add(new Item(LARGE_IRON_HELMET, 1, false, true));
        p.inventory.add(new Item(DWARVEN_RING, 1, false, false));
        p.inventory.add(new Item(IRON_SHORT_SWORD, 1, false, true));
        p.wornItems[0] = LARGE_IRON_HELMET_APPEARANCE;
        p.wornItems[4] = IRON_SHORT_SWORD_APPEARANCE;
        List<Outbound> sent = new ArrayList<>();
        p.out.plain(Codecs.Framing.U16, new Generator() {
            @Override
            public int opcode(Outbound o) {
                return -1;
            }

            @Override
            public boolean write(Outbound o, Outbox x) {
                return false;
            }

            @Override
            public void send(Outbound o, Outbox x) {
                sent.add(o);
            }
        });

        tick.packets().handle(p, new Inbound.Equip(Inbound.Op.ITEM_EQUIP_FROM_INVENTORY, 1));
        world.events.runPlayer(p);

        assertEquals(List.of(true, true, true), p.inventory.stream().map(i -> i.wielded).toList(), "all three wielded");
        int[] shown = new int[12];
        shown[0] = LARGE_IRON_HELMET_APPEARANCE;
        shown[1] = p.bodySprite;
        shown[2] = 3;
        shown[4] = IRON_SHORT_SWORD_APPEARANCE;
        assertArrayEquals(shown, p.wornItems, "the helmet and the sword shown over the player's own body and legs");
        assertEquals(List.of(entry.equipmentStats(p)), sent.stream().filter(o -> o instanceof Outbound.EquipmentStats).toList(),
                "the equipment stats sent once, the plugin finished");
    }
}
