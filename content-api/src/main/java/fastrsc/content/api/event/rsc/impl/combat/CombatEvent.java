package fastrsc.content.api.event.rsc.impl.combat;

import fastrsc.content.api.event.rsc.GameTickEvent;
import fastrsc.content.api.model.entity.Mob;
import fastrsc.content.api.model.world.World;

/** Upstream's {@code CombatEvent} (com/openrsc/server/event/rsc/impl/combat/CombatEvent.java), as a view over the engine's. */
public class CombatEvent extends GameTickEvent {

    private final World world;
    private final fastrsc.server.combat.Combat.CombatEvent event;

    public CombatEvent(World world, fastrsc.server.combat.Combat.CombatEvent event) {
        super(world);
        this.world = world;
        this.event = event;
    }

    /** The engine runs the fight itself. */
    public void run() {
        throw new fastrsc.server.Unreachable("a CombatEvent view is never in the event store, so nothing runs it");
    }

    /** CombatEvent.java:379-381. */
    public Mob getAttacker() {
        return world.mob(event.attacker());
    }

    /** CombatEvent.java:383-385. */
    public Mob getVictim() {
        return world.mob(event.defender());
    }

    /** CombatEvent.java:311-364, the engine's. */
    public void resetCombat() {
        event.resetCombat();
    }
}
