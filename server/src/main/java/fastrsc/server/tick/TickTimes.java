package fastrsc.server.tick;

import java.util.Arrays;

/**
 * How long each live tick took on the game thread, the last {@code capacity} of them. Written by the game
 * thread, read by anyone through {@link #summary()}.
 */
public final class TickTimes {

    /** Durations in microseconds: the tick count, mean, median, 99th percentile and maximum. */
    public record Summary(long ticks, long meanUs, long p50Us, long p99Us, long maxUs) {
        @Override
        public String toString() {
            return ticks + " ticks: mean " + meanUs + " us, p50 " + p50Us + " us, p99 " + p99Us + " us, max " + maxUs + " us";
        }
    }

    private final long[] ring;
    private long count;

    public TickTimes(int capacity) {
        this.ring = new long[capacity];
    }

    public synchronized void add(long nanos) {
        ring[(int) (count++ % ring.length)] = nanos / 1000;
    }

    /** The recorded ticks so far, and forgets them. */
    public synchronized Summary drain() {
        Summary s = summary();
        count = 0;
        return s;
    }

    public synchronized Summary summary() {
        int n = (int) Math.min(count, ring.length);
        if (n == 0) {
            return new Summary(0, 0, 0, 0, 0);
        }
        long[] sorted = Arrays.copyOf(ring, n);
        Arrays.sort(sorted);
        long sum = 0;
        for (long v : sorted) {
            sum += v;
        }
        return new Summary(count, sum / n, sorted[n / 2], sorted[Math.min(n - 1, (int) Math.ceil(n * 0.99) - 1)], sorted[n - 1]);
    }
}
