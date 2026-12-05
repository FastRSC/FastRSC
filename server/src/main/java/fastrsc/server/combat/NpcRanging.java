package fastrsc.server.combat;

import fastrsc.server.event.GameEvent;
import fastrsc.server.model.GroundItem;
import fastrsc.server.model.Mob;
import fastrsc.server.model.Npc;
import fastrsc.server.model.player.Player;
import fastrsc.server.npc.NpcAi;
import fastrsc.server.view.ViewUpdater;

/**
 * An NPC ranging a mob: upstream's {@code RangeEventNpc} (event/rsc/impl/projectile/RangeEventNpc.java), which only
 * content starts ({@code ::npcrangeevent}, {@code ::npcrangeevent2}, Admins.java:2594, :2839). Upstream's never shoots:
 * its damage is {@code RangeUtils.doRangedDamage} of the event's player owner, null for an NPC, which throws
 * (RangeEventNpc.java:88, RangeUtils.java:233-234), and a run that gets that far ends in {@code GameTickEvent.call}'s
 * catch, logged and stopped (GameTickEvent.java:57-64). Here the NPC is the shooter, a deliberate deviation (design §2, U75).
 */
public final class NpcRanging {

    /** {@code Prayers.PROTECT_FROM_MISSILES}. */
    private static final int PROTECT_FROM_MISSILES = 13;
    /** {@code ItemId.LONGBOW} and {@code ItemId.BRONZE_ARROWS}, the shot's bow and arrows (RangeEventNpc.java:88). */
    private static final int LONGBOW = 188;
    private static final int BRONZE_ARROWS = 11;
    /** {@code KillType.RANGED}. */
    private static final int KILL_RANGED = 2;

    private final Combat combat;

    NpcRanging(Combat combat) {
        this.combat = combat;
    }

    /** {@code new RangeEventNpc(world, owner, victim)} (RangeEventNpc.java:21-24): every tick, never a duplicate. */
    public GameEvent event(Npc owner, Mob victim) {
        return new GameEvent(owner, "Range Event NPC", GameEvent.Dedup.ALLOW_MULTIPLE, 1) {
            @Override
            protected void run() {
                NpcRanging.this.run(this, owner, victim);
            }
        };
    }

    /** {@code Mob.setRangeEventNpc} (Mob.java:885-891): the last one stopped, this one the NPC's and in the store. */
    public void start(Npc owner, GameEvent event) {
        if (owner.rangeEventNpc != null) {
            owner.rangeEventNpc.stop();
        }
        owner.rangeEventNpc = event;
        combat.world.events.add(event);
    }

    /** {@code RangeEventNpc.run} (RangeEventNpc.java:34-113). */
    public void run(GameEvent self, Npc owner, Mob victim) {
        int viewRange = combat.world.config.client().viewDistance() * 8 - 1;
        if ((victim instanceof Player vp && !vp.loggedIn) || Combat.hits(victim) <= 0
                || !Mob.withinRange(owner.x, owner.y, victim.x, victim.y, viewRange)) {
            owner.resetRange();
            return;
        }
        if (owner.inCombat()) {
            owner.resetRange();
            return;
        }
        if (victim.x < owner.loc.minX() - 9 || victim.x > owner.loc.maxX() + 9 || victim.y < owner.loc.minY() - 9
                || victim.y > owner.loc.maxY() + 9) {
            owner.resetRange();
            return;
        }
        boolean ownerWild = NpcAi.inWilderness(owner.x, owner.y);
        boolean victimWild = NpcAi.inWilderness(victim.x, victim.y);
        boolean unreachable = !owner.withinRange(victim, 5);
        // The third branch (:65-68) repeats the second's test, so it never runs.
        if (unreachable && ownerWild == victimWild) {
            combat.actions.movement.walkToEntity(owner, victim.x, victim.y);
            if (combat.actions.movement.reach.nextStep(owner.x, owner.y, victim) == null) {
                // A player victim alone, a deliberate deviation (design §2, U75): upstream casts the victim to a player
                // here, which throws for an NPC (:54, :61).
                if (victim instanceof Player target) {
                    Combat.message(target, "You got away");
                }
                owner.resetRange();
            }
            return;
        }
        combat.actions.movement.resetPath(owner);
        if (!combat.actions.movement.reach.path(owner.x, owner.y, victim.x, victim.y)) {
            owner.resetRange();
            self.stop();
            return;
        }
        owner.face(victim.x, victim.y);
        self.setDelayTicks(3);
        if (victim instanceof Player target && target.prayers.length > PROTECT_FROM_MISSILES && target.prayers[PROTECT_FROM_MISSILES]) {
            Combat.message(target, npcName(owner) + " is trying to shoot you!");
            self.stop();
            return;
        }
        int damage = combat.rangedDamage(owner, LONGBOW, BRONZE_ARROWS, victim, false);
        // Formulae.loseArrow (Formulae.java:651-653): lost 6 in 7.
        if (combat.stream("ammo-drop", owner).nextInt(7) != 0) {
            dropArrow(victim);
        }
        if (victim instanceof Player target) {
            Combat.message(target, npcName(owner) + " is shooting at you!");
        }
        combat.projectiles.fire(owner, victim, damage, 2, true);
        owner.killType = KILL_RANGED;
    }

    /**
     * The lost arrow (RangeEventNpc.java:92-104): onto a stack of bronze arrows on the victim's tile that every player
     * sees, else one arrow no one owns. Upstream looks the stack up for the event's player owner, null for an NPC, which
     * throws on any item in the victim's view (:115-117, ViewArea.java:76-83, GroundItem.java:107-108, :147-148), and
     * with none drops an arrow for each player online, each that player's (:94-103); here one, a
     * deliberate deviation (design §2, U75).
     */
    private void dropArrow(Mob victim) {
        GroundItem stack = ViewUpdater.visibleGroundItem(combat.world, victim, null, BRONZE_ARROWS, victim.x, victim.y);
        if (stack == null) {
            combat.world.dropItem(BRONZE_ARROWS, 1, false, null, victim.x, victim.y, false, 200);
        } else {
            stack.amount += 1;
            combat.world.ground.touched(stack);
        }
    }

    /** {@code Npc.toString} (Npc.java:913-915), which the line concatenates. */
    private static String npcName(Npc n) {
        return "[NPC:" + n.index + ":" + n.def.name() + " @ (" + n.x + ", " + n.y + ")]";
    }
}
