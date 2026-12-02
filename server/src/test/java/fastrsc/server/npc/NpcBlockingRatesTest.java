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
import java.util.ArrayList;
import java.util.HashMap;
import java.util.List;
import java.util.Map;
import org.junit.jupiter.api.Test;

/**
 * How NPCs meet one another in a seeded Uranium world with no players, every NPC roaming, against Jagex's idle NPCs in
 * the 10,034 recordings. Upstream's NPCs step onto a standing NPC's tile in 18% of the steps beside one and follow into a
 * tile vacated that tick whichever NPC left it first; Jagex's never step onto one, follow only an NPC of lower index,
 * which moved before them, and wait, or step around a diagonal, at a step an NPC blocks, turning at a blocked
 * straight step only where the walk goes on diagonally, and step into the freed tile as often after a long wait as after
 * a short one, a deliberate deviation (design §2, U230). Bounds are wide: each count here is in the thousands. Runs only with
 * {@code -Dfastrsc.dataRoot}.
 */
class NpcBlockingRatesTest {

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

    private static Map<Long, List<Integer>> index(GameWorld world) {
        Map<Long, List<Integer>> m = new HashMap<>();
        for (int i = 0; i < world.npcCount; i++) {
            Npc q = world.npcs[i];
            // A dead NPC, or a slot U249 keeps that never spawns, holds no tile.
            if (q != null && !q.removed) {
                m.computeIfAbsent(key(q.x, q.y), k -> new ArrayList<>()).add(i);
            }
        }
        return m;
    }

    private static int held(Map<Long, List<Integer>> at, int x, int y, int self) {
        List<Integer> l = at.get(key(x, y));
        if (l != null) {
            for (int j : l) {
                if (j != self) {
                    return j;
                }
            }
        }
        return -1;
    }

    private static double share(long n, long of) {
        return of == 0 ? Double.NaN : n / (double) of;
    }

