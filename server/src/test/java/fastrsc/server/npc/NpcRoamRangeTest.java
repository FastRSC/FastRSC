package fastrsc.server.npc;

import static org.junit.jupiter.api.Assertions.assertEquals;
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
import fastrsc.world.spawn.NpcLoc;
import fastrsc.world.spawn.Wander2001;
import org.junit.jupiter.api.Test;

/**
 * How far an idle NPC roams. Upstream gives each spawn a box of its own (WorldPopulator.java:342-347), most of them five or
 * ten tiles a side, and draws a walk's target within 8 of where the NPC stands (Npc.java:1122-1133). Jagex's NPCs roam their
 * spawn tile plus or minus their type's one radius of the 2001 data, both axes, drawing over the whole square, as the
 * recordings show, a deliberate deviation (design §2, U241).
 * Upstream's spawns on a 2001 spawn tile of their type take that square; the others keep upstream's box and draw. The
 * world's NPC phase runs on a seeded Uranium world with no players, so every NPC roams. Runs only with
 * {@code -Dfastrsc.dataRoot}.
 */
class NpcRoamRangeTest {

    private static final int TICKS = 1500;
    private static final int GUARD = 65;
    private static final int BLACK_KNIGHT = 66;
    private static final int GNOME_LOCAL = 592;

    private static NpcAi ai(GameWorld world) {
        Settings settings = Settings.read(ConfSettings.empty(), world.config.game().gameTick(), true);
        PlayerTick tick = new PlayerTick(world, settings, new WorldEntry(world, new ViewUpdater(world)), i -> null, p -> true, p -> {});
        NpcAi ai = new NpcAi(world);
        ai.wire(tick.actions().movement, tick.combat(), tick.actions()::resetAll, new Crowns(world, tick.packets().items()));
        return ai;
    }

    private static Npc at(GameWorld world, int id, int x, int y) {
        for (int i = 0; i < world.npcCount; i++) {
            Npc n = world.npcs[i];
            if (n != null && n.id == id && n.loc.startX() == x && n.loc.startY() == y) {
                return n;
            }
        }
        throw new AssertionError("no NPC " + id + " starts at " + x + "," + y);
    }

    private static int radius(Npc n) {
        return Wander2001.squareRadius(n.loc);
    }

    /**
     * A Lumbridge guard of 2001 (radius 3; upstream's box 82..92 by 502..512) roams 84..90 by 504..510; a gnome local, a type
     * 2001 did not have, roams no 2001 square, only the one its recordings' range fits (U250).
     */
    @Test
    void aSpawnOnA2001TileRoamsItsTypesSquare() throws Exception {
        GameWorld world = TestWorld.of("uranium.conf");
        world.populate();
        Npc guard = at(world, GUARD, 87, 507);
        assertTrue(guard.wander2001);
        assertEquals(new NpcLoc(GUARD, 87, 507, 84, 90, 504, 510), guard.loc);
        int covered = 0;
        for (int i = 0; i < world.npcCount; i++) {
            Npc n = world.npcs[i];
            if (n == null) {
                continue;
            }
            if (n.id == GNOME_LOCAL) {
                assertEquals(-1, Wander2001.radius(n.loc), "a gnome local at " + n.loc);
                assertEquals(-1, Wander2001.typeRadius(n.loc), "a gnome local at " + n.loc);
            }
            if (n.wander2001) {
                if (Wander2001.radius(n.loc) >= 0) {
                    covered++;
                }
                int r = radius(n);
                assertEquals(new NpcLoc(n.id, n.loc.startX(), n.loc.startY(), Math.max(0, n.loc.startX() - r), n.loc.startX() + r,
                        Math.max(0, n.loc.startY() - r), n.loc.startY() + r), n.loc);
            }
        }
        // Upstream's NpcLocs.json has 444 spawns on a 2001 spawn tile of their type; U248 moves several hundred more onto
        // one, of 929.
        assertTrue(covered > 800 && covered <= 929, "spawns on a 2001 tile: " + covered);
    }

