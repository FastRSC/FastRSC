package fastrsc.server.player;

import fastrsc.server.CheckResult;
import fastrsc.server.login.WorldEntry;
import fastrsc.server.model.GameWorld;
import fastrsc.server.model.GroundItem;
import fastrsc.server.model.player.Item;
import fastrsc.server.model.player.Player;
import fastrsc.server.protocol.Outbound;
import fastrsc.world.config.ServerConfig;
import fastrsc.world.defs.ItemDef;
import java.util.ArrayList;
import java.util.List;

/**
 * A player's inventory, bank and equipment as upstream's containers change them, each change with
 * the packets it sends (model/container/Inventory.java, Bank.java, Equipment.java). Item identity is
 * object identity, as upstream's unique item ids make it.
 */
public final class Items {

    /** {@code ItemDefinition.isNoteable} (ItemDefinition.java:470). */
    public static boolean noteable(ItemDef d) {
        return !d.isStackable() && (!d.isUntradable() || d.isNoteable());
    }

    /**
     * Whether the item {@code id}, of definition {@code d}, is one a container may be given: defined, within
     * {@code restrictItemId} (-1 for none) and within {@code maxItemId}, the items the player's client knows
     * ({@link fastrsc.server.protocol.ClientProfile#UNBOUNDED} for a character with no client). The staff edits' test for an
     * item made or moved, live and stored alike.
     */
    public static boolean known(ItemDef d, int id, int restrictItemId, int maxItemId) {
        return d != null && (restrictItemId < 0 || id <= restrictItemId) && id <= maxItemId;
    }

    /** {@code ItemId.maxCustom}, the bank size of a members world with custom banks (ItemId.java:1661). */
    private static final int MAX_CUSTOM = 1592;
    /** {@code AppearanceId.SLOT_MORPHING_RING}. */
    private static final int MORPHING_RING = 13;

    private final GameWorld world;
    private final ServerConfig config;
    private final WorldEntry entry;
    private final boolean tab;

    Items(GameWorld world, WorldEntry entry) {
        this.world = world;
        this.config = world.config;
        this.entry = entry;
        this.tab = config.custom().wantEquipmentTab();
        if (config.retro().shortMaxStacks()) {
            throw new UnsupportedOperationException("short_max_stacks is not modelled");
        }
    }

    /** {@code Equipment.chainBodyIds} and {@code chainTopIds}, pair by pair (Equipment.java:23-42). */
    private static final int[] CHAIN_BODY = {113, 7, 114, 431, 115, 116, 400, 1368};
    private static final int[] CHAIN_TOP = {1530, 1531, 1532, 1533, 1534, 1535, 1536, 1537};

    private boolean formFitting() {
        return config.custom().wantCustomSprites() && config.custom().formFittingChainmail();
    }

    /** A chain top taken off becomes its body, with form-fitting chainmail; any other id stays. */
    private int chainBodyOf(int id) {
        if (formFitting()) {
            for (int i = 0; i < CHAIN_TOP.length; i++) {
                if (CHAIN_TOP[i] == id) {
                    return CHAIN_BODY[i];
                }
            }
        }
        return id;
    }

    /**
     * The swap at the head of {@code equipItem} (Equipment.java:300-322): a man puts on a chain top as its
     * body, a woman a body as its top, the one swapped for the other in the inventory or the bank first.
     * The item to equip, or null when the swap could not take it out. Only tab worlds are modelled.
     */
    @CheckResult
    private Item formFit(Player p, Item item, Source from) {
        if (!formFitting()) {
            return item;
        }
        int swapped = -1;
        int[] mine = p.male ? CHAIN_TOP : CHAIN_BODY;
        int[] theirs = p.male ? CHAIN_BODY : CHAIN_TOP;
        for (int i = 0; i < mine.length; i++) {
            if (mine[i] == item.id) {
                swapped = theirs[i];
            }
        }
        if (swapped < 0) {
            return item;
        }
        if (!tab) {
            throw new fastrsc.server.Unreachable("form_fitting_chainmail without want_equipment_tab is refused at a live boot (UnsupportedSettings)");
        }
        if (from == Source.BANK) {
            // A swap the bank has no room for is refused before anything is taken, with the line for a bank too full,
            // a deliberate deviation (design §2, U176).
            if (!bankTakesSwap(p, item.id, swapped)) {
                message(p, "You need more bank space to equip that.");
                return null;
            }
            if (!bankRemove(p, item.id, 1, true)) {
                return null;
            }
            if (!bankAdd(p, swapped, 1, true)) {
                throw new fastrsc.server.Unreachable("the bank's room for the swapped chainmail was counted before the swap");
            }
        } else if (from == Source.INVENTORY && p.inventory.contains(item)) {
            inventoryRemoveWhole(p, item, true);
            // Into the slot the whole item taken out has left.
            var _ = inventoryAdd(p, swapped, 1, false, true);
        } else {
            return null;
        }
        return new Item(swapped, 1, false, false);
    }

    /**
     * Whether the bank can take one {@code swapped} once one {@code taken} has gone ({@link #bankRemove}: from the last
     * stack of it): a slot free, a stack of it with room, or a last stack of one, whose slot its removal frees.
     */
    private boolean bankTakesSwap(Player p, int taken, int swapped) {
        if (p.bank.size() < maxBankSize()) {
            return true;
        }
        for (Item b : p.bank) {
            if (b.id == swapped && b.amount != Integer.MAX_VALUE) {
                return true;
            }
        }
        for (int i = p.bank.size() - 1; i >= 0; i--) {
            if (p.bank.get(i).id == taken) {
                return p.bank.get(i).amount == 1;
            }
        }
        return false;
    }

    /** The world entry's packets, which the containers send. */
    public WorldEntry entry() {
        return entry;
    }

    public ItemDef def(int id) {
        return world.image.definitions().item(id);
    }

    // ---- inventory (Inventory.java:85-341) ----

    /** {@code Player.isEvent} (Player.java:2018-2020): the event group, a moderator, a developer or an admin. */
    private static boolean eventRank(Player p) {
        return p.groupId == 7 || p.isMod() || p.groupId == 5;
    }

