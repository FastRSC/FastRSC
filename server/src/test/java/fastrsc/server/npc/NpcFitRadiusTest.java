package fastrsc.server.npc;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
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
import java.util.Set;
import org.junit.jupiter.api.Test;

/**
 * The fitted square at spawns of the types 2001 lacked. Upstream gives each spawn a box of its own
 * (WorldPopulator.java:342-347); a spawn of a type 2001 lacked whose NPCs keep a hard-edged range in the recordings, no
 * long stay spanning past it, roams its start plus or minus the radius that range fits, drawn over the whole square, as
 * the recordings show, a deliberate deviation (design §2, U250); a type whose range has no hard edge keeps upstream's
 * box, as does one whose step share and runs both move away from Jagex's with the square. The world's NPC phase runs
 * on a seeded Uranium world with no players. Runs only with {@code -Dfastrsc.dataRoot}.
 */
class NpcFitRadiusTest {

    private static final int TICKS = 1500;
    private static final int BANKER = 268;
    private static final int GNOME_LOCAL = 592;
    private static final int GNOME_LOCAL_2 = 593;
    private static final int SHADOW_SPIDER = 343;
    private static final int GUARD_DOG = 262;
    /** The radius-1 types: the Mining Slave, the Rowdy Slave and the Iban disciple. */
    private static final Set<Integer> RADIUS_ONE = Set.of(671, 718, 658);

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

    /** Whether the NPC roams its type's fitted square (U250), neither 2001 square (U241, U247). */
    private static boolean fitSquare(Npc n) {
        return n.wander2001 && Wander2001.radius(n.loc) < 0 && Wander2001.typeRadius(n.loc) < 0 && Wander2001.fitRadius(n.loc) >= 0;
    }

    /**
     * A banker at 88,691 (upstream's box 85..91 by 690..701) roams 86..90 by 689..693, the banker's 2; a gnome local at
     * 690,1380 (685..695 by 1375..1385) 687..693 by 1377..1383, its 3. A shadow spider at 266,2949 and a guard dog at
     * 572,578, types whose long stays run past the 99.5th percentile span, keep upstream's boxes.
     */
    @Test
    void aSpawnOfAHardEdgedTypeRoamsItsFittedSquare() throws Exception {
        GameWorld world = TestWorld.of("uranium.conf");
        world.populate();
        Npc banker = at(world, BANKER, 88, 691);
        assertTrue(fitSquare(banker));
        assertEquals(new NpcLoc(BANKER, 88, 691, 86, 90, 689, 693), banker.loc);
        Npc gnome = at(world, GNOME_LOCAL, 690, 1380);
        assertTrue(fitSquare(gnome));
        assertEquals(new NpcLoc(GNOME_LOCAL, 690, 1380, 687, 693, 1377, 1383), gnome.loc);
        Npc spider = at(world, SHADOW_SPIDER, 266, 2949);
        assertFalse(spider.wander2001);
        assertEquals(-1, Wander2001.fitRadius(spider.loc));
        assertEquals(new NpcLoc(SHADOW_SPIDER, 266, 2949, 260, 272, 2943, 2955), spider.loc);
        Npc dog = at(world, GUARD_DOG, 572, 578);
        assertFalse(dog.wander2001);
        assertEquals(new NpcLoc(GUARD_DOG, 572, 578, 568, 572, 576, 590), dog.loc);
        int fitted = 0;
        for (int i = 0; i < world.npcCount; i++) {
            if (world.npcs[i] != null && fitSquare(world.npcs[i])) {
                fitted++;
            }
        }
        // 450 spawns of the 34 types, 395 of them a box that changes.
        assertEquals(450, fitted, "spawns on a fitted square");
    }

    /**
     * Every NPC on a fitted square stays within its radius; the gnome locals' idle runs come down to Jagex's (4.09 and
     * 3.09 steps a run over their cells in 10,034 recordings, 7.26 and 5.17 with upstream's boxes, mostly ten tiles a
     * side), and the radius-1 types', the slaves and the Iban disciples, step on as few of their idle ticks as Jagex's
     * (0.10 to 0.15 where upstream's boxes give 0.29 to 0.31).
     */
    @Test
    void theirNpcsStayWithinTheRadiusAndStepAsJagexs() throws Exception {
        GameWorld world = TestWorld.of("uranium.conf");
        world.populate();
        NpcAi ai = ai(world);
        int n = world.npcCount;
        int[] x = new int[n];
        int[] y = new int[n];
        boolean[] stepped = new boolean[n];
        long[] gnomeRuns = new long[2];
        long[] slaveShare = new long[2];
        for (int i = 0; i < n; i++) {
            x[i] = world.npcs[i].x;
            y[i] = world.npcs[i].y;
        }
        for (int t = 1; t <= TICKS; t++) {
            world.advanceTick();
            ai.process();
            for (int i = 0; i < n; i++) {
                Npc npc = world.npcs[i];
                if (!fitSquare(npc)) {
                    continue;
                }
                int r = Wander2001.fitRadius(npc.loc);
                assertTrue(Math.max(Math.abs(npc.x - npc.loc.startX()), Math.abs(npc.y - npc.loc.startY())) <= r,
                        "NPC " + npc.id + " from " + npc.loc.startX() + "," + npc.loc.startY() + " at " + npc.x + "," + npc.y);
                boolean s = npc.x != x[i] || npc.y != y[i];
                if (npc.state == NpcAi.State.ROAM && !npc.inCombat()) {
                    if ((npc.id == GNOME_LOCAL || npc.id == GNOME_LOCAL_2) && s) {
                        gnomeRuns[1]++;
                        if (!stepped[i]) {
                            gnomeRuns[0]++;
                        }
                    }
                    if (RADIUS_ONE.contains(npc.id)) {
                        slaveShare[0]++;
                        if (s) {
                            slaveShare[1]++;
                        }
                    }
                }
                stepped[i] = s;
                x[i] = npc.x;
                y[i] = npc.y;
            }
        }
        double runs = gnomeRuns[1] / (double) gnomeRuns[0];
        assertTrue(gnomeRuns[0] > 500 && runs >= 2.5 && runs <= 4.6,
                "gnome locals: " + gnomeRuns[1] + " steps in " + gnomeRuns[0] + " runs, " + runs);
        double share = slaveShare[1] / (double) slaveShare[0];
        assertTrue(slaveShare[0] > 50_000 && share >= 0.07 && share <= 0.2,
                "radius-1 types: " + slaveShare[1] + " steps in " + slaveShare[0] + " idle ticks, " + share);
    }
}
