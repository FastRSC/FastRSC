package fastrsc.web.map;

import java.security.SecureRandom;

/**
 * The public map's ids for players, one per login shared by every public viewer, so a world's public frame is encoded
 * once. An id is never given out twice and says nothing of the player's index, name or account; a player is given a
 * new one at each login and keeps it until it logs out ({@link ScopedPool}).
 *
 * <p>An id is a block's number and a place in the block: the block's first number drawn at random, the place a
 * permutation, secret to the service, of how many ids the block gave out before. So ids look drawn at random, and the
 * ids a frame's full records name, in order, take two or three bytes each after the first; a row a viewer already holds
 * is named by its rank among them, not its id. Ids are from 1 below 2^51, which a browser holds exactly. Thread-safe.
 */
final class PublicIds {

    private static final int PLACE_HALF = 10;
    private static final int PLACE_BITS = 2 * PLACE_HALF;
    private static final SecureRandom RANDOM = new SecureRandom();

    private final long[] roundKeys = new long[4];
    private long block;
    private int given;

    PublicIds() {
        for (int i = 0; i < roundKeys.length; i++) {
            roundKeys[i] = RANDOM.nextLong();
        }
        block = RANDOM.nextLong(1, 1L << 30);
    }

    /** What a service started after this one needs to go on giving ids none of this one's repeats. */
    record State(long[] roundKeys, long block, int given) {}

    synchronized State state() {
        return new State(roundKeys.clone(), block, given);
    }

    /** Goes on from {@code s}, as the service that saved it would have. */
    synchronized void restore(State s) {
        if (s.roundKeys() == null
                || s.roundKeys().length != roundKeys.length
                || s.block() < 1
                || s.block() >= 1L << 31
                || s.given() < 0
                || s.given() > 1 << PLACE_BITS) {
            throw new IllegalArgumentException("not a public id state");
        }
        System.arraycopy(s.roundKeys(), 0, roundKeys, 0, roundKeys.length);
        block = s.block();
        given = s.given();
    }

    /** An id never given out before. */
    synchronized long next() {
        if (given == 1 << PLACE_BITS) {
            block++;
            given = 0;
        }
        return block << PLACE_BITS | permute(given++);
    }

    /** A four-round Feistel permutation of the {@link #PLACE_BITS}-bit numbers. */
    private long permute(long x) {
        long mask = (1L << PLACE_HALF) - 1;
        long l = (x >>> PLACE_HALF) & mask;
        long r = x & mask;
        for (long k : roundKeys) {
            long t = l ^ (mix(r ^ k) & mask);
            l = r;
            r = t;
        }
        return l << PLACE_HALF | r;
    }

    private static long mix(long z) {
        z = (z ^ (z >>> 30)) * 0xbf58476d1ce4e5b9L;
        z = (z ^ (z >>> 27)) * 0x94d049bb133111ebL;
        return z ^ (z >>> 31);
    }
}
