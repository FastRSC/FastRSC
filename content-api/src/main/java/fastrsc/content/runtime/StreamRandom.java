package fastrsc.content.runtime;

import fastrsc.server.rng.Stream;
import java.util.Random;

/**
 * A {@code java.util.Random} whose {@code next(bits)} is a stream's, as the reference's shared generator
 * takes the stream its thread resolves (reference util/rng/Rng.java, {@code Dispatch}). Every derived
 * method is {@code Random}'s own algorithm over {@code next}, so {@code nextInt(n)} with its rejection
 * loop, {@code nextBoolean} and {@code nextDouble} keep upstream's distributions and draw counts.
 */
final class StreamRandom extends Random {

    private final transient Stream stream;

    StreamRandom(Stream stream) {
        super(0L);
        this.stream = stream;
    }

    @Override
    protected int next(int bits) {
        return stream.next(bits);
    }
}
