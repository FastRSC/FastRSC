package fastrsc.world.reference;

import java.util.ArrayList;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.Objects;
import java.util.Set;

/**
 * The differences found between the reference and fastrsc, by area. Each area keeps its first
 * {@link #SHOWN} differences and counts the rest.
 */
final class Diff {

    static final int SHOWN = 40;

    private final Map<String, List<String>> shown = new LinkedHashMap<>();
    private final Map<String, Integer> counts = new LinkedHashMap<>();
    private final Map<String, Long> compared = new LinkedHashMap<>();

    void add(String area, String difference) {
        counts.merge(area, 1, Integer::sum);
        List<String> list = shown.computeIfAbsent(area, a -> new ArrayList<>());
        if (list.size() < SHOWN) {
            list.add(difference);
        }
    }

    /** Records that {@code n} values of {@code area} were compared. */
    void compared(String area, long n) {
        compared.merge(area, n, Long::sum);
    }

    int count() {
        return counts.values().stream().mapToInt(Integer::intValue).sum();
    }

    /** Compares two canonical values ({@link Canon}) under {@code path}. */
    void compare(String area, String path, Object ref, Object mine) {
        compared(area, 1);
        if (ref instanceof Map<?, ?> r && mine instanceof Map<?, ?> m) {
            for (Object k : r.keySet()) {
                if (!m.containsKey(k)) {
                    add(area, path + "." + k + ": only in the reference (" + abbrev(r.get(k)) + ")");
                } else {
                    compare(area, path + "." + k, r.get(k), m.get(k));
                }
            }
            for (Object k : m.keySet()) {
                if (!r.containsKey(k)) {
                    add(area, path + "." + k + ": only in fastrsc (" + abbrev(m.get(k)) + ")");
                }
            }
            return;
        }
        if (ref instanceof List<?> r && mine instanceof List<?> m) {
            if (r.size() != m.size()) {
                add(area, path + ": " + r.size() + " entries in the reference, " + m.size() + " in fastrsc");
            }
            for (int i = 0; i < Math.min(r.size(), m.size()); i++) {
                compare(area, path + "[" + i + "]", r.get(i), m.get(i));
            }
            return;
        }
        if (ref instanceof Set<?> r && mine instanceof Set<?> m) {
            if (!r.equals(m)) {
                add(area, path + ": sets differ, " + r.size() + " vs " + m.size());
            }
            return;
        }
        if (!Objects.equals(ref, mine)) {
            add(area, path + ": reference " + abbrev(ref) + ", fastrsc " + abbrev(mine));
        }
    }

    private static String abbrev(Object o) {
        String s = String.valueOf(o);
        return s.length() > 120 ? s.substring(0, 117) + "..." : s;
    }

    String report() {
        StringBuilder b = new StringBuilder();
        for (Map.Entry<String, Long> e : compared.entrySet()) {
            int n = counts.getOrDefault(e.getKey(), 0);
            b.append(String.format("  %-22s %10d compared, %d differ%n", e.getKey(), e.getValue(), n));
        }
        for (Map.Entry<String, List<String>> e : shown.entrySet()) {
            b.append("  ").append(e.getKey()).append(":\n");
            for (String d : e.getValue()) {
                b.append("    ").append(d).append('\n');
            }
            int more = counts.get(e.getKey()) - e.getValue().size();
            if (more > 0) {
                b.append("    ... ").append(more).append(" more\n");
            }
        }
        return b.toString();
    }
}
