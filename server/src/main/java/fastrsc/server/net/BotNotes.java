package fastrsc.server.net;

import java.nio.charset.StandardCharsets;
import java.util.ArrayList;
import java.util.List;

/**
 * A hosted bot's notes as the engine sends them ({@link EngineFrames#NOTES}, bot_lang's notes.rs): its status and its log's
 * entries, each line a template's index and its values, read into the JSON a page reads (docs/hosted-engine.md §13.1). A
 * line is {@code {"t", "v"}}, the template's index in its program's {@code templates} and the values between its fixed
 * parts, {@code {"parts", "v"}} with the parts given in its place, or {@code {"text"}} for a text given whole; a value a
 * number, {@code true} or {@code false}, a text, or a def {@code {"def", "id", "name"}}. A status is {@code {"md",
 * "lines"}}, an entry {@code {"tick", "md", "line"}}. Bytes that do not read are {@link EngineFrames.Malformed}. Written
 * by hand, as the world's module compiles this too. A deliberate deviation (design §2, D-hosted-engine).
 */
public final class BotNotes {

    /** A line given as a text, whole. */
    static final long TEXT_LINE = 0xFFFFFFFFL;

    static final int MARKDOWN = 1;

    private static final String[] DEF_KINDS = {"item", "npc", "scenery", "wall", "prayer", "spell"};

    private static final char[] HEX = "0123456789abcdef".toCharArray();

    private BotNotes() {}

    /** A def's name, by its kind's number (bot_lang's api.rs {@code DEF_KINDS}) and its id; null for none. */
    public interface Names {
        String of(int kind, int id);

        Names NONE = (kind, id) -> null;
    }

    /** A status's bytes as a page reads it, each def given its name where {@code names} has one; {@code null} for no bytes. */
    public static String status(byte[] b, Names names) {
        return status(b, names, null);
    }

    /**
     * As {@link #status(byte[], Names)}, each template's line given its fixed parts from {@code templates} ({@link
     * #parts}) in place of its index: a status that needs no program, as a bot's row keeps it once it stopped. A
     * template it does not have is its values alone, between empty parts.
     */
    public static String status(byte[] b, Names names, List<List<String>> templates) {
        if (b.length == 0) {
            return "null";
        }
        EngineFrames.In in = new EngineFrames.In(b);
        StringBuilder o = new StringBuilder("{\"md\":").append((in.u8() & MARKDOWN) != 0).append(",\"lines\":[");
        int n = in.u8();
        for (int i = 0; i < n; i++) {
            if (i > 0) {
                o.append(',');
            }
            line(o, in, names, templates);
        }
        done(in);
        return o.append("]}").toString();
    }

    /** A log entry's bytes as a page reads it, each def given its name where {@code names} has one. */
    public static String entry(byte[] b, Names names) {
        EngineFrames.In in = new EngineFrames.In(b);
        StringBuilder o = new StringBuilder("{\"tick\":").append(in.u32());
        o.append(",\"md\":").append((in.u8() & MARKDOWN) != 0).append(",\"line\":");
        line(o, in, names, null);
        done(in);
        return o.append('}').toString();
    }

    private static void line(StringBuilder o, EngineFrames.In in, Names names, List<List<String>> templates) {
        long t = in.u32();
        int n = in.u8();
        if (t == TEXT_LINE) {
            if (n != 1) {
                throw new EngineFrames.Malformed("a note's text line of " + n + " values");
            }
            value(o.append("{\"text\":"), in, names);
            o.append('}');
            return;
        }
        if (templates == null) {
            o.append("{\"t\":").append(t);
        } else {
            List<String> parts = t < templates.size() ? templates.get((int) t) : null;
            o.append("{\"parts\":[");
            for (int i = 0; i <= n; i++) {
                if (i > 0) {
                    o.append(',');
                }
                quote(o, parts != null && parts.size() == n + 1 ? parts.get(i) : "");
            }
            o.append(']');
        }
        o.append(",\"v\":[");
        for (int i = 0; i < n; i++) {
            if (i > 0) {
                o.append(',');
            }
            value(o, in, names);
        }
        o.append("]}");
    }

    private static void value(StringBuilder o, EngineFrames.In in, Names names) {
        int tag = in.u8();
        switch (tag) {
            case 0 -> o.append("\"undefined\"");
            case 1 -> o.append("\"null\"");
            case 2 -> o.append("false");
            case 3 -> o.append("true");
            case 4, 7 -> {
                double x = Double.longBitsToDouble(in.u64());
                if (Double.isNaN(x)) {
                    o.append("\"NaN\"");
                } else if (Double.isInfinite(x)) {
                    o.append(x > 0 ? "\"Infinity\"" : "\"-Infinity\"");
                } else if (x == Math.rint(x) && Math.abs(x) < 0x1p53) {
                    o.append((long) x);
                } else {
                    o.append(x);
                }
            }
            case 5 -> quote(o, new String(in.bytes(in.u16()), StandardCharsets.UTF_8));
            case 6 -> {
                int kind = in.u8();
                int id = (int) in.u32();
                o.append("{\"def\":\"").append(kind < DEF_KINDS.length ? DEF_KINDS[kind] : "item").append("\",\"id\":").append(id);
                String name = names.of(kind, id);
                if (name != null) {
                    quote(o.append(",\"name\":"), name);
                }
                o.append('}');
            }
            default -> throw new EngineFrames.Malformed("a note's value of tag " + tag);
        }
    }

