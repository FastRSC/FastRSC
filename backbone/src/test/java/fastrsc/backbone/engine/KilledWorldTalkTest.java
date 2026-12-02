package fastrsc.backbone.engine;

import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertNotNull;
import static org.junit.jupiter.api.Assertions.assertTrue;
import static org.junit.jupiter.api.Assumptions.assumeTrue;

import fastrsc.server.action.Reach;
import fastrsc.server.login.SkillTable;
import fastrsc.server.model.GameWorld;
import fastrsc.server.model.player.Player;
import fastrsc.server.player.Walking;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.List;
import org.junit.jupiter.api.Test;

/**
 * The harness's talk to an NPC ({@link KilledWorld#talk}) on Cabbage, from where the seller stands after the auction
 * clerk's menu, to a banker on its spawn's row behind the counter: the server's follow, which walks straight at the
 * banker (Mob.walkToEntity, Mob.java:715-721), never brings the seller within talking reach of it, so a talk sent from
 * there alone never comes; the route the harness walks first ends where it does.
 */
class KilledWorldTalkTest {

    private static boolean talks(Reach reach, int x, int y, int npcX, int npcY) {
        return Math.max(Math.abs(x - npcX), Math.abs(y - npcY)) <= 1 && reach.adjacentDistance(x, y, npcX, npcY, true, false);
    }

    @Test
    void a_banker_no_straight_walk_reaches_is_talked_to_from_the_end_of_a_route() throws Exception {
        Path root = Deployed.dataRoot();
        assumeTrue(root != null && Files.isDirectory(root), "needs -Dfastrsc.dataRoot");
        GameWorld m = KilledWorld.map(root, KilledWorld.CABBAGE);
        Reach reach = new Reach(m);
        int fromX = 151;
        int fromY = 500;
        int bankerX = 148;
        int bankerY = 498;

        Walking walking = new Walking(m);
        Player seller = new Player("seller", 0, SkillTable.of(m.config).count(), 0);
        seller.x = fromX;
        seller.y = fromY;
        for (int tick = 0; tick < 20 && !talks(reach, seller.x, seller.y, bankerX, bankerY); tick++) {
            walking.walkToEntity(seller, bankerX, bankerY);
            walking.step(seller);
        }
        assertFalse(talks(reach, seller.x, seller.y, bankerX, bankerY),
                "the server's straight walk at the banker stopped at " + seller.x + ", " + seller.y + ", in reach");

        List<int[]> route = KilledWorld.talkRoute(m, fromX, fromY, bankerX, bankerY);
        assertNotNull(route, "a route to a tile the banker is talked to from");
        int[] end = route.getLast();
        assertTrue(talks(reach, end[0], end[1], bankerX, bankerY), "the route ends at " + end[0] + ", " + end[1] + ", in reach");
    }
}
