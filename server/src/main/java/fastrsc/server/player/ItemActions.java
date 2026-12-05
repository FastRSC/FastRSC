package fastrsc.server.player;

import fastrsc.server.action.Actions;
import fastrsc.server.action.Triggers;
import fastrsc.server.action.Triggers.Trigger;
import fastrsc.server.action.WalkToAction;
import fastrsc.server.model.GameWorld;
import fastrsc.server.model.player.Item;
import fastrsc.server.model.player.Player;
import fastrsc.world.defs.ItemDef;
import java.util.List;

/**
 * The inventory's own commands: an item's command ({@code ItemActionHandler}, 90 ITEM_COMMAND), which
 * hands {@code OpInv} to the plugin seam, and a drop ({@code ItemDropHandler}, 246 ITEM_DROP), which
 * hands {@code DropObj} over once the player's walk has ended.
 */
final class ItemActions {

    /** {@code ItemId.NOTHING}. */
    private static final int NOTHING = -1;

    private final GameWorld world;
    private final Actions actions;
    private final Items items;
    private Triggers triggers;

    ItemActions(GameWorld world, Actions actions, Items items) {
        this.world = world;
        this.actions = actions;
        this.items = items;
        this.triggers = Triggers.none(world);
    }

    void triggers(Triggers t) {
        this.triggers = t;
    }

    /** ITEM_DROP: the slot, the amount on a drop-X world (else 1), the worn item's id for slot -1. */
    void drop(Player p, fastrsc.server.protocol.Inbound.ItemCommand c) {
        boolean dropX = world.config.custom().wantDropX();
        drop(p, c.index(), dropX ? c.amount() : 0, c.realIndex(), dropX && p.profile.dropX());
    }

    /** {@code ItemDropHandler.process} (handlers/ItemDropHandler.java:14-111). */
    private void drop(Player p, int inventorySlot, int requested, int realIndex, boolean respectDropX) {
        if (p.inCombat()) {
            Items.message(p, "You can't do that whilst you are fighting");
            actions.resetPath(p);
            return;
        }
        // In a duel past the confirm screen nothing else is done (ItemDropHandler.java:21-23).
        if (p.duel.dueling()) {
            return;
        }
        if (p.busy) {
            actions.resetPath(p);
            return;
        }
        // Nothing dropped behind a trade's or a duel's screens (ItemDropHandler.java:30-33).
        if (p.trade.active || (p.duel.active && !p.inCombat())) {
            return;
        }
        actions.resetAll(p);
        int amount = respectDropX ? requested : 0;
        if (inventorySlot < -1 || inventorySlot >= p.inventory.size()) {
            world.log("player " + p.username + " suspicious for item drop item inventorySlot < -1 or inventorySlot >= inv size");
            return;
        }
        Item tempitem = null;
        if (inventorySlot == -1 && p.profile.equipmentTab() && world.config.custom().wantEquipmentTab()) {
            int slot = Items.equipmentSlotOf(p, realIndex);
            if (slot != -1) {
                tempitem = p.equipment[slot];
                if (!respectDropX) {
                    amount = tempitem.amount;
                }
            }
        } else if (inventorySlot != -1) {
            tempitem = p.inventory.get(inventorySlot);
            if (!respectDropX) {
                amount = tempitem.amount;
            }
        }
        if (tempitem == null || tempitem.id == NOTHING) {
            return;
        }
        if (amount <= 0) {
            return;
        }
        if (tempitem.noted && !world.config.bank().wantBankNotes()) {
            Items.message(p, "Notes have been disabled; you cannot drop them anymore.");
            Items.message(p, "You may either deposit it in the bank or sell to a shop instead.");
            return;
        }
        if (tempitem.id > p.profile.maxItemId()) {
            Items.message(p, "You don't even know what that is...!");
            Items.message(p, "Definitely update your client before trying to drop that item.");
            return;
        }
        if (inventorySlot != -1) {
            int idCount = countId(p, tempitem.id, tempitem.noted);
            if (amount > idCount) {
                amount = idCount;
            }
        }
        // The amount the drop goes for, which the plugin checks again.
        Item item = new Item(tempitem.id, amount, tempitem.noted, false);
        p.dropItemIndex = inventorySlot;
        p.dropItemEvent = item;
        if (p.walkQueue.isEmpty()) {
            runDropEvent(p, inventorySlot != -1);
        }
    }

