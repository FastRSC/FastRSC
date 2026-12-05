package fastrsc.content.api.model.container;

import fastrsc.content.api.external.ItemDefinition;
import fastrsc.content.api.model.entity.player.Player;
import fastrsc.server.CheckResult;
import fastrsc.content.api.net.rsc.ActionSender;
import java.util.ArrayList;
import java.util.List;
import java.util.ListIterator;
import java.util.Optional;

/**
 * Upstream's {@code Inventory} (model/container/Inventory.java): the 30 slots, in order, over the engine
 * player's list. The engine keeps no database item ids: an item's slot object is its identity, which is
 * how upstream's removal by item id finds it.
 */
public final class Inventory {

    /** {@code Inventory.MAX_SIZE}. */
    public static final int MAX_SIZE = 30;

    private final Player player;
    private final List<fastrsc.server.model.player.Item> list;

    public Inventory(Player player) {
        this.player = player;
        this.list = player.engine().inventory;
    }

    /** A snapshot of the slots as items. */
    public List<Item> getItems() {
        List<Item> out = new ArrayList<>(list.size());
        for (fastrsc.server.model.player.Item i : list) {
            out.add(Item.of(player.getWorld(), i));
        }
        return out;
    }

    public int size() {
        return list.size();
    }

    /** Inventory.java:562-569: null off the list. */
    public Item get(int index) {
        if (index < 0 || index >= list.size()) {
            return null;
        }
        return Item.of(player.getWorld(), list.get(index));
    }

    /** Inventory.java:589-591: un-noted only. */
    public int countId(int id) {
        return countId(id, Optional.of(false));
    }

    /** Inventory.java:593-606: saturating at {@code Integer.MAX_VALUE}. */
    public int countId(int id, Optional<Boolean> noted) {
        int temp = 0;
        for (fastrsc.server.model.player.Item i : list) {
            if (i.id == id && (noted.isEmpty() || i.noted == noted.get())) {
                int amount = i.amount;
                if (amount > Integer.MAX_VALUE - temp) {
                    return Integer.MAX_VALUE;
                }
                temp += amount;
            }
        }
        return temp;
    }

    /** Inventory.java:628-638: the last slot holding {@code id}, or -1. */
    public int getLastIndexById(int id, Optional<Boolean> wantNoted) {
        for (int index = list.size() - 1; index >= 0; index--) {
            fastrsc.server.model.player.Item item = list.get(index);
            if (item.id == id && (wantNoted.isEmpty() || item.noted == wantNoted.get())) {
                return index;
            }
        }
        return -1;
    }

    /** Inventory.java:650-662. */
    public boolean hasCatalogID(int id) {
        for (fastrsc.server.model.player.Item i : list) {
            if (i.id == id) {
                return true;
            }
        }
        return player.getConfig().WANT_EQUIPMENT_TAB && player.getCarriedItems().getEquipment().searchEquipmentForItem(id) != -1;
    }

    /** Inventory.java:664-676: with the equipment tab, an item worn counts, whatever {@code noted} asks. */
    public boolean hasCatalogID(int id, boolean noted) {
        for (fastrsc.server.model.player.Item i : list) {
            if (i.id == id && i.noted == noted) {
                return true;
            }
        }
        return player.getConfig().WANT_EQUIPMENT_TAB && player.getCarriedItems().getEquipment().searchEquipmentForItem(id) != -1;
    }

    /**
     * A change to this pack by a script, or an event a script made, that acts for another player is a hand-over between
     * the two: their saves commit together (docs/item-integrity.md §14),
     * a deliberate deviation (design §2, D-handovers-saved-together). Upstream saves neither (GnomeBall.java:52-75,
     * ChristmasCracker.java:55-99).
     */
    private void handOver() {
        fastrsc.server.model.player.Player acting = fastrsc.content.runtime.Script.acting();
        if (acting != null && acting != player.engine()) {
            player.getWorld().engine().link.accept(player.engine(), acting);
        }
    }

    /**
     * This pack changed by {@code amount} of the item: the audit log's line of it, and, when the script, or the event a
     * script made, acts for another player, the hand-over between the two, from that player for a gain and to it for a
     * loss. A command's is the staff's.
     */
    private void changed(int id, boolean noted, long amount) {
        fastrsc.server.model.GameWorld world = player.getWorld().engine();
        world.audit.moved(player.engine(), fastrsc.server.audit.AuditLog.INVENTORY, id, noted, amount);
        fastrsc.content.runtime.Script script = fastrsc.content.runtime.Script.running();
        fastrsc.server.model.player.Player acting = fastrsc.content.runtime.Script.acting();
        if (acting == null || acting == player.engine()) {
            return;
        }
        String cause = script != null && script.name().endsWith(".onCommand") ? fastrsc.server.audit.AuditLog.STAFF
                : fastrsc.server.audit.AuditLog.USE_ON_PLAYER;
        if (amount > 0) {
            world.passed(acting, player.engine(), id, noted, amount, cause, world.audit.number());
        } else {
            world.passed(player.engine(), acting, id, noted, -amount, cause, world.audit.number());
        }
    }

