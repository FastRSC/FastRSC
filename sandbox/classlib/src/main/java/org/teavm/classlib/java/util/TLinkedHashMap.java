package org.teavm.classlib.java.util;

import java.util.AbstractCollection;
import java.util.AbstractMap;
import java.util.AbstractSet;
import java.util.Collection;
import java.util.ConcurrentModificationException;
import java.util.Iterator;
import java.util.Map;
import java.util.NoSuchElementException;
import java.util.Objects;
import java.util.SequencedCollection;
import java.util.SequencedMap;
import java.util.SequencedSet;
import java.util.Set;
import java.util.function.BiConsumer;
import java.util.function.BiFunction;
import java.util.function.Consumer;

/**
 * {@code java.util.LinkedHashMap} over {@link THashMap}: insertion order, or access order, kept in links through the
 * entries as OpenJDK keeps them, {@code removeEldestEntry} asked after each insertion. Reversed views are not kept.
 */
public class TLinkedHashMap<K, V> extends THashMap<K, V> implements SequencedMap<K, V> {

    private static final long serialVersionUID = 1L;
    private static final int PUT_NORM = 0;
    private static final int PUT_FIRST = 1;
    private static final int PUT_LAST = 2;

    transient LinkedNode<K, V> head;
    transient LinkedNode<K, V> tail;
    final boolean accessOrder;
    transient int putMode = PUT_NORM;

    public TLinkedHashMap(int initialCapacity, float loadFactor) {
        super(initialCapacity, loadFactor);
        accessOrder = false;
    }

    public TLinkedHashMap(int initialCapacity) {
        super(initialCapacity);
        accessOrder = false;
    }

    public TLinkedHashMap() {
        accessOrder = false;
    }

    public TLinkedHashMap(Map<? extends K, ? extends V> m) {
        accessOrder = false;
        putMapEntries(m, false);
    }

    public TLinkedHashMap(int initialCapacity, float loadFactor, boolean accessOrder) {
        super(initialCapacity, loadFactor);
        this.accessOrder = accessOrder;
    }

    public static <K, V> TLinkedHashMap<K, V> newLinkedHashMap(int numMappings) {
        if (numMappings < 0) {
            throw new IllegalArgumentException("Negative number of mappings: " + numMappings);
        }
        return new TLinkedHashMap<>(calculateHashMapCapacity(numMappings));
    }

    private void linkNodeAtEnd(LinkedNode<K, V> p) {
        if (putMode == PUT_FIRST) {
            LinkedNode<K, V> first = head;
            head = p;
            if (first == null) {
                tail = p;
            } else {
                p.after = first;
                first.before = p;
            }
        } else {
            LinkedNode<K, V> last = tail;
            tail = p;
            if (last == null) {
                head = p;
            } else {
                p.before = last;
                last.after = p;
            }
        }
    }

    private void transferLinks(LinkedNode<K, V> src, LinkedNode<K, V> dst) {
        LinkedNode<K, V> b = dst.before = src.before;
        LinkedNode<K, V> a = dst.after = src.after;
        if (b == null) {
            head = dst;
        } else {
            b.after = dst;
        }
        if (a == null) {
            tail = dst;
        } else {
            a.before = dst;
        }
    }

    @Override
    void reinitialize() {
        super.reinitialize();
        head = null;
        tail = null;
    }

    @Override
    Node<K, V> newNode(int hash, K key, V value, Node<K, V> e) {
        LinkedNode<K, V> p = new LinkedNode<>(hash, key, value, e);
        linkNodeAtEnd(p);
        return p;
    }

    @Override
    Node<K, V> replacementNode(Node<K, V> p, Node<K, V> next) {
        LinkedNode<K, V> q = (LinkedNode<K, V>) p;
        LinkedNode<K, V> t = new LinkedNode<>(q.hash, q.key, q.value, next);
        transferLinks(q, t);
        return t;
    }

    @Override
    TreeNode<K, V> newTreeNode(int hash, K key, V value, Node<K, V> next) {
        TreeNode<K, V> p = new TreeNode<>(hash, key, value, next);
        linkNodeAtEnd(p);
        return p;
    }

    @Override
    TreeNode<K, V> replacementTreeNode(Node<K, V> p, Node<K, V> next) {
        LinkedNode<K, V> q = (LinkedNode<K, V>) p;
        TreeNode<K, V> t = new TreeNode<>(q.hash, q.key, q.value, next);
        transferLinks(q, t);
        return t;
    }

    @Override
    void afterNodeRemoval(Node<K, V> e) {
        LinkedNode<K, V> p = (LinkedNode<K, V>) e;
        LinkedNode<K, V> b = p.before;
        LinkedNode<K, V> a = p.after;
        p.before = null;
        p.after = null;
        if (b == null) {
            head = a;
        } else {
            b.after = a;
        }
        if (a == null) {
            tail = b;
        } else {
            a.before = b;
        }
    }

    @Override
    void afterNodeInsertion(boolean evict) {
        LinkedNode<K, V> first;
        if (evict && (first = head) != null && removeEldestEntry(first)) {
            K key = first.key;
            removeNode(hash(key), key, null, false, true);
        }
    }

