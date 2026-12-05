package fastrsc.world.defs;

/** {@code external/ItemCraftingDef.java}. Loaded from {@code defs/extras/ItemCraftingDef.xml}; components are named after upstream's fields. */
public record CraftingDef(
        int exp,
        int itemID,
        int requiredLvl,
        int gemID) {}
