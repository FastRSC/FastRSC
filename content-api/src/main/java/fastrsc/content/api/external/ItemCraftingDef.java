package fastrsc.content.api.external;

import fastrsc.world.defs.CraftingDef;

/** Upstream's {@code ItemCraftingDef} (com/openrsc/server/external/ItemCraftingDef.java), over the world image's. */
public class ItemCraftingDef {

    /** ItemCraftingDef.java:11: content reads the field itself. */
    public int itemID;
    private final CraftingDef def;

    public ItemCraftingDef(CraftingDef def) {
        this.def = def;
        this.itemID = def.itemID();
    }

    public int getExp() {
        return def.exp();
    }

    public int getItemID() {
        return itemID;
    }

    public int getReqLevel() {
        return def.requiredLvl();
    }

    public int getReqGem() {
        return def.gemID();
    }
}
