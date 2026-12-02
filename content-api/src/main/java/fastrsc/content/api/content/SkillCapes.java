package fastrsc.content.api.content;

import fastrsc.content.api.constants.ItemId;
import fastrsc.content.api.model.entity.player.Player;

/**
 * Upstream's {@code SkillCapes} (content/SkillCapes.java): a worn cape's chance, on custom-sprite worlds without OpenPK
 * points. Each roll is {@code (int) (getRandom().nextDouble() * 99) + 1} (SkillCapes.java:249-251) on the wearer's stream of
 * that cape, {@code cape-<skill>}, as the reference scopes it (reference SkillCapes.java:87-126); the firemaking cape draws
 * nothing.
 */
public final class SkillCapes {

    private SkillCapes() {}

    /** SkillCapes.java:9-25: the capes whose chance depends on the roll's outcome. */
    public static boolean shouldActivate(Player player, ItemId cape, boolean parameter) {
        if (!player.getConfig().WANT_CUSTOM_SPRITES || player.getConfig().WANT_OPENPK_POINTS) {
            return false;
        }
        if (!player.getCarriedItems().getEquipment().hasEquipped(cape.id())) {
            return false;
        }
        switch (cape) {
            case ATTACK_CAPE:
                // SkillCapes.java:77-85: a reroll of a miss only.
                return !parameter && rand1to100(player, "attack") <= 35;
            case THIEVING_CAPE:
                // SkillCapes.java:87-95: a reroll of a failed pick only.
                return !parameter && rand1to100(player, "thieving") <= 15;
            case STRENGTH_CAPE:
                // SkillCapes.java:121-127: rolled on a miss too.
                return rand1to100(player, "strength") <= 35 && parameter;
            default:
                return false;
        }
    }

    /** SkillCapes.java:27-60. */
    public static boolean shouldActivate(Player player, ItemId cape) {
        if (!player.getConfig().WANT_CUSTOM_SPRITES || player.getConfig().WANT_OPENPK_POINTS) {
            return false;
        }
        if (!player.getCarriedItems().getEquipment().hasEquipped(cape.id())) {
            return false;
        }
        return switch (cape) {
            case MINING_CAPE -> rand1to100(player, "mining") <= 8;
            case FLETCHING_CAPE -> rand1to100(player, "fletching") <= 20;
            case MAGIC_CAPE -> rand1to100(player, "magic") <= 10;
            case SMITHING_CAPE -> rand1to100(player, "smithing") <= 25;
            case DEFENSE_CAPE -> rand1to100(player, "defense") <= 35;
            case HERBLAW_CAPE -> rand1to100(player, "herblaw") <= 10;
            // SkillCapes.java:145-151: always true, still one roll.
            case PRAYER_CAPE -> rand1to100(player, "prayer") <= 100;
            case WOODCUTTING_CAPE -> rand1to100(player, "woodcutting") <= 35;
            case RANGED_CAPE -> rand1to100(player, "ranged") <= 10;
            case HARVESTING_CAPE -> rand1to100(player, "harvesting") <= 20;
            case FIREMAKING_CAPE -> true;
            default -> false;
        };
    }

    /** SkillCapes.java:62-75, :185-196: the hits cape's quarter. */
    public static int shouldActivateInt(Player player, ItemId cape) {
        if (!player.getConfig().WANT_CUSTOM_SPRITES || player.getConfig().WANT_OPENPK_POINTS) {
            return -1;
        }
        if (!player.getCarriedItems().getEquipment().hasEquipped(cape.id())) {
            return -1;
        }
        if (cape != ItemId.HITS_CAPE) {
            return -1;
        }
        int rand = rand1to100(player, "hits");
        if (rand >= 75) {
            return 3;
        } else if (rand >= 50) {
            return 2;
        } else if (rand >= 25) {
            return 1;
        }
        return 0;
    }

    /** SkillCapes.java:249-251, on {@code cape-<skill>} of the wearer. */
    private static int rand1to100(Player player, String skill) {
        return (int) (player.getWorld().engine().streams.stream("cape-" + skill, player.getUsernameHash()).nextDouble() * 99) + 1;
    }
}
