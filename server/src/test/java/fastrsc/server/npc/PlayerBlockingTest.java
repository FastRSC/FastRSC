package fastrsc.server.npc;

import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertTrue;

import fastrsc.server.TestWorld;
import fastrsc.server.model.GameWorld;
import fastrsc.server.model.player.Player;
import java.util.Map;
import org.junit.jupiter.api.Test;

/**
 * With {@code player_blocking} 2 a walker is not blocked by itself, a deliberate deviation (design §2, U74): the step tests the
 * walker's own tile too (PathValidation.java:625-635), and upstream's {@code Region.getPlayer(x, y, observer, false)}
 * filters no one out as self (Region.java:228-235), so the walker could never step. Another player still blocks. Runs only
 * with {@code -Dfastrsc.dataRoot}.
 */
class PlayerBlockingTest {

    @Test
    void aWalkerIsNotItsOwnObstacle() throws Exception {
        GameWorld world = TestWorld.of("uranium.conf", Map.of("player_blocking", "2"));
        Pathing pathing = new Pathing(world);
        Player walker = TestWorld.player(world, "walker", 1, 120, 648);
        assertTrue(pathing.checkAdjacentForPlayer(walker, 120, 648, 121, 648), "a step east from where it stands");
        TestWorld.player(world, "standing", 2, 121, 648);
        assertFalse(pathing.checkAdjacentForPlayer(walker, 120, 648, 121, 648), "another player on the tile blocks");
    }
}
