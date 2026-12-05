package fastrsc.server.feed;

import static org.junit.jupiter.api.Assertions.assertArrayEquals;

import java.util.SplittableRandom;
import java.util.TreeSet;
import org.junit.jupiter.api.Test;

/** A line's readers as the feed hands them over: each index it was sent to once, ascending, whatever the order sent. */
class FeedHeardTest {

    @Test
    void the_readers_are_each_index_sent_to_once_ascending() {
        SplittableRandom r = new SplittableRandom(3);
        for (int round = 0; round < 2_000; round++) {
            FeedRecorder.Heard heard = new FeedRecorder.Heard();
            TreeSet<Integer> sent = new TreeSet<>();
            int bound = 1 + r.nextInt(r.nextBoolean() ? 70 : 5_000);
            for (int k = r.nextInt(round % 7 == 0 ? 1 : 3_000); k > 0; k--) {
                // A world list in order, or a viewer's own order with repeats.
                int index = r.nextBoolean() ? Math.min(bound - 1, k) : r.nextInt(bound);
                heard.add(index);
                sent.add(index);
            }
            assertArrayEquals(sent.stream().mapToInt(Integer::intValue).toArray(), heard.distinctSorted(), "round " + round);
        }
    }
}
