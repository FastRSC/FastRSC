package fastrsc.harness.recording;

import fastrsc.harness.rrec.DigestFrame;
import java.util.Arrays;

/**
 * A world's digest after some tick: every category's hash, built by applying digest frames in order
 * from INIT, and the RNG part of that tick's span (the streams it drew, as rows or per purpose).
 */
public record DigestState(long tick, long nowMs, int lastMask, long[] hashes, DigestFrame.Rng rng) {

    public DigestState {
        hashes = hashes.clone();
    }

    public static DigestState of(DigestFrame init) {
        return empty().apply(init);
    }

    public static DigestState empty() {
        return new DigestState(Long.MIN_VALUE, 0, 0, new long[DigestFrame.CATEGORIES], DigestFrame.Rows.NONE);
    }

    public DigestState apply(DigestFrame f) {
        long[] h = hashes.clone();
        for (int c = 0; c < DigestFrame.CATEGORIES; c++) {
            Long v = f.hash(c);
            if (v != null) {
                h[c] = v;
            }
        }
        return new DigestState(f.tick(), f.nowMs(), f.mask(), h, f.rng());
    }

    @Override
    public long[] hashes() {
        return hashes.clone();
    }

    public long hash(int category) {
        return hashes[category];
    }

    /** The categories whose hashes differ from {@code other}'s, as a mask. */
    public int differingCategories(DigestState other) {
        int mask = 0;
        for (int c = 0; c < DigestFrame.CATEGORIES; c++) {
            if (hashes[c] != other.hashes[c]) {
                mask |= 1 << c;
            }
        }
        return mask;
    }

    @Override
    public boolean equals(Object o) {
        return o instanceof DigestState s
                && tick == s.tick
                && nowMs == s.nowMs
                && Arrays.equals(hashes, s.hashes)
                && rng.equals(s.rng);
    }

    @Override
    public int hashCode() {
        return Long.hashCode(tick) * 31 + Arrays.hashCode(hashes);
    }
}
