package fastrsc.server.player;

import java.util.ArrayList;
import java.util.HashMap;
import java.util.List;
import java.util.Map;

/**
 * The part of {@code org.json} (server/lib/json-20190722.jar) the test fixtures read. An object is a
 * {@code HashMap} filled in document order, as {@code JSONObject} keeps one, so iterating its keys
 * follows the same hash order the reference's fixture loops do. Numbers become Integer, Long or
 * Double as {@code JSONObject.stringToValue} picks.
 */
final class Json {

    private final String s;
    private int i;

    private Json(String s) {
        this.s = s;
    }

    /** One object; anything else is a {@link JsonException}. */
    static Map<String, Object> object(String text) {
        Json j = new Json(text);
        j.ws();
        Map<String, Object> o = j.object();
        j.ws();
        if (j.i != j.s.length()) {
            throw j.error("text after the object");
        }
        return o;
    }

    static final class JsonException extends RuntimeException {
        private static final long serialVersionUID = 1L;

        JsonException(String message) {
            super(message, null, false, false);
        }
    }

    private JsonException error(String what) {
        return new JsonException(what + " at " + i);
    }

    private void ws() {
        while (i < s.length() && s.charAt(i) <= ' ') {
            i++;
        }
    }

    private char next() {
        if (i >= s.length()) {
            throw error("unexpected end");
        }
        return s.charAt(i++);
    }

    private Map<String, Object> object() {
        if (next() != '{') {
            throw error("A JSONObject text must begin with '{'");
        }
        Map<String, Object> o = new HashMap<>();
        ws();
        if (s.startsWith("}", i)) {
            i++;
            return o;
        }
        while (true) {
            ws();
            String key = string();
            ws();
            if (next() != ':') {
                throw error("Expected a ':' after a key");
            }
            ws();
            Object v = value();
            if (o.containsKey(key)) {
                throw error("Duplicate key \"" + key + "\"");
            }
            o.put(key, v);
            ws();
            char c = next();
            if (c == '}') {
                return o;
            }
            if (c != ',') {
                throw error("Expected a ',' or '}'");
            }
        }
    }

    private List<Object> array() {
        next();
        List<Object> a = new ArrayList<>();
        ws();
        if (s.startsWith("]", i)) {
            i++;
            return a;
        }
        while (true) {
            ws();
            a.add(value());
            ws();
            char c = next();
            if (c == ']') {
                return a;
            }
            if (c != ',') {
                throw error("Expected a ',' or ']'");
            }
        }
    }

    private Object value() {
        char c = s.charAt(i);
        if (c == '{') {
            return object();
        }
        if (c == '[') {
            return array();
        }
        if (c == '"') {
            return string();
        }
        int start = i;
        while (i < s.length() && ",:]}/\\\"[{;=#".indexOf(s.charAt(i)) < 0 && s.charAt(i) > ' ') {
            i++;
        }
        String t = s.substring(start, i);
        if (t.isEmpty()) {
            throw error("Missing value");
        }
        return literal(t);
    }

    /** {@code JSONObject.stringToValue}: true, false, null, a number, else the bare string. */
    private static Object literal(String t) {
        if (t.equalsIgnoreCase("true")) {
            return Boolean.TRUE;
        }
        if (t.equalsIgnoreCase("false")) {
            return Boolean.FALSE;
        }
        if (t.equalsIgnoreCase("null")) {
            return null;
        }
        char c = t.charAt(0);
        if ((c >= '0' && c <= '9') || c == '-') {
            try {
                if (t.contains(".") || t.contains("e") || t.contains("E") || t.equals("-0")) {
                    return Double.valueOf(t);
                }
                long l = Long.parseLong(t);
                if (l >= Integer.MIN_VALUE && l <= Integer.MAX_VALUE) {
                    return (int) l;
                }
                return l;
            } catch (NumberFormatException e) {
                return t;
            }
        }
        return t;
    }

    private String string() {
        if (next() != '"') {
            throw error("A key must be a string");
        }
        StringBuilder b = new StringBuilder();
        while (true) {
            char c = next();
            if (c == '"') {
                return b.toString();
            }
            if (c == '\\') {
                char e = next();
                switch (e) {
                    case 'b' -> b.append('\b');
                    case 't' -> b.append('\t');
                    case 'n' -> b.append('\n');
                    case 'f' -> b.append('\f');
                    case 'r' -> b.append('\r');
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
    }

    /** {@code JSONObject.getInt}: a number's int value, or a string parsed as one. */
    static int getInt(Object v) {
        if (v instanceof Number n) {
            return n.intValue();
        }
        if (v instanceof String t) {
            return Integer.parseInt(t);
        }
        throw new JsonException("not a number: " + v);
    }

    @SuppressWarnings("unchecked")
    static List<Object> getArray(Object v) {
        if (v instanceof List<?> l) {
            return (List<Object>) l;
        }
        throw new JsonException("not a JSONArray: " + v);
    }

    @SuppressWarnings("unchecked")
    static Map<String, Object> getObject(Object v) {
        if (v instanceof Map<?, ?> m) {
            return (Map<String, Object>) m;
        }
        throw new JsonException("not a JSONObject: " + v);
    }
}
