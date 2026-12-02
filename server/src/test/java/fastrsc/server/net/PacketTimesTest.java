package fastrsc.server.net;

import static org.junit.jupiter.api.Assertions.assertEquals;

import java.util.ArrayDeque;
import java.util.Random;
import org.junit.jupiter.api.Test;

/** A connection's packet times against a deque of boxed times, the old ones dropped by {@code removeIf} at each count. */
class PacketTimesTest {

    @Test
    void the_times_count_as_the_deque_does() {
        for (int seed = 0; seed < 20; seed++) {
            Random r = new Random(seed);
            PacketFilter.Times times = new PacketFilter.Times();
            ArrayDeque<Long> deque = new ArrayDeque<>();
            long now = 1_000_000;
            for (int step = 0; step < 20_000; step++) {
                // Mostly a tick's packets at one time; on every fourth seed now and then a packet timed before the last, for the
                // unordered path.
                if (r.nextInt(8) == 0) {
                    now += r.nextInt(5) == 0 ? 2_000 : 640;
                }
                long t = seed % 4 == 0 && r.nextInt(50) == 0 ? now - r.nextInt(1_500) : now;
                for (int n = r.nextInt(6); n > 0; n--) {
                    times.add(t);
                    deque.add(t);
                }
                long window = r.nextBoolean() ? 1_000 : 300_000;
                long at = now;
                deque.removeIf(x -> at - x >= window);
                assertEquals(deque.size(), times.recent(now, window), "seed " + seed + ", step " + step);
            }
        }
    }
}
