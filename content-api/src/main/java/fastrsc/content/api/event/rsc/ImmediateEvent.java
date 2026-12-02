package fastrsc.content.api.event.rsc;

import fastrsc.content.api.model.entity.Mob;
import fastrsc.content.api.model.world.World;

/** Upstream's {@code ImmediateEvent} (com/openrsc/server/event/rsc/ImmediateEvent.java): a single run in the next pass. */
public abstract class ImmediateEvent extends SingleTickEvent {


    /** ImmediateEvent.java:8-10. */
    public ImmediateEvent(World world, String descriptor) {
        this(world, null, descriptor);
    }

    /** ImmediateEvent.java:12-14. */
    public ImmediateEvent(World world, Mob mob, String descriptor) {
        super(world, mob, 0, descriptor);
    }
}
