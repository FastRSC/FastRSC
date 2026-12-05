package fastrsc.content.api.util.rsc;

import fastrsc.content.api.constants.ItemId;
import fastrsc.content.api.model.Point;
import fastrsc.content.api.model.entity.player.Player;
import fastrsc.content.runtime.Script;
import java.security.InvalidParameterException;
import fastrsc.content.api.external.FiremakingDef;
import fastrsc.content.api.model.container.Item;

/** Upstream's {@code Formulae} (com/openrsc/server/util/rsc/Formulae.java), as ported content reaches it: a stub throws until it is built. */
public final class Formulae {

    /** Formulae.java:54-55. */
    public static final int[] fishingToolIDs = {ItemId.OILY_FISHING_ROD.id(), ItemId.LOBSTER_POT.id(), ItemId.HARPOON.id(),
        ItemId.FLY_FISHING_ROD.id(), ItemId.BIG_NET.id(), ItemId.FISHING_ROD.id(), ItemId.NET.id()};

    /** Formulae.java:91-92. */
    public static final int[] woodcuttingAxeIDs = {ItemId.DRAGON_WOODCUTTING_AXE.id(), ItemId.RUNE_AXE.id(), ItemId.ADAMANTITE_AXE.id(), ItemId.MITHRIL_AXE.id(),
        ItemId.BLACK_AXE.id(), ItemId.STEEL_AXE.id(), ItemId.IRON_AXE.id(), ItemId.BRONZE_AXE.id()};

    /** Formulae.java:369-373: the chance between the rates at levels 1 and 99, in 256ths, clamped to [0, 1]. */
    public static double interp(double low, double high, int level) {
        int value = (int) (Math.floor(low * (99 - level) / 98) + Math.floor(high * (level - 1) / 98) + 1);
        return Math.min(Math.max(value / 256D, 0), 1);
    }

    /** Formulae.java:504-526: the floor above or below; the top floor goes up to the ground, the ground down to the cellars. */
    public static int getNewY(int currentY, boolean up) {
        int height = getHeight(currentY);
        int newHeight;
        if (up) {
            if (height == 3) {
                newHeight = 0;
            } else if (height >= 2) {
                return currentY;
            } else {
                newHeight = height + 1;
            }
        } else {
            if (height == 0) {
                newHeight = 3;
            } else if (height >= 3) {
                return currentY;
            } else {
                newHeight = height - 1;
            }
        }
        return (newHeight * 944) + (currentY % 944);
    }

    /** Formulae.java:472-474. */
    private static int getHeight(int y) {
        return (int) (y / 944);
    }

    /** Formulae.java:83-89: the members' areas, as {x1, y1, x2, y2}, on each of the four floors. */
    private static final int[][] P2P_LOCS = {{436, 432, 719, 906}, {48, 96, 335, 142}, {343, 567, 457, 432}, {203, 3206, 233, 3265},
        {397, 525, 441, 579}, {431, 0, 1007, 1007}, {335, 734, 437, 894}};

    /**
     * Formulae.java:573-591: outside every members' area. The free wilderness's loop after it returns true inside and out,
     * so it is left out.
     */
    public static boolean isF2PLocation(Point location) {
        for (int[] p2pLoc : P2P_LOCS) {
            for (int ele = 0; ele < 4; ele++) {
                if (location.getX() >= p2pLoc[0] && location.getX() <= p2pLoc[2] && location.getY() >= p2pLoc[1] + ele * 944
                        && location.getY() <= p2pLoc[3] + ele * 944) {
                    return false;
                }
            }
        }
        return true;
    }

    /** Formulae.java:616-618. */
    public static boolean chopLogs(Script script, int woodcuttingLvl) {
        return calcProductionSuccessfulLegacy(script, 1, woodcuttingLvl, true, 60);
    }