    /**
     * {@code Mob.runDropEvent} (Mob.java:1228-1237): the waiting drop handed to {@code DropObj} and
     * forgotten. A drop run by the walk's reset counts as from the inventory whatever its source.
     */
    void runDropEvent(Player p, boolean fromInventory) {
        Item item = p.dropItemEvent;
        int index = p.dropItemIndex;
        p.dropItemIndex = -1;
        p.dropItemEvent = null;
        if (item == null) {
            return;
        }
        triggers.handle(Trigger.DROP_OBJ, p, index, item, fromInventory);
    }

    /** {@code Inventory.countId(id, Optional.of(noted))} (Inventory.java:593-606): the amounts summed, capped at the int range. */
    private static int countId(Player p, int id, boolean noted) {
        int total = 0;
        for (Item i : p.inventory) {
            if (i.id == id && i.noted == noted) {
                if (i.amount > Integer.MAX_VALUE - total) {
                    return Integer.MAX_VALUE;
                }
                total += i.amount;
            }
        }
        return total;
    }

    /** ITEM_COMMAND: the slot, the amount, the worn item's id for slot -1, the command's index. */
    void command(Player p, fastrsc.server.protocol.Inbound.ItemCommand c) {
        command(p, c.index(), c.amount(), c.realIndex(), c.commandIndex());
    }

    /**
     * {@code ItemActionHandler.process} (handlers/ItemActionHandler.java:21-94). Only a custom client's slot -1 names a
     * worn item (:45); any other's finds nothing in the inventory (Inventory.java:564-566).
     */
    private void command(Player p, int idx, int amount, int realIndex, int commandIndex) {
        List<Item> inventory = p.inventory;
        if (idx < -1) {
            world.log("player " + p.username + " suspicious for item idx < -1");
            return;
        }
        if (idx >= inventory.size()) {
            return;
        }
        Item tempitem = null;
        if (idx == -1 && !p.profile.equipmentTab()) {
            return;
        }
        if (idx == -1) {
            // The item a worn one's id names (Equipment.searchEquipmentForItem).
            idx = realIndex;
            int slot = Items.equipmentSlotOf(p, idx);
            if (slot != -1) {
                tempitem = p.equipment[slot];
            }
        } else {
            tempitem = inventory.get(idx);
        }
        if (tempitem == null || tempitem.id == NOTHING) {
            return;
        }
        Item item = amount > 1 ? new Item(tempitem.id, amount, false, false) : tempitem;
        ItemDef def = items.def(item.id);
        List<String> commands = def == null ? null : def.command();
        if (commands == null || commandIndex < 0 || commandIndex >= commands.size()) {
            world.log("player " + p.username + " suspicious for item action item null or null item def");
            return;
        }
        if (def.isMembersOnly() && !world.config.game().memberWorld()) {
            Items.message(p, "You need to be a member to use this object");
            return;
        }
        if (p.inCombat()) {
            Items.message(p, "You can't do that whilst you are fighting");
            return;
        }
        if (p.busy) {
            return;
        }
        actions.resetAll(p, false, false);
        // The walk goes on, but its action no longer runs on arrival.
        WalkToAction walkToAction = p.walkToAction;
        if (walkToAction != null) {
            walkToAction.finishExecution();
            p.walkToAction = null;
        }
        // A note's option is refused as a use of a note is (ItemUseOnItem.java:42-45), where upstream hands it to the
        // plugins (ItemActionHandler.java:93), a deliberate deviation (design §2, D-noted-inventory-option). The slot's
        // own item is read: an amount above 1 makes the item handed on un-noted (ItemActionHandler.java:61).
        if (tempitem.noted) {
            Items.message(p, "Nothing interesting happens");
            return;
        }
        triggers.handle(Trigger.OP_INV, p, idx, item, commands.get(commandIndex));
    }
}
