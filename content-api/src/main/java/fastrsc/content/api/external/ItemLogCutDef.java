package fastrsc.content.api.external;

import fastrsc.world.defs.LogCutDef;

/** Upstream's {@code ItemLogCutDef} (com/openrsc/server/external/ItemLogCutDef.java:19-53), over the world image's. */
public class ItemLogCutDef {

    private final LogCutDef def;

    public ItemLogCutDef(LogCutDef def) {
        this.def = def;
    }

    public int getLongbowExp() {
        return def.longbowExp();
    }

    public int getLongbowID() {
        return def.longbowID();
    }

    public int getLongbowLvl() {
        return def.longbowLvl();
    }

    /** ItemLogCutDef.java:35-37: twice the shaft count. */
    public int getShaftExp() {
        return def.shaftAmount() * 2;
    }

    public int getShaftLvl() {
        return def.shaftLvl();
    }

    public int getShortbowExp() {
        return def.shortbowExp();
    }

    public int getShortbowID() {
        return def.shortbowID();
    }

    public int getShortbowLvl() {
        return def.shortbowLvl();
    }
}
