package fastrsc.tools.authentic;

import java.io.IOException;
import java.io.PrintStream;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.HashMap;
import java.util.HashSet;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Locale;
import java.util.Map;
import java.util.Set;
import java.util.TreeMap;
import java.util.regex.Matcher;
import java.util.regex.Pattern;
import java.util.stream.Stream;

/**
 * Game text in the replays against upstream's string literals: what NPCs say (SEND_UPDATE_NPC
 * chat), what the player's character says in dialogue (SEND_UPDATE_PLAYERS quest chat), server
 * messages and message boxes, and menu options. Each distinct text is classed as
 * <ul>
 *   <li>exact: some literal in upstream's server or plugin source is the text;</li>
 *   <li>near: a literal equals it once case, runs of spaces, colour codes and trailing punctuation
 *       are ignored, so the bytes still differ;</li>
 *   <li>template: literals from one source file, with item, NPC and skill names, cover it, with
 *       short gaps that a concatenated value fills; template-near: the same once both sides are
 *       folded as for near, so some literal differs in case, spacing, colour or punctuation;</li>
 *   <li>missing: none of these.</li>
 * </ul>
 * The literals are the Java string literals of upstream's server and plugin trees, the English
 * texts of its {@code AuthenticMessages} files (conf/server/languages) and the item and NPC names.
 * A message Jagex sent with its leading colour in the colour field is compared with the colour put
 * back in front, the way upstream writes it. Each server message also carries its type as Jagex sent it, and where an exact literal is the
 * argument of a {@code MessageType.X} call, or a message file gives its type, upstream's type is
 * compared.
 *
 * <p>Player chat (public chat, private messages, trade and duel requests) is never read, and a
 * message naming any player the replay showed is dropped. Usage:
 * {@code Dialogue <archive root> <upstream checkout> <out dir>}; writes {@code dialogue.md} and
 * {@code dialogue.tsv}.
 */
public final class Dialogue {

    enum Kind { NPC, PLAYER, MESSAGE, BOX, MENU }

    enum Match { EXACT, NEAR, TEMPLATE, TEMPLATE_NEAR, MISSING, BLANK }

    /** One distinct text of one kind. */
    static final class Text {
        final Kind kind;
        final String text;
        int count;
        final Map<String, Integer> speakers = new TreeMap<>();
        final Map<Integer, Integer> types = new TreeMap<>();
        Match match;
        String where;
        String upstreamType;
        final Proof proof = new Proof();
        /** What the player was doing before the text, by {@link Context}: at most 20 distinct, the rest counted under "...". */
        final Map<String, Integer> contexts = new TreeMap<>();

        Text(Kind kind, String text) {
            this.kind = kind;
            this.text = text;
        }
    }

    /** A literal and where it sits. */
    record Literal(String value, String file, int line, String messageType) {}

    private static final Pattern LITERAL = Pattern.compile("\"((?:[^\"\\\\\\n]|\\\\.)*)\"");
    private static final Pattern TYPED = Pattern.compile("MessageType\\.([A-Z_]+)\\s*,\\s*$");
    private static final int SHINGLE = 8;

    private final List<Literal> literals = new ArrayList<>();
    private final Map<String, List<Literal>> exact = new HashMap<>();
    private final Map<String, List<Literal>> folded = new HashMap<>();
    private final Map<String, List<Integer>> shingles = new HashMap<>();
    private final Map<String, List<Integer>> foldedShingles = new HashMap<>();
    private final List<String> foldedValues = new ArrayList<>();
    private final List<String> names = new ArrayList<>();
    private final List<String> looseNames = new ArrayList<>();
    private final Map<String, Text> texts = new LinkedHashMap<>();
    private final Map<Integer, String> npcNames;
    private Defs defs;
    private int replays;
    private int droppedForNames;
    private long coloured;

    private Dialogue(Map<Integer, String> npcNames) {
        this.npcNames = npcNames;
    }

