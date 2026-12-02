package fastrsc.server.npc;

import static org.junit.jupiter.api.Assertions.assertTrue;

import fastrsc.server.Settings;
import fastrsc.server.TestWorld;
import fastrsc.server.login.WorldEntry;
import fastrsc.server.model.GameWorld;
import fastrsc.server.model.Npc;
import fastrsc.server.player.Crowns;
import fastrsc.server.player.PlayerTick;
import fastrsc.server.view.ViewUpdater;
import fastrsc.world.config.ConfSettings;
import java.util.HashSet;
import java.util.Set;
import org.junit.jupiter.api.Test;

/**
 * How idle NPCs walk at a diagonal the walls block while both straight steps are free (a tree, a wall's end), in a seeded
 * Uranium world with no players, every NPC roaming, against Jagex's idle NPCs in the 10,034 recordings. Upstream's plan
 * ends there unless the diagonal's tile can be reached from the x tile or the y tile, so its NPCs stop at 64% of them;
 * Jagex's stop at 1% (goblins, rats, unicorns and the other wanderers; 8% over every type, a run ending there anyway),
 * stepping along y when the diagonal's tile can be reached from the x tile and along x otherwise, and walk on,
 * a deliberate deviation (design §2, U244). Bounds are wide: each count here is in the thousands. Runs only with
 * {@code -Dfastrsc.dataRoot}.
 */
class NpcWallRatesTest {

    private static final int TICKS = 2000;
    private static final int[][] D = {{0, -1}, {1, -1}, {1, 0}, {1, 1}, {0, 1}, {-1, 1}, {-1, 0}, {-1, -1}};

    private static NpcAi ai(GameWorld world) {
        Settings settings = Settings.read(ConfSettings.empty(), world.config.game().gameTick(), true);
        PlayerTick tick = new PlayerTick(world, settings, new WorldEntry(world, new ViewUpdater(world)), i -> null, p -> true, p -> {});
        NpcAi ai = new NpcAi(world);
        ai.wire(tick.actions().movement, tick.combat(), tick.actions()::resetAll, new Crowns(world, tick.packets().items()));
        return ai;
    }

    private static long key(int x, int y) {
        return ((long) x << 20) | y;
    }

    private static Set<Long> index(GameWorld world) {
        Set<Long> s = new HashSet<>();
        for (int i = 0; i < world.npcCount; i++) {
            Npc q = world.npcs[i];
            if (q != null) {
                s.add(key(q.x, q.y));
            }
        }
        return s;
    }

    private static double share(long n, long of) {
        return of == 0 ? Double.NaN : n / (double) of;
    }

    @Test
    void npcsWalkPastAWallsEndAsJagexsDo() throws Exception {
        GameWorld world = TestWorld.of("uranium.conf");
        world.populate();
        NpcAi ai = ai(world);
        Pathing walls = ai.pathing();
        int n = world.npcCount;
        int[] x = new int[n];
        int[] y = new int[n];
        int[] last = new int[n];
        int[] lastTick = new int[n];
        java.util.Arrays.fill(lastTick, -9);
        for (int i = 0; i < n; i++) {
            if (world.npcs[i] != null) {
                x[i] = world.npcs[i].x;
                y[i] = world.npcs[i].y;
            }
        }
        // At such a diagonal, by whether its tile can be reached from the x tile: [visits, a stop, along x, along y].
        long[][] at = new long[2][4];
        // After a step along x there: [steps, another step the next tick].
        long[] after = new long[2];
        int[] slidX = new int[n];
        java.util.Arrays.fill(slidX, -9);
        Set<Long> curAt = index(world);
        for (int t = 1; t <= TICKS; t++) {
            world.advanceTick();
            ai.process();
            Set<Long> prevAt = curAt;
            curAt = index(world);
            for (int i = 0; i < n; i++) {
                Npc q = world.npcs[i];
                if (q == null) {
                    continue;
                }
                int px = x[i];
                int py = y[i];
                int dx = q.x - px;
                int dy = q.y - py;
                x[i] = q.x;
                y[i] = q.y;
                int dir = -1;
                for (int d = 0; d < 8; d++) {
                    if (D[d][0] == dx && D[d][1] == dy) {
                        dir = d;
                    }
                }
                boolean idle = q.state == NpcAi.State.ROAM && !q.inCombat() && !q.respawning;
                if (slidX[i] == t - 1) {
                    after[0]++;
                    if (dir >= 0) {
                        after[1]++;
                    }
                }
                if (idle && lastTick[i] == t - 1 && (last[i] & 1) == 1 && (dir >= 0 || (dx == 0 && dy == 0))) {
                    int d = last[i];
                    int mx = D[d][0];
                    int my = D[d][1];
                    boolean clear = !prevAt.contains(key(px + mx, py)) && !prevAt.contains(key(px, py + my))
                            && !prevAt.contains(key(px + mx, py + my));
                    if (clear && !walls.wallsAllow(q, px, py, px + mx, py + my) && walls.wallsAllow(q, px, py, px + mx, py)
                            && walls.wallsAllow(q, px, py, px, py + my)) {
                        int x2 = walls.wallsAllow(q, px + mx, py, px + mx, py + my) ? 1 : 0;
                        long[] v = at[x2];
                        v[0]++;
                        if (dir < 0) {
                            v[1]++;
                        } else if (dx == mx && dy == 0) {
                            v[2]++;
                            if (x2 == 0) {
                                slidX[i] = t;
                            }
                        } else if (dx == 0 && dy == my) {
                            v[3]++;
                        }
                    }
                }
                if (dir >= 0) {
                    last[i] = dir;
                    lastTick[i] = t;
                }
            }
        }
        // Jagex, every type, off move_restrict floor: tile not reached from the x tile, a stop 0.070 of 162,822, along x
        // 0.715, along y 0.133; reached from it, along y 0.232 and along x 0.113 of 8,161 (0.473 stepped the diagonal,
        // where the doors stood otherwise). Upstream's plan here stops 0.65.
        long[] no = at[0];
        long[] yes = at[1];
        System.out.println("walls: not reached from x " + java.util.Arrays.toString(no) + ", reached " + java.util.Arrays.toString(yes)
                + ", after along x " + java.util.Arrays.toString(after));
        assertTrue(no[0] > 3_000, "diagonals walled, tile not reached from the x tile: " + no[0]);
        assertTrue(share(no[1], no[0]) < 0.2, "a stop at " + no[1] + " of " + no[0]);
        assertTrue(share(no[2], no[0]) > 0.6, "along x at " + no[2] + " of " + no[0]);
        assertTrue(no[3] * 3 < no[2], "along y " + no[3] + " against along x " + no[2]);
        assertTrue(yes[0] > 300, "diagonals walled, tile reached from the x tile: " + yes[0]);
        assertTrue(share(yes[1], yes[0]) < 0.2, "a stop at " + yes[1] + " of " + yes[0]);
        assertTrue(yes[2] * 3 < yes[3], "along x " + yes[2] + " against along y " + yes[3]);
        // After the step along x the walk goes on: Jagex steps again in 0.538 of 116,391 (off move_restrict floor).
        assertTrue(after[0] > 2_000, "steps along x: " + after[0]);
        double on = share(after[1], after[0]);
        assertTrue(on > 0.35 && on < 0.75, "a step after the step along x: " + after[1] + " of " + after[0]);
    }
}
