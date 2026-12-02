package fastrsc.content.api.model.entity.npc;

/**
 * Upstream's {@code NpcBehavior} (com/openrsc/server/model/entity/npc/NpcBehavior.java): a view of the engine's
 * NPC AI for one NPC, which owns the behaviour's state.
 */
public class NpcBehavior {

    private final Npc npc;


    NpcBehavior(Npc npc) {
        this.npc = npc;
    }

    /** NpcBehavior.java:328-330, the engine's ({@code NpcAi.retreat}, through {@code GameWorld.npcRetreat}). */
    public void retreat() {
        npc.getWorld().engine().npcRetreat.accept(npc.engine());
    }
}
