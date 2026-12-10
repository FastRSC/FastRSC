package fastrsc.server.model;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertNull;
import static org.junit.jupiter.api.Assertions.assertSame;

import fastrsc.server.model.player.Player;
import fastrsc.world.LongMap;
import java.util.ArrayList;
import java.util.HashMap;
import java.util.List;
import java.util.Map;
import java.util.Random;
import org.junit.jupiter.api.Test;

/** The players by hash against the world list's first match, and the map under them against a {@code HashMap}. */
class PlayersByHashTest {

    /** Lookups answer as the list's first player with the hash, through players that share one and leave in any order. */
    @Test
    void players_by_hash_answer_as_the_first_in_the_list() {
        Random r = new Random(11);
        List<Player> list = new ArrayList<>();
        PlayersByHash byHash = new PlayersByHash(list);
        for (int step = 0; step < 20_000; step++) {
            if (list.isEmpty() || r.nextInt(3) > 0 && list.size() < 40) {
                // Mostly fresh hashes; now and then one already in the list.
                long h = r.nextInt(8) == 0 && !list.isEmpty() ? list.get(r.nextInt(list.size())).usernameHash : r.nextInt(50);
                Player p = new Player("p", h, 18, 14);
                list.add(p);
                byHash.added(p);
            } else {
                Player p = list.remove(r.nextInt(list.size()));
                byHash.removed(p);
            }
            for (long h = 0; h < 50; h++) {
                Player first = null;
                for (Player p : list) {
                    if (p.usernameHash == h) {
                        first = p;
                        break;
                    }
                }
                assertSame(first, byHash.get(h), "step " + step + ", hash " + h);
            }
        }
    }

    /**
     * A lookup by index order answers as the first player with the hash among the same players by server index, each
     * joining at the lowest free index as the server deals them, through players that share a hash and leave in any order.
     */
    @Test
    void the_first_by_index_answers_as_a_scan_of_the_players_by_index() {
        Random r = new Random(12);
        List<Player> list = new ArrayList<>();
        Player[] slots = new Player[64];
        PlayersByHash byHash = new PlayersByHash(list);
        for (int step = 0; step < 20_000; step++) {
            if (list.isEmpty() || r.nextInt(3) > 0 && list.size() < 40) {
                long h = r.nextInt(8) == 0 && !list.isEmpty() ? list.get(r.nextInt(list.size())).usernameHash : r.nextInt(50);
                Player p = new Player("p", h, 18, 14);
                int index = 0;
                while (slots[index] != null) {
                    index++;
                }
                p.index = index;
                slots[index] = p;
                list.add(p);
                byHash.added(p);
            } else {
                Player p = list.remove(r.nextInt(list.size()));
                slots[p.index] = null;
                byHash.removed(p);
            }
            List<Player> byIndex = new ArrayList<>();
            for (Player p : slots) {
                if (p != null) {
                    byIndex.add(p);
                }
            }
            for (long h = 0; h < 50; h++) {
                Player first = null;
                for (Player p : byIndex) {
                    if (p.usernameHash == h) {
                        first = p;
                        break;
                    }
                }
                assertSame(first, byHash.firstByIndex(h, byIndex), "step " + step + ", hash " + h);
            }
        }
    }

    @Test
    void the_long_map_agrees_with_a_hash_map() {
        Random r = new Random(3);
        LongMap<Long> map = new LongMap<>(4);
        Map<Long, Long> model = new HashMap<>();
        for (int step = 0; step < 200_000; step++) {
            // Keys that collide in the low bits as base-37 hashes do, and the extremes.
            long k = switch (r.nextInt(4)) {
                case 0 -> r.nextInt(300) * 1024L;
                case 1 -> Long.MIN_VALUE + r.nextInt(3);
                default -> r.nextInt(500);
            };
            int op = r.nextInt(3);
            if (op == 0) {
                assertEquals(model.put(k, (long) step), map.put(k, (long) step));
            } else if (op == 1) {
                assertEquals(model.remove(k), map.remove(k));
            } else {
                assertEquals(model.get(k), map.get(k));
            }
            assertEquals(model.size(), map.size());
        }
        for (Map.Entry<Long, Long> e : model.entrySet()) {
            assertEquals(e.getValue(), map.get(e.getKey()));
        }
        map.clear();
        assertNull(map.get(0));
    }
}
