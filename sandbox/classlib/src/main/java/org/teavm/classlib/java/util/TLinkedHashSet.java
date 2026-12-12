package org.teavm.classlib.java.util;

import java.util.Collection;
import java.util.NoSuchElementException;
import java.util.SequencedSet;

/** {@code java.util.LinkedHashSet} over {@link TLinkedHashMap}. Reversed views are not kept. */
public class TLinkedHashSet<E> extends THashSet<E> implements SequencedSet<E> {

    private static final long serialVersionUID = 1L;

    public TLinkedHashSet(int initialCapacity, float loadFactor) {
        super(initialCapacity, loadFactor, true);
    }

    public TLinkedHashSet(int initialCapacity) {
        super(initialCapacity, .75f, true);
    }

    public TLinkedHashSet() {
        super(16, .75f, true);
    }

    public TLinkedHashSet(Collection<? extends E> c) {
        super(THashMap.calculateHashMapCapacity(Math.max(c.size(), 12)), .75f, true);
        addAll(c);
    }

    public static <T> TLinkedHashSet<T> newLinkedHashSet(int numElements) {
        if (numElements < 0) {
            throw new IllegalArgumentException("Negative number of elements: " + numElements);
        }
        return new TLinkedHashSet<>(THashMap.calculateHashMapCapacity(numElements));
    }

    private TLinkedHashMap<E, Object> linked() {
        return (TLinkedHashMap<E, Object>) map;
    }

    @Override
    public void addFirst(E e) {
        linked().putFirst(e, PRESENT);
    }

    @Override
    public void addLast(E e) {
        linked().putLast(e, PRESENT);
    }

    @Override
    public E getFirst() {
        return linked().sequencedKeySet().getFirst();
    }

    @Override
    public E getLast() {
        return linked().sequencedKeySet().getLast();
    }

    @Override
    public E removeFirst() {
        if (isEmpty()) {
            throw new NoSuchElementException();
        }
        return linked().sequencedKeySet().removeFirst();
    }

    @Override
    public E removeLast() {
        if (isEmpty()) {
            throw new NoSuchElementException();
        }
        return linked().sequencedKeySet().removeLast();
    }

    @Override
    public SequencedSet<E> reversed() {
        throw new UnsupportedOperationException("the sandbox's LinkedHashSet keeps no reversed view");
    }
}