    /**
     * {@code Inventory.add}: onto a stack of the same id and notedness, else a new slot. An item with no
     * definition, or past {@code restrict_item_id}, is refused, and an event-rank player told why
     * (Inventory.java:94-110); one past the client's items, or one with no slot to take, drops at the player's feet,
     * theirs for 150 ticks (:115-122, :154-164).
     */
    @CheckResult
    public boolean inventoryAdd(Player p, int id, int amount, boolean noted, boolean send) {
        if (amount <= 0) {
            return false;
        }
        ItemDef d = def(id);
        if (d == null) {
            // The notice names the item's database id, ITEM_ID_UNASSIGNED for an item this adds anew (Item.java:21); only a
            // new item can lack a definition, one already held having had one.
            if (eventRank(p)) {
                fastrsc.server.combat.Combat.message(p, "Item def doesn't exist for item -1");
            }
            return false;
        }
        int restrict = config.game().restrictItemId();
        if (restrict >= 0 && restrict < id) {
            if (eventRank(p)) {
                fastrsc.server.combat.Combat.message(p, "World doesn't allow itemid " + id + "; only allows up to " + restrict);
            }
            return false;
        }
        if (p.profile.maxItemId() < id) {
            fastrsc.server.combat.Combat.message(p, "Your client could not receive " + d.name() + ", it drops to the ground!");
            world.left(world.dropItem(id, amount, noted, p, p.x, p.y, false, 150), p, fastrsc.server.audit.AuditLog.OVERFLOW);
            return false;
        }
        int index = -1;
        Item stack = null;
        if (d.isStackable() || noted) {
            for (Item i : p.inventory) {
                ++index;
                if (i.id == id && i.noted == noted && i.amount != Integer.MAX_VALUE) {
                    stack = i;
                    break;
                }
            }
        }
        if (stack == null) {
            if (p.inventory.size() >= Player.INVENTORY_SIZE) {
                // Inventory.java:154-164: to the player's tile, theirs for 150 ticks.
                if (config.custom().messageFullInventory()) {
                    fastrsc.server.combat.Combat.message(p, "Your Inventory is full, the " + d.name() + " drops to the ground!");
                }
                world.left(world.dropItem(id, amount, noted, p, p.x, p.y, false, 150), p, fastrsc.server.audit.AuditLog.OVERFLOW);
                return false;
            }
            p.inventory.add(new Item(id, amount, noted, false));
            world.audit.moved(p, fastrsc.server.audit.AuditLog.INVENTORY, id, noted, amount);
            if (send) {
                sendInventoryUpdateItem(p, p.inventory.size() - 1);
            }
            return true;
        }
        if (Integer.MAX_VALUE - stack.amount >= amount) {
            stack.setAmount(stack.amount + amount);
            world.audit.moved(p, fastrsc.server.audit.AuditLog.INVENTORY, id, noted, amount);
            if (send) {
                sendInventoryUpdateItem(p, index);
            }
            return true;
        }
        return inventoryAddOverflow(p, index, amount);
    }

    /**
     * The stack at {@code index} cannot take all of {@code amount}, so it is filled and a second stack opened with the
     * rest, both slots sent whether or not the add sends. With no slot for the second stack the rest drops at the
     * player's feet, theirs for 150 ticks, noted as the stack is, and the add answers false; the stack is filled either
     * way, a deliberate deviation (design §2, U164).
     */
    @CheckResult
    public boolean inventoryAddOverflow(Player p, int index, int amount) {
        Item stack = p.inventory.get(index);
        int rest = amount - (Integer.MAX_VALUE - stack.amount);
        world.audit.moved(p, fastrsc.server.audit.AuditLog.INVENTORY, stack.id, stack.noted, (long) Integer.MAX_VALUE - stack.amount);
        stack.setAmount(Integer.MAX_VALUE);
        if (p.inventory.size() >= Player.INVENTORY_SIZE) {
            sendInventoryUpdateItem(p, index);
            if (config.custom().messageFullInventory()) {
                fastrsc.server.combat.Combat.message(p, "Your Inventory is full, the " + def(stack.id).name() + " drops to the ground!");
            }
            world.left(world.dropItem(stack.id, rest, stack.noted, p, p.x, p.y, false, 150), p, fastrsc.server.audit.AuditLog.OVERFLOW);
            return false;
        }
        p.inventory.add(new Item(stack.id, rest, stack.noted, false));
        world.audit.moved(p, fastrsc.server.audit.AuditLog.INVENTORY, stack.id, stack.noted, rest);
        sendInventoryUpdateItem(p, index);
        sendInventoryUpdateItem(p, p.inventory.size() - 1);
        return true;
    }

    /**
     * {@code Player.groundItemTake} (Player.java:3864-3884): into the inventory if it has room and the item
     * is still there, and the game log's line. The {@code npcdrop} mark the taken item gets is read off no inventory item.
     */
    @CheckResult
    public boolean groundItemTake(Player p, GroundItem g) {
        if (Player.INVENTORY_SIZE - p.inventory.size() < requiredInventorySlots(p, g.id, g.amount, g.noted)) {
            return false;
        }
        if (g.removed) {
            return false;
        }
        world.unregisterItem(g);
        playSound(p, "takeobject");
        var _ = inventoryAdd(p, g.id, g.amount, g.noted, true);
        world.took(p, g);
        world.gameLog(fastrsc.server.persist.GameLogRow.Table.GENERIC_LOGS, p, null, p.username + " picked up " + def(g.id).name() + " x" + g.amount
                + " at (" + p.x + ", " + p.y + ")");
        return true;
    }

