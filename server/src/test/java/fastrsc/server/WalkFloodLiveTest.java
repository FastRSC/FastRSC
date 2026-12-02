package fastrsc.server;

import static org.junit.jupiter.api.Assertions.assertNotNull;
import static org.junit.jupiter.api.Assertions.assertTrue;

import java.io.ByteArrayOutputStream;
import java.io.DataOutputStream;
import java.nio.file.Path;
import java.util.Map;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

/**
 * One walk packet of 30,000 steps, its first far off ({@code Walking.addStep}, which leaves out the passes past a full
 * path that would only repeat the one before), costs a live world a tick like any other, in each player-blocking mode;
 * upstream's loop walks a pass a tile from the 50th waypoint to every step (Path.java:49-164), about 3,000 a step here.
 * Runs only with {@code -Dfastrsc.dataRoot}.
 */
@SuppressWarnings("try")
class WalkFloodLiveTest {

    private static final int WALK_TO_POINT = 187;

    /** The longest tick the world ran over the next {@code ticks} ticks, in ms. */
    private static long longestTick(LiveWorld w, int ticks) throws Exception {
        long until = w.tick() + ticks;
        long longest = 0;
        while (true) {
            long[] s = w.server.call(() -> new long[] {w.server.world().tick(), w.server.world().lastTickNanos}, 120_000);
            longest = Math.max(longest, s[1]);
            if (s[0] >= until) {
                return longest / 1_000_000;
            }
            Thread.sleep(5);
        }
    }

    private static void flood(Path dir, String mode) throws Exception {
        try (LiveWorld w = LiveWorld.boot(dir, "uranium.conf", Map.of("player_blocking", mode),
                        new LiveWorld.Character("walker", 10, 120, 648));
                LiveWorld.Client c = w.logIn("walker")) {
            long idle = longestTick(w, 5);
            ByteArrayOutputStream b = new ByteArrayOutputStream();
            DataOutputStream d = new DataOutputStream(b);
            // A first step on the map, about 3,000 tiles off (the fourth plane's top).
            d.writeShort(120);
            d.writeShort(3700);
            d.write(new byte[30_000 * 2]);
            c.send(WALK_TO_POINT, b.toByteArray());
            long flooded = longestTick(w, 3);
            assertTrue(flooded < Math.max(250, idle * 4), "mode " + mode + ": idle " + idle + " ms, flooded " + flooded + " ms");
            assertNotNull(w.online("walker"), "still online");
        }
    }

    @Test
    void noPlayerBlocking(@TempDir Path dir) throws Exception {
        flood(dir, "0");
    }

    @Test
    void theLastStepsPlayerBlocks(@TempDir Path dir) throws Exception {
        flood(dir, "1");
    }

    @Test
    void playersBlockLikeWalls(@TempDir Path dir) throws Exception {
        flood(dir, "2");
    }
}
