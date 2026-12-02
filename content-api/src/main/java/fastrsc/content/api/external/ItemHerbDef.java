package fastrsc.content.api.external;

import fastrsc.world.defs.HerbDef;

/** Upstream's {@code ItemHerbDef} (com/openrsc/server/external/ItemHerbDef.java:21-31), over the world image's. */
public class ItemHerbDef {

    private final HerbDef def;

    public ItemHerbDef(HerbDef def) {
        this.def = def;
    }

    public int getExp() {
        return def.exp();
    }

    public int getPotionId() {
        return def.potionId();
    }

    public int getReqLevel() {
        return def.requiredLvl();
    }
}
