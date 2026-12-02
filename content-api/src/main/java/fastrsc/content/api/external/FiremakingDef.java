package fastrsc.content.api.external;

/** Upstream's {@code FiremakingDef} (com/openrsc/server/external/FiremakingDef.java) over the world image's record. */
public class FiremakingDef {

    private final fastrsc.world.defs.FiremakingDef def;

    FiremakingDef(fastrsc.world.defs.FiremakingDef def) {
        this.def = def;
    }

    /** FiremakingDef.java:17-19. */
    public int getExp() {
        return def.exp();
    }

    /** FiremakingDef.java:21-23: the definition's seconds, in ms. */
    public int getLength() {
        return def.length() * 1000;
    }

    /** FiremakingDef.java:25-27. */
    public int getRequiredLevel() {
        return def.level();
    }
}
