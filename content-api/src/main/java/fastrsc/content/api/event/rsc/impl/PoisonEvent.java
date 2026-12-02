package fastrsc.content.api.event.rsc.impl;

import fastrsc.content.api.event.rsc.GameTickEvent;
import fastrsc.content.api.model.world.World;

/**
 * Upstream's {@code PoisonEvent} (com/openrsc/server/event/rsc/impl/PoisonEvent.java): a view over the poison the
 * engine runs for a mob ({@code Poison}), which is what the mob's {@code poisonEvent} attribute holds upstream
 * (Mob.java:928-935).
 */
public class PoisonEvent extends GameTickEvent {

    private final fastrsc.server.model.Mob mob;

    /** The view of the mob's running poison. */
    public PoisonEvent(World world, fastrsc.server.model.Mob mob) {
        super(world);
        this.mob = mob;
    }

    /** The engine runs the poison itself. */
    public void run() {
        throw new fastrsc.server.Unreachable("a PoisonEvent view is never in the event store, so nothing runs it");
    }

    /** PoisonEvent.java:38-40. */
    public void setPoisonPower(int int1) {
        fastrsc.server.combat.Poison.setPower(mob, int1);
    }

    /** PoisonEvent.java:43-45. */
    public int getPoisonPower() {
        return fastrsc.server.combat.Poison.currentPower(mob);
    }
}
