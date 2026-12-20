package fastrsc.server.player;

import static org.junit.jupiter.api.Assertions.assertTrue;

import fastrsc.server.TestWorld;
import fastrsc.server.model.GameWorld;
import fastrsc.server.model.player.Player;
import fastrsc.server.npc.Pathing;
import java.util.ArrayList;
import java.util.List;
import java.util.Map;
import java.util.SplittableRandom;
import org.junit.jupiter.api.Test;

/**
 * A walk past a full path ({@link Walking#walkTo}, which stops the loop once the passes left would change nothing) leaves
 * the player as upstream's loop, which walks on a pass a tile to each later step (Path.java:49-164), does: the same
 * waypoints, the tile the player-blocking test last looked at, the facing and its flag. {@link #upstream} is that loop as
 * fastrsc ran it before, kept here to compare with. Thousands of walks in each player-blocking mode, each to a point
 * and to an entity, from tiles among Lumbridge's, Draynor's and Varrock's walls, with other players standing on some of
 * the steps, near and far, many past the 50 waypoints, some by the world's edges and off them (a check there throws). Needs {@code -Dfastrsc.dataRoot}.
 */
class WalkingFullPathTest {

    private static final int MAX_PATH = 50;

    /** The walk as upstream runs it: every pass of every step, past a full path. */
    private static void upstream(GameWorld world, Pathing pathing, Player p, int firstX, int firstY, int[] dx, int[] dy,
            boolean walkToPoint) {
        p.walkQueue.clear();
        p.pathSet = true;
        int[] path = new int[MAX_PATH * 2];
        path[0] = p.x;
        path[1] = p.y;
        int[] size = {1};
        upstreamStep(world, pathing, p, path, size, firstX, firstY, walkToPoint);
        for (int i = 0; i < dx.length; i++) {
            upstreamStep(world, pathing, p, path, size, firstX + dx[i], firstY + dy[i], walkToPoint);
        }
        for (int i = 1; i < size[0]; i++) {
            p.walkQueue.add(new int[] {path[i * 2], path[i * 2 + 1]});
        }
    }

