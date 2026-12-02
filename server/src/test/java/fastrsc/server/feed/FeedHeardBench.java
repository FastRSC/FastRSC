package fastrsc.server.feed;

import java.util.Arrays;
import org.junit.jupiter.api.Tag;
import org.junit.jupiter.api.Test;

/**
 * What the feed's record of a global line's readers allocates and costs the game thread: 1,500 readers in world-list
 * order, then the handover. Against a list of every index sent, grown as it fills and sorted at the handover. Prints
 * bytes and ns a line, the best of a few batches once compiled; tagged {@code soak}, so it runs only in {@code soakTest}.
 */
@Tag("soak")
class FeedHeardBench {

    private static final int READERS = 1_500;
    private static final int LINES = 20_000;
    private static final int ROUNDS = 5;
    private static final com.sun.management.ThreadMXBean MX =
            (com.sun.management.ThreadMXBean) java.lang.management.ManagementFactory.getThreadMXBean();

    static volatile long sink;

    /** Every index sent, in order, repeats kept; sorted and made distinct at the handover. */
    private static final class Listed {
        private int[] at = new int[8];
        private int n;

        void add(int index) {
            if (n == at.length) {
                at = Arrays.copyOf(at, n * 2);
            }
            at[n++] = index;
        }

        int[] distinctSorted() {
            int[] a = Arrays.copyOf(at, n);
            Arrays.sort(a);
            int m = 0;
            for (int i = 0; i < a.length; i++) {
                if (m == 0 || a[m - 1] != a[i]) {
                    a[m++] = a[i];
                }
            }
            return m == a.length ? a : Arrays.copyOf(a, m);
        }
    }

    @Test
    void costPerLineOfItsReaders() {
        long[][] best = {{Long.MAX_VALUE, Long.MAX_VALUE}, {Long.MAX_VALUE, Long.MAX_VALUE}};
        for (int round = 0; round <= ROUNDS; round++) {
            for (int variant = 0; variant < 2; variant++) {
                long b0 = MX.getCurrentThreadAllocatedBytes();
                long t0 = MX.getCurrentThreadCpuTime();
                for (int line = 0; line < LINES; line++) {
                    if (variant == 0) {
                        FeedRecorder.Heard h = new FeedRecorder.Heard();
                        for (int i = 0; i < READERS; i++) {
                            h.add(i);
                        }
                        sink += h.distinctSorted().length;
                    } else {
                        Listed h = new Listed();
                        for (int i = 0; i < READERS; i++) {
                            h.add(i);
                        }
                        sink += h.distinctSorted().length;
                    }
                }
                long ns = (MX.getCurrentThreadCpuTime() - t0) / LINES;
                long bytes = (MX.getCurrentThreadAllocatedBytes() - b0) / LINES;
                if (round > 0) {
                    best[variant][0] = Math.min(best[variant][0], bytes);
                    best[variant][1] = Math.min(best[variant][1], ns);
                }
            }
        }
        System.out.printf("a global line's readers, %d: a set %d B %d ns a line; every index listed %d B %d ns a line%n", READERS,
                best[0][0], best[0][1], best[1][0], best[1][1]);
    }
}
