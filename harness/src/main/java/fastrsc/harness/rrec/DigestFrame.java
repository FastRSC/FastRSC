package fastrsc.harness.rrec;

import java.nio.charset.StandardCharsets;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.Comparator;
import java.util.List;

/**
 * One digest: the hashes of the categories that changed since the previous frame, and the RNG streams
 * drawn in its span (record/replay §10.3). INIT's mask holds every category and its span is the boot.
 *
 * @param mask bit {@code c} set when category {@code c} is in {@code hashes}
 * @param hashes one per set bit of {@code mask}, in ascending category order
 * @param rng the span's streams as rows, or summarised per purpose (format 3's TICK_END)
 */
public record DigestFrame(long tick, long nowMs, int mask, long[] hashes, Rng rng) {

    public static final int CATEGORIES = 16;
    /** The category whose entities are the RNG rows (§10.6). */
    public static final int RNG_CATEGORY = 13;

    /** One stream (purpose, owner) and its counter: the draws it has had in all, as of the digest. */
    public record RngRow(String purpose, long owner, long counter) {

        public static final Comparator<RngRow> ORDER =
                Comparator.comparing(RngRow::purpose).thenComparingLong(RngRow::owner);

        public String stream() {
            return purpose + "/" + owner;
        }

        /** Its term of category 13: XXH64 under seed 13 of its canonical bytes, purpose, owner, counter (§10.6). */
        public long term() {
            byte[] p = purpose.getBytes(StandardCharsets.UTF_8);
            byte[] buf = new byte[p.length + 30];
            int n = zigzag(buf, 0, p.length);
            System.arraycopy(p, 0, buf, n, p.length);
            n = zigzag(buf, n + p.length, owner);
            n = zigzag(buf, n, counter);
            return Xxh64.hash(buf, 0, n, RNG_CATEGORY);
        }

        private static int zigzag(byte[] buf, int at, long v) {
            long z = (v << 1) ^ (v >> 63);
            while ((z & ~0x7FL) != 0) {
                buf[at++] = (byte) ((z & 0x7F) | 0x80);
                z >>>= 7;
            }
            buf[at++] = (byte) z;
            return at;
        }
    }

    /**
     * One purpose's streams drawn in a span: how many, and the sum mod 2^64 of their rows' {@link RngRow#term}s. A
     * draw is SipHash of (purpose, owner, counter) under the world's key, so the rows are all there is to the draws; a
     * different set of rows changes the sum as it changes category 13, and the groups' sums add up to category 13.
     */
    public record RngGroup(String purpose, int streams, long sum) {

        public static final Comparator<RngGroup> ORDER = Comparator.comparing(RngGroup::purpose);
    }

    /** The RNG part of a digest. */
    public sealed interface Rng permits Rows, Groups {

        /** One per purpose drawn, in purpose order. */
        List<RngGroup> groups();

        boolean isEmpty();
    }

    /** Every stream drawn, sorted by purpose ({@link String#compareTo}), then owner (signed). */
    public record Rows(List<RngRow> rows) implements Rng {

        public static final Rows NONE = new Rows(List.of());

        public Rows {
            List<RngRow> sorted = new ArrayList<>(rows);
            sorted.sort(RngRow.ORDER);
            rows = List.copyOf(sorted);
        }

        public List<RngGroup> groups() {
            List<RngGroup> out = new ArrayList<>();
            int i = 0;
            while (i < rows.size()) {
                String purpose = rows.get(i).purpose();
                long sum = 0;
                int end = i;
                while (end < rows.size() && rows.get(end).purpose().equals(purpose)) {
                    sum += rows.get(end).term();
                    end++;
                }
                out.add(new RngGroup(purpose, end - i, sum));
                i = end;
            }
            return out;
        }

        public boolean isEmpty() {
            return rows.isEmpty();
        }
    }

    /** The span summarised per purpose: what format 3's TICK_END keeps of the rows. */
    public record Groups(List<RngGroup> groups) implements Rng {

        public Groups {
            List<RngGroup> sorted = new ArrayList<>(groups);
            sorted.sort(RngGroup.ORDER);
            for (int i = 1; i < sorted.size(); i++) {
                if (sorted.get(i).purpose().equals(sorted.get(i - 1).purpose())) {
                    throw new IllegalArgumentException("purpose " + sorted.get(i).purpose() + " twice");
                }
            }
            groups = List.copyOf(sorted);
        }

        public boolean isEmpty() {
            return groups.isEmpty();
        }
    }

    public DigestFrame {
        if (Integer.bitCount(mask & 0xFFFF) != hashes.length || (mask & ~0xFFFF) != 0) {
            throw new IllegalArgumentException("mask " + Integer.toHexString(mask) + " vs " + hashes.length + " hashes");
        }
        hashes = hashes.clone();
        java.util.Objects.requireNonNull(rng, "rng");
    }

    @Override
    public long[] hashes() {
        return hashes.clone();
    }

    /** The hash of category {@code category}, or null when this frame leaves it unchanged. */
    public Long hash(int category) {
        if ((mask & (1 << category)) == 0) {
            return null;
        }
        return hashes[Integer.bitCount(mask & ((1 << category) - 1))];
    }

    /** This frame with its rows summarised per purpose, as format 3's TICK_END keeps them. */
    public DigestFrame grouped() {
        return new DigestFrame(tick, nowMs, mask, hashes, new Groups(rng.groups()));
    }

    @Override
    public boolean equals(Object o) {
        return o instanceof DigestFrame f
                && tick == f.tick
                && nowMs == f.nowMs
                && mask == f.mask
                && Arrays.equals(hashes, f.hashes)
                && rng.equals(f.rng);
    }

    @Override
    public int hashCode() {
        return Long.hashCode(tick) * 31 + Arrays.hashCode(hashes);
    }

    @Override
    public String toString() {
        return "DigestFrame[tick=" + tick + ", nowMs=" + nowMs + ", mask=" + Integer.toHexString(mask)
                + ", hashes=" + hashes.length + ", rng=" + switch (rng) {
                    case Rows r -> r.rows().size() + " rows]";
                    case Groups g -> g.groups().size() + " purposes]";
                };
    }
}
