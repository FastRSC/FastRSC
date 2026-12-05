package fastrsc.content.api.external;

import fastrsc.world.defs.UnidentifiedHerbDef;

/** Upstream's {@code ItemUnIdentHerbDef} (com/openrsc/server/external/ItemUnIdentHerbDef.java), over the world image's. */
public class ItemUnIdentHerbDef {

    private final UnidentifiedHerbDef def;

    public ItemUnIdentHerbDef(UnidentifiedHerbDef def) {
        this.def = def;
    }

    public int getExp() {
        return def.exp();
    }

    public int getLevelRequired() {
        return def.requiredLvl();
    }

    public int getNewId() {
        return def.newId();
    }
}
