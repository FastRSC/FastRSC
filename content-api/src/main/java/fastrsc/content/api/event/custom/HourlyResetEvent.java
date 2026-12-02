package fastrsc.content.api.event.custom;

import fastrsc.content.api.model.world.World;
import fastrsc.server.Unreachable;

/**
 * Upstream's {@code HourlyResetEvent} (event/custom/HourlyResetEvent.java): each hour, every scenery object that is not
 * the world's initial one on its tile put back, or taken away where the tile had none (:33-73). This server does not
 * support it: {@code want_reset_event} is refused at a live boot and {@code ::resetevent} is refused before its plugin
 * runs, so none is ever made. The class is kept for {@code Admins}' signature, and {@code ::stopresetevent} finds none
 * to stop (Admins.java:3184-3195).
 */
public class HourlyResetEvent extends HourlyEvent {

    /** HourlyResetEvent.java:24-26, :28-31. */
    public HourlyResetEvent(World world, int lifeTime, int minute) {
        super(world, lifeTime, minute, "Hourly Scenery Reset Event");
        throw new Unreachable("::resetevent, the only caller, is refused before its plugin runs (UnsupportedCommands)");
    }

    @Override
    public void action() {
        throw new Unreachable("no HourlyResetEvent is ever made");
    }
}
