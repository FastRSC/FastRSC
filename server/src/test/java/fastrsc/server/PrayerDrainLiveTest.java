package fastrsc.server;

import static org.junit.jupiter.api.Assertions.assertEquals;

import fastrsc.server.model.player.Player;
import java.nio.file.Path;
import java.util.List;
import java.util.Map;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

/**
 * A prayer put on after login drains from the tick its packet is handled, on a count that starts at 0, a
 * deliberate deviation (design §2, U200): at rate 60 and bonus 1 the first point goes five ticks after that tick
 * (six ticks of 60 pass 310), as in Jagex's recordings. On a Uranium world stepped tick by tick, over a socket; needs
 * {@code -Dfastrsc.dataRoot}.
 */
@SuppressWarnings("try")
class PrayerDrainLiveTest {

    private static final int PRAYER = 5;
    /** The custom client's {@code PRAYER_ACTIVATED} and {@code Prayers.STEEL_SKIN}. */
    private static final int PRAYER_ACTIVATED = 60;
    private static final int STEEL_SKIN = 9;

    @Test
    void theFirstPointGoesFiveTicksAfterThePrayerIsPutOn(@TempDir Path dir) throws Exception {
        try (SteppedWorld w = SteppedWorld.boot(dir, 1, Map.of(), List.of(new SteppedWorld.Character("praying", 120, 648)))) {
            w.login("praying", false);
            w.stepUntil(() -> w.server.online("praying") != null, 50, "logged in");
            w.step();
            w.step();
            w.call(() -> {
                Player p = w.server.online("praying");
                p.level[PRAYER] = 50;
                p.maxLevel[PRAYER] = 50;
                return null;
            });
            w.send("praying", 0, new byte[0], PRAYER_ACTIVATED, new byte[] {STEEL_SKIN});
            long on = w.stepUntil(() -> w.server.online("praying").prayers[STEEL_SKIN], 10, "the prayer on");
            long dropped = w.stepUntil(() -> w.server.online("praying").level[PRAYER] < 50, 20, "a point lost");
            assertEquals(5, dropped - on, "ticks from the prayer's tick to the first point lost");
            long second = w.stepUntil(() -> w.server.online("praying").level[PRAYER] < 49, 20, "a second point lost");
            assertEquals(5, second - dropped, "50 over carried: five more ticks pass 310");
        }
    }
}
