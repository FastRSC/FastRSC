package fastrsc.content.api.event;

import fastrsc.content.api.event.rsc.DuplicationStrategy;
import fastrsc.content.api.model.entity.player.Player;
import fastrsc.content.api.model.world.World;

/** Upstream's {@code SingleEvent} (com/openrsc/server/event/SingleEvent.java): runs once. */
public abstract class SingleEvent extends DelayedEvent {


    public SingleEvent(World world, Player owner, int delay, String descriptor) {
        super(world, owner, delay, descriptor);
    }

    public SingleEvent(World world, Player owner, int delay, String descriptor, DuplicationStrategy duplicationStrategy) {
        super(world, owner, delay, descriptor, duplicationStrategy);
    }

    public abstract void action();

    /** SingleEvent.java:22-25: the field cleared, not {@code stop()}. */
    public void run() {
        action();
        super.running = false;
    }
}
