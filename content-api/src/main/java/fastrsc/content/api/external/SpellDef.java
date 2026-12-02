package fastrsc.content.api.external;

/** Upstream's {@code SpellDef} (com/openrsc/server/external/SpellDef.java): a spell's definition, the engine's. */
public final class SpellDef extends EntityDef {

    private final fastrsc.world.defs.SpellDef def;

    public SpellDef(fastrsc.world.defs.SpellDef def) {
        super(def.name(), def.description());
        this.def = def;
    }

    /** The engine's definition this views. */
    public fastrsc.world.defs.SpellDef engine() {
        return def;
    }
}
