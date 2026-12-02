package fastrsc.content.api.external;

import fastrsc.world.defs.ArrowHeadDef;

/** Upstream's {@code ItemArrowHeadDef} (com/openrsc/server/external/ItemArrowHeadDef.java:21-31), over the world image's. */
public class ItemArrowHeadDef {

    private final ArrowHeadDef def;

    public ItemArrowHeadDef(ArrowHeadDef def) {
        this.def = def;
    }

    public int getArrowID() {
        return def.arrowID();
    }

    public int getExp() {
        return def.exp();
    }

    public int getReqLevel() {
        return def.requiredLvl();
    }
}
