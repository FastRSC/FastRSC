package fastrsc.server.rng;

/**
 * SipHash-2-4 (Aumasson and Bernstein, 2012): two compression rounds per 8-byte block, four
 * finalization rounds, a 64-bit output, under a key of two 64-bit words (the little-endian reading of
 * the 16 key bytes).
 */
public final class SipHash {

    private SipHash() {}

    /** SipHash-2-4 of {@code m[off, off + len)} under ({@code k0}, {@code k1}). */
    public static long hash(long k0, long k1, byte[] m, int off, int len) {
        State s = new State(k0, k1);
        int end = off + (len & ~7);
        for (int i = off; i < end; i += 8) {
            s.block(le64(m, i));
        }
        long last = (long) len << 56;
        for (int i = 0; i < (len & 7); i++) {
            last |= (m[end + i] & 0xFFL) << (8 * i);
        }
        return s.finish(last);
    }

    static long le64(byte[] m, int i) {
        long v = 0;
        for (int j = 7; j >= 0; j--) {
            v = v << 8 | (m[i + j] & 0xFFL);
        }
        return v;
    }

    /** The four state words, after the key and the whole blocks absorbed so far. */
    static final class State {
        long v0;
        long v1;
        long v2;
        long v3;

        State(long k0, long k1) {
            v0 = 0x736f6d6570736575L ^ k0;
            v1 = 0x646f72616e646f6dL ^ k1;
            v2 = 0x6c7967656e657261L ^ k0;
            v3 = 0x7465646279746573L ^ k1;
        }

        void set(State from) {
            v0 = from.v0;
            v1 = from.v1;
            v2 = from.v2;
            v3 = from.v3;
        }

        void block(long m) {
            v3 ^= m;
            round();
            round();
            v0 ^= m;
        }

        /** Absorbs the last block (the tail bytes, and the length mod 256 in the top byte), then finalizes. */
        long finish(long last) {
            block(last);
            v2 ^= 0xFF;
            round();
            round();
            round();
            round();
            return v0 ^ v1 ^ v2 ^ v3;
        }

        private void round() {
            v0 += v1;
            v1 = Long.rotateLeft(v1, 13);
            v1 ^= v0;
            v0 = Long.rotateLeft(v0, 32);
            v2 += v3;
            v3 = Long.rotateLeft(v3, 16);
            v3 ^= v2;
            v0 += v3;
            v3 = Long.rotateLeft(v3, 21);
            v3 ^= v0;
            v2 += v1;
            v1 = Long.rotateLeft(v1, 17);
            v1 ^= v2;
            v2 = Long.rotateLeft(v2, 32);
        }
    }
}
