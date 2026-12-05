package fastrsc.content.api.external;

import fastrsc.world.defs.ItemDef;

/** Upstream's {@code ItemDefinition} (external/ItemDefinition.java) over the world image's record. */
public final class ItemDefinition {

    private final ItemDef def;

    ItemDefinition(ItemDef def) {
        this.def = def;
    }

    /** ItemDefinition.java:341-343: the JSON's {@code basePrice}. */
    public int getDefaultPrice() {
        return def.defaultPrice();
    }

    public String getName() {
        return def.name();
    }

    public boolean isStackable() {
        return def.isStackable();
    }

    public boolean isMembersOnly() {
        return def.isMembersOnly();
    }

    public String[] getCommand() {
        return def.command() == null ? null : def.command().toArray(new String[0]);
    }

    /** {@code getWieldPosition} is the JSON's {@code wearSlot}. */
    public int getWieldPosition() {
        return def.wornItemIndex();
    }

    public int getAppearanceId() {
        return def.appearanceId();
    }

    public int getWearableId() {
        return def.wearableId();
    }

    public int getArmourBonus() {
        return (int) def.armourBonus();
    }

    public int getWeaponAimBonus() {
        return def.weaponAimBonus();
    }

    public int getWeaponPowerBonus() {
        return def.weaponPowerBonus();
    }

    public int getMagicBonus() {
        return def.magicBonus();
    }

    public int getPrayerBonus() {
        return def.prayerBonus();
    }

    /** ItemDefinition.java:470: not stackable, and tradable unless the definition makes it noteable. */
    public boolean isNoteable() {
        return !def.isStackable() && (!def.isUntradable() || def.isNoteable());
    }

    /** ItemDefinition.java:305-307. */
    public boolean isWieldable() {
        return def.isWearable();
    }

    /** ItemDefinition.java:381-383. */
    public int getRequiredLevel() {
        return def.requiredLevel();
    }

    /** ItemDefinition.java:394-396. */
    public int getRequiredSkillIndex() {
        return def.requiredSkillIndex();
    }

    /** ItemDefinition.java:433-435: the armour and the aim twice; the power is not counted. */
    public long getMeleeBonus() {
        return def.armourBonus() + def.weaponAimBonus() + def.weaponAimBonus();
    }

    /** ItemDefinition.java:293-295. */
    public boolean isUntradable() {
        return def.isUntradable();
    }

    /** ItemDefinition.java:351-353: the definition's own id field, which need not be its place in the table. */
    public int getId() {
        return def.id();
    }
}
