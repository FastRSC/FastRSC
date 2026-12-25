package fastrsc.tools.deviations;

import java.io.IOException;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.regex.Pattern;

/**
 * {@code docs/deviations.tsv}: one row per place fastrsc deliberately differs from upstream, under a header line naming
 * the columns. A cell holds no tab or line break; lists in a cell are separated by "; " ({@code tests}, {@code sites})
 * or " ; " ({@code evidence}). The {@code bot} cell is one of {@link #BOT}, a colon, and what the bot would notice.
 */
public final class Register {

    public static final List<String> COLUMNS = List.of("id", "title", "upstream", "fastrsc", "reason", "decided", "evidence",
        "verdict", "tests", "sites", "corpus", "bot");

    /** A row's id: upstream-bugs.md's number, or a D- name for a deviation it has none for. */
    public static final Pattern ID = Pattern.compile("U\\d+|D-[a-z0-9]+(?:-[a-z0-9]+)*");

    /** Why each deviation was made, in the order docs/deviations.md groups them, with each group's heading. */
    public static final Map<String, String> REASONS = reasons();

    /** What Jagex's recordings say of each: {@code supports}, {@code contradicts}, {@code no evidence}, {@code no counterpart}. */
    public static final List<String> VERDICTS = List.of("supports", "contradicts", "no evidence", "no counterpart");

    /**
     * What headless-bot-java, which plays on upstream and on fastrsc, can observe of each: {@code none}; {@code plays}, a
     * fixed path it could rely on, whose legitimate play works on both; {@code plans}, a rate, timing or number it
     * estimates or times against; {@code reads}, text, menu options or an order it matches.
     */
    public static final List<String> BOT = List.of("none", "plays", "plans", "reads");

    private static Map<String, String> reasons() {
        Map<String, String> m = new LinkedHashMap<>();
        m.put("recordings", "As Jagex's recordings show");
        m.put("dupe", "Item integrity");
        m.put("hardening", "What a hostile client can do to the server");
        m.put("client", "Client crashes, desyncs and garbled packets");
        m.put("sessions", "Player handling and sessions");
        m.put("persistence", "Persistence");
        m.put("exception", "Upstream's code throws");
        m.put("implementation", "Other implementation errors");
        m.put("launch", "Launch decisions: accounts, imports, worlds");
        return m;
    }

    /** One deviation. */
    public record Row(String id, String title, String upstream, String fastrsc, String reason, String decided, String evidence,
                      String verdict, String tests, String sites, String corpus, String bot) {

        /** The bot cell's tag, before its first colon; the whole cell when it has none. */
        public String botTag() {
            int colon = bot.indexOf(':');
            return colon < 0 ? bot : bot.substring(0, colon);
        }

        /** What the bot would notice: the bot cell after its tag's colon, or empty. */
        public String botNote() {
            int colon = bot.indexOf(':');
            return colon < 0 ? "" : bot.substring(colon + 1).strip();
        }

        /**
         * The test entries: a Java test class's simple name, or its name after a package suffix ({@code rev69.ChatTest}),
         * with an optional {@code #method}; or a Rust test file's path, {@code rust/<crate>/tests/<file>.rs}, with an
         * optional {@code #fn}.
         */
        public List<String> testList() {
            return split(tests, "; ");
        }

        /** The main-source files, relative to the repository: the Java modules' and the Rust port's. */
        public List<String> siteList() {
            return split(sites, "; ");
        }

        /** Whether a test entry or a site is the Rust port's. */
        public static boolean rust(String entry) {
            return entry.startsWith("rust/");
        }

        /** A test entry without its {@code #method} or {@code #fn}: its class, or its Rust file. */
        public static String testFile(String entry) {
            int hash = entry.indexOf('#');
            return hash < 0 ? entry : entry.substring(0, hash);
        }

        private static List<String> split(String cell, String separator) {
            if (cell.isBlank() || cell.equals("none")) {
                return List.of();
            }
            return Arrays.stream(cell.split(Pattern.quote(separator))).map(String::strip).toList();
        }
    }

    private Register() {}

    public static List<Row> read(Path tsv) throws IOException {
        List<String> lines = Files.readAllLines(tsv, StandardCharsets.UTF_8);
        if (lines.isEmpty() || !lines.getFirst().equals(String.join("\t", COLUMNS))) {
            throw new IOException(tsv + ": the first line must name the columns: " + String.join(" ", COLUMNS));
        }
        List<Row> rows = new ArrayList<>();
        for (int n = 1; n < lines.size(); n++) {
            String line = lines.get(n);
            if (line.isBlank()) {
                continue;
            }
            String[] c = line.split("\t", -1);
            if (c.length != COLUMNS.size()) {
                throw new IOException(tsv + ":" + (n + 1) + ": " + c.length + " cells, not " + COLUMNS.size());
            }
            rows.add(new Row(c[0], c[1], c[2], c[3], c[4], c[5], c[6], c[7], c[8], c[9], c[10], c[11]));
        }
        return rows;
    }
}
