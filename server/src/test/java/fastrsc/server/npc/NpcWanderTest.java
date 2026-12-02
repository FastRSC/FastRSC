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
import java.util.HashMap;
import java.util.List;
import java.util.Map;
import org.junit.jupiter.api.Test;

/**
 * When an idle NPC starts a walk. Upstream rolls a coin each time its own five-tick timer comes due (NpcBehavior.java:158-163),
 * so an NPC's walks start a multiple of five ticks apart whenever a walk is shorter than five. Jagex's NPCs start a walk on any
 * idle tick at one chance per tick, the same on every tick an NPC stands on a tile, with no five-tick structure, as the
 * recordings show, a deliberate deviation (design §2, U193).
 * Upstream rolls only once the path is done (NpcBehavior.java:158); Jagex's NPCs roll on through an idle walk, a walk the
 * roll starts replacing the one under way, so they change course in mid-walk at the idle chance, as the recordings show,
 * a deliberate deviation (design §2, U193).
 * The world's NPC phase runs on a seeded Uranium world with no players, so every NPC roams. Runs only with
 * {@code -Dfastrsc.dataRoot}.
 */
class NpcWanderTest {

    private static final int TICKS = 1000;
    private static final int COW = 6;

    private static NpcAi ai(GameWorld world) {
        Settings settings = Settings.read(ConfSettings.empty(), world.config.game().gameTick(), true);
        PlayerTick tick = new PlayerTick(world, settings, new WorldEntry(world, new ViewUpdater(world)), i -> null, p -> true, p -> {});
        NpcAi ai = new NpcAi(world);
        ai.wire(tick.actions().movement, tick.combat(), tick.actions()::resetAll, new Crowns(world, tick.packets().items()));
        return ai;
    }

    /** Idle tick g of a gap is a trial: a step on it ends the gap; a gap still open at the end is censored at its last. */
    private static final class Gaps {
        final long[] ended = new long[41];
        final long[] censored = new long[41];

        void end(int g) {
            ended[Math.min(g, 40)]++;
        }

        void censor(int g) {
            censored[Math.min(g, 40)]++;
        }

        long atRisk(int g) {
            long r = 0;
            for (int k = g; k <= 40; k++) {
                r += ended[k] + censored[k];
            }
            return r;
        }

        double hazard(int lo, int hi) {
            long ev = 0;
            long trials = 0;
            for (int g = lo; g <= hi; g++) {
                ev += ended[g];
                trials += atRisk(g);
            }
            return ev / (double) trials;
        }
    }

