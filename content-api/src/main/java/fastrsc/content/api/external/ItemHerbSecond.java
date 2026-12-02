package fastrsc.content.api.external;

import fastrsc.world.defs.HerbSecondDef;

/** Upstream's {@code ItemHerbSecond} (com/openrsc/server/external/ItemHerbSecond.java:29-47), over the world image's. */
public class ItemHerbSecond {

    private final HerbSecondDef def;

    public ItemHerbSecond(HerbSecondDef def) {
        this.def = def;
    }

    public int getExp() {
        return def.exp();
    }

    public int getPotionID() {
        return def.potionID();
    }

    public int getReqLevel() {
        return def.requiredLvl();
    }

    public int getSecondID() {
        return def.secondID();
    }

    public int getUnfinishedID() {
        return def.unfinishedID();
    }
}
