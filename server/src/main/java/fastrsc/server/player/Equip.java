package fastrsc.server.player;

import fastrsc.server.action.Triggers;
import fastrsc.server.action.Triggers.Trigger;
import fastrsc.server.model.GameWorld;
import fastrsc.server.model.player.Item;
import fastrsc.server.model.player.Player;

/**
 * {@code ItemEquip} and {@code ItemUnequip} (handlers/ItemEquip.java, ItemUnequip.java): the custom
 * client's 169 and 172 (equip from the inventory, from the bank) and 170, 168 and 173 (unequip in the
 * inventory, from the equipment tab, from the equipment tab to the bank). Each hands its request to the
 * {@code WearObjTrigger} or {@code RemoveObjTrigger} plugins through {@link Triggers}.
 */
final class Equip {

    private final GameWorld world;
    private final Items items;
    private final fastrsc.server.action.Actions actions;
    private final boolean tab;
    private Triggers triggers;

    Equip(GameWorld world, Items items, fastrsc.server.action.Actions actions) {
        this.world = world;
        this.items = items;
        this.actions = actions;
        this.tab = world.config.custom().wantEquipmentTab();
    }

    void triggers(Triggers t) {
        this.triggers = t;
    }

    /** {@code ItemEquip.passCheck} (ItemEquip.java:84-93): not while busy out of combat, nor in a duel with no weapons. */
    private static boolean passCheck(Player p) {
        if (p.busy && !p.inCombat()) {
            return false;
        }
        if (p.duel.active && p.duel.options[fastrsc.server.model.player.Duel.NO_WEAPONS]) {
            Items.message(p, "No extra items may be worn during this duel!");
            return false;
        }
        return true;
    }

    /**
     * The bank's own tests for 172 and 173, after {@code passCheck} and before anything else: upstream makes none
     * (ItemEquip.java:41-56, ItemUnequip.java:63-78), so the bank is reached from anywhere, past its PIN, by an Ultimate
     * Ironman, mid-fight, and the {@code resetAllExceptBank} that follows ends a duel for both sides mid-fight
     * (Player.java:2603-2607). A deliberate deviation (design §2, D-equipment-bank-checks).
     */
    private boolean passBankCheck(Player p) {
        // With no bank open there is none to close: nothing is sent, as upstream's reset sends nothing for it.
        if (p.accessingBank && BankPackets.passBankCheck(p, actions)) {
            return true;
        }
        world.log("player " + p.username + " suspicious for equipment bank packet without the bank's access");
        return false;
    }

    /** {@code ItemEquip.process} (ItemEquip.java:12-81). */
    void equip(Player p, fastrsc.server.protocol.Inbound.Equip b) {
        if (!passCheck(p)) {
            return;
        }
        if (b.op() == fastrsc.server.protocol.Inbound.Op.ITEM_EQUIP_FROM_BANK && tab && !passBankCheck(p)) {
            return;
        }
        Item item;
        Items.Source from;
        int inventorySlot = 0;
        int bankSlot = 0;
        if (b.op() == fastrsc.server.protocol.Inbound.Op.ITEM_EQUIP_FROM_INVENTORY) {
            actions.resetAllExceptDueling(p);
            int slot = b.slotIndex();
            if (slot < 0 || slot >= Player.INVENTORY_SIZE) {
                return;
            }
            item = slot < p.inventory.size() ? p.inventory.get(slot) : null;
            from = Items.Source.INVENTORY;
            inventorySlot = slot;
        } else {
            if (!tab) {
                return;
            }
            actions.resetAllExceptBank(p);
            int slot = b.slotIndex();
            if (slot < 0 || slot >= items.maxBankSize()) {
                return;
            }
            item = slot < p.bank.size() ? p.bank.get(slot) : null;
            from = Items.Source.BANK;
            bankSlot = slot;
        }
        if (item == null || !items.def(item.id).isWearable()) {
            return;
        }
        if (!world.config.game().memberWorld() && items.def(item.id).isMembersOnly()) {
            Items.message(p, "You need to be a member to use this object");
            return;
        }
        if (from == Items.Source.INVENTORY && item.wielded) {
            return;
        }
        triggers.handle(Trigger.WEAR_OBJ, p, inventorySlot, bankSlot, item, from);
    }

    /** {@code ItemUnequip.process} (ItemUnequip.java:19-90), with {@code Equipment.correctIndex} for the tab's slots. */
    void unequip(Player p, fastrsc.server.protocol.Inbound.Equip b) {
        if (!passCheck(p)) {
            return;
        }
        if (b.op() == fastrsc.server.protocol.Inbound.Op.ITEM_REMOVE_TO_BANK && tab && !passBankCheck(p)) {
            return;
        }
        Item item;
        Items.Source to;
        int inventorySlot = 0;
        int equipmentSlot = -1;
        if (b.op() == fastrsc.server.protocol.Inbound.Op.ITEM_UNEQUIP_FROM_INVENTORY) {
            actions.resetAllExceptDueling(p);
            int slot = b.slotIndex();
            if (slot < 0 || slot >= Player.INVENTORY_SIZE) {
                return;
            }
            item = slot < p.inventory.size() ? p.inventory.get(slot) : null;
            to = Items.Source.INVENTORY;
            inventorySlot = slot;
        } else {
            if (!tab) {
                return;
            }
            if (b.op() == fastrsc.server.protocol.Inbound.Op.ITEM_UNEQUIP_FROM_EQUIPMENT) {
                actions.resetAllExceptDueling(p);
            } else {
                actions.resetAllExceptBank(p);
            }
            int slot = b.slotIndex();
            if (slot < 0 || slot >= Player.EQUIPMENT_SLOTS) {
                return;
            }
            item = correctIndex(p, slot);
            to = b.op() == fastrsc.server.protocol.Inbound.Op.ITEM_UNEQUIP_FROM_EQUIPMENT ? Items.Source.EQUIPMENT : Items.Source.BANK;
            equipmentSlot = slot;
        }
        if (item == null || !items.def(item.id).isWearable()) {
            return;
        }
        triggers.handle(Trigger.REMOVE_OBJ, p, inventorySlot, equipmentSlot, item, to);
    }

    /**
     * {@code Equipment.correctIndex} (Equipment.java:928-960): the client's helmet, body and legs slots
     * stand for two server slots each, and its slots past the weapon sit three further on.
     */
    private Item correctIndex(Player p, int slot) {
        Item[] e = p.equipment;
        return switch (slot) {
            case 0 -> e[0] != null ? e[0] : e[5];
            case 1 -> e[1] != null ? e[1] : e[6];
            case 2 -> e[2] != null ? e[2] : e[7];
            case 3, 4 -> e[slot];
            default -> slot + 3 < Player.EQUIPMENT_SLOTS ? e[slot + 3] : null;
        };
    }
}