    private static void upstreamStep(GameWorld world, Pathing pathing, Player p, int[] path, int[] size, int x, int y,
            boolean walkToPoint) {
        int lastX = path[(size[0] - 1) * 2];
        int lastY = path[(size[0] - 1) * 2 + 1];
        int diffX = x - lastX;
        int diffY = y - lastY;
        while (Math.abs(diffX) > 0 || Math.abs(diffY) > 0) {
            int moveX = Math.max(-1, Math.min(1, diffX));
            int moveY = Math.max(-1, Math.min(1, diffY));
            boolean canWalkX = pathing.checkAdjacentForPlayer(p, lastX, lastY, x - (diffX - moveX), y - diffY);
            boolean canWalkY = pathing.checkAdjacentForPlayer(p, lastX, lastY, x - diffX, y - (diffY - moveY));
            boolean canWalkXY = pathing.checkAdjacentForPlayer(p, lastX, lastY, x - (diffX - moveX), y - (diffY - moveY));
            if (world.config.custom().playerBlocking() == 1 && walkToPoint && !p.isFollowing()
                    && (Math.abs(diffX) == 1 || Math.abs(diffY) == 1) && pathing.isPlayerBlocking(p, x, y)) {
                return;
            }
            if (Math.abs(diffX) > 0 && Math.abs(diffY) > 0 && canWalkX && canWalkY) {
                if (canWalkXY) {
                    diffX -= moveX;
                    diffY -= moveY;
                } else {
                    boolean canWalkX2 = pathing.checkAdjacentForPlayer(
                            p, x - (diffX - moveX), y - diffY, x - (diffX - moveX), y - (diffY - moveY));
                    boolean canWalkY2 = pathing.checkAdjacentForPlayer(
                            p, x - diffX, y - (diffY - moveY), x - (diffX - moveX), y - (diffY - moveY));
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
            int sx = x - diffX;
            int sy = y - diffY;
            if (size[0] < MAX_PATH && (sx != lastX || sy != lastY)) {
                path[size[0] * 2] = sx;
                path[size[0] * 2 + 1] = sy;
                size[0]++;
                lastX = sx;
                lastY = sy;
            }
        }
    }

    /** What a walk leaves of the walker that anything reads. */
    private static String state(Player p) {
        StringBuilder b = new StringBuilder();
        b.append("pathSet=").append(p.pathSet).append(" clicked=").append(p.lastTileClicked).append(" sprite=")
                .append(p.sprite).append(" changed=").append(p.spriteChanged).append(" path=");
        for (int[] step : p.walkQueue) {
            b.append('(').append(step[0]).append(',').append(step[1]).append(')');
        }
        return b.toString();
    }

    private static void reset(Player p, int sprite) {
        p.walkQueue.clear();
        p.pathSet = false;
        p.lastTileClicked = -1;
        p.sprite = sprite;
        p.spriteChanged = false;
    }

    /** About the walls of Lumbridge, Draynor and Varrock, and along each edge of the world. */
    private static final int[][] AREAS = {
        {100, 620, 150, 680},
        {190, 620, 240, 660},
        {100, 480, 160, 540},
        {0, 400, 60, 700},
        {100, 0, 200, 60},
        {fastrsc.world.map.WorldArea.WIDTH - 60, 400, fastrsc.world.map.WorldArea.WIDTH, 700},
        {100, fastrsc.world.map.WorldArea.HEIGHT - 60, 200, fastrsc.world.map.WorldArea.HEIGHT}
    };

    private static int far(SplittableRandom r) {
        int kind = r.nextInt(20);
        return kind < 14 ? r.nextInt(-40, 41) : kind < 19 ? r.nextInt(-400, 401) : r.nextInt(-4000, 4001);
    }

    private static void compare(int mode, int walks) throws Exception {
        GameWorld world = TestWorld.of("uranium.conf", Map.of("player_blocking", String.valueOf(mode)));
        Walking walking = new Walking(world);
        Pathing pathing = new Pathing(world);
        Player p = TestWorld.player(world, "walker", 1, 120, 648);
        List<Player> others = new ArrayList<>();
        for (int i = 0; i < 6; i++) {
            others.add(TestWorld.player(world, "other" + i, 2 + i, 120 + i, 650));
        }
        SplittableRandom r = new SplittableRandom(7 + mode);
        List<String> differ = new ArrayList<>();
        int full = 0;
        int thrown = 0;
        for (int walk = 0; walk < walks && differ.size() < 5; walk++) {
            int[] area = AREAS[r.nextInt(AREAS.length)];
            p.x = r.nextInt(area[0], area[2]);
            p.y = r.nextInt(area[1], area[3]);
            world.regions.moved(p);
            int firstX = p.x + far(r);
            int firstY = p.y + far(r);
            int n = r.nextInt(10) < 3 ? r.nextInt(4) : r.nextInt(Math.abs(firstX - p.x) > 400 ? 60 : 160);
            int[] dx = new int[n];
            int[] dy = new int[n];
            for (int i = 0; i < n; i++) {
                boolean small = r.nextBoolean();
                dx[i] = small ? r.nextInt(-3, 4) : r.nextInt(-128, 128);
                dy[i] = small ? r.nextInt(-3, 4) : r.nextInt(-128, 128);
            }
            // Others on some of the steps, and about the walker.
            for (Player o : others) {
                int k = r.nextInt(n + 2);
                if (k < n) {
                    o.x = firstX + dx[k];
                    o.y = firstY + dy[k];
                } else if (k == n) {
                    o.x = firstX;
                    o.y = firstY;
                } else {
                    o.x = p.x + r.nextInt(-2, 3);
                    o.y = p.y + r.nextInt(-2, 3);
                }
                if (!fastrsc.world.map.WorldArea.withinWorld(o.x, o.y)) {
                    o.x = p.x;
                    o.y = p.y;
                }
                world.regions.moved(o);
            }
            boolean toPoint = r.nextInt(4) != 0;
            int sprite = r.nextInt(8);
            reset(p, sprite);
            // What was thrown by its class alone: C2 throws a hot site's exception without its message.
            String threw = "";
            try {
                upstream(world, pathing, p, firstX, firstY, dx, dy, toPoint);
            } catch (RuntimeException e) {
                threw = " threw " + e.getClass().getName();
                thrown++;
            }
            String theirs = state(p) + threw;
            if (p.walkQueue.size() == MAX_PATH - 1) {
                full++;
            }
            reset(p, sprite);
            threw = "";
            try {
                walking.walkTo(p, firstX, firstY, dx, dy, toPoint);
            } catch (RuntimeException e) {
                threw = " threw " + e.getClass().getName();
            }
            String ours = state(p) + threw;
            if (!theirs.equals(ours)) {
                differ.add("walk " + walk + " from (" + p.x + "," + p.y + ") to (" + firstX + "," + firstY + ") +" + n
                        + " steps, to a point " + toPoint + ":\n  upstream " + theirs + "\n  fastrsc  " + ours);
            }
        }
        assertTrue(differ.isEmpty(), "mode " + mode + ":\n" + String.join("\n", differ));
        assertTrue(full > walks / 10, "mode " + mode + ": " + full + " walks filled the path");
        assertTrue(thrown > walks / 50, "mode " + mode + ": " + thrown + " walks left the world");
        System.out.println("mode " + mode + ": " + walks + " walks, " + full + " filled the path, " + thrown
                + " left the world");
    }

    @Test
    void noPlayerBlocking() throws Exception {
        compare(0, 1000);
    }

    @Test
    void theLastStepsPlayerBlocks() throws Exception {
        compare(1, 1000);
    }

    @Test
    void playersBlockLikeWalls() throws Exception {
        compare(2, 1000);
    }

    /**
     * A packet of far steps, each a pass a tile from the 50th waypoint upstream, costs this a few passes a step. The
     * passes are counted, not timed: a shared runner's slow moment passes, a pass a tile (tens of thousands a step)
     * fails.
     */
    @Test
    void thirtyThousandFarStepsTakeAFewPassesEach() throws Exception {
        for (int mode = 0; mode <= 2; mode++) {
            GameWorld world = TestWorld.of("uranium.conf", Map.of("player_blocking", String.valueOf(mode)));
            Walking walking = new Walking(world);
            Player p = TestWorld.player(world, "walker", 1, 120, 648);
            int[] zeros = new int[30_000];
            walking.walkTo(p, 120, 3700, zeros, zeros, true);
            walking.walkTo(p, 32767, 32767, zeros, zeros, true);
            walking.walkTo(p, -32768, 32767, zeros, zeros, false);
            long steps = 3L * (zeros.length + 1);
            String said = "mode " + mode + ": " + walking.passes + " passes for " + steps + " steps";
            System.out.println(said);
            assertTrue(walking.passes < 10 * steps, said);
        }
    }
}
