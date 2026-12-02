package fastrsc.server;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertTrue;

import fastrsc.server.model.player.Player;
import java.nio.file.Path;
import java.util.Map;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

/**
 * A prayer put on after login drains from the tick its packet is handled, on a count that starts at 0, a
 * deliberate deviation (design §2, U200): at rate 60 and bonus 1 the first point goes five ticks after that tick
 * (six ticks of 60 pass 310), as in Jagex's recordings, where upstream's 24 120ths a tick take it four ticks after
 * (PrayerDrainEvent.java:41). On a live Uranium world over sockets; runs only with {@code -Dfastrsc.dataRoot}.
 */
@SuppressWarnings("try")
class PrayerDrainLiveTest {

    private static final int PRAYER = 5;
    /** The custom client's {@code PRAYER_ACTIVATED} and {@code Prayers.STEEL_SKIN}. */
    private static final int PRAYER_ACTIVATED = 60;
    private static final int STEEL_SKIN = 9;

    @Test
    void theFirstPointGoesFiveTicksAfterThePrayerIsPutOn(@TempDir Path dir) throws Exception {
        try (LiveWorld live = LiveWorld.boot(dir, "uranium.conf", Map.of(), new LiveWorld.Character("praying", 10, 120, 648));
                LiveWorld.Client client = live.logIn("praying")) {
            live.ticks(2);
            live.call(() -> {
                Player p = live.server.online("praying");
                p.level[PRAYER] = 50;
                p.maxLevel[PRAYER] = 50;
                return null;
            });
            client.send(PRAYER_ACTIVATED, (byte) STEEL_SKIN);
            long on = tickWhen(live, p -> p.prayers[STEEL_SKIN]);
            long dropped = tickWhen(live, p -> p.level[PRAYER] < 50);
            assertEquals(5, dropped - on, "ticks from the prayer's tick to the first point lost");
            long second = tickWhen(live, p -> p.level[PRAYER] < 49);
            assertEquals(5, second - dropped, "50 over carried: five more ticks pass 310");
        }
    }

    /** The first tick after which {@code holds} is true of the player, read on the game thread between ticks. */
    private static long tickWhen(LiveWorld live, java.util.function.Predicate<Player> holds) throws Exception {
        long deadline = System.nanoTime() + 30_000_000_000L;
        while (true) {
            long t = live.call(() -> holds.test(live.server.online("praying")) ? live.server.world().tick() : -1L);
            if (t >= 0) {
                return t;
            }
            assertTrue(System.nanoTime() < deadline, "timed out");
            Thread.sleep(5);
        }
    }
}
