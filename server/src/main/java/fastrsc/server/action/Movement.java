package fastrsc.server.action;

import fastrsc.server.model.GameWorld;
import fastrsc.server.model.Mob;
import fastrsc.server.model.Npc;
import fastrsc.server.model.player.Player;
import fastrsc.server.npc.Pathing;
import fastrsc.server.player.Walking;
import fastrsc.world.map.WorldArea;

/**
 * A mob's walking queue as the interactions see it, for a player or an NPC: {@code WalkingQueue.getNextMovement},
 * {@code Mob.walkToEntity}, {@code Mob.resetPath} and {@code Mob.finishedPath}.
 */
public final class Movement {

    public final GameWorld world;
    public final Reach reach;
    public final Walking walking;
    public final Pathing pathing;

    public Movement(GameWorld world, Walking walking, Pathing pathing) {
        this.world = world;
        this.reach = new Reach(world);
        this.walking = walking;
        this.pathing = pathing;
    }

    /** {@code WalkingQueue.getNextMovement} (WalkingQueue.java:116-127): where the next step leads, or where the mob stands. */
    public int[] nextMovement(Mob m) {
        if (m instanceof Player p) {
            int[] next = p.walkQueue.peek();
            if (next == null || !pathing.checkAdjacentForPlayer(p, p.x, p.y, next[0], next[1])) {
                return new int[] {p.x, p.y};
            }
            return new int[] {next[0], next[1]};
        }
        Npc n = (Npc) m;
        if (n.pathLen == 0) {
            return new int[] {n.x, n.y};
        }
        int next = n.path[n.pathHead];
        int nx = WorldArea.x(next);
        int ny = WorldArea.y(next);
        if (!pathing.checkAdjacent(n, n.x, n.y, nx, ny)) {
            return new int[] {n.x, n.y};
        }
        return new int[] {nx, ny};
    }

    /** {@code Mob.walkToEntity} (Mob.java:715-721): the queue reset, then one step's path to the tile. */
    public void walkToEntity(Mob m, int x, int y) {
        if (m instanceof Player p) {
            walking.walkToEntity(p, x, y);
        } else {
            pathing.walk((Npc) m, x, y, false);
        }
    }

    /** {@code Mob.setLocation(point, false)}: a player's or an NPC's. */
    public void setLocation(Mob m, int x, int y) {
        if (m instanceof Player p) {
            walking.setLocation(p, x, y);
        } else {
            pathing.moveTo((Npc) m, x, y);
        }
    }

    /** {@code Mob.resetPath}. */
    public void resetPath(Mob m) {
        if (m instanceof Player p) {
            Walking.reset(world, p);
        } else {
            ((Npc) m).resetPath();
        }
    }

    public boolean finishedPath(Mob m) {
        if (m instanceof Player p) {
            return p.walkQueue.isEmpty();
        }
        return ((Npc) m).finishedPath();
    }
}
