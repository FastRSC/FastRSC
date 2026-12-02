package fastrsc.server.player;

import fastrsc.server.model.GameWorld;
import fastrsc.server.model.player.Item;
import fastrsc.server.model.player.Player;

/**
 * The crowns of mimicry and of the artisan, of {@code EnchantedCrowns} (content/EnchantedCrowns.java): their rolls and
 * their charges. The other crowns refuse where they would fire.
 */
public final class Crowns {

    /** {@code ItemId.CROWN_OF_MIMICRY}. */
    public static final int CROWN_OF_MIMICRY = 1510;
    /** {@code MIMICRY_CROWN_USES}. */
    private static final int MIMICRY_CROWN_USES = 20;
    /** {@code ItemId.CROWN_OF_THE_ARTISAN}. */
    public static final int CROWN_OF_THE_ARTISAN = 1511;
    /** {@code ARTISAN_CROWN_USES}. */
    private static final int ARTISAN_CROWN_USES = 15;

    private final GameWorld world;
    private final Items items;

    /** The carried items, which the gnome baller's tackle takes the ball from. */
    public Items items() {
        return items;
    }

    public Crowns(GameWorld world, Items items) {
        this.world = world;
        this.items = items;
    }

    /**
     * {@code shouldActivate(player, CROWN_OF_MIMICRY)} (EnchantedCrowns.java:13-34, :152-158): on a world
     * with custom sprites and the crown worn, one U[1, 99] roll on (crown-mimicry, wearer) of 30 or under.
     */
    public boolean mimicry(Player p) {
        if (!world.config.custom().wantCustomSprites() || !items.hasEquipped(p, CROWN_OF_MIMICRY)) {
            return false;
        }
        int roll = (int) (world.streams.stream("crown-mimicry", p.usernameHash).nextDouble() * 99) + 1;
        return roll <= 30;
    }

    /**
     * {@code useCharge(player, CROWN_OF_MIMICRY)} (EnchantedCrowns.java:36-84): a new crown counts from one, a
     * worn one counts up, and its twentieth use shatters it.
     */
    public void useMimicryCharge(Player p) {
        useCharge(p, CROWN_OF_MIMICRY, "mimicrycrown", MIMICRY_CROWN_USES, "mimicry");
    }

    /**
     * {@code shouldActivate(player, CROWN_OF_THE_ARTISAN)} (EnchantedCrowns.java:13-34, :160-166): on a world with
     * custom sprites and the crown worn, one U[1, 99] roll on (crown-artisan, wearer) of 15 or under.
     */
    public boolean artisan(Player p) {
        if (!world.config.custom().wantCustomSprites() || !items.hasEquipped(p, CROWN_OF_THE_ARTISAN)) {
            return false;
        }
        int roll = (int) (world.streams.stream("crown-artisan", p.usernameHash).nextDouble() * 99) + 1;
        return roll <= 15;
    }

    /**
     * {@code useCharge(player, CROWN_OF_THE_ARTISAN)} (EnchantedCrowns.java:36-49, :85-98): a new crown counts from one,
     * a worn one counts up, and its fifteenth use shatters it.
     */
    public void useArtisanCharge(Player p) {
        useCharge(p, CROWN_OF_THE_ARTISAN, "artisancrown", ARTISAN_CROWN_USES, "the artisan");
    }

    private void useCharge(Player p, int crown, String key, int crownUses, String of) {
        if (!world.config.custom().wantCustomSprites() || !items.hasEquipped(p, crown)) {
            return;
        }
        if (p.cache.containsKey(key)) {
            int uses = CacheRead.getInt(p, key);
            if (uses + 1 == crownUses) {
                p.cache.remove(key);
                shatter(p, crown);
            } else {
                p.cache.put(key, uses + 1);
            }
        } else {
            p.cache.put(key, 1);
            Items.message(p, "@or1@You start a new crown of " + of);
        }
    }

    /**
     * {@code CarriedItems.shatter} (CarriedItems.java:67-86): the worn one on a tab world, else the last of the
     * id in the inventory, then the line; nothing at all when neither holds it.
     */
    public void shatter(Player p, int id) {
        int slot = Items.equipmentSlotOf(p, id);
        Item worn = slot == -1 ? null : p.equipment[slot];
        Item shattered;
        if (world.config.custom().wantEquipmentTab() && worn != null) {
            var _ = items.equipmentRemove(p, worn, 1, true);
            shattered = worn;
        } else {
            int index = -1;
            for (int i = p.inventory.size() - 1; i >= 0; i--) {
                if (p.inventory.get(i).id == id) {
                    index = i;
                    break;
                }
            }
            if (index == -1) {
                return;
            }
            shattered = p.inventory.get(index);
            if (items.def(id).isStackable() || shattered.noted) {
                throw new IllegalStateException("a crown to shatter is worn, so neither stackable nor noted; item " + id + " is");
            }
            items.inventoryRemoveWhole(p, shattered, true);
        }
        Items.message(p, "Your " + items.def(shattered.id).name() + " shatters");
    }
}
