package fastrsc.content.api.model.container;

import fastrsc.content.api.constants.ItemId;
import fastrsc.content.api.external.ItemDefinition;
import fastrsc.content.api.model.world.World;
import fastrsc.content.api.external.ItemCookingDef;
import fastrsc.content.api.external.ItemUnIdentHerbDef;

/**
 * Upstream's {@code Item} (model/container/Item.java): a view over an engine item, or one content made,
 * not yet in a container. The engine keeps no database item ids: an item in a container is that
 * container's object, which is how upstream's lookups by item id find it.
 */
public final class Item {

    /** {@code Item.ITEM_ID_UNASSIGNED}: an item made by content, not yet in a container. */
    public static final long ITEM_ID_UNASSIGNED = -1;

    private final fastrsc.server.model.player.Item item;
    /** The world of a container's item, whose ids name it; null for one content made. */
    private final World world;
    private final ItemStatus itemStatus;
    private final boolean assigned;
    /** For an item naming a slot's item with an amount of its own (CarriedItems.java:98-124); else null. */
    private final Integer amount;

    public Item(int catalogId) {
        this(catalogId, 1, false);
    }

    public Item(int catalogId, int amount) {
        this(catalogId, amount, false);
    }

    public Item(int catalogId, int amount, boolean noted) {
        this(catalogId, amount, noted, ITEM_ID_UNASSIGNED);
    }

    /**
     * Item.java:61-68. An item id names the container's item that {@link #getItemId} gave it, as the
     * database id names one upstream: the item made is that item at this amount, which a container's
     * removal then finds (CarriedItems.java:98-124). The id is the running script's world's.
     */
    public Item(int catalogId, int amount, boolean noted, long itemId) {
        if (itemId != ITEM_ID_UNASSIGNED) {
            fastrsc.content.runtime.Script script = fastrsc.content.runtime.Script.running();
            World world = script == null ? null : script.getScriptContext().getWorld();
            fastrsc.server.model.player.Item held = world == null ? null : world.itemIds().item(itemId);
            if (held == null || held.id != catalogId || held.noted != noted) {
                throw new fastrsc.server.Unreachable("content makes an Item by item id only in a plugin, from one it has just read off the same container (Item.java:61-68)");
            }
            this.item = held;
            this.world = world;
            this.itemStatus = new ItemStatus(held);
            this.assigned = true;
            this.amount = amount;
            return;
        }
        this.item = new fastrsc.server.model.player.Item(catalogId, amount, noted, false);
        this.world = null;
        this.itemStatus = new ItemStatus(item);
        this.assigned = false;
        this.amount = null;
    }

    /**
     * Upstream's database item ids, a world's, as each server's database keeps its own (MySqlGameDatabase.java:41,
     * :2854-2860). The engine keeps none, so a container's item gets one the first time content asks for it, from the
     * world's counter; ids reach no player and no saved character. An item collected takes its id with it.
     */
    public static final class Ids {
        private final java.util.Map<fastrsc.server.model.player.Item, Long> ids = new java.util.WeakHashMap<>();
        private final java.util.Map<Long, Ref> items = new java.util.HashMap<>();
        private final java.lang.ref.ReferenceQueue<fastrsc.server.model.player.Item> collected = new java.lang.ref.ReferenceQueue<>();
        private long next = 1;

        private static final class Ref extends java.lang.ref.WeakReference<fastrsc.server.model.player.Item> {
            final long id;

            Ref(fastrsc.server.model.player.Item item, long id, java.lang.ref.ReferenceQueue<fastrsc.server.model.player.Item> queue) {
                super(item, queue);
                this.id = id;
            }
        }

        synchronized long id(fastrsc.server.model.player.Item item) {
            forgetCollected();
            Long id = ids.get(item);
            if (id == null) {
                id = next++;
                ids.put(item, id);
                items.put(id, new Ref(item, id, collected));
            }
            return id;
        }

