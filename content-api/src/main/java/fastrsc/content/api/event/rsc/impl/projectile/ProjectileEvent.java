package fastrsc.content.api.event.rsc.impl.projectile;

import fastrsc.content.api.event.rsc.DuplicationStrategy;
import fastrsc.content.api.event.rsc.SingleTickEvent;
import fastrsc.content.api.model.entity.Mob;
import fastrsc.content.api.model.world.World;

/**
 * Upstream's {@code ProjectileEvent} (com/openrsc/server/event/rsc/impl/projectile/ProjectileEvent.java), over the
 * engine's ({@code Projectiles}): made, it shows the projectile and warns a shot player; a tick later it lands. Any mob
 * casts. The store takes one of this exact class as the engine's own, one per caster.
 */
public class ProjectileEvent extends SingleTickEvent {

    Mob caster;
    Mob opponent;
    protected int damage;
    protected int type;
    boolean canceled;
    boolean shouldChase;

    /** ProjectileEvent.java:25-27: the NPC hit turns on its caster. */
    public ProjectileEvent(World world, Mob caster, Mob opponent, int damage, int type) {
        this(world, caster, opponent, damage, type, true);
    }

    /** ProjectileEvent.java:29-31. */
    public ProjectileEvent(World world, Mob caster, Mob opponent, int damage, int type, boolean setChasing) {
        this(world, caster, opponent, damage, type, setChasing, DuplicationStrategy.ONE_PER_MOB);
    }

    /** ProjectileEvent.java:33-53. */
    public ProjectileEvent(World world, Mob caster, Mob opponent, int damage, int type, boolean setChasing,
            DuplicationStrategy duplicationStrategy) {
        super(world, caster, 1, "Projectile Event", duplicationStrategy, ProjectileEvent.class,
                fastrsc.server.combat.Projectiles.EVENT_NAME);
        this.caster = caster;
        this.opponent = opponent;
        this.damage = damage;
        this.type = type;
        this.shouldChase = setChasing;
        world.handlers().combat().projectiles.launch(caster.engineMob(), opponent.engineMob(), type);
    }

    /** ProjectileEvent.java:59-75: the engine's landing. */
    @Override
    public void action() {
        if (!canceled) {
            getWorld().handlers().combat().projectiles.land(caster.engineMob(), opponent.engineMob(), damage, type, shouldChase);
        }
    }

    /** ProjectileEvent.java:179-181. */
    public void setCanceled(boolean b) {
        canceled = b;
    }
}
