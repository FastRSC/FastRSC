package openrsc.nav;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertNull;
import static org.junit.jupiter.api.Assertions.assertSame;
import static org.junit.jupiter.api.Assertions.assertThrows;

import java.util.ArrayList;
import java.util.List;
import java.util.Map;
import openrsc.bot.api.cache.CacheValues;
import openrsc.bot.api.container.Inventory;
import openrsc.bot.api.container.InventorySlot;
import openrsc.bot.api.container.MutableInventory;
import openrsc.gamedata.data.ItemId;
import org.junit.jupiter.api.Test;

/** What a pack holds of a charge: four rubs an amulet, less the rubs the cache counts on the one in use. */
class ChargeTest {

    private static final Charge DS = Charge.DRAGONSTONE_AMULET;
    private static final int AMULET = ItemId.CHARGED_DRAGONSTONE_AMULET.id();

    @Test
    void aChargeIsNamedByANegativeIdThatNoItemHas() {
        assertEquals(-1, DS.id());
        assertSame(DS, Charge.of(-1));
        assertNull(Charge.of(AMULET));
        assertNull(Charge.of(0));
        assertNull(Charge.of(-1 - Charge.values().length));
        assertEquals("charged_ds_amulet", DS.usesKey());
        assertEquals(4, DS.perItem());
        assertSame(ItemId.CHARGED_DRAGONSTONE_AMULET, DS.item());
    }

    @Test
    void fourAnAmuletLessTheRubsOnTheOneInUse() {
        assertEquals(0, DS.held(pack(0, false), rubs(null)), "none without the amulet");
        assertEquals(0, DS.held(pack(0, false), rubs(2)), "none without the amulet, whatever the cache says");
        assertEquals(4, DS.held(pack(1, false), rubs(null)), "an untracked key is a fresh amulet");
        assertEquals(4, DS.held(pack(1, false), rubs(0)));
        assertEquals(1, DS.held(pack(1, false), rubs(3)));
        assertEquals(1, DS.held(pack(1, true), rubs(3)), "worn counts");
        assertEquals(5, DS.held(pack(2, false), rubs(3)), "(4 - 3) + 4 for the other");
        assertEquals(10, DS.held(pack(3, false), rubs(2)));
    }

    @Test
    void aCacheValueOutOfRangeIsHeldToTheAmulet() {
        assertEquals(4, DS.held(pack(1, false), rubs(-5)));
        assertEquals(0, DS.held(pack(1, false), rubs(9)));
    }

    @Test
    void heldReadsAnItemIdAsItsCountAndAChargeAsWhatThePackHolds() {
        Inventory p = pack(2, false);
        assertEquals(2, Charge.held(AMULET, p, rubs(3)), "an item: its count");
        assertEquals(5, Charge.held(DS.id(), p, rubs(3)), "a charge: what the pack's amulets hold");
        assertThrows(IllegalArgumentException.class, () -> Charge.held(-99, p, rubs(0)));
    }

    @Test
    void aConsumedNamesItsChargeOrItsItem() {
        Transport.Consumed rub = new Transport.Consumed(DS, 1);
        assertEquals(-1, rub.id());
        assertSame(DS, rub.charge());
        assertNull(rub.item());
        Transport.Consumed coins = new Transport.Consumed(ItemId.COINS, 10);
        assertSame(ItemId.COINS, coins.item());
        assertNull(coins.charge());
        assertEquals("Charged dragonstone amulet charge", Charge.nameOf(-1));
    }

    private static CacheValues rubs(Integer n) {
        return n == null ? CacheValues.EMPTY : new CacheValues(Map.of(), Map.of(DS.usesKey(), n));
    }

    private static Inventory pack(int amulets, boolean wornFirst) {
        List<InventorySlot> slots = new ArrayList<>();
        for (int i = 0; i < amulets; i++) {
            slots.add(new InventorySlot(slots.size(), AMULET, 1, wornFirst && i == 0));
        }
        slots.add(new InventorySlot(slots.size(), ItemId.LOGS.id(), 1, false));
        MutableInventory inv = new MutableInventory();
        inv.setAll(slots);
        return inv.snapshot();
    }
}
