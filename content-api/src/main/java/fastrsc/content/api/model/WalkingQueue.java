package fastrsc.content.api.model;

/** Upstream's {@code WalkingQueue} (com/openrsc/server/model/WalkingQueue.java): a view of the engine mob's path. */
public class WalkingQueue {

    private final fastrsc.content.api.model.world.World world;
    private final fastrsc.server.model.Mob mob;

    public WalkingQueue(fastrsc.content.api.model.world.World world, fastrsc.server.model.Mob mob) {
        this.world = world;
        this.mob = mob;
    }

    /** WalkingQueue.java:141-143: no path, or none of it left. */
    public boolean finished() {
        if (mob instanceof fastrsc.server.model.player.Player p) {
            return p.walkQueue.isEmpty();
        }
        return ((fastrsc.server.model.Npc) mob).finishedPath();
    }

    /** WalkingQueue.java:116-127: the path's next point if the step there is open, else where the mob stands; the engine's. */
    public Point getNextMovement() {
        int[] next = world.handlers().actions().movement.nextMovement(mob);
        return Point.location(next[0], next[1]);
    }

    /**
     * WalkingQueue.java:145-147: the NPC's queue holds the path's waypoints, which its steps take in order
     * (the engine's {@code Pathing.step}).
     */
    public void setPath(Path path) {
        fastrsc.server.model.Npc n = (fastrsc.server.model.Npc) mob;
        if (path.waypoints().size() > fastrsc.server.model.Npc.MAX_PATH) {
            throw new fastrsc.server.Unreachable("content walks an NPC over a handful of fixed points (SheepHerder.java:795-805), never more than "
                    + fastrsc.server.model.Npc.MAX_PATH + " waypoints (Path.java:201-205 lets an A* path reach 51)");
        }
        int k = 0;
        for (Point p : path.waypoints()) {
            n.path[k++] = fastrsc.world.map.WorldArea.pack(p.getX(), p.getY());
        }
        n.pathHead = 0;
        n.pathLen = k;
        // A plugin's walk does not hold: a step a mob blocks drops it (WalkingQueue.java:93-96), and the roam waits for its
        // end (NpcBehavior.java:158), whatever walk the NPC had before.
        n.walkHolds = false;
    }

    /** WalkingQueue.java:129-136 for an NPC: the path gone. */
    public void reset() {
        world.handlers().actions().movement.resetPath(mob);
    }
}
