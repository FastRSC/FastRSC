package fastrsc.backbone.store;

import fastrsc.backbone.Database;
import java.sql.Connection;
import java.sql.PreparedStatement;
import java.sql.ResultSet;
import java.sql.SQLException;
import java.util.Collection;
import java.util.Map;
import java.util.concurrent.ConcurrentHashMap;

/**
 * The deployment's cache key dictionary ({@code cache_keys}) as one world holds it: every key a character or account
 * row names by id. A key new to the deployment is added by a durable statement of its own before the transaction that
 * writes it, so no row ever names an id the dictionary lacks, even when that transaction rolls back; a key another
 * world added is read the first time a row names it.
 */
public final class CacheKeys {

    private final Database db;
    private final Map<String, Short> ids = new ConcurrentHashMap<>();
    private final Map<Short, String> names = new ConcurrentHashMap<>();

    public CacheKeys(Database db) {
        this.db = db;
    }

    /** The id of {@code name}, which {@link #add} has made known. */
    public short id(String name) {
        Short id = ids.get(name);
        if (id == null) {
            throw new IllegalStateException("cache key " + name + " has no id yet");
        }
        return id;
    }

    /** Every name of {@code keys} the dictionary lacks, added to the deployment's and to this world's. */
    public void add(Collection<String> keys) {
        java.util.List<String> missing = null;
        for (String k : keys) {
            if (!ids.containsKey(k)) {
                if (missing == null) {
                    missing = new java.util.ArrayList<>();
                }
                missing.add(k);
            }
        }
        if (missing == null) {
            return;
        }
        String[] wanted = missing.toArray(String[]::new);
        // Run again after a lost answer, the insert adds nothing and the read gives the same ids; only the identity's
        // values the second insert draws are skipped.
        db.idempotent(c -> {
            try (PreparedStatement p = c.prepareStatement("INSERT INTO cache_keys (name) SELECT unnest(?::text[]) ON CONFLICT (name) DO NOTHING")) {
                p.setArray(1, c.createArrayOf("text", wanted));
                p.executeUpdate();
            }
            try (PreparedStatement p = c.prepareStatement("SELECT id, name FROM cache_keys WHERE name = ANY (?::text[])")) {
                p.setArray(1, c.createArrayOf("text", wanted));
                try (ResultSet rs = p.executeQuery()) {
                    while (rs.next()) {
                        put(rs.getShort(1), rs.getString(2));
                    }
                }
            }
            return null;
        });
    }

    /** The name of {@code id}, read from {@code c}'s database the first time a row names it. */
    public String name(Connection c, short id) throws SQLException {
        String name = names.get(id);
        if (name != null) {
            return name;
        }
        try (PreparedStatement p = c.prepareStatement("SELECT id, name FROM cache_keys")) {
            try (ResultSet rs = p.executeQuery()) {
                while (rs.next()) {
                    put(rs.getShort(1), rs.getString(2));
                }
            }
        }
        name = names.get(id);
        if (name == null) {
            throw new SQLException("cache key id " + id + " is not in cache_keys");
        }
        return name;
    }

    private void put(short id, String name) {
        ids.put(name, id);
        names.put(id, name);
    }
}
