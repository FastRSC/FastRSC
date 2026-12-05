package fastrsc.server.social;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertSame;

import fastrsc.server.model.player.Player;
import java.util.ArrayList;
import java.util.List;
import java.util.Random;
import org.junit.jupiter.api.Test;

/** The friend index against the walk of the world list that tests each player's friends. */
class FriendIndexTest {

    /** Hashes from a small pool, so lists share friends and players come back under a hash they had. */
    private static final int HASHES = 60;

    private static long hash(int k) {
        return k == 0 ? Long.MIN_VALUE : 37L * 37 * 37 * k + k;
    }

    private static List<Player> walk(Player[] slots) {
        List<Player> out = new ArrayList<>();
        for (Player p : slots) {
            if (p != null) {
                out.add(p);
            }
        }
        return out;
    }

    /**
     * Players join at the lowest free index and leave; those in the list add and drop friends, and a player not in the
     * list changes its friends before it joins; after every step each hash's listers are the walk's players that list it,
     * in index order.
     */
    @Test
    void the_listers_are_the_walk_filtered_by_friends() {
        Random r = new Random(7);
        FriendIndex<Player> index = new FriendIndex<>();
        Player[] slots = new Player[64];
        int made = 0;
        for (int step = 0; step < 40_000; step++) {
            int op = r.nextInt(10);
            if (op < 2) {
                int at = 0;
                while (at < slots.length && slots[at] != null) {
                    at++;
                }
                if (at == slots.length) {
                    continue;
                }
                Player p = new Player("p" + made, hash(1 + r.nextInt(HASHES - 1)) * 1000 + made++, 18, 14);
                for (int f = r.nextInt(6); f > 0; f--) {
                    p.friends.put(hash(r.nextInt(HASHES)), "f");
                }
                p.index = at;
                slots[at] = p;
                index.entered(p, p.index, p.friends.keySet());
            } else if (op < 4) {
                int at = r.nextInt(slots.length);
                if (slots[at] != null) {
                    Player p = slots[at];
                    slots[at] = null;
                    index.left(p, p.index, p.friends.keySet());
                    // A player that has left changes nothing the index holds.
                    long h = hash(r.nextInt(HASHES));
                    if (p.friends.put(h, "late") == null) {
                        index.added(p, p.index, h);
                    }
                }
            } else {
                int at = r.nextInt(slots.length);
                Player p = slots[at];
                if (p == null) {
                    continue;
                }
                long h = hash(r.nextInt(HASHES));
                if (r.nextBoolean()) {
                    if (p.friends.put(h, "f") == null) {
                        index.added(p, p.index, h);
                    }
                } else if (p.friends.remove(h) != null) {
                    index.removed(p, p.index, h);
                }
            }
            List<Player> list = walk(slots);
            assertEquals(list.size(), index.count());
            for (int k = 0; k < HASHES; k++) {
                long h = hash(k);
                FriendIndex.Listers<Player> l = index.of(h);
                int i = 0;
                for (Player p : list) {
                    if (p.friends.containsKey(h)) {
                        assertSame(p, l.get(i++), "step " + step + ", hash " + k);
                    }
                }
                assertEquals(i, l.size(), "step " + step + ", hash " + k);
            }
        }
    }
}
