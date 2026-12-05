package fastrsc.content.api.external;

import fastrsc.content.api.model.world.World;
import fastrsc.content.api.util.rsc.DataConversions;
import fastrsc.content.runtime.Script;
import fastrsc.world.defs.FishingDef;

/** Upstream's {@code ObjectFishingDef} (com/openrsc/server/external/ObjectFishingDef.java), over the world image's. */
public class ObjectFishingDef {

    private final FishingDef def;
    private final ObjectFishDef[] defs;

    public ObjectFishingDef(FishingDef def) {
        this.def = def;
        this.defs = new ObjectFishDef[def.defs().size()];
        for (int i = 0; i < defs.length; i++) {
            defs[i] = new ObjectFishDef(def.defs().get(i));
        }
    }

    public int getBaitId() {
        return def.baitId();
    }

    public ObjectFishDef[] getFishDefs() {
        return defs;
    }

    public int getNetId() {
        return def.netId();
    }

    /** ObjectFishingDef.java:48-56: the lowest level of its catches, at most the level limit. */
    public int getReqLevel(World world) {
        int requiredLevel = world.getServer().getConfig().PLAYER_LEVEL_LIMIT;
        for (ObjectFishDef d : defs) {
            if (d.getReqLevel() < requiredLevel) {
                requiredLevel = d.getReqLevel();
            }
        }
        return requiredLevel;
    }

    public int getDepletion() {
        return def.depletion();
    }

    public int getRespawnTime() {
        return def.respawnTime();
    }

    /**
     * ObjectFishingDef.java:67-75: one uniform roll, the first catch whose rate at the level beats it.
     * {@code Math.random()} there is the plugin's stream in the reference (reference ObjectFishingDef.java:68).
     */
    public ObjectFishDef fishingAttemptResult(Script script, int level) {
        double roll = DataConversions.randomDouble(script);
        for (ObjectFishDef d : defs) {
            if (d.getRate(level) > roll) {
                return d;
            }
        }
        return null;
    }
}
