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
import fastrsc.world.spawn.SpawnTiles;
import fastrsc.world.spawn.StillSpawns;
import org.junit.jupiter.api.Test;

/**
 * Spawns whose NPC never steps. Upstream gives every spawn a box to roam (WorldPopulator.java:342-347); Jagex's NPCs of 35
 * of them never stepped in the recordings, idle and in view, 2 to 13 tiles from the player, 21 of them held by the floor
 * their type may not stand on (U246). The other 14 (Yohnus 0 steps in 409,951 ticks, the head wizard 0 in 108,473) stand
 * on their start, Jagex's tile where U248 moves it, their box that tile alone,
 * a deliberate deviation (design §2, U245).
 * The world's NPC phase runs on a seeded Uranium world with no players. Runs only with {@code -Dfastrsc.dataRoot}.
 */
class NpcStillTest {

    private static final int TICKS = 1500;
    private static final int ROWS = 14;
    private static final int YOHNUS = 622;
    private static final int HEAD_WIZARD = 513;
    private static final int OMART = 484;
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

    private static boolean still(Npc n) {
        return n.loc.minX() == n.loc.maxX() && n.loc.minY() == n.loc.maxY();
    }

    /**
     * Yohnus (upstream's box 394..404 by 841..851 from 399,846) stands on 399,845, where Jagex's stood; the head wizard
     * (upstream's 2 by 4) on his start; Omart (upstream's 11 by 11 from 624,616) on 622,613. Every row of the table is a
     * spawn of the world.
     */
    @Test
    void aSpawnJagexsNpcNeverSteppedFromStandsOnJagexsTile() throws Exception {
        GameWorld world = TestWorld.of("uranium.conf");
        world.populate();
        assertEquals(new NpcLoc(YOHNUS, 399, 845, 399, 399, 845, 845), at(world, YOHNUS, 399, 845).loc);
        assertEquals(new NpcLoc(HEAD_WIZARD, 597, 756, 597, 597, 756, 756), at(world, HEAD_WIZARD, 597, 756).loc);
        Npc omart = at(world, OMART, 622, 613);
        assertEquals(new NpcLoc(OMART, 622, 613, 622, 622, 613, 613), omart.loc);
        assertFalse(omart.wander2001);
        int covered = 0;
        for (int i = 0; i < world.image.spawns().npcs().size(); i++) {
            Npc n = world.npcs[i];
            NpcLoc spawn = world.image.spawns().npcs().get(i);
            if (StillSpawns.still(spawn)) {
                covered++;
                assertEquals(StillSpawns.pin(SpawnTiles.move(spawn)), n.loc);
                assertTrue(still(n));
                assertEquals(n.loc.startX(), n.x);
                assertEquals(n.loc.startY(), n.y);
            }
        }
        assertEquals(ROWS, covered, "spawns of the table in the world");
    }

    /**
     * No NPC of those spawns ever leaves its tile, where with upstream's boxes they stepped on 13 to 36% of their ticks.
     * The gnome locals of the ground floor, in no row, still roam.
     */
    @Test
    void theStillSpawnsNeverStepAndTheRestStillRoam() throws Exception {
        GameWorld world = TestWorld.of("uranium.conf");
        world.populate();
        NpcAi ai = ai(world);
        int gnomeSteps = 0;
        int[] x = new int[world.npcCount];
        int[] y = new int[world.npcCount];
        for (int i = 0; i < world.npcCount; i++) {
            x[i] = world.npcs[i].x;
            y[i] = world.npcs[i].y;
        }
        for (int t = 1; t <= TICKS; t++) {
            world.advanceTick();
            ai.process();
            for (int i = 0; i < world.npcCount; i++) {
                Npc n = world.npcs[i];
                boolean listed = i < world.image.spawns().npcs().size() && StillSpawns.still(world.image.spawns().npcs().get(i));
                if (still(n) && listed) {
                    assertTrue(n.x == n.loc.startX() && n.y == n.loc.startY(), "NPC " + n.id + " from " + n.loc.startX() + ","
                            + n.loc.startY() + " at " + n.x + "," + n.y + ", tick " + t);
                } else if (n.id == GNOME_LOCAL && (n.x != x[i] || n.y != y[i])) {
                    gnomeSteps++;
                }
                x[i] = n.x;
                y[i] = n.y;
            }
        }
        assertTrue(gnomeSteps > 1000, "the ground floor's gnome locals' steps: " + gnomeSteps);
    }
}
