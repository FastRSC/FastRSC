package fastrsc.server.player;

import fastrsc.server.model.player.Player;
import java.util.NoSuchElementException;

/**
 * Upstream's typed reads of a player's cache (Cache.java:87-158), with what they throw: a
 * {@link NoSuchElementException} for a missing key and an {@link IllegalArgumentException} for a value of another type,
 * which a staff member's {@code ::setcache} or {@code ::removecache} can leave (SuperModerator.java:50-139 stores a
 * number as a Long). The exception ends what read the key as upstream's ends it: a packet's handler asks the player to
 * leave (PayloadProcessorManager.java:166-168), an event is stopped (GameTickEvent.java:57-64), a login or a logout
 * stage fails for that player (Server.java:673-685).
 */
final class CacheRead {

    private CacheRead() {}

    /** {@code Cache.getInt} (Cache.java:87-102): a String is parsed. */
    static int getInt(Player p, String key) {
        return Death.cacheInt(p, key);
    }

    /** {@code Cache.getLong} (Cache.java:148-158). */
    static long getLong(Player p, String key) {
        if (!(present(p, key) instanceof Long l)) {
            throw new IllegalArgumentException("Object found, but not a Long: " + key);
        }
        return l;
    }

    /** {@code Cache.getBoolean} (Cache.java:130-138). */
    static boolean getBoolean(Player p, String key) {
        if (!(present(p, key) instanceof Boolean b)) {
            throw new IllegalArgumentException("Object found, but not a Boolean: " + key);
        }
        return b;
    }

    /** {@code Cache.getString} (Cache.java:112-120). */
    static String getString(Player p, String key) {
        if (!(present(p, key) instanceof String s)) {
            throw new IllegalArgumentException("Object found, but not an String: " + key);
        }
        return s;
    }

    private static Object present(Player p, String key) {
        Object v = p.cache.get(key);
        if (v == null) {
            throw new NoSuchElementException("No object found for that key: " + key);
        }
        return v;
    }
}
