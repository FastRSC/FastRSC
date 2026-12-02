package fastrsc.server;

import static org.junit.jupiter.api.Assertions.assertTrue;

import fastrsc.server.model.Npc;
import fastrsc.server.model.player.Item;
import fastrsc.server.model.player.Player;
import java.nio.file.Path;
import java.util.Map;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

/**
 * The King Black Dragon opens on the account whose database id is its own, 477, which wears the anti-dragon breath
 * shield and dragon scale mail, so upstream's breath applies (U228 takes only the shield alone), and does not range:
 * its breath is drawn of U[0, 7] (DragonFireBreath.java:68-69, :93), as every other account's is. Upstream's test of a victim that is the King Black Dragon reads a player's database id
 * (DragonFireBreath.java:73-76, Player.java:3610-3612) and gives that one account 4% of its hits with no draw; fastrsc
 * tests only an NPC victim's id, a deliberate deviation (design §2, U174). On a live Uranium world, the fight started on
 * the game thread; runs only with {@code -Dfastrsc.dataRoot}.
 */
@SuppressWarnings("try")
class BreathVictimIdLiveTest {

    private static final int KING_BLACK_DRAGON = 477;
    private static final int ANTI_DRAGON_BREATH_SHIELD = 420;
    private static final int DRAGON_SCALE_MAIL = 1368;
    private static final int HITS = 3;

    @Test
    void theAccountWhoseIdIsTheKingBlackDragonsIsBreathedOnAsAnyOther(@TempDir Path dir) throws Exception {
        try (LiveWorld live = LiveWorld.boot(dir, "uranium.conf", Map.of(), new LiveWorld.Character("slayer", 10, 120, 648));
                LiveWorld.Client client = live.logIn("slayer")) {
            live.ticks(2);
            long[] drawsAndHits = live.call(() -> {
                Player p = live.server.online("slayer");
                Npc kbd = DragonBreathLiveTest.besideNpc(live.server.world(), p, KING_BLACK_DRAGON);
                p.databaseId = KING_BLACK_DRAGON;
                p.inventory.add(new Item(ANTI_DRAGON_BREATH_SHIELD, 1, false, true));
                p.inventory.add(new Item(DRAGON_SCALE_MAIL, 1, false, true));
                p.level[HITS] = 99;
                p.maxLevel[HITS] = 99;
                fastrsc.server.rng.Stream breath = live.server.world().streams.stream("combat-script:DragonFireBreath@npc", kbd.index);
                long before = breath.counter();
                live.server.combatForTest().startCombat(kbd, p);
                return new long[] {breath.counter() - before, p.level[HITS]};
            });
            assertTrue(drawsAndHits[0] >= 1, "the breath drawn: " + drawsAndHits[0]);
            assertTrue(drawsAndHits[1] >= 99 - 7 && drawsAndHits[1] <= 99, "U[0, 7] of 99 hits: " + drawsAndHits[1]);
        }
    }
}
