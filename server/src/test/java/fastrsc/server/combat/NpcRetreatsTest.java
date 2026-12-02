package fastrsc.server.combat;

import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertTrue;

import fastrsc.server.TestWorld;
import fastrsc.server.model.GameWorld;
import fastrsc.server.model.Npc;
import fastrsc.world.spawn.NpcLoc;
import org.junit.jupiter.api.Test;

/** {@code Retreats.npcData}'s last entry, the PK bot at {@code PKBOT_MEDIUM_RETREATS} (Retreats.java:85, Constants.java:117). Runs only with {@code -Dfastrsc.dataRoot}. */
class NpcRetreatsTest {

    private static final int PKBOT = 816;

    @Test
    void thePkBotRetreatsAtTwentyFiveHits() throws Exception {
        GameWorld world = TestWorld.of("uranium.conf");
        assertFalse(world.config.custom().npcDontRetreat(), "Uranium's NPCs retreat");
        Npc bot = new Npc(0, new NpcLoc(PKBOT, 120, 648, 120, 120, 648, 648), world.image.definitions().npc(PKBOT),
                new int[world.skills.count()]);
        bot.level[Npc.HITS] = 26;
        assertFalse(NpcRetreats.shouldRetreat(world, bot), "at 26");
        bot.level[Npc.HITS] = 25;
        assertTrue(NpcRetreats.shouldRetreat(world, bot), "at 25");
    }
}
