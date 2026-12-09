package fastrsc.server.view;

import java.util.Arrays;
import java.util.Iterator;
import java.util.NoSuchElementException;

/**
 * The scenery, the boundaries or the ground items a client has been told of, upstream's {@code localObjects},
 * {@code localWallObjects} and {@code localGroundItems}, each a {@code LinkedHashSet} (Player.java:127-129): one entry per
 * entity, in the order each was added, a removed one gone from its place and one added again at the end.
 * {@code GameObject} overrides {@code equals} but not {@code hashCode} (GameObject.java:167-176), and {@code GroundItem}
 * neither, its {@code equals(Entity)} an overload (GroundItem.java:85-93), so the set finds an entity by its identity
 * hash: membership here is by identity, in an open-addressing table of each entry's position in the order.
 * Game thread.
 */
final class LocalSet<T> implements Iterable<T> {

    private static final int MIN_ORDER = 16;
    private static final int MIN_TABLE = 32;

    private Object[] order = new Object[MIN_ORDER];
    private int size;
    private boolean dropped;
    /**
     * Each entry's position in {@link #order} plus one, by the entry's identity hash, 0 for an empty slot: a power of two
     * that the entries fill at most two thirds of. The entry itself is the one at that position.
     */
    private int[] table = new int[MIN_TABLE];
    private int entries;
    /** Entries added and removed so far. */
    long writes;
    /** Beside each entry of {@link #order}, the tag it was {@link #add(Object, long) added} with; null until one is. */
    private int[] tags;

    /** The places the order has, the entries and those {@link #remove removed} since the last {@link #compact}. */
    int size() {
        return size;
    }

    /** The entries, without the places removals left. */
    int count() {
        return entries;
    }

    /** The entry at {@code i}; null for one {@link #remove removed} since the last {@link #compact}. */
    @SuppressWarnings("unchecked")
    T get(int i) {
        return (T) order[i];
    }

    private static int slot(Object o, int mask) {
        return slotOf(System.identityHashCode(o), mask);
    }

    /** The home slot of an entry whose identity hash is {@code id}. */
    private static int slotOf(int id, int mask) {
        int h = id * 0x9E3779B9;
        return (h ^ (h >>> 16)) & mask;
    }

    /** {@code o}'s slot, or the empty slot where it would go. */
    private int find(Object o) {
        return find(o, System.identityHashCode(o));
    }

    /** {@link #find} for {@code o}, whose identity hash is {@code id}. */
    private int find(Object o, int id) {
        int mask = table.length - 1;
        for (int s = slotOf(id, mask); ; s = (s + 1) & mask) {
            int at = table[s];
            if (at == 0 || order[at - 1] == o) {
                return s;
            }
        }
    }

    boolean contains(T o) {
        return table[find(o)] != 0;
    }

    /** The position of {@code o}'s entry; -1 for none. */
    int positionOf(T o) {
        return table[find(o)] - 1;
    }

    /** {@link #positionOf} for {@code o}, whose identity hash is {@code id}, without reading {@code o}. */
    int positionOf(T o, int id) {
        return table[find(o, id)] - 1;
    }

    /** Room for {@code more} {@link #add adds} without growing: a table and an order grown once, not at each doubling. */
    void reserve(int more) {
        int length = table.length;
        while ((entries + more) * 3 > length * 2) {
            length *= 2;
        }
        if (length != table.length) {
            rehash(length);
        }
        if (size + more > order.length) {
            order = Arrays.copyOf(order, Math.max(order.length * 2, size + more));
        }
    }

    /** The tag the entry at {@code i} was {@link #add(Object, long) added} with. */
    int tag(int i) {
        return tags[i];
    }

    /** {@link #add(Object)}, with {@code tag} kept beside the entry: a set's entries are added all with tags or all without. */
    void add(T o, int tag) {
        add(o);
        if (tags == null || tags.length < order.length) {
            tags = tags == null ? new int[order.length] : Arrays.copyOf(tags, order.length);
        }
        tags[size - 1] = tag;
    }

    /** Adds {@code o}, which is not here, at the end, after any places {@link #remove} left. */
    void add(T o) {
        if ((entries + 1) * 3 > table.length * 2) {
            rehash(table.length * 2);
        }
        int s = find(o);
        if (table[s] != 0) {
            throw new IllegalStateException(o + " is in view already");
        }
        if (size == order.length) {
            order = Arrays.copyOf(order, size * 2);
        }
        order[size] = o;
        table[s] = ++size;
        entries++;
        writes++;
    }

    private void rehash(int length) {
        int[] old = table;
        table = new int[length];
        int mask = length - 1;
        for (int at : old) {
            if (at != 0) {
                int s = slot(order[at - 1], mask);
                while (table[s] != 0) {
                    s = (s + 1) & mask;
                }
                table[s] = at;
            }
        }
    }

    /**
     * Removes the entry at {@code i} at once; its place stays empty, and the others where they are, until
     * {@link #compact}.
     */
    void remove(int i) {
        Object o = order[i];
        if (o == null) {
            throw new IllegalStateException("no entry at " + i);
        }
        int mask = table.length - 1;
        int hole = find(o);
        // Backward-shift deletion: every entry after the hole that probed past it moves into it.
        for (int j = (hole + 1) & mask; table[j] != 0; j = (j + 1) & mask) {
            int home = slot(order[table[j] - 1], mask);
            if (((j - home) & mask) >= ((j - hole) & mask)) {
                table[hole] = table[j];
                hole = j;
            }
        }
        table[hole] = 0;
        order[i] = null;
        entries--;
        dropped = true;
        writes++;
    }

    /**
     * {@link #compact} once the places {@link #remove} left outnumber the entries, or 32: each entry moved costs a lookup,
     * so a pass's few removals leave their places, which the walks pass over and positions do not depend on.
     */
    void tidy() {
        if (size - entries > Math.max(32, entries)) {
            compact();
        }
    }

    /**
     * Closes up the places {@link #remove} left, the entries' order kept; then gives back what a view that held many more
     * entries than it does now grew to.
     */
    void compact() {
        if (!dropped) {
            return;
        }
        int w = 0;
        for (int r = 0; r < size; r++) {
            Object o = order[r];
            if (o == null) {
                continue;
            }
            if (w != r) {
                // Found while it is still at r: every slot names a position holding its own entry.
                table[find(o)] = w + 1;
                order[w] = o;
                if (tags != null) {
                    tags[w] = tags[r];
                }
            }
            w++;
        }
        Arrays.fill(order, w, size, null);
        size = w;
        dropped = false;
        if (order.length > MIN_ORDER && size * 4 < order.length) {
            order = Arrays.copyOf(order, Math.max(MIN_ORDER, size * 2));
            if (tags != null) {
                tags = Arrays.copyOf(tags, order.length);
            }
        }
        if (table.length > MIN_TABLE && entries * 6 < table.length) {
            int length = MIN_TABLE;
            while (entries * 3 > length) {
                length *= 2;
            }
            rehash(length);
        }
    }

    @Override
    public Iterator<T> iterator() {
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
            @SuppressWarnings("unchecked")
            public T next() {
                if (!hasNext()) {
                    throw new NoSuchElementException();
                }
                return (T) order[next++];
            }
        };
    }
}
