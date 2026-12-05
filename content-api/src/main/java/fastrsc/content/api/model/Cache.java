package fastrsc.content.api.model;

import java.util.Map;
import java.util.NoSuchElementException;

/**
 * Upstream's player cache (model/Cache.java), over the engine player's: keys to an Integer, String,
 * Boolean or Long. The engine's map is sorted, upstream's a ConcurrentHashMap; nothing ported here
 * iterates it.
 */
public final class Cache {

    private final Map<String, Object> storage;

    public Cache(Map<String, Object> storage) {
        this.storage = storage;
    }

    public Map<String, Object> getCacheMap() {
        return storage;
    }

    public boolean hasKey(String key) {
        return storage.containsKey(key);
    }

    public void set(String key, int i) {
        storage.put(key, i);
    }

    public void store(String key, String s) {
        storage.put(key, s);
    }

    public void store(String key, Boolean b) {
        storage.put(key, b);
    }

    public void store(String key, long l) {
        storage.put(key, l);
    }

    /** Cache.java:87-111: a String value parses (as {@code ::setcache} leaves them); a non-Integer throws. */
    public int getInt(String key) {
        if (!storage.containsKey(key)) {
            throw new NoSuchElementException("No object found for that key: " + key);
        }
        Object value = storage.get(key);
        if (value instanceof String s) {
            value = Integer.parseInt(s);
        }
        if (!(value instanceof Integer i)) {
            throw new IllegalArgumentException("Object found, but not an Integer: " + key);
        }
        return i;
    }

    /** Cache.java:113-120. */
    public String getString(String key) {
        if (!storage.containsKey(key)) {
            throw new NoSuchElementException("No object found for that key: " + key);
        }
        if (!(storage.get(key) instanceof String s)) {
            throw new IllegalArgumentException("Object found, but not an String: " + key);
        }
        return s;
    }

    /** Cache.java:131-138. */
    public Boolean getBoolean(String key) {
        if (!storage.containsKey(key)) {
            throw new NoSuchElementException("No object found for that key: " + key);
        }
        if (!(storage.get(key) instanceof Boolean b)) {
            throw new IllegalArgumentException("Object found, but not a Boolean: " + key);
        }
        return b;
    }

    /** Cache.java:149-156. */
    public long getLong(String key) {
        if (!storage.containsKey(key)) {
            throw new NoSuchElementException("No object found for that key: " + key);
        }
        if (!(storage.get(key) instanceof Long l)) {
            throw new IllegalArgumentException("Object found, but not a Long: " + key);
        }
        return l;
    }

    public void remove(String key) {
        storage.remove(key);
    }

    public void remove(String... key) {
        for (String k : key) {
            storage.remove(k);
        }
    }

    public void put(String key, Object o) {
        storage.put(key, o);
    }
}