    @CheckResult
    public Boolean add(Item item) {
        return add(item, true);
    }

    /**
     * Inventory.java:85-228. A new slot is a new item of its own; the client is told of the slot that changed. An item
     * past the client's items drops at the player's feet for 150 ticks (:115-122).
     */
    @CheckResult
    public Boolean add(Item itemToAdd, boolean sendInventory) {
        handOver();
        final int maxStack = !player.getConfig().SHORT_MAX_STACKS ? Integer.MAX_VALUE : (Short.MAX_VALUE - Short.MIN_VALUE);
        if (itemToAdd.getAmount() <= 0) {
            return false;
        }
        ItemDefinition itemDef = itemToAdd.getDef(player.getWorld());
        if (itemDef == null) {
            if (player.isEvent()) {
                player.message("Item def doesn't exist for item " + itemToAdd.getItemId());
            }
            return false;
        }
        if (player.getConfig().RESTRICT_ITEM_ID >= 0 && player.getConfig().RESTRICT_ITEM_ID < itemToAdd.getCatalogId()) {
            if (player.isEvent()) {
                player.message("World doesn't allow itemid " + itemToAdd.getCatalogId() + "; only allows up to " + player.getConfig().RESTRICT_ITEM_ID);
            }
            return false;
        }
        if (player.getWorld().getPlayer(player.getUsernameHash()) == null) {
            return false;
        }
        if (player.getClientLimitations().maxItemId < itemToAdd.getCatalogId()) {
            player.message("Your client could not receive " + itemToAdd.getDef(player.getWorld()).getName() + ", it drops to the ground!");
            player.getWorld().registerItem(new fastrsc.content.api.model.entity.GroundItem(player.getWorld(), itemToAdd.getCatalogId(),
                    player.getX(), player.getY(), itemToAdd.getAmount(), player, itemToAdd.getNoted()), player.getConfig().GAME_TICK * 150);
            return false;
        }
        fastrsc.server.model.player.Item existingStack = null;
        int index = -1;
        if (itemDef.isStackable() || itemToAdd.getNoted()) {
            for (fastrsc.server.model.player.Item inventoryItem : list) {
                ++index;
                if (inventoryItem.id != itemToAdd.getCatalogId()) {
                    continue;
                }
                if (itemToAdd.getNoted() != inventoryItem.noted) {
                    continue;
                }
                if (inventoryItem.amount == maxStack) {
                    continue;
                }
                existingStack = inventoryItem;
                break;
            }
        }
        if (existingStack == null) {
            if (list.size() >= MAX_SIZE) {
                // Inventory.java:154-164: it drops to the player's tile for 150 ticks.
                if (player.getConfig().MESSAGE_FULL_INVENTORY) {
                    player.message("Your Inventory is full, the " + itemToAdd.getDef(player.getWorld()).getName() + " drops to the ground!");
                }
                player.getWorld().registerItem(new fastrsc.content.api.model.entity.GroundItem(player.getWorld(), itemToAdd.getCatalogId(),
                        player.getX(), player.getY(), itemToAdd.getAmount(), player, itemToAdd.getNoted()), player.getConfig().GAME_TICK * 150);
                return false;
            }
            list.add(new fastrsc.server.model.player.Item(itemToAdd.getCatalogId(), itemToAdd.getAmount(), itemToAdd.getNoted(), false));
            changed(itemToAdd.getCatalogId(), itemToAdd.getNoted(), itemToAdd.getAmount());
            if (sendInventory) {
                ActionSender.sendInventoryUpdateItem(player, list.size() - 1);
            }
        } else {
            int remainingSize = maxStack - existingStack.amount;
            if (remainingSize >= itemToAdd.getAmount()) {
                existingStack.setAmount(existingStack.amount + itemToAdd.getAmount());
                changed(itemToAdd.getCatalogId(), itemToAdd.getNoted(), itemToAdd.getAmount());
                if (sendInventory) {
                    ActionSender.sendInventoryUpdateItem(player, index);
                }
            } else {
                // Inventory.java:198-226, the engine's: the stack filled and the rest a second stack, or dropped with the
                // add answered false. The stack is filled before the rest drops and the rest of notes stays noted,
                // a deliberate deviation (design §2, U164).
                return player.getWorld().handlers().items().inventoryAddOverflow(player.engine(), index, itemToAdd.getAmount());
            }
        }
        return true;
    }

