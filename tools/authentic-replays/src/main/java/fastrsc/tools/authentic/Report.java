package fastrsc.tools.authentic;

import java.io.IOException;
import java.io.PrintStream;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.Comparator;
import java.util.HashMap;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Locale;
import java.util.Map;
import java.util.TreeMap;
import java.util.regex.Matcher;
import java.util.regex.Pattern;
import java.util.stream.Collectors;
import java.util.stream.Stream;

/**
 * The report of where upstream is inauthentic (docs/upstream-inauthentic.md and .tsv), built from
 * the verdicts reviewed by hand ({@code review/verdicts-*.tsv}) and the evidence the other tasks
 * generate ({@code dialogue.tsv}, {@code dialogue-types.tsv}, {@code protocol.tsv}, {@code shops.tsv},
 * {@code experience.tsv}), through a template whose {@code <!-- name -->} markers it fills.
 *
 * <p>A verdict row is {@code key, category, verdict, upstream, refs, note[, jagex[, evidence[, title]]]}.
 * A text's key is {@code text:<kind>:<text>} and is its own evidence; other entries name their
 * evidence as {@code protocol:<finding>}, {@code shop:<finding>|<npc>} or {@code xp:<check>|<subject>},
 * several joined by {@code " ; "}. The message types are not reviewed one by one: every
 * {@code type differs} row of {@code dialogue-types.tsv} is an entry, its verdict set by a rule.
 *
 * <p>Usage: {@code Report <review dir> <evidence dir> <template> <out md> <out tsv> <listing dir>}.
 */
public final class Report {

    record Verdict(String key, String category, String verdict, String upstream, String refs, String note, String jagex,
                   String evidence, String title, String source) {}

    /** One row of an evidence file: its count, recordings, examples and other columns by name. */
    record Evidence(long count, int recordings, String examples, Map<String, String> columns) {}

    private final Map<String, Evidence> evidence = new HashMap<>();
    private final List<Verdict> verdicts = new ArrayList<>();
    private final List<Map<String, String>> typeRows = new ArrayList<>();
    private final Map<String, Integer> typeSummary = new LinkedHashMap<>();
    private final Map<String, String> ids = new HashMap<>();

    static final List<String> SECTIONS = List.of("protocol", "text", "missing", "channel", "type", "gameplay");
    static final Map<String, String> PREFIX = Map.of("protocol", "P", "text", "T", "missing", "M", "channel", "C", "type", "Y",
        "gameplay", "G");

    public static void main(String[] args) throws IOException {
        Path review = Path.of(args[0]);
        Path ev = Path.of(args[1]);
        Path template = Path.of(args[2]);
        Report r = new Report();
        r.readEvidence(ev);
        r.readVerdicts(review);
        r.assignIds();
        String md = r.render(Files.readString(template));
        Files.writeString(Path.of(args[3]), md);
        try (PrintStream tsv = new PrintStream(Files.newOutputStream(Path.of(args[4])), false, "UTF-8")) {
            r.writeTsv(tsv);
        }
        Path listing = Path.of(args[5]);
        Files.createDirectories(listing);
        try (PrintStream types = new PrintStream(Files.newOutputStream(listing.resolve("message-types.tsv")), false, "UTF-8")) {
            r.writeTypes(types);
        }
    }

    // ---- reading

    private static List<Map<String, String>> table(Path file) throws IOException {
        List<Map<String, String>> out = new ArrayList<>();
        if (!Files.exists(file)) {
            return out;
        }
        List<String> lines = Files.readAllLines(file).stream().filter(l -> !l.startsWith("#") && !l.isBlank()).toList();
        if (lines.isEmpty()) {
            return out;
        }
        String[] head = lines.getFirst().split("\t", -1);
        for (String line : lines.subList(1, lines.size())) {
            String[] f = line.split("\t", -1);
            Map<String, String> row = new LinkedHashMap<>();
            for (int i = 0; i < head.length; i++) {
                row.put(head[i], i < f.length ? f[i] : "");
            }
            out.add(row);
        }
        return out;
    }

