package fastrsc.server.model;

import fastrsc.server.rng.Purpose;
import fastrsc.server.rng.Streams;

/**
 * The order players are processed in each tick: a Fisher-Yates over every one of the 2,000 slots,
 * whatever the player count ({@code PidShuffler.java:14-28}), from the world's {@code pid-shuffle}
 * stream.
 */
public final class PidOrder {

    /** {@code EntityList.DEFAULT_CAPACITY}. */
    public static final int SLOTS = 2000;

    private final int[] order = new int[SLOTS];

    /** {@code PidShuffler.init}: the identity, then a shuffle. */
    public void init(Streams streams) {
        for (int i = 0; i < SLOTS; i++) {
            order[i] = i;
        }
        shuffle(streams);
    }

    public void shuffle(Streams streams) {
        var random = streams.stream(Purpose.PID_SHUFFLE, 0);
        for (int i = order.length; i > 1; i--) {
            int j = random.nextInt(i);
            int t = order[i - 1];
            order[i - 1] = order[j];
            order[j] = t;
        }
    }

    public int[] order() {
        return order;
    }
}