    /** Inventory.java:230-232. */
    @CheckResult
    public long remove(Item item, boolean sendInventory) {
        return remove(item, sendInventory, false);
    }

    /**
     * Inventory.java:234-340: from the last slot back to the one holding the item, then on through
     * matching stacks while the amount is not met. A wielded item is unequipped first. An item content
     * made, which has no database id, removes nothing. Upstream returns the removed item's database id;
     * here it is one more than its slot, which callers only compare with -1.
     */
    @CheckResult
    public long remove(Item item, boolean sendInventory, boolean bypassItemId) {
        handOver();
        if (list.isEmpty()) {
            return -1;
        }
        int catalogId = item.getCatalogId();
        int amount = item.getAmount();
        if (!item.assigned()) {
            return -1;
        }
        fastrsc.server.model.player.Item itemID = item.engine();
        int size = list.size();
        ListIterator<fastrsc.server.model.player.Item> iterator = list.listIterator(size);
        boolean continueRemoval = bypassItemId;
        int amountToRemove = amount;
        for (int index = size - 1; iterator.hasPrevious(); index--) {
            fastrsc.server.model.player.Item inventoryItem = iterator.previous();
            if ((inventoryItem != itemID && !continueRemoval) || (continueRemoval
                    && (inventoryItem.id != catalogId || inventoryItem.noted != item.getNoted()))) {
                continue;
            }
            ItemDefinition inventoryDef = player.getWorld().getServer().getEntityHandler().getItemDef(inventoryItem.id);
            if (inventoryDef == null) {
                continue;
            }
            if (inventoryDef.isStackable() || inventoryItem.noted) {
                if (inventoryItem.amount < amountToRemove) {
                    amountToRemove -= inventoryItem.amount;
                    iterator.remove();
                    changed(inventoryItem.id, inventoryItem.noted, -(long) inventoryItem.amount);
                    if (sendInventory) {
                        ActionSender.sendRemoveItem(player, index);
                    }
                    continueRemoval = true;
                } else if (inventoryItem.amount == amountToRemove) {
                    amountToRemove -= inventoryItem.amount;
                    iterator.remove();
                    changed(inventoryItem.id, inventoryItem.noted, -(long) inventoryItem.amount);
                    if (sendInventory) {
                        ActionSender.sendRemoveItem(player, index);
                    }
                    continueRemoval = amountToRemove > 0;
                } else {
                    inventoryItem.setAmount(inventoryItem.amount - amountToRemove);
                    changed(inventoryItem.id, inventoryItem.noted, -(long) amountToRemove);
                    amountToRemove = 0;
                    if (sendInventory) {
                        ActionSender.sendInventoryUpdateItem(player, index);
                    }
                    continueRemoval = false;
                }
            } else {
                // Inventory.java:307-311: off the body first, with no sound. Only a world without the equipment
                // tab wields from the inventory, and its unequip leaves the list as it is.
                if (inventoryItem.wielded) {
                    var _ = player.getCarriedItems().getEquipment().unequipItem(new fastrsc.content.api.model.struct.UnequipRequest(player,
                            Item.of(player.getWorld(), inventoryItem), fastrsc.content.api.model.struct.UnequipRequest.RequestType.FROM_INVENTORY,
                            false));
                }
                amountToRemove -= inventoryItem.amount;
                iterator.remove();
                changed(inventoryItem.id, inventoryItem.noted, -(long) inventoryItem.amount);
                if (sendInventory) {
                    ActionSender.sendRemoveItem(player, index);
                }
                continueRemoval = amountToRemove > 0;
            }
            if (!continueRemoval) {
                return index + 1;
            }
        }
        return -1;
    }

    /** Inventory.java:582-587: any of the id, noted or not, else worn on a tab world. */
    public boolean contains(Item i) {
        return hasCatalogID(i.getCatalogId());
    }

    /** Inventory.java:624-626: noted or not. */
    public int getLastIndexById(int id) {
        return getLastIndexById(id, Optional.empty());
    }

    /** Inventory.java:698-702. */
    public boolean full() {
        return list.size() >= MAX_SIZE;
    }

    /** Inventory.java:763-765. */
    public int getFreeSlots() {
        return MAX_SIZE - size();
    }

    /** Inventory.java:640-648: the inventory only, never the equipment tab. */
    public boolean hasInInventory(int id) {
        for (fastrsc.server.model.player.Item i : list) {
            if (i.id == id) {
                return true;
            }
        }
        return false;
    }
}
