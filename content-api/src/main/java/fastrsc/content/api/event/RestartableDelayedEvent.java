package fastrsc.content.api.event;

import fastrsc.content.api.model.entity.player.Player;
import fastrsc.content.api.model.world.World;

/** Upstream's {@code RestartableDelayedEvent} (com/openrsc/server/event/RestartableDelayedEvent.java). */
public abstract class RestartableDelayedEvent extends DelayedEvent {


    protected RestartableDelayedEvent(World world, Player owner, int delayMs, String descriptor) {
        super(world, owner, delayMs, descriptor);
    }

    public abstract void reset();
}
