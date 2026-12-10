package fastrsc.map;

import static org.junit.jupiter.api.Assertions.assertEquals;

import java.util.HashMap;
import java.util.Map;
import java.util.Random;
import org.junit.jupiter.api.Test;

class LongLongMapTest {

    @Test
    void holdsWhatAMapOfTheSameAddsAndTogglesHolds() {
        Random r = new Random(3);
        LongLongMap map = new LongLongMap();
        Map<Long, Long> want = new HashMap<>();
        for (int step = 0; step < 200_000; step++) {
            // Few keys, close together, so the probes run into each other and deletions shift them back.
            long key = r.nextInt(300) * (r.nextBoolean() ? 1L : 1L << 32);
            if (r.nextBoolean()) {
                long by = r.nextInt(3) - 1;
                long now = want.getOrDefault(key, 0L) + by;
                if (now == 0) {
                    want.remove(key);
                } else {
                    want.put(key, now);
                }
                assertEquals(now, map.add(key, by), "the sum at " + key);
            } else {
                boolean held = want.remove(key) != null;
                if (!held) {
                    want.put(key, (long) step);
                }
                assertEquals(held, map.toggle(key, step), "whether " + key + " was held");
            }
            if (step % 1_000 == 999) {
                same(want, map);
                map.clear();
                want.clear();
            }
        }
        same(want, map);
    }

    private static void same(Map<Long, Long> want, LongLongMap map) {
        assertEquals(want.size(), map.size(), "the size");
        Map<Long, Long> got = new HashMap<>();
        for (int i = 0; i < map.slots(); i++) {
            if (map.used(i)) {
                got.put(map.keyAt(i), map.valueAt(i));
            }
        }
        assertEquals(want, got, "what it holds");
        for (Map.Entry<Long, Long> e : want.entrySet()) {
            assertEquals(e.getValue(), map.get(e.getKey(), -9), "the value at " + e.getKey());
        }
    }
}
