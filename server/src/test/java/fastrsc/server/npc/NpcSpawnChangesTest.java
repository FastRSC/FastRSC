package fastrsc.server.npc;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertNotNull;
import static org.junit.jupiter.api.Assertions.assertTrue;

import fastrsc.server.TestWorld;
import fastrsc.server.model.GameWorld;
import fastrsc.server.model.Npc;
import fastrsc.world.spawn.NpcLoc;
import fastrsc.world.spawn.SpawnChanges;
import fastrsc.world.spawn.SpawnTiles;
import java.util.List;
import org.junit.jupiter.api.Test;

/**
 * Jagex's spawn set. Upstream registers NpcLocs.json's spawns in order, each at the lowest free index (World.java:672-682,
 * EntityList.add); Jagex's had spawns upstream lacks (a seventh thug at 175,400, 2,253 re-adds after a death, seven at
 * once where upstream has six), lacked one (no giant spider in 50 recordings at 272,299) and had Ardougne's farmers
 * where upstream has the free one. The added spawns come after every one of upstream's, the giant spider's slot stays a
 * dead NPC that never respawns, and the farmers keep their indices as Jagex's type,
 * a deliberate deviation (design §2, U249).
 * The world is a seeded Uranium world with no players. Runs only with {@code -Dfastrsc.dataRoot}.
 */
class NpcSpawnChangesTest {

    private static final int THUG = 251;
    private static final int GIANT_SPIDER = 23;
    private static final int FARMER = 63;
    private static final int FARMER_ARDOUGNE = 319;

    private static int indexOf(GameWorld world, int id, int x, int y) {
        List<NpcLoc> spawns = world.image.spawns().npcs();
        for (int i = 0; i < spawns.size(); i++) {
            NpcLoc s = spawns.get(i);
            if (s.id() == id && s.startX() == x && s.startY() == y) {
                return i;
            }
        }
        throw new AssertionError("no spawn " + id + " at " + x + "," + y);
    }

    /**
     * Every one of upstream's spawns keeps its index, its type the spawn's but where a row retypes it; the added ones
     * follow them in the table's order.
     */
    @Test
    void everyUpstreamSpawnKeepsItsIndex() throws Exception {
        GameWorld world = TestWorld.of("uranium.conf");
        world.populate();
        List<NpcLoc> spawns = world.image.spawns().npcs();
        for (int i = 0; i < spawns.size(); i++) {
            Npc n = world.npcs[i];
            assertNotNull(n, "index " + i);
            assertEquals(i, n.index);
            NpcLoc typed = SpawnChanges.retype(spawns.get(i));
            assertEquals(typed.id(), n.id, "index " + i);
            assertEquals(SpawnTiles.move(typed).startX(), n.loc.startX(), "index " + i);
            assertEquals(SpawnTiles.move(typed).startY(), n.loc.startY(), "index " + i);
        }
        List<NpcLoc> added = SpawnChanges.added();
        assertEquals(8, added.size());
        assertEquals(spawns.size() + added.size(), world.npcCount);
        for (int k = 0; k < added.size(); k++) {
            Npc n = world.npcs[spawns.size() + k];
            assertEquals(added.get(k).id(), n.id);
            assertEquals(added.get(k).startX(), n.x);
            assertEquals(added.get(k).startY(), n.y);
            assertFalse(n.removed);
        }
        Npc thug = world.npcs[spawns.size()];
        assertEquals(new NpcLoc(THUG, 175, 400, 171, 179, 396, 404), thug.loc);
        int i = indexOf(world, FARMER, 492, 487);
        assertEquals(FARMER_ARDOUGNE, world.npcs[i].id);
        assertEquals(487, world.npcs[i].x);
        assertEquals(491, world.npcs[i].y);
    }

    /**
     * The giant spider's slot holds a dead NPC out of every region that never comes back, and an NPC a plugin spawns
     * takes the first index past the added ones, not the slot.
     */
    @Test
    void aSpawnJagexsLackedKeepsItsSlotAndNeverSpawns() throws Exception {
        GameWorld world = TestWorld.of("uranium.conf");
        world.populate();
        int i = indexOf(world, GIANT_SPIDER, 272, 299);
        Npc spider = world.npcs[i];
        assertTrue(spider.removed && spider.respawning && spider.killed);
        assertTrue(spider.region() < 0, "the spider in no region");
        for (int t = 0; t < 2000; t++) {
            world.advanceTick();
            world.events.runNonPlayer();
        }
        assertTrue(spider.removed && spider.respawning);
        assertTrue(spider.region() < 0);
        Npc plugin = world.registerNpc(new NpcLoc(THUG, 175, 400, 175, 175, 400, 400));
        assertEquals(world.image.spawns().npcs().size() + SpawnChanges.added().size(), plugin.index);
        assertTrue(world.npcs[i] == spider);
    }
}