    @Test
    void walksStartOnAnyIdleTickAtOneChanceAboutOneInEight() throws Exception {
        GameWorld world = TestWorld.of("uranium.conf");
        world.populate();
        NpcAi ai = ai(world);
        int n = world.npcCount;
        int[] x = new int[n];
        int[] y = new int[n];
        int[] lastStep = new int[n];
        int[] runStart = new int[n];
        int[] gapStart = new int[n];
        java.util.Arrays.fill(lastStep, -1);
        java.util.Arrays.fill(runStart, -1);
        java.util.Arrays.fill(gapStart, -1);
        long[] mod5 = new long[5];
        Gaps all = new Gaps();
        Gaps cows = new Gaps();
        // By the gap's tile and the half of the run it started in: walks and trials at idle ticks 2..10 and 11..40.
        Map<Long, long[]> tiles = new HashMap<>();
        for (int i = 0; i < n; i++) {
            if (world.npcs[i] != null) {
                x[i] = world.npcs[i].x;
                y[i] = world.npcs[i].y;
            }
        }
        for (int t = 1; t <= TICKS; t++) {
            world.advanceTick();
            ai.process();
            for (int i = 0; i < n; i++) {
                Npc npc = world.npcs[i];
                if (npc == null) {
                    continue;
                }
                if (npc.x != x[i] || npc.y != y[i]) {
                    if (gapStart[i] >= 0) {
                        int g = t - gapStart[i] - 1;
                        all.end(g);
                        if (npc.id == COW) {
                            cows.end(g);
                        }
                        tile(tiles, npc.id, x[i], y[i], gapStart[i] * 2 < TICKS ? 0 : 1, g, true);
                        gapStart[i] = -1;
                    }
                    if (lastStep[i] != t - 1) {
                        if (runStart[i] >= 0) {
                            mod5[(t - runStart[i]) % 5]++;
                        }
                        runStart[i] = t;
                    }
                    lastStep[i] = t;
                    x[i] = npc.x;
                    y[i] = npc.y;
                } else if (gapStart[i] < 0 && lastStep[i] == t - 1) {
                    gapStart[i] = t - 1;
                }
            }
        }
        for (int i = 0; i < n; i++) {
            Npc npc = world.npcs[i];
            if (npc != null && gapStart[i] >= 0 && TICKS - gapStart[i] - 1 >= 1) {
                int c = TICKS - gapStart[i] - 1;
                all.censor(c);
                if (npc.id == COW) {
                    cows.censor(c);
                }
                tile(tiles, npc.id, x[i], y[i], gapStart[i] * 2 < TICKS ? 0 : 1, c, false);
            }
        }
        long starts = java.util.Arrays.stream(mod5).sum();
        assertTrue(starts > 50_000, "walk starts: " + starts);
        for (int r = 0; r < 5; r++) {
            double share = mod5[r] / (double) starts;
            assertTrue(share > 0.15 && share < 0.25, "start-to-start intervals " + r + " mod 5: " + share + " of " + starts);
        }
        for (int g = 1; g <= 10; g++) {
            double hazard = all.hazard(g, g);
            assertTrue(hazard > 0.09 && hazard < 0.14, "the chance of a walk on idle tick " + g + ": " + hazard);
        }
        // Jagex's gaps with no other NPC beside them: 0.110 at g = 2, 0.106 at 10, all types pooled.
        double pooled = all.hazard(2, 10);
        assertTrue(pooled > 0.095 && pooled < 0.120, "the chance of a walk on idle ticks 2 to 10: " + pooled);
        // Jagex's cows over g = 2..40: 0.118 (0.118 to 0.119), 237,000 walks.
        double cow = cows.hazard(2, 40);
        assertTrue(cow > 0.105 && cow < 0.130, "a cow's chance of a walk on idle ticks 2 to 40: " + cow);
        // Memoryless where the NPC stands: each tile's chance over idle ticks 2..40 from one half of the run, the other
        // half's walks against it at 2..10 and at 11..40. (Testing the gaps a chance came from is biased: a gap has trials
        // at 11..40 only when it had no walk at 2..10.)
        double obsA = 0;
        double expA = 0;
        double obsB = 0;
        double expB = 0;
        for (long[] v : tiles.values()) {
            for (int half = 0; half < 2; half++) {
                int est = (1 - half) * 4;
                int test = half * 4;
                long trials = v[est + 1] + v[est + 3];
                if (trials < 20) {
                    continue;
                }
                double chance = (v[est] + v[est + 2]) / (double) trials;
                obsA += v[test];
                expA += chance * v[test + 1];
                obsB += v[test + 2];
                expB += chance * v[test + 3];
            }
        }
        assertTrue(expB > 10_000, "expected walks at idle ticks 11 to 40: " + expB);
        double fall = (obsB / expB) / (obsA / expA);
        assertTrue(fall > 0.90 && fall < 1.10, "at one tile, the chance at idle ticks 11 to 40 over 2 to 10: " + fall);
    }

    /** {@code Formulae.getDirection}'s order: north, then clockwise; odd indices are diagonal. */
    private static final int[][] DIRS = {{0, -1}, {1, -1}, {1, 0}, {1, 1}, {0, 1}, {-1, 1}, {-1, 0}, {-1, -1}};

    private static int dir(int dx, int dy) {
        for (int d = 0; d < 8; d++) {
            if (DIRS[d][0] == dx && DIRS[d][1] == dy) {
                return d;
            }
        }
        return -1;
    }

    /** Directions 45 degrees apart. */
    private static boolean beside(int a, int b) {
        int r = Math.floorMod(a - b, 8);
        return r == 1 || r == 7;
    }