    private void readEvidence(Path dir) throws IOException {
        for (Map<String, String> row : table(dir.resolve("dialogue.tsv"))) {
            evidence.put("text:" + row.get("kind") + ":" + row.get("text"), new Evidence(Long.parseLong(row.get("count")),
                Integer.parseInt(row.get("recordings")), row.get("examples"), row));
        }
        for (Map<String, String> row : table(dir.resolve("protocol.tsv"))) {
            evidence.put("protocol:" + row.get("finding"), new Evidence(Long.parseLong(row.get("packets")),
                Integer.parseInt(row.get("recordings")), row.get("examples"), row));
        }
        for (Map<String, String> row : table(dir.resolve("shops.tsv"))) {
            evidence.put("shop:" + row.get("finding") + "|" + row.get("npc"), new Evidence(Long.parseLong(row.get("packets")),
                Integer.parseInt(row.get("recordings")), row.get("examples"), row));
        }
        for (Map<String, String> row : table(dir.resolve("experience.tsv"))) {
            evidence.put("xp:" + row.get("check") + "|" + row.get("subject"), new Evidence(Long.parseLong(row.get("count")),
                Integer.parseInt(row.get("recordings")), row.get("examples"), row));
        }
        Path types = dir.resolve("dialogue-types.tsv");
        for (String line : Files.readAllLines(types)) {
            Matcher m = Pattern.compile("^# (.*): (\\d+)$").matcher(line);
            if (m.matches()) {
                typeSummary.put(m.group(1), Integer.parseInt(m.group(2)));
            }
        }
        for (Map<String, String> row : table(types)) {
            if (row.get("finding").startsWith("type")) {
                typeRows.add(row);
            }
        }
    }

    private void readVerdicts(Path dir) throws IOException {
        List<Path> files;
        try (Stream<Path> s = Files.list(dir)) {
            files = s.filter(p -> p.getFileName().toString().startsWith("verdicts-") && p.toString().endsWith(".tsv")).sorted().toList();
        }
        Map<String, Verdict> byKey = new LinkedHashMap<>();
        for (Path f : files) {
            for (String line : Files.readAllLines(f)) {
                if (line.isBlank() || line.startsWith("#")) {
                    continue;
                }
                String[] c = line.split("\t", -1);
                String key = c[0];
                Verdict v = new Verdict(key, c[1], c[2], c[3], c[4], c.length > 5 ? c[5] : "", c.length > 6 ? c[6] : "",
                    c.length > 7 ? c[7] : "", c.length > 8 ? c[8] : "", f.getFileName().toString());
                byKey.put(key, v);
            }
        }
        verdicts.addAll(byKey.values());
    }

    // ---- sections and ids

    static String section(Verdict v) {
        return switch (v.category()) {
            case "protocol" -> "protocol";
            case "missing" -> "missing";
            case "channel" -> "channel";
            case "type" -> "type";
            case "gameplay" -> "gameplay";
            default -> "text";
        };
    }

    private boolean kept(Verdict v) {
        return !v.verdict().equals("dropped");
    }

    private static final Map<String, Integer> VERDICT_ORDER = Map.of("clear", 0, "probable", 1, "can't tell", 2, "dropped", 3);

    /** Entries in report order: by section, then the protocol and gameplay entries as written, the rest by verdict and count. */
    private List<Verdict> ordered(String section) {
        List<Verdict> list = new ArrayList<>(verdicts.stream().filter(v -> kept(v) && section(v).equals(section)).toList());
        if (!section.equals("protocol") && !section.equals("gameplay")) {
            list.sort(Comparator.comparingInt((Verdict v) -> VERDICT_ORDER.getOrDefault(v.verdict(), 9))
                .thenComparing(Comparator.comparingLong(this::count).reversed()).thenComparing(Verdict::key));
        }
        return list;
    }

    private void assignIds() {
        for (String s : SECTIONS) {
            int n = 0;
            for (Verdict v : ordered(s)) {
                ids.put(v.key(), v.key().startsWith("protocol:") ? v.key().substring("protocol:".length()) : PREFIX.get(s) + ++n);
            }
        }
    }

    private List<String> evidenceKeys(Verdict v) {
        if (!v.evidence().isBlank()) {
            return Stream.of(v.evidence().split(" ; ")).map(String::strip).distinct().toList();
        }
        return List.of(v.key());
    }

