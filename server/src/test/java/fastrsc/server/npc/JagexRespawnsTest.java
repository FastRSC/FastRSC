package fastrsc.server.npc;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertNotNull;
import static org.junit.jupiter.api.Assertions.assertTrue;

import fastrsc.server.TestWorld;
import fastrsc.server.model.GameWorld;
import fastrsc.world.defs.NpcDef;
import java.util.HashSet;
import java.util.Set;
import org.junit.jupiter.api.Test;

/**
 * Jagex's ticks a killed NPC stays away, cut by the world's players, for the types the recordings give them,
 * a deliberate deviation (design §2, U242). Each row's seconds are the type's in the stock NPC definitions, so every row applies on an authentic
 * world; needs {@code -Dfastrsc.dataRoot}.
 */
class JagexRespawnsTest {

    @Test
    void everyRowIsATypeOfUpstreamsDataAtItsSeconds() throws Exception {
        GameWorld world = TestWorld.of("uranium.conf");
        Set<Integer> seen = new HashSet<>();
        for (int[] r : JagexRespawns.rows()) {
            assertTrue(seen.add(r[0]), "one row for type " + r[0]);
            NpcDef def = world.image.definitions().npc(r[0]);
            assertNotNull(def, "type " + r[0]);
            assertEquals(r[1], def.respawnTime(), "type " + r[0] + "'s seconds");
            assertEquals(r[2], JagexRespawns.base(r[0], r[1]), "type " + r[0] + "'s base");
            assertTrue(r[2] % 10 == 0 && r[2] >= 100, "type " + r[0] + "'s base on a multiple of 10 ticks");
        }
    }

    @Test
    void aTypeOrATimeTheRecordingsDoNotGiveHasNoBase() {
        assertEquals(100, JagexRespawns.base(11, 61), "a man");
        assertEquals(-1, JagexRespawns.base(11, 60), "a man at other seconds");
        assertEquals(-1, JagexRespawns.base(66, 61), "a black knight of the fortress");
        assertEquals(-1, JagexRespawns.base(78, 61), "Gunthor, in one recording");
    }

    @Test
    void thePopulationCutsJagexsTicks() {
        assertEquals(99, JagexRespawns.byPopulation(100, 1, 1000));
        assertEquals(98, JagexRespawns.byPopulation(100, 20, 1000));
        assertEquals(134, JagexRespawns.byPopulation(140, 40, 1000));
        assertEquals(395, JagexRespawns.byPopulation(400, 12, 1000));
        assertEquals(100, JagexRespawns.byPopulation(100, 63, 0));
        assertEquals(50, JagexRespawns.byPopulation(100, 900, 1000), "the players counted up to half the population");
    }
}
