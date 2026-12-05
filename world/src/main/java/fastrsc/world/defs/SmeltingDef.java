package fastrsc.world.defs;

import java.util.List;

/** {@code external/ItemSmeltingDef.java}. Loaded from {@code defs/extras/ItemSmeltingDef.xml}; components are named after upstream's fields. */
public record SmeltingDef(
        int barId,
        int exp,
        List<OreRequirement> reqOres,
        int requiredLvl) {}
