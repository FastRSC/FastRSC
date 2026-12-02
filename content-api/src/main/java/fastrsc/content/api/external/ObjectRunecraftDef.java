package fastrsc.content.api.external;

import fastrsc.world.defs.RunecraftDef;

/** Upstream's {@code ObjectRunecraftDef} (external/ObjectRunecraftDef.java) over the world image's record. */
public final class ObjectRunecraftDef {

    private final RunecraftDef def;

    ObjectRunecraftDef(RunecraftDef def) {
        this.def = def;
    }

    public int getRequiredLvl() {
        return def.requiredLvl();
    }

    public int getExp() {
        return def.exp();
    }

    public int getRuneId() {
        return def.runeId();
    }

    public String getRuneName() {
        return def.runeName();
    }
}
