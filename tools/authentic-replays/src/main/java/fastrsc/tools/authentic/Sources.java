package fastrsc.tools.authentic;

import java.io.IOException;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayDeque;
import java.util.ArrayList;
import java.util.Comparator;
import java.util.Deque;
import java.util.HashMap;
import java.util.HashSet;
import java.util.List;
import java.util.Locale;
import java.util.Map;
import java.util.Properties;
import java.util.Set;
import java.util.regex.Matcher;
import java.util.regex.Pattern;
import java.util.stream.Stream;

/**
 * Upstream's Java sources read as call sites. Every string literal is kept with the text call it is
 * an argument of (the nearest enclosing call of a known name) and the channel that call sends on: a
 * server message of a known type, NPC or player chat, a menu, a message box. An argument or an
 * assigned value that concatenates literals with other values, or formats them, is kept as a shape
 * with a hole for each other value; one made only of literals is kept joined.
 *
 * <p>The channels follow upstream's helpers: {@code Player.message} and two-argument
 * {@code ActionSender.sendMessage} send GAME (S/model/entity/player/Player.java:2350-2354,
 * S/net/rsc/ActionSender.java:1233-1235); {@code playerServerMessage} sends its {@code MessageType}
 * argument (Player.java:2356-2358); {@code Functions.mes(String...)} sends QUEST and
 * {@code Functions.mes(Npc, String...)} GAME (S/plugins/Functions.java:173-205);
 * {@code RuneScript.mes} sends GAME (S/plugins/RuneScript.java:213-233); {@code mez} sends the type
 * its message-file entry starts with (Functions.java:214-247).
 */
final class Sources {

    /** What a call sends. MESSAGE is a server message whose type the call site does not fix. */
    enum Channel { GAME, QUEST, TRADE, INVENTORY, MESSAGE, NPC, PLAYER, MENU, BOX }

    record Site(String file, int line, String call, Channel channel) {
        String where() {
            return line > 0 ? file + ":" + line : file;
        }
    }

    /** A literal, or a concatenation of literals only, joined. */
    record Lit(String value, Site site, boolean joined) {}

    /** Literal parts and holes (null) of a concatenation or a format, matched whole. */
    record Shape(List<String> parts, Site site, Pattern exact, Pattern loose, String longest) {

        String render() {
            StringBuilder b = new StringBuilder();
            for (String p : parts) {
                b.append(p == null ? "{…}" : p);
            }
            return b.toString();
        }

        boolean matches(String text) {
            return text.contains(longest) && exact.matcher(text).matches();
        }

        boolean matchesLoose(String looseText) {
            return loose.matcher(looseText).matches();
        }
    }

    /** A source entry close to a text, with its similarity (1 is equal once both are loosened). */
    record Near(String value, Site site, double score) {}

    final List<Lit> lits = new ArrayList<>();
    final List<Shape> shapes = new ArrayList<>();
    /** Shapes by the first {@link #KEY} characters of their longest literal part, as is and loosened; shorter ones in {@code short*}. */
    private final Map<String, List<Shape>> shapeIndex = new HashMap<>();
    private final Map<String, List<Shape>> looseIndex = new HashMap<>();
    private final List<Shape> shortShapes = new ArrayList<>();
    private final List<Shape> shortLoose = new ArrayList<>();
    private static final int KEY = 6;
    final Map<String, List<Lit>> byValue = new HashMap<>();
    final Map<String, List<Lit>> byLoose = new HashMap<>();
    private final Map<String, List<Integer>> words = new HashMap<>();
    private final List<String> entryLoose = new ArrayList<>();
    private final List<Object> entries = new ArrayList<>();

    private static final Set<String> KEYWORDS = Set.of("if", "for", "while", "switch", "catch", "synchronized", "return", "new",
        "throw", "case", "else", "do", "try", "assert");
    private static final Pattern FORMAT = Pattern.compile("%[-#+ 0,(]*\\d*(?:\\.\\d+)?[sdfcxXb]|%%");
    private static final Pattern NPC_ARG = Pattern.compile("n|npc|\\w*[nN]pc\\w*|\\w+\\.getNpc\\(\\)");

    private Sources() {}