    /** True when the verdict's evidence rows count disjoint events (kills of distinct NPC types), so they add up. */
    private static boolean summed(Verdict v) {
        return v.key().startsWith("xp:");
    }

    private long count(Verdict v) {
        List<String> keys = summed(v) ? evidenceKeys(v) : evidenceKeys(v).subList(0, 1);
        return keys.stream().map(evidence::get).filter(e -> e != null).mapToLong(Evidence::count).sum();
    }

    private static String unit(String key) {
        if (key.startsWith("protocol:") || key.startsWith("shop:")) {
            return "packets";
        }
        return key.startsWith("xp:kill") ? "kills" : "times";
    }

    private static String n(long x) {
        return String.format(Locale.ROOT, "%,d", x);
    }

    private static String kindName(String kind) {
        return switch (kind) {
            case "NPC" -> "NPC chat";
            case "PLAYER" -> "player dialogue";
            case "MESSAGE" -> "server message";
            case "BOX" -> "message box";
            case "MENU" -> "menu option";
            default -> kind;
        };
    }

    // ---- rendering

    private String render(String template) {
        StringBuilder out = new StringBuilder();
        Matcher m = Pattern.compile("<!-- (\\w+)(?: (\\w+))? -->").matcher(template);
        int at = 0;
        while (m.find()) {
            out.append(template, at, m.start());
            out.append(switch (m.group(1)) {
                case "summary" -> summary();
                case "preview" -> preview();
                case "entries" -> entries(m.group(2));
                case "types" -> types();
                case "helpers" -> helpers();
                case "dropped" -> dropped();
                default -> m.group();
            });
            at = m.end();
        }
        out.append(template.substring(at));
        return out.toString();
    }

    private String summary() {
        Map<String, Map<String, Integer>> counts = new TreeMap<>(Comparator.comparingInt(SECTIONS::indexOf));
        Map<String, Map<String, Integer>> byCategory = new TreeMap<>();
        Map<String, Integer> dropped = new TreeMap<>();
        for (Verdict v : verdicts) {
            if (!kept(v)) {
                dropped.merge(v.category(), 1, Integer::sum);
                continue;
            }
            counts.computeIfAbsent(section(v), k -> new TreeMap<>()).merge(v.verdict(), 1, Integer::sum);
            if (section(v).equals("text")) {
                byCategory.computeIfAbsent(v.category(), k -> new TreeMap<>()).merge(v.verdict(), 1, Integer::sum);
            }
        }
        int[] t = typeCounts();
        StringBuilder b = new StringBuilder();
        b.append("| Section | Category | Clear | Probable | Can't tell |\n|---|---|---|---|---|\n");
        for (String s : SECTIONS) {
            Map<String, Integer> c = counts.getOrDefault(s, Map.of());
            if (s.equals("text")) {
                byCategory.forEach((k, x) -> b.append(String.format(Locale.ROOT, "| §3 text | %s | %d | %d | %d |%n", k, x.getOrDefault("clear", 0),
                    x.getOrDefault("probable", 0), x.getOrDefault("can't tell", 0))));
                continue;
            }
            if (s.equals("type")) {
                b.append(String.format(Locale.ROOT, "| §6 message type | reviewed one by one | %d | %d | %d |%n", c.getOrDefault("clear", 0), c.getOrDefault("probable", 0),
                    c.getOrDefault("can't tell", 0)));
                b.append(String.format(Locale.ROOT, "| §6 message type | by rule | %d | %d | %d |%n", t[0], t[1], t[2]));
                continue;
            }
            b.append(String.format(Locale.ROOT, "| §%d %s | | %d | %d | %d |%n", SECTIONS.indexOf(s) + 2, title(s), c.getOrDefault("clear", 0),
                c.getOrDefault("probable", 0), c.getOrDefault("can't tell", 0)));
        }
        List<String> reasons = dropped.entrySet().stream().map(e -> (dropped.size() == 1 ? "all" : n(e.getValue())) + " " + switch (e.getKey()) {
            case "same" -> "where upstream sends exactly Jagex's text";
            case "config" -> "depending on configuration";
            case "custom" -> "not authentic content";
            default -> "for other reasons";
        }).toList();
        b.append(String.format(Locale.ROOT, "%nReviewed and dropped (§8): %s, %s.%n", n(dropped.values().stream().mapToInt(Integer::intValue).sum()),
            String.join(", ", reasons)));
        return b.toString();
    }

