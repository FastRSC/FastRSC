package fastrsc.content.api.model;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertTrue;

import fastrsc.server.ContentLiveWorld;
import fastrsc.server.model.GameWorld;
import fastrsc.server.model.Npc;
import fastrsc.server.npc.Pathing;
import fastrsc.world.spawn.NpcLoc;
import java.util.List;
import java.util.Map;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

/**
 * A plugin's walk of an NPC of the world's spawns ({@code SheepHerder.walkMob}: {@code resetPath}, a new {@code Path} of
 * waypoints, {@code setPath}; SheepHerder.java:795-805). Its plan sees the mobs as upstream's planner does
 * (Path.java:87-89, :112-122), so at {@code npc_blocking} 2 a non-aggressive NPC beside the plan's diagonal leaves it
 * diagonal; and the walk does not hold, so a step a mob blocks drops it (WalkingQueue.java:93-96), whatever walk the NPC
 * had before. Cows on an open field north of Lumbridge, on a live Uranium world; runs only with {@code -Dfastrsc.dataRoot}.
 */
class PluginWalkLiveTest {

    private static final int COW = 6;
    private static final int X = 140;
    private static final int Y = 628;

    private static Npc cow(GameWorld world, int x, int y) {
        Npc n = world.registerNpc(new NpcLoc(COW, x, y, x - 10, x + 10, y - 10, y + 10));
        n.teleporting = false;
        return n;
    }

    /** Every other NPC near the field put out of the way, so only the test's cows stand on it. */
    private static void clear(GameWorld world) {
        for (Npc n : world.npcs) {
            if (n != null && Math.abs(n.x - X) <= 8 && Math.abs(n.y - Y) <= 8) {
                n.resetPath();
                n.x = X + 30;
                n.y = Y + 30;
                world.regions.moved(n);
            }
        }
    }

    private static List<Point> plan(fastrsc.content.api.model.world.World world, Npc n, int x, int y) {
        Path path = new Path(world.npc(n), Path.PathType.WALK_TO_POINT);
        path.addStep(x, y);
        path.finish();
        return List.copyOf(path.waypoints());
    }

    @Test
    void thePlanGoesDiagonallyPastANonAggressiveNpcBesideIt(@TempDir java.nio.file.Path dir) throws Exception {
        try (ContentLiveWorld live = ContentLiveWorld.boot(dir, "uranium.conf", Map.of())) {
            List<Point> planned = live.content(world -> {
                GameWorld engine = world.handlers().world();
                clear(engine);
                Npc walker = cow(engine, X, Y);
                cow(engine, X + 1, Y);
                Pathing pathing = world.handlers().actions().movement.pathing;
                assertFalse(pathing.checkAdjacent(walker, X, Y, X + 1, Y + 1), "the cow beside it blocks the diagonal step");
                return plan(world, walker, X + 2, Y + 2);
            });
            assertEquals(List.of(new Point(X + 1, Y + 1), new Point(X + 2, Y + 2)), planned);
        }
    }

    @Test
    void aStepAMobBlocksDropsTheWalkAfterAnIdleWalkThatHeld(@TempDir java.nio.file.Path dir) throws Exception {
        try (ContentLiveWorld live = ContentLiveWorld.boot(dir, "uranium.conf", Map.of())) {
            live.content(world -> {
                GameWorld engine = world.handlers().world();
                clear(engine);
                Npc walker = cow(engine, X, Y);
                Pathing pathing = world.handlers().actions().movement.pathing;
                pathing.walk(walker, X - 3, Y, true);
                walker.resetPath();
                Path path = new Path(world.npc(walker), Path.PathType.WALK_TO_POINT);
                path.addStep(X + 3, Y);
                path.finish();
                assertEquals(3, path.waypoints().size());
                new WalkingQueue(world, walker).setPath(path);
                cow(engine, X + 1, Y);
                pathing.step(walker);
                assertEquals(X, walker.x, "the cow on the tile blocks the step");
                assertFalse(walker.held, "the plugin's walk does not wait");
                assertTrue(walker.finishedPath(), "the walk is dropped");
                return null;
            });
        }
    }
}
