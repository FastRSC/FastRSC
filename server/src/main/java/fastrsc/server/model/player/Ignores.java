package fastrsc.server.model.player;

import java.util.ArrayList;
import java.util.Arrays;

/**
 * {@code Social.ignoreList}: the hashes in the order added, a name twice when ignored twice; whether it holds a hash is
 * answered from a sorted copy made once a change, as every chat line a player is shown asks it. Game thread.
 */
public final class Ignores extends java.util.AbstractList<Long> implements java.util.RandomAccess {

    private final ArrayList<Long> list = new ArrayList<>();
    /** The hashes sorted; null since a change. */
    private long[] sorted = EMPTY;

    private static final long[] EMPTY = {};

    /** Whether {@code hash} is ignored. */
    public boolean contains(long hash) {
        long[] s = sorted;
        if (s == null) {
            s = new long[list.size()];
            for (int i = 0; i < s.length; i++) {
                s[i] = list.get(i);
            }
            Arrays.sort(s);
            sorted = s;
        }
        return s.length != 0 && Arrays.binarySearch(s, hash) >= 0;
    }

    @Override
    public boolean contains(Object o) {
        return o instanceof Long h && contains(h.longValue());
    }

    @Override
    public Long get(int index) {
        return list.get(index);
    }

    @Override
    public int size() {
        return list.size();
    }

    @Override
    public Long set(int index, Long hash) {
        sorted = null;
        return list.set(index, java.util.Objects.requireNonNull(hash));
    }

    @Override
    public void add(int index, Long hash) {
        sorted = null;
        modCount++;
        list.add(index, java.util.Objects.requireNonNull(hash));
    }

    @Override
    public Long remove(int index) {
        sorted = null;
        modCount++;
        return list.remove(index);
    }
}
