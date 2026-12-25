package fastrsc.tools.deviations;

import java.io.IOException;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.Comparator;
import java.util.List;
import java.util.Map;
import java.util.TreeMap;
import java.util.regex.Matcher;
import java.util.regex.Pattern;

/**
 * {@code docs/deviations.md} from {@code docs/deviations.tsv}: the template's text with {@code {{summary}}} and
 * {@code {{body}}} replaced. The summary counts each reason's deviations by verdict, and all of them by what the bot can
 * observe; the body groups the deviations by reason, in {@link Register#REASONS}' order, each group a table and then
 * each deviation in full, by number, its Java tests and code and then the Rust port's.
 * Usage: {@code Render <tsv> <template> <out>}.
 */
public final class Render {

    private static final Pattern U = Pattern.compile("U(\\d+)");

    private Render() {}

    public static void main(String[] args) throws IOException {
        List<Register.Row> rows = Register.read(Path.of(args[0]));
        String template = Files.readString(Path.of(args[1]), StandardCharsets.UTF_8);
        Files.writeString(Path.of(args[2]), render(rows, template), StandardCharsets.UTF_8);
    }

    /** U-numbers by number, then the D- names alphabetically. */
    static final Comparator<Register.Row> ORDER = Comparator
        .comparing((Register.Row r) -> !r.id().startsWith("U"))
        .thenComparingInt(r -> {
            Matcher m = U.matcher(r.id());
            return m.matches() ? Integer.parseInt(m.group(1)) : 0;
        })
        .thenComparing(Register.Row::id);

    public static String render(List<Register.Row> rows, String template) {
        return template.replace("{{summary}}", summary(rows)).replace("{{body}}", body(rows));
    }

    private static String summary(List<Register.Row> rows) {
        StringBuilder b = new StringBuilder("| Reason | Deviations |");
        Register.VERDICTS.forEach(v -> b.append(' ').append(capital(v)).append(" |"));
        b.append("\n|---|---|").append("---|".repeat(Register.VERDICTS.size())).append('\n');
        int[] total = new int[Register.VERDICTS.size() + 1];
        for (Map.Entry<String, String> reason : Register.REASONS.entrySet()) {
            List<Register.Row> in = rows.stream().filter(r -> r.reason().equals(reason.getKey())).toList();
            b.append("| [").append(reason.getValue()).append("](#").append(anchor(reason.getValue())).append(") | ").append(in.size()).append(" |");
            total[0] += in.size();
            for (int v = 0; v < Register.VERDICTS.size(); v++) {
                String verdict = Register.VERDICTS.get(v);
                long n = in.stream().filter(r -> r.verdict().equals(verdict)).count();
                total[v + 1] += (int) n;
                b.append(' ').append(n).append(" |");
            }
            b.append('\n');
        }
        b.append("| All | ").append(total[0]).append(" |");
        for (int v = 0; v < Register.VERDICTS.size(); v++) {
            b.append(' ').append(total[v + 1]).append(" |");
        }
        b.append('\n');
        Map<String, List<String>> byVerdict = new TreeMap<>();
        rows.stream().sorted(ORDER).forEach(r -> byVerdict.computeIfAbsent(r.verdict(), k -> new java.util.ArrayList<>()).add(link(r)));
        for (String verdict : Register.VERDICTS) {
            List<String> ids = byVerdict.get(verdict);
            if (ids != null && !verdict.equals("no counterpart")) {
                b.append("\n**").append(capital(verdict)).append(":** ").append(String.join(", ", ids)).append(".\n");
            }
        }
        b.append("\n| Bot | Deviations |\n|---|---|\n");
        for (String tag : Register.BOT) {
            b.append("| ").append(tag).append(" | ").append(rows.stream().filter(r -> r.botTag().equals(tag)).count()).append(" |\n");
        }
        for (String tag : Register.BOT) {
            List<String> ids = rows.stream().filter(r -> r.botTag().equals(tag)).sorted(ORDER).map(Render::link).toList();
            if (!ids.isEmpty() && !tag.equals("none")) {
                b.append("\n**Bot ").append(tag).append(":** ").append(String.join(", ", ids)).append(".\n");
            }
        }
        return b.toString().strip();
    }

    private static String body(List<Register.Row> rows) {
        StringBuilder b = new StringBuilder();
        for (Map.Entry<String, String> reason : Register.REASONS.entrySet()) {
            List<Register.Row> in = rows.stream().filter(r -> r.reason().equals(reason.getKey())).sorted(ORDER).toList();
            if (in.isEmpty()) {
                continue;
            }
            b.append("## ").append(reason.getValue()).append("\n\n");
            b.append("| | Deviation | Decided | Recordings | Bot |\n|---|---|---|---|---|\n");
            for (Register.Row r : in) {
                b.append("| ").append(link(r)).append(" | ").append(r.title()).append(" | ").append(r.decided()).append(" | ")
                    .append(r.verdict()).append(" | ").append(r.botTag()).append(" |\n");
            }
            b.append('\n');
            for (Register.Row r : in) {
                b.append("### ").append(r.id()).append(". ").append(r.title()).append("\n\n");
                b.append("- **Upstream:** ").append(r.upstream()).append('\n');
                b.append("- **fastrsc:** ").append(r.fastrsc()).append('\n');
                b.append("- **Decided:** ").append(r.decided()).append('\n');
                b.append("- **Recordings (").append(r.verdict()).append("):** ").append(evidence(r.evidence())).append('\n');
                b.append("- **Tests:** ").append(code(java(r.testList()))).append('\n');
                b.append("- **Code:** ").append(code(java(r.siteList()))).append('\n');
                b.append("- **Rust tests:** ").append(code(rust(r.testList()))).append('\n');
                b.append("- **Rust code:** ").append(code(rust(r.siteList()))).append('\n');
                b.append("- **Corpus:** ").append(r.corpus()).append('\n');
                b.append("- **Bot (").append(r.botTag()).append("):** ").append(r.botNote()).append("\n\n");
            }
        }
        return b.toString().strip();
    }

    private static String evidence(String cell) {
        String[] items = cell.split(" ; ");
        if (items.length == 1) {
            return cell;
        }
        StringBuilder b = new StringBuilder();
        for (String item : items) {
            b.append("\n  - ").append(item.strip());
        }
        return b.toString();
    }

    private static List<String> java(List<String> items) {
        return items.stream().filter(i -> !Register.Row.rust(i)).toList();
    }

    private static List<String> rust(List<String> items) {
        return items.stream().filter(Register.Row::rust).toList();
    }

    private static String code(List<String> items) {
        if (items.isEmpty()) {
            return "none";
        }
        return String.join(", ", items.stream().map(i -> "`" + i + "`").toList());
    }

    private static String link(Register.Row r) {
        return "[" + r.id() + "](#" + anchor(r.id() + ". " + r.title()) + ")";
    }

    /** GitHub's heading anchor: lower case, punctuation but hyphens and underscores dropped, spaces as hyphens. */
    static String anchor(String heading) {
        StringBuilder b = new StringBuilder();
        for (char c : heading.toLowerCase(java.util.Locale.ROOT).toCharArray()) {
            if (Character.isLetterOrDigit(c) || c == '-' || c == '_') {
                b.append(c);
            } else if (c == ' ') {
                b.append('-');
            }
        }
        return b.toString();
    }

    private static String capital(String s) {
        return Character.toUpperCase(s.charAt(0)) + s.substring(1);
    }
}
