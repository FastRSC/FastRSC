package fastrsc.server.model.player;

import static org.junit.jupiter.api.Assertions.assertEquals;

import java.util.ArrayList;
import java.util.Collections;
import java.util.List;
import java.util.Random;
import java.util.concurrent.ConcurrentHashMap;
import org.junit.jupiter.api.Test;

/** The model against the JDK's own map, put into one key at a time from one thread. */
class ConcurrentHashOrderTest {

    private static void agrees(List<Integer> keys) {
        ConcurrentHashMap<Integer, Integer> map = new ConcurrentHashMap<>();
        ConcurrentHashOrder order = new ConcurrentHashOrder();
        for (int k : keys) {
            map.put(k, 0);
            order.putNew(k);
            assertEquals(new ArrayList<>(map.keySet()), order.order(), "after " + k + " in " + keys);
        }
    }

    @Test
    void every_shuffle_of_the_quest_ids_iterates_as_the_jdk_map_does() {
        Random r = new Random(1);
        for (int trial = 0; trial < 500; trial++) {
            List<Integer> keys = new ArrayList<>();
            for (int i = -1; i < 70; i++) {
                keys.add(i);
            }
            Collections.shuffle(keys, r);
            agrees(keys.subList(0, 1 + r.nextInt(keys.size())));
        }
    }

    @Test
    void colliding_keys_split_with_the_last_run_kept_and_the_rest_reversed() {
        agrees(List.of(0, 16, 32, 48, 1, 17, 33, 49, 2, 18, 34, 50, 3, 19, 35, 51, 4, 20, 36, 52, 5, 21, 37, 53, 64, 80));
    }
}
