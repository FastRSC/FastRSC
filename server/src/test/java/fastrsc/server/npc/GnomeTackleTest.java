package fastrsc.server.npc;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertNotNull;
import static org.junit.jupiter.api.Assertions.assertNull;

import fastrsc.server.TestWorld;
import fastrsc.server.model.GameWorld;
import fastrsc.server.model.Npc;
import fastrsc.server.model.player.Player;
import org.junit.jupiter.api.Test;

/**
 * A gnome baller whose tackle is called off roams and takes its step that tick, a
 * deliberate deviation (design §2, U150): upstream's {@code setRoaming} forgets the target (NpcBehavior.java:457-461),
 * the test after it throws on the null (:293), and the NPC's step that tick is skipped (Npc.java:975-977,
 * GameStateUpdater.java:1318-1320). Runs only with {@code -Dfastrsc.dataRoot}.
 */
class GnomeTackleTest {

    private static final int GNOME_BALLER_TEAMNORTH = 609;
    private static final int GNOME_BALLER_TEAMSOUTH = 610;

    @Test
    void aTackleCalledOffStillSteps() throws Exception {
        GameWorld world = TestWorld.of("uranium.conf");
        world.populate();
        NpcAi ai = new NpcAi(world);
        Npc gnome = null;
        int[] to = null;
        for (int i = 0; i < world.npcCount && to == null; i++) {
            Npc n = world.npcs[i];
            if (n != null && "gnome baller".equals(n.def.name().toLowerCase()) && n.id != GNOME_BALLER_TEAMNORTH
                    && n.id != GNOME_BALLER_TEAMSOUTH) {
                gnome = n;
                to = openNeighbour(world, n);
            }
        }
        assertNotNull(to, "a gnome baller with an open tile beside it in its box");
        // The ball carrier it went to tackle stands on its tile, busy throwing.
        Player carrier = TestWorld.player(world, "carrier", 1, gnome.x, gnome.y);
        carrier.busy = true;
        gnome.state = NpcAi.State.TACKLE;
        gnome.target = carrier;
        ai.pathing().walk(gnome, to[0], to[1], false);

        ai.process();

        assertEquals(NpcAi.State.ROAM, gnome.state);
        assertNull(gnome.target);
        assertEquals(to[0], gnome.x, "stepped this tick");
        assertEquals(to[1], gnome.y, "stepped this tick");
    }

    private static int[] openNeighbour(GameWorld world, Npc n) {
        for (int[] d : new int[][] {{1, 0}, {-1, 0}, {0, 1}, {0, -1}}) {
            int x = n.x + d[0];
            int y = n.y + d[1];
            if (x >= n.loc.minX() && x <= n.loc.maxX() && y >= n.loc.minY() && y <= n.loc.maxY() && world.traversalMask(x, y) == 0
                    && world.traversalMask(n.x, n.y) == 0 && world.regions.npcAt(x, y) == null) {
                return new int[] {x, y};
            }
        }
        return null;
    }
}