    public static void main(String[] args) throws IOException {
        Path root = Archive.root(args[0]);
        Path upstream = Path.of(args[1]);
        Path out = Path.of(args[2]);
        Defs defs = Defs.read(upstream);
        Dialogue d = new Dialogue(defs.npcs);
        d.defs = defs;
        d.index(upstream.resolve("server/plugins"));
        d.index(upstream.resolve("server/src"));
        d.messages(upstream.resolve("server/conf/server/languages"));
        List<String> names = new ArrayList<>(defs.items.values());
        names.addAll(defs.npcs.values());
        names.addAll(List.of(Inventory.SKILLS));
        names.addAll(List.of("defence", "hitpoints", "Defence", "Hits", "Hitpoints"));
        for (String name : names) {
            for (String n : List.of(name, name.toLowerCase(Locale.ROOT))) {
                if (n.length() >= 3) {
                    d.names.add(n);
                    d.looseNames.add(loose(n));
                    Literal lit = new Literal(n, NAMES, 0, null);
                    d.exact.computeIfAbsent(n, k -> new ArrayList<>()).add(lit);
                    d.folded.computeIfAbsent(fold(n), k -> new ArrayList<>()).add(lit);
                }
            }
        }
        List<Archive.Entry> entries = Archive.unique(Archive.entries(root));
        Archive.each(entries, 4, res -> {
            if (res.replay() != null) {
                d.replays++;
                d.add(res.entry(), res.replay());
            }
        });
        d.classify();
        Files.createDirectories(out);
        try (PrintStream md = new PrintStream(Files.newOutputStream(out.resolve("dialogue.md")), false, "UTF-8");
             PrintStream tsv = new PrintStream(Files.newOutputStream(out.resolve("dialogue.tsv")), false, "UTF-8")) {
            d.report(md, tsv);
        }
        Sources sources = Sources.read(upstream);
        try (PrintStream review = new PrintStream(Files.newOutputStream(out.resolve("dialogue-review.tsv")), false, "UTF-8");
             PrintStream types = new PrintStream(Files.newOutputStream(out.resolve("dialogue-types.tsv")), false, "UTF-8")) {
            new DialogueReview(d.texts.values(), sources).write(review, types);
        }
    }

    private void index(Path dir) throws IOException {
        try (Stream<Path> files = Files.walk(dir)) {
            for (Path f : (Iterable<Path>) files.filter(p -> p.toString().endsWith(".java"))::iterator) {
                List<String> lines = Files.readAllLines(f);
                String rel = f.toString().substring(f.toString().indexOf("/server/") + 8);
                boolean block = false;
                for (int n = 0; n < lines.size(); n++) {
                    String line = lines.get(n);
                    String code = line.strip();
                    if (block) {
                        if (code.contains("*/")) {
                            block = false;
                        }
                        continue;
                    }
                    if (code.startsWith("/*") && !code.contains("*/")) {
                        block = true;
                        continue;
                    }
                    if (code.startsWith("//") || code.startsWith("*")) {
                        continue;
                    }
                    Matcher m = LITERAL.matcher(line);
                    while (m.find()) {
                        String value = unescape(m.group(1));
                        if (value.isBlank()) {
                            continue;
                        }
                        Matcher t = TYPED.matcher(line.substring(0, m.start()));
                        literal(value, rel, n + 1, t.find() ? t.group(1) : null);
                    }
                }
            }
        }
    }

    /** The authentic message files: {@code key=type;text}, every gender's. */
    private void messages(Path dir) throws IOException {
        try (Stream<Path> files = Files.list(dir)) {
            for (Path f : (Iterable<Path>) files.filter(p -> p.getFileName().toString().startsWith("AuthenticMessages"))::iterator) {
                java.util.Properties props = new java.util.Properties();
                try (var in = Files.newBufferedReader(f)) {
                    props.load(in);
                }
                String rel = "conf/server/languages/" + f.getFileName();
                for (String key : props.stringPropertyNames()) {
                    String v = props.getProperty(key);
                    Matcher m = Pattern.compile("^(\\d+);(.*)$", Pattern.DOTALL).matcher(v);
                    if (m.matches()) {
                        String type = switch (m.group(1)) {
                            case "0" -> "GAME";
                            case "3" -> "QUEST";
                            default -> null;
                        };
                        literal(m.group(2), rel + " " + key, 0, type);
                    } else {
                        literal(v, rel + " " + key, 0, null);
                    }
                }
            }
        }
    }

