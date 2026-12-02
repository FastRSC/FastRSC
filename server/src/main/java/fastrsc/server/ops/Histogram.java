package fastrsc.server.ops;

import java.util.concurrent.atomic.AtomicLong;
import java.util.concurrent.atomic.AtomicLongArray;

/** Durations in fixed buckets, recorded in nanoseconds and exposed in seconds. Any thread may record. */
public final class Histogram {

    private final double[] bounds;
    private final long[] boundNanos;
    private final AtomicLongArray counts;
    private final AtomicLong sumNanos = new AtomicLong();

    /** @param bounds each bucket's upper bound in seconds, ascending */
    public Histogram(double... bounds) {
        this.bounds = bounds.clone();
        this.boundNanos = new long[bounds.length];
        for (int i = 0; i < bounds.length; i++) {
            boundNanos[i] = Math.round(bounds[i] * 1e9);
        }
        this.counts = new AtomicLongArray(bounds.length + 1);
    }

    public void record(long nanos) {
        int i = 0;
        while (i < boundNanos.length && nanos > boundNanos[i]) {
            i++;
        }
        counts.incrementAndGet(i);
        sumNanos.addAndGet(nanos);
    }

    public long count() {
        long n = 0;
        for (int i = 0; i < counts.length(); i++) {
            n += counts.get(i);
        }
        return n;
    }

    void write(Exposition out, String name, String help, String[] labels) {
        long[] c = new long[counts.length()];
        for (int i = 0; i < c.length; i++) {
            c[i] = counts.get(i);
        }
        out.histogram(name, help, labels, bounds, c, sumNanos.get() / 1e9);
    }
}