        /** The item of the id, or null for none, or one collected. */
        public synchronized fastrsc.server.model.player.Item item(long id) {
            forgetCollected();
            Ref ref = items.get(id);
            return ref == null ? null : ref.get();
        }

        /** How many ids name an item not yet collected. */
        public synchronized int size() {
            forgetCollected();
            return items.size();
        }

        private void forgetCollected() {
            for (java.lang.ref.Reference<?> r; (r = collected.poll()) != null; ) {
                items.remove(((Ref) r).id);
            }
        }
    }

    private Item(World world, fastrsc.server.model.player.Item item, Integer amount) {
        this.item = item;
        this.world = world;
        this.itemStatus = new ItemStatus(item);
        this.assigned = true;
        this.amount = amount;
    }

    /** {@code new Item(slot's id, amount, slot's note, slot's item id)}: the slot's item, an amount of it. */
    public static Item slotAmount(Item slot, int amount) {
        return new Item(slot.world, slot.item, amount);
    }

    /** The view of an item a container of {@code world}'s engine holds. */
    public static Item of(World world, fastrsc.server.model.player.Item item) {
        return item == null ? null : new Item(world, item, null);
    }

    /** The engine's item. */
    public fastrsc.server.model.player.Item engine() {
        return item;
    }

    /** True for an item a container holds, false for one content made. */
    public boolean assigned() {
        return assigned;
    }

    public ItemStatus getItemStatus() {
        return itemStatus;
    }

    public int getCatalogId() {
        return item.id;
    }

    public int getAmount() {
        return amount != null ? amount : item.amount;
    }

    public void setAmount(int amount) {
        if (this.amount != null) {
            throw new IllegalStateException("an amount of a slot's item is fixed");
        }
        item.setAmount(amount);
    }

    public boolean getNoted() {
        return item.noted;
    }

    public boolean isWielded() {
        return item.wielded;
    }

    public void setWielded(boolean wielded) {
        item.setWielded(wielded);
    }

    public ItemDefinition getDef(World world) {
        return world.getServer().getEntityHandler().getItemDef(getCatalogId());
    }

    /** Item.java:231-233. */
    public boolean isEdible(World world) {
        return world.getServer().getEntityHandler().getItemEdibleHeals(getCatalogId()) > 0;
    }

    /** Item.java:192-197. */
    public int eatingHeals(World world) {
        if (!isEdible(world)) {
            return 0;
        }
        return world.getServer().getEntityHandler().getItemEdibleHeals(getCatalogId());
    }

    /** Item.java:201-209: cooked meat, bread and pies heal more with cooking, where configured. */
    public boolean canLevelDependentHeal(World world) {
        if (!isEdible(world)) {
            return false;
        }
        return world.getServer().getConfig().MEAT_HEAL_LEVEL_DEPENDENT
                && (getCatalogId() == ItemId.COOKEDMEAT.id()
                || getCatalogId() == ItemId.BREAD.id()
                || getDef(world).getName().toLowerCase().contains("pie"));
    }

    /** Item.java:34-41: the same catalog id and notedness. */
    @Override
    public boolean equals(Object o) {
        if (o instanceof Item item) {
            return item.getCatalogId() == getCatalogId() && item.getNoted() == getNoted();
        }
        return false;
    }

    /** Item.java:93-95. */
    public void setCatalogId(int newid) {
        itemStatus.setCatalogId(newid);
    }

    /** Item.java:106-108: none for an item content made, else the one its container's item has. */
    public long getItemId() {
        return assigned ? world.itemIds().id(item) : ITEM_ID_UNASSIGNED;
    }

    /** Item.java:211-213. */
    public ItemCookingDef getCookingDef(World world) {
        return world.getServer().getEntityHandler().getItemCookingDef(getCatalogId());
    }

    /** Item.java:227-229. */
    public ItemUnIdentHerbDef getUnIdentHerbDef(World world) {
        return world.getServer().getEntityHandler().getItemUnIdentHerbDef(getCatalogId());
    }
}