    /** The pseudo-file of item and NPC names, which joins every file's literals in a template. */
    private static final String NAMES = "names";

    private void literal(String value, String file, int line, String type) {
        if (value.isBlank()) {
            return;
        }
        Literal lit = new Literal(value, file, line, type);
        int id = literals.size();
        literals.add(lit);
        exact.computeIfAbsent(value, k -> new ArrayList<>()).add(lit);
        folded.computeIfAbsent(fold(value), k -> new ArrayList<>()).add(lit);
        String f = loose(value);
        foldedValues.add(f);
        shingle(shingles, value, id);
        shingle(foldedShingles, f, id);
    }

    private static void shingle(Map<String, List<Integer>> index, String value, int id) {
        for (int i = 0; i + SHINGLE <= value.length(); i++) {
            List<Integer> ids = index.computeIfAbsent(value.substring(i, i + SHINGLE), k -> new ArrayList<>(2));
            if (ids.isEmpty() || ids.getLast() != id) {
                ids.add(id);
            }
        }
    }

    /** As {@link #fold}, with every '.', '!', '?' and ',' dropped too: for the pieces of a template. */
    static String loose(String s) {
        return s.replaceAll("@[a-z0-9]{3}@", "").toLowerCase(Locale.ROOT).replaceAll("[!.?,]", "").replaceAll("\\s+", " ");
    }

    private static String unescape(String s) {
        StringBuilder b = new StringBuilder(s.length());
        for (int i = 0; i < s.length(); i++) {
            char c = s.charAt(i);
            if (c == '\\' && i + 1 < s.length()) {
                char n = s.charAt(++i);
                switch (n) {
                    case 'n' -> b.append('\n');
                    case 't' -> b.append('\t');
                    case 'u' -> {
                        if (i + 4 < s.length()) {
                            b.append((char) Integer.parseInt(s.substring(i + 1, i + 5), 16));
                            i += 4;
                        }
                    }
                    default -> b.append(n);
                }
            } else {
                b.append(c);
            }
        }
        return b.toString();
    }

    /** Case, runs of spaces, colour codes ({@code @red@}) and trailing punctuation ignored. */
    static String fold(String s) {
        return s.replaceAll("@[a-z0-9]{3}@", "").toLowerCase(Locale.ROOT).replaceAll("\\s+", " ").strip()
            .replaceAll("[\\s!.?,]+$", "");
    }