    static Sources read(Path upstream) throws IOException {
        Sources s = new Sources();
        for (String tree : List.of("server/plugins", "server/src")) {
            try (Stream<Path> files = Files.walk(upstream.resolve(tree))) {
                for (Path f : (Iterable<Path>) files.filter(p -> p.toString().endsWith(".java")).sorted()::iterator) {
                    String rel = f.toString().substring(f.toString().indexOf("/server/") + 8);
                    new FileReader(s, rel, Files.readString(f)).read();
                }
            }
        }
        s.messageFiles(upstream.resolve("server/conf/server/languages"));
        s.certers(upstream.resolve("server/conf/server/defs/extras/NpcCerters.xml"));
        s.indexWords();
        return s;
    }

    /** The message files: {@code key=type;text}; a {@code mez} call sends the type, other types are NPC lines. */
    private void messageFiles(Path dir) throws IOException {
        try (Stream<Path> files = Files.list(dir)) {
            for (Path f : (Iterable<Path>) files.filter(p -> p.getFileName().toString().startsWith("AuthenticMessages")).sorted()::iterator) {
                Properties props = new Properties();
                try (var in = Files.newBufferedReader(f)) {
                    props.load(in);
                }
                for (String key : props.stringPropertyNames().stream().sorted().toList()) {
                    String v = props.getProperty(key);
                    Matcher m = Pattern.compile("^(\\d+);(.*)$", Pattern.DOTALL).matcher(v);
                    Channel c = null;
                    String text = v;
                    if (m.matches()) {
                        text = m.group(2);
                        c = switch (m.group(1)) {
                            case "0" -> Channel.GAME;
                            case "3" -> Channel.QUEST;
                            default -> null;
                        };
                    }
                    addLit(text, new Site("conf/server/languages/" + f.getFileName() + " " + key, 0, "mez", c), false);
                }
            }
        }
    }

    /** The certers' menu options and names (S/external/CerterDef.java reads them; Certer.java:166-199 offers them). */
    private void certers(Path xml) throws IOException {
        List<String> lines = Files.readAllLines(xml);
        Pattern field = Pattern.compile("<(\\w+)>([^<]*[A-Za-z][^<]*)</\\1>");
        for (int i = 0; i < lines.size(); i++) {
            Matcher m = field.matcher(lines.get(i));
            while (m.find()) {
                String tag = m.group(1);
                addLit(m.group(2), new Site("conf/server/defs/extras/NpcCerters.xml", i + 1, tag, tag.endsWith("CertOpt") ? Channel.MENU : null), false);
            }
        }
    }

    private void addLit(String value, Site site, boolean joined) {
        if (value.isBlank()) {
            return;
        }
        Lit l = new Lit(value, site, joined);
        lits.add(l);
        byValue.computeIfAbsent(value, k -> new ArrayList<>()).add(l);
        byLoose.computeIfAbsent(Dialogue.loose(value).strip(), k -> new ArrayList<>()).add(l);
        entries.add(l);
    }

    private void addShape(List<String> parts, Site site) {
        int chars = 0;
        String longest = "";
        for (String p : parts) {
            if (p != null) {
                chars += p.replaceAll("\\s", "").length();
                if (p.length() > longest.length()) {
                    longest = p;
                }
            }
        }
        if (chars < 6 || longest.strip().length() < 4) {
            return;
        }
        StringBuilder exact = new StringBuilder();
        StringBuilder loose = new StringBuilder("\\s*");
        for (String p : parts) {
            if (p == null) {
                exact.append("(.*?)");
                loose.append("(.*?)");
            } else {
                exact.append(Pattern.quote(p));
                for (String w : Dialogue.loose(p).split(" ")) {
                    if (!w.isEmpty()) {
                        loose.append(Pattern.quote(w)).append("\\s*");
                    }
                }
            }
        }
        Shape shape = new Shape(parts, site, Pattern.compile(exact.toString(), Pattern.DOTALL),
            Pattern.compile(loose.toString(), Pattern.DOTALL), longest);
        shapes.add(shape);
        entries.add(shape);
        if (longest.length() >= KEY) {
            shapeIndex.computeIfAbsent(longest.substring(0, KEY), k -> new ArrayList<>()).add(shape);
        } else {
            shortShapes.add(shape);
        }
        String longestLoose = "";
        for (String part : parts) {
            if (part != null) {
                for (String w : Dialogue.loose(part).split(" ")) {
                    if (w.length() > longestLoose.length()) {
                        longestLoose = w;
                    }
                }
            }
        }
        if (longestLoose.length() >= KEY) {
            looseIndex.computeIfAbsent(longestLoose.substring(0, KEY), k -> new ArrayList<>()).add(shape);
        } else {
            shortLoose.add(shape);
        }
    }

