package fastrsc.server;

import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertNull;
import static org.junit.jupiter.api.Assertions.assertTrue;

import fastrsc.server.model.Npc;
import fastrsc.server.model.player.Player;
import java.nio.file.Path;
import java.util.Map;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

/**
 * A player unregistered in a fight, by force (a kick, a bad packet's close) or with a menu open: its logout ends the fight
 * on the tick it unregisters, the NPC's side too ({@code Player.logout}, Player.java:2728-2733; {@code World.unregisterPlayer},
 * World.java:876-877). On a live Uranium world; runs only with {@code -Dfastrsc.dataRoot}.
 */
@SuppressWarnings("try")
class ForcedLogoutInFightLiveTest {

    /** {@code NpcId.MAN}. */
    private static final int MAN = 11;

    @Test
    void aPlayerKickedInAFightLeavesTheNpcOutOfIt(@TempDir Path dir) throws Exception {
        try (LiveWorld live = LiveWorld.boot(dir, "uranium.conf", Map.of(), new LiveWorld.Character("fighter", 10, 120, 648));
                LiveWorld.Client client = live.logIn("fighter")) {
            live.ticks(2);
            Npc man = live.call(() -> {
                Player p = live.server.online("fighter");
                Npc n = DragonBreathLiveTest.besideNpc(live.server.world(), p, MAN);
                live.server.combatForTest().startCombat(p, n);
                return n;
            });
            assertTrue(live.call(man::inCombat), "the man fighting");
            live.call(() -> {
                live.server.online("fighter").unregister(Player.Force.FORCED);
                return null;
            });
            LiveWorld.waitFor(() -> live.online("fighter") == null, "the fighter logged out");
            assertFalse(live.call(man::inCombat), "the man out of the fight");
            assertNull(live.call(() -> man.opponent), "the man's opponent gone");
        }
    }
}
