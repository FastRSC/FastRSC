package fastrsc.content.api.event;

import fastrsc.content.api.event.rsc.GameTickEvent;
import fastrsc.content.api.model.entity.player.Player;
import fastrsc.content.api.model.world.World;
import fastrsc.content.api.event.rsc.DuplicationStrategy;

/** Upstream's {@code DelayedEvent} (com/openrsc/server/event/DelayedEvent.java): a delay in milliseconds, whole ticks rounded up. */
public abstract class DelayedEvent extends GameTickEvent {


    /** DelayedEvent.java:11-13. */
    public DelayedEvent(World world, Player owner, long delayMs, String descriptor) {
        this(world, owner, delayMs, descriptor, DuplicationStrategy.ALLOW_MULTIPLE);
    }

    public abstract void run();

    /** DelayedEvent.java:15-17. */
    public DelayedEvent(World world, Player owner, long delayMs, String descriptor, DuplicationStrategy duplicationStrategy) {
        super(world, owner, (int) Math.ceil((double) delayMs / (double) world.getServer().getConfig().GAME_TICK), descriptor, duplicationStrategy);
    }

    /** DelayedEvent.java:21. */
    public Player getOwner() {
        return super.getPlayerOwner();
    }
}
