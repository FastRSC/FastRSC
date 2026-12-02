package fastrsc.server.persist;

import java.util.ArrayList;
import java.util.HashMap;
import java.util.List;
import java.util.Map;
import java.util.TreeMap;

/**
 * What staff commands read of a character that may be offline, in memory, so the game thread answers in the tick it
 * asks (design §7): upstream reads its players table from the plugin thread while the game thread waits for it
 * (PluginTickEvent.java:43-50). One per world, loaded as it boots and kept by this world's own writes: its saves, its
 * logins and its staff commands. A character's rows another world writes while it is offline here are read here as
 * this world last wrote or loaded them. Game thread.
 *
 * <p>Names compare as the reference's SQLite compares them (players.xml, MySqlQueries.java): {@code LIKE} ignoring the
 * case of ASCII letters with {@code %} and {@code _} as wildcards and no escape character, {@code LOWER(a) = LOWER(b)}
 * ignoring it the same way, and {@code =} exactly. A match is the first by id, the order SQLite scans the table in.
 */
public final class StaffIndex {

    /** A {@code player_cache} value: its type (0 Integer, 1 String, 2 Boolean, 3 Long, GameDatabase.java:1012-1020) and its text. */
    public record CacheValue(int type, String value) {}

    /** One character, as the players table and its two mute keys hold it. */
    public static final class Entry {
        public final long id;
        public String username;
        public int groupId;
        /** {@code players.banned}: until when (wall ms), -1 for good, 0 for none. */
        public long banned;
        public String loginIp;
        public String creationIp;
        /** {@code login_date}, wall seconds. */
        public long loginDate;
        /** {@code skill_total}, as the last save wrote it. */
        public int totalLevel;
        /** {@code mute_expires} and {@code global_mute}, null without the key. */
        public CacheValue muteExpires;
        public CacheValue globalMute;

        public Entry(long id, String username, int groupId, long banned, String loginIp, String creationIp, long loginDate, int totalLevel,
                CacheValue muteExpires, CacheValue globalMute) {
            this.id = id;
            this.username = username;
            this.groupId = groupId;
            this.banned = banned;
            this.loginIp = loginIp;
            this.creationIp = creationIp;
            this.loginDate = loginDate;
            this.totalLevel = totalLevel;
            this.muteExpires = muteExpires;
            this.globalMute = globalMute;
        }

        /** The mute key's value: {@code mute_expires} for type 0, {@code global_mute} for any other. */
        public CacheValue mute(int muteType) {
            return muteType == 0 ? muteExpires : globalMute;
        }

        public void mute(int muteType, CacheValue v) {
            if (muteType == 0) {
                muteExpires = v;
            } else {
                globalMute = v;
            }
        }
    }

    private final TreeMap<Long, Entry> byId = new TreeMap<>();
    /** By name with its ASCII letters lowered, which every name of the table differs by. */
    private final Map<String, Entry> byFolded = new HashMap<>();

    public StaffIndex(List<Entry> entries) {
        for (Entry e : entries) {
            put(e);
        }
    }

    /** A character added, or put again after a rename. */
    public void put(Entry e) {
        Entry had = byId.put(e.id, e);
        if (had != null) {
            byFolded.remove(fold(had.username));
        }
        byFolded.put(fold(e.username), e);
    }

    /** A rename: the entry under its new name. */
    public void renamed(long id, String newName) {
        Entry e = byId.get(id);
        if (e == null) {
            return;
        }
        byFolded.remove(fold(e.username));
        e.username = newName;
        byFolded.put(fold(newName), e);
    }

    public Entry byId(long id) {
        return byId.get(id);
    }

    /** {@code username LIKE ?}: the first by id whose name the pattern matches. */
    public Entry like(String pattern) {
        if (!hasWildcard(pattern)) {
            return byFolded.get(fold(pattern));
        }
        for (Entry e : byId.values()) {
            if (like(pattern, e.username)) {
                return e;
            }
        }
        return null;
    }

    /** {@code LOWER(username) = LOWER(?)}. */
    public Entry lowerEquals(String name) {
        return byFolded.get(fold(name));
    }

    /** {@code username = ?}: the case as given. */
    public Entry exact(String name) {
        Entry e = byFolded.get(fold(name));
        return e != null && e.username.equals(name) ? e : null;
    }

    /** Every entry whose name {@code LIKE} matches, by id. */
    public List<Entry> allLike(String pattern) {
        List<Entry> out = new ArrayList<>();
        if (!hasWildcard(pattern)) {
            Entry e = byFolded.get(fold(pattern));
            if (e != null) {
                out.add(e);
            }
            return out;
        }
        for (Entry e : byId.values()) {
            if (like(pattern, e.username)) {
                out.add(e);
            }
        }
        return out;
    }

    /** Every entry in id order, as a scan of the table reads them. */
    public Iterable<Entry> scan() {
        return byId.values();
    }

    private static boolean hasWildcard(String pattern) {
        return pattern.indexOf('%') >= 0 || pattern.indexOf('_') >= 0;
    }

    /** SQLite's {@code LOWER} without ICU: the ASCII letters alone. */
    public static String fold(String s) {
        char[] c = s.toCharArray();
        for (int i = 0; i < c.length; i++) {
            if (c[i] >= 'A' && c[i] <= 'Z') {
                c[i] = (char) (c[i] + 32);
            }
        }
        return new String(c);
    }

    /**
     * SQLite's {@code LIKE} without an {@code ESCAPE}: {@code %} any run, {@code _} any one character, ASCII letters in
     * either case, anything else itself.
     */
    public static boolean like(String pattern, String s) {
        return like(fold(pattern), 0, fold(s), 0);
    }

    private static boolean like(String p, int pi, String s, int si) {
        while (pi < p.length()) {
            char c = p.charAt(pi);
            if (c == '%') {
                while (pi < p.length() && p.charAt(pi) == '%') {
                    pi++;
                }
                if (pi == p.length()) {
                    return true;
                }
                for (int k = si; k <= s.length(); k++) {
                    if (like(p, pi, s, k)) {
                        return true;
                    }
                }
                return false;
            }
            if (si == s.length()) {
                return false;
            }
            if (c != '_' && c != s.charAt(si)) {
                return false;
            }
            pi++;
            si++;
        }
        return si == s.length();
    }
}
