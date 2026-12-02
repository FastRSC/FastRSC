package fastrsc.server.event;

import org.junit.jupiter.api.Tag;
import org.junit.jupiter.api.Test;

/**
 * What one event pass costs the game thread, the store that visits only the events due against the one that counted
 * every event down ({@link ListEventStore}): {@code idle} events of a 235-tick delay, a delayed ignore's 150 s, and
 * {@code busy} of a delay of 1. Prints microseconds a pass.
 */
@Tag("soak")
class EventPassBench {

    private static GameEvent event(long delay) {
        return new GameEvent(null, "bench", GameEvent.Dedup.ALLOW_MULTIPLE, delay) {
            @Override
            protected void run() {}
        };
    }

    @Test
    void passes() {
        int[][] cases = {{1_000, 200}, {100_000, 200}, {1_000_000, 200}, {0, 5_000}};
        for (int[] c : cases) {
            for (int round = 0; round < 3; round++) {
                ListEventStore before = new ListEventStore(line -> {});
                EventStore after = new EventStore(line -> {});
                for (int i = 0; i < c[0]; i++) {
                    before.add(event(235));
                    after.add(event(235));
                }
                for (int i = 0; i < c[1]; i++) {
                    before.add(event(1));
                    after.add(event(1));
                }
                long t0 = System.nanoTime();
                for (int t = 0; t < 500; t++) {
                    before.runNonPlayer();
                    before.cleanup();
                }
                long t1 = System.nanoTime();
                for (int t = 0; t < 500; t++) {
                    after.runNonPlayer();
                    after.cleanup();
                }
                long t2 = System.nanoTime();
                System.out.printf("%,d idle, %,d busy: every event %.1f us a pass, the due %.1f us%n", c[0], c[1],
                        (t1 - t0) / 500.0 / 1000, (t2 - t1) / 500.0 / 1000);
            }
        }
    }
}
