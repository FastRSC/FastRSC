package fastrsc.world.defs;

/** {@code external/ReqOreDef.java}: one ore a smelt takes. Loaded from {@code defs/extras/ItemSmeltingDef.xml}; components are named after upstream's fields. */
public record OreRequirement(
        int amount,
        int oreId) {}
