package fastrsc.content.api.event.rsc.impl.combat;

import fastrsc.content.api.event.rsc.DuplicationStrategy;
import fastrsc.content.api.event.rsc.GameTickEvent;
import fastrsc.content.api.model.entity.Mob;
import fastrsc.content.api.model.entity.npc.Npc;
import fastrsc.content.api.model.world.World;

/**
 * Upstream's {@code AggroEvent} (com/openrsc/server/event/rsc/impl/combat/AggroEvent.java): its constructor runs
 * the NPC's aggro scripts (the engine's {@code Combat.aggroScripts}) and marks them run; its run does nothing,
 * and its callers never add it.
 */
public class AggroEvent extends GameTickEvent {


    /** AggroEvent.java:13-19. */
    public AggroEvent(World world, Npc npc, Mob mob) {
        super(world, null, 0, "Aggro Event", DuplicationStrategy.ALLOW_MULTIPLE);
        mob.getWorld().handlers().combat().aggroScripts(npc.engine(), mob.engineMob());
        npc.engine().executedAggroScript = true;
    }

    /** AggroEvent.java:21-24. */
    @Override
    public void run() {
    }
}
