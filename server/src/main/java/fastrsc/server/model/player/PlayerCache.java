package fastrsc.server.model.player;

import fastrsc.server.persist.CharacterStore;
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
 * A player's cache, its keys sorted, counting its writes, and apart the writes that may change an account key
 * ({@link CharacterStore#ACCOUNT_KEYS}): the boundary's account pass compares a player's keys only when that count has
 * moved, and the world feed reads its flags again only when the other has. Every mutator of the map counts, an account
 * key's or a bulk one in both; the views and their entries are read only, so no write passes the counts.
 */
public final class PlayerCache extends TreeMap<String, Object> {

    private long accountWrites;
    private long writes;

    /** How many writes the map has taken; never negative. */
    public long writes() {
        return writes;
    }

    /** How many writes have touched, or may have touched, an account key; never negative. */
    public long accountWrites() {
        return accountWrites;
    }

    private void wrote(Object key) {
        writes++;
        if (key instanceof String k && CharacterStore.ACCOUNT_KEYS.contains(k)) {
            writes++;
        accountWrites++;
        }
    }

    @Override
    public Object put(String key, Object value) {
        wrote(key);
        return super.put(key, value);
    }

    @Override
    public void putAll(Map<? extends String, ?> map) {
        writes++;
        accountWrites++;
        super.putAll(map);
    }

    @Override
    public Object putIfAbsent(String key, Object value) {
        wrote(key);
        return super.putIfAbsent(key, value);
    }

    @Override
    public Object remove(Object key) {
        wrote(key);
        return super.remove(key);
    }

    @Override
    public boolean remove(Object key, Object value) {
        wrote(key);
        return super.remove(key, value);
    }

    @Override
    public Object replace(String key, Object value) {
        wrote(key);
        return super.replace(key, value);
    }

    @Override
    public boolean replace(String key, Object oldValue, Object newValue) {
        wrote(key);
        return super.replace(key, oldValue, newValue);
    }

    @Override
    public Object computeIfAbsent(String key, Function<? super String, ?> f) {
        wrote(key);
        return super.computeIfAbsent(key, f);
    }

    @Override
    public Object computeIfPresent(String key, BiFunction<? super String, ? super Object, ?> f) {
        wrote(key);
        return super.computeIfPresent(key, f);
    }

    @Override
    public Object compute(String key, BiFunction<? super String, ? super Object, ?> f) {
        wrote(key);
        return super.compute(key, f);
    }

    @Override
    public Object merge(String key, Object value, BiFunction<? super Object, ? super Object, ?> f) {
        wrote(key);
        return super.merge(key, value, f);
    }

    @Override
    public void replaceAll(BiFunction<? super String, ? super Object, ?> f) {
        writes++;
        accountWrites++;
        super.replaceAll(f);
    }

    @Override
    public void clear() {
        writes++;
        accountWrites++;
        super.clear();
    }

    @Override
    public Map.Entry<String, Object> pollFirstEntry() {
        writes++;
        accountWrites++;
        return super.pollFirstEntry();
    }

    @Override
    public Map.Entry<String, Object> pollLastEntry() {
        writes++;
        accountWrites++;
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
