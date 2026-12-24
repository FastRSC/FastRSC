import java.util.ArrayList;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.function.Supplier;
import tools.jackson.databind.JsonNode;
import tools.jackson.databind.ObjectMapper;
import tools.jackson.databind.json.JsonMapper;

/**
 * Writes the vectors of the map's JSON reading and writing (json-vectors.txt): how Jackson, as the map hub and the map
 * links use it (a default {@code JsonMapper}), reads each input into a tree and what each accessor the map's code calls
 * answers of each node, and how it writes the values the hub's events carry. Run against the server's jar:
 *
 * <pre>java -cp fastrsc-server.jar rust/map/tests/vectors/JsonVectors.java &gt; rust/map/tests/vectors/json-vectors.txt</pre>
 *
 * Each line is tab-separated: {@code read <input> <outcome>} with the tree's dump or the failure's class, then {@code
 * node <path> <accessor> <answer>} lines for each node of the tree; {@code write <kind> <input> <output>}.
 */
public class JsonVectors {

    private static final ObjectMapper MAPPER = JsonMapper.builder().build();

    public static void main(String[] args) {
        String[] inputs = {
            "0", "-1", "7", "2147483647", "2147483648", "-2147483648", "-2147483649", "9223372036854775807",
            "9223372036854775808", "-9223372036854775809", "123456789012345678901234567890", "1.5", "-1.5", "2.0", "1e3",
            "1E-2", "-0", "-0.0", "0.1", "1e400", "3.9999999999999999", "\"5\"", "\"-12\"", "\"abc\"", "\"\"", "\"true\"",
            "\"false\"", "\"TRUE\"", "\"1.5\"", "\" 5\"", "\"0x10\"", "\"9223372036854775808\"", "true", "false", "null",
            "[]", "{}", "[1,\"a\",null,true,1.5,[2],{\"b\":3}]", "{\"a\":1,\"b\":\"x\",\"c\":null,\"d\":[1,2],\"e\":{\"f\":true}}",
            "{\"a\":1,\"a\":2}", "{\"b\":1,\"a\":2,\"b\":3}", "\"\\u00e9\\n\\t\\\"\\\\\\/\\b\\f\\r\\u0001\\u001f\\u007f\\u2028\"",
            "\"\\ud83d\\ude00\"", "\"\u00e9\u4e2d\"", " [ 1 , 2 ] ", "1 2", "[1,]", "{\"a\":1,}", "{a:1}", "'a'", "", "   ",
            "[1", "{\"a\"", "nul", "01", "1.", ".5", "+1", "NaN", "\"\\x\"", "\"a\nb\"", "[[[[[[[[[[1]]]]]]]]]]",
            "{\"op\":\"inspect\",\"key\":12}", "{\"op\":\"follow\",\"name\":null}", "{\"op\":\"follow\"}",
            "{\"id\":5,\"user\":7,\"store\":\"bot\",\"characterId\":3,\"character\":\"Al\",\"edits\":[{\"k\":\"a\",\"v\":1.50}],\"version\":\"00000000000000ab\"}",
            "{\"e\":\"tick\",\"d\":{\"tick\":1,\"full\":true,\"players\":{\"u\":[[1,0,120,650,\"Alpha\",2,null,10,10,3,\"look\"]]}}}",
            "[1.0,1.10,100.0,1e7,1.0e-5,123456789.123,0.000123,1e21,1e-7]",
            "[9007199254740993,4.9e-324,1.7976931348623157e308]",
        };
        for (String in : inputs) {
            JsonNode n;
            try {
                n = MAPPER.readTree(in);
            } catch (RuntimeException e) {
                System.out.println("read\t" + esc(in) + "\tfails\t" + e.getClass().getSimpleName());
                continue;
            }
            if (n == null) {
                System.out.println("read\t" + esc(in) + "\tnull");
                continue;
            }
            System.out.println("read\t" + esc(in) + "\tok\t" + esc(n.toString()));
            nodes("", n);
            nodes("/missing", n.path("missing"));
            nodes("/0x", n.path(0));
        }
        Object[] values = {
            "plain", "", "\u00e9\u4e2d", "\"\\/", "\b\f\n\r\t", "\u0000\u0001\u001f\u007f\u0080\u2028\u2029", "\ud83d\ude00",
            "\ud83d", "</script>", 0, -1, Integer.MAX_VALUE, Long.MIN_VALUE, 0L, true, false, 1.0, 1.5, -0.0, 1e21, 1e-7,
            123456789.123, 0.1, 100.0, 1e7, Double.MIN_VALUE, Double.MAX_VALUE,
        };
        for (Object v : values) {
            System.out.println("write\t" + v.getClass().getSimpleName() + "\t" + esc(String.valueOf(v)) + "\t"
                    + esc(MAPPER.writeValueAsString(v)));
        }
        Map<String, Object> m = new LinkedHashMap<>();
        m.put("b", 1);
        m.put("a", List.of(true, "x", 2L));
        m.put("n", null);
        List<Object> nested = new ArrayList<>();
        nested.add(new long[] {1, 2, 3});
        nested.add(Map.of("k", "v"));
        m.put("c", nested);
        System.out.println("write\tMap\t-\t" + esc(MAPPER.writeValueAsString(m)));
    }

