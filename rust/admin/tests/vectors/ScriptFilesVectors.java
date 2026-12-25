import java.lang.reflect.Constructor;
import java.lang.reflect.InvocationTargetException;
import java.lang.reflect.Method;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.List;
import java.util.Map;
import java.util.TreeMap;

/**
 * The vectors of rust/admin/tests/script_files_vectors.rs, from the server jar's own {@code ScriptFiles}: {@code <out
 * file>}. Each path's {@code valid}, as {@code valid ? <path>} then {@code = true} or {@code = false}; then the checks
 * {@code write} and {@code rename} make before their transaction, each {@code write <case>} or {@code rename <case>}
 * then {@code ! <status> <error> <message> <details>} for a refusal, or {@code = passed} where the checks pass (the
 * transaction, on no database, not reached). Strings escaped as the admin vectors escape; details in key order. The
 * cases are named here and rebuilt by the Rust test from the same names. Run as {@code java -cp fastrsc-server.jar
 * ScriptFilesVectors.java <out file>}.
 */
public final class ScriptFilesVectors {

    static final String[] PATHS = {null, "", "a", "A", "_", ".", " ", "a/b", "/a", "a/", "a//b", ".a", " a", "a.", "a ",
        "_a", "a b", "a.b(c)-d", "scripts/old-cooker.ts", "a/b/c/d/e/f/g/h", "a/b/c/d/e/f/g/h/i", "x".repeat(64),
        "x".repeat(65), "x".repeat(64) + "/" + "y".repeat(64) + "/" + "z".repeat(64) + "/" + "w".repeat(5),
        "x".repeat(64) + "/" + "y".repeat(64) + "/" + "z".repeat(64) + "/" + "w".repeat(6), "é", "aé", "a\u0000", "a\\b",
        "a?b", "a*b", "a:b", "a\tb", "a\nb", "-a", "(a)", "a/.b", "a/ b", "a/_b", "\uD83D\uDE00", "a\u00A0b", "٣"};

    /** The write cases: path, text, base, api. */
    static Map<String, Object[]> writes() {
        Map<String, Object[]> w = new TreeMap<>();
        w.put("bad_path", new Object[] {"a//b", "x", 0L, 9});
        w.put("null_path", new Object[] {null, "x", 0L, 9});
        w.put("null_text", new Object[] {"a", null, 0L, 9});
        w.put("nul_text", new Object[] {"a", "x\u0000y", 0L, 9});
        w.put("api_negative", new Object[] {"a", "x", 0L, -1});
        w.put("api_zero", new Object[] {"a", "x", 0L, 0});
        w.put("api_now", new Object[] {"a", "x", 0L, fastrsc.backbone.admin.HostedBots.API});
        w.put("api_next", new Object[] {"a", "x", 0L, fastrsc.backbone.admin.HostedBots.API + 1});
        w.put("most_bytes", new Object[] {"a", "x".repeat(128 * 1024), 0L, 9});
        w.put("past_most_bytes", new Object[] {"a", "x".repeat(128 * 1024 + 1), 0L, 9});
        w.put("past_most_multibyte", new Object[] {"a", "é".repeat(64 * 1024 + 1), 0L, 9});
        w.put("most_multibyte", new Object[] {"a", "é".repeat(64 * 1024), 0L, 9});
        w.put("bad_path_and_text", new Object[] {"", null, 0L, -1});
        w.put("empty_text", new Object[] {"a", "", 0L, 9});
        return w;
    }

    /** The rename cases: from, to. */
    static Map<String, String[]> renames() {
        Map<String, String[]> r = new TreeMap<>();
        r.put("same", new String[] {"a/b", "a/b"});
        r.put("bad_from", new String[] {".a", "b"});
        r.put("bad_to", new String[] {"a", "b/"});
        r.put("null_to", new String[] {"a", null});
        r.put("other", new String[] {"a", "b"});
        r.put("case", new String[] {"a", "A"});
        return r;
    }

    public static void main(String[] args) throws Exception {
        Class<?> files = Class.forName("fastrsc.backbone.admin.ScriptFiles");
        Method valid = files.getDeclaredMethod("valid", String.class);
        Constructor<?> make = files.getDeclaredConstructor(Class.forName("fastrsc.backbone.Database"));
        make.setAccessible(true);
        Object none = make.newInstance((Object) null);
        Method write = files.getDeclaredMethod("write", long.class, String.class, String.class, long.class, int.class);
        Method rename = files.getDeclaredMethod("rename", long.class, String.class, String.class, long.class);
        List<String> out = new ArrayList<>();
        for (String p : PATHS) {
            out.add("valid ? " + (p == null ? "null" : escape(p)));
            out.add("= " + valid.invoke(null, p));
        }
        for (Map.Entry<String, Object[]> e : writes().entrySet()) {
            Object[] a = e.getValue();
            out.add("write " + e.getKey());
            out.add(call(() -> write.invoke(none, 1L, a[0], a[1], a[2], a[3])));
        }
        for (Map.Entry<String, String[]> e : renames().entrySet()) {
            String[] a = e.getValue();
            out.add("rename " + e.getKey());
            out.add(call(() -> rename.invoke(none, 1L, a[0], a[1], 0L)));
        }
        Files.write(Path.of(args[0]), out, StandardCharsets.UTF_8);
    }

    interface Call {
        Object run() throws Exception;
    }

    /** A refusal before the transaction, or {@code passed} where the transaction is reached (a null database). */
    static String call(Call c) throws Exception {
        try {
            c.run();
            throw new IllegalStateException("returned with no database");
        } catch (InvocationTargetException e) {
            Throwable t = e.getCause();
            if (t instanceof NullPointerException) {
                return "= passed";
            }
            if (t.getClass().getSimpleName().equals("HostedRefused")) {
                Class<?> k = t.getClass();
                @SuppressWarnings("unchecked")
                Map<String, Object> details = new TreeMap<>((Map<String, Object>) k.getMethod("details").invoke(t));
                return "! " + k.getMethod("status").invoke(t) + " " + k.getMethod("error").invoke(t) + " "
                        + escape(t.getMessage()) + " " + details;
            }
            throw e;
        }
    }

    /** {@code s} on one line: {@code \\}, {@code \r}, {@code \n}, and other controls below space and DEL as {@code \xHH}. */
    static String escape(String s) {
        StringBuilder b = new StringBuilder();
        s.codePoints().forEach(c -> {
            if (c == '\\') {
                b.append("\\\\");
            } else if (c == '\r') {
                b.append("\\r");
            } else if (c == '\n') {
                b.append("\\n");
            } else if (c < 0x20 || c == 0x7F) {
                b.append(String.format("\\x%02x", c));
            } else {
                b.appendCodePoint(c);
            }
        });
        return b.toString();
    }
}
