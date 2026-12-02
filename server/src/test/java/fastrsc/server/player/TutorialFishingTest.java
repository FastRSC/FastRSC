package fastrsc.server.player;

import static org.junit.jupiter.api.Assertions.assertArrayEquals;
import static org.junit.jupiter.api.Assertions.assertEquals;

import fastrsc.server.TestWorld;
import fastrsc.server.model.GameWorld;
import fastrsc.server.model.player.Player;
import java.util.Map;
import org.junit.jupiter.api.Test;

/**
 * Tutorial island's fishing cap of 200 experience holds at any skilling rate: a deliberate deviation (design §2, U70).
 * Upstream sets the experience to 200 and then adds the catch's on top, and tests the catch before its multiplier
 * (Player.java:1818-1824, :1924). Runs only with {@code -Dfastrsc.dataRoot}.
 */
class TutorialFishingTest {

    @Test
    void aCatchPastTheCapLeavesTwoHundred() throws Exception {
        GameWorld world = TestWorld.of("uranium.conf");
        Player p = TestWorld.player(world, "newcomer", 1, 220, 740);
        int fishing = world.skills.index("Fishing");
        Experience experience = new Experience(world);
        experience.award(p, fishing, 150, false, false);
        assertEquals(150, p.xp[fishing], "under the cap");
        experience.award(p, fishing, 150, false, false);
        assertEquals(200, p.xp[fishing], "the cap");
        experience.award(p, fishing, 40, false, false);
        assertEquals(200, p.xp[fishing], "still the cap");
    }

    @Test
    void theCapHoldsAtASkillingRateOfTwo() throws Exception {
        GameWorld world = TestWorld.of("uranium.conf", Map.of("skilling_exp_rate", "2"));
        Player p = TestWorld.player(world, "newcomer", 1, 220, 740);
        int fishing = world.skills.index("Fishing");
        Experience experience = new Experience(world);
        int[] seen = new int[5];
        for (int i = 0; i < seen.length; i++) {
            experience.award(p, fishing, 40, false, false);
            seen[i] = (int) p.xp[fishing];
        }
        assertArrayEquals(new int[] {80, 160, 200, 200, 200}, seen, "each catch's total");
    }
}