    private static void nodes(String path, JsonNode n) {
        out(path, "kind", () -> n.getNodeType().toString());
        out(path, "isNull", () -> String.valueOf(n.isNull()));
        out(path, "isMissingNode", () -> String.valueOf(n.isMissingNode()));
        out(path, "isArray", () -> String.valueOf(n.isArray()));
        out(path, "isObject", () -> String.valueOf(n.isObject()));
        out(path, "isIntegralNumber", () -> String.valueOf(n.isIntegralNumber()));
        out(path, "isInt", () -> String.valueOf(n.isInt()));
        out(path, "isLong", () -> String.valueOf(n.isLong()));
        out(path, "isString", () -> String.valueOf(n.isString()));
        out(path, "isBoolean", () -> String.valueOf(n.isBoolean()));
        out(path, "size", () -> String.valueOf(n.size()));
        out(path, "asString()", n::asString);
        out(path, "asString(d)", () -> n.asString("D"));
        out(path, "asInt()", () -> String.valueOf(n.asInt()));
        out(path, "asInt(-1)", () -> String.valueOf(n.asInt(-1)));
        out(path, "asLong()", () -> String.valueOf(n.asLong()));
        out(path, "asLong(0)", () -> String.valueOf(n.asLong(0)));
        out(path, "asBoolean(false)", () -> String.valueOf(n.asBoolean(false)));
        out(path, "asBoolean(true)", () -> String.valueOf(n.asBoolean(true)));
        out(path, "toString", n::toString);
        out(path, "has(a)", () -> String.valueOf(n.has("a")));
        out(path, "hasNonNull(a)", () -> String.valueOf(n.hasNonNull("a")));
        out(path, "get(a)", () -> String.valueOf(n.get("a")));
        out(path, "get(0)", () -> String.valueOf(n.get(0)));
        out(path, "iterate", () -> {
            StringBuilder b = new StringBuilder();
            for (JsonNode c : n) {
                b.append(c).append(';');
            }
            return b.toString();
        });
        if (n.isArray() || n.isObject()) {
            int i = 0;
            for (var e : n.isObject() ? n.properties() : List.<Map.Entry<String, JsonNode>>of()) {
                nodes(path + "/" + e.getKey(), e.getValue());
            }
            if (n.isArray()) {
                for (JsonNode c : n) {
                    nodes(path + "/" + i++, c);
                }
            }
        }
    }

    private static void out(String path, String what, Supplier<String> f) {
        String answer;
        try {
            answer = "ok\t" + esc(f.get());
        } catch (RuntimeException e) {
            answer = "fails\t" + e.getClass().getSimpleName();
        }
        System.out.println("node\t" + esc(path) + "\t" + what + "\t" + answer);
    }

    /** {@code s} on one line: backslash, tab, newline and every other character below 0x20 or a surrogate escaped. */
    private static String esc(String s) {
        StringBuilder b = new StringBuilder();
        for (int i = 0; i < s.length(); i++) {
            char c = s.charAt(i);
            if (c == '\\') {
                b.append("\\\\");
            } else if (c < 0x20 || c == 0x7f || Character.isSurrogate(c)) {
                b.append(String.format("\\u%04x", (int) c));
            } else {
                b.append(c);
            }
        }
        return b.toString();
    }
}
