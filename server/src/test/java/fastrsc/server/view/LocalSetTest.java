package fastrsc.server.view;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertThrows;
import static org.junit.jupiter.api.Assertions.assertTrue;

import java.util.ArrayList;
import java.util.Iterator;
import java.util.LinkedHashSet;
import java.util.List;
import java.util.Random;
import org.junit.jupiter.api.Test;

/** The view's scenery and boundary sets against upstream's {@code LinkedHashSet<GameObject>}, as the passes use them. */
class LocalSetTest {

    /** An object with {@code Object}'s identity, as a {@code WorldObject} has. */
    private record Thing(int id) {
        @Override
        public boolean equals(Object o) {
            return this == o;
        }

        @Override
        public int hashCode() {
            return System.identityHashCode(this);
        }
    }

    private static int tag(Thing t) {
        return t.id() << 16 | t.id() * 7;
    }

    private static List<Thing> listed(LocalSet<Thing> local) {
        List<Thing> out = new ArrayList<>();
        local.forEach(out::add);
        return out;
    }

    /**
     * Each round as a pass goes: some entries removed by position, in ascending order as the passes take them, then
     * objects added that are not in it, room reserved for them first in some rounds, the set growing past several tables
     * and shrinking again; order, count, membership and every entry's position agree after each round, and each entry
     * keeps the tag it was added with.
     */
    @Test
    void agrees_with_a_linked_hash_set() {
        Random r = new Random(7);
        List<Thing> pool = new ArrayList<>();
        for (int i = 0; i < 3_000; i++) {
            pool.add(new Thing(i));
        }
        LocalSet<Thing> local = new LocalSet<>();
        LinkedHashSet<Thing> upstream = new LinkedHashSet<>();
        for (int round = 0; round < 20_000; round++) {
            int phase = round / 2_000 % 2;
            Iterator<Thing> it = upstream.iterator();
            int removeOdds = phase == 0 ? 5 : 30;
            for (int i = 0, size = local.size(); i < size; i++) {
                Thing t = local.get(i);
                assertEquals(it.next(), t, "round " + round);
                assertEquals(i, local.positionOf(t), "round " + round);
                assertEquals(tag(t), local.tag(i), "round " + round);
                if (r.nextInt(100) < removeOdds) {
                    local.remove(i);
                    it.remove();
                    assertEquals(-1, local.positionOf(t));
                    assertEquals(-1, local.positionOf(t, System.identityHashCode(t)));
                    int at = i;
                    assertThrows(IllegalStateException.class, () -> local.remove(at));
                }
            }
            assertEquals(false, it.hasNext());
            local.compact();
            assertEquals(new ArrayList<>(upstream), listed(local), "round " + round);
            int adds = r.nextInt(phase == 0 ? 60 : 20);
            if (round % 3 == 0) {
                local.reserve(r.nextInt(2 * adds + 1));
            }
            for (int k = adds; k > 0; k--) {
                Thing t = pool.get(r.nextInt(pool.size()));
                assertEquals(upstream.contains(t), local.contains(t), "round " + round);
                if (upstream.add(t)) {
                    local.add(t, tag(t));
                } else {
                    assertThrows(IllegalStateException.class, () -> local.add(t, tag(t)));
                }
            }
            assertEquals(upstream.size(), local.count());
            assertEquals(upstream.size(), local.size());
            assertEquals(new ArrayList<>(upstream), listed(local), "round " + round);
            int i = 0;
            for (Thing t : upstream) {
                assertEquals(i, local.positionOf(t, System.identityHashCode(t)), "round " + round);
                assertEquals(i++, local.positionOf(t), "round " + round);
            }
            if (round % 100 == 0) {
                for (Thing t : pool) {
                    assertEquals(upstream.contains(t), local.contains(t), "round " + round);
                }
            }
        }
    }

    /**
     * As the passes now leave it, tidied rather than compacted: the places removals left stay until they outnumber the
     * entries or 32, the order and every entry's position agreeing with upstream's set throughout, an entry added after
     * them.
     */
    @Test
    void tidied_it_keeps_the_order_and_positions_with_the_places_removals_left() {
        Random r = new Random(11);
        List<Thing> pool = new ArrayList<>();
        for (int i = 0; i < 2_000; i++) {
            pool.add(new Thing(i));
        }
        LocalSet<Thing> local = new LocalSet<>();
        LinkedHashSet<Thing> upstream = new LinkedHashSet<>();
        boolean heldPlaces = false;
        for (int round = 0; round < 20_000; round++) {
            Iterator<Thing> it = upstream.iterator();
            int removeOdds = round / 2_000 % 2 == 0 ? 3 : 20;
            for (int i = 0, size = local.size(); i < size; i++) {
                Thing t = local.get(i);
                if (t == null) {
                    continue;
                }
                assertEquals(it.next(), t, "round " + round);
                assertEquals(i, local.positionOf(t), "round " + round);
                if (r.nextInt(100) < removeOdds) {
                    local.remove(i);
                    it.remove();
                }
            }
            assertEquals(false, it.hasNext());
            local.tidy();
            assertTrue(local.size() - local.count() <= Math.max(32, local.count()), "round " + round);
            heldPlaces |= local.size() > local.count();
            for (int k = r.nextInt(round / 2_000 % 2 == 0 ? 30 : 8); k > 0; k--) {
                Thing t = pool.get(r.nextInt(pool.size()));
                assertEquals(upstream.contains(t), local.contains(t), "round " + round);
                if (upstream.add(t)) {
                    local.add(t);
                    assertEquals(local.size() - 1, local.positionOf(t), "added after the places left");
                }
            }
            assertEquals(upstream.size(), local.count());
            assertEquals(new ArrayList<>(upstream), listed(local), "round " + round);
        }
        assertTrue(heldPlaces, "some rounds left places");
    }
}
