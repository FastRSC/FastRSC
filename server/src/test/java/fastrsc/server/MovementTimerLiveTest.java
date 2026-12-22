package fastrsc.server;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertTrue;

import fastrsc.server.model.player.Player;
import java.nio.file.Path;
import java.util.List;
import java.util.Map;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

/**
 * A player standing still is warned when its movement count reaches 500 ticks and timed out at 600, a
 * deliberate deviation (design §2, U202). The count is set near each mark on the game thread, so the test
 * does not wait five minutes. On a Uranium world stepped tick by tick, over a socket; needs {@code -Dfastrsc.dataRoot}.
 */
@SuppressWarnings("try")
class MovementTimerLiveTest {

    private static final String WARNING = "You have been standing here for 5 mins! Please move to a new area";

    @Test
    void theWarningAndTheTimeOutComeOnTheCount(@TempDir Path dir) throws Exception {
        // Uranium's own limit, Jagex's five minutes, which the stepped world turns off.
        try (SteppedWorld w = SteppedWorld.boot(dir, 1, Map.of("idle_timer", "300000"), List.of(new SteppedWorld.Character("idler", 120, 648)))) {
            w.login("idler", false);
            w.stepUntil(() -> w.server.online("idler") != null, 50, "logged in");
            w.step();
            w.step();
            long counted = w.call(() -> {
                Player p = w.server.online("idler");
                p.stillTicks = 495;
                return w.server.world().tick();
            });
            long warned = w.stepUntil(() -> w.server.online("idler").warnedToMove, 20, "the warning");
            assertEquals(5, warned - counted, "ticks from a count of 495 to the warning");
            assertTrue(w.text("idler").contains(WARNING), "the warning sent by the tick's end");
            assertFalse(((SteppedWorld.SocketClient) w.client("idler")).closedWithin(0), "not yet timed out");
            long again = w.call(() -> {
                w.server.online("idler").stillTicks = 595;
                return w.server.world().tick();
            });
            long out = w.stepUntil(() -> w.server.online("idler") == null, 50, "timed out");
            assertTrue(out - again >= 5, "not before the count reached 600: " + (out - again) + " ticks");
            for (int i = 0; i < 20 && !((SteppedWorld.SocketClient) w.client("idler")).closedWithin(0); i++) {
                w.step();
            }
            assertTrue(((SteppedWorld.SocketClient) w.client("idler")).closedWithin(30_000), "the connection closed");
        }
    }
}