    /**
     * {@code DropObject.batchDrop}'s first pass (DropObject.java:18-96), what {@code Default.onDropObj}
     * runs: the inventory item at the slot if it is still the dropped one, else the last of its id and
     * notedness; one of it, or as much of a stack as is dropped, taken off and laid on the player's tile
     * for 300 ticks, owned by the player. From the equipment tab, the whole worn item. False when more is
     * left to drop, which upstream drops a tick at a time (DropObject.java:97-101).
     */
    public boolean dropObject(Player p, int invIndex, Item item, boolean fromInventory) {
        if (!fromInventory) {
            int slot = equipmentSlotOf(p, item.id);
            if (slot == -1) {
                message(p, "You don't have the entered amount to drop");
                return true;
            }
            Item worn = p.equipment[slot];
            int removing = worn.amount;
            // The whole of the item just found worn, as DropObject.java:66 takes it.
            var _ = equipmentRemove(p, worn, removing, true);
            entry.sendEquipmentStats(p);
            ItemDef d = def(worn.id);
            int pos = d.wornItemIndex();
            if (pos < 12 || pos == MORPHING_RING && knownAppearance(d.appearanceId())) {
                updateWornItems(p, pos, sprite(p, pos), 0, false);
            }
            world.left(world.dropItem(worn.id, removing, worn.noted, p, p.x, p.y, false, 300), p, fastrsc.server.audit.AuditLog.DROP);
            playSound(p, "dropobject");
            if (config.custom().batchProgression() && item.amount > 1 && removing == 1) {
                message(p, "Dropping " + item.amount + "/" + item.amount + " " + d.name());
            }
            return true;
        }
        int amountToDrop = item.amount;
        int totalToDrop = item.amount;
        Item found = null;
        if (invIndex >= 0 && invIndex < p.inventory.size()) {
            Item at = p.inventory.get(invIndex);
            if (at.id == item.id && at.noted == item.noted) {
                found = at;
            }
        }
        if (found == null) {
            int last = lastIndexById(p, item.id, item.noted);
            found = last == -1 ? null : p.inventory.get(last);
        }
        if (found == null) {
            message(p, "You don't have the entered amount to drop");
            return true;
        }
        int removing = found.amount > 1 ? Math.min(amountToDrop, found.amount) : 1;
        // CarriedItems.remove of this very item (its item id): the whole of it, or part of its stack.
        if (found.amount > removing) {
            found.setAmount(found.amount - removing);
            world.audit.moved(p, fastrsc.server.audit.AuditLog.INVENTORY, found.id, found.noted, -(long) removing);
            sendInventoryUpdateItem(p, indexOf(p.inventory, found));
        } else {
            inventoryRemoveWhole(p, found, true);
        }
        amountToDrop -= removing;
        world.left(world.dropItem(found.id, removing, found.noted, p, p.x, p.y, false, 300), p, fastrsc.server.audit.AuditLog.DROP);
        playSound(p, "dropobject");
        if (config.custom().batchProgression() && totalToDrop > 1 && removing == 1) {
            message(p, "Dropping " + (totalToDrop - amountToDrop) + "/" + totalToDrop + " " + def(found.id).name());
        }
        return amountToDrop <= 0;
    }

    /**
     * {@code item} put back at {@code index} of an inventory with a slot for it, the whole inventory sent: what an
     * auction house operation held aside, returned to where it was (docs/auction-house.md §2). Upstream has no such put.
     */
    public void inventoryPut(Player p, int index, Item item) {
        p.inventory.add(index, item);
        world.audit.moved(p, fastrsc.server.audit.AuditLog.INVENTORY, item.id, item.noted, item.amount);
        entry.sendInventory(p);
    }

    /** {@code Inventory.getRequiredSlots} (Inventory.java:720-747). */
    public int requiredInventorySlots(Player p, int id, int amount, boolean noted) {
        int maxStack = config.retro().shortMaxStacks() ? Short.MAX_VALUE - Short.MIN_VALUE : Integer.MAX_VALUE;
        ItemDef def = def(id);
        if (def == null) {
            return maxStack;
        }
        if (!def.isStackable() && !noted) {
            return amount;
        }
        for (Item i : p.inventory) {
            if (i.id == id && i.noted == noted && i.amount != maxStack) {
                return amount > maxStack - i.amount ? 1 : 0;
            }
        }
        return 1;
    }

    /** {@code ActionSender.sendInventoryUpdateItem} (ActionSender.java:1825-1847): the whole inventory to a client with no slot updates. */
    public void sendInventoryUpdateItem(Player p, int slot) {
        if (!p.profile.inventorySlotUpdates()) {
            entry.sendInventory(p);
            return;
        }
        p.send(new Outbound.InventoryUpdateItem(slot, entry.shown(p, p.inventory.get(slot))));
    }

    /** {@code ActionSender.sendRemoveItem} (ActionSender.java:1329-1338): the whole inventory to a client with no slot updates. */
    public void sendRemoveItem(Player p, int slot) {
        if (!p.profile.inventorySlotUpdates()) {
            entry.sendInventory(p);
            return;
        }
        p.send(new Outbound.InventoryRemoveItem(slot));
    }

    /**
     * {@code Inventory.remove(item, send)} for one inventory item, the whole of it: a worn item is taken
     * off first (Inventory.java:234-341).
     */
    public void inventoryRemoveWhole(Player p, Item item, boolean send) {
        int index = indexOf(p.inventory, item);
        ItemDef d = def(item.id);
        if (!(d.isStackable() || item.noted) && item.wielded) {
            // Inventory.java:315 goes on whatever the unequip answers.
            var _ = unequip(p, item, Source.INVENTORY, true, false);
        }
        p.inventory.remove(index);
        world.audit.moved(p, fastrsc.server.audit.AuditLog.INVENTORY, item.id, item.noted, -(long) item.amount);
        if (send) {
            sendRemoveItem(p, index);
        }
    }

    /**
     * {@code Inventory.remove} of that very item (its item id), {@code amount} of it, sent (Inventory.java:234-341):
     * part of a stack updated, else the whole item gone, a worn one taken off first.
     */
    public void removeInventoryItem(Player p, Item item, int amount) {
        ItemDef d = def(item.id);
        if ((d.isStackable() || item.noted) && item.amount > amount) {
            item.setAmount(item.amount - amount);
            world.audit.moved(p, fastrsc.server.audit.AuditLog.INVENTORY, item.id, item.noted, -(long) amount);
            sendInventoryUpdateItem(p, indexOf(p.inventory, item));
        } else {
            inventoryRemoveWhole(p, item, true);
        }
    }

    /**
     * {@code CarriedItems.remove(item, send)} for one item (CarriedItems.java:98-124): the last inventory slot
     * of the id with that notedness while the inventory holds enough of it, else the first equipment slot of
     * the id; false, and nothing taken, when neither holds enough. The inventory's {@code Inventory.remove}
     * (Inventory.java:234-341) takes it from that slot and then the earlier ones of the id, a whole stack or item sent
     * as removed, a part as updated (when {@code send}); a single item taken off first if worn. The equipment's sends
     * either way.
     */
    @CheckResult
    public boolean carriedRemove(Player p, int id, int amount, boolean noted, boolean send) {
        int idx = lastIndexById(p, id, noted);
        if (idx != -1 && countId(p, id, noted) >= amount) {
            Item inv = p.inventory.get(idx);
            ItemDef d = def(inv.id);
            if (d == null) {
                return false;
            }
            // From that slot down through the earlier ones of the id and notedness until the amount is met, which the
            // count above says it will be (Inventory.java:251-333).
            int left = amount;
            for (int i = idx; i >= 0; i--) {
                Item at = p.inventory.get(i);
                if (at.id != id || at.noted != noted) {
                    continue;
                }
                if ((d.isStackable() || at.noted) && at.amount > left) {
                    at.setAmount(at.amount - left);
                    world.audit.moved(p, fastrsc.server.audit.AuditLog.INVENTORY, at.id, at.noted, -(long) left);
                    left = 0;
                    if (send) {
                        sendInventoryUpdateItem(p, i);
                    }
                } else {
                    left -= at.amount;
                    inventoryRemoveWhole(p, at, send);
                }
                if (left <= 0) {
                    break;
                }
            }
            return true;
        }
        if (!tab) {
            return false;
        }
        int slot = equipmentSlotOf(p, id);
        if (slot == -1) {
            return false;
        }
        Item worn = p.equipment[slot];
        ItemDef d = def(worn.id);
        if (d == null || d.isStackable() && worn.amount < amount) {
            return false;
        }
        // More than 1 of a worn item that does not stack is refused (CarriedItems.java:118-121, Equipment.java:127-128).
        return equipmentRemove(p, worn, amount, true) != -1;
    }

