package fastrsc.content.api.external;

import fastrsc.world.defs.PerfectCookingDef;

/** Upstream's {@code ItemPerfectCookingDef} (com/openrsc/server/external/ItemPerfectCookingDef.java:14-16), over the world image's. */
public class ItemPerfectCookingDef {

    private final PerfectCookingDef def;

    public ItemPerfectCookingDef(PerfectCookingDef def) {
        this.def = def;
    }

    public int getReqLevel() {
        return def.requiredLvl();
    }
}
