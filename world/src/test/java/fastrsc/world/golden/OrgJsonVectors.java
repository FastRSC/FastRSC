package fastrsc.world.golden;

import java.io.IOException;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.List;
import java.util.function.Supplier;
import org.json.JSONArray;
import org.json.JSONException;
import org.json.JSONObject;

/**
 * What org.json makes of texts the definition files could hold, for the Rust port's reader ({@code rust/world}'s
 * {@code org_json}) to be held to: {@code OrgJsonVectors <file>} writes, for each text, the tree {@code new JSONObject}
 * builds (each value with its class) or its exception's message, and what the getters the loaders use answer for each
 * of its keys.
 */
public final class OrgJsonVectors {

    private OrgJsonVectors() {
    }

    private static final List<String> TEXTS = List.of(
            "{\"a\": 1, \"b\": -2, \"c\": 3000000000, \"d\": 1.5, \"e\": 1e3, \"f\": -0, \"g\": 0.0, \"h\": 007}",
            "{\"t\": true, \"f\": FALSE, \"n\": null, \"s\": \"x\\\"y\\\\z\\/\\u00e9\\n\\t\"}",
            "{\"a\": [1, [2, {\"b\": []}], {}], \"c\": {\"d\": [ ]},}",
            "{\"a\": [1, 2,], \"b\": 3,}",
            "{\"a\": 1} trailing",
            "{a: b, 'c': 'd', \"e\" : [1,,2], \"f\": 1; \"g\": 2}",
            "{\"a\": hello world, \"b\": 1e999, \"c\": -}",
            "{\"a\": \"\\u-001\"}",
            "{\"a\": \"12\", \"b\": \"1.9\", \"c\": \"-1.9e2\", \"d\": \"abc\", \"e\": \"12abc\", \"f\": \"1e999\", \"g\": \" 1\"}",
            "{\"a\": \"true\", \"b\": \"FALSE\", \"c\": \"yes\", \"d\": 1, \"e\": 0, \"f\": \"\", \"g\": \"null\"}",
            "{\"a\": 2147483647, \"b\": 2147483648, \"c\": -2147483649, \"d\": 9223372036854775807, \"e\": 9223372036854775808}",
            "{\"a\": \"2147483648\", \"b\": \"9223372036854775808\", \"c\": \"-99999999999999999999\", \"d\": \"4294967297\"}",
            "{\"a\": 1.9, \"b\": -1.9, \"c\": 3e9, \"d\": 1e19, \"e\": 123456789012.5, \"f\": 1234567890123.75, \"g\": 0.1e1}",
            "{\"a\": \"123456789012345.75\", \"b\": \"1.5e20\", \"c\": \"-0\", \"d\": \"-0.0\", \"e\": \"1e-5\", \"f\": \"12345678901234e2\"}",
            "{\"a\": \"1.\", \"b\": \".5\", \"c\": \"-\", \"d\": \"-.5\", \"e\": \"0x10\", \"f\": \"1e\", \"g\": \"1.2.3\", \"h\": \"+1\"}",
            "{\"a\": 0x10, \"b\": 1., \"c\": .5, \"d\": +1, \"e\": 1e, \"f\": 1_000, \"g\": 01.50, \"h\": -007, \"i\": 1E2, \"j\": -0.0}",
            "{\"a\": NaN, \"b\": Infinity, \"c\": -Infinity, \"d\": TRUE, \"e\": Null, \"f\": nil}",
            "{\"a\": {\"b\": {\"c\": [true, false, null, \"x\", 1, 2.5, 3000000000]}}}",
            "{\"k\": 1, \"k\": 2}",
            "{\"a\": 1 \"b\": 2}",
            "{\"a\" 1}",
            "{\"a\": }",
            "{\"a\": 1",
            "{\"a\": [1, 2",
            "{\"a\": [1 2]}",
            "{\"a\": \"unterminated",
            "{\"a\": \"new\nline\"}",
            "{\"a\": \"bad \\q escape\"}",
            "{\"a\": \"\\u12\"}",
            "{\"a\": \"\\u00zz\"}",
            "{null: 1}",
            "{: 1}",
            "{\"\": 1}",
            "{\"a\" = 1, \"b\" => 2}",
            "{\"a\": 'single', b: unquoted text here, \"c\": un\"quoted}",
            "{\"a\": [,], \"b\": [,1], \"c\": [1,,], \"d\": [[]]}",
            "",
            "   ",
            "[1, 2]",
            "x{\"a\": 1}",
            " \t\r\n{ \"a\" :\t1\r\n}\r\n",
            "{\"a\": 1}{\"b\": 2}",
            "{}",
            "{\"caf\u00e9\": \"\u00fcber\", \"\u20ac\": \"\ud83d\ude00\"}",
            "{\"a\": \"tab\there\", \"b\": \"\\b\\f\\r\\'\"}",
            "{\"a\": 1, /* comment */ \"b\": 2}",
            "{\"a\": 1, // comment\n \"b\": 2}",
            "{\"a\": 1, # comment\n \"b\": 2}",
            "{\"a\":1,\"b\":{\"a\":1,\"c\":[{\"id\":1},{\"id\":\"2\"},{\"id\":2.5}]}}",
            "{\"Aa\": 1, \"BB\": 2, \"zebra\": 3, \"apple\": 4, \"id\": 5, \"name\": 6, \"x\": 7, \"y\": 8, \"direction\": 9, "
                    + "\"type\": 10, \"start\": 11, \"min\": 12, \"max\": 13, \"amount\": 14, \"respawn\": 15, \"pos\": 16}");

