package fastrsc.server;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertTrue;

import fastrsc.server.model.player.Player;
import java.nio.file.Path;
import java.util.Map;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

/**
 * A player standing still is warned when its movement count reaches 500 ticks and timed out at 600, a
 * deliberate deviation (design §2, U202): upstream warns at 300,000 ms of game time since the last move and times out a
 * minute later (GameStateUpdater.java:121, :130). The count is set near each mark on the game thread, so the test
 * does not wait five minutes. On a live Uranium world over sockets; runs only with {@code -Dfastrsc.dataRoot}.
 */
@SuppressWarnings("try")
class MovementTimerLiveTest {

    private static final String WARNING = "You have been standing here for 5 mins! Please move to a new area";

    @Test
    void theWarningAndTheTimeOutComeOnTheCount(@TempDir Path dir) throws Exception {
        try (LiveWorld live = LiveWorld.boot(dir, "uranium.conf", Map.of(), new LiveWorld.Character("idler", 10, 120, 648));
                LiveWorld.Client client = live.logIn("idler")) {
            live.ticks(2);
            long counted = live.call(() -> {
                Player p = live.server.online("idler");
                p.stillTicks = 495;
                return live.server.world().tick();
            });
            long warned = tickWhen(live, p -> p.warnedToMove);
            assertEquals(5, warned - counted, "ticks from a count of 495 to the warning");
            LiveWorld.waitFor(() -> client.text().contains(WARNING), "the warning");
            assertFalse(client.closed(), "not yet timed out");
            long again = live.call(() -> {
                live.server.online("idler").stillTicks = 595;
                return live.server.world().tick();
            });
            LiveWorld.waitFor(() -> live.online("idler") == null, "timed out");
            long out = live.tick();
            assertTrue(out - again >= 5, "not before the count reached 600: " + (out - again) + " ticks");
            LiveWorld.waitFor(client::closed, "the connection closed");
        }
    }

    /** The first tick after which {@code holds} is true of the player, read on the game thread between ticks. */
    private static long tickWhen(LiveWorld live, java.util.function.Predicate<Player> holds) throws Exception {
        long deadline = System.nanoTime() + 30_000_000_000L;
        while (true) {
            long t = live.call(() -> holds.test(live.server.online("idler")) ? live.server.world().tick() : -1L);
            if (t >= 0) {
                return t;
            }
            assertTrue(System.nanoTime() < deadline, "timed out");
            Thread.sleep(5);
        }
    }
}