    private void moveNodeToFront(LinkedNode<K, V> p) {
        if (head == p) {
            return;
        }
        LinkedNode<K, V> b = p.before;
        LinkedNode<K, V> a = p.after;
        p.before = null;
        if (b != null) {
            b.after = a;
        }
        if (a == null) {
            tail = b;
        } else {
            a.before = b;
        }
        p.after = head;
        if (head != null) {
            head.before = p;
        }
        head = p;
        if (tail == null) {
            tail = p;
        }
        ++modCount;
    }

    @Override
    void afterNodeAccess(Node<K, V> e) {
        LinkedNode<K, V> last;
        if ((putMode == PUT_LAST || accessOrder) && (last = tail) != e) {
            LinkedNode<K, V> p = (LinkedNode<K, V>) e;
            LinkedNode<K, V> b = p.before;
            LinkedNode<K, V> a = p.after;
            p.after = null;
            if (b == null) {
                head = a;
            } else {
                b.after = a;
            }
            if (a != null) {
                a.before = b;
            } else {
                last = b;
            }
            if (last == null) {
                head = p;
            } else {
                p.before = last;
                last.after = p;
            }
            tail = p;
            ++modCount;
        } else if (putMode == PUT_FIRST) {
            moveNodeToFront((LinkedNode<K, V>) e);
        }
    }

    @Override
    public V putFirst(K k, V v) {
        try {
            putMode = PUT_FIRST;
            return put(k, v);
        } finally {
            putMode = PUT_NORM;
        }
    }

    @Override
    public V putLast(K k, V v) {
        try {
            putMode = PUT_LAST;
            return put(k, v);
        } finally {
            putMode = PUT_NORM;
        }
    }

    @Override
    public boolean containsValue(Object value) {
        for (LinkedNode<K, V> e = head; e != null; e = e.after) {
            V v = e.value;
            if (v == value || value != null && value.equals(v)) {
                return true;
            }
        }
        return false;
    }

    @Override
    public V get(Object key) {
        Node<K, V> e = getNode(key);
        if (e == null) {
            return null;
        }
        if (accessOrder) {
            afterNodeAccess(e);
        }
        return e.value;
    }

    @Override
    public V getOrDefault(Object key, V defaultValue) {
        Node<K, V> e = getNode(key);
        if (e == null) {
            return defaultValue;
        }
        if (accessOrder) {
            afterNodeAccess(e);
        }
        return e.value;
    }

    @Override
    public void clear() {
        super.clear();
        head = null;
        tail = null;
    }

    protected boolean removeEldestEntry(Map.Entry<K, V> eldest) {
        return false;
    }

    @Override
    public Map.Entry<K, V> firstEntry() {
        return head == null ? null : new AbstractMap.SimpleImmutableEntry<>(head.key, head.value);
    }

    @Override
    public Map.Entry<K, V> lastEntry() {
        return tail == null ? null : new AbstractMap.SimpleImmutableEntry<>(tail.key, tail.value);
    }

    @Override
    public Map.Entry<K, V> pollFirstEntry() {
        LinkedNode<K, V> e = head;
        if (e == null) {
            return null;
        }
        Map.Entry<K, V> out = new AbstractMap.SimpleImmutableEntry<>(e.key, e.value);
        removeNode(e.hash, e.key, null, false, true);
        return out;
    }

    @Override
    public Map.Entry<K, V> pollLastEntry() {
        LinkedNode<K, V> e = tail;
        if (e == null) {
            return null;
        }
        Map.Entry<K, V> out = new AbstractMap.SimpleImmutableEntry<>(e.key, e.value);
        removeNode(e.hash, e.key, null, false, true);
        return out;
    }

    @Override
    public SequencedMap<K, V> reversed() {
        throw new UnsupportedOperationException("the sandbox's LinkedHashMap keeps no reversed view");
    }

    @Override
    public Set<K> keySet() {
        return sequencedKeySet();
    }

    @Override
    public SequencedSet<K> sequencedKeySet() {
        return new LinkedKeySet();
    }

    @Override
    public Collection<V> values() {
        return sequencedValues();
    }

    @Override
    public SequencedCollection<V> sequencedValues() {
        return new LinkedValues();
    }

    @Override
    public Set<Map.Entry<K, V>> entrySet() {
        return sequencedEntrySet();
    }

    @Override
    public SequencedSet<Map.Entry<K, V>> sequencedEntrySet() {
        return new LinkedEntrySet();
    }

    @Override
    public void forEach(BiConsumer<? super K, ? super V> action) {
        if (action == null) {
            throw new NullPointerException();
        }
        int mc = modCount;
        for (LinkedNode<K, V> e = head; e != null; e = e.after) {
            action.accept(e.key, e.value);
        }
        if (modCount != mc) {
            throw new ConcurrentModificationException();
        }
    }

    @Override
    public void replaceAll(BiFunction<? super K, ? super V, ? extends V> function) {
        if (function == null) {
            throw new NullPointerException();
        }
        int mc = modCount;
        for (LinkedNode<K, V> e = head; e != null; e = e.after) {
            e.value = function.apply(e.key, e.value);
        }
        if (modCount != mc) {
            throw new ConcurrentModificationException();
        }
    }

