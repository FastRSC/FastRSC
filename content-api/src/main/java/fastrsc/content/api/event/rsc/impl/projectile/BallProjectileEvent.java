package fastrsc.content.api.event.rsc.impl.projectile;

import fastrsc.content.api.model.entity.Mob;
import fastrsc.content.api.model.world.World;

/**
 * Upstream's {@code BallProjectileEvent} (com/openrsc/server/event/rsc/impl/projectile/BallProjectileEvent.java): the
 * gnome ball thrown, its landing the subclass's {@link #doSpell}. Its landing replaces the benign one's, so a ball
 * thrown between players leaves both marked (BallProjectileEvent.java:12-17).
 */
public abstract class BallProjectileEvent extends BenignProjectileEvent {

    /** BallProjectileEvent.java:8-10. */
    protected BallProjectileEvent(World world, Mob caster, Mob opponent, int type) {
        super(world, caster, opponent, 0, type);
    }

    public abstract void doSpell();

    /** BallProjectileEvent.java:12-17. */
    @Override
    public void action() {
        if (!canceled) {
            doSpell();
        }
    }
}
