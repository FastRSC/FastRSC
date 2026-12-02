package fastrsc.content.api.event.rsc.impl.projectile;

import fastrsc.content.api.model.entity.Mob;
import fastrsc.content.api.model.world.World;

/**
 * Upstream's {@code CustomProjectileEvent} (com/openrsc/server/event/rsc/impl/projectile/CustomProjectileEvent.java): a
 * projectile of no damage whose landing is the subclass's {@link #doSpell}. Each subclass is its own kind in the store.
 */
public abstract class CustomProjectileEvent extends ProjectileEvent {

    /** CustomProjectileEvent.java:11-13. */
    protected CustomProjectileEvent(World world, Mob caster, Mob opponent, int type) {
        this(world, caster, opponent, type, true);
    }

    /** CustomProjectileEvent.java:15-17. */
    protected CustomProjectileEvent(World world, Mob caster, Mob opponent, int type, boolean setChasing) {
        super(world, caster, opponent, 0, type, setChasing);
    }

    /** CustomProjectileEvent.java:19-30: at any range, then an NPC turns on the player who cast it. */
    @Override
    public void action() {
        if (!canceled) {
            doSpell();
            getWorld().handlers().combat().projectiles.chaseAfterEffect(caster.engineMob(), opponent.engineMob(), shouldChase);
        }
    }

    public abstract void doSpell();
}