    final class LinkedKeySet extends AbstractSet<K> implements SequencedSet<K> {
        @Override
        public int size() {
            return size;
        }

        @Override
        public void clear() {
            TLinkedHashMap.this.clear();
        }

        @Override
        public Iterator<K> iterator() {
            return new LinkedKeyIterator();
        }

        @Override
        public boolean contains(Object o) {
            return containsKey(o);
        }

        @Override
        public boolean remove(Object key) {
            return removeNode(hash(key), key, null, false, true) != null;
        }

        @Override
        public void forEach(Consumer<? super K> action) {
            Objects.requireNonNull(action);
            TLinkedHashMap.this.forEach((k, v) -> action.accept(k));
        }

        @Override
        public K getFirst() {
            return nonNull(head).key;
        }

        @Override
        public K getLast() {
            return nonNull(tail).key;
        }

        @Override
        public K removeFirst() {
            LinkedNode<K, V> e = nonNull(head);
            removeNode(e.hash, e.key, null, false, true);
            return e.key;
        }

        @Override
        public K removeLast() {
            LinkedNode<K, V> e = nonNull(tail);
            removeNode(e.hash, e.key, null, false, true);
            return e.key;
        }

        @Override
        public SequencedSet<K> reversed() {
            throw new UnsupportedOperationException("the sandbox's LinkedHashMap keeps no reversed view");
        }
    }

    final class LinkedValues extends AbstractCollection<V> implements SequencedCollection<V> {
        @Override
        public int size() {
            return size;
        }

        @Override
        public void clear() {
            TLinkedHashMap.this.clear();
        }

        @Override
        public Iterator<V> iterator() {
            return new LinkedValueIterator();
        }

        @Override
        public boolean contains(Object o) {
            return containsValue(o);
        }

        @Override
        public void forEach(Consumer<? super V> action) {
            Objects.requireNonNull(action);
            TLinkedHashMap.this.forEach((k, v) -> action.accept(v));
        }

        @Override
        public V getFirst() {
            return nonNull(head).value;
        }

        @Override
        public V getLast() {
            return nonNull(tail).value;
        }

        @Override
        public SequencedCollection<V> reversed() {
            throw new UnsupportedOperationException("the sandbox's LinkedHashMap keeps no reversed view");
        }
    }

    final class LinkedEntrySet extends AbstractSet<Map.Entry<K, V>> implements SequencedSet<Map.Entry<K, V>> {
        @Override
        public int size() {
            return size;
        }

        @Override
        public void clear() {
            TLinkedHashMap.this.clear();
        }

        @Override
        public Iterator<Map.Entry<K, V>> iterator() {
            return new LinkedEntryIterator();
        }

        @Override
        public boolean contains(Object o) {
            if (!(o instanceof Map.Entry<?, ?> e)) {
                return false;
            }
            Node<K, V> candidate = getNode(e.getKey());
            return candidate != null && candidate.equals(e);
        }

        @Override
        public boolean remove(Object o) {
            if (o instanceof Map.Entry<?, ?> e) {
                Object key = e.getKey();
                return removeNode(hash(key), key, e.getValue(), true, true) != null;
            }
            return false;
        }

        @Override
        public SequencedSet<Map.Entry<K, V>> reversed() {
            throw new UnsupportedOperationException("the sandbox's LinkedHashMap keeps no reversed view");
        }
    }

    private static <T> T nonNull(T e) {
        if (e == null) {
            throw new NoSuchElementException();
        }
        return e;
    }

    abstract class LinkedHashIterator {
        LinkedNode<K, V> next;
        LinkedNode<K, V> current;
        int expectedModCount;

        LinkedHashIterator() {
            next = head;
            expectedModCount = modCount;
        }

        public final boolean hasNext() {
            return next != null;
        }

        final LinkedNode<K, V> nextNode() {
            LinkedNode<K, V> e = next;
            if (modCount != expectedModCount) {
                throw new ConcurrentModificationException();
            }
            if (e == null) {
                throw new NoSuchElementException();
            }
            current = e;
            next = e.after;
            return e;
        }

        public final void remove() {
            Node<K, V> p = current;
            if (p == null) {
                throw new IllegalStateException();
            }
            if (modCount != expectedModCount) {
                throw new ConcurrentModificationException();
            }
            current = null;
            removeNode(p.hash, p.key, null, false, false);
            expectedModCount = modCount;
        }
    }

    final class LinkedKeyIterator extends LinkedHashIterator implements Iterator<K> {
        @Override
        public K next() {
            return nextNode().getKey();
        }
    }

    final class LinkedValueIterator extends LinkedHashIterator implements Iterator<V> {
        @Override
        public V next() {
            return nextNode().value;
        }
    }

    final class LinkedEntryIterator extends LinkedHashIterator implements Iterator<Map.Entry<K, V>> {
        @Override
        public Map.Entry<K, V> next() {
            return nextNode();
        }
    }
}
