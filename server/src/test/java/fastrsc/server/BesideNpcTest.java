package fastrsc.server;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertSame;
import static org.junit.jupiter.api.Assertions.assertTrue;

import fastrsc.server.action.Reach;
import fastrsc.server.model.GameWorld;
import fastrsc.server.model.Npc;
import fastrsc.server.model.player.Player;
import java.io.IOException;
import java.util.ArrayDeque;
import java.util.ArrayList;
import java.util.HashSet;
import java.util.List;
import java.util.Set;
import org.junit.jupiter.params.ParameterizedTest;
import org.junit.jupiter.params.provider.ValueSource;

/**
 * {@link DragonBreathLiveTest#besideNpc} puts the player on a tile the NPC can step to, wherever in its box the NPC has
 * wandered by the time a live test asks: every tile its spawn reaches by steps inside the box. Lucien Edge (364) and the
 * King Black Dragon (477), the NPCs the live tests stand beside. On the data root's Uranium world; runs only with
 * {@code -Dfastrsc.dataRoot}.
 */
class BesideNpcTest {

    private static final int[][] STEPS = {{0, 1}, {0, -1}, {1, 0}, {-1, 0}, {1, 1}, {1, -1}, {-1, 1}, {-1, -1}};

    @ParameterizedTest
    @ValueSource(ints = {364, 477})
    void aTileBesideTheNpcWhereverItWanders(int id) throws IOException {
        GameWorld world = TestWorld.of("uranium.conf");
        world.populate();
        Reach reach = new Reach(world);
        Npc npc = null;
        for (Npc n : world.npcs) {
            if (n != null && n.id == id) {
                npc = n;
                break;
            }
        }
        assertTrue(npc != null, "NPC " + id + " spawned");
        Player p = TestWorld.player(world, "beside", 1, npc.x, npc.y);
        List<int[]> tiles = wanders(world, reach, npc);
        assertTrue(tiles.size() > 1, "NPC " + id + " has somewhere to go");
        List<String> without = new ArrayList<>();
        for (int[] t : tiles) {
            npc.x = t[0];
            npc.y = t[1];
            world.regions.moved(npc);
            try {
                assertSame(npc, DragonBreathLiveTest.besideNpc(world, p, id));
            } catch (AssertionError e) {
                without.add(t[0] + "," + t[1]);
                continue;
            }
            assertTrue(Math.max(Math.abs(p.x - t[0]), Math.abs(p.y - t[1])) == 1 && reach.adjacentDistance(t[0], t[1], p.x, p.y, true),
                    "beside " + t[0] + "," + t[1] + ", one step from it: " + p.x + "," + p.y);
        }
        assertEquals(List.of(), without, "the tiles of NPC " + id + "'s " + tiles.size() + " found none beside them");
    }

    /** The tiles of the NPC's box that its spawn reaches by steps inside it. */
    private static List<int[]> wanders(GameWorld world, Reach reach, Npc npc) {
        List<int[]> tiles = new ArrayList<>();
        Set<Integer> seen = new HashSet<>();
        ArrayDeque<int[]> queue = new ArrayDeque<>();
        queue.add(new int[] {npc.x, npc.y});
        seen.add(npc.x << 16 | npc.y);
        while (!queue.isEmpty()) {
            int[] t = queue.poll();
            tiles.add(t);
            for (int[] d : STEPS) {
                int x = t[0] + d[0];
                int y = t[1] + d[1];
                if (x >= npc.loc.minX() && x <= npc.loc.maxX() && y >= npc.loc.minY() && y <= npc.loc.maxY()
                        && reach.adjacentDistance(t[0], t[1], x, y, true) && seen.add(x << 16 | y)) {
                    queue.add(new int[] {x, y});
                }
            }
        }
        return tiles;
    }
}
