package fastrsc.server.feed;

import static org.junit.jupiter.api.Assertions.assertTrue;

import fastrsc.server.TestWorld;
import fastrsc.server.model.GameWorld;
import fastrsc.server.model.player.Player;
import java.lang.management.ManagementFactory;
import java.util.ArrayList;
import java.util.List;
import java.util.Random;
import org.junit.jupiter.api.Tag;
import org.junit.jupiter.api.Test;

/**
 * What the hosted engine's WORLD section costs the game thread a tick at 2,000 players and every NPC of the Uranium
 * world (docs/hosted-engine.md §15): the cleanup's walk with the engine's recorder ({@link FeedRecorder#forEngine}),
 * the sample and {@link EngineWire}'s delta, against the walk alone, in time and bytes allocated, and the delta's and
 * the snapshot's bytes. The loads of {@link WorldFeedCostBench}. Prints a table; tagged {@code soak}, so it runs only in
 * {@code soakTest}. Needs {@code -Dfastrsc.dataRoot}.
 */
@Tag("soak")
class EngineWireCostBench {

    private static final int PLAYERS = 2_000;
    private static final int WARM = 2_000;
    private static final int TICKS = 3_000;

    @Test
    void costPerTick() throws Exception {
        GameWorld world = TestWorld.of("uranium.conf");
        world.populate();
        List<Player> players = new ArrayList<>();
        Random r = new Random(1);
        for (int i = 0; i < PLAYERS; i++) {
            Player p = TestWorld.player(world, "p" + i, i, 60 + r.nextInt(600), 100 + r.nextInt(3000));
            p.resetWornItems();
            players.add(p);
        }
        StringBuilder out = new StringBuilder();
        out.append(String.format("engine WORLD section cost: %d players, %d NPC slots; %d ticks measured after %d%n", PLAYERS,
                world.npcCount, TICKS, WARM));
        long calibration = 0;
        for (int i = 0; i < 10_000; i++) {
            long a0 = allocated();
            calibration += allocated() - a0;
        }
        calibration /= 10_000;
        out.append(String.format("%-34s %12s %14s %12s %14s %12s %12s %12s%n", "load", "cleanup µs", "with engine µs", "wire µs p50",
                "wire µs p99", "alloc B", "delta B", "snapshot B"));
        for (double walking : new double[] {1.0, 0.1, 0.0}) {
            EngineWire wire = new EngineWire();
            FeedRecorder recorder = FeedRecorder.forEngine(world, wire, line -> {});
            recorder.wantFull();
            long base = 0;
            long with = 0;
            long alloc = 0;
            long[] wireNs = new long[TICKS];
            long snapshot = 0;
            long deltaBytes0 = 0;
            for (int t = 0; t < WARM + TICKS; t++) {
                boolean measured = t >= WARM;
                WorldFeedCostBench.change(world, players, r, walking, t);
                long b0 = System.nanoTime();
                WorldFeedCostBench.cleanupWalk(world, players, null);
                long b1 = System.nanoTime();
                WorldFeedCostBench.change(world, players, r, walking, t);
                if (t == WARM) {
                    deltaBytes0 = wire.deltaBytes();
                }
                long a0 = allocated();
                long f0 = System.nanoTime();
                if (recorder.begin(t)) {
                    WorldFeedCostBench.cleanupWalk(world, players, recorder);
                    recorder.end();
                }
                long f1 = System.nanoTime();
                long a1 = allocated();
                if (wire.hasSnapshot()) {
                    snapshot = wire.snapshotBytes();
                }
                wire.sent();
                if (measured) {
                    base += b1 - b0;
                    with += f1 - f0;
                    alloc += a1 - a0 - calibration;
                    wireNs[t - WARM] = wire.lastNanos();
                }
            }
            java.util.Arrays.sort(wireNs);
            String load = walking == 1.0 ? "all walking, 10% NPCs, some hits" : walking == 0.1 ? "10% walking, 10% NPCs" : "nothing moving";
            out.append(String.format("%-34s %12.1f %14.1f %12.1f %14.1f %12d %12d %12d%n", load, base / 1e3 / TICKS, with / 1e3 / TICKS,
                    wireNs[TICKS / 2] / 1e3, wireNs[TICKS * 99 / 100] / 1e3, alloc / TICKS, (wire.deltaBytes() - deltaBytes0) / TICKS,
                    snapshot));
            assertTrue(wire.samples() == WARM + TICKS, "every tick sampled");
        }
        System.out.print(out);
    }

    private static long allocated() {
        return ((com.sun.management.ThreadMXBean) ManagementFactory.getThreadMXBean()).getCurrentThreadAllocatedBytes();
    }
}