    private static String title(String section) {
        return switch (section) {
            case "protocol" -> "protocol";
            case "text" -> "text (case, spacing, punctuation, wording, colour)";
            case "missing" -> "missing message";
            case "channel" -> "message channel";
            case "type" -> "message type";
            case "gameplay" -> "gameplay";
            default -> section;
        };
    }

    /** The ten clear entries seen most often, protocol excluded (it has its own section). */
    private String preview() {
        List<Verdict> clear = new ArrayList<>(verdicts.stream().filter(v -> v.verdict().equals("clear") && !section(v).equals("protocol")).toList());
        clear.sort(Comparator.comparingLong(this::count).reversed());
        StringBuilder b = new StringBuilder();
        for (Verdict v : clear.subList(0, Math.min(10, clear.size()))) {
            b.append("- **").append(ids.get(v.key())).append("** ").append(headline(v)).append('\n');
        }
        return b.toString();
    }

    private String headline(Verdict v) {
        if (v.key().startsWith("text:")) {
            String[] k = v.key().split(":", 3);
            String up = v.upstream().equals("(nothing)") ? "nothing" : "`" + md(v.upstream()) + "`";
            return "Jagex " + kindName(k[1]) + " `" + md(k[2]) + "`, upstream " + up + " (" + n(count(v)) + " times)";
        }
        long c = count(v);
        return md(v.title().isBlank() ? v.key() : v.title()) + (c == 0 ? "" : " (" + n(c) + " " + unit(evidenceKeys(v).getFirst()) + ")");
    }

    private String entries(String section) {
        StringBuilder b = new StringBuilder();
        for (Verdict v : ordered(section)) {
            String id = ids.get(v.key());
            if (v.key().startsWith("text:")) {
                String[] k = v.key().split(":", 3);
                b.append(String.format("#### %s. %s: `%s`%n%n", id, kindName(k[1]), md(k[2])));
            } else {
                b.append(String.format("#### %s. %s%n%n", id, md(v.title())));
            }
            b.append("- **Verdict:** ").append(v.verdict()).append(", ").append(v.category()).append('\n');
            String jagex = !v.jagex().isBlank() ? v.jagex() : v.key().startsWith("text:") ? "`" + md(v.key().split(":", 3)[2]) + "`" : "";
            if (v.key().startsWith("text:")) {
                Evidence e = evidence.get(v.key());
                if (e != null && !e.columns().get("types").equals("{}")) {
                    jagex += " (type " + e.columns().get("types").replaceAll("[{}]", "").replaceAll("=\\d+", "").replace(", ", " and ") + ")";
                }
            }
            b.append("- **Jagex:** ").append(jagex).append('\n');
            b.append("- **Upstream:** ").append(v.upstream().equals("(nothing)") || v.key().startsWith("protocol:") || v.key().startsWith("shop:")
                || v.key().startsWith("xp:") || v.key().startsWith("gameplay:") ? md(v.upstream()) : "`" + md(v.upstream()) + "`");
            if (!v.refs().isBlank()) {
                b.append(" (").append(refs(v.refs())).append(')');
            }
            b.append('\n');
            b.append("- **Proof:** ").append(proof(v)).append('\n');
            if (!v.note().isBlank()) {
                b.append("- **Note:** ").append(v.note()).append('\n');
            }
            b.append('\n');
        }
        return b.toString();
    }

    private static String refs(String refs) {
        return Stream.of(refs.split(", ")).map(r -> "`" + r.strip() + "`").collect(Collectors.joining(", "));
    }

