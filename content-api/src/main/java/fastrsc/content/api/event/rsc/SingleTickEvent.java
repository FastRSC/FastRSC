package fastrsc.content.api.event.rsc;

import fastrsc.content.api.model.entity.Mob;
import fastrsc.content.api.model.world.World;

/** Upstream's {@code SingleTickEvent} (com/openrsc/server/event/rsc/SingleTickEvent.java): runs once, one per owner by default. */
public abstract class SingleTickEvent extends GameTickEvent {


    public abstract void action();

    /** SingleTickEvent.java:21-24. */
    public void run() {
        action();
        stop();
    }

    /** SingleTickEvent.java:10-12. */
    public SingleTickEvent(World world, Mob owner, int ticks, String description) {
        this(world, owner, ticks, description, DuplicationStrategy.ONE_PER_MOB);
    }

    /** SingleTickEvent.java:14-17. */
    public SingleTickEvent(World world, Mob owner, int ticks, String description, DuplicationStrategy duplicationStrategy) {
        super(world, owner, ticks, description, duplicationStrategy);
    }

    /** SingleTickEvent.java:14-17, for a kind the engine makes too ({@link GameTickEvent}'s). */
    protected SingleTickEvent(World world, Mob owner, int ticks, String description, DuplicationStrategy duplicationStrategy,
            Class<? extends GameTickEvent> kind, String kindName) {
        super(world, owner, ticks, description, duplicationStrategy, kind, kindName);
    }
}
