package fastrsc.content.runtime;

import static org.junit.jupiter.api.Assertions.assertEquals;

import fastrsc.server.rng.Stream;
import fastrsc.server.rng.Streams;
import java.util.Random;
import org.junit.jupiter.api.Test;

/**
 * {@code DataConversions.getRandom()}'s generator: {@code Random}'s own algorithms over the stream's
 * {@code next}, so each value and each draw count is the stream's own method's.
 */
class StreamRandomTest {

    private static Stream stream() {
        return Streams.seeded(7).stream("plugin:test", 42);
    }

    @Test
    void nextIntMatchesTheStreamsIncludingItsRejectionLoop() {
        Stream direct = stream();
        Stream under = stream();
        Random r = new StreamRandom(under);
        int[] bounds = {1, 2, 3, 4, 5, 9, 14, 20, 25, 64, 1000, (1 << 30) + 1, Integer.MAX_VALUE};
        for (int i = 0; i < 2000; i++) {
            int bound = bounds[i % bounds.length];
            assertEquals(direct.nextInt(bound), r.nextInt(bound), "draw " + i + " bound " + bound);
        }
        assertEquals(direct.counter(), under.counter());
    }

    @Test
    void nextBooleanAndNextDoubleMatchTheStreams() {
        Stream direct = stream();
        Stream under = stream();
        Random r = new StreamRandom(under);
        for (int i = 0; i < 500; i++) {
            assertEquals(direct.nextBoolean(), r.nextBoolean());
            assertEquals(direct.nextDouble(), r.nextDouble());
        }
        assertEquals(direct.counter(), under.counter());
    }

    @Test
    void makingTheGeneratorDrawsNothing() {
        Stream s = stream();
        new StreamRandom(s);
        assertEquals(0, s.counter());
    }
}
