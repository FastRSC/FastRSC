import fastrsc.server.net.BotNotes;
import fastrsc.server.net.EngineFrames;
import java.io.ByteArrayOutputStream;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.HexFormat;
import java.util.List;
import java.util.Random;

/**
 * The vectors of rust/server/tests/bot_notes_vectors.rs, from the server jar's own {@code BotNotes}: {@code <out file>}.
 * Each case two lines: {@code status <hex>}, {@code entry <hex>}, {@code kept <hex> <templates' UTF-8 in hex>},
 * {@code templates <IR's UTF-8 in hex>} or {@code parts <templates' UTF-8 in hex>}; then {@code = <answer>} (parts:
 * each template's parts joined by U+0001, templates by U+0002, in hex) or {@code ! <Malformed's message>}. Defs are
 * named by {@link #NAMES}. Notes well formed, cut short, run long and of unknown tags, from a seeded Random. Run as
 * {@code java -cp fastrsc-server.jar BotNotesVectors.java <out file>}.
 */
public final class BotNotesVectors {

    /** Kind 1's even ids and kind 4's ids below 3 are named, the names holding what a JSON string escapes. */
    static final BotNotes.Names NAMES = (kind, id) -> kind == 1 && id % 2 == 0 ? "Gob\"lin\\ " + id + "\u2028\t"
            : kind == 4 && id >= 0 && id < 3 ? "Prayer é" + id : null;

    static final HexFormat HEX = HexFormat.of();

    static final String[] TEXTS = {"", "hi", "a*\"b\"*", "\u0000\u001f\u007f", "line\nbreak\r\t", "é ü 😀", "\u2028\u2029",
        "x".repeat(300), "`code` **bold**", "\\"};

    static final double[] NUMBERS = {0, -0.0, 1, -1, 1.5, 0.1, 1e-7, 1e21, 123456789.125, 9007199254740992.0,
        9007199254740991.0, -9007199254740993.0, Double.NaN, Double.POSITIVE_INFINITY, Double.NEGATIVE_INFINITY,
        Double.MIN_VALUE, Double.MAX_VALUE, 3.0e-5, 12345, 2.5e15, 1.0e16};

    public static void main(String[] args) throws Exception {
        Random r = new Random(0x6e6f746573L);
        List<String> out = new ArrayList<>();
        for (int i = 0; i < 400; i++) {
            byte[] b = status(r);
            out.add("status " + HEX.formatHex(b));
            out.add(answer(() -> BotNotes.status(b, NAMES)));
        }
        for (int i = 0; i < 300; i++) {
            byte[] b = entry(r);
            out.add("entry " + HEX.formatHex(b));
            out.add(answer(() -> BotNotes.entry(b, NAMES)));
        }
        String[] templates = {"[]", "[[\"a \",\"\"],[\"Killed \\\"\",\" \",\", \",\"!\"]]", "[[\"\"],[\"x\",\"y\"],[\"p\",\"q\",\"r\"]]",
            "[[\"\\u00e9\\n\",\"\\t\"]]", "not json", "[[1]]"};
        for (int i = 0; i < 200; i++) {
            byte[] b = status(r);
            String t = templates[r.nextInt(templates.length)];
            out.add("kept " + HEX.formatHex(b) + " " + HEX.formatHex(t.getBytes(StandardCharsets.UTF_8)));
            List<List<String>> parts = BotNotes.parts(t);
            out.add(answer(() -> BotNotes.status(b, NAMES, parts)));
        }
        String[] irs = {"", "{}", "{\"version\":1}", "not json", "[1]", "{\"templates\":[]}",
            "{\"version\":1,\"body\":[{\"k\":\"x\",\"s\":\"]}\\\"\"}],\"templates\":[[\"a \",\"\"],[\"Killed \\\"\",\" \",\", \",\"!\"]],\"end\":2}",
            " { \"a\" : { \"templates\": [[\"no\"]] } , \"templates\" : [ [ \"yes\" , \"\\u0041\\\\\" ] ] , \"z\": 1 } ",
            "{\"a\":\"\\u00\",\"templates\":[]}", "{\"a\":[1,{\"b\":\"}\"}],\"templates\":[[\"\\ud83d\\ude00\"]]}",
            "{\"templates\":\"a string\"}", "{\"templates\":[[\"x\"]]", "{\"a\":1,\"templates\":7}", "{\"templates\":[[\"\\b\\f\\/\"]]}",
            "{\"a\" 1}", "{\"templates\":[[\"é\"],[]]}"};
        for (String ir : irs) {
            out.add("templates " + HEX.formatHex(ir.getBytes(StandardCharsets.UTF_8)));
            out.add("= " + BotNotes.templates(ir));
        }
        String[] parts = {"[]", "[ ]", "[[]]", "[[\"a\"],[\"b\",\"c\"]]", " [ [ \"a\" , \"b\" ] , [ ] ] ", "[[\"a\"]", "[[1]]",
            "[[\"\\u0041\\n\\\"\"]]", "[\"a\"]", "", "[[\"a\"]]x", "[[\"x\"],]"};
        for (String p : parts) {
            out.add("parts " + HEX.formatHex(p.getBytes(StandardCharsets.UTF_8)));
            StringBuilder s = new StringBuilder();
            List<List<String>> read = BotNotes.parts(p);
            for (int i = 0; i < read.size(); i++) {
                s.append(i > 0 ? "\u0002" : "").append(String.join("\u0001", read.get(i)));
            }
            out.add("= " + HEX.formatHex(s.toString().getBytes(StandardCharsets.UTF_8)));
        }
        Files.write(Path.of(args[0]), out);
    }

