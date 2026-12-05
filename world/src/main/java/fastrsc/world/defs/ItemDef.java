package fastrsc.world.defs;

import java.util.List;

/**
 * An item definition, as {@code external/ItemDefinition.java} holds it after loading. Components are
 * named after upstream's fields.
 *
 * @param command the item's commands, split on commas; null where the JSON gave an empty string
 *     ({@code EntityHandler.java:399-401}). A lone comma splits to an empty list, which stays.
 * @param wornItemIndex the equipment slot (the JSON's {@code wearSlot})
 * @param defaultPrice the JSON's {@code basePrice}
 * @param isNoteable the JSON's flag; {@code ItemDefinition.isNoteable()} derives more from it
 */
public record ItemDef(
        List<String> command,
        String description,
        String name,
        boolean isFemaleOnly,
        boolean isMembersOnly,
        boolean isStackable,
        boolean isUntradable,
        boolean isWearable,
        int appearanceId,
        long armourBonus,
        int defaultPrice,
        int id,
        int magicBonus,
        int prayerBonus,
        int requiredLevel,
        int requiredSkillIndex,
        int weaponAimBonus,
        int weaponPowerBonus,
        int wearableId,
        int wornItemIndex,
        boolean isNoteable) {}