    private void indexWords() {
        for (int i = 0; i < entries.size(); i++) {
            String l = switch (entries.get(i)) {
                case Lit lit -> Dialogue.loose(lit.value());
                case Shape sh -> Dialogue.loose(sh.render().replace("{…}", " "));
                default -> "";
            };
            entryLoose.add(l);
            for (String w : new HashSet<>(List.of(l.split("[^a-z0-9']+")))) {
                if (w.length() >= 3) {
                    words.computeIfAbsent(w, k -> new ArrayList<>()).add(i);
                }
            }
        }
    }

    /** The source entries most like {@code text}, best first. A shape that matches it scores 1. */
    List<Near> nearest(String text, int k) {
        String l = Dialogue.loose(text);
        Map<Integer, Integer> shared = new HashMap<>();
        for (String w : new HashSet<>(List.of(l.split("[^a-z0-9']+")))) {
            List<Integer> ids = words.get(w);
            if (w.length() >= 3 && ids != null && ids.size() < 3000) {
                for (int id : ids) {
                    shared.merge(id, 1, Integer::sum);
                }
            }
        }
        List<Near> out = new ArrayList<>();
        shared.entrySet().stream().sorted(Map.Entry.<Integer, Integer>comparingByValue().reversed()).limit(400).forEach(e -> {
            Object entry = entries.get(e.getKey());
            double score;
            String value;
            Site site;
            if (entry instanceof Shape sh) {
                value = sh.render();
                site = sh.site();
                score = sh.matches(text) ? 1 : sh.matchesLoose(l) ? 0.99 : similarity(l, entryLoose.get(e.getKey()));
            } else {
                Lit lit = (Lit) entry;
                value = lit.value();
                site = lit.site();
                score = similarity(l, entryLoose.get(e.getKey()));
            }
            out.add(new Near(value, site, score));
        });
        out.sort(Comparator.comparingDouble(Near::score).reversed());
        return out.subList(0, Math.min(k, out.size()));
    }

    /** One less the edit distance over the longer length. */
    static double similarity(String a, String b) {
        a = a.strip();
        b = b.strip();
        int n = a.length();
        int m = b.length();
        if (n == 0 || m == 0) {
            return 0;
        }
        if (Math.abs(n - m) > Math.max(n, m) / 2) {
            return 0;
        }
        int[] prev = new int[m + 1];
        int[] cur = new int[m + 1];
        for (int j = 0; j <= m; j++) {
            prev[j] = j;
        }
        for (int i = 1; i <= n; i++) {
            cur[0] = i;
            for (int j = 1; j <= m; j++) {
                int c = a.charAt(i - 1) == b.charAt(j - 1) ? 0 : 1;
                cur[j] = Math.min(Math.min(cur[j - 1] + 1, prev[j] + 1), prev[j - 1] + c);
            }
            int[] t = prev;
            prev = cur;
            cur = t;
        }
        return 1 - prev[m] / (double) Math.max(n, m);
    }

    /** The literals equal to {@code text}, joined ones included. */
    List<Lit> exact(String text) {
        return byValue.getOrDefault(text, List.of());
    }

    /** The shapes that match {@code text} whole. */
    List<Shape> shapesMatching(String text) {
        List<Shape> out = new ArrayList<>();
        for (Shape s : candidates(text, shapeIndex, shortShapes)) {
            if (s.matches(text)) {
                out.add(s);
            }
        }
        return out;
    }

    /** The shapes that match {@code text} once both are loosened (case, colour, punctuation, spacing). */
    List<Shape> shapesMatchingLoose(String text) {
        String l = Dialogue.loose(text);
        List<Shape> out = new ArrayList<>();
        for (Shape s : candidates(l.replace(" ", ""), looseIndex, shortLoose)) {
            if (s.matchesLoose(l)) {
                out.add(s);
            }
        }
        return out;
    }

    private static List<Shape> candidates(String text, Map<String, List<Shape>> index, List<Shape> rest) {
        java.util.LinkedHashSet<Shape> out = new java.util.LinkedHashSet<>(rest);
        for (int i = 0; i + KEY <= text.length(); i++) {
            List<Shape> list = index.get(text.substring(i, i + KEY));
            if (list != null) {
                out.addAll(list);
            }
        }
        return new ArrayList<>(out);
    }