    interface Call {
        String run();
    }

    static String answer(Call c) {
        try {
            return "= " + c.run();
        } catch (EngineFrames.Malformed e) {
            return "! " + e.getMessage();
        }
    }

    static byte[] status(Random r) {
        ByteArrayOutputStream o = new ByteArrayOutputStream();
        if (r.nextInt(20) == 0) {
            return new byte[0];
        }
        o.write(r.nextInt(4));
        int n = r.nextInt(4);
        o.write(n);
        for (int i = 0; i < n; i++) {
            line(o, r);
        }
        return mangle(o.toByteArray(), r);
    }

    static byte[] entry(Random r) {
        ByteArrayOutputStream o = new ByteArrayOutputStream();
        u32(o, r.nextInt(5) == 0 ? r.nextLong() & 0xFFFFFFFFL : r.nextInt(100000));
        o.write(r.nextInt(4));
        line(o, r);
        return mangle(o.toByteArray(), r);
    }

    /** Most kept as made; some cut short, run long or given a tag past those known. */
    static byte[] mangle(byte[] b, Random r) {
        int k = r.nextInt(12);
        if (k == 0 && b.length > 0) {
            return java.util.Arrays.copyOf(b, r.nextInt(b.length));
        }
        if (k == 1) {
            byte[] longer = java.util.Arrays.copyOf(b, b.length + 1 + r.nextInt(3));
            return longer;
        }
        if (k == 2 && b.length > 0) {
            byte[] c = b.clone();
            c[r.nextInt(c.length)] = (byte) r.nextInt(256);
            return c;
        }
        return b;
    }

    static void line(ByteArrayOutputStream o, Random r) {
        if (r.nextInt(4) == 0) {
            u32(o, 0xFFFFFFFFL);
            o.write(r.nextInt(8) == 0 ? 2 : 1);
            value(o, r);
            return;
        }
        u32(o, r.nextInt(6) == 0 ? r.nextLong() & 0xFFFFFFFFL : r.nextInt(4));
        int n = r.nextInt(5);
        o.write(n);
        for (int i = 0; i < n; i++) {
            value(o, r);
        }
    }

    static void value(ByteArrayOutputStream o, Random r) {
        int tag = r.nextInt(8);
        o.write(tag);
        switch (tag) {
            case 4, 7 -> u64(o, Double.doubleToRawLongBits(r.nextInt(3) == 0 ? r.nextDouble() * Math.pow(10, r.nextInt(40) - 20)
                    : r.nextInt(5) == 0 ? Double.longBitsToDouble(r.nextLong()) : NUMBERS[r.nextInt(NUMBERS.length)]));
            case 5 -> {
                byte[] t = TEXTS[r.nextInt(TEXTS.length)].getBytes(StandardCharsets.UTF_8);
                if (r.nextInt(15) == 0) {
                    t = new byte[] {(byte) 0xff, 'a', (byte) 0xc3};
                }
                o.write(t.length >> 8);
                o.write(t.length);
                o.write(t, 0, t.length);
            }
            case 6 -> {
                o.write(r.nextInt(8));
                u32(o, r.nextInt(6) == 0 ? r.nextLong() & 0xFFFFFFFFL : r.nextInt(10));
            }
            default -> {}
        }
    }

    static void u32(ByteArrayOutputStream o, long v) {
        for (int s = 24; s >= 0; s -= 8) {
            o.write((int) (v >>> s) & 0xFF);
        }
    }

    static void u64(ByteArrayOutputStream o, long v) {
        u32(o, v >>> 32);
        u32(o, v & 0xFFFFFFFFL);
    }
}
