package fastrsc.server;

import static org.junit.jupiter.api.Assertions.assertNotNull;
import static org.junit.jupiter.api.Assertions.assertTrue;

import fastrsc.server.model.player.Player;
import java.io.ByteArrayOutputStream;
import java.io.DataOutputStream;
import java.lang.management.ManagementFactory;
import java.lang.management.ThreadMXBean;
import java.nio.file.Path;
import java.util.Map;
import java.util.function.BooleanSupplier;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

/**
 * One walk packet of 30,000 steps, its first far off ({@code Walking.addStep}, which leaves out the passes past a full
 * path that would only repeat the one before), costs a live world a tick like any other, in each player-blocking mode;
 * upstream's loop walks a pass a tile from the 50th waypoint to every step (Path.java:49-164), about 3,000 a step here,
 * a tick of seconds. A tick's cost is the game thread's CPU time over it: its wall time also counts the time the thread
 * waited for a core, which on a machine shared with other test JVMs can be most of it. Needs {@code -Dfastrsc.dataRoot}.
 */
@SuppressWarnings("try")
class WalkFloodLiveTest {

    private static final int WALK_TO_POINT = 187;

    private static final ThreadMXBean THREADS = ManagementFactory.getThreadMXBean();

    /**
     * The game thread's CPU time in the costliest of the ticks it runs until {@code ticks} have run and {@code done} holds
     * on it, and the longest of their wall times, in ms. Each sample is taken on the game thread between two ticks, so
     * the CPU time between two samples a tick apart is that tick's and the samples'; where samples are further apart the
     * ticks between are taken as one, which can only overstate a tick's cost.
     */
    private static long[] costliestTick(LiveWorld w, int ticks, BooleanSupplier done) throws Exception {
        long[] s = sample(w, done);
        long until = s[0] + ticks;
        long cpu = 0;
        long wall = 0;
        long deadline = System.nanoTime() + 60_000_000_000L;
        while (s[0] < until || s[3] == 0) {
            assertTrue(System.nanoTime() < deadline, "the walk taken within a minute");
            Thread.sleep(5);
            long[] next = sample(w, done);
            if (next[0] > s[0]) {
                cpu = Math.max(cpu, next[1] - s[1]);
                wall = Math.max(wall, next[2]);
                s = next;
            }
        }
        return new long[] {cpu / 1_000_000, wall / 1_000_000};
    }

    /** On the game thread: the world's tick, the thread's CPU time, the last tick's wall time, and 1 where {@code done} holds. */
    private static long[] sample(LiveWorld w, BooleanSupplier done) throws Exception {
        return w.server.call(() -> new long[] {w.server.world().tick(), THREADS.getCurrentThreadCpuTime(), w.server.world().lastTickNanos,
                done.getAsBoolean() ? 1 : 0}, 120_000);
    }

    private static void flood(Path dir, String mode) throws Exception {
        try (LiveWorld w = LiveWorld.boot(dir, "uranium.conf", Map.of("player_blocking", mode),
                        new LiveWorld.Character("walker", 10, 120, 648));
                LiveWorld.Client c = w.logIn("walker")) {
            Player walker = w.online("walker");
            long[] idle = costliestTick(w, 5, () -> true);
            ByteArrayOutputStream b = new ByteArrayOutputStream();
            DataOutputStream d = new DataOutputStream(b);
            // A first step on the map, about 3,000 tiles off (the fourth plane's top).
            d.writeShort(120);
            d.writeShort(3700);
            d.write(new byte[30_000 * 2]);
            long before = w.<Long>of("walker", p -> p.lastClientActivity);
            c.send(WALK_TO_POINT, b.toByteArray());
            // Up to the tick that took the walk, at least three: a frame is queued for the player on the game thread, its
            // client activity time set (GameServer's frame handler), and taken off the queue in the tick's packet phase.
            long[] flooded = costliestTick(w, 3, () -> walker.lastClientActivity > before && walker.incoming.isEmpty());
            assertTrue(flooded[0] < Math.max(250, idle[0] * 4), "mode " + mode + ": game thread CPU idle " + idle[0] + " ms, flooded "
                    + flooded[0] + " ms (wall " + idle[1] + " ms, " + flooded[1] + " ms)");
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