    // ---- reading one file

    private record Tok(char kind, String text, int line) {}

    /** A '(' call, or a bare '(', '{' or '[' bracket: its name and where its arguments start. */
    private static final class Frame {
        final char bracket;
        final String name;
        final String qualifier;
        final int open;
        final List<Integer> commas = new ArrayList<>();

        Frame(char bracket, String name, String qualifier, int open) {
            this.bracket = bracket;
            this.name = name;
            this.qualifier = qualifier;
            this.open = open;
        }
    }

    private static final class FileReader {
        final Sources sources;
        final String file;
        final String text;
        final List<Tok> toks = new ArrayList<>();
        int[] match;
        String mesHelper;

        FileReader(Sources sources, String file, String text) {
            this.sources = sources;
            this.file = file;
            this.text = text;
        }

        void read() {
            tokenize();
            imports();
            match = new int[toks.size()];
            Deque<Integer> open = new ArrayDeque<>();
            for (int i = 0; i < toks.size(); i++) {
                match[i] = -1;
                String t = toks.get(i).text;
                if (toks.get(i).kind == 'p') {
                    if (t.equals("(") || t.equals("{") || t.equals("[")) {
                        open.push(i);
                    } else if (t.equals(")") || t.equals("}") || t.equals("]")) {
                        if (!open.isEmpty()) {
                            int o = open.pop();
                            match[o] = i;
                            match[i] = o;
                        }
                    }
                }
            }
            Deque<Frame> stack = new ArrayDeque<>();
            for (int i = 0; i < toks.size(); i++) {
                Tok t = toks.get(i);
                if (t.kind == 's') {
                    Frame call = enclosingCall(stack);
                    sources.addLit(t.text, site(t.line, call), false);
                    continue;
                }
                if (t.kind != 'p') {
                    continue;
                }
                switch (t.text) {
                    case "(" -> {
                        String name = null;
                        String qualifier = null;
                        if (i > 0 && toks.get(i - 1).kind == 'i' && !KEYWORDS.contains(toks.get(i - 1).text)) {
                            name = toks.get(i - 1).text;
                            if (i > 2 && toks.get(i - 2).text.equals(".") && toks.get(i - 3).kind == 'i') {
                                qualifier = toks.get(i - 3).text;
                            }
                        }
                        stack.push(new Frame('(', name, qualifier, i));
                    }
                    case "{", "[" -> stack.push(new Frame(t.text.charAt(0), null, null, i));
                    case ")", "}", "]" -> {
                        if (!stack.isEmpty()) {
                            Frame f = stack.pop();
                            if (f.bracket == '(' && f.name != null) {
                                arguments(f, i, stack);
                            } else if (f.bracket == '{') {
                                elements(f, i);
                            }
                        }
                    }
                    case "," -> {
                        if (!stack.isEmpty()) {
                            stack.peek().commas.add(i);
                        }
                    }
                    case "=" -> assignment(i);
                    default -> { }
                }
            }
        }

        private void imports() {
            boolean functions = false;
            boolean runescript = false;
            for (int i = 0; i + 1 < toks.size(); i++) {
                if (!toks.get(i).text.equals("import") || !toks.get(i + 1).text.equals("static")) {
                    continue;
                }
                StringBuilder b = new StringBuilder();
                int j = i + 2;
                while (j < toks.size() && !toks.get(j).text.equals(";")) {
                    b.append(toks.get(j++).text);
                }
                String imp = b.toString();
                switch (imp) {
                    case "com.openrsc.server.plugins.Functions.mes" -> mesHelper = "Functions";
                    case "com.openrsc.server.plugins.RuneScript.mes" -> mesHelper = "RuneScript";
                    case "com.openrsc.server.plugins.Functions.*" -> functions = true;
                    case "com.openrsc.server.plugins.RuneScript.*" -> runescript = true;
                    default -> { }
                }
            }
            if (mesHelper == null && functions != runescript) {
                mesHelper = functions ? "Functions" : "RuneScript";
            }
        }

        private Site site(int line, Frame call) {
            if (call == null) {
                return new Site(file, line, null, null);
            }
            return new Site(file, line, call.name, channel(call));
        }

