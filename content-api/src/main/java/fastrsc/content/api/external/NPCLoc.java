package fastrsc.content.api.external;

/** Upstream's {@code NPCLoc} (com/openrsc/server/external/NPCLoc.java): an NPC's spawn, the engine's. */
public class NPCLoc {

    private final fastrsc.world.spawn.NpcLoc loc;

    public NPCLoc(fastrsc.world.spawn.NpcLoc loc) {
        this.loc = loc;
    }

    /** NPCLoc.java:65-67. */
    public int startX() {
        return loc.startX();
    }

    /** NPCLoc.java:69-71. */
    public int startY() {
        return loc.startY();
    }
}