    private synchronized void add(Archive.Entry entry, Replay r) {
        Map<Integer, Integer> npcIds = new HashMap<>();
        Set<String> names = new HashSet<>();
        int self = -1;
        List<Object[]> pending = new ArrayList<>();
        Context context = new Context(defs);
        int ci = 0;
        for (int at = 0; at < r.server.size(); at++) {
            Packet p = r.server.get(at);
            while (ci < r.client.size() && r.client.get(ci).frame() < p.frame()) {
                context.client(r.client.get(ci++));
            }
            String here = context.describe(p.frame());
            context.server(p);
            if (p.connect()) {
                continue;
            }
            int packetIndex = at;
            Payload d = p.read();
            try {
                switch (p.opcode()) {
                    case 25 -> self = d.u16();
                    case 79 -> {
                        d.startBits();
                        int known = d.bits(8);
                        for (int i = 0; i < known; i++) {
                            if (d.bits(1) == 1) {
                                if (d.bits(1) == 0) {
                                    d.bits(3);
                                } else if (d.bits(2) != 3) {
                                    d.bits(2);
                                }
                            }
                        }
                        while (d.bitsLeft() >= 36) {
                            int index = d.bits(12);
                            d.bits(5);
                            d.bits(5);
                            d.bits(4);
                            npcIds.put(index, d.bits(10));
                        }
                    }
                    case 104 -> {
                        int n = d.u16();
                        for (int i = 0; i < n; i++) {
                            int index = d.u16();
                            int type = d.u8();
                            if (type == 1) {
                                d.u16();
                                String text = d.rscString();
                                Integer id = npcIds.get(index);
                                pending.add(new Object[] {Kind.NPC, text, id == null ? "?" : id + " " + npcNames.getOrDefault(id, "?"), -1, packetIndex, p, here});
                            } else {
                                d.skip(3);
                            }
                        }
                    }
                    case 234 -> {
                        int n = d.u16();
                        for (int i = 0; i < n; i++) {
                            int index = d.u16();
                            int type = d.u8();
                            switch (type) {
                                case 0 -> d.skip(2);
                                case 1 -> {
                                    d.u8();
                                    d.rscString();
                                }
                                case 2 -> d.skip(3);
                                case 3, 4 -> d.skip(4);
                                case 5 -> {
                                    d.u16();
                                    names.add(fold(d.quoted()));
                                    names.add(fold(d.quoted()));
                                    d.skip(d.u8());
                                    d.skip(6);
                                }
                                case 6 -> {
                                    String text = d.rscString();
                                    if (index == self) {
                                        pending.add(new Object[] {Kind.PLAYER, text, "player", -1, packetIndex, p, here});
                                    }
                                }
                                default -> throw new Layouts.Invalid("type " + type);
                            }
                        }
                    }
                    case 149 -> {
                        names.add(fold(d.quoted()));
                        names.add(fold(d.quoted()));
                    }
                    case 131 -> {
                        int type = d.u8();
                        int info = d.u8();
                        String text = d.quoted();
                        if (type != 6 && (info & 1) == 0) {
                            if ((info & 2) != 0) {
                                text = d.quoted() + text;
                                coloured++;
                            }
                            pending.add(new Object[] {Kind.MESSAGE, text, "", type, packetIndex, p, here});
                        }
                    }
                    case 222, 89 -> pending.add(new Object[] {Kind.BOX, d.quoted(), "", -1, packetIndex, p, here});
                    case 245 -> {
                        int n = d.u8();
                        for (int i = 0; i < n; i++) {
                            pending.add(new Object[] {Kind.MENU, d.quoted(), "", -1, packetIndex, p, here});
                        }
                    }
                    default -> { }
                }
            } catch (Payload.Overrun | Layouts.Invalid e) {
                continue;
            }
        }
        names.remove("");
        for (Object[] e : pending) {
            String text = (String) e[1];
            if (mentions(text, names)) {
                droppedForNames++;
                continue;
            }
            Kind kind = (Kind) e[0];
            Text t = texts.computeIfAbsent(kind + "\u0000" + text, k -> new Text(kind, text));
            t.count++;
            t.proof.add(entry, (int) e[4], (Packet) e[5]);
            String c = (String) e[6];
            t.contexts.merge(t.contexts.size() < 20 || t.contexts.containsKey(c) ? c : "...", 1, Integer::sum);
            if (!((String) e[2]).isEmpty()) {
                t.speakers.merge((String) e[2], 1, Integer::sum);
            }
            int type = (int) e[3];
            if (type >= 0) {
                t.types.merge(type, 1, Integer::sum);
            }
        }
    }

    private static boolean mentions(String text, Set<String> names) {
        String f = fold(text);
        for (String n : names) {
            if (n.length() >= 3 && f.contains(n)) {
                return true;
            }
        }
        return false;
    }

