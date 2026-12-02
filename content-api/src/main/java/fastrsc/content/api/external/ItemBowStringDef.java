package fastrsc.content.api.external;

import fastrsc.world.defs.BowStringDef;

/** Upstream's {@code ItemBowStringDef} (com/openrsc/server/external/ItemBowStringDef.java:21-31), over the world image's. */
public class ItemBowStringDef {

    private final BowStringDef def;

    public ItemBowStringDef(BowStringDef def) {
        this.def = def;
    }

    public int getBowID() {
        return def.bowID();
    }

    public int getExp() {
        return def.exp();
    }

    public int getReqLevel() {
        return def.requiredLvl();
    }
}
