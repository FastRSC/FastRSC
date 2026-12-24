import fastrsc.backbone.admin.LogQuery;
import fastrsc.backbone.admin.LoginHistoryReads;
import java.lang.reflect.Field;
import java.lang.reflect.InvocationTargetException;
import java.lang.reflect.Method;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.LinkedHashSet;
import java.util.List;
import java.util.Map;
import java.util.Set;
import java.util.regex.Pattern;

/**
 * The frozen vectors of the staff pages' pure logic (rust/admin/tests/staff_vectors.rs), from the server's jar:
 * {@code java -cp fastrsc-server.jar StaffVectors.java <in> <out>} reads each case of {@code <in>}
 * (rust/admin/tests/vectors/staff.txt, {@code ? <kind> <escaped input>}) and writes it to {@code <out>} with Java's
 * answer ({@code = }) or what it threw ({@code ! <simple class name>: <message>}):
 *
 * <ul>
 *   <li>{@code mask}: {@code StaffView.text} below the address capability: the IPv4 pattern's mask, then the IPv6 one's;
 *   <li>{@code address}: {@code StaffView.address} of a detail's key;
 *   <li>{@code range}: {@code LoginHistoryReads.Range.of}, as {@code lo hi};
 *   <li>{@code uuid}: {@code StaffEdits.uuid};
 *   <li>{@code query}: a {@code LogQuery} of a JSON object's fields ({@code from}, {@code to}, {@code actor}, {@code target},
 *       {@code party}, {@code kinds}, {@code worlds}, {@code realm}, {@code text}, {@code cursor}, {@code limit}), as
 *       {@code Json.write(args())}.
 * </ul>
 */
public final class StaffVectors {

    public static void main(String[] args) throws Exception {
        Class<?> view = Class.forName("fastrsc.backbone.admin.StaffView");
        Pattern v4 = (Pattern) field(view, "IPV4");
        Pattern v6 = (Pattern) field(view, "IPV6");
        String mask = (String) field(view, "MASK");
        Method address = view.getDeclaredMethod("address", String.class);
        address.setAccessible(true);
        Method uuid = Class.forName("fastrsc.backbone.admin.StaffEdits").getDeclaredMethod("uuid", String.class);
        uuid.setAccessible(true);
        Class<?> json = Class.forName("fastrsc.backbone.admin.Json");
        Method read = json.getDeclaredMethod("read", String.class);
        Method write = json.getDeclaredMethod("write", Object.class);
        read.setAccessible(true);
        write.setAccessible(true);
        Method queryArgs = LogQuery.class.getDeclaredMethod("args");
        queryArgs.setAccessible(true);

        StringBuilder w = new StringBuilder();
        for (String line : Files.readAllLines(Path.of(args[0]), StandardCharsets.UTF_8)) {
            if (!line.startsWith("? ")) {
                if (line.startsWith("#")) {
                    w.append(line).append('\n');
                }
                continue;
            }
            String rest = line.substring(2);
            int space = rest.indexOf(' ');
            String kind = rest.substring(0, space);
            String input = unescape(rest.substring(space + 1));
            w.append(line).append('\n');
            try {
                String answer = switch (kind) {
                    case "mask" -> v6.matcher(v4.matcher(input).replaceAll(mask)).replaceAll(mask);
                    case "address" -> String.valueOf(address.invoke(null, input));
                    case "range" -> {
                        LoginHistoryReads.Range r = LoginHistoryReads.Range.of(input);
                        yield r.lo() + " " + r.hi();
                    }
                    case "uuid" -> (String) uuid.invoke(null, input.equals("null") ? null : input);
                    case "query" -> {
                        @SuppressWarnings("unchecked")
                        Map<String, Object> m = (Map<String, Object>) read.invoke(null, input);
                        LogQuery q = new LogQuery(((Number) m.get("from")).longValue(), ((Number) m.get("to")).longValue(),
                                (String) m.get("actor"), (String) m.get("target"), (String) m.get("party"), strings(m.get("kinds")),
                                ints(m.get("worlds")), (String) m.get("realm"), (String) m.get("text"), (String) m.get("cursor"),
                                ((Number) m.get("limit")).intValue());
                        yield (String) write.invoke(null, queryArgs.invoke(q));
                    }
                    default -> throw new IllegalStateException("no kind " + kind);
                };
                w.append("= ").append(escape(answer)).append('\n');
            } catch (InvocationTargetException e) {
                thrown(w, e.getCause());
            } catch (IllegalArgumentException e) {
                thrown(w, e);
            } catch (RuntimeException e) {
                if (!e.getClass().getName().startsWith("fastrsc.")) {
                    throw e;
                }
                thrown(w, e);
            }
        }
        Files.writeString(Path.of(args[1]), w.toString(), StandardCharsets.UTF_8);
    }

    private static void thrown(StringBuilder w, Throwable t) {
        w.append("! ").append(t.getClass().getSimpleName()).append(": ").append(escape(String.valueOf(t.getMessage()))).append('\n');
    }

    private static Object field(Class<?> c, String name) throws Exception {
        Field f = c.getDeclaredField(name);
        f.setAccessible(true);
        return f.get(null);
    }

    private static Set<String> strings(Object v) {
        if (v == null) {
            return null;
        }
        Set<String> out = new LinkedHashSet<>();
        for (Object x : (List<?>) v) {
            out.add((String) x);
        }
        return out;
    }

    private static Set<Integer> ints(Object v) {
        if (v == null) {
            return null;
        }
        Set<Integer> out = new LinkedHashSet<>();
        for (Object x : (List<?>) v) {
            out.add(((Number) x).intValue());
        }
        return out;
    }

    /** A line's text: {@code \\}, {@code \r}, {@code \n}, {@code \t} and {@code \}{@code uHHHH} (a UTF-16 unit) unescaped. */
    static String unescape(String s) {
        StringBuilder b = new StringBuilder();
        for (int i = 0; i < s.length(); i++) {
            char c = s.charAt(i);
            if (c != '\\') {
                b.append(c);
                continue;
            }
            char e = s.charAt(++i);
            switch (e) {
                case '\\' -> b.append('\\');
                case 'r' -> b.append('\r');
                case 'n' -> b.append('\n');
                case 't' -> b.append('\t');
                case 'u' -> {
                    b.append((char) Integer.parseInt(s.substring(i + 1, i + 5), 16));
                    i += 4;
                }
                default -> throw new IllegalStateException("escape \\" + e);
            }
        }
        return b.toString();
    }

    /** {@code s} on one line: control characters and every unit past ASCII as {@code \}{@code uHHHH}. */
    static String escape(String s) {
        StringBuilder b = new StringBuilder();
        for (int i = 0; i < s.length(); i++) {
            char c = s.charAt(i);
            switch (c) {
                case '\\' -> b.append("\\\\");
                case '\r' -> b.append("\\r");
                case '\n' -> b.append("\\n");
                case '\t' -> b.append("\\t");
                default -> {
                    if (c < 0x20 || c >= 0x7f) {
                        b.append(String.format("\\u%04x", (int) c));
                    } else {
                        b.append(c);
                    }
                }
            }
        }
        return b.toString();
    }
}
