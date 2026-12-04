package fastrsc.server.model.player;

import java.util.AbstractMap;
import java.util.Collection;
import java.util.Collections;
import java.util.Map;
import java.util.NavigableMap;
import java.util.NavigableSet;
import java.util.Set;
import java.util.SortedMap;
import java.util.TreeMap;
import java.util.function.BiFunction;
import java.util.function.Function;

/**
 * A player's cache, its keys sorted, counting its writes: the world feed reads its flags again only when the count has
 * moved. Every mutator of the map counts; the views and their entries are read only, so no write passes the count.
 */
public final class PlayerCache extends TreeMap<String, Object> {

    /**
     * The key of the record a resumable crossing keeps while it runs (content-api's {@code ResumableCrossings}, the
     * register's D-resumable-crossings): fastrsc's alone, which upstream's cache never holds and no packet carries.
     */
    public static final String RESUMABLE_CROSSING = "resumable_crossing";

    private long writes;

    /** How many writes the map has taken; never negative. */
    public long writes() {
        return writes;
    }

    @Override
    public Object put(String key, Object value) {
        writes++;
        return super.put(key, value);
    }

    @Override
    public void putAll(Map<? extends String, ?> map) {
        writes++;
        super.putAll(map);
    }

    @Override
    public Object putIfAbsent(String key, Object value) {
        writes++;
        return super.putIfAbsent(key, value);
    }

    @Override
    public Object remove(Object key) {
        writes++;
        return super.remove(key);
    }

    @Override
    public boolean remove(Object key, Object value) {
        writes++;
        return super.remove(key, value);
    }

    @Override
    public Object replace(String key, Object value) {
        writes++;
        return super.replace(key, value);
    }

    @Override
    public boolean replace(String key, Object oldValue, Object newValue) {
        writes++;
        return super.replace(key, oldValue, newValue);
    }

    @Override
    public Object computeIfAbsent(String key, Function<? super String, ?> f) {
        writes++;
        return super.computeIfAbsent(key, f);
    }

    @Override
    public Object computeIfPresent(String key, BiFunction<? super String, ? super Object, ?> f) {
        writes++;
        return super.computeIfPresent(key, f);
    }

    @Override
    public Object compute(String key, BiFunction<? super String, ? super Object, ?> f) {
        writes++;
        return super.compute(key, f);
    }

    @Override
    public Object merge(String key, Object value, BiFunction<? super Object, ? super Object, ?> f) {
        writes++;
        return super.merge(key, value, f);
    }

    @Override
    public void replaceAll(BiFunction<? super String, ? super Object, ?> f) {
        writes++;
        super.replaceAll(f);
    }

    @Override
    public void clear() {
        writes++;
        super.clear();
    }

    @Override
    public Map.Entry<String, Object> pollFirstEntry() {
        writes++;
        return super.pollFirstEntry();
    }

    @Override
    public Map.Entry<String, Object> pollLastEntry() {
        writes++;
        return super.pollLastEntry();
    }

    /** {@code unmodifiableMap}'s entry set, which wraps each entry, so that {@code setValue} throws too. */
    @Override
    public Set<Map.Entry<String, Object>> entrySet() {
        Set<Map.Entry<String, Object>> entries = super.entrySet();
        return Collections.unmodifiableMap(new AbstractMap<String, Object>() {
            @Override
            public Set<Map.Entry<String, Object>> entrySet() {
                return entries;
            }
        }).entrySet();
    }

    @Override
    public Set<String> keySet() {
        return navigableKeySet();
    }

    @Override
    public NavigableSet<String> navigableKeySet() {
        return Collections.unmodifiableNavigableSet(super.navigableKeySet());
    }

    @Override
    public NavigableSet<String> descendingKeySet() {
        return Collections.unmodifiableNavigableSet(super.descendingKeySet());
    }

    @Override
    public Collection<Object> values() {
        return Collections.unmodifiableCollection(super.values());
    }

    @Override
    public NavigableMap<String, Object> descendingMap() {
        return Collections.unmodifiableNavigableMap(super.descendingMap());
    }

    @Override
    public NavigableMap<String, Object> headMap(String to, boolean inclusive) {
        return Collections.unmodifiableNavigableMap(super.headMap(to, inclusive));
    }

    @Override
    public NavigableMap<String, Object> tailMap(String from, boolean inclusive) {
        return Collections.unmodifiableNavigableMap(super.tailMap(from, inclusive));
    }

    @Override
    public NavigableMap<String, Object> subMap(String from, boolean fromInclusive, String to, boolean toInclusive) {
        return Collections.unmodifiableNavigableMap(super.subMap(from, fromInclusive, to, toInclusive));
    }

    @Override
    public SortedMap<String, Object> headMap(String to) {
        return headMap(to, false);
    }

    @Override
    public SortedMap<String, Object> tailMap(String from) {
        return tailMap(from, true);
    }

    @Override
    public SortedMap<String, Object> subMap(String from, String to) {
        return subMap(from, true, to, false);
    }
}