    /** Formulae.java:655-680: by the skill's maximum. */
    public static int getRepeatTimes(Player player, int skill) {
        int maxStat = player.getSkills().getMaxStat(skill);
        if (maxStat <= 10) {
            return 10;
        }
        if (maxStat <= 19) {
            return 12;
        }
        if (maxStat <= 29) {
            return 14;
        }
        if (maxStat <= 39) {
            return 16;
        }
        if (maxStat <= 49) {
            return 20;
        }
        if (maxStat <= 59) {
            return 24;
        }
        if (maxStat <= 69) {
            return 32;
        }
        if (maxStat <= 79) {
            return 40;
        }
        if (maxStat <= 89) {
            return 48;
        }
        if (maxStat <= 95) {
            return 56;
        }
        if (maxStat <= 99) {
            return 64;
        }
        return 1000;
    }

    /** Formulae.java:30-31. */
    public static final int[] miningAxeIDs = {ItemId.RUNE_PICKAXE.id(), ItemId.ADAMANTITE_PICKAXE.id(),
        ItemId.MITHRIL_PICKAXE.id(), ItemId.STEEL_PICKAXE.id(), ItemId.IRON_PICKAXE.id(), ItemId.BRONZE_PICKAXE.id()};

    /** Formulae.java:32. */
    public static final int[] miningAxeLvls = {41, 31, 21, 6, 1, 1};

    /** Formulae.java:310-312: two in five. */
    public static boolean cutWeb(Script script) {
        return DataConversions.random(script, 0, 4) <= 1;
    }

    /**
     * Formulae.java:318-323: never below the level, always from twenty above it; between, one draw on
     * {@code [0, diff + 1]} that fails only at 0.
     */
    public static boolean failCalculation(Script script, Player player, int skill, int reqLevel) {
        int levelDiff = player.getSkills().getLevel(skill) - reqLevel;
        if (levelDiff < 0) return false;
        if (levelDiff >= 20) return true;
        return DataConversions.random(script, 0, levelDiff + 1) != 0;
    }

    /** Formulae.java:328-330. */
    public static boolean calcGatheringSuccessfulLegacy(Script script, int levelReq, int skillLevel) {
        return calcGatheringSuccessfulLegacy(script, levelReq, skillLevel, 0);
    }

    /** Formulae.java:332-343: U[1, 128] drawn first, whatever the level, against a threshold kept in [1, 127]. */
    public static boolean calcGatheringSuccessfulLegacy(Script script, int levelReq, int skillLevel, int equipmentBonus) {
        int roll = DataConversions.random(script, 1, 128);
        if (skillLevel < levelReq) {
            return false;
        }
        int threshold = Math.min(127, Math.max(1, skillLevel + equipmentBonus + 40 - (int) (levelReq * 1.5)));
        return roll <= threshold;
    }

    /** Formulae.java:345-347: at least a 1 in 256 failure. */
    public static boolean calcProductionSuccessfulLegacy(Script script, int levelReq, int skillLevel, boolean stopsFailing, int levelStopFail) {
        return calcProductionSuccessfulLegacy(script, levelReq, skillLevel, stopsFailing, levelStopFail, 1);
    }

    /**
     * Formulae.java:349-360: U[1, 256] drawn first, whatever the level, against 64 rising to the level
     * that stops failing.
     */
    public static boolean calcProductionSuccessfulLegacy(Script script, int levelReq, int skillLevel, boolean stopsFailing, int levelStopFail, int minFailChance) {
        int roll = DataConversions.random(script, 1, 256);
        if (skillLevel < levelReq) {
            return false;
        }
        int maxThreshold = stopsFailing ? 256 : 256 - minFailChance;
        int threshold = Math.min(maxThreshold, (int) Math.floor(64 + (skillLevel - 1) * (19200.0D / (levelStopFail * 98))));
        return roll <= threshold;
    }

    /** Formulae.java:479-481. */
    public static int getHeight(Point location) {
        return getHeight(location.getY());
    }

    /** Formulae.java:685-687: 0 past the running sums. */
    public static int weightedRandomChoice(Script script, int[] list, int[] weights) {
        return weightedRandomChoice(script, list, weights, 0);
    }

