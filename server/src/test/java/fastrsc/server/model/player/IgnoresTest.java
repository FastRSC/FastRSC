package fastrsc.server.model.player;

import static org.junit.jupiter.api.Assertions.assertEquals;

import java.util.ArrayList;
import java.util.List;
import java.util.SplittableRandom;
import org.junit.jupiter.api.Test;

/**
 * The ignore list ({@code Social.ignoreList}) as a list of the hashes in the order added, a hash twice when ignored
 * twice: its order, its contents and whether it holds a hash are an {@code ArrayList}'s after every change the server
 * makes (an add, a remove by hash, a rename's swap, a login's load) and any other.
 */
class IgnoresTest {

    @Test
    void every_answer_is_an_array_lists() {
        SplittableRandom r = new SplittableRandom(6);
        for (int round = 0; round < 300; round++) {
            Ignores ignores = new Ignores();
            List<Long> list = new ArrayList<>();
            // Few distinct hashes, so repeats and removals of present ones are common; negative ones too.
            long[] pool = new long[1 + r.nextInt(40)];
            for (int i = 0; i < pool.length; i++) {
                pool[i] = r.nextLong() >> r.nextInt(64);
            }
            for (int step = 0; step < 400; step++) {
                long h = pool[r.nextInt(pool.length)];
                switch (r.nextInt(8)) {
                    case 0, 1, 2 -> {
                        ignores.add(h);
                        list.add(h);
                    }
                    case 3 -> assertEquals(list.remove(Long.valueOf(h)), ignores.remove(Long.valueOf(h)));
                    case 4 -> {
                        if (!list.isEmpty()) {
                            int i = r.nextInt(list.size());
                            assertEquals(list.remove(i), ignores.remove(i));
                        }
                    }
                    case 5 -> {
                        if (!list.isEmpty()) {
                            int i = r.nextInt(list.size());
                            assertEquals(list.set(i, h), ignores.set(i, h));
                        }
                    }
                    case 6 -> {
                        list.removeIf(x -> x == h);
                        ignores.removeIf(x -> x == h);
                    }
                    default -> {
                        if (r.nextInt(20) == 0) {
                            list.clear();
                            ignores.clear();
                        }
                    }
                }
                assertEquals(list, ignores);
                for (int k = 0; k < 4; k++) {
                    long q = r.nextInt(5) == 0 ? r.nextLong() : pool[r.nextInt(pool.length)];
                    assertEquals(list.contains(q), ignores.contains(q), "round " + round + ", step " + step);
                    assertEquals(list.contains(q), ignores.contains((Object) q));
                }
            }
        }
    }
}
