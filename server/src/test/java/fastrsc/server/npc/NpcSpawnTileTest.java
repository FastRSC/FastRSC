package fastrsc.server.npc;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertTrue;

import fastrsc.server.TestWorld;
import fastrsc.server.model.GameWorld;
import fastrsc.server.model.Npc;
import fastrsc.world.spawn.NpcLoc;
import fastrsc.world.spawn.SpawnTiles;
import fastrsc.world.spawn.StillSpawns;
import fastrsc.world.spawn.Wander2001;
import org.junit.jupiter.api.Test;

/**
 * Spawn tiles. Upstream starts each NPC, and respawns it, on its spawn's start (WorldPopulator.java:342-347,
 * Npc.java:840-860), at 642 spawns a tile 1 to 20 from the tile Jagex's spawned on, inside the roaming square, in no one
 * direction. Jagex's tile is where its NPCs were added in view after a death or in mid view (the recordings' respawns),
 * the tile its NPC never stepped from, the one centre its idle stays all fit, the 2001 spawn of the type paired with it,
 * or rsc-config's tile where the recordings agree; the spawn starts and respawns there, its box moved with it,
 * a deliberate deviation (design §2, U248).
 * The world is a seeded Uranium world with no players. Runs only with {@code -Dfastrsc.dataRoot}.
 */
class NpcSpawnTileTest {

    private static final int ROWS = 642;
    private static final int SKELETON = 46;
    private static final int BARBARIAN = 76;
    private static final int THUG = 251;
    private static final int GNOME_LOCAL = 592;
    private static final int OMART = 484;

    private static Npc at(GameWorld world, int id, int x, int y) {
        for (int i = 0; i < world.npcCount; i++) {
            Npc n = world.npcs[i];
            if (n != null && n.id == id && n.loc.startX() == x && n.loc.startY() == y) {
                return n;
            }
        }
        throw new AssertionError("no NPC " + id + " starts at " + x + "," + y);
    }

    /**
     * Every row's spawn starts on Jagex's tile, its box Jagex's square where U241 or U247 gives one, its type's fitted
     * square where U250 does, its tile alone where U245 holds it still, else upstream's shifted by the move. A barbarian
     * from 235,501 starts on 233,502, the 2001 tile its 428 respawns were seen on, and roams its radius of 13 around it;
     * a skeleton from 218,395 on 220,396 (250
     * respawns, radius 8); a thug, a type 2001 lacked, from 170,401 on 172,399 (2,441 respawns), its type's fitted 4
     * around it (U250); a gnome local from 702,488 on 703,491, the one centre its 41 stays fit, its fitted 3 around it;
     * Omart, who never steps, from 624,616 on 622,613.
     */
    @Test
    void aSpawnStartsOnJagexsTile() throws Exception {
        GameWorld world = TestWorld.of("uranium.conf");
        world.populate();
        assertEquals(new NpcLoc(BARBARIAN, 233, 502, 220, 246, 489, 515), at(world, BARBARIAN, 233, 502).loc);
        assertEquals(new NpcLoc(SKELETON, 220, 396, 212, 228, 388, 404), at(world, SKELETON, 220, 396).loc);
        Npc thug = at(world, THUG, 172, 399);
        assertEquals(new NpcLoc(THUG, 172, 399, 168, 176, 395, 403), thug.loc);
        assertTrue(thug.wander2001);
        assertEquals(new NpcLoc(GNOME_LOCAL, 703, 491, 700, 706, 488, 494), at(world, GNOME_LOCAL, 703, 491).loc);
        assertEquals(new NpcLoc(OMART, 622, 613, 622, 622, 613, 613), at(world, OMART, 622, 613).loc);
        int covered = 0;
        for (int i = 0; i < world.image.spawns().npcs().size(); i++) {
            Npc n = world.npcs[i];
            NpcLoc spawn = world.image.spawns().npcs().get(i);
            if (!SpawnTiles.moved(spawn)) {
                continue;
            }
            covered++;
            NpcLoc moved = SpawnTiles.move(spawn);
            assertTrue(moved.startX() != spawn.startX() || moved.startY() != spawn.startY(), "a row that does not move " + spawn);
            assertEquals(moved.startX(), n.x);
            assertEquals(moved.startY(), n.y);
            if (StillSpawns.still(spawn)) {
                assertEquals(StillSpawns.pin(moved), n.loc);
            } else {
                assertEquals(Wander2001.box(moved), n.loc);
            }
            int dx = moved.startX() - spawn.startX();
            int dy = moved.startY() - spawn.startY();
            if (Wander2001.box(moved) == moved && !StillSpawns.still(spawn) && moved.maxX() - moved.minX() == spawn.maxX() - spawn.minX()) {
                assertEquals(new NpcLoc(spawn.id(), moved.startX(), moved.startY(), spawn.minX() + dx, spawn.maxX() + dx,
                        spawn.minY() + dy, spawn.maxY() + dy), n.loc);
            }
        }
        assertEquals(ROWS, covered, "spawns of the table in the world");
    }

    /** A moved spawn's NPC, killed away from it, respawns on Jagex's tile, not upstream's start. */
    @Test
    void aMovedSpawnRespawnsOnJagexsTile() throws Exception {
        GameWorld world = TestWorld.of("uranium.conf");
        world.populate();
        Npc skeleton = at(world, SKELETON, 220, 396);
        skeleton.x = 224;
        skeleton.y = 400;
        world.regions.moved(skeleton);
        world.removeNpc(skeleton);
        assertTrue(skeleton.respawning);
        for (int t = 0; t < 2000 && skeleton.respawning; t++) {
            world.advanceTick();
            world.events.runNonPlayer();
        }
        assertFalse(skeleton.respawning);
        assertEquals(220, skeleton.x);
        assertEquals(396, skeleton.y);
    }
}