    @Test
    void npcsMeetAsJagexsDo() throws Exception {
        GameWorld world = TestWorld.of("uranium.conf");
        world.populate();
        NpcAi ai = ai(world);
        int n = world.npcCount;
        int[] x = new int[n];
        int[] y = new int[n];
        int[] dir = new int[n];
        int[] d1 = new int[n];
        int[] t1 = new int[n];
        int[] d2 = new int[n];
        int[] t2 = new int[n];
        int[] gapStart = new int[n];
        int[] gapCat = new int[n];
        int[] gapDir = new int[n];
        int[] aheadX = new int[n];
        int[] aheadY = new int[n];
        boolean[] firstFreeSeen = new boolean[n];
        java.util.Arrays.fill(t1, -9);
        java.util.Arrays.fill(t2, -9);
        java.util.Arrays.fill(gapStart, -1);
        for (int i = 0; i < n; i++) {
            if (world.npcs[i] != null) {
                x[i] = world.npcs[i].x;
                y[i] = world.npcs[i].y;
            }
        }
        long ontoOpp = 0;
        long onto = 0;
        long[] followOpp = new long[2];
        long[] follow = new long[2];
        // A step after two in direction d, by d diagonal (1) or not (0), with an NPC standing on the tile ahead: [pause, straight on, 45 degrees].
        long[][] blocked = new long[2][3];
        long[] turned = new long[2];
        // First ticks with the tile ahead free, after a wait of 2 to 5 ticks and of 11 to 40: [trials, into it].
        long[] freedEarly = new long[2];
        long[] freedLate = new long[2];
        long[] cornered = new long[2];
        long[] freed = new long[2];
        long[] gapsAtOne = new long[3];
        long[] walksAtOne = new long[3];
        long[] straightAtOne = new long[3];
        Map<Long, List<Integer>> curAt = index(world);
        for (int t = 1; t <= TICKS; t++) {
            world.advanceTick();
            ai.process();
            Map<Long, List<Integer>> prevAt = curAt;
            curAt = index(world);
            int[] px = x.clone();
            int[] py = y.clone();
            boolean[] stepped = new boolean[n];
            for (int i = 0; i < n; i++) {
                Npc q = world.npcs[i];
                if (q == null) {
                    continue;
                }
                int dx = q.x - x[i];
                int dy = q.y - y[i];
                if ((dx != 0 || dy != 0) && Math.abs(dx) <= 1 && Math.abs(dy) <= 1) {
                    stepped[i] = true;
                    for (int d = 0; d < 8; d++) {
                        if (D[d][0] == dx && D[d][1] == dy) {
                            dir[i] = d;
                        }
                    }
                }
                x[i] = q.x;
                y[i] = q.y;
            }
            for (int i = 0; i < n; i++) {
                if (world.npcs[i] == null) {
                    continue;
                }
                if (t1[i] == t - 1 && t2[i] == t - 2 && d1[i] == d2[i]) {
                    int d = d1[i];
                    int ax = px[i] + D[d][0];
                    int ay = py[i] + D[d][1];
                    int bp = held(prevAt, ax, ay, i);
                    int rel = stepped[i] ? (dir[i] - d + 8) & 7 : -1;
                    if (bp >= 0 && bp == held(curAt, ax, ay, i)) {
                        int c = rel < 0 ? 0 : rel == 0 ? 1 : rel == 1 || rel == 7 ? 2 : -1;
                        if (c >= 0) {
                            blocked[d & 1][c]++;
                        }
                        if ((d & 1) == 0) {
                            turned[0]++;
                            if (rel == 2 || rel == 6) {
                                turned[1]++;
                            }
                        }
                    } else if ((d & 1) == 1 && bp < 0 && held(curAt, ax, ay, i) < 0) {
                        int sides = 0;
                        for (int s : new int[] {(d + 1) & 7, (d + 7) & 7}) {
                            int sx = px[i] + D[s][0];
                            int sy = py[i] + D[s][1];
                            int b = held(prevAt, sx, sy, i);
                            if (b >= 0 && b == held(curAt, sx, sy, i)) {
                                sides++;
                            }
                        }
                        if (sides == 1) {
                            cornered[0]++;
                            if (rel == 0) {
                                cornered[1]++;
                            }
                        }
                    }
                }
                if (stepped[i]) {
                    d2[i] = d1[i];
                    t2[i] = t1[i];
                    d1[i] = dir[i];
                    t1[i] = t;
                }
            }
            for (int i = 0; i < n; i++) {
                Npc a = world.npcs[i];
                if (!stepped[i] || a.def.aggressive()) {
                    continue;
                }
                for (int dx = -1; dx <= 1; dx++) {
                    for (int dy = -1; dy <= 1; dy++) {
                        List<Integer> l = (dx == 0 && dy == 0) ? null : prevAt.get(key(px[i] + dx, py[i] + dy));
                        if (l == null) {
                            continue;
                        }
                        for (int j : l) {
                            if (j == i || world.npcs[j] == null || world.npcs[j].def.aggressive()) {
                                continue;
                            }
                            boolean into = px[j] == x[i] && py[j] == y[i];
                            if (!stepped[j] && x[j] == px[j] && y[j] == py[j]) {
                                ontoOpp++;
                                if (into) {
                                    onto++;
                                }
                            } else {
                                int below = j < i ? 1 : 0;
                                followOpp[below]++;
                                if (into) {
                                    follow[below]++;
                                }
                            }
                        }
                    }
                }
            }
            for (int i = 0; i < n; i++) {
                Npc q = world.npcs[i];
                if (q == null) {
                    continue;
                }
                if (gapStart[i] >= 0) {
                    int g = t - gapStart[i] - 1;
                    if (gapCat[i] == 1 && !firstFreeSeen[i] && held(prevAt, aheadX[i], aheadY[i], i) < 0 && (gapDir[i] & 1) == 0) {
                        firstFreeSeen[i] = true;
                        boolean into = stepped[i] && x[i] == aheadX[i] && y[i] == aheadY[i];
                        freed[0]++;
                        if (into) {
                            freed[1]++;
                        }
                        long[] band = g >= 2 && g <= 5 ? freedEarly : g >= 11 && g <= 40 ? freedLate : null;
                        if (band != null) {
                            band[0]++;
                            if (into) {
                                band[1]++;
                            }
                        }
                    }
                    if (g == 1 && gapCat[i] >= 0) {
                        gapsAtOne[gapCat[i]]++;
                        if (stepped[i]) {
                            walksAtOne[gapCat[i]]++;
                            if (dir[i] == gapDir[i]) {
                                straightAtOne[gapCat[i]]++;
                            }
                        }
                    }
                    if (stepped[i]) {
                        gapStart[i] = -1;
                    }
                } else if (!stepped[i] && t1[i] == t - 1) {
                    // A gap opens: what stood ahead at the last step's end and stands now (0 nothing within 1 tile,
                    // 1 an NPC that stays, 2 an NPC that left in this tick, -1 anything else).
                    gapStart[i] = t - 1;
                    gapDir[i] = d1[i];
                    firstFreeSeen[i] = false;
                    aheadX[i] = x[i] + D[d1[i]][0];
                    aheadY[i] = y[i] + D[d1[i]][1];
                    int bp = held(prevAt, aheadX[i], aheadY[i], i);
                    int bc = held(curAt, aheadX[i], aheadY[i], i);
                    if (bp >= 0 && bc >= 0) {
                        gapCat[i] = 1;
                    } else if (bp >= 0) {
                        gapCat[i] = 2;
                    } else {
                        boolean near = false;
                        for (int dx = -1; dx <= 1; dx++) {
                            for (int dy = -1; dy <= 1; dy++) {
                                near |= held(curAt, x[i] + dx, y[i] + dy, i) >= 0;
                            }
                        }
                        gapCat[i] = near || bc >= 0 ? -1 : 0;
                    }
                }
            }
        }
        // Jagex's non-aggressive NPCs onto a standing non-aggressive NPC: 9,178 of 3,680,678 (0.25%), 8,460 of them
        // the summoned Thrantax onto Thrantax; upstream's world gives 18.4%.
        assertTrue(ontoOpp > 50_000, "steps beside a standing NPC: " + ontoOpp);
        assertTrue(share(onto, ontoOpp) < 0.003, "onto a standing NPC's tile: " + onto + " of " + ontoOpp);
        // Into a tile a neighbour left that tick: Jagex 26.7% behind a lower index, 0.06% behind a higher one.
        assertTrue(share(follow[1], followOpp[1]) > 0.15, "behind a lower index: " + follow[1] + " of " + followOpp[1]);
        assertTrue(share(follow[0], followOpp[0]) < 0.003, "behind a higher index: " + follow[0] + " of " + followOpp[0]);
        // An NPC ahead, after two steps straight: Jagex orthogonal 0.798 pause, never straight on or 45 degrees;
        // diagonal 0.128 pause, never straight on, 0.781 at 45 degrees.
        long orth = blocked[0][0] + blocked[0][1] + blocked[0][2];
        assertTrue(orth > 5_000, "orthogonal walkers blocked: " + orth);
        assertTrue(share(blocked[0][0], orth) > 0.7, "orthogonal, blocked: a pause in " + blocked[0][0] + " of " + orth);
        assertTrue(blocked[0][1] + blocked[0][2] == 0, "orthogonal, blocked: onto it or past its side " + (blocked[0][1] + blocked[0][2]));
        // At 90 degrees: Jagex 0.145 of 362,214, the walk's own next diagonal stepped around the NPC ahead (its rate with
        // the tile free, 45 plus 90 degrees, is 0.150); a walk with nothing left across waits.
        assertTrue(share(turned[1], turned[0]) > 0.06 && share(turned[1], turned[0]) < 0.2, "orthogonal, blocked: a turn in " + turned[1] + " of " + turned[0]);
        long diag = blocked[1][0] + blocked[1][1] + blocked[1][2];
        assertTrue(diag > 1_000, "diagonal walkers blocked: " + diag);
        assertTrue(blocked[1][1] == 0, "diagonal, blocked: onto it " + blocked[1][1]);
        assertTrue(share(blocked[1][2], diag) > 0.5, "diagonal, blocked: along an axis " + blocked[1][2] + " of " + diag);
        // A diagonal walker with an NPC beside its next diagonal: Jagex steps it in 0.0% of 372,743 (0.41 to 0.49 with none).
        assertTrue(cornered[0] > 300, "diagonal walkers with an NPC beside: " + cornered[0]);
        assertTrue(cornered[1] == 0, "past an NPC beside: " + cornered[1] + " of " + cornered[0]);
        // A blocked orthogonal walker's first tick with the tile ahead free: Jagex steps into it in 0.514 of 158,928,
        // flat from idle tick 2 to 40; upstream drops the walk, so only a new one (about 0.02) would.
        assertTrue(freed[0] > 2_000, "blocked walkers freed: " + freed[0]);
        double resume = share(freed[1], freed[0]);
        assertTrue(resume > 0.25 && resume < 0.75, "into the freed tile: " + freed[1] + " of " + freed[0]);
        // Jagex 0.508 of 55,511 after 2 to 5 ticks, 0.528 of 31,987 after 11 to 40: a long wait does not wear the hold.
        assertTrue(freedEarly[0] > 1_000 && freedLate[0] > 500, "freed early " + freedEarly[0] + ", late " + freedLate[0]);
        double early = share(freedEarly[1], freedEarly[0]);
        double late = share(freedLate[1], freedLate[0]);
        assertTrue(late - early > -0.04, "into the freed tile after 2 to 5 ticks " + early + ", after 11 to 40 " + late);
        // The blocker leaves in the gap's first tick: Jagex walks at g = 1 in 0.492 of 101,585 gaps, 73.8% straight on,
        // against 0.112 and 6.4% with no NPC within 1 tile.
        assertTrue(gapsAtOne[2] > 2_000, "gaps whose blocker leaves: " + gapsAtOne[2]);
        double leaves = share(walksAtOne[2], gapsAtOne[2]);
        double none = share(walksAtOne[0], gapsAtOne[0]);
        assertTrue(leaves > 0.3 && leaves < 0.7, "a walk at g = 1 when the blocker leaves: " + leaves);
        assertTrue(none > 0.08 && none < 0.14, "a walk at g = 1 with no NPC within 1: " + none);
        assertTrue(share(straightAtOne[2], walksAtOne[2]) > 0.5, "straight on: " + straightAtOne[2] + " of " + walksAtOne[2]);
        assertTrue(share(straightAtOne[0], walksAtOne[0]) < 0.15, "straight on, no NPC near: " + straightAtOne[0] + " of " + walksAtOne[0]);
    }
}
