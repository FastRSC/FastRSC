package org.teavm.classlib.java.util;

import java.io.Serializable;
import java.util.AbstractSet;
import java.util.Collection;
import java.util.Iterator;

/** {@code java.util.HashSet} over {@link THashMap}, sized as OpenJDK sizes its map, so its order is the JVM's. */
public class THashSet<E> extends AbstractSet<E> implements Cloneable, Serializable {

    private static final long serialVersionUID = 1L;
    static final Object PRESENT = new Object();

    transient THashMap<E, Object> map;

    public THashSet() {
        map = new THashMap<>();
    }

    public THashSet(Collection<? extends E> c) {
        map = THashMap.newHashMap(Math.max(c.size(), 12));
        addAll(c);
    }

    public THashSet(int initialCapacity, float loadFactor) {
        map = new THashMap<>(initialCapacity, loadFactor);
    }

    public THashSet(int initialCapacity) {
        map = new THashMap<>(initialCapacity);
    }

    THashSet(int initialCapacity, float loadFactor, boolean linked) {
        map = new TLinkedHashMap<>(initialCapacity, loadFactor);
    }

    public static <T> THashSet<T> newHashSet(int numElements) {
        if (numElements < 0) {
            throw new IllegalArgumentException("Negative number of elements: " + numElements);
        }
        return new THashSet<>(THashMap.calculateHashMapCapacity(numElements));
    }

    @Override
    public Iterator<E> iterator() {
        return map.keySet().iterator();
    }

    @Override
    public int size() {
        return map.size();
    }

    @Override
    public boolean isEmpty() {
        return map.isEmpty();
    }

    @Override
    public boolean contains(Object o) {
        return map.containsKey(o);
    }

    @Override
    public boolean add(E e) {
        return map.put(e, PRESENT) == null;
    }

    @Override
    public boolean remove(Object o) {
        return map.remove(o) == PRESENT;
    }

    @Override
    public void clear() {
        map.clear();
    }

    @SuppressWarnings("unchecked")
    @Override
    public Object clone() {
        try {
            THashSet<E> copy = (THashSet<E>) super.clone();
            copy.map = (THashMap<E, Object>) map.clone();
            return copy;
        } catch (CloneNotSupportedException e) {
            throw new InternalError(e);
        }
    }
}