    /** Each evidence row's count and examples, labelled when there are several; past three rows, one example each. */
    private String proof(Verdict v) {
        List<String> keys = evidenceKeys(v);
        List<String> parts = new ArrayList<>();
        for (String k : keys) {
            Evidence e = evidence.get(k);
            if (e == null) {
                if (!k.equals(v.key())) {
                    parts.add("(" + md(k) + ": no generated evidence)");
                }
                continue;
            }
            String what = k.startsWith("protocol:") || keys.size() > 1 ? label(k) + ": " : "";
            String examples = keys.size() > 3 ? e.examples().split(" \\| ")[0] : e.examples().replace(" | ", "; ");
            parts.add(what + n(e.count()) + " " + unit(k) + " in " + n(e.recordings()) + " recording" + (e.recordings() == 1 ? "" : "s")
                + (examples.isBlank() ? "" : "; " + examples));
        }
        return parts.isEmpty() ? "see the note" : String.join(". ", parts);
    }

    /** What one evidence row is about: a protocol finding, a shop finding, an NPC type, a text. */
    private static String label(String key) {
        String[] k = key.split(":", 2);
        return switch (k[0]) {
            case "protocol" -> md(k[1]);
            case "shop" -> md(k[1].substring(0, k[1].lastIndexOf('|')));
            case "xp" -> {
                String[] subject = k[1].substring(k[1].lastIndexOf('|') + 1).split(" ", 2);
                yield md(subject[1]) + " (NPC " + subject[0] + ")";
            }
            case "text" -> "`" + md(k[1].substring(k[1].indexOf(':') + 1)) + "`";
            default -> md(key);
        };
    }

    private int[] typeCounts() {
        int[] c = new int[3];
        for (Map<String, String> row : typeRows) {
            c[switch (typeVerdict(row)) {
                case "clear" -> 0;
                case "probable" -> 1;
                default -> 2;
            }]++;
        }
        return c;
    }

    /**
     * Clear: Jagex sent one type every time, every upstream literal of the text routes to one other
     * type, and none sits where its route is unknown. Probable: the types differ but Jagex varied, or
     * a literal's route is unknown, or upstream's text comes from a concatenation. Can't tell: the
     * types overlap.
     */
    static String typeVerdict(Map<String, String> row) {
        if (row.get("finding").equals("type overlaps")) {
            return "can't tell";
        }
        boolean oneJagex = !row.get("jagex types").contains(",");
        boolean oneUpstream = !row.get("upstream").contains(",");
        if (oneJagex && oneUpstream && row.get("unrouted literals").equals("0") && row.get("source").equals("literal")) {
            return "clear";
        }
        return "probable";
    }

    private String types() {
        StringBuilder b = new StringBuilder();
        Map<String, long[]> groups = new TreeMap<>();
        Map<String, List<Map<String, String>>> examples = new HashMap<>();
        for (Map<String, String> row : typeRows) {
            String jagex = row.get("jagex types").replaceAll("[{}]", "").replaceAll("=\\d+", "");
            String helpers = Stream.of(row.get("upstream sites").split(" ; ")).map(s -> {
                Matcher m = Pattern.compile("\\[(\\w+)/").matcher(s);
                return m.find() ? m.group(1) : "?";
            }).distinct().sorted().collect(Collectors.joining(", "));
            String key = typeVerdict(row) + "\t" + jagex + "\t" + row.get("upstream") + "\t" + helpers;
            long[] g = groups.computeIfAbsent(key, k -> new long[2]);
            g[0]++;
            g[1] += Long.parseLong(row.get("count"));
            examples.computeIfAbsent(key, k -> new ArrayList<>()).add(row);
        }
        b.append("| Verdict | Jagex type | Upstream type | Upstream helper | Texts | Occurrences |\n|---|---|---|---|---|---|\n");
        groups.entrySet().stream().sorted((x, y) -> Long.compare(y.getValue()[1], x.getValue()[1])).forEach(e -> {
            String[] k = e.getKey().split("\t");
            b.append(String.format(Locale.ROOT, "| %s | %s | %s | %s | %s | %s |%n", k[0], typeNames(k[1]), upstreamTypes(k[2]), k[3],
                n(e.getValue()[0]), n(e.getValue()[1])));
        });
        b.append("\nThe most frequent clear ones:\n\n");
        List<Map<String, String>> clear = clearTypes();
        b.append("| # | Text | Jagex | Upstream | Site | Proof |\n|---|---|---|---|---|---|\n");
        int rank = 0;
        for (Map<String, String> r : clear.subList(0, Math.min(SHOWN_TYPES, clear.size()))) {
            String site = r.get("upstream sites").split(" ; ")[0];
            b.append(String.format(Locale.ROOT, "| R%d | `%s` | %s | %s | `%s` | %s times in %s recordings; %s |%n", ++rank, md(r.get("text")).replace("|", "\\|"),
                typeNames(r.get("jagex types").replaceAll("[{}]", "").replaceAll("=\\d+", "")), upstreamTypes(r.get("upstream")),
                shortRef(site.replaceAll(" \\[.*", "")), n(Long.parseLong(r.get("count"))), n(Long.parseLong(r.get("recordings"))),
                r.get("examples").split(" \\| ")[0]));
        }
        return b.toString();
    }

