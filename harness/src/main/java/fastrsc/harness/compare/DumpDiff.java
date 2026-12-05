package fastrsc.harness.compare;

import java.util.ArrayList;
import java.util.LinkedHashMap;
import java.util.LinkedHashSet;
import java.util.List;
import java.util.Map;
import java.util.Set;
import tools.jackson.databind.JsonNode;

/**
 * Differences between two {@code dump()} JSON documents, as paths to the differing values. An array
 * whose elements are objects with a key is matched by it, so one entity added or removed does not shift
 * every later one: the {@value #KEY} field (a player's username, an npc's index), else purpose and
 * owner (an RNG row), else x and y (a ground tile).
 */
public final class DumpDiff {

    static final String KEY = "key";

    public record Entry(String path, String expected, String actual) {

        @Override
        public String toString() {
            return path + ": " + expected + " / " + actual;
        }
    }

    private DumpDiff() {}

    public static List<Entry> diff(JsonNode expected, JsonNode actual, int limit) {
        List<Entry> out = new ArrayList<>();
        walk("", expected, actual, out, limit);
        return out;
    }

    private static void walk(String path, JsonNode e, JsonNode a, List<Entry> out, int limit) {
        if (out.size() >= limit) {
            return;
        }
        if (e == null || a == null || e.isNull() || a.isNull()) {
            if (!same(e, a)) {
                out.add(new Entry(path, text(e), text(a)));
            }
            return;
        }
        if (e.isObject() && a.isObject()) {
            Set<String> names = new LinkedHashSet<>(e.propertyNames());
            names.addAll(a.propertyNames());
            for (String n : names) {
                walk(path.isEmpty() ? n : path + "/" + n, e.get(n), a.get(n), out, limit);
            }
            return;
        }
        if (e.isArray() && a.isArray()) {
            Map<String, JsonNode> ek = keyed(e);
            Map<String, JsonNode> ak = keyed(a);
            if (ek != null && ak != null) {
                Set<String> keys = new LinkedHashSet<>(ek.keySet());
                keys.addAll(ak.keySet());
                for (String k : keys) {
                    walk(path + "/" + k, ek.get(k), ak.get(k), out, limit);
                }
                return;
            }
            for (int i = 0; i < Math.max(e.size(), a.size()); i++) {
                walk(path + "/" + i, i < e.size() ? e.get(i) : null, i < a.size() ? a.get(i) : null, out, limit);
            }
            return;
        }
        if (!e.equals(a)) {
            out.add(new Entry(path, text(e), text(a)));
        }
    }

    private static boolean same(JsonNode e, JsonNode a) {
        boolean eNone = e == null || e.isNull();
        boolean aNone = a == null || a.isNull();
        return eNone && aNone;
    }

    private static Map<String, JsonNode> keyed(JsonNode array) {
        Map<String, JsonNode> out = new LinkedHashMap<>();
        for (JsonNode n : array.values()) {
            String k = n.isObject() ? key(n) : null;
            if (k == null || out.put(k, n) != null) {
                return null;
            }
        }
        return out;
    }

    private static String key(JsonNode n) {
        JsonNode k = n.get(KEY);
        if (k != null) {
            return k.isValueNode() ? k.asString() : k.toString();
        }
        String pair = pair(n, "purpose", "owner");
        return pair != null ? pair : pair(n, "x", "y");
    }

    private static String pair(JsonNode n, String first, String second) {
        JsonNode a = n.get(first);
        JsonNode b = n.get(second);
        return a != null && b != null && a.isValueNode() && b.isValueNode() ? a.asString() + "," + b.asString() : null;
    }

    private static String text(JsonNode n) {
        return n == null ? "absent" : n.toString();
    }
}