    /** {@code Equipment.searchEquipmentForItem} (Equipment.java:565-575): the first slot holding the id, -1 for none. */
    public static int equipmentSlotOf(Player p, int id) {
        for (int slot = 0; slot < Player.EQUIPMENT_SLOTS; slot++) {
            if (p.equipment[slot] != null && p.equipment[slot].id == id) {
                return slot;
            }
        }
        return -1;
    }

    private static int indexOf(List<Item> l, Item item) {
        for (int i = 0; i < l.size(); i++) {
            if (l.get(i) == item) {
                return i;
            }
        }
        throw new IllegalStateException("item not in the container");
    }

    /** {@code CertUtil.isCert}'s certificates (CertUtil.java:7-23): ores, bars, fish, logs, and the bone, root and potion ones. */
    static boolean isCert(int id) {
        return id >= 517 && id <= 521 || id >= 528 && id <= 536 || id >= 628 && id <= 631 || id >= 711 && id <= 713
                || id >= 1270 && id <= 1275;
    }

    /** {@code Inventory.countId(id, Optional.of(noted))} (Inventory.java:593-606), capped at {@code Integer.MAX_VALUE}. */
    static int countId(Player p, int id, boolean noted) {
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

    /** {@code Inventory.getLastIndexById(id, Optional.of(noted))} (Inventory.java:628-638). */
    static int lastIndexById(Player p, int id, boolean noted) {
        for (int i = p.inventory.size() - 1; i >= 0; i--) {
            Item it = p.inventory.get(i);
            if (it.id == id && it.noted == noted) {
                return i;
            }
        }
        return -1;
    }

    // ---- bank (Bank.java:44-185) ----

    /** {@code World.maxBankSize} (World.java:147). */
    public int maxBankSize() {
        return config.game().memberWorld() ? (config.bank().wantCustomBanks() ? MAX_CUSTOM : 192) : 48;
    }

    /** {@code Bank.add}: onto the first stack of the id, notes never kept. */
    @CheckResult
    public boolean bankAdd(Player p, int id, int amount, boolean send) {
        if (amount <= 0) {
            return false;
        }
        int index = -1;
        Item stack = null;
        for (Item b : p.bank) {
            ++index;
            if (b.id == id && b.amount != Integer.MAX_VALUE) {
                stack = b;
                break;
            }
        }
        if (stack == null) {
            if (p.bank.size() >= maxBankSize()) {
                return false;
            }
            Item added = new Item(id, amount, false, false);
            p.bank.add(added);
            world.audit.moved(p, fastrsc.server.audit.AuditLog.BANK, id, false, amount);
            if (send) {
                updateBankItem(p, p.bank.size() - 1, added, amount);
            }
            return true;
        }
        if (Integer.MAX_VALUE - stack.amount >= amount) {
            stack.setAmount(stack.amount + amount);
            world.audit.moved(p, fastrsc.server.audit.AuditLog.BANK, id, false, amount);
            if (send) {
                updateBankItem(p, index, stack, stack.amount);
            }
            return true;
        }
        // Bank.java:110-128: the stack filled and a second opened with the rest, whatever the bank's size.
        int rest = amount - (Integer.MAX_VALUE - stack.amount);
        world.audit.moved(p, fastrsc.server.audit.AuditLog.BANK, id, false, (long) Integer.MAX_VALUE - stack.amount);
        stack.setAmount(Integer.MAX_VALUE);
        Item second = new Item(id, rest, false, false);
        p.bank.add(second);
        world.audit.moved(p, fastrsc.server.audit.AuditLog.BANK, id, false, rest);
        if (send) {
            updateBankItem(p, index, stack, Integer.MAX_VALUE);
            updateBankItem(p, p.bank.size() - 1, second, rest);
        }
        return true;
    }

    /** {@code Bank.remove(id, amount, send)}: from the last stack of the id. */
    @CheckResult
    public boolean bankRemove(Player p, int id, int amount, boolean send) {
        for (int i = p.bank.size() - 1; i >= 0; i--) {
            Item b = p.bank.get(i);
            if (b.id != id) {
                continue;
            }
            int take = Math.min(amount, b.amount);
            world.audit.moved(p, fastrsc.server.audit.AuditLog.BANK, id, false, -(long) take);
            if (take == b.amount) {
                p.bank.remove(i);
                if (send) {
                    updateBankItem(p, i, b, 0);
                }
            } else {
                b.setAmount(b.amount - take);
                if (send) {
                    updateBankItem(p, i, b, b.amount);
                }
            }
            return true;
        }
        return false;
    }

    /**
     * {@code amount} of the bank's slot {@code slot} taken, as {@link #bankRemove} takes it from the stack it finds: the
     * stack lowered, or the slot emptied. A staff edit's, which names the slot (docs/staff-edits.md); upstream has none.
     */
    public void bankRemoveAt(Player p, int slot, int amount, boolean send) {
        Item b = p.bank.get(slot);
        int take = Math.min(amount, b.amount);
        world.audit.moved(p, fastrsc.server.audit.AuditLog.BANK, b.id, false, -(long) take);
        if (take == b.amount) {
            p.bank.remove(slot);
            if (send) {
                updateBankItem(p, slot, b, 0);
            }
        } else {
            b.setAmount(b.amount - take);
            if (send) {
                updateBankItem(p, slot, b, b.amount);
            }
        }
    }

    /** Whether the bank can take {@code id} as {@link #bankAdd} would: a stack of it with room, or a free slot. */
    public boolean bankTakes(Player p, int id) {
        for (Item b : p.bank) {
            if (b.id == id && b.amount != Integer.MAX_VALUE) {
                return true;
            }
        }
        return p.bank.size() < maxBankSize();
    }

    /**
     * Whether the inventory takes {@code amount} of {@code id} as {@link #inventoryAdd} would, leaving nothing on the
     * ground and refusing nothing: a known item within {@code restrict_item_id} and the client's items, and its slots free.
     */
    public boolean inventoryTakes(Player p, int id, int amount, boolean noted) {
        if (!known(def(id), id, config.game().restrictItemId(), p.profile.maxItemId())) {
            return false;
        }
        return Player.INVENTORY_SIZE - p.inventory.size() >= requiredInventorySlots(p, id, amount, noted);
    }

    /** {@code ActionSender.updateBankItem} (ActionSender.java:1996-2011), the whole bank after it on a custom-bank world. */
    private void updateBankItem(Player p, int slot, Item item, int amount) {
        p.send(new Outbound.BankUpdate(slot, item.id, amount));
        if (config.bank().wantCustomBanks() && p.profile.wholeBankAfterUpdate()) {
            showBank(p);
        }
    }

    /** {@code handleBankSwap} (InterfaceOptionHandler.java:100-110): {@code Bank.swap}, and both slots shown again. */
    public void bankSwap(Player p, int slot, int to) {
        if (swap(p.bank, slot, to)) {
            updateBankItem(p, slot, p.bank.get(slot), p.bank.get(slot).amount);
            updateBankItem(p, to, p.bank.get(to), p.bank.get(to).amount);
        }
    }

    /** {@code handleBankInsert} (InterfaceOptionHandler.java:112-118): {@code Bank.insert}, and the bank shown again. */
    public void bankInsert(Player p, int slot, int to) {
        if (insert(p.bank, slot, to)) {
            showBank(p);
        }
    }

    /**
     * {@code Inventory.swap} (Inventory.java:347-369), the inventory sent when it swapped. The custom client's inventory
     * insert option runs this one (InterfaceOptionHandler.java:120-125).
     */
    public void inventorySwap(Player p, int slot, int to) {
        if (swap(p.inventory, slot, to)) {
            entry.sendInventory(p);
        }
    }

    /**
     * {@code Inventory.insert} (Inventory.java:372-421), then the inventory sent either way: what the custom client's
     * inventory swap option runs (InterfaceOptionHandler.java:127-133).
     */
    public void inventoryInsert(Player p, int slot, int to) {
        var _ = insert(p.inventory, slot, to);
        entry.sendInventory(p);
    }

    /** {@code Bank.swap} and {@code Inventory.swap}: two distinct slots in range trade places. */
    @CheckResult
    static boolean swap(List<Item> list, int slot, int to) {
        if (slot < 0 || to < 0 || slot == to || slot >= list.size() || to >= list.size()) {
            return false;
        }
        Item a = list.get(slot);
        Item b = list.get(to);
        if (a == null || b == null) {
            return false;
        }
        list.set(slot, b);
        list.set(to, a);
        return true;
    }

    /**
     * {@code Bank.insert} and {@code Inventory.insert} (Bank.java:339-393): the item taken out of its slot and put in at
     * {@code to}, the items between shifting one towards the hole it left.
     */
    @CheckResult
    static boolean insert(List<Item> list, int slot, int to) {
        if (slot < 0 || to < 0 || to == slot || slot >= list.size() || to >= list.size()) {
            return false;
        }
        Item item = list.get(slot);
        if (item == null) {
            return false;
        }
        Item[] array = list.toArray(new Item[0]);
        array[slot] = null;
        if (slot > to) {
            int shiftTo = slot;
            for (int i = to + 1; i < slot; i++) {
                if (array[i] == null) {
                    shiftTo = i;
                    break;
                }
            }
            Item[] slice = new Item[shiftTo - to];
            System.arraycopy(array, to, slice, 0, slice.length);
            System.arraycopy(slice, 0, array, to + 1, slice.length);
        } else {
            int sliceStart = slot + 1;
            for (int i = to - 1; i >= sliceStart; i--) {
                if (array[i] == null) {
                    sliceStart = i;
                    break;
                }
            }
            Item[] slice = new Item[to - sliceStart + 1];
            System.arraycopy(array, sliceStart, slice, 0, slice.length);
            System.arraycopy(slice, 0, array, sliceStart - 1, slice.length);
        }
        array[to] = item;
        for (int i = 0; i < array.length; i++) {
            list.set(i, array[i]);
        }
        return true;
    }

    /**
     * {@code ActionSender.showBank} (ActionSender.java:1884-1911): a client with pages is warned of a bank past them, and
     * each id is sent as {@code getSafeItemId} gives it.
     */
    public void showBank(Player p) {
        showBank(p, p.bank);
    }

    /** {@code ActionSender.showBankOther} (ActionSender.java:1913-1941): {@code showBank}'s screen over the items given. */
    public void showBank(Player p, List<Item> bank) {
        int stored = bank.size();
        if (p.profile.bankDisplayLimit()) {
            boolean members = config.game().memberWorld();
            if (members && stored > 192 || !members && stored > 48) {
                message(p, "Warning: Unable to display all items in bank!");
            }
            if (stored > 192 - 48 && maxBankSize() > 192) {
                message(p, "Warning: Bank is unauthentically large. Deposited items may not be visible to be withdrawn!");
            }
        }
        List<int[]> items = new ArrayList<>(stored);
        for (Item b : bank) {
            items.add(new int[] {fastrsc.server.login.WorldEntry.safeItemId(world, p, b.id, b.noted), b.amount});
        }
        p.send(new Outbound.BankOpen(maxBankSize(), items));
    }

    // ---- equipment (Equipment.java:157-613) ----

    /** {@code Equipment.hasEquipped} (Equipment.java:599-611). */
    public boolean hasEquipped(Player p, int id) {
        if (tab) {
            for (Item i : p.equipment) {
                if (i != null && i.id == id) {
                    return true;
                }
            }
            return false;
        }
        for (Item i : p.inventory) {
            if (i.id == id && i.wielded) {
                return true;
            }
        }
        return false;
    }

    /** {@code Item.wieldingAffectsItem} (Item.java:243-253). */
    private boolean affects(Item wearing, Item other) {
        ItemDef w = def(wearing.id);
        ItemDef o = def(other.id);
        if (!o.isWearable() || !w.isWearable()) {
            return false;
        }
        List<Integer> affected = world.image.definitions().itemAffectedTypes().get(w.wearableId());
        return affected != null && affected.contains(o.wearableId());
    }

    /** {@code EquipRequest.RequestType} and {@code UnequipRequest.RequestType}: where the item comes from or goes to. */
    public enum Source {
        INVENTORY,
        EQUIPMENT,
        BANK
    }

    /** {@code Player.getMagicPoints} (Player.java:1640-1643). */
    int magicPoints(Player p) {
        return entry.equipmentStats(p).magic();
    }

    /** {@code ActionSender.sendSound}: members worlds only (ActionSender.java:1343-1352). */
    void playSound(Player p, String sound) {
        if (config.game().memberWorld()) {
            p.send(new Outbound.PlaySound(sound));
        }
    }

    /**
     * {@code Equipment.equipItem(request, update)} (Equipment.java:294-359) from the inventory or, on tab
     * worlds, the bank; the click when {@code sound}.
     */
    @CheckResult
    public boolean equip(Player p, Item item, Source from, boolean update, boolean sound) {
        if (item.noted) {
            return false;
        }
        item = formFit(p, item, from);
        if (item == null) {
            return false;
        }
        if (!ableToEquip(p, item)) {
            return false;
        }
        boolean done = switch (from) {
            case INVENTORY -> equipItemFromInventory(p, item, update);
            case BANK -> equipItemFromBank(p, item, update);
            case EQUIPMENT -> false;
        };
        if (!done) {
            return false;
        }
        if (sound) {
            playSound(p, "click");
        }
        ItemDef d = def(item.id);
        // morphAllowsUpdate (Equipment.java:361-377): a ring always; anything else unless a ring with an appearance is worn.
        if (d.wornItemIndex() == MORPHING_RING || ringMorphAllows(p)) {
            updateWornItems(p, d.wornItemIndex(), d.appearanceId(), d.wearableId(), true);
        }
        if (update) {
            // sendEquipmentStats(player, slot): the stats, then on tab worlds the one slot (ActionSender.java:436-458).
            p.send(entry.equipmentStats(p));
            if (tab) {
                sendEquipmentSlot(p, d.wornItemIndex());
            }
            p.appearanceChanged = true;
        }
        return true;
    }

    /** {@code equipItemFromInventory} (Equipment.java:381-441), then the inventory sent. */
    @CheckResult
    private boolean equipItemFromInventory(Player p, Item item, boolean update) {
        if (tab) {
            List<Item> conflicting = conflicting(p, item, def(item.id));
            if (Player.INVENTORY_SIZE - p.inventory.size() + 1 < conflicting.size()) {
                message(p, "You need more inventory space to equip that.");
                return false;
            }
            int index = lastIndexById(p, item.id, false);
            if (index < 0) {
                return false;
            }
            Item toEquip = p.inventory.get(index);
            // None of these can fail: each conflicting item was read from the equipment above and comes off whole, the
            // inventory's room is counted, and the removals free the slot, two item types of one slot always conflicting
            // (ItemAffectedTypes.xml). Upstream reads none of the answers (Equipment.java:413-430).
            for (Item worn : conflicting) {
                var _ = equipmentRemove(p, worn, worn.amount, update);
            }
            inventoryRemoveWhole(p, toEquip, update);
            for (Item worn : conflicting) {
                var _ = inventoryAdd(p, chainBodyOf(worn.id), worn.amount, false, update);
            }
            var _ = equipmentAdd(p, new Item(toEquip.id, toEquip.amount, toEquip.noted, false));
        } else {
            for (Item other : new ArrayList<>(p.inventory)) {
                if (affects(item, other) && other.wielded) {
                    var _ = unequip(p, other, Source.INVENTORY, false, false);
                }
            }
            item.setWielded(true);
        }
        if (update) {
            entry.sendInventory(p);
        }
        return true;
    }

    /**
     * {@code equipItemFromBank} (Equipment.java:445-525): conflicting gear goes to the bank, the item
     * comes from the bank's first stack of its id, then the bank is sent whole.
     */
    @CheckResult
    private boolean equipItemFromBank(Player p, Item item, boolean update) {
        if (!tab) {
            return false;
        }
        ItemDef d = def(item.id);
        List<Item> conflicting = conflicting(p, item, d);
        if (maxBankSize() - p.bank.size() < conflicting.size()) {
            message(p, "You need more bank space to equip that.");
            return false;
        }
        Item toEquip = null;
        for (Item b : p.bank) {
            if (b.id == item.id) {
                toEquip = b;
                break;
            }
        }
        if (toEquip == null) {
            return false;
        }
        // None of these can fail, as from the inventory: the stack to equip was found above and the bank's room counted
        // for what comes off (Equipment.java:481-516).
        for (Item worn : conflicting) {
            var _ = equipmentRemove(p, worn, worn.amount, update);
        }
        if (!d.isStackable()) {
            var _ = bankRemove(p, toEquip.id, 1, update);
            for (Item worn : conflicting) {
                var _ = bankAdd(p, chainBodyOf(worn.id), worn.amount, update);
            }
            var _ = equipmentAdd(p, toEquip.amount > 1 ? new Item(toEquip.id, 1, false, false) : item);
        } else {
            int amount = Math.min(toEquip.amount, item.amount);
            var _ = bankRemove(p, toEquip.id, amount, update);
            for (Item worn : conflicting) {
                var _ = bankAdd(p, worn.id, worn.amount, update);
            }
            var _ = equipmentAdd(p, amount != item.amount ? new Item(item.id, amount, false, false) : item);
        }
        if (update) {
            showBank(p);
        }
        return true;
    }

    /** {@code gatherConflictingItems} (Equipment.java:527-541): a stack of the same id is no conflict. */
    private List<Item> conflicting(Player p, Item item, ItemDef d) {
        List<Item> out = new ArrayList<>();
        for (Item worn : p.equipment) {
            if (worn != null && affects(item, worn)) {
                if (d.isStackable() && item.id == worn.id) {
                    continue;
                }
                out.add(worn);
            }
        }
        return out;
    }

    /**
     * {@code Equipment.unequipItem(request, update)} (Equipment.java:161-290): to the inventory or, on tab
     * worlds, from the equipment tab to the inventory or the bank; the click when {@code sound}.
     */
    @CheckResult
    public boolean unequip(Player p, Item item, Source from, boolean update, boolean sound) {
        ItemDef d = def(item.id);
        if (!d.isWearable() || !hasEquipped(p, item.id)) {
            return false;
        }
        if (from != Source.INVENTORY && !tab) {
            return false;
        }
        switch (from) {
            case INVENTORY -> {
                if (chainBodyOf(item.id) != item.id) {
                    throw new fastrsc.server.Unreachable("form_fitting_chainmail without want_equipment_tab is refused at a live boot (UnsupportedSettings)");
                }
                item.setWielded(false);
                updateWornItems(p, d.wornItemIndex(), sprite(p, d.wornItemIndex()), d.wearableId(), false);
            }
            case EQUIPMENT -> {
                if (p.inventory.size() >= Player.INVENTORY_SIZE) {
                    message(p, "You need more inventory space to unequip that.");
                    return false;
                }
                // The item asked for may no longer be the one worn: a remove request names the item worn when its
                // packet came, and an equip of another of the id may have run first. Nothing taken, nothing given
                // (Equipment.java:214).
                if (equipmentRemove(p, item, item.amount, true) == -1) {
                    return false;
                }
                item.setWielded(false);
                // A chain top comes off as its body (Equipment.java:218-226).
                var _ = inventoryAdd(p, chainBodyOf(item.id), item.amount, item.noted, update);
            }
            case BANK -> {
                if (p.bank.size() >= maxBankSize()) {
                    message(p, "You need more bank space to unequip that.");
                    return false;
                }
                // Equipment.java:241, as the inventory's.
                if (equipmentRemove(p, item, item.amount, true) == -1) {
                    return false;
                }
                item.setWielded(false);
                // The bank's room was checked above (Equipment.java:255).
                var _ = bankAdd(p, chainBodyOf(item.id), item.amount, update);
                if (update) {
                    showBank(p);
                }
            }
        }
        if (sound) {
            playSound(p, "click");
        }
        if (update) {
            // sendEquipmentStats(player, slot): the stats, then on tab worlds the one slot (ActionSender.java:436-458).
            p.send(entry.equipmentStats(p));
            if (tab) {
                sendEquipmentSlot(p, d.wornItemIndex());
            }
            p.appearanceChanged = true;
            entry.sendInventory(p);
        }
        return true;
    }

    /**
     * {@code Equipment.add} (Equipment.java:82-110): a copy of the item into its slot, or onto the stack there
     * of the same id; the slot, or -1 for an item that is not worn or a slot already taken. The sprite and
     * the client are the caller's.
     */
    @CheckResult
    public int equipmentAdd(Player p, Item item) {
        ItemDef d = def(item.id);
        int slot = d.wornItemIndex();
        if (!d.isWearable() || slot < 0 || slot >= Player.EQUIPMENT_SLOTS) {
            return -1;
        }
        if (p.equipment[slot] == null) {
            p.equipment[slot] = new Item(item.id, item.amount, item.noted, false);
            world.audit.moved(p, fastrsc.server.audit.AuditLog.EQUIPMENT, item.id, item.noted, item.amount);
            return slot;
        } else if (d.isStackable() && p.equipment[slot].id == item.id) {
            p.equipment[slot].setAmount(p.equipment[slot].amount + item.amount);
            world.audit.moved(p, fastrsc.server.audit.AuditLog.EQUIPMENT, item.id, item.noted, item.amount);
            return slot;
        }
        return -1;
    }

    /**
     * {@code Equipment.remove(item, amount, update)} (Equipment.java:116-155): part of a worn stack, or the
     * whole worn item with its sprite cleared; the equipment stats sent either way when {@code update}.
     * -1, and nothing taken, for more than is worn.
     */
    @CheckResult
    public int equipmentRemove(Player p, Item item, int amount, boolean update) {
        for (int slot = 0; slot < Player.EQUIPMENT_SLOTS; slot++) {
            if (p.equipment[slot] != item) {
                continue;
            }
            ItemDef d = def(item.id);
            if (!d.isStackable() && amount > 1) {
                return -1;
            }
            if (item.amount > amount) {
                item.setAmount(item.amount - amount);
                world.audit.moved(p, fastrsc.server.audit.AuditLog.EQUIPMENT, item.id, item.noted, -(long) amount);
            } else if (item.amount < amount) {
                return -1;
            } else {
                p.equipment[slot] = null;
                world.audit.moved(p, fastrsc.server.audit.AuditLog.EQUIPMENT, item.id, item.noted, -(long) amount);
                int pos = d.wornItemIndex();
                updateWornItems(p, pos, pos > 4 ? 0 : sprite(p, pos), d.wearableId(), false);
            }
            if (update) {
                entry.sendEquipmentStats(p);
            }
            return slot;
        }
        return -1;
    }

    /** {@code updateEquipmentSlot} (ActionSender.java:1088-1105): tab worlds only. */
    public void sendEquipmentSlot(Player p, int slot) {
        if (!tab) {
            return;
        }
        Item i = p.equipment[slot];
        if (i == null) {
            p.send(new Outbound.EquipmentUpdate(slot, 0xFFFF, 0));
        } else {
            p.send(new Outbound.EquipmentUpdate(slot, i.id, def(i.id).isStackable() ? i.amount : 0));
        }
    }

    /** {@code PlayerAppearance.getSprite} (PlayerAppearance.java:91-105). */
    static int sprite(Player p, int pos) {
        return switch (pos) {
            case 0 -> p.headSprite;
            case 1 -> p.bodySprite;
            case 2 -> 3;
            default -> 0;
        };
    }

    /**
     * {@code Player.updateWornItems} (Player.java:3016-3043): a metal skirt's trousers on custom-sprite
     * worlds; a shown slot only while no ring with an appearance is worn ({@code ringMorphAllows},
     * Player.java:3045-3056); the ring slot enters a morph for a ring of a morph's appearance, and any other
     * ring put on or taken off leaves one.
     */
    public void updateWornItems(Player p, int pos, int appearanceId, int wearableId, boolean equipped) {
        if (config.custom().wantCustomSprites() && wearableId == 640) {
            p.wornItems[2] = equipped ? 0 : 3;
        }
        if (pos <= 11) {
            if (ringMorphAllows(p)) {
                p.wornItems[pos] = appearanceId;
                p.appearanceChanged = true;
            }
        } else if (pos == MORPHING_RING) {
            if (knownAppearance(appearanceId)) {
                // Player.enterMorph (Player.java:4053-4059): every shown slot cleared, the morph as the body.
                java.util.Arrays.fill(p.wornItems, 0);
                p.wornItems[1] = appearanceId;
                p.appearanceChanged = true;
            } else {
                exitMorph(p);
            }
        }
    }

    /** {@code ringMorphAllows} (Player.java:3045-3056): no ring worn, or one without an appearance. */
    private boolean ringMorphAllows(Player p) {
        Item ring = p.equipment[MORPHING_RING];
        return ring == null || def(ring.id).appearanceId() == 0;
    }

    /**
     * {@code AppearanceId.getById(id) != NOTHING} (AppearanceId.java:303-305): an id the enum names, 0 aside
     * (AppearanceId.java:10-287).
     */
    public static boolean knownAppearance(int id) {
        return id >= 1 && id <= 229 || id >= 473 && id <= 476 || id >= 484 && id <= 502 || id >= 512 && id <= 531 || id == 542;
    }

    /**
     * An appearance whose slot is the morphing ring's: {@code BUNNY_MORPH}, {@code EGG_MORPH} and {@code SKELETON_MORPH}
     * (AppearanceId.java:242-243, :287).
     */
    public static boolean morphAppearance(int id) {
        return id == 475 || id == 476 || id == 542;
    }

    /**
     * {@code Player.exitMorph} (Player.java:4061-4087): the base sprites back in the shown slots, then what is
     * worn there, from the equipment tab in slot order or the inventory's wielded items in order.
     */
    private void exitMorph(Player p) {
        for (int i = 0; i < 12; i++) {
            updateWornItems(p, i, sprite(p, i), 0, false);
        }
        if (tab) {
            for (Item item : p.equipment) {
                if (item == null) {
                    continue;
                }
                ItemDef d = def(item.id);
                if (d.wornItemIndex() < 12) {
                    updateWornItems(p, d.wornItemIndex(), d.appearanceId(), d.wearableId(), true);
                }
            }
        } else {
            for (Item item : p.inventory) {
                if (item.wielded) {
                    ItemDef d = def(item.id);
                    updateWornItems(p, d.wornItemIndex(), d.appearanceId(), d.wearableId(), true);
                }
            }
        }
        p.appearanceChanged = true;
    }

    /** {@code Equipment.ableToEquip} (Equipment.java:614-771), sending upstream's refusal lines. */
    boolean ableToEquip(Player p, Item item) {
        ItemDef d = def(item.id);
        boolean hasRequirement = !config.retro().noLevelRequirementWield();
        int requiredLevel = hasRequirement ? d.requiredLevel() : 1;
        int requiredSkill = d.requiredSkillIndex();
        String lower = d.name().toLowerCase();
        Integer optionalLevel = null;
        Integer optionalSkill = null;
        boolean able = true;
        ServerConfig.Checks c = config.checks();
        boolean bypass = !c.strictCheckAll() && lower.startsWith("poisoned")
                && ((lower.endsWith("throwing dart") && !c.strictPdartCheck())
                        || (lower.endsWith("throwing knife") && !c.strictPknifeCheck())
                        || (lower.endsWith("spear") && !c.strictPspearCheck()));
        if (lower.endsWith("spear") || lower.endsWith("throwing knife")) {
            optionalLevel = requiredLevel <= 10 ? requiredLevel : requiredLevel + 5;
            optionalSkill = 0;
        }
        if (item.id == 1000 || lower.contains("battlestaff")) {
            optionalLevel = requiredLevel;
            optionalSkill = 0;
        }
        if (optionalLevel != null && !hasRequirement) {
            optionalLevel = 1;
        }
        if (p.maxLevel[requiredSkill] < requiredLevel && !bypass) {
            message(p, "You are not a high enough level to use this item");
            message(p, "You need to have a " + entry.skillName(requiredSkill) + " level of " + requiredLevel);
            able = false;
        }
        if (optionalSkill != null && p.maxLevel[optionalSkill] < optionalLevel && !bypass) {
            message(p, "You are not a high enough level to use this item");
            message(p, "You need to have a " + entry.skillName(optionalSkill) + " level of " + optionalLevel);
            able = false;
        }
        if (d.isFemaleOnly() && p.male) {
            message(p, "It doesn't fit!");
            message(p, "Perhaps I should get someone to adjust it for me");
            able = false;
        }
        boolean questFree = config.custom().equipQuestItemsWithoutQuests();
        int id = item.id;
        if (!questFree && (id == 401 || id == 407) && stage(p, 16) != -1) {
            return refuse(p, "you need to complete the dragon slayer quest");
        } else if (!questFree && id == 593 && stage(p, 18) != -1) {
            return refuse(p, "you need to complete the Lost city of zanaris quest");
        } else if (!questFree && id == 594 && stage(p, 19) != -1) {
            return refuse(p, "you need to complete the Hero's guild entry quest");
        } else if (!questFree && id == 1278 && stage(p, 49) != -1) {
            return refuse(p, "you need to complete the legend's guild quest");
        } else if (id == 1217 && (hasEquipped(p, 1213) || hasEquipped(p, 1214))
                || id == 1218 && (hasEquipped(p, 1213) || hasEquipped(p, 1215))
                || id == 1216 && (hasEquipped(p, 1214) || hasEquipped(p, 1215))) {
            message(p, "you may not wield this staff while wearing a cape of another god");
            return false;
        } else if (id == 1215 && (hasEquipped(p, 1216) || hasEquipped(p, 1218))
                || id == 1214 && (hasEquipped(p, 1216) || hasEquipped(p, 1217))
                || id == 1213 && (hasEquipped(p, 1217) || hasEquipped(p, 1218))) {
            message(p, "you may not wear this cape while wielding staffs of the other gods");
            return false;
        } else if ((id == 1290 || id == 1291 || id == 1554 || id == 1292 || id == 1557) && p.ironMan != 1) {
            message(p, "You need to be an Ironman to wear this");
            return false;
        } else if ((id == 1293 || id == 1294 || id == 1555 || id == 1295 || id == 1558) && p.ironMan != 2) {
            message(p, "You need to be an Ultimate Ironman to wear this");
            return false;
        } else if ((id == 1296 || id == 1297 || id == 1556 || id == 1298 || id == 1559) && p.ironMan != 3) {
            message(p, "You need to be a Hardcore Ironman to wear this");
            return false;
        } else if (id == 2254 && stage(p, 49) != -1) {
            return refuse(p, "you need to complete the Legends Quest");
        }
        return able;
    }

    private boolean refuse(Player p, String second) {
        message(p, "you have not earned the right to wear this yet");
        message(p, second);
        return false;
    }

    private static int stage(Player p, int quest) {
        return p.quests.getOrDefault(quest, 0);
    }

    /** {@code Player.message}: a QUEST-less game message, type 0 (Player.java). */
    static void message(Player p, String text) {
        p.send(new Outbound.ServerMessage(0, 0, text));
    }

    /**
     * {@code playerServerMessage(MessageType.QUEST, text)}: type 3. A client of 204 or below is sent "@que@" before it
     * (ActionSender.java:1255-1259), which is its generator's.
     */
    static void questMessage(Player p, String text) {
        p.send(new Outbound.ServerMessage(0, 3, text));
    }
}