    /** Agreement by helper: for each upstream helper alone, how many texts Jagex sends with each type. */
    private String helpers() {
        Map<String, Map<String, Integer>> byHelper = new TreeMap<>();
        Pattern p = Pattern.compile("^MESSAGE type (same|differs|overlaps), Jagex \\[([A-Z, ]+)\\], upstream \\[([A-Z, ]+)\\] by \\[(\\w+)\\]$");
        typeSummary.forEach((k, v) -> {
            Matcher m = p.matcher(k);
            if (m.matches() && !m.group(3).contains(",")) {
                byHelper.computeIfAbsent(m.group(4) + " (" + m.group(3) + ")", x -> new TreeMap<>()).merge("Jagex " + m.group(2), v, Integer::sum);
            }
        });
        StringBuilder b = new StringBuilder("| Upstream helper (type it sends) | Texts | Jagex sends GAME | Jagex sends QUEST | Jagex sends both | Jagex sends another |\n"
            + "|---|---|---|---|---|---|\n");
        byHelper.entrySet().stream().sorted((x, y) -> sum(y.getValue()) - sum(x.getValue())).forEach(e -> {
            Map<String, Integer> m = e.getValue();
            int game = m.getOrDefault("Jagex GAME", 0);
            int quest = m.getOrDefault("Jagex QUEST", 0);
            int both = m.getOrDefault("Jagex GAME, QUEST", 0);
            b.append(String.format(Locale.ROOT, "| `%s` | %s | %s | %s | %s | %s |%n", e.getKey(), n(sum(m)), n(game), n(quest), n(both), n(sum(m) - game - quest - both)));
        });
        return b.toString();
    }

    private static int sum(Map<String, Integer> m) {
        return m.values().stream().mapToInt(Integer::intValue).sum();
    }

    /** The rule-based type differences shown in the document and its TSV; the listing has them all. */
    static final int SHOWN_TYPES = 25;

    /** The clear rule-based type rows, most frequent first: R1, R2, ... */
    private List<Map<String, String>> clearTypes() {
        List<Map<String, String>> clear = new ArrayList<>(typeRows.stream().filter(r -> typeVerdict(r).equals("clear")).toList());
        clear.sort(Comparator.comparingLong((Map<String, String> r) -> Long.parseLong(r.get("count"))).reversed());
        return clear;
    }

    private static String typeNames(String types) {
        return Stream.of(types.split(", ")).map(t -> switch (t.strip()) {
            case "0" -> "GAME (0)";
            case "3" -> "QUEST (3)";
            case "1" -> "1";
            default -> t;
        }).collect(Collectors.joining(" and "));
    }

    /** Upstream's types for a text, {@code [GAME, QUEST]}: several when its literals route to different types. */
    private static String upstreamTypes(String types) {
        return Stream.of(types.replaceAll("[\\[\\]]", "").split(", ")).map(t -> switch (t.strip()) {
            case "GAME" -> "GAME (0)";
            case "QUEST" -> "QUEST (3)";
            default -> t.strip();
        }).collect(Collectors.joining(" or "));
    }

    static String shortRef(String file) {
        return file.replace("plugins/com/openrsc/server/plugins/", "P/").replace("src/com/openrsc/server/", "S/")
            .replace("conf/server/", "conf/");
    }

