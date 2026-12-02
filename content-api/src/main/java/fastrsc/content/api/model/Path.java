package fastrsc.content.api.model;

import fastrsc.content.api.model.entity.Mob;
import java.util.ArrayDeque;
import java.util.Deque;

/**
 * Upstream's {@code Path} (com/openrsc/server/model/Path.java) for an NPC, the only mob content builds one for
 * (SheepHerder.walkMob): waypoints planned leg by leg from the last as {@code Path.addStep} does, over the
 * engine's {@code PathValidation.checkAdjacent} seeing the mobs as upstream's planner does (Path.java:87-89, :112-122),
 * since a plugin's walk does not hold. A player's path (its walking speed, the player blocking) is
 * refused.
 */
public class Path {

    /** Path.java:12: waypoints held at most, the start included. */
    private static final int MAXIMUM_SIZE = 50;
    private final Deque<Point> waypoints = new ArrayDeque<>();
    private final Mob mob;


    /** Path.java:16-19. */
    public Path(Mob mob, Path.PathType type) {
        if (!(mob.engineMob() instanceof fastrsc.server.model.Npc)) {
            throw new fastrsc.server.Unreachable("content makes a Path only for an NPC (SheepHerder.java:799)");
        }
        this.mob = mob;
    }

    /** Path.java:49-158 for an NPC: one tile a step, no player blocking. */
    public void addStep(int x, int y) {
        fastrsc.server.model.Npc n = (fastrsc.server.model.Npc) mob.engineMob();
        fastrsc.server.npc.Pathing pathing = mob.getWorld().handlers().actions().movement.pathing;
        if (waypoints.isEmpty()) {
            waypoints.add(new Point(n.x, n.y));
        }
        Point last = waypoints.peekLast();
        int diffX = x - last.getX();
        int diffY = y - last.getY();
        while (Math.abs(diffX) > 0 || Math.abs(diffY) > 0) {
            int moveX = Math.max(-1, Math.min(1, diffX));
            int moveY = Math.max(-1, Math.min(1, diffY));
            boolean canWalkX = pathing.checkAdjacentForPlan(n, last.getX(), last.getY(), x - (diffX - moveX), y - diffY);
            boolean canWalkY = pathing.checkAdjacentForPlan(n, last.getX(), last.getY(), x - diffX, y - (diffY - moveY));
            boolean canWalkXY = pathing.checkAdjacentForPlan(n, last.getX(), last.getY(), x - (diffX - moveX), y - (diffY - moveY));
            if (Math.abs(diffX) > 0 && Math.abs(diffY) > 0 && canWalkX && canWalkY) {
                if (canWalkXY) {
                    diffX -= moveX;
                    diffY -= moveY;
                } else {
                    boolean canWalkX2 = pathing.checkAdjacentForPlan(n, x - (diffX - moveX), y - diffY, x - (diffX - moveX), y - (diffY - moveY));
                    boolean canWalkY2 = pathing.checkAdjacentForPlan(n, x - diffX, y - (diffY - moveY), x - (diffX - moveX), y - (diffY - moveY));
                    if (canWalkX2) {
                        diffX -= moveX;
                    } else if (canWalkY2) {
                        diffY -= moveY;
                    } else {
                        return;
                    }
                }
            } else if (Math.abs(diffX) > 0 && canWalkX) {
                diffX -= moveX;
            } else if (Math.abs(diffY) > 0 && canWalkY) {
                diffY -= moveY;
            } else {
                diffX -= moveX;
                diffY -= moveY;
            }
            addStepInternal(x - diffX, y - diffY);
            last = waypoints.peekLast();
        }
    }

    /** Path.java:160-198: none past the maximum, none that goes nowhere. */
    private void addStepInternal(int x, int y) {
        if (waypoints.size() >= MAXIMUM_SIZE) {
            return;
        }
        Point last = waypoints.peekLast();
        if (x != last.getX() || y != last.getY()) {
            waypoints.add(new Point(x, y));
        }
    }

    /** Path.java:201-205: a waypoint put at the front, as the A* search builds its path from the end. */
    public void addDirect(int x, int y) {
        if (waypoints.size() > MAXIMUM_SIZE) {
            return;
        }
        waypoints.addFirst(new Point(x, y));
    }

    /** Path.java:206-208: the start dropped. */
    public void finish() {
        waypoints.removeFirst();
    }

    /** Path.java:210-212. */
    public boolean isEmpty() {
        return waypoints.isEmpty();
    }

    /** The waypoints, in order. */
    Deque<Point> waypoints() {
        return waypoints;
    }

    public enum PathType {
    
        WALK_TO_POINT, WALK_TO_ENTITY
    }
}