    public static void main(String[] args) throws IOException {
        StringBuilder out = new StringBuilder();
        for (String text : TEXTS) {
            out.append("text ").append(quote(text)).append('\n');
            JSONObject o;
            try {
                o = new JSONObject(text);
            } catch (JSONException e) {
                out.append("error ").append(quote(e.getMessage())).append('\n');
                continue;
            }
            out.append("tree ").append(render(o)).append('\n');
            String[] names = JSONObject.getNames(o);
            for (String k : names == null ? new String[0] : names) {
                out.append("key ").append(quote(k))
                        .append(" int=").append(got(() -> Integer.toString(o.getInt(k))))
                        .append(" long=").append(got(() -> Long.toString(o.getLong(k))))
                        .append(" boolean=").append(got(() -> Boolean.toString(o.getBoolean(k))))
                        .append(" string=").append(got(() -> quote(o.getString(k))))
                        .append(" array=").append(got(() -> Integer.toString(o.getJSONArray(k).length())))
                        .append(" object=").append(got(() -> Integer.toString(o.getJSONObject(k).length())))
                        .append('\n');
            }
        }
        Files.writeString(Path.of(args[0]), out, StandardCharsets.UTF_8);
    }

    private static String got(Supplier<String> getter) {
        try {
            return getter.get();
        } catch (JSONException e) {
            return "!" + quote(e.getMessage());
        }
    }

    private static String render(Object v) {
        return switch (v) {
            case Integer i -> "I" + i;
            case Long l -> "L" + l;
            case Double d -> "D" + String.format("%016x", Double.doubleToRawLongBits(d));
            case String s -> "S" + quote(s);
            case Boolean b -> "B" + b;
            case JSONObject o -> {
                StringBuilder out = new StringBuilder("{");
                String[] names = JSONObject.getNames(o);
                for (String k : names == null ? new String[0] : names) {
                    out.append(quote(k)).append(':').append(render(o.get(k))).append(',');
                }
                yield out.append('}').toString();
            }
            case JSONArray a -> {
                StringBuilder out = new StringBuilder("[");
                for (int i = 0; i < a.length(); i++) {
                    out.append(render(a.get(i))).append(',');
                }
                yield out.append(']').toString();
            }
            default -> v == JSONObject.NULL ? "N" : "?" + v.getClass().getName() + ":" + v;
        };
    }

    /** Printable ASCII as it is; a quote, a backslash and every other UTF-16 unit as {@code \}{@code uXXXX}. */
    private static String quote(String s) {
        StringBuilder out = new StringBuilder("\"");
        for (int i = 0; i < s.length(); i++) {
            char c = s.charAt(i);
            if (c < 0x20 || c > 0x7e || c == '"' || c == '\\') {
                out.append(String.format("\\u%04x", (int) c));
            } else {
                out.append(c);
            }
        }
        return out.append('"').toString();
    }
}
