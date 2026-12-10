package fastrsc.world;

import java.util.Arrays;

/**
 * A map from {@code long} keys to values, open addressing with linear probing, no boxing. Iterated only by slot
 * ({@link #slots}, {@link #at}), in an order its insertions decide, which the game's code never does, so there its
 * layout decides nothing. One thread.
 */
public final class LongMap<V> {

    private long[] keys;
    private Object[] values;
    private int size;
    private int mask;

    public LongMap() {
        this(16);
    }

    public LongMap(int expected) {
        int capacity = Integer.highestOneBit(Math.max(4, expected * 2 - 1)) << 1;
        keys = new long[capacity];
        values = new Object[capacity];
        mask = capacity - 1;
    }

    public int size() {
        return size;
    }

    private int slot(long key) {
        long h = key * 0x9E3779B97F4A7C15L;
        return (int) (h ^ (h >>> 32)) & mask;
    }

    @SuppressWarnings("unchecked")
    public V get(long key) {
        for (int i = slot(key); ; i = (i + 1) & mask) {
            Object v = values[i];
            if (v == null) {
                return null;
            }
            if (keys[i] == key) {
                return (V) v;
            }
        }
    }

    /** Maps {@code key} to {@code value}, which is not null; the value it replaced, or null. */
    @SuppressWarnings("unchecked")
    public V put(long key, V value) {
        if (value == null) {
            throw new IllegalArgumentException("null value for " + key);
        }
        for (int i = slot(key); ; i = (i + 1) & mask) {
            Object v = values[i];
            if (v == null) {
                keys[i] = key;
                values[i] = value;
                if (++size * 2 > keys.length) {
                    grow();
                }
                return null;
            }
            if (keys[i] == key) {
                values[i] = value;
                return (V) v;
            }
        }
    }

    /** Removes {@code key}; the value it had, or null. */
    @SuppressWarnings("unchecked")
    public V remove(long key) {
        int i = slot(key);
        for (; ; i = (i + 1) & mask) {
            Object v = values[i];
            if (v == null) {
                return null;
            }
            if (keys[i] == key) {
                break;
            }
        }
        V was = (V) values[i];
        // Backward-shift deletion: every entry after the hole that probed past it moves into it.
        for (int j = (i + 1) & mask; values[j] != null; j = (j + 1) & mask) {
            int home = slot(keys[j]);
            if (((j - home) & mask) >= ((j - i) & mask)) {
                keys[i] = keys[j];
                values[i] = values[j];
                i = j;
            }
        }
        values[i] = null;
        size--;
        return was;
    }

    /** The slots to iterate. */
    public int slots() {
        return values.length;
    }

    /** The value in {@code slot}; null for an empty one. */
    @SuppressWarnings("unchecked")
    public V at(int slot) {
        return (V) values[slot];
    }

    /** The key in {@code slot}, of a slot whose value is not null. */
    public long keyAt(int slot) {
        return keys[slot];
    }

    public void clear() {
        Arrays.fill(values, null);
        size = 0;
    }

    private void grow() {
        long[] k = keys;
        Object[] v = values;
        keys = new long[k.length * 2];
        values = new Object[v.length * 2];
        mask = keys.length - 1;
        for (int i = 0; i < k.length; i++) {
            if (v[i] != null) {
                for (int j = slot(k[i]); ; j = (j + 1) & mask) {
                    if (values[j] == null) {
                        keys[j] = k[i];
                        values[j] = v[i];
                        break;
                    }
                }
            }
        }
    }
}