    private void classify() {
        for (Text t : texts.values()) {
            if (t.text.isBlank()) {
                t.match = Match.BLANK;
                continue;
            }
            List<Literal> e = exact.get(t.text);
            if (e != null) {
                t.match = Match.EXACT;
                t.where = e.getFirst().file() + ":" + e.getFirst().line();
                t.upstreamType = e.stream().map(Literal::messageType).filter(x -> x != null).findFirst().orElse(null);
                continue;
            }
            List<Literal> f = folded.get(fold(t.text));
            if (f != null) {
                t.match = Match.NEAR;
                t.where = f.getFirst().file() + ":" + f.getFirst().line() + " \"" + f.getFirst().value() + "\"";
                continue;
            }
            String template = template(t.text, shingles, false);
            if (template != null) {
                t.match = Match.TEMPLATE;
                t.where = template;
                continue;
            }
            template = template(loose(t.text), foldedShingles, true);
            if (template != null) {
                t.match = Match.TEMPLATE_NEAR;
                t.where = template;
                continue;
            }
            t.match = Match.MISSING;
        }
    }

    /** One file's literals covering the text, at least 60% of it, with gaps of at most 24 characters. */
    private String template(String text, Map<String, List<Integer>> index, boolean loose) {
        if (text.length() < SHINGLE) {
            return null;
        }
        Set<Integer> candidates = new HashSet<>();
        for (int i = 0; i + SHINGLE <= text.length(); i++) {
            List<Integer> ids = index.get(text.substring(i, i + SHINGLE));
            if (ids != null && ids.size() < 400) {
                candidates.addAll(ids);
            }
        }
        Map<String, List<Literal>> byFile = new HashMap<>();
        for (int id : candidates) {
            Literal l = literals.get(id);
            String v = loose ? foldedValues.get(id) : l.value();
            if (text.contains(v)) {
                byFile.computeIfAbsent(l.file(), k -> new ArrayList<>()).add(new Literal(v, l.file(), l.line(), l.messageType()));
            }
        }
        List<Literal> found = new ArrayList<>();
        for (String n : loose ? looseNames : names) {
            if (text.contains(n)) {
                found.add(new Literal(n, NAMES, 0, null));
            }
        }
        byFile.values().forEach(list -> list.addAll(found));
        String best = null;
        double bestCover = 0;
        for (Map.Entry<String, List<Literal>> e : byFile.entrySet()) {
            boolean[] covered = new boolean[text.length()];
            for (Literal l : e.getValue()) {
                int at = text.indexOf(l.value());
                while (at >= 0) {
                    for (int i = at; i < at + l.value().length(); i++) {
                        covered[i] = true;
                    }
                    at = text.indexOf(l.value(), at + 1);
                }
            }
            int n = 0;
            int gap = 0;
            int worstGap = 0;
            for (boolean c : covered) {
                if (c) {
                    n++;
                    gap = 0;
                } else {
                    worstGap = Math.max(worstGap, ++gap);
                }
            }
            double cover = n / (double) text.length();
            if (cover >= 0.6 && worstGap <= 24 && cover > bestCover) {
                bestCover = cover;
                best = e.getKey() + String.format(Locale.ROOT, " (%.0f%%)", cover * 100);
            }
        }
        return best;
    }

