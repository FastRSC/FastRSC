package fastrsc.server.combat;

import fastrsc.server.event.GameEvent;
import fastrsc.server.model.Mob;
import fastrsc.server.model.Npc;
import fastrsc.server.model.player.Player;

/**
 * Poison: {@code Mob.startPoisonEvent}, {@code getCurrentPoisonPower} and {@code cure} (Mob.java:896-945),
 * and the {@code PoisonEvent} (event/rsc/impl/PoisonEvent.java) that deals it every 32 ticks.
 */
public final class Poison {

    private final Combat combat;

    Poison(Combat combat) {
        this.combat = combat;
    }

    /**
     * {@code Mob.startPoisonEvent}: a running poison cured first, then a new event at the mob's poison damage,
     * a player's in its own tick, an NPC's in the event phase.
     */
    public void start(Mob m) {
        if (m.poisonEvent != null) {
            cure(m);
        }
        PoisonEvent e = new PoisonEvent(m, m.poisonDamage);
        m.poisonEvent = e;
        combat.world.events.add(e);
    }

    /** {@code setPoisonPower} on the running event, as a login's {@code poisoned} key sets it (Player.java:2081-2084). */
    public static void setPower(Mob m, int power) {
        ((PoisonEvent) m.poisonEvent).power = power;
    }

    /** {@code Mob.getCurrentPoisonPower}: the running event's power, 0 for none. */
    public static int currentPower(Mob m) {
        return m.poisonEvent instanceof PoisonEvent e ? e.power : 0;
    }

    /** {@code Mob.cure}: the running event stopped and forgotten, and a player's {@code poisoned} key with it. */
    public static void cure(Mob m) {
        if (m.poisonEvent != null) {
            m.poisonEvent.stop();
            m.poisonEvent = null;
            if (m instanceof Player p) {
                p.cache.remove("poisoned");
            }
        }
    }

    /** {@code PoisonEvent}: 32 ticks, never a duplicate. */
    private final class PoisonEvent extends GameEvent {

        int power;

        PoisonEvent(Mob owner, int power) {
            super(owner, "Poison Event", Dedup.ALLOW_MULTIPLE, 32);
            this.power = power;
        }

        /** Under 10 the mob is cured; else a tenth of the power lost, the power down by two (PoisonEvent.java:22-35). */
        @Override
        protected void run() {
            if (power < 10) {
                cure(owner());
                return;
            }
            int damage = (int) Math.round((double) (power / 10));
            power -= 2;
            if (owner() instanceof Player p) {
                Combat.message(p, "@gr3@You @gr2@are @gr1@poisioned! @gr2@You @gr3@lose @gr2@" + damage + " @gr1@health.");
                p.cache.put("poisoned", power);
                combat.damage(p, damage);
            } else {
                combat.damage((Npc) owner(), damage);
            }
        }
    }
}
