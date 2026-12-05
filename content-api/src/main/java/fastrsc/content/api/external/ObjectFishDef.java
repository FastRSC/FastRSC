package fastrsc.content.api.external;

import fastrsc.world.defs.FishDef;

/** Upstream's {@code ObjectFishDef} (com/openrsc/server/external/ObjectFishDef.java), over the world image's. */
public class ObjectFishDef {

    /** ObjectFishDef.java: the chance per level that a roll must be below to catch it. */
    public double[] rate;
    private final FishDef def;

    public ObjectFishDef(FishDef def) {
        this.def = def;
        this.rate = def.rate().toArray();
    }

    public int getExp() {
        return def.exp();
    }

    public int getId() {
        return def.fishId();
    }

    public int getReqLevel() {
        return def.requiredLevel();
    }

    public double getRate(int level) {
        return rate[level];
    }
}