    private void report(PrintStream md, PrintStream tsv) {
        md.printf("# Game text against upstream's literals%n%n%d recordings; %d texts dropped for naming a player; %d messages came "
            + "with their colour in the colour field (compared with it in front).%n%n", replays, droppedForNames, coloured);
        md.printf("| Kind | Distinct | Exact | Near | Template | Template-near | Missing | Blank | Occurrences matched exactly |%n"
            + "|---|---|---|---|---|---|---|---|---|%n");
        for (Kind k : Kind.values()) {
            int[] c = new int[Match.values().length];
            long all = 0;
            long exactOcc = 0;
            int distinct = 0;
            for (Text t : texts.values()) {
                if (t.kind == k) {
                    distinct++;
                    c[t.match.ordinal()]++;
                    all += t.count;
                    if (t.match == Match.EXACT) {
                        exactOcc += t.count;
                    }
                }
            }
            md.printf("| %s | %d | %d | %d | %d | %d | %d | %d | %.1f%% |%n", k, distinct, c[0], c[1], c[2], c[3], c[4], c[5],
                all == 0 ? 0 : 100.0 * exactOcc / all);
        }
        md.println();

        Map<String, int[]> byNpc = new TreeMap<>();
        for (Text t : texts.values()) {
            if (t.kind != Kind.NPC) {
                continue;
            }
            String speaker = t.speakers.isEmpty() ? "?" : t.speakers.keySet().iterator().next();
            int[] c = byNpc.computeIfAbsent(speaker, k -> new int[Match.values().length]);
            c[t.match.ordinal()]++;
        }
        md.printf("## NPCs with the most distinct lines%n%n| NPC | Lines | Exact | Near | Template | Template-near | Missing |%n"
            + "|---|---|---|---|---|---|---|%n");
        byNpc.entrySet().stream().sorted((a, b) -> sum(b.getValue()) - sum(a.getValue())).limit(40)
            .forEach(e -> md.printf("| %s | %d | %d | %d | %d | %d |%n", e.getKey(), sum(e.getValue()), e.getValue()[0], e.getValue()[1],
                e.getValue()[2], e.getValue()[3]));
        md.println();

        Map<String, Integer> typeAgreement = new TreeMap<>();
        for (Text t : texts.values()) {
            if (t.kind == Kind.MESSAGE && t.match == Match.EXACT && t.upstreamType != null && !t.types.isEmpty()) {
                int jagex = t.types.entrySet().stream().max(Map.Entry.comparingByValue()).get().getKey();
                String up = switch (t.upstreamType) {
                    case "GAME" -> "0";
                    case "QUEST" -> "3";
                    case "TRADE" -> "6";
                    case "INVENTORY" -> "7";
                    default -> t.upstreamType;
                };
                typeAgreement.merge("Jagex " + jagex + " / upstream " + up, 1, Integer::sum);
            }
        }
        md.printf("## Server-message type: Jagex's against upstream's MessageType argument%n%n| Pair | Distinct texts |%n|---|---|%n");
        typeAgreement.forEach((k, v) -> md.printf("| %s | %d |%n", k, v));
        md.println();

        for (Match m : List.of(Match.NEAR, Match.TEMPLATE_NEAR, Match.MISSING)) {
            for (Kind k : Kind.values()) {
                List<Text> list = texts.values().stream().filter(t -> t.kind == k && t.match == m)
                    .sorted((a, b) -> b.count - a.count).limit(25).toList();
                if (list.isEmpty()) {
                    continue;
                }
                md.printf("## %s %s, most frequent%n%n", k, switch (m) {
                    case MISSING -> "texts upstream lacks";
                    case NEAR -> "texts upstream has with other case, spacing, colour or end punctuation";
                    default -> "texts upstream builds with other case, spacing, colour or punctuation";
                });
                for (Text t : list) {
                    md.printf("- %dx `%s`%s%s%n", t.count, t.text.replace("`", "'"),
                        t.speakers.isEmpty() ? "" : " (" + String.join(", ", t.speakers.keySet()) + ")",
                        t.where == null ? "" : " upstream " + t.where);
                }
                md.println();
            }
        }

        tsv.println("kind\tmatch\tcount\trecordings\ttypes\tspeakers\ttext\tupstream\texamples");
        for (Text t : texts.values()) {
            tsv.printf("%s\t%s\t%d\t%d\t%s\t%s\t%s\t%s\t%s%n", t.kind, t.match, t.count, t.proof.recordings.size(), t.types,
                t.speakers.keySet(), t.text.replace('\t', ' ').replace('\n', ' '), t.where == null ? "" : t.where, t.proof.cites());
        }
    }

    private static int sum(int[] a) {
        int s = 0;
        for (int v : a) {
            s += v;
        }
        return s;
    }
}
