package fastrsc.world.defs;

import org.json.JSONArray;
import org.json.JSONObject;

/**
 * {@code new JSONObject(text)} (org.json 20190722), read faster for plain JSON: the same objects, arrays and values,
 * each object's keys put in the text's order, each bare literal through {@link JSONObject#stringToValue}. Text that
 * steps outside plain JSON, where {@code JSONTokener} is lenient or fails (comments, single quotes, unquoted keys or
 * strings, elided elements, {@code ;} or {@code =>}, a repeated key, a non-finite number, a NUL), is read by org.json
 * itself, which then reads it or fails as it always does.
 */
public final class JsonText {

    private final String s;
    private int at;

    private JsonText(String s) {
        this.s = s;
    }

    /** Not plain JSON: org.json reads the text. */
    private static final class Lenient extends RuntimeException {
        Lenient() {
            super(null, null, false, false);
        }
    }

    private static final Lenient LENIENT = new Lenient();

    public static JSONObject object(String text) {
        try {
            JsonText t = new JsonText(text);
            if (t.clean() != '{') {
                throw LENIENT;
            }
            return t.object();
        } catch (Lenient e) {
            return new JSONObject(text);
        }
    }

    /** The next character past whitespace, consumed; 0 at the end. */
    private char clean() {
        while (at < s.length()) {
            char c = s.charAt(at++);
            if (c > ' ') {
                if (c == '/' || c == '#') {
                    throw LENIENT;
                }
                return c;
            }
            if (c == 0) {
                throw LENIENT;
            }
        }
        return 0;
    }

    /** After its {@code {}. */
    private JSONObject object() {
        JSONObject o = new JSONObject();
        char c = clean();
        if (c == '}') {
            return o;
        }
        while (true) {
            if (c != '"') {
                throw LENIENT;
            }
            String key = string();
            if (clean() != ':') {
                throw LENIENT;
            }
            if (o.opt(key) != null) {
                throw LENIENT;
            }
            o.put(key, value(clean()));
            c = clean();
            if (c == '}') {
                return o;
            }
            if (c != ',') {
                throw LENIENT;
            }
            c = clean();
            if (c == '}') {
                return o;
            }
        }
    }

    /** After its {@code [}. */
    private JSONArray array() {
        JSONArray a = new JSONArray();
        char c = clean();
        if (c == ']') {
            return a;
        }
        while (true) {
            if (c == ',' || c == ']' || c == 0) {
                throw LENIENT;
            }
            a.put(value(c));
            c = clean();
            if (c == ']') {
                return a;
            }
            if (c != ',') {
                throw LENIENT;
            }
            c = clean();
            if (c == ']') {
                return a;
            }
        }
    }

    /** The value that starts with {@code c}, consumed. */
    private Object value(char c) {
        switch (c) {
            case '"':
                return string();
            case '{':
                return object();
            case '[':
                return array();
            case 0:
            case '\'':
                throw LENIENT;
            default:
                return literal();
        }
    }

    /** {@code nextValue}'s bare text from the character before {@code at}, as {@code stringToValue} reads it. */
    private Object literal() {
        int from = at - 1;
        while (at < s.length()) {
            char c = s.charAt(at);
            if (c < ' ' || ",:]}/\\\"[{;=#".indexOf(c) >= 0) {
                break;
            }
            at++;
        }
        String text = s.substring(from, at).trim();
        if (text.isEmpty()) {
            throw LENIENT;
        }
        Object v = JSONObject.stringToValue(text);
        if (v instanceof String || (v instanceof Double d && (d.isInfinite() || d.isNaN()))
                || (v instanceof Float f && (f.isInfinite() || f.isNaN()))) {
            throw LENIENT;
        }
        return v;
    }

    /** After its opening quote: {@code nextString}'s text up to the closing one. */
    private String string() {
        int from = at;
        while (at < s.length()) {
            char c = s.charAt(at++);
            if (c == '"') {
                return s.substring(from, at - 1);
            }
            if (c == '\\') {
                return escaped(from);
            }
            if (c == '\n' || c == '\r' || c == 0) {
                throw LENIENT;
            }
        }
        throw LENIENT;
    }

    /** The rest of a string from {@code from}, its first escape's backslash just read. */
    private String escaped(int from) {
        StringBuilder b = new StringBuilder(s.length() - from);
        b.append(s, from, at - 1);
        at--;
        while (at < s.length()) {
            char c = s.charAt(at++);
            if (c == '"') {
                return b.toString();
            }
            if (c == '\n' || c == '\r' || c == 0) {
                throw LENIENT;
            }
            if (c != '\\') {
                b.append(c);
                continue;
            }
            if (at >= s.length()) {
                throw LENIENT;
            }
            char e = s.charAt(at++);
            switch (e) {
                case 'b' -> b.append('\b');
                case 't' -> b.append('\t');
                case 'n' -> b.append('\n');
                case 'f' -> b.append('\f');
                case 'r' -> b.append('\r');
                case '"', '\'', '\\', '/' -> b.append(e);
                case 'u' -> {
                    if (at + 4 > s.length()) {
                        throw LENIENT;
                    }
                    int v = 0;
                    for (int i = 0; i < 4; i++) {
                        int d = Character.digit(s.charAt(at++), 16);
                        if (d < 0) {
                            throw LENIENT;
                        }
                        v = v * 16 + d;
                    }
                    b.append((char) v);
                }
                default -> throw LENIENT;
            }
        }
        throw LENIENT;
    }
}
