package fastrsc.server.model;

import static org.junit.jupiter.api.Assertions.assertSame;
import static org.junit.jupiter.api.Assertions.assertTrue;

import fastrsc.server.TestWorld;
import fastrsc.world.spawn.NpcLoc;
import java.util.ArrayList;
import java.util.List;
import java.util.Random;
import org.junit.jupiter.api.Test;

/**
 * {@link GameWorld#firstNpc} against the scan of every NPC by index, on Uranium's populated world: NPCs of a few ids crowd
 * the corner of four regions, step and teleport across their edges, are unregistered and added again at the lowest free
 * index, are marked respawning and back, and some are made and never registered; and boxes at the world's edges. Runs only with {@code -Dfastrsc.dataRoot}.
 */
class FirstNpcTest {

    private static final int[] IDS = {11, 19, 47};
    /** A corner of four regions. */
    private static final int CX = 4 * 48;
    private static final int CY = 14 * 48;

    @Test
    void the_regions_first_npc_is_the_scans() throws Exception {
        GameWorld world = TestWorld.of("uranium.conf");
        world.populate();
        Random r = new Random(5);
        List<Npc> added = new ArrayList<>();
        for (int i = 0; i < 60; i++) {
            added.add(world.addNpc(npc(world, r)));
        }
        for (int i = 0; i < 10; i++) {
            Npc stray = npc(world, r);
            world.regions.moved(stray);
        }
        int regionAnswers = 0;
        for (int step = 0; step < 4_000; step++) {
            Npc n = added.get(r.nextInt(added.size()));
            switch (r.nextInt(6)) {
                case 0, 1 -> {
                    if (!n.removed) {
                        n.x = CX - 6 + r.nextInt(12);
                        n.y = CY - 6 + r.nextInt(12);
                        world.regions.moved(n);
                    }
                }
                case 2 -> {
                    if (!n.removed && r.nextInt(3) == 0) {
                        world.unregisterNpc(n);
                    } else if (n.removed) {
                        n.removed = false;
                        n.x = CX - 6 + r.nextInt(12);
                        n.y = CY - 6 + r.nextInt(12);
                        world.regions.moved(n);
                        world.addNpc(n);
                    }
                }
                case 3 -> n.respawning = !n.respawning;
                default -> {
                }
            }
            for (int q = 0; q < 8; q++) {
                int id = IDS[r.nextInt(IDS.length)];
                int x = CX - 8 + r.nextInt(16);
                int y = CY - 8 + r.nextInt(16);
                int w = r.nextInt(8) == 0 ? 60 + r.nextInt(100) : r.nextInt(6);
                int h = r.nextInt(8) == 0 ? 60 + r.nextInt(100) : r.nextInt(6);
                Npc scan = scan(world, id, x - w, x + w, y - h, y + h);
                assertSame(scan, world.firstNpc(id, x - w, x + w, y - h, y + h), "step " + step + ", box " + (x - w) + ".." + (x + w)
                        + ", " + (y - h) + ".." + (y + h));
                if (scan != null && fromRegions(x - w, x + w, y - h, y + h)) {
                    regionAnswers++;
                }
            }
        }
        assertTrue(regionAnswers > 1_000, "the boxes found NPCs from the regions' lists: " + regionAnswers);
        assertSame(null, world.firstNpc(IDS[0], -5, 3, -5, 3));
        int maxX = fastrsc.world.map.WorldArea.WIDTH - 1;
        int maxY = fastrsc.world.map.WorldArea.HEIGHT - 1;
        for (int[] box : new int[][] {{0, 4, 0, 4}, {maxX - 4, maxX, maxY - 4, maxY}, {maxX - 4, maxX + 3, 100, 104},
                {0, 3, maxY - 2, maxY + 2}, {40, 60, 40, 60}}) {
            for (int id = 0; id < 60; id++) {
                assertSame(scan(world, id, box[0], box[1], box[2], box[3]), world.firstNpc(id, box[0], box[1], box[2], box[3]),
                        "id " + id + " in " + java.util.Arrays.toString(box));
            }
        }
        assertSame(scan(world, IDS[0], CX - 2, CX - 3, CY - 2, CY + 2), world.firstNpc(IDS[0], CX - 2, CX - 3, CY - 2, CY + 2));
    }

    /** Whether firstNpc answers the box from the regions' lists: within the world, over at most four regions. */
    private static boolean fromRegions(int minX, int maxX, int minY, int maxY) {
        int size = fastrsc.world.map.WorldArea.REGION_SIZE;
        return minX >= 0 && minY >= 0 && maxX < fastrsc.world.map.WorldArea.WIDTH && maxY < fastrsc.world.map.WorldArea.HEIGHT
                && minX <= maxX && minY <= maxY && (maxX / size - minX / size + 1) * (maxY / size - minY / size + 1) <= 4;
    }

    private static Npc npc(GameWorld world, Random r) {
        int id = IDS[r.nextInt(IDS.length)];
        int x = CX - 6 + r.nextInt(12);
        int y = CY - 6 + r.nextInt(12);
        return new Npc(0, new NpcLoc(id, x, y, x - 3, x + 3, y - 3, y + 3), world.image.definitions().npc(id), world.skills.minLevels());
    }

    /** World.java:212-221 as upstream walks it: every slot in index order. */
    private static Npc scan(GameWorld world, int id, int minX, int maxX, int minY, int maxY) {
        for (Npc n : world.npcs) {
            if (n != null && n.id == id && n.x >= minX && n.x <= maxX && n.y >= minY && n.y <= maxY && !n.removed && !n.respawning) {
                return n;
            }
        }
        return null;
    }
}
