package fastrsc.content.api.external;

import fastrsc.world.defs.SmithingDef;

/** Upstream's {@code ItemSmithingDef} (com/openrsc/server/external/ItemSmithingDef.java:21-35), over the world image's. */
public class ItemSmithingDef {

    private final SmithingDef def;

    public ItemSmithingDef(SmithingDef def) {
        this.def = def;
    }

    public int getAmount() {
        return def.amount();
    }

    public int getItemID() {
        return def.itemID();
    }

    public int getRequiredBars() {
        return def.bars();
    }

    public int getRequiredLevel() {
        return def.level();
    }
}