    /** Formulae.java:689-706: one draw of U[0, total - 1] over the running sums; {@code defaultReturn} past them. */
    private static int weightedRandomChoice(Script script, int[] list, int[] weights, int defaultReturn) {
        if (list.length != weights.length) {
            throw new java.security.InvalidParameterException("weightedRandomChoice ID list and weights must be of equal length");
        }
        int total = 0;
        for (int x : weights) {
            total += x;
        }
        int r = DataConversions.random(script, 0, total - 1);
        total = 0;
        for (int i = 0; i < list.length; i++) {
            if (r >= total && r < total + weights[i]) {
                return list[i];
            }
            total += weights[i];
        }
        return defaultReturn;
    }

    /** Formulae.java:25-29: the unidentified herbs and their weights, out of 128. */
    private static final int[] herbDropIDs = {ItemId.UNIDENTIFIED_GUAM_LEAF.id(), ItemId.UNIDENTIFIED_MARRENTILL.id(),
        ItemId.UNIDENTIFIED_TARROMIN.id(), ItemId.UNIDENTIFIED_HARRALANDER.id(), ItemId.UNIDENTIFIED_RANARR_WEED.id(),
        ItemId.UNIDENTIFIED_IRIT_LEAF.id(), ItemId.UNIDENTIFIED_AVANTOE.id(), ItemId.UNIDENTIFIED_KWUARM.id(),
        ItemId.UNIDENTIFIED_CADANTINE.id(), ItemId.UNIDENTIFIED_DWARF_WEED.id()};
    private static final int[] herbDropWeights = {33, 25, 19, 14, 11, 8, 6, 5, 4, 3};
    /** Formulae.java:33-37: the gem table, out of 128, whose last entry rolls the rare table. */
    private static final int[] gemDropIDs = {ItemId.NOTHING.id(), ItemId.UNCUT_SAPPHIRE.id(), ItemId.UNCUT_EMERALD.id(),
        ItemId.UNCUT_RUBY.id(), ItemId.UNCUT_DIAMOND.id(), ItemId.LOOP_KEY_HALF.id(), ItemId.TOOTH_KEY_HALF.id(), ItemId.NOTHING_REROLL.id()};
    private static final int[] gemDropWeights = {63, 32, 16, 8, 4, 2, 2, 1};
    private static final int[] rareDropIDs = {ItemId.NOTHING.id(), ItemId.LEFT_HALF_DRAGON_SQUARE_SHIELD.id()};
    private static final int[] rareDropWeights = {124, 4};

    /** Formulae.java:724-726. */
    public static int calculateHerbDrop(Script script) throws InvalidParameterException {
        return weightedRandomChoice(script, herbDropIDs, herbDropWeights, ItemId.UNIDENTIFIED_GUAM_LEAF.id());
    }

    /**
     * Formulae.java:170-184: cooking gauntlets worn, with Family Crest's cooking enchantment, add 6 levels
     * for swordfish and 11 for lobster and shark; the food stops burning at its perfect-cooking level, or
     * 35 above its requirement when it has none.
     */
    public static boolean burnFood(Script script, Player player, int foodId, int cookingLevel) {
        final boolean gauntletBonus = player.getCarriedItems().getEquipment().hasEquipped(ItemId.GAUNTLETS_OF_COOKING.id())
            && player.getCache().getInt("famcrest_gauntlets") == fastrsc.content.api.external.Gauntlets.COOKING.id();
        int bonusLevel = gauntletBonus ? (foodId == ItemId.RAW_SWORDFISH.id() ? 6
            : foodId == ItemId.RAW_LOBSTER.id() || foodId == ItemId.RAW_SHARK.id() ? 11 : 0) : 0;
        int effectiveLevel = cookingLevel + bonusLevel;
        fastrsc.content.api.external.EntityHandler defs = player.getWorld().getServer().getEntityHandler();
        int levelReq = defs.getItemCookingDef(foodId).getReqLevel();
        int levelStopFail = defs.getItemPerfectCookingDef(foodId) != null
            ? defs.getItemPerfectCookingDef(foodId).getReqLevel() : levelReq + 35;
        return !calcProductionSuccessfulLegacy(script, levelReq, effectiveLevel, true, levelStopFail);
    }

