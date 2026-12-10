package fastrsc.server.view;

import fastrsc.server.model.Npc;
import java.util.Arrays;
import java.util.Iterator;
import java.util.NoSuchElementException;

/**
 * The NPCs a client has been told of, upstream's {@code localNpcs}, a {@code LinkedHashSet<Npc>} (Player.java:126): one
 * entry per NPC, in the order each was added, a removed one gone from its place and one added again at the end. Mob's
 * {@code equals} compares UUIDs but its {@code hashCode} is the identity hash (Mob.java:1265-1278), so membership is by
 * identity, looked up here in an open-addressing table on the identity hash. Game thread.
 */
final class LocalNpcs implements Iterable<Npc> {

    /**
     * The table at its largest, twice the most a view holds (255); it starts small and doubles to stay at most half full,
     * so a probe stays short and a view of a few NPCs does not hold the largest.
     */
    private static final int TABLE = 512;
    private static final int FIRST = 32;

    private Npc[] order = new Npc[16];
    /** Each entry's NPC index, as it was when added. */
    private int[] indexOf = new int[16];
    private int size;
    private boolean dropped;
    private Npc[] keys = new Npc[FIRST];

    int size() {
        return size;
    }

    /** The entry at {@code i}; null for one {@link #remove removed} since the last {@link #compact}. */
    Npc get(int i) {
        return order[i];
    }

    /** The NPC index of the entry at {@code i}, as it was when added. */
    int indexAt(int i) {
        return indexOf[i];
    }

    private static int slot(Npc n, int mask) {
        int h = System.identityHashCode(n) * 0x9E3779B9;
        return (h ^ (h >>> 16)) & mask;
    }

    private int find(Npc n) {
        int mask = keys.length - 1;
        for (int s = slot(n, mask); ; s = (s + 1) & mask) {
            Npc k = keys[s];
            if (k == null || k == n) {
                return s;
            }
        }
    }

    boolean contains(Npc n) {
        return keys[find(n)] == n;
    }

    /** Adds {@code n}, which is not here, at the end. */
    void add(Npc n) {
        compact();
        if (size == 255) {
            throw new IllegalStateException("more than 255 NPCs in view");
        }
        int s = find(n);
        if (keys[s] == n) {
            throw new IllegalStateException("NPC " + n.index + " is in view already");
        }
        if (size == order.length) {
            order = Arrays.copyOf(order, size * 2);
            indexOf = Arrays.copyOf(indexOf, size * 2);
        }
        if ((size + 1) * 2 > keys.length) {
            Npc[] old = keys;
            keys = new Npc[Math.min(TABLE, old.length * 2)];
            for (Npc k : old) {
                if (k != null) {
                    keys[find(k)] = k;
                }
            }
            s = find(n);
        }
        keys[s] = n;
        indexOf[size] = n.index;
        order[size++] = n;
    }

    /**
     * Removes the entry at {@code i} at once; its place stays empty, and the others where they are, until
     * {@link #compact}. A second removal of it fails as the set's iterator fails a second {@code remove}.
     */
    void remove(int i) {
        Npc n = order[i];
        if (n == null) {
            throw new IllegalStateException();
        }
        int hole = find(n);
        int mask = keys.length - 1;
        // Backward-shift deletion: every key after the hole that probed past it moves into it.
        for (int j = (hole + 1) & mask; keys[j] != null; j = (j + 1) & mask) {
            int home = slot(keys[j], mask);
            if (((j - home) & mask) >= ((j - hole) & mask)) {
                keys[hole] = keys[j];
                hole = j;
            }
        }
        keys[hole] = null;
        order[i] = null;
        dropped = true;
    }

    /** Closes up the places {@link #remove} left, the entries' order kept. */
    void compact() {
        if (!dropped) {
            return;
        }
        int w = 0;
        for (int r = 0; r < size; r++) {
            Npc n = order[r];
            if (n == null) {
                continue;
            }
            if (w != r) {
                order[w] = n;
                indexOf[w] = indexOf[r];
            }
            w++;
        }
        Arrays.fill(order, w, size, null);
        size = w;
        dropped = false;
    }

    @Override
    public Iterator<Npc> iterator() {
        return new Iterator<>() {
            private int next;

            @Override
            public boolean hasNext() {
                while (next < size && order[next] == null) {
                    next++;
                }
                return next < size;
            }

            @Override
            public Npc next() {
                if (!hasNext()) {
                    throw new NoSuchElementException();
                }
                return order[next++];
            }
        };
    }
}
