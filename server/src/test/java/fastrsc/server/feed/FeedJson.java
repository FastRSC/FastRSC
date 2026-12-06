package fastrsc.server.feed;

import java.nio.charset.StandardCharsets;
import java.util.ArrayList;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;

/** The feed's frames read back as a map service reads them: objects, arrays, strings, longs, null. */
final class FeedJson {

    private final String s;
    private int i;

    private FeedJson(String s) {
        this.s = s;
    }

    /** One frame, a line. */
    @SuppressWarnings("unchecked")
    static Map<String, Object> frame(byte[] line) {
        FeedJson j = new FeedJson(new String(line, StandardCharsets.UTF_8).trim());
        Object v = j.value();
        if (j.i != j.s.length()) {
            throw new IllegalArgumentException("text after the frame at " + j.i + ": " + j.s);
        }
        return (Map<String, Object>) v;
    }

    private Object value() {
        char c = s.charAt(i);
        switch (c) {
            case '{' -> {
                i++;
                Map<String, Object> o = new LinkedHashMap<>();
                if (s.charAt(i) == '}') {
                    i++;
                    return o;
                }
                while (true) {
                    String k = string();
                    expect(':');
                    o.put(k, value());
                    if (s.charAt(i) == ',') {
                        i++;
                    } else {
                        expect('}');
                        return o;
                    }
                }
            }
            case '[' -> {
                i++;
                List<Object> a = new ArrayList<>();
                if (s.charAt(i) == ']') {
                    i++;
                    return a;
                }
                while (true) {
                    a.add(value());
                    if (s.charAt(i) == ',') {
                        i++;
                    } else {
                        expect(']');
                        return a;
                    }
                }
            }
            case '"' -> {
                return string();
            }
            case 'n' -> {
                i += 4;
                return null;
            }
            case 't' -> {
                i += 4;
                return true;
            }
            case 'f' -> {
                i += 5;
                return false;
            }
            default -> {
                int from = i;
                while (i < s.length() && (Character.isDigit(s.charAt(i)) || s.charAt(i) == '-')) {
                    i++;
                }
                return Long.parseLong(s.substring(from, i));
            }
        }
    }

    private String string() {
        expect('"');
        StringBuilder b = new StringBuilder();
        while (s.charAt(i) != '"') {
            char c = s.charAt(i++);
            if (c == '\\') {
                char e = s.charAt(i++);
                switch (e) {
                    case 'n' -> b.append('\n');
                    case 'r' -> b.append('\r');
                    case 't' -> b.append('\t');
                    case 'u' -> {
                        b.append((char) Integer.parseInt(s.substring(i, i + 4), 16));
                        i += 4;
                    }
                    default -> b.append(e);
                }
            } else {
                b.append(c);
            }
        }
        i++;
        return b.toString();
    }

    private void expect(char c) {
        if (s.charAt(i) != c) {
            throw new IllegalArgumentException("expected " + c + " at " + i + ": " + s);
        }
        i++;
    }

    /**
     * The world as a map service keeps it from the frames: each class's rows by key, a full frame replacing them, a
     * delta's {@code u} adding or replacing, {@code p} patching, {@code r} removing.
     */
    static final class Model {
        final Map<String, Map<Long, List<Object>>> classes = new LinkedHashMap<>();
        final List<Map<String, Object>> chat = new ArrayList<>();
        final List<List<Long>> bubbles = new ArrayList<>();
        final List<List<Object>> projectiles = new ArrayList<>();
        final List<List<Long>> ticks = new ArrayList<>();
        final List<List<Long>> memory = new ArrayList<>();
        long tick = -1;
        int fulls;

        Model() {
            for (String c : List.of("players", "npcs", "ground", "objects", "walls")) {
                classes.put(c, new LinkedHashMap<>());
            }
        }

        @SuppressWarnings("unchecked")
        void apply(Map<String, Object> frame) {
            if (!"tick".equals(frame.get("e"))) {
                return;
            }
            Map<String, Object> d = (Map<String, Object>) frame.get("d");
            long t = (Long) d.get("tick");
            if (t <= tick && !Boolean.TRUE.equals(d.get("full"))) {
                throw new AssertionError("tick " + t + " after " + tick);
            }
            tick = t;
            boolean full = Boolean.TRUE.equals(d.get("full"));
            if (full) {
                fulls++;
            }
            for (Map.Entry<String, Map<Long, List<Object>>> c : classes.entrySet()) {
                Map<String, Object> delta = (Map<String, Object>) d.get(c.getKey());
                Map<Long, List<Object>> rows = c.getValue();
                if (full) {
                    rows.clear();
                }
                if (delta == null) {
                    continue;
                }
                for (Object u : (List<Object>) delta.getOrDefault("u", List.of())) {
                    List<Object> row = new ArrayList<>((List<Object>) u);
                    rows.put((Long) row.getFirst(), row);
                }
                for (Object p : (List<Object>) delta.getOrDefault("p", List.of())) {
                    List<Object> patch = (List<Object>) p;
                    List<Object> row = rows.get((Long) patch.getFirst());
                    if (row == null) {
                        throw new AssertionError(c.getKey() + ": a patch of a row not held: " + patch);
                    }
                    for (int k = 1; k < patch.size(); k += 2) {
                        int col = (int) (long) (Long) patch.get(k);
                        while (row.size() <= col) {
                            row.add(null);
                        }
                        row.set(col, patch.get(k + 1));
                    }
                    while (!row.isEmpty() && row.getLast() == null) {
                        row.removeLast();
                    }
                }
                for (Object r : (List<Object>) delta.getOrDefault("r", List.of())) {
                    if (rows.remove((Long) r) == null) {
                        throw new AssertionError(c.getKey() + ": a removal of a row not held: " + r);
                    }
                }
            }
            for (Object line : (List<Object>) d.getOrDefault("chat", List.of())) {
                chat.add((Map<String, Object>) line);
            }
            for (Object b : (List<Object>) d.getOrDefault("bubbles", List.of())) {
                bubbles.add(((List<Object>) b).stream().map(v -> (Long) v).toList());
            }
            for (Object p : (List<Object>) d.getOrDefault("projectiles", List.of())) {
                projectiles.add(List.copyOf((List<Object>) p));
            }
            for (Object r : (List<Object>) d.getOrDefault("ticks", List.of())) {
                ticks.add(new ArrayList<>(((List<Object>) r).stream().map(v -> (Long) v).toList()));
            }
            for (Object r : (List<Object>) d.getOrDefault("memory", List.of())) {
                memory.add(new ArrayList<>(((List<Object>) r).stream().map(v -> (Long) v).toList()));
            }
        }

        Map<Long, List<Object>> rows(String cls) {
            return classes.get(cls);
        }

        /** A row's column, null past its end. */
        static Object col(List<Object> row, int col) {
            return col < row.size() ? row.get(col) : null;
        }
    }
}
