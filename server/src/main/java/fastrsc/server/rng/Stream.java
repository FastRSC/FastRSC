package fastrsc.server.rng;

import java.nio.charset.StandardCharsets;

/**
 * One stream (purpose, owner) of a world: draw {@code i} is
 * {@code SipHash-2-4(K, utf8(purpose) || 0x00 || be64(owner) || be64(i))}, and its only state is the
 * draw counter. The derived methods are the algorithms {@code java.util.Random} specifies over
 * {@link #next}, with the same number of {@code next} calls each, so a site keeps upstream's
 * distribution and its draw count (rng-streams §2). Game thread only.
 */
public final class Stream {

    private final Streams set;
    /** The set's key generation this stream was made under ({@link Streams#seed} starts a new one). */
    private final int generation;
    private final String purpose;
    private final long owner;
    private final SipHash.State base;
    private final SipHash.State work;
    /** The prefix bytes past its last whole block, little-endian in the low bytes. */
    private final long prefixTail;
    private final int prefixRest;
    /** The message length mod 256 in the top byte, as SipHash's last block carries it. */
    private final long lengthByte;
    private long counter;
    /** The digest span this stream was last listed in ({@link Streams#drawn}). */
    int epoch = -1;

    Stream(Streams set, int generation, String purpose, long owner, long k0, long k1) {
        this.set = set;
        this.generation = generation;
        this.purpose = purpose;
        this.owner = owner;
        byte[] name = purpose.getBytes(StandardCharsets.UTF_8);
        byte[] prefix = new byte[name.length + 9];
        System.arraycopy(name, 0, prefix, 0, name.length);
        for (int i = 0; i < 8; i++) {
            prefix[name.length + 1 + i] = (byte) (owner >>> (56 - 8 * i));
        }
        base = new SipHash.State(k0, k1);
        work = new SipHash.State(k0, k1);
        int whole = prefix.length & ~7;
        for (int i = 0; i < whole; i += 8) {
            base.block(SipHash.le64(prefix, i));
        }
        prefixRest = prefix.length - whole;
        long tail = 0;
        for (int i = 0; i < prefixRest; i++) {
            tail |= (prefix[whole + i] & 0xFFL) << (8 * i);
        }
        prefixTail = tail;
        lengthByte = (long) (prefix.length + 8) << 56;
    }

    /** Draw {@code i} of this stream. */
    long value(long i) {
        long counterBytes = Long.reverseBytes(i);
        work.set(base);
        work.block(prefixTail | counterBytes << (8 * prefixRest));
        long tail = prefixRest == 0 ? 0 : counterBytes >>> (8 * (8 - prefixRest));
        return work.finish(tail | lengthByte);
    }

    /** The top {@code bits} of the next draw: {@code java.util.Random.next}. */
    public int next(int bits) {
        long i = counter++;
        set.drawn(this);
        return (int) (value(i) >>> (64 - bits));
    }

    public int nextInt() {
        return next(32);
    }

    /** {@code java.util.Random.nextInt(int)}, its rejection loop included. */
    public int nextInt(int bound) {
        if (bound <= 0) {
            throw new IllegalArgumentException("bound must be positive");
        }
        int r = next(31);
        int m = bound - 1;
        if ((bound & m) == 0) {
            return (int) ((bound * (long) r) >> 31);
        }
        for (int u = r; u - (r = u % bound) + m < 0; u = next(31)) {
            // rejected: draw again
        }
        return r;
    }

    public double nextDouble() {
        return (((long) next(26) << 27) + next(27)) * 0x1.0p-53;
    }

    public boolean nextBoolean() {
        return next(1) != 0;
    }

    public String purpose() {
        return purpose;
    }

    public long owner() {
        return owner;
    }

    /** Draws so far: the counter of the next draw. */
    public long counter() {
        return counter;
    }

    /** Whether this stream belongs to the set's current key. */
    public boolean current() {
        return set.generation() == generation;
    }
}