        /** The nearest enclosing call that sends text; a block between stops the search. */
        private static Frame enclosingCall(Deque<Frame> stack) {
            for (Frame f : stack) {
                if (f.bracket == '{') {
                    return null;
                }
                if (f.bracket == '(' && f.name != null && Channels.KNOWN.contains(f.name)) {
                    return f;
                }
            }
            return null;
        }

        private List<int[]> args(Frame f, int close) {
            List<int[]> out = new ArrayList<>();
            int start = f.open + 1;
            for (int c : f.commas) {
                out.add(new int[] {start, c});
                start = c + 1;
            }
            if (start < close) {
                out.add(new int[] {start, close});
            }
            return out;
        }

        private Channel channel(Frame f) {
            int close = match[f.open];
            List<int[]> args = close < 0 ? List.of() : args(f, close);
            String typed = null;
            for (int[] a : args) {
                for (int i = a[0]; i + 2 < a[1]; i++) {
                    if (toks.get(i).text.equals("MessageType") && toks.get(i + 1).text.equals(".")) {
                        typed = toks.get(i + 2).text;
                    }
                }
            }
            Channel fromType = typed == null ? null : switch (typed) {
                case "GAME" -> Channel.GAME;
                case "QUEST" -> Channel.QUEST;
                case "TRADE" -> Channel.TRADE;
                case "INVENTORY" -> Channel.INVENTORY;
                default -> Channel.MESSAGE;
            };
            return switch (f.name) {
                case "message", "omes", "closeGenericObject", "openGenericObject" -> Channel.GAME;
                case "sendMessage", "playerServerMessage", "sendPlayerServerMessage" -> fromType != null ? fromType
                    : f.name.equals("sendMessage") ? Channel.GAME : Channel.MESSAGE;
                case "mes" -> {
                    String helper = f.qualifier != null && (f.qualifier.equals("Functions") || f.qualifier.equals("RuneScript"))
                        ? f.qualifier : mesHelper;
                    if (helper == null) {
                        yield Channel.MESSAGE;
                    }
                    if (helper.equals("RuneScript")) {
                        yield Channel.GAME;
                    }
                    boolean npcFirst = args.size() >= 2 && !hasString(args.getFirst()) && NPC_ARG.matcher(join(args.getFirst())).matches();
                    yield npcFirst ? Channel.GAME : Channel.QUEST;
                }
                case "npcsay", "npcYell", "ChatMessage" -> Channel.NPC;
                case "say", "qsay" -> Channel.PLAYER;
                case "multi", "sendMenu" -> Channel.MENU;
                case "sendBox" -> Channel.BOX;
                default -> null;
            };
        }

        private boolean hasString(int[] range) {
            for (int i = range[0]; i < range[1]; i++) {
                if (toks.get(i).kind == 's') {
                    return true;
                }
            }
            return false;
        }

        private String join(int[] range) {
            StringBuilder b = new StringBuilder();
            for (int i = range[0]; i < range[1]; i++) {
                b.append(toks.get(i).text);
            }
            return b.toString();
        }

        private void arguments(Frame f, int close, Deque<Frame> stack) {
            Frame call = Channels.KNOWN.contains(f.name) ? f : enclosingCall(stack);
            for (int[] a : args(f, close)) {
                value(a[0], a[1], call);
            }
        }

        /** An array initialiser's elements, or a block's statements: only concatenations are kept, as unrouted shapes. */
        private void elements(Frame f, int close) {
            int start = f.open + 1;
            List<Integer> cuts = new ArrayList<>(f.commas);
            cuts.add(close);
            for (int c : cuts) {
                if (c > start && toks.get(start).kind == 's') {
                    value(start, c, null);
                }
                start = c + 1;
            }
        }

        /** {@code x = <value>;}: the value up to the next ';' or ',' at its own depth. */
        private void assignment(int eq) {
            int end = eq + 1;
            while (end < toks.size()) {
                Tok t = toks.get(end);
                if (t.kind == 'p') {
                    if (t.text.equals("(") || t.text.equals("{") || t.text.equals("[")) {
                        if (match[end] < 0) {
                            return;
                        }
                        end = match[end] + 1;
                        continue;
                    }
                    if (t.text.equals(";") || t.text.equals(",") || t.text.equals(")") || t.text.equals("}") || t.text.equals("]")) {
                        break;
                    }
                }
                end++;
            }
            value(eq + 1, end, null);
        }

