package fastrsc.content.api.model.container;

import fastrsc.content.api.model.entity.player.Player;
import fastrsc.server.CheckResult;
import fastrsc.server.player.Items;
import fastrsc.content.api.model.struct.EquipRequest;
import fastrsc.content.api.model.struct.UnequipRequest;

/**
 * Upstream's {@code Equipment} (model/container/Equipment.java). Without the equipment tab, what is worn
 * is the inventory's wielded items; with it, the engine's equipment slots, read here and changed through
 * the engine's {@code Items}.
 */
public final class Equipment {

    private final Player player;

    public Equipment(Player player) {
        this.player = player;
    }

    /** A slot's item, upstream's {@code list[slot]}. */
    private Item slot(int slotID) {
        return Item.of(player.getWorld(), player.engine().equipment[slotID]);
    }

    /** Equipment.java:54-58: the slots in order, an empty one null; a copy, which the one caller only reads. */
    public Item[] getList() {
        Item[] out = new Item[player.engine().equipment.length];
        for (int i = 0; i < out.length; i++) {
            out[i] = slot(i);
        }
        return out;
    }

    /** Equipment.java:599-610. */
    public boolean hasEquipped(int id) {
        if (player.getConfig().WANT_EQUIPMENT_TAB) {
            return searchEquipmentForItem(id) != -1;
        }
        for (Item i : player.getCarriedItems().getInventory().getItems()) {
            if (i.getCatalogId() == id && i.isWielded()) {
                return true;
            }
        }
        return false;
    }

    /** Equipment.java:565-575: the first slot holding the id; the slots are empty without the tab. */
    public int searchEquipmentForItem(int id) {
        for (int slotID = 0; slotID < SLOT_COUNT; slotID++) {
            fastrsc.server.model.player.Item item = player.engine().equipment[slotID];
            if (item != null && item.id == id) {
                return slotID;
            }
        }
        return -1;
    }

    /** Equipment.java:581-583. */
    public boolean hasCatalogID(int catalogID) {
        return searchEquipmentForItem(catalogID) != -1;
    }

    /** Equipment.java:588-595. */
    public Item get(int slotID) {
        if (slotID < 0 || slotID >= SLOT_COUNT) {
            return null;
        }
        return slot(slotID);
    }

    /** Equipment.java:66-70. */
    public Item getNeckItem() {
        return slot(EquipmentSlot.SLOT_NECK.getIndex());
    }

    /** Equipment.java:72-76: empty on a world without the tab. */
    public Item getRingItem() {
        return slot(EquipmentSlot.SLOT_RING.getIndex());
    }

    /** Equipment.java:114-116. */
    @CheckResult
    public int remove(Item item, int amount) {
        return remove(item, amount, true);
    }

    /**
     * Equipment.java:118-155, the engine's ({@code Items.equipmentRemove}): the slot holding the item, matched
     * by its item id, which is the engine item's identity here; -1 for none or more than is worn.
     */
    @CheckResult
    public int remove(Item item, int amount, boolean updateClient) {
        return items().equipmentRemove(player.engine(), item.engine(), amount, updateClient);
    }

    /**
     * Equipment.java:82-110, the engine's ({@code Items.equipmentAdd}): a copy of the item into its slot, or
     * onto the stack there; -1 for one not worn or a slot taken. The sprite and the client are the caller's.
     */
    @CheckResult
    public int add(Item item) {
        return items().equipmentAdd(player.engine(), item.engine());
    }

    /** Equipment.java:815-832: one, plus the bonus of everything worn. */
    public int getArmour() {
        return 1 + sum(Bonus.ARMOUR);
    }

    /** Equipment.java:773-792. */
    public int getWeaponAim() {
        return 1 + sum(Bonus.AIM);
    }

    /** Equipment.java:794-813. */
    public int getWeaponPower() {
        return 1 + sum(Bonus.POWER);
    }

    /** Equipment.java:836-855. */
    public int getMagic() {
        return 1 + sum(Bonus.MAGIC);
    }

    /** Equipment.java:857-876. */
    public int getPrayer() {
        return 1 + sum(Bonus.PRAYER);
    }

    private enum Bonus { ARMOUR, AIM, POWER, MAGIC, PRAYER }

    private int sum(Bonus b) {
        int total = 0;
        if (player.getConfig().WANT_EQUIPMENT_TAB) {
            for (int slotID = 0; slotID < SLOT_COUNT; slotID++) {
                Item item = slot(slotID);
                if (item != null) {
                    total += bonus(item, b);
                }
            }
            return total;
        }
        for (Item item : player.getCarriedItems().getInventory().getItems()) {
            if (item.isWielded()) {
                total += bonus(item, b);
            }
        }
        return total;
    }

    private int bonus(Item item, Bonus b) {
        var def = item.getDef(player.getWorld());
        return switch (b) {
            case ARMOUR -> def.getArmourBonus();
            case AIM -> def.getWeaponAimBonus();
            case POWER -> def.getWeaponPowerBonus();
            case MAGIC -> def.getMagicBonus();
            case PRAYER -> def.getPrayerBonus();
        };
    }

    public static final int SLOT_COUNT = 14;

    /** Equipment.java:157-159. */
    @CheckResult
    public boolean unequipItem(UnequipRequest request) {
        return unequipItem(request, true);
    }

    /** Equipment.java:161-289: the engine's port of it ({@code Items.unequip}). */
    @CheckResult
    public boolean unequipItem(UnequipRequest request, boolean updateClient) {
        if (request.item == null) {
            return false;
        }
        Items.Source to = switch (request.requestType) {
            case FROM_INVENTORY -> Items.Source.INVENTORY;
            case FROM_EQUIPMENT -> Items.Source.EQUIPMENT;
            case FROM_BANK -> Items.Source.BANK;
            case CHECK_IF_EQUIPMENT_TAB -> throw new IllegalStateException("an unequip request names its source once made");
        };
        return items().unequip(player.engine(), request.item.engine(), to, updateClient, request.sound);
    }

    /** Equipment.java:291-293. */
    @CheckResult
    public boolean equipItem(EquipRequest request) {
        return equipItem(request, true);
    }

    /** Equipment.java:294-380: the engine's port of it ({@code Items.equip}). */
    @CheckResult
    public boolean equipItem(EquipRequest request, boolean updateClient) {
        Items.Source from = request.requestType == EquipRequest.RequestType.FROM_BANK ? Items.Source.BANK : Items.Source.INVENTORY;
        return items().equip(player.engine(), request.item.engine(), from, updateClient, request.sound);
    }

    private Items items() {
        return player.getWorld().handlers().items();
    }

    /** Equipment.java:894-926. */
    public enum EquipmentSlot {
        SLOT_LARGE_HELMET(0),
        SLOT_PLATE_BODY(1),
        SLOT_PLATE_LEGS(2),
        SLOT_OFFHAND(3),
        SLOT_MAINHAND(4),
        SLOT_MEDIUM_HELMET(5),
        SLOT_CHAIN_BODY(6),
        SLOT_SKIRT(7),
        SLOT_GLOVES(8),
        SLOT_BOOTS(9),
        SLOT_NECK(10),
        SLOT_CAPE(11),
        SLOT_AMMO(12),
        SLOT_RING(13);
        int index;

        EquipmentSlot(int index) {
            this.index = index;
        }

        public int getIndex() {
            return this.index;
        }

        public static EquipmentSlot get(int index) {
            for (EquipmentSlot slot : EquipmentSlot.values()) {
                if (slot.getIndex() == index) {
                    return slot;
                }
            }
            return null;
        }
    }
}
