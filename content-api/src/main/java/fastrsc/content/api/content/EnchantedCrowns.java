package fastrsc.content.api.content;

import fastrsc.content.api.constants.ItemId;
import fastrsc.content.api.model.container.Item;
import fastrsc.content.api.model.entity.player.Player;

/**
 * Upstream's {@code EnchantedCrowns} (content/EnchantedCrowns.java): a worn crown's chance and its charges, on custom-sprite
 * worlds. Each roll is {@code (int) (getRandom().nextDouble() * 99) + 1} (EnchantedCrowns.java:194-196) on the wearer's stream
 * of that crown, {@code crown-<name>}, as the reference scopes it (reference EnchantedCrowns.java:19-60).
 */
public class EnchantedCrowns {

    public static final int DEW_CROWN_USES = 30;

    public static final int MIMICRY_CROWN_USES = 20;

    public static final int ARTISAN_CROWN_USES = 15;

    public static final int ITEMS_CROWN_USES = 10;

    public static final int HERBALIST_CROWN_USES = 5;

    public static final int OCCULT_CROWN_USES = 5;

    /** EnchantedCrowns.java:19-42, the chances at :144-192. */
    public static boolean shouldActivate(Player player, ItemId crown) {
        if (!player.getConfig().WANT_CUSTOM_SPRITES) {
            return false;
        }
        if (!player.getCarriedItems().getEquipment().hasEquipped(crown.id())) {
            return false;
        }
        return switch (crown) {
            case CROWN_OF_DEW -> rand1to100(player, "dew") <= 60;
            case CROWN_OF_MIMICRY -> rand1to100(player, "mimicry") <= 30;
            case CROWN_OF_THE_ARTISAN -> rand1to100(player, "artisan") <= 15;
            case CROWN_OF_THE_ITEMS -> rand1to100(player, "items") <= 8;
            case CROWN_OF_THE_HERBALIST -> rand1to100(player, "herbalist") <= 4 && player.getCache().hasKey("herbalistcrown")
                    && HERBALIST_CROWN_USES - player.getCache().getInt("herbalistcrown") > 0;
            case CROWN_OF_THE_OCCULT -> rand1to100(player, "occult") <= 4 && player.getCache().hasKey("occultcrown")
                    && OCCULT_CROWN_USES - player.getCache().getInt("occultcrown") > 0;
            default -> false;
        };
    }

    /**
     * EnchantedCrowns.java:44-142: a charge used; a shattering crown's first starts it and its last shatters it, a
     * rechargeable one's last only says so.
     */
    public static void useCharge(Player player, ItemId crown) {
        if (!player.getConfig().WANT_CUSTOM_SPRITES) {
            return;
        }
        if (!player.getCarriedItems().getEquipment().hasEquipped(crown.id())) {
            return;
        }
        switch (crown) {
            case CROWN_OF_DEW -> shattering(player, "dewcrown", DEW_CROWN_USES, ItemId.CROWN_OF_DEW, "dew");
            case CROWN_OF_MIMICRY -> shattering(player, "mimicrycrown", MIMICRY_CROWN_USES, ItemId.CROWN_OF_MIMICRY, "mimicry");
            case CROWN_OF_THE_ARTISAN -> shattering(player, "artisancrown", ARTISAN_CROWN_USES, ItemId.CROWN_OF_THE_ARTISAN,
                    "the artisan");
            case CROWN_OF_THE_ITEMS -> shattering(player, "itemscrown", ITEMS_CROWN_USES, ItemId.CROWN_OF_THE_ITEMS, "the items");
            case CROWN_OF_THE_HERBALIST -> recharged(player, "herbalistcrown", HERBALIST_CROWN_USES);
            case CROWN_OF_THE_OCCULT -> recharged(player, "occultcrown", OCCULT_CROWN_USES);
            default -> {}
        }
    }

    private static void shattering(Player player, String cacheKey, int uses, ItemId crown, String name) {
        if (player.getCache().hasKey(cacheKey)) {
            int crownUses = player.getCache().getInt(cacheKey);
            if (crownUses + 1 == uses) {
                player.getCache().remove(cacheKey);
                player.getCarriedItems().shatter(new Item(crown.id()));
            } else {
                player.getCache().set(cacheKey, crownUses + 1);
            }
        } else {
            player.getCache().put(cacheKey, 1);
            player.message("@or1@You start a new crown of " + name);
        }
    }

    private static void recharged(Player player, String cacheKey, int uses) {
        if (player.getCache().hasKey(cacheKey)) {
            int crownUses = player.getCache().getInt(cacheKey);
            if (crownUses + 1 == uses) {
                player.getCache().remove(cacheKey);
                player.message("Your crown has used its last charge");
                player.message("You need to recharge it to continue having its effects");
            } else {
                player.getCache().set(cacheKey, crownUses + 1);
            }
        }
    }

    /** EnchantedCrowns.java:194-196, on {@code crown-<name>} of the wearer. */
    private static int rand1to100(Player player, String name) {
        return (int) (player.getWorld().engine().streams.stream("crown-" + name, player.getUsernameHash()).nextDouble() * 99) + 1;
    }
}
