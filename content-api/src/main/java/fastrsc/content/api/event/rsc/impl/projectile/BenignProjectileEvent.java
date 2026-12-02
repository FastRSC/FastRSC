package fastrsc.content.api.event.rsc.impl.projectile;

import fastrsc.content.api.event.rsc.SingleTickEvent;
import fastrsc.content.api.model.entity.Mob;
import fastrsc.content.api.model.world.World;

/**
 * Upstream's {@code BenignProjectileEvent} (com/openrsc/server/event/rsc/impl/projectile/BenignProjectileEvent.java): a
 * projectile shown, with no damage, no skull and no warning. Between players it marks both with its
 * {@code benignprojectile} attribute until it lands, which nothing reads.
 */
public class BenignProjectileEvent extends SingleTickEvent {

    private final Mob caster;
    private final Mob opponent;
    protected int damage;
    protected int type;
    boolean canceled;

    /** BenignProjectileEvent.java:17-28. */
    BenignProjectileEvent(World world, Mob caster, Mob opponent, int damage, int type) {
        super(world, caster, 1, "Benign Projectile Event");
        this.caster = caster;
        this.opponent = opponent;
        this.damage = damage;
        this.type = type;
        if (caster.isPlayer() && opponent.isPlayer()) {
            caster.setAttribute("benignprojectile", this);
            opponent.setAttribute("benignprojectile", this);
        }
        fastrsc.server.combat.Projectiles.show(caster.engineMob(), opponent.engineMob(), type);
    }

    /** BenignProjectileEvent.java:35-41. */
    @Override
    public void action() {
        if (caster.isPlayer() && opponent.isPlayer()) {
            caster.removeAttribute("benignprojectile");
            opponent.removeAttribute("benignprojectile");
        }
    }

    /** BenignProjectileEvent.java:43-45. */
    public void setCanceled(boolean b) {
        canceled = b;
    }
}