        /** Keeps a concatenation of literals as a joined literal, and one with other values as shapes. */
        private void value(int s, int e, Frame call) {
            boolean concatenated = false;
            for (int i = s; i < e; i++) {
                Tok t = toks.get(i);
                if (t.kind == 'p' && (t.text.equals("+") || t.text.equals("?"))) {
                    concatenated = true;
                    break;
                }
                if (t.kind == 'i' && t.text.equals("format")) {
                    concatenated = true;
                    break;
                }
            }
            if (!concatenated || !hasString(new int[] {s, e})) {
                return;
            }
            Site site = site(firstString(s, e), call);
            for (List<String> alt : expr(s, e, 0)) {
                List<String> parts = merge(alt);
                boolean holes = parts.contains(null);
                if (!holes && parts.size() == 1) {
                    sources.addLit(parts.getFirst(), site, true);
                } else if (holes) {
                    sources.addShape(parts, site);
                }
            }
        }

        private int firstString(int s, int e) {
            for (int i = s; i < e; i++) {
                if (toks.get(i).kind == 's') {
                    return toks.get(i).line;
                }
            }
            return toks.get(s).line;
        }

        /** The alternatives of an expression as parts, a null part a hole: ternaries branch, '+' concatenates. */
        private List<List<String>> expr(int s, int e, int depth) {
            List<List<String>> hole = List.of(java.util.Arrays.asList((String) null));
            if (s >= e || depth > 6) {
                return hole;
            }
            int q = -1;
            int colon = -1;
            int nested = 0;
            for (int i = s; i < e; i++) {
                String t = toks.get(i).text;
                if (toks.get(i).kind == 'p' && match[i] > i) {
                    i = match[i];
                    continue;
                }
                if (t.equals("?")) {
                    if (q < 0) {
                        q = i;
                    } else {
                        nested++;
                    }
                } else if (t.equals(":") && q >= 0) {
                    if (nested == 0) {
                        colon = i;
                        break;
                    }
                    nested--;
                }
            }
            if (q >= 0 && colon > q) {
                List<List<String>> out = new ArrayList<>(expr(q + 1, colon, depth + 1));
                out.addAll(expr(colon + 1, e, depth + 1));
                return out.size() > 16 ? out.subList(0, 16) : out;
            }
            List<int[]> terms = new ArrayList<>();
            int start = s;
            for (int i = s; i < e; i++) {
                if (toks.get(i).kind == 'p' && match[i] > i) {
                    i = match[i];
                    continue;
                }
                if (toks.get(i).text.equals("+") && i > start) {
                    terms.add(new int[] {start, i});
                    start = i + 1;
                }
            }
            terms.add(new int[] {start, e});
            List<List<String>> acc = new ArrayList<>();
            acc.add(new ArrayList<>());
            for (int[] term : terms) {
                List<List<String>> alts = term(term[0], term[1], depth);
                List<List<String>> next = new ArrayList<>();
                for (List<String> a : acc) {
                    for (List<String> b : alts) {
                        if (next.size() >= 16) {
                            break;
                        }
                        List<String> c = new ArrayList<>(a);
                        c.addAll(b);
                        next.add(c);
                    }
                }
                acc = next;
            }
            return acc;
        }

        private List<List<String>> term(int s, int e, int depth) {
            List<List<String>> hole = List.of(java.util.Arrays.asList((String) null));
            if (e - s == 1 && toks.get(s).kind == 's') {
                return List.of(List.of(toks.get(s).text));
            }
            if (toks.get(s).text.equals("(") && match[s] == e - 1) {
                return expr(s + 1, e - 1, depth + 1);
            }
            if (e - s >= 5 && toks.get(s).text.equals("String") && toks.get(s + 2).text.equals("format") && toks.get(s + 3).text.equals("(")
                && match[s + 3] == e - 1 && toks.get(s + 4).kind == 's') {
                List<String> parts = new ArrayList<>();
                String f = toks.get(s + 4).text;
                Matcher m = FORMAT.matcher(f);
                int at = 0;
                StringBuilder lit = new StringBuilder();
                while (m.find()) {
                    lit.append(f, at, m.start());
                    if (m.group().equals("%%")) {
                        lit.append('%');
                    } else {
                        parts.add(lit.toString());
                        lit.setLength(0);
                        parts.add(null);
                    }
                    at = m.end();
                }
                lit.append(f.substring(at));
                parts.add(lit.toString());
                return List.of(parts);
            }
            return hole;
        }

