package fastrsc.content.api.event.rsc.impl.projectile;

import fastrsc.content.api.event.rsc.DuplicationStrategy;
import fastrsc.content.api.event.rsc.GameTickEvent;
import fastrsc.content.api.model.entity.Mob;
import fastrsc.content.api.model.entity.npc.Npc;
import fastrsc.content.api.model.world.World;

/**
 * Upstream's {@code RangeEventNpc} (com/openrsc/server/event/rsc/impl/projectile/RangeEventNpc.java): an NPC ranging a
 * mob, every tick, then every third, its run the engine's ({@code NpcRanging}). Its {@code equals} (:26-32) never
 * decides anything: it has no {@code hashCode} to go with it, and every event of its strategy is its own key.
 */
public class RangeEventNpc extends GameTickEvent {

    private final Mob victim;

    /** RangeEventNpc.java:21-24. */
    public RangeEventNpc(World world, Npc owner, Mob victim) {
        super(world, owner, 1, "Range Event NPC", DuplicationStrategy.ALLOW_MULTIPLE);
        this.victim = victim;
    }

    /** RangeEventNpc.java:34-113. */
    @Override
    public void run() {
        getWorld().handlers().combat().npcRanging.run(this, (fastrsc.server.model.Npc) getOwner().engineMob(), victim.engineMob());
    }
}
