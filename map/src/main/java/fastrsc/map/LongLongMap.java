package fastrsc.map;

/**
 * A map from {@code long} keys, all but {@link Long#MIN_VALUE}, to {@code long} values: open addressing with linear
 * probing, each slot's key and value side by side, no boxing. Iterated by slot ({@link #slots}, {@link #used},
 * {@link #keyAt}, {@link #valueAt}), in an order its insertions decide. One thread.
 */
final class LongLongMap {

    private static final long EMPTY = Long.MIN_VALUE;

    /** Each slot's key, then its value; {@link #EMPTY} keys a free slot. */
    private long[] table = empty(8);

    private int size;
    private int mask = 7;

    private static long[] empty(int slots) {
        long[] t = new long[slots * 2];
        for (int i = 0; i < t.length; i += 2) {
            t[i] = EMPTY;
        }
        return t;
    }

    int size() {
        return size;
    }

    boolean isEmpty() {
        return size == 0;
    }

    private int slot(long key) {
        long h = key * 0x9E3779B97F4A7C15L;
        return (int) (h ^ (h >>> 32)) & mask;
    }

    private int find(long key) {
        for (int i = slot(key); ; i = (i + 1) & mask) {
            long k = table[i * 2];
            if (k == key) {
                return i;
            }
            if (k == EMPTY) {
                return -1;
            }
        }
    }

    boolean containsKey(long key) {
        return size > 0 && find(key) >= 0;
    }

    /** The value at {@code key}, or {@code absent} for none. */
    long get(long key, long absent) {
        if (size == 0) {
            return absent;
        }
        int i = find(key);
        return i < 0 ? absent : table[i * 2 + 1];
    }

    /** Adds {@code by} to the value at {@code key}, 0 for none, and returns the sum; a sum of 0 removes the key. */
    long add(long key, long by) {
        if (key == EMPTY) {
            throw new IllegalArgumentException("the key " + key);
        }
        for (int i = slot(key); ; i = (i + 1) & mask) {
            long k = table[i * 2];
            if (k == key) {
                long now = table[i * 2 + 1] + by;
                if (now == 0) {
                    removeAt(i);
                } else {
                    table[i * 2 + 1] = now;
                }
                return now;
            }
            if (k == EMPTY) {
                if (by != 0) {
                    put(i, key, by);
                }
                return by;
            }
        }
    }

    /** Maps {@code key} to {@code value}. */
    void put(long key, long value) {
        if (key == EMPTY) {
            throw new IllegalArgumentException("the key " + key);
        }
        for (int i = slot(key); ; i = (i + 1) & mask) {
            long k = table[i * 2];
            if (k == key) {
                table[i * 2 + 1] = value;
                return;
            }
            if (k == EMPTY) {
                put(i, key, value);
                return;
            }
        }
    }

    /** Removes {@code key} when it is here, returning true; else puts it with {@code value}, returning false. */
    boolean toggle(long key, long value) {
        if (key == EMPTY) {
            throw new IllegalArgumentException("the key " + key);
        }
        for (int i = slot(key); ; i = (i + 1) & mask) {
            long k = table[i * 2];
            if (k == key) {
                removeAt(i);
                return true;
            }
            if (k == EMPTY) {
                put(i, key, value);
                return false;
            }
        }
    }

    /** Removes {@code key}; the value it had, or {@code absent} for none. */
    long remove(long key, long absent) {
        int i = size == 0 ? -1 : find(key);
        if (i < 0) {
            return absent;
        }
        long was = table[i * 2 + 1];
        removeAt(i);
        return was;
    }

    private void put(int i, long key, long value) {
        table[i * 2] = key;
        table[i * 2 + 1] = value;
        if (++size * 2 > mask + 1) {
            grow();
        }
    }

    private void removeAt(int i) {
        // Backward-shift deletion: every entry after the hole that probed past it moves into it.
        for (int j = (i + 1) & mask; table[j * 2] != EMPTY; j = (j + 1) & mask) {
            int home = slot(table[j * 2]);
            if (((j - home) & mask) >= ((j - i) & mask)) {
                table[i * 2] = table[j * 2];
                table[i * 2 + 1] = table[j * 2 + 1];
                i = j;
            }
        }
        table[i * 2] = EMPTY;
        size--;
    }

    void clear() {
        if (size > 0) {
            for (int i = 0; i < table.length; i += 2) {
                table[i] = EMPTY;
            }
            size = 0;
        }
    }

    /** The slots to iterate, each {@link #used} or not. */
    int slots() {
        return mask + 1;
    }

    boolean used(int slot) {
        return table[slot * 2] != EMPTY;
    }

    long keyAt(int slot) {
        return table[slot * 2];
    }

    long valueAt(int slot) {
        return table[slot * 2 + 1];
    }

    private void grow() {
        long[] was = table;
        table = empty((mask + 1) * 2);
        mask = mask * 2 + 1;
        for (int i = 0; i < was.length; i += 2) {
            if (was[i] != EMPTY) {
                for (int j = slot(was[i]); ; j = (j + 1) & mask) {
                    if (table[j * 2] == EMPTY) {
                        table[j * 2] = was[i];
                        table[j * 2 + 1] = was[i + 1];
                        break;
                    }
                }
            }
        }
    }
}
