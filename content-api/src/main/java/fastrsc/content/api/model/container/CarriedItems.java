package fastrsc.content.api.model.container;

import fastrsc.content.api.model.entity.player.Player;
import fastrsc.server.CheckResult;
import java.util.Optional;

/** Upstream's {@code CarriedItems} (model/container/CarriedItems.java): the inventory and what is worn. */
public final class CarriedItems {

    private final Player player;
    private final Inventory inventory;
    private final Equipment equipment;

    public CarriedItems(Player player) {
        this.player = player;
        this.inventory = new Inventory(player);
        this.equipment = new Equipment(player);
    }

    public Inventory getInventory() {
        return inventory;
    }

    public Equipment getEquipment() {
        return equipment;
    }

    /** CarriedItems.java:46-48: un-noted only. */
    public boolean hasCatalogID(int catalogID) {
        return hasCatalogID(catalogID, Optional.of(false));
    }

    /** CarriedItems.java:50-66: the inventory, then the equipment. */
    public boolean hasCatalogID(int catalogID, Optional<Boolean> noted) {
        if (noted.isEmpty()) {
            if (getInventory().hasCatalogID(catalogID)) {
                return true;
            }
            return getEquipment().hasCatalogID(catalogID);
        }
        if (getInventory().hasCatalogID(catalogID, noted.get())) {
            return true;
        }
        return getEquipment().hasCatalogID(catalogID);
    }

    @CheckResult
    public long remove(Item item) {
        return remove(item, true);
    }

    /**
     * CarriedItems.java:98-124: an item content made (no database id) stands for the inventory's last
     * matching slot; the inventory first, then the equipment.
     */
    @CheckResult
    public long remove(Item item, boolean updateClient) {
        Item toRemove = item;
        if (!item.assigned()) {
            toRemove = getInventory().get(getInventory().getLastIndexById(item.getCatalogId(), Optional.of(item.getNoted())));
            if (toRemove != null) {
                item = Item.slotAmount(toRemove, item.getAmount());
            }
        }
        if (toRemove != null && getInventory().countId(toRemove.getCatalogId(), Optional.of(toRemove.getNoted())) >= item.getAmount()) {
            return getInventory().remove(item, updateClient);
        }
        toRemove = getEquipment().get(getEquipment().searchEquipmentForItem(item.getCatalogId()));
        if (toRemove != null && toRemove.getAmount() >= item.getAmount()) {
            item = Item.slotAmount(toRemove, item.getAmount());
            return getEquipment().remove(item, item.getAmount());
        }
        return -1;
    }

    /** CarriedItems.java:126-129. */
    @CheckResult
    public boolean remove(Item... items) {
        return remove(items, true);
    }

    /**
     * CarriedItems.java:138-237: every item found before any is removed, each in the inventory's last slot of
     * its id and note (a stack holding enough), else, with the equipment tab, worn; then the inventory's
     * removals in order, then the equipment's. Two of one unstacked item both name the same last slot.
     */
    @CheckResult
    public boolean remove(Item[] items, boolean updateClient) {
        if (items.length == 0) {
            return false;
        }
        java.util.List<Item> inventoryItems = new java.util.ArrayList<>(items.length);
        java.util.List<Item> equipmentItems = null;
        if (player.getConfig().WANT_EQUIPMENT_TAB) {
            equipmentItems = new java.util.ArrayList<>(items.length);
        }
        for (Item item : items) {
            int idx = inventory.getLastIndexById(item.getCatalogId(), Optional.of(item.getNoted()));
            if (idx != -1) {
                Item invItem = inventory.get(idx);
                var itemDef = invItem.getDef(player.getWorld());
                if (itemDef == null) {
                    return false;
                }
                if ((itemDef.isStackable() || invItem.getNoted()) && invItem.getAmount() < item.getAmount()) {
                    return false;
                }
                inventoryItems.add(Item.slotAmount(invItem, item.getAmount()));
                continue;
            }
            if (equipmentItems == null) {
                return false;
            }
            idx = equipment.searchEquipmentForItem(item.getCatalogId());
            if (idx == -1) {
                return false;
            }
            Item equipItem = equipment.get(idx);
            var itemDef = equipItem.getDef(player.getWorld());
            if (itemDef == null) {
                return false;
            }
            if (itemDef.isStackable() && equipItem.getAmount() < item.getAmount()) {
                return false;
            }
            equipmentItems.add(Item.slotAmount(equipItem, item.getAmount()));
        }
        // Each was found above, and upstream drops these answers too (CarriedItems.java:223, :230).
        for (Item item : inventoryItems) {
            var _ = inventory.remove(item, updateClient);
        }
        if (equipmentItems != null) {
            for (Item item : equipmentItems) {
                var _ = equipment.remove(item, item.getAmount(), updateClient);
            }
        }
        return true;
    }

    /**
     * CarriedItems.java:72-86: the worn one on a tab world, one of it, else the inventory's last of the id;
     * none found says nothing.
     */
    public void shatter(Item item) {
        Item itemToShatter = getEquipment().get(getEquipment().searchEquipmentForItem(item.getCatalogId()));
        if (player.getConfig().WANT_EQUIPMENT_TAB && itemToShatter != null) {
            var _ = player.getCarriedItems().getEquipment().remove(itemToShatter, 1);
        } else {
            itemToShatter = getInventory().get(getInventory().getLastIndexById(item.getCatalogId()));
            if (itemToShatter == null) return;
            var _ = remove(itemToShatter);
        }
        player.message("Your " + player.getWorld().getServer().getEntityHandler().getItemDef(itemToShatter.getCatalogId()).getName() + " shatters");
    }
}