    /** Formulae.java:186-188. */
    public static boolean goodWine(Script script, int cookingLevel) {
        return calcProductionSuccessfulLegacy(script, 35, cookingLevel, true, 70);
    }

    /** Formulae.java:281-284: a failed roll cracks it, never past 8 levels over. */
    public static boolean crackPot(Script script, int requiredLvl, int craftingLvl) {
        int levelStopFail = requiredLvl + 8;
        return !calcProductionSuccessfulLegacy(script, requiredLvl, craftingLvl, true, levelStopFail);
    }

    /** Formulae.java:289-292. */
    public static boolean breakGoldenItem(Script script, int requiredLvl, int smithingLvl) {
        int levelStopFail = requiredLvl + 30;
        return !calcProductionSuccessfulLegacy(script, requiredLvl, smithingLvl, true, levelStopFail);
    }

    /** Formulae.java:297-305: only a semi-precious gem smashes, with no draw for any other. */
    public static boolean smashGem(Script script, int gemId, int requiredLvl, int craftingLvl) {
        int[] SEMIPRECIOUS = {ItemId.UNCUT_OPAL.id(), ItemId.UNCUT_JADE.id(), ItemId.UNCUT_RED_TOPAZ.id()};
        if (!DataConversions.inArray(SEMIPRECIOUS, gemId)) {
            return false;
        }
        int levelStopFail = requiredLvl + 89;
        return !calcProductionSuccessfulLegacy(script, requiredLvl, craftingLvl, true, levelStopFail);
    }

    /** Formulae.java:449-460. */
    public static int getEmptyJug(int fullJug) {
        switch (ItemId.getById(fullJug)) {
            case BUCKET_OF_WATER:
                return ItemId.BUCKET.id();
            case JUG_OF_WATER:
                return ItemId.JUG.id();
            case BOWL_OF_WATER:
                return ItemId.BOWL.id();
            default:
                return ItemId.NOTHING.id();
        }
    }

    /** Formulae.java:465-467: true, the failure, for 25 of the 101 draws. */
    public static boolean cutCacti(Script script) {
        return DataConversions.random(script, 0, 100) > 75;
    }

    /** Formulae.java:594-597. */
    public static boolean isGeneralMeat(Item item) {
        return DataConversions.inArray(new int[] {ItemId.COOKEDMEAT.id(), ItemId.RAW_CHICKEN.id(),
            ItemId.RAW_BEAR_MEAT.id(), ItemId.RAW_RAT_MEAT.id(), ItemId.RAW_BEEF.id()}, item.getCatalogId());
    }

    /**
     * Formulae.java:602-604, failing stopping at level 35 where upstream's stops at 60: Jagex's lights never fail from
     * about there, a deliberate deviation (design §2, U211).
     */
    public static boolean lightLogs(Script script, int firemakingLvl) {
        return calcProductionSuccessfulLegacy(script, 1, firemakingLvl, true, 35);
    }

    /** Formulae.java:606-611: failing stops 59 levels past the logs' requirement. */
    public static boolean lightCustomLogs(Script script, FiremakingDef def, int firemakingLvl) {
        int levelReq = def.getRequiredLevel();
        int levelStopFail = levelReq + 59;
        return calcProductionSuccessfulLegacy(script, levelReq, firemakingLvl, true, levelStopFail);
    }

    /** Formulae.java:713-718: the gem table, and on its reroll entry a second draw on the rare table. */
    public static int calculateGemDrop(Script script, Player player) throws InvalidParameterException {
        int roll1 = weightedRandomChoice(script, gemDropIDs, gemDropWeights, ItemId.NOTHING.id());
        if (roll1 != ItemId.NOTHING_REROLL.id()) {
            return roll1;
        }
        return calculateRareDrop(script, player);
    }

    /** Formulae.java:720-722. */
    public static int calculateRareDrop(Script script, Player player) throws InvalidParameterException {
        return weightedRandomChoice(script, rareDropIDs, rareDropWeights, ItemId.NOTHING.id());
    }
}
