package openrsc.nav;

import openrsc.bot.api.Nullable;
import openrsc.bot.api.cache.CacheValues;
import openrsc.bot.api.container.Inventory;
import openrsc.gamedata.data.ItemId;

/**
 * A kind of charge an item holds, which a transport can spend like an item ({@link Transport.Consumed}). A
 * fare names it by {@link #id()}, a negative number, so it never meets an item id. What an account holds
 * of it is worked out from the items it carries and the player-cache int the server counts the uses in.
 */
public enum Charge {
    /**
     * The charged dragonstone amulet's rubs: 4 an amulet. The server counts the rubs since an amulet last
     * reverted in {@code charged_ds_amulet}, shared by every amulet carried, and reverts the rubbed one on
     * the 4th; an untracked key counts as 0 rubs.
     *
     * @see <a href="https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/misc/DragonstoneAmulet.java#L121">DragonstoneAmulet.onOpInv</a>
     * @see <a href="https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/misc/DragonstoneAmulet.java#L128">DragonstoneAmulet.onOpInv</a>
     */
    DRAGONSTONE_AMULET(ItemId.CHARGED_DRAGONSTONE_AMULET, "charged_ds_amulet", 4);

    private final ItemId item;
    private final String usesKey;
    private final int perItem;

    Charge(ItemId item, String usesKey, int perItem) {
        this.item = item;
        this.usesKey = usesKey;
        this.perItem = perItem;
    }

    /** The id a fare names it by: -1 for the first constant, -2 for the next, and so on. */
    public int id() {
        return -1 - ordinal();
    }

    /** The item that holds the charges. */
    public ItemId item() {
        return item;
    }

    /** The player-cache int that counts the uses made of the item in use, 0 when untracked. */
    public String usesKey() {
        return usesKey;
    }

    /** The charges a fresh item holds. */
    public int perItem() {
        return perItem;
    }

    /**
     * The charges {@code pack} holds: {@link #perItem()} for each {@link #item()} carried, worn or not,
     * less the uses {@code cache} counts on the one in use; 0 without the item.
     */
    public long held(Inventory pack, CacheValues cache) {
        long items = pack.count(item.id());
        if (items <= 0) {
            return 0;
        }
        int used = Math.clamp(cache.intValue(usesKey, 0), 0, perItem);
        return perItem * items - used;
    }

    /** The charge {@code id} names, or null for an item id. */
    public static @Nullable Charge of(int id) {
        int ordinal = -1 - id;
        return id < 0 && ordinal < values().length ? values()[ordinal] : null;
    }

    /**
     * What a pack can spend of {@code id}: an item's count in {@code pack}, or the charges its items hold. A
     * banked item's charges count only once a stop has drawn it into the pack.
     */
    public static long held(int id, Inventory pack, CacheValues cache) {
        if (id >= 0) {
            return pack.count(id);
        }
        Charge c = of(id);
        if (c == null) {
            throw new IllegalArgumentException("no charge has id " + id);
        }
        return c.held(pack, cache);
    }

    /** A name for what {@code id} names, an item or a charge, for messages. */
    public static String nameOf(int id) {
        Charge c = of(id);
        return c != null ? c.item.displayName() + " charge" : ItemId.nameOf(id);
    }
}
