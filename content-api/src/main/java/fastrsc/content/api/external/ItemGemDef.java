package fastrsc.content.api.external;

import fastrsc.world.defs.GemDef;

/** Upstream's {@code ItemGemDef} (com/openrsc/server/external/ItemGemDef.java:21-31), over the world image's. */
public class ItemGemDef {

    private final GemDef def;

    public ItemGemDef(GemDef def) {
        this.def = def;
    }

    public int getExp() {
        return def.exp();
    }

    public int getGemID() {
        return def.gemID();
    }

    public int getReqLevel() {
        return def.requiredLvl();
    }
}
