package fastrsc.server.action;

import fastrsc.server.model.Mob;
import fastrsc.server.model.WorldObject;
import fastrsc.server.model.player.Player;

/**
 * A player's walk-to action, upstream's {@code WalkToAction} (model/action/WalkToAction.java): set by a
 * packet, tested once a tick right after the player's packets ({@code GameStateUpdater.executeWalkToActions},
 * GameStateUpdater.java:1293-1301), and run once, the first tick its arrival test passes. A new one
 * replaces it; {@code resetAll} clears it.
 */
public abstract class WalkToAction {

    /** {@code ActionType}. */
    public enum Type {
        OTHER, ATTACK, ATTACKMAGIC
    }

    public final Player player;
    private boolean executed;

    protected WalkToAction(Player player) {
        this.player = player;
    }

    /** {@code shouldExecuteInternal}. */
    protected abstract boolean ready();

    /** {@code executeInternal}. */
    protected abstract void run();

    public final boolean shouldExecute() {
        return !executed && ready();
    }

    /**
     * {@code execute}, then {@code finishExecution} (WalkToAction.java:18-26). While it runs, the player's
     * running action is this one: the walk-to action {@code handlePlugin} is given for a trigger it hands
     * over, whose plugin event never starts once another action has run since (PluginTickEvent.java:27-35).
     */
    public final void execute() {
        player.runningWalkToAction = this;
        try {
            run();
        } finally {
            player.runningWalkToAction = null;
        }
        finishExecution();
    }

    /** {@code finishExecution} (WalkToAction.java:23-26): done, never run again, the player's last executed action. */
    public final void finishExecution() {
        executed = true;
        player.lastExecutedWalkToAction = this;
    }

    public boolean isPvPAttack() {
        return false;
    }

    /**
     * {@code WalkToMobAction} (model/action/WalkToMobAction.java:36-51): within the radius of the mob,
     * from the tile the next step leads to (or, without projectiles ignored, from where the player
     * stands) and with the first step towards it open.
     */
    public abstract static class ToMob extends WalkToAction {

        public final Mob mob;
        private final int radius;
        private final boolean ignoreProjectileAllowed;
        public final Type type;
        private final Movement movement;

        protected ToMob(Movement movement, Player player, Mob mob, int radius, boolean ignoreProjectileAllowed, Type type) {
            super(player);
            this.movement = movement;
            this.mob = mob;
            this.radius = radius;
            this.ignoreProjectileAllowed = ignoreProjectileAllowed;
            this.type = type;
        }

        protected ToMob(Movement movement, Player player, Mob mob, int radius) {
            this(movement, player, mob, radius, true, Type.OTHER);
        }

        @Override
        protected boolean ready() {
            int[] checked = ignoreProjectileAllowed ? movement.nextMovement(player) : new int[] {player.x, player.y};
            boolean pathOpen = movement.reach.adjacentDistance(checked[0], checked[1], mob.x, mob.y, ignoreProjectileAllowed,
                    !ignoreProjectileAllowed);
            boolean now = Mob.withinRange(checked[0], checked[1], mob.x, mob.y, radius) && pathOpen;
            if (type == Type.ATTACKMAGIC && player.inCombat() && !now) {
                player.walkToAction = null;
            }
            return now;
        }

        @Override
        public boolean isPvPAttack() {
            return mob.isPlayer() && (type == Type.ATTACK || type == Type.ATTACKMAGIC);
        }
    }

    /** {@code WalkToObjectAction} (model/action/WalkToObjectAction.java): {@code atObject}. */
    public abstract static class ToObject extends WalkToAction {

        public final WorldObject object;
        private final Movement movement;

        protected ToObject(Movement movement, Player player, WorldObject object) {
            super(player);
            this.movement = movement;
            this.object = object;
        }

        @Override
        protected boolean ready() {
            return movement.reach.atObject(player, object, player.walkQueue.isEmpty());
        }
    }

    /** {@code WalkToPointAction} (model/action/WalkToPointAction.java): within a Pythagorean radius. */
    public abstract static class ToPoint extends WalkToAction {

        private final int x;
        private final int y;
        private final int radius;

        protected ToPoint(Player player, int x, int y, int radius) {
            super(player);
            this.x = x;
            this.y = y;
            this.radius = radius;
        }

        /** {@code Point.getDistancePythagoras}, truncated (Point.java:408-410). */
        @Override
        protected boolean ready() {
            return Mob.withinRange(player.x, player.y, x, y, radius);
        }
    }
}
