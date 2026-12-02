package fastrsc.content.api.external;

import fastrsc.world.defs.MiningDef;

/** Upstream's {@code ObjectMiningDef} (com/openrsc/server/external/ObjectMiningDef.java:29-47), over the world image's. */
public class ObjectMiningDef {

    private final MiningDef def;

    public ObjectMiningDef(MiningDef def) {
        this.def = def;
    }

    public int getExp() {
        return def.exp();
    }

    public int getOreId() {
        return def.oreId();
    }

    public int getReqLevel() {
        return def.requiredLvl();
    }

    public int getDepletion() {
        return def.depletion();
    }

    public int getRespawnTime() {
        return def.respawnTime();
    }
}
