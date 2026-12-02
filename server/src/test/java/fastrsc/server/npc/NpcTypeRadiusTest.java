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
import java.util.Map;
import org.junit.jupiter.api.Test;

/**
 * The type's square at spawns 2001 lacked. Upstream gives each spawn a box of its own (WorldPopulator.java:342-347) and
 * draws within 8 of where the NPC stands (Npc.java:1122-1133); a spawn of a type 2001 had under upstream's name, on no
 * 2001 spawn tile of its type, roams its start plus or minus its type's 2001 radius, drawn over the whole square, as the
 * recordings show, a deliberate deviation (design §2, U247), but for the types the table says no to. The world's NPC
 * phase runs on a seeded Uranium world with no players. Runs only with {@code -Dfastrsc.dataRoot}.
 */
class NpcTypeRadiusTest {

    private static final int TICKS = 1500;
    private static final int GOBLIN = 4;
    private static final int RAT = 29;
    private static final int WHITE_KNIGHT = 102;
    private static final int SPIDER = 34;
    private static final int MASTER_CRAFTER = 231;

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

    /** Whether the NPC roams its type's square at a spawn 2001 lacked (U247), not a 2001 spawn's (U241) or a fitted one (U250). */
    private static boolean typeSquare(Npc n) {
        return n.wander2001 && Wander2001.radius(n.loc) < 0 && Wander2001.typeRadius(n.loc) >= 0;
    }

    /**
     * A goblin at 731,564, on no 2001 spawn tile (upstream's box 726..736 by 559..569), roams its start plus or minus the
     * goblin's 15; a spider at 679,566, a type whose step share and runs both move away from Jagex's with the square,
     * keeps upstream's box, 665..691 by 564..570. The Master Crafter, of such a type too, starts on Jagex's 347,601, not
     * upstream's 348,606, and roams his radius of 3 around it, the one centre Jagex's NPC's stays fit (U248).
     */
    @Test
    void aSpawnOfA2001TypeOffItsTilesRoamsItsTypesSquare() throws Exception {
        GameWorld world = TestWorld.of("uranium.conf");
        world.populate();
        Npc goblin = at(world, GOBLIN, 731, 564);
        assertTrue(typeSquare(goblin));
        assertEquals(new NpcLoc(GOBLIN, 731, 564, 716, 746, 549, 579), goblin.loc);
        Npc spider = at(world, SPIDER, 679, 566);
        assertFalse(spider.wander2001);
        assertEquals(new NpcLoc(SPIDER, 679, 566, 665, 691, 564, 570), spider.loc);
        assertEquals(-1, Wander2001.typeRadius(spider.loc));
        Npc crafter = at(world, MASTER_CRAFTER, 347, 601);
        assertFalse(crafter.wander2001);
        assertEquals(new NpcLoc(MASTER_CRAFTER, 347, 601, 344, 350, 598, 604), crafter.loc);
    }

    /**
     * At those spawns, and at the 2001 spawns' squares U248 moves many of them onto, the NPCs stay within their type's
     * radius, and an idle run lasts as Jagex's do: goblins 7.35 steps a run, rats 7.11, white knights 9.46 (their cells,
     * 10,034 recordings), where upstream's boxes give 4.37, 4.15 and 5.53 in fastrsc's world.
     */
    @Test
    void theirNpcsStayWithinTheRadiusAndRunAsLongAsJagexs() throws Exception {
        GameWorld world = TestWorld.of("uranium.conf");
        world.populate();
        NpcAi ai = ai(world);
        int n = world.npcCount;
        int[] x = new int[n];
        int[] y = new int[n];
        boolean[] stepped = new boolean[n];
        Map<Integer, long[]> runs = Map.of(GOBLIN, new long[2], RAT, new long[2], WHITE_KNIGHT, new long[2]);
        for (int i = 0; i < n; i++) {
            x[i] = world.npcs[i].x;
            y[i] = world.npcs[i].y;
        }
        int covered = 0;
        for (int i = 0; i < n; i++) {
            if (typeSquare(world.npcs[i])) {
                covered++;
            }
        }
        // U248 moves several hundred of them onto a 2001 tile of their type, where U241's square is theirs.
        assertTrue(covered > 800, "spawns on their type's square: " + covered);
        for (int t = 1; t <= TICKS; t++) {
            world.advanceTick();
            ai.process();
            for (int i = 0; i < n; i++) {
                Npc npc = world.npcs[i];
                if (!npc.wander2001) {
                    continue;
                }
                int r = Wander2001.squareRadius(npc.loc);
                assertTrue(Math.max(Math.abs(npc.x - npc.loc.startX()), Math.abs(npc.y - npc.loc.startY())) <= r,
                        "NPC " + npc.id + " from " + npc.loc.startX() + "," + npc.loc.startY() + " at " + npc.x + "," + npc.y);
                boolean s = npc.x != x[i] || npc.y != y[i];
                long[] run = runs.get(npc.id);
                if (run != null && npc.state == NpcAi.State.ROAM && !npc.inCombat()) {
                    if (s) {
                        run[1]++;
                        if (!stepped[i]) {
                            run[0]++;
                        }
                    }
                }
                stepped[i] = s;
                x[i] = npc.x;
                y[i] = npc.y;
            }
        }
        assertBand(runs.get(GOBLIN), 5.5, 10.0, "goblins");
        assertBand(runs.get(RAT), 5.0, 9.5, "rats");
        assertBand(runs.get(WHITE_KNIGHT), 7.0, 14.0, "white knights");
    }

    private static void assertBand(long[] run, double lo, double hi, String what) {
        double mean = run[1] / (double) run[0];
        assertTrue(run[0] > 100 && mean >= lo && mean <= hi, what + ": " + run[1] + " steps in " + run[0] + " runs, " + mean);
    }
}