        private static List<String> merge(List<String> parts) {
            List<String> out = new ArrayList<>();
            for (String p : parts) {
                if (p != null && p.isEmpty()) {
                    continue;
                }
                if (!out.isEmpty() && p != null && out.getLast() != null) {
                    out.set(out.size() - 1, out.getLast() + p);
                } else if (!out.isEmpty() && p == null && out.getLast() == null) {
                    continue;
                } else {
                    out.add(p);
                }
            }
            return out;
        }

        private void tokenize() {
            int line = 1;
            int n = text.length();
            int i = 0;
            while (i < n) {
                char c = text.charAt(i);
                if (c == '\n') {
                    line++;
                    i++;
                } else if (Character.isWhitespace(c)) {
                    i++;
                } else if (c == '/' && i + 1 < n && text.charAt(i + 1) == '/') {
                    while (i < n && text.charAt(i) != '\n') {
                        i++;
                    }
                } else if (c == '/' && i + 1 < n && text.charAt(i + 1) == '*') {
                    i += 2;
                    while (i + 1 < n && !(text.charAt(i) == '*' && text.charAt(i + 1) == '/')) {
                        if (text.charAt(i) == '\n') {
                            line++;
                        }
                        i++;
                    }
                    i += 2;
                } else if (c == '"') {
                    StringBuilder b = new StringBuilder();
                    int at = line;
                    i++;
                    while (i < n && text.charAt(i) != '"' && text.charAt(i) != '\n') {
                        char d = text.charAt(i);
                        if (d == '\\' && i + 1 < n) {
                            char x = text.charAt(++i);
                            switch (x) {
                                case 'n' -> b.append('\n');
                                case 't' -> b.append('\t');
                                case 'u' -> {
                                    if (i + 4 < n) {
                                        b.append((char) Integer.parseInt(text.substring(i + 1, i + 5), 16));
                                        i += 4;
                                    }
                                }
                                default -> b.append(x);
                            }
                        } else {
                            b.append(d);
                        }
                        i++;
                    }
                    i++;
                    toks.add(new Tok('s', b.toString(), at));
                } else if (c == '\'') {
                    int j = i + 1;
                    while (j < n && text.charAt(j) != '\'' && text.charAt(j) != '\n') {
                        if (text.charAt(j) == '\\') {
                            j++;
                        }
                        j++;
                    }
                    toks.add(new Tok('c', text.substring(i, Math.min(n, j + 1)), line));
                    i = j + 1;
                } else if (Character.isJavaIdentifierStart(c)) {
                    int j = i + 1;
                    while (j < n && Character.isJavaIdentifierPart(text.charAt(j))) {
                        j++;
                    }
                    toks.add(new Tok('i', text.substring(i, j), line));
                    i = j;
                } else if (Character.isDigit(c)) {
                    int j = i + 1;
                    while (j < n && (Character.isLetterOrDigit(text.charAt(j)) || text.charAt(j) == '.' || text.charAt(j) == '_')) {
                        j++;
                    }
                    toks.add(new Tok('n', text.substring(i, j), line));
                    i = j;
                } else {
                    String two = i + 1 < n ? text.substring(i, i + 2) : "";
                    if (List.of("==", "!=", "<=", ">=", "+=", "-=", "&&", "||", "++", "--", "->", "::", "*=", "/=", "|=", "&=").contains(two)) {
                        toks.add(new Tok('p', two, line));
                        i += 2;
                    } else {
                        toks.add(new Tok('p', String.valueOf(c), line));
                        i++;
                    }
                }
            }
        }
    }

    /** The calls whose string arguments are text a player sees. */
    static final class Channels {
        static final Set<String> KNOWN = Set.of("message", "omes", "closeGenericObject", "openGenericObject", "sendMessage",
            "playerServerMessage", "sendPlayerServerMessage", "mes", "npcsay", "npcYell", "ChatMessage", "say", "qsay", "multi", "sendMenu",
            "sendBox");

        private Channels() {}
    }

    static String typeName(int jagexType) {
        return switch (jagexType) {
            case 0 -> "GAME";
            case 3 -> "QUEST";
            case 6 -> "TRADE";
            case 7 -> "INVENTORY";
            default -> Integer.toString(jagexType);
        };
    }

    static String lower(String s) {
        return s.toLowerCase(Locale.ROOT);
    }
}
