package fastrsc.server.feed;

import static org.junit.jupiter.api.Assertions.assertTrue;

import fastrsc.server.TestWorld;
import fastrsc.server.model.GameWorld;
import fastrsc.server.model.player.Item;
import fastrsc.server.model.player.Player;
import java.util.ArrayList;
import java.util.List;
import org.junit.jupiter.api.Tag;
import org.junit.jupiter.api.Test;

/**
 * What keeping every player's details ready costs the game thread at a sampled tick's cleanup, in µs a tick: 2,000
 * players carrying 20 items each, 95 of every 100 with a bank of 5 stacks and the rest one of 350 (a test world's
 * spread: median 3, 99th percentile 356), walked with no watch, with every index watched and nothing changed (each
 * player's compare), with 40 of them changing an amount each tick (their copies too), and with every player's
 * inventory changing each tick and no bank (a crowd of skillers). Each is the best of a few batches of ticks once
 * compiled; the players' items are spread over the heap as a live world's are. Prints a table; tagged {@code soak}, so
 * it runs only in {@code soakTest}. Needs {@code -Dfastrsc.dataRoot}.
 */
@Tag("soak")
class AllDetailsCostBench {

    private static final int PLAYERS = 2_000;
    private static final int WARM = 2_000;
    private static final int TICKS = 2_000;
    private static final int ROUNDS = 5;
    private static final int CHANGING = 40;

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
    void costPerTickOfEveryPlayersDetails() throws Exception {
        GameWorld world = TestWorld.of("uranium.conf");
        One handoff = new One();
        FeedRecorder recorder = new FeedRecorder(world, handoff, 1, line -> {});
        List<Player> players = new ArrayList<>();
        List<Object> spread = new ArrayList<>();
        for (int n = 0; n < PLAYERS; n++) {
            Player p = TestWorld.player(world, "P" + n, n, 120 + n % 40, 648 + n / 40);
            for (int i = 0; i < 20; i++) {
                p.inventory.add(new Item(10 + i, 1 + i, i % 7 == 0, false));
                spread.add(new byte[64 + (n * 31 + i) % 512]);
            }
            int bank = n % 20 == 0 ? 350 : 5;
            for (int i = 0; i < bank; i++) {
                p.bank.add(new Item(100 + i, 1_000 + i, false, false));
                spread.add(new byte[48 + (n * 17 + i) % 256]);
            }
            players.add(p);
        }
        long[] t = {0};
        Runnable cleanup = () -> {
            recorder.begin(t[0]++);
            for (Player p : players) {
                recorder.player(p);
            }
            recorder.end();
        };
        double none = best(cleanup);
        int[] all = new int[2 * PLAYERS];
        for (int i = 0; i < PLAYERS; i++) {
            all[2 * i] = i;
            all[2 * i + 1] = 1;
        }
        handoff.watch = all;
        double unchanged = best(cleanup);
        int[] k = {0};
        double changed = best(() -> {
            for (int c = 0; c < CHANGING; c++) {
                Item first = players.get((k[0] * 97 + c * 50) % PLAYERS).inventory.getFirst();
                first.setAmount(first.amount ^ 1);
            }
            k[0]++;
            cleanup.run();
        });
        double inventories = best(() -> {
            for (Player p : players) {
                Item first = p.inventory.getFirst();
                first.setAmount(first.amount ^ 1);
            }
            cleanup.run();
        });
        sink += spread.size();
        System.out.printf(
                "every player's details: %s; %d players, best of %d rounds of %d ticks%n"
                        + "%-62s %9.1f µs a tick%n%-62s %9.1f µs a tick%n%-62s %9.1f µs a tick%n%-62s %9.1f µs a tick%n",
                System.getProperty("java.vm.name"), PLAYERS, ROUNDS, TICKS,
                "the players' records, no watch (the base)", none,
                "every player watched, unchanged: their compares", unchanged - none,
                "every player watched, " + CHANGING + " changing a tick: compares and copies", changed - none,
                "every player watched, every inventory changing, no bank", inventories - none);
        assertTrue(unchanged - none < 20_000, "every player's compare under 20 ms a tick: " + (unchanged - none) + " µs");
    }

    /** The fewest µs a tick of {@code r} took, over {@link #ROUNDS} batches of {@link #TICKS}, after a warm-up. */
    private static double best(Runnable r) {
        for (int i = 0; i < WARM; i++) {
            r.run();
        }
        double best = Double.MAX_VALUE;
        for (int k = 0; k < ROUNDS; k++) {
            long t0 = System.nanoTime();
            for (int i = 0; i < TICKS; i++) {
                r.run();
            }
            best = Math.min(best, (System.nanoTime() - t0) / 1_000.0 / TICKS);
        }
        return best;
    }
}
