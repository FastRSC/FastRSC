package fastrsc.server.model;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertTrue;

import java.util.SplittableRandom;
import org.junit.jupiter.api.Test;

/** {@link Shop#run}: the units a clamped stock offset holds one value over, which the shop loops price at once. */
class ShopRunTest {

    @Test
    void a_run_holds_one_clamped_offset_and_ends_where_it_moves() {
        SplittableRandom r = new SplittableRandom(11);
        for (int n = 0; n < 200_000; n++) {
            long b = r.nextInt(9) - 4;
            long a = r.nextLong(-400_000, 400_000);
            int i = r.nextInt(70_000);
            int limit = 1 + r.nextInt(70_000);
            int run = Shop.run(a, b, i, limit);
            assertTrue(run >= 1 && run <= limit, "run " + run + " of " + limit);
            long first = clamp(a + b * i);
            for (int u = i; u < i + run; u += Math.max(1, run / 50)) {
                assertEquals(first, clamp(a + b * u), "a " + a + " b " + b + " i " + i + " run " + run + " at " + u);
            }
            assertEquals(first, clamp(a + b * (i + run - 1)));
            boolean moving = Math.abs(a + b * i) < 100 || clamp(a + b * (i + run)) != first;
            assertTrue(run == limit || moving, "a " + a + " b " + b + " i " + i + ": a run of " + run + " stopped short");
        }
    }

    private static long clamp(long v) {
        return Math.max(-100, Math.min(100, v));
    }
}
