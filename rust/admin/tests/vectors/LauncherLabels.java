import java.lang.reflect.InvocationTargetException;
import java.lang.reflect.Method;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.List;

/**
 * The vectors of rust/admin/src/launchers.rs' label and code tests, from the server jar's own {@code Launchers}:
 * {@code <out file>}. Each code point's label {@code "a" + cp} kept or refused, as the ranges refused
 * ({@code hidden <first> <last>}, hexadecimal), then labels and typed user codes, each {@code label ? <input>} or
 * {@code typed ? <input>} followed by {@code = <answer>} or {@code ! <refusal's message>}, escaped as the admin vectors
 * escape. Run as {@code java -cp fastrsc-server.jar LauncherLabels.java <out file>}; the FORMAT table in launchers.rs
 * is this JDK's {@code Character.FORMAT} ranges.
 */
public final class LauncherLabels {

    static Method label;
    static Method typed;

    public static void main(String[] args) throws Exception {
        Class<?> launchers = Class.forName("fastrsc.backbone.admin.Launchers");
        label = launchers.getDeclaredMethod("label", String.class);
        label.setAccessible(true);
        typed = launchers.getDeclaredMethod("typed", String.class);
        typed.setAccessible(true);
        List<String> out = new ArrayList<>();
        int start = -1;
        for (int cp = 0; cp <= Character.MAX_CODE_POINT + 1; cp++) {
            boolean refused = cp <= Character.MAX_CODE_POINT
                    && call(label, "a" + new String(Character.toChars(cp))).startsWith("!");
            if (refused && start < 0) {
                start = cp;
            }
            if (!refused && start >= 0) {
                out.add(String.format("hidden %X %X", start, cp - 1));
                start = -1;
            }
        }
        String[] labels = {null, "", " ", "  home pc  ", "a", "x".repeat(64), "x".repeat(65), " " + "y".repeat(64) + "\t",
            "\uD83D\uDE00".repeat(32), "\uD83D\uDE00".repeat(32) + "z", "\uD83D\uDE00".repeat(31) + "z", "laptop\u202Eevil",
            "tab\there", "line\u2028two", "para\u2029two", "nbsp\u00A0inside", "\u00A0lead", "\u3000ideo\u3000", "zero\u200Bwidth", "soft\u00ADhyphen",
            "Ünïcödé machine", "a\u0085b", "a\u007Fb", "\u2003em space\u2003", "\uFEFFbom", "tag\uDB40\uDC01"};
        for (String l : labels) {
            out.add("label ? " + (l == null ? "null" : escape(l)));
            out.add(call(label, l));
        }
        String[] codes = {null, "", "abcd-efgh", " ab cd\tef\ngh ", "abcd\u000Befgh", "abcd\u00A0efgh", "ßbcd", "ıjkl",
            "ﬁxyz", "abcd\u2003efgh", "--a-b--", "ǆ", "ŉ"};
        for (String c : codes) {
            out.add("typed ? " + (c == null ? "null" : escape(c)));
            out.add(call(typed, c));
        }
        Files.write(Path.of(args[0]), out, StandardCharsets.UTF_8);
    }

    static String call(Method m, String in) throws Exception {
        try {
            return "= " + escape((String) m.invoke(null, in));
        } catch (InvocationTargetException e) {
            if (e.getCause() instanceof RuntimeException r && r.getClass().getSimpleName().equals("Refused")) {
                return "! " + escape(r.getMessage());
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
