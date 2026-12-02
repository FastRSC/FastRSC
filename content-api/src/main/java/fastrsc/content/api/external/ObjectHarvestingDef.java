package fastrsc.content.api.external;

import fastrsc.world.defs.HarvestingDef;

/** Upstream's {@code ObjectHarvestingDef} (external/ObjectHarvestingDef.java) over the world image's record. */
public final class ObjectHarvestingDef {

    private final HarvestingDef def;

    ObjectHarvestingDef(HarvestingDef def) {
        this.def = def;
    }

    public int getExp() {
        return def.exp();
    }

    public int getExhaust() {
        return def.exhaust();
    }

    public int getProdId() {
        return def.prodId();
    }

    public int getReqLevel() {
        return def.requiredLvl();
    }

    public int getRespawnTime() {
        return def.respawnTime();
    }
}