    /**
     * An NPC's idle runs, rest to rest, with no other NPC within a tile of any tile it stood on, against one planner walk
     * (diagonal steps, then straight ones along one of the diagonal's axes): the chance a step in the walk's diagonal part
     * breaks it, a course change, and the share of runs of 2 to 39 steps that are neither one walk nor one walk turned once
     * around a wall. Jagex's (10,034 recordings): 0.104 (0.102 to 0.106) of 1.64 M steps, and 0.416 of 2.40 M runs;
     * upstream's single roll at a finished path gives 0.009 and 0.24.
     */
    @Test
    void aWalkUnderWayChangesCourseAtTheIdleChance() throws Exception {
        GameWorld world = TestWorld.of("uranium.conf");
        world.populate();
        NpcAi ai = ai(world);
        int n = world.npcCount;
        int[] x = new int[n];
        int[] y = new int[n];
        int[] lastStep = new int[n];
        java.util.Arrays.fill(lastStep, -1);
        StringBuilder[] run = new StringBuilder[n];
        boolean[] crowd = new boolean[n];
        for (int i = 0; i < n; i++) {
            run[i] = new StringBuilder();
            if (world.npcs[i] != null) {
                x[i] = world.npcs[i].x;
                y[i] = world.npcs[i].y;
            }
        }
        long[] diagonal = new long[2];
        long[] shapes = new long[2];
        Map<Long, Integer> before = positions(world);
        for (int t = 1; t <= TICKS; t++) {
            world.advanceTick();
            ai.process();
            Map<Long, Integer> now = positions(world);
            for (int i = 0; i < n; i++) {
                Npc npc = world.npcs[i];
                if (npc == null) {
                    continue;
                }
                int d = dir(npc.x - x[i], npc.y - y[i]);
                if (d >= 0) {
                    if (lastStep[i] != t - 1) {
                        run[i].setLength(0);
                        crowd[i] = crowdedBut(before, now, x[i], y[i], i);
                    }
                    run[i].append((char) ('0' + d));
                    crowd[i] |= crowdedBut(before, now, npc.x, npc.y, i);
                    lastStep[i] = t;
                } else if (lastStep[i] == t - 1 && !crowd[i] && run[i].length() < 40 && t > 2) {
                    String s = run[i].toString();
                    int broke = firstBreak(s);
                    for (int k = 2; k <= Math.min(broke < 0 ? s.length() : broke, 12); k++) {
                        if ((s.charAt(k - 2) - '0' & 1) == 1) {
                            diagonal[0]++;
                            if (k == broke) {
                                diagonal[1]++;
                            }
                        }
                    }
                    if (s.length() >= 2) {
                        shapes[0]++;
                        if (!oneWalkOrOneTurn(s)) {
                            shapes[1]++;
                        }
                    }
                }
                if (npc.x != x[i] || npc.y != y[i]) {
                    x[i] = npc.x;
                    y[i] = npc.y;
                }
            }
            before = now;
        }
        assertTrue(diagonal[0] > 20_000, "steps in a walk's diagonal part: " + diagonal[0]);
        double change = diagonal[1] / (double) diagonal[0];
        assertTrue(change > 0.07 && change < 0.14, "a course change at a step in the diagonal part: " + change + " of " + diagonal[0]);
        assertTrue(shapes[0] > 20_000, "runs: " + shapes[0]);
        double turned = shapes[1] / (double) shapes[0];
        assertTrue(turned > 0.33 && turned < 0.50, "runs neither one walk nor one walk turned once: " + turned + " of " + shapes[0]);
    }

    /** The NPCs on each tile, by their index. */
    private static Map<Long, Integer> positions(GameWorld world) {
        Map<Long, Integer> at = new HashMap<>();
        for (int i = 0; i < world.npcCount; i++) {
            Npc npc = world.npcs[i];
            if (npc != null) {
                at.merge(((long) npc.x << 20) | npc.y, i, (a, b) -> -1);
            }
        }
        return at;
    }

    /** Another NPC than {@code self} within a tile of (x, y), at the end of the last tick or of this one. */
    private static boolean crowdedBut(Map<Long, Integer> before, Map<Long, Integer> now, int x, int y, int self) {
        for (Map<Long, Integer> at : List.of(before, now)) {
            for (int dx = -1; dx <= 1; dx++) {
                for (int dy = -1; dy <= 1; dy++) {
                    Integer o = at.get(((long) (x + dx) << 20) | (y + dy));
                    if (o != null && o != self) {
                        return true;
                    }
                }
            }
        }
        return false;
    }

    /** The step (1-based) at which the run stops being one planner walk, or -1. */
    private static int firstBreak(String s) {
        char a = s.charAt(0);
        char second = 0;
        for (int k = 1; k < s.length(); k++) {
            char c = s.charAt(k);
            if (second == 0) {
                if (c == a) {
                    continue;
                }
                if ((a - '0' & 1) == 1 && beside(a, c)) {
                    second = c;
                    continue;
                }
                return k + 1;
            }
            if (c != second) {
                return k + 1;
            }
        }
        return -1;
    }

    /** One walk (straight, diagonal, or diagonal then straight along one of its axes), or one turned once by 45 degrees. */
    private static boolean oneWalkOrOneTurn(String s) {
        java.util.List<int[]> segs = new java.util.ArrayList<>();
        for (int k = 0; k < s.length(); k++) {
            int c = s.charAt(k) - '0';
            if (segs.isEmpty() || segs.getLast()[0] != c) {
                segs.add(new int[] {c, 1});
            } else {
                segs.getLast()[1]++;
            }
        }
        if (segs.size() == 1) {
            return true;
        }
        if (segs.size() == 2) {
            return beside(segs.get(0)[0], segs.get(1)[0]);
        }
        return segs.size() == 3 && segs.get(0)[0] == segs.get(2)[0] && beside(segs.get(0)[0], segs.get(1)[0]);
    }

    private static void tile(Map<Long, long[]> tiles, int id, int x, int y, int half, int g, boolean ended) {
        long[] v = tiles.computeIfAbsent(((long) id << 40) | ((long) x << 20) | y, k -> new long[8]);
        int o = half * 4;
        if (ended && g >= 2 && g <= 10) {
            v[o]++;
        } else if (ended && g >= 11 && g <= 40) {
            v[o + 2]++;
        }
        v[o + 1] += Math.max(0, Math.min(g, 10) - 1);
        v[o + 3] += Math.max(0, Math.min(g, 40) - 10);
    }
}
