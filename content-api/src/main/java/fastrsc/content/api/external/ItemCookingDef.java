package fastrsc.content.api.external;

import fastrsc.world.defs.CookingDef;

/** Upstream's {@code ItemCookingDef} (com/openrsc/server/external/ItemCookingDef.java:25-39), over the world image's. */
public class ItemCookingDef {

    private final CookingDef def;

    public ItemCookingDef(CookingDef def) {
        this.def = def;
    }

    public int getBurnedId() {
        return def.burnedId();
    }

    public int getCookedId() {
        return def.cookedId();
    }

    public int getExp() {
        return def.exp();
    }

    public int getReqLevel() {
        return def.requiredLvl();
    }
}
