package fastrsc.content.api.external;

import fastrsc.world.defs.DartTipDef;

/** Upstream's {@code ItemDartTipDef} (com/openrsc/server/external/ItemDartTipDef.java:21-31), over the world image's. */
public class ItemDartTipDef {

    private final DartTipDef def;

    public ItemDartTipDef(DartTipDef def) {
        this.def = def;
    }

    public int getDartID() {
        return def.dartID();
    }

    public int getExp() {
        return def.exp();
    }

    public int getReqLevel() {
        return def.requiredLvl();
    }
}