    /**
     * Every NPC on its square stays within its radius of its start, the guards within 3 where upstream's boxes reach 5, and
     * the black knights past upstream's 10. Jagex's (10,034 recordings, idle NPCs with no player within 4): 0 positions
     * past the radius at 2001 spawn tiles, every common type reaching it (guards 3, black knights 20).
     */
    @Test
    void roamersStayWithinTheirTypesRadiusAndReachPastUpstreamsBox() throws Exception {
        GameWorld world = TestWorld.of("uranium.conf");
        world.populate();
        NpcAi ai = ai(world);
        int guards = 0;
        int knights = 0;
        for (int t = 1; t <= TICKS; t++) {
            world.advanceTick();
            ai.process();
            for (int i = 0; i < world.npcCount; i++) {
                Npc n = world.npcs[i];
                if (n == null || !n.wander2001) {
                    continue;
                }
                int d = Math.max(Math.abs(n.x - n.loc.startX()), Math.abs(n.y - n.loc.startY()));
                assertTrue(d <= radius(n), "NPC " + n.id + " from " + n.loc.startX() + "," + n.loc.startY() + " at " + n.x + "," + n.y);
                if (n.id == GUARD) {
                    guards = Math.max(guards, d);
                }
                if (n.id == BLACK_KNIGHT) {
                    knights = Math.max(knights, d);
                }
            }
        }
        assertEquals(3, guards, "the guards' farthest");
        assertTrue(knights > 10, "the black knights' farthest: " + knights);
    }

    /**
     * A walk from rest on a square of radius 10 or more: its first planner walk (diagonal steps, then straight ones along one
     * of the diagonal's axes) runs past 8 tiles more often than to 8. Jagex's (the first legs of idle runs from rest with no
     * NPC beside them): 1.3 to 2.6 times by type, 1.69 pooled; upstream's draw within 8 gives 0.1 to 0.2, its walks past 8
     * only those a roll in mid-walk (U193) carried on in line.
     */
    @Test
    void aWalkFromRestOnALargeSquareRunsPastEight() throws Exception {
        GameWorld world = TestWorld.of("uranium.conf");
        world.populate();
        NpcAi ai = ai(world);
        int n = world.npcCount;
        int[] x = new int[n];
        int[] y = new int[n];
        int[] lastStep = new int[n];
        java.util.Arrays.fill(lastStep, -1);
        StringBuilder[] run = new StringBuilder[n];
        for (int i = 0; i < n; i++) {
            run[i] = new StringBuilder();
            if (world.npcs[i] != null) {
                x[i] = world.npcs[i].x;
                y[i] = world.npcs[i].y;
            }
        }
        long at8 = 0;
        long past8 = 0;
        for (int t = 1; t <= TICKS; t++) {
            world.advanceTick();
            ai.process();
            for (int i = 0; i < n; i++) {
                Npc npc = world.npcs[i];
                if (npc == null) {
                    continue;
                }
                int d = dir(npc.x - x[i], npc.y - y[i]);
                if (d >= 0) {
                    if (lastStep[i] != t - 1) {
                        run[i].setLength(0);
                    }
                    run[i].append((char) ('0' + d));
                    lastStep[i] = t;
                } else if (lastStep[i] == t - 1 && t > 2 && npc.wander2001 && radius(npc) >= 10) {
                    int m = firstLeg(run[i].toString());
                    if (m == 8) {
                        at8++;
                    } else if (m > 8) {
                        past8++;
                    }
                }
                x[i] = npc.x;
                y[i] = npc.y;
            }
        }
        assertTrue(at8 > 120, "first legs of 8: " + at8);
        double ratio = past8 / (double) at8;
        assertTrue(ratio > 0.8 && ratio < 4, "first legs past 8 against those of 8: " + past8 + " / " + at8);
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

    /** The Chebyshev length of the run's first planner walk: diagonal steps, then straight ones along one of its axes. */
    private static int firstLeg(String s) {
        char a = s.charAt(0);
        char second = 0;
        int end = s.length();
        for (int k = 1; k < s.length(); k++) {
            char c = s.charAt(k);
            if (second == 0) {
                if (c == a) {
                    continue;
                }
                int r = Math.floorMod(a - c, 8);
                if ((a - '0' & 1) == 1 && (r == 1 || r == 7)) {
                    second = c;
                    continue;
                }
                end = k;
                break;
            }
            if (c != second) {
                end = k;
                break;
            }
        }
        int dx = 0;
        int dy = 0;
        for (int k = 0; k < end; k++) {
            dx += DIRS[s.charAt(k) - '0'][0];
            dy += DIRS[s.charAt(k) - '0'][1];
        }
        return Math.max(Math.abs(dx), Math.abs(dy));
    }
}