    private static void done(EngineFrames.In in) {
        if (in.left() != 0) {
            throw new EngineFrames.Malformed(in.left() + " B past a note");
        }
    }

    /** {@code s} as a JSON string onto {@code o}. */
    static StringBuilder quote(StringBuilder o, String s) {
        o.append('"');
        for (int i = 0; i < s.length(); i++) {
            char c = s.charAt(i);
            switch (c) {
                case '"' -> o.append("\\\"");
                case '\\' -> o.append("\\\\");
                case '\n' -> o.append("\\n");
                case '\r' -> o.append("\\r");
                case '\t' -> o.append("\\t");
                default -> {
                    if (c < 0x20 || c == 0x2028 || c == 0x2029) {
                        o.append("\\u").append(HEX[c >> 12]).append(HEX[(c >> 8) & 15]).append(HEX[(c >> 4) & 15]).append(HEX[c & 15]);
                    } else {
                        o.append(c);
                    }
                }
            }
        }
        return o.append('"');
    }

    /**
     * A program's templates, the JSON of its IR's top-level {@code templates} as it stands there, a list of each one's
     * fixed parts; {@code []} for none or for an IR that does not read.
     */
    public static String templates(String ir) {
        try {
            Scan s = new Scan(ir);
            s.space();
            if (!s.eat('{')) {
                return "[]";
            }
            s.space();
            if (s.eat('}')) {
                return "[]";
            }
            do {
                s.space();
                String key = s.string();
                s.space();
                s.expect(':');
                s.space();
                int from = s.at;
                s.skipValue();
                if (key.equals("templates")) {
                    return ir.substring(from, s.at);
                }
                s.space();
            } while (s.eat(','));
        } catch (IllegalArgumentException | IndexOutOfBoundsException e) {
            return "[]";
        }
        return "[]";
    }

    /** Templates' JSON ({@link #templates}) read: each one's fixed parts; none for JSON that does not read so. */
    public static List<List<String>> parts(String templates) {
        List<List<String>> out = new ArrayList<>();
        try {
            Scan s = new Scan(templates);
            s.space();
            s.expect('[');
            s.space();
            if (s.eat(']')) {
                return out;
            }
            do {
                s.space();
                s.expect('[');
                List<String> parts = new ArrayList<>();
                s.space();
                if (!s.eat(']')) {
                    do {
                        s.space();
                        parts.add(s.string());
                        s.space();
                    } while (s.eat(','));
                    s.expect(']');
                }
                out.add(List.copyOf(parts));
                s.space();
            } while (s.eat(','));
            s.expect(']');
        } catch (IllegalArgumentException | IndexOutOfBoundsException e) {
            return List.of();
        }
        return out;
    }

    /** A reader of JSON text: its strings read, any other value stepped over. */
    private static final class Scan {
        final String s;
        int at;

        Scan(String s) {
            this.s = s;
        }

        void space() {
            while (at < s.length() && (s.charAt(at) == ' ' || s.charAt(at) == '\n' || s.charAt(at) == '\r' || s.charAt(at) == '\t')) {
                at++;
            }
        }

        boolean eat(char c) {
            if (at < s.length() && s.charAt(at) == c) {
                at++;
                return true;
            }
            return false;
        }

        void expect(char c) {
            if (!eat(c)) {
                throw new IllegalArgumentException("expected " + c + " at " + at);
            }
        }

        String string() {
            expect('"');
            StringBuilder o = new StringBuilder();
            while (true) {
                char c = s.charAt(at++);
                if (c == '"') {
                    return o.toString();
                }
                if (c != '\\') {
                    o.append(c);
                    continue;
                }
                char e = s.charAt(at++);
                switch (e) {
                    case 'b' -> o.append('\b');
                    case 'f' -> o.append('\f');
                    case 'n' -> o.append('\n');
                    case 'r' -> o.append('\r');
                    case 't' -> o.append('\t');
                    case 'u' -> {
                        o.append((char) Integer.parseInt(s, at, at + 4, 16));
                        at += 4;
                    }
                    default -> o.append(e);
                }
            }
        }

        /** Past the value here: a string, or anything else up to its end at the depth it began. */
        void skipValue() {
            if (s.charAt(at) == '"') {
                string();
                return;
            }
            int depth = 0;
            while (at < s.length()) {
                char c = s.charAt(at);
                if (c == '"') {
                    string();
                    continue;
                }
                if (c == '[' || c == '{') {
                    depth++;
                } else if (c == ']' || c == '}') {
                    if (depth == 0) {
                        return;
                    }
                    depth--;
                    if (depth == 0) {
                        at++;
                        return;
                    }
                } else if (c == ',' && depth == 0) {
                    return;
                }
                at++;
            }
        }
    }
}
