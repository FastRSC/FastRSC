package fastrsc.server.action;

import fastrsc.server.event.GameEvent;
import fastrsc.server.model.Mob;
import fastrsc.server.model.player.Player;

/**
 * {@code Mob.setFollowing} and {@code Mob.resetFollowing} (Mob.java:427-477, :626-664): a follow is an
 * event of the follower's, run every tick from the one it was set in, that walks towards the followed
 * mob whenever the last path is done.
 */
public final class Following {

    /** The de-duplication name: every follow comes from one anonymous class (Mob.java:440). */
    private static final String NAME = "Mob$FollowEvent";

    private final Movement movement;
    private final int viewRange;

    public Following(Movement movement) {
        this.movement = movement;
        this.viewRange = movement.world.config.client().viewDistance() * 8 - 1;
    }

    /** {@code Mob.setFollowing(mob, radius, canInterrupt, stopAtEnd)}. */
    public void set(Mob follower, Mob target, int radius, boolean canInterrupt, boolean stopAtEnd) {
        if (follower.isFollowing()) {
            reset(follower);
        }
        if (stopAtEnd) {
            follower.endFollowRadius = radius;
        }
        follower.following = target;
        FollowEvent e = new FollowEvent(follower, target, radius, canInterrupt);
        follower.followEvent = e;
        movement.world.events.add(e);
    }

    /** {@code Mob.resetFollowing()}: {@link #reset(Mob, boolean)} telling a moderator its spirit left (Mob.java:663-665). */
    public void reset(Mob m) {
        reset(m, true);
    }

    /**
     * {@code Mob.resetFollowing(tellLeft)} (Mob.java:626-661): the follow's event out of the store at once, the automatic
     * possession stopped, then a possession: the moderator told, made visible again only after an NPC's, and its event
     * stopped; then the path reset.
     */
    public void reset(Mob m, boolean tellLeft) {
        m.following = null;
        m.endFollowRadius = -1;
        if (m.followEvent != null) {
            m.followEvent.stop();
            movement.world.events.remove(m.followEvent);
            m.followEvent = null;
        }
        if (m.lainEvent != null) {
            m.lainEvent.stop();
            m.lainEvent = null;
        }
        if (m.possessionEvent != null) {
            if (tellLeft && m instanceof Player p) {
                if (m.possessing instanceof Player) {
                    fastrsc.server.combat.Combat.message(p, "Your spirit has left @mag@" + m.possessingUsername + "@whi@ and returned to your body.");
                } else {
                    String name = movement.world.image.definitions().npc(((fastrsc.server.model.Npc) m.possessing).id).name();
                    fastrsc.server.combat.Combat.message(p, "Your spirit has left @mag@" + name + "@whi@ and returned to your body.");
                    p.appearanceChanged = true;
                    p.cache.put("invisible", false);
                }
            }
            m.possessionEvent.stop();
            m.possessionEvent = null;
            m.possessing = null;
            m.possessingUsername = null;
        }
        movement.resetPath(m);
    }


    /** {@code Mob.withinRange(Entity)}: within the view distance (Mob.java:367-372). */
    boolean inView(Mob a, Mob b) {
        return Mob.withinRange(a.x, a.y, b.x, b.y, viewRange);
    }

    private final class FollowEvent extends GameEvent {

        private final Mob follower;
        private final Mob target;
        private final int radius;
        private final boolean canInterrupt;

        FollowEvent(Mob follower, Mob target, int radius, boolean canInterrupt) {
            super(follower, NAME, Dedup.ONE_PER_MOB, 0);
            this.follower = follower;
            this.target = target;
            this.radius = radius;
            this.canInterrupt = canInterrupt;
        }

        @Override
        protected void run() {
            if (delayTicks() == 0) {
                setDelayTicks(1);
            }
            if (target.removed || follower.inCombat()) {
                reset(follower);
                return;
            }
            boolean duelActive = follower instanceof Player fp && fp.duel.active;
            boolean shouldInterrupt = canInterrupt && !duelActive && follower.busy;
            boolean shouldStopWalking = follower.withinRange(target, radius)
                    && movement.reach.adjacentDistance(follower.x, follower.y, target.x, target.y, true, false) && timesRan() >= 1;
            if (!inView(follower, target) || shouldInterrupt) {
                if (!target.isFollowing()) {
                    reset(follower);
                }
            } else if ((radius > 0 && nextIsOn(follower, target)) || shouldStopWalking) {
                movement.resetPath(follower);
            } else if (movement.finishedPath(follower)) {
                movement.walkToEntity(follower, target.x, target.y);
            }
        }

        private boolean nextIsOn(Mob m, Mob t) {
            int[] next = movement.nextMovement(m);
            return next[0] == t.x && next[1] == t.y;
        }
    }

    /**
     * The end of a follow that stops on arrival, after the follower's step ({@code Player.updatePosition},
     * Player.java:2443-2450): in range once the event has run, and the first step towards the target open.
     */
    public void endOnArrival(Player p) {
        if (p.isFollowing() && p.endFollowRadius > -1 && p.followEvent.timesRan() >= 1 && p.withinRange(p.following, p.endFollowRadius)
                && movement.reach.adjacentDistance(p.x, p.y, p.following.x, p.following.y, true, false)) {
            reset(p);
            movement.resetPath(p);
        }
    }
}
