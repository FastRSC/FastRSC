package fastrsc.server.feed;

import static org.junit.jupiter.api.Assertions.assertTrue;

import fastrsc.server.TestWorld;
import fastrsc.server.model.GameWorld;
import fastrsc.server.model.player.Item;
import fastrsc.server.model.player.Player;
import java.lang.management.ManagementFactory;
import org.junit.jupiter.api.Tag;
import org.junit.jupiter.api.Test;

/**
 * What watching a player's details costs the game thread at a sampled tick's cleanup, in ns: a player's record with no
 * watch, watched with its 30-item inventory and 400-stack bank unchanged (their compare), and watched with one amount
 * changed each tick (the compare and the copy). Each is timed over a batch of calls once compiled. Prints a table;
 * tagged {@code soak}, so it runs only in {@code soakTest}. Needs {@code -Dfastrsc.dataRoot}.
 */
@Tag("soak")
class DetailsCostBench {

    private static final int WARM = 200_000;
    private static final int CALLS = 1_000_000;
    private static final int ROUNDS = 5;
    private static final int BANK = 400;

    static volatile long sink;

    /** A handoff of one sample, given back at once, and a watch of its own. */
    private static final class One implements FeedRecorder.Handoff {
        final FeedTick t = new FeedTick();
        int[] watch = FeedRecorder.NO_WATCH;

        @Override
        public FeedTick take() {
            return t;
        }

        @Override
        public void give(FeedTick t) {
            sink += t.details;
        }

        @Override
        public void back(FeedTick t) {}

        @Override
        public int[] watched() {
            return watch;
        }
    }

    @Test
    void costPerWatchedPlayer() throws Exception {
        GameWorld world = TestWorld.of("uranium.conf");
        One handoff = new One();
        FeedRecorder recorder = new FeedRecorder(world, handoff, 1, line -> {});
        Player p = TestWorld.player(world, "Alpha", 0, 120, 648);
        for (int i = 0; i < 30; i++) {
            p.inventory.add(new Item(10 + i, 1 + i, i % 7 == 0, false));
        }
        for (int i = 0; i < BANK; i++) {
            p.bank.add(new Item(100 + i, 1_000 + i, false, false));
        }
        long[] t = {0};
        Runnable cleanup = () -> {
            recorder.begin(t[0]++);
            recorder.player(p);
            recorder.end();
        };
        double none = best(cleanup);
        handoff.watch = new int[] {0, 1};
        double unchanged = best(cleanup);
        Item first = p.inventory.getFirst();
        double changed = best(() -> {
            first.setAmount(first.amount ^ 1);
            cleanup.run();
        });
        StringBuilder out = new StringBuilder(String.format("details cost: %s; best of %d rounds of %d calls, 30 items, a bank of %d%n",
                System.getProperty("java.vm.name"), ROUNDS, CALLS, BANK));
        out.append(String.format("%-60s %8.1f ns%n", "a player's record, no watch (the base)", none));
        out.append(String.format("%-60s %8.1f ns%n", "watched, unchanged: the inventory's and bank's compare", unchanged - none));
        out.append(String.format("%-60s %8.1f ns%n", "watched, an amount changed: the compare and the copy", changed - none));
        out.append(String.format("%-60s %s%n", "the JVM's collectors", ManagementFactory.getGarbageCollectorMXBeans().stream()
                .map(java.lang.management.GarbageCollectorMXBean::getName).toList()));
        System.out.print(out);
        assertTrue(unchanged - none < 20_000, "a watched player's compare under 20 µs: " + (unchanged - none) + " ns");
    }

    /** The fewest ns a call of {@code r} took, over {@link #ROUNDS} batches of {@link #CALLS}, after a warm-up. */
    private static double best(Runnable r) {
        for (int i = 0; i < WARM; i++) {
            r.run();
        }
        double best = Double.MAX_VALUE;
        for (int k = 0; k < ROUNDS; k++) {
            long t0 = System.nanoTime();
            for (int i = 0; i < CALLS; i++) {
                r.run();
            }
            best = Math.min(best, (System.nanoTime() - t0) / (double) CALLS);
        }
        return best;
    }
}