    private String dropped() {
        StringBuilder b = new StringBuilder();
        Map<String, List<Verdict>> byReason = new TreeMap<>();
        for (Verdict v : verdicts) {
            if (!kept(v)) {
                byReason.computeIfAbsent(v.category(), k -> new ArrayList<>()).add(v);
            }
        }
        byReason.forEach((reason, list) -> {
            b.append("- **").append(switch (reason) {
                case "same" -> "Upstream sends exactly Jagex's text there";
                case "config" -> "Depends on upstream's configuration";
                case "custom" -> "Not authentic content";
                default -> "Other";
            }).append("** (").append(list.size()).append("): ");
            b.append(list.stream().sorted(Comparator.comparingLong(this::count).reversed()).map(v -> {
                String[] k = v.key().split(":", 3);
                return "`" + md(k.length == 3 ? k[2] : v.key()) + "`" + (v.note().isBlank() ? "" : " (" + v.note().replaceAll("\\.$", "") + ")");
            }).collect(Collectors.joining("; ")));
            b.append("\n");
        });
        return b.toString();
    }

    private static String md(String s) {
        return s.replace("`", "'");
    }

    // ---- the tsv

    private void writeTsv(PrintStream tsv) {
        tsv.println("id\tsection\tcategory\tverdict\tkind\tjagex\tupstream\tupstream refs\tcount\trecordings\texamples\tnote");
        for (String s : SECTIONS) {
            for (Verdict v : ordered(s)) {
                String kind = "";
                String jagex = v.jagex();
                if (v.key().startsWith("text:")) {
                    String[] k = v.key().split(":", 3);
                    kind = kindName(k[1]);
                    jagex = k[2];
                }
                Evidence e = evidence.get(evidenceKeys(v).getFirst());
                boolean several = summed(v) && evidenceKeys(v).size() > 1;
                tsv.println(String.join("\t", ids.get(v.key()), s, v.category(), v.verdict(), kind, clean(jagex), clean(v.upstream()), clean(v.refs()),
                    e == null ? "" : Long.toString(count(v)), e == null || several ? "" : Integer.toString(e.recordings()), e == null ? "" : clean(e.examples()),
                    clean(v.note())));
            }
        }
        int n = 0;
        List<Map<String, String>> clear = clearTypes();
        for (Map<String, String> r : clear.subList(0, Math.min(SHOWN_TYPES, clear.size()))) {
            tsv.println(String.join("\t", "R" + ++n, "type", "type", "clear", "server message", clean(r.get("text")) + " [" + r.get("jagex types") + "]",
                r.get("upstream"), clean(shortRef(r.get("upstream sites"))), r.get("count"), r.get("recordings"),
                clean(r.get("examples").split(" \\| ")[0]), "Jagex's type against the type upstream's call site sends"));
        }
    }

    /** Every message-type difference, the rule's verdict on each: too many for the document. */
    private void writeTypes(PrintStream out) {
        typeSummary.forEach((k, v) -> out.printf("# %s: %d%n", k, v));
        out.println("id\tverdict\tjagex types\tupstream type\ttext\tcount\trecordings\tunrouted literals\tupstream sites\texamples");
        Map<Map<String, String>, String> idOf = new HashMap<>();
        List<Map<String, String>> clear = clearTypes();
        for (int i = 0; i < clear.size(); i++) {
            idOf.put(clear.get(i), "R" + (i + 1));
        }
        List<Map<String, String>> rows = new ArrayList<>(typeRows);
        rows.sort(Comparator.comparingLong((Map<String, String> r) -> Long.parseLong(r.get("count"))).reversed());
        for (Map<String, String> r : rows) {
            out.println(String.join("\t", idOf.getOrDefault(r, ""), typeVerdict(r), r.get("jagex types"), r.get("upstream"), clean(r.get("text")), r.get("count"), r.get("recordings"),
                r.get("unrouted literals"), clean(shortRef(r.get("upstream sites"))), clean(r.get("examples"))));
        }
    }

    private static String clean(String s) {
        return s == null ? "" : s.replace('\t', ' ').replace('\n', ' ');
    }
}
