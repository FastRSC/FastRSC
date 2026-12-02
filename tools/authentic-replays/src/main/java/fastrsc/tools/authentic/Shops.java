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
import java.util.Map;
import java.util.Set;
import java.util.TreeMap;
import java.util.regex.Matcher;
import java.util.regex.Pattern;
import java.util.stream.Collectors;
import java.util.stream.Stream;

/**
 * Shops in the replays against upstream's shop definitions. Every SEND_SHOP_OPEN Jagex sent gives
 * the shop's header (general store, sell and buy modifiers, stock sensitivity) and each item with
 * its stock and base stock (S/net/rsc/ActionSender.java:1943-1971 writes the same fields). Each
 * distinct shop seen, by the NPC the player had talked to and its base items, is matched to the
 * upstream {@code new Shop(general, respawnRate, buyModifier, sellModifier, priceModifier, items)}
 * (S/model/Shop.java:25) holding the most of its items, and the two are compared field by field. Items
 * missing from ItemDefs.json are custom content an authentic world does not stock.
 *
 * <p>Prices: for every one-item SHOP_BUY or SHOP_SELL the client sent, the change in carried coins
 * that followed is the price Jagex charged or paid. Upstream's price for the same item at the same
 * stock is {@code max(10, modifier + clamp(priceModifier * (base - stock), ±100)) * basePrice / 100}
 * (S/model/Shop.java:213-224, :259-273, :329-357, the item's base price from ItemDefs.json).
 *
 * <p>Usage: {@code Shops <archive root> <upstream checkout> <out dir>}; writes {@code shops.md}
 * and {@code shops.tsv}.
 */
public final class Shops {

    /** An upstream shop: its file and line, header, and items as id and base stock. */
    record Def(String file, int line, boolean general, int buy, int sell, int sensitivity, List<int[]> items, Set<Integer> npcs,
               boolean conditional) {

        String where() {
            return file + ":" + line;
        }

        Integer base(int id) {
            for (int[] i : items) {
                if (i[0] == id) {
                    return i[1];
                }
            }
            return null;
        }
    }

    /** A shop as Jagex sent it: header and base items in order. */
    record Seen(int npc, boolean general, int sell, int buy, int sensitivity, List<int[]> items) {

        String key() {
            return npc + "|" + general + "|" + sell + "|" + buy + "|" + sensitivity + "|"
                + items.stream().map(i -> i[0] + "x" + i[1]).collect(Collectors.joining(","));
        }
    }

    private static final Pattern ENUM = Pattern.compile("^\\s*([A-Z0-9_]+)\\((-?\\d+)\\)", Pattern.MULTILINE);
    private static final Pattern ITEM = Pattern.compile("new\\s+Item\\(\\s*ItemId\\.([A-Z0-9_]+)\\.id\\(\\)\\s*,\\s*(\\d+)\\s*\\)");
    private static final Pattern NPC = Pattern.compile("NpcId\\.([A-Z0-9_]+)\\.id\\(\\)");

    private final List<Def> defs = new ArrayList<>();
    private final Defs itemDefs;
    private final Map<String, Seen> seen = new LinkedHashMap<>();
    private final Map<String, Proof> seenProof = new HashMap<>();
    /** By shop key, item, buy or sell, stock: the coins that changed hands, and how often. */
    private final Map<String, Map<Integer, Integer>> prices = new TreeMap<>();
    private final Map<String, Proof> priceProof = new HashMap<>();
    private final Map<String, String> priceShop = new HashMap<>();
    private int replays;

    private Shops(Defs itemDefs) {
        this.itemDefs = itemDefs;
    }

    public static void main(String[] args) throws IOException {
        Path root = Archive.root(args[0]);
        Path upstream = Path.of(args[1]);
        Path out = Path.of(args[2]);
        Shops s = new Shops(Defs.read(upstream));
        s.readDefs(upstream);
        Archive.each(Archive.unique(Archive.entries(root)), 4, res -> {
            if (res.replay() != null) {
                s.replays++;
                s.add(res.entry(), res.replay());
            }
        });
        Files.createDirectories(out);
        try (PrintStream md = new PrintStream(Files.newOutputStream(out.resolve("shops.md")), false, "UTF-8");
             PrintStream tsv = new PrintStream(Files.newOutputStream(out.resolve("shops.tsv")), false, "UTF-8")) {
            s.report(md, tsv);
        }
    }

    private static Map<String, Integer> enumIds(Path file) throws IOException {
        Map<String, Integer> out = new HashMap<>();
        Matcher m = ENUM.matcher(Files.readString(file));
        while (m.find()) {
            out.putIfAbsent(m.group(1), Integer.parseInt(m.group(2)));
        }
        return out;
    }

    private void readDefs(Path upstream) throws IOException {
        Path constants = upstream.resolve("server/src/com/openrsc/server/constants");
        Map<String, Integer> items = enumIds(constants.resolve("ItemId.java"));
        Map<String, Integer> npcs = enumIds(constants.resolve("NpcId.java"));
        try (Stream<Path> files = Files.walk(upstream.resolve("server/plugins"))) {
            for (Path f : (Iterable<Path>) files.filter(p -> p.toString().endsWith(".java")).sorted()::iterator) {
                String raw = Files.readString(f);
                if (!raw.contains("new Shop(")) {
                    continue;
                }
                String text = stripComments(raw);
                String rel = f.toString().substring(f.toString().indexOf("/server/") + 8);
                Set<Integer> fileNpcs = new HashSet<>();
                Matcher nm = NPC.matcher(text);
                while (nm.find()) {
                    Integer id = npcs.get(nm.group(1));
                    if (id != null) {
                        fileNpcs.add(id);
                    }
                }
                Map<String, Def> byVariable = new HashMap<>();
                int at = text.indexOf("new Shop(");
                while (at >= 0) {
                    int open = at + "new Shop".length();
                    int close = closing(text, open);
                    String args = text.substring(open + 1, close);
                    List<String> parts = topLevel(args);
                    int line = (int) raw.substring(0, Math.min(raw.length(), lineOffset(raw, text, at))).chars().filter(c -> c == '\n').count() + 1;
                    String variable = assignedTo(text, at);
                    if (parts.size() >= 5 && (parts.getFirst().strip().equals("true") || parts.getFirst().strip().equals("false"))) {
                        boolean conditional = args.contains("?") || args.contains("config");
                        List<int[]> list = items(args, items);
                        if (list.isEmpty()) {
                            Matcher copy = COPY_OF_RANGE.matcher(args);
                            if (copy.find()) {
                                List<int[]> array = items(arrayLiteral(text, copy.group(1)), items);
                                int from = intOr(copy.group(2));
                                int to = intOr(copy.group(3));
                                conditional |= to < 0;
                                list = array.subList(Math.max(0, from), to < 0 ? array.size() : Math.min(array.size(), to));
                            } else {
                                list = items(authenticPart(text.substring(methodStart(text, at), at)), items);
                                conditional = true;
                            }
                        }
                        list = list.stream().filter(i -> itemDefs.items.containsKey(i[0])).toList();
                        Def d = new Def(rel, line, parts.getFirst().strip().equals("true"), intOr(parts.get(2)), intOr(parts.get(3)),
                            intOr(parts.get(4)), list, fileNpcs, conditional);
                        defs.add(d);
                        if (variable != null) {
                            byVariable.put(variable, d);
                        }
                    } else if (parts.size() >= 2 && byVariable.containsKey(parts.getFirst().strip())) {
                        Def from = byVariable.get(parts.getFirst().strip());
                        Set<Integer> owners = new HashSet<>();
                        for (String part : parts.subList(2, parts.size())) {
                            Matcher m = NPC.matcher(part);
                            if (m.find() && npcs.containsKey(m.group(1))) {
                                owners.add(npcs.get(m.group(1)));
                            }
                        }
                        defs.add(new Def(rel, line, from.general(), from.buy(), from.sell(), from.sensitivity(), from.items(), owners,
                            from.conditional()));
                    }
                    at = text.indexOf("new Shop(", close);
                }
            }
        }
    }

    private static final Pattern COPY_OF_RANGE = Pattern.compile("Arrays\\.copyOfRange\\(\\s*(\\w+)\\s*,\\s*([^,]+?)\\s*,\\s*([^)]+?)\\s*\\)");

    private static List<int[]> items(String text, Map<String, Integer> ids) {
        List<int[]> list = new ArrayList<>();
        Matcher im = ITEM.matcher(text);
        while (im.find()) {
            Integer id = ids.get(im.group(1));
            list.add(new int[] {id == null ? -1 : id, Integer.parseInt(im.group(2))});
        }
        return list;
    }

    /** The variable a {@code new Shop(} at {@code at} is assigned to, if any. */
    private static String assignedTo(String text, int at) {
        Matcher m = Pattern.compile("(\\w+)\\s*=\\s*$").matcher(text.substring(Math.max(0, at - 80), at));
        return m.find() ? m.group(1) : null;
    }

    /** The {@code {...}} initialiser of the item array named {@code name}. */
    private static String arrayLiteral(String text, String name) {
        Matcher m = Pattern.compile("\\b" + Pattern.quote(name) + "\\s*=\\s*new\\s+Item\\s*\\[\\s*\\]\\s*\\{").matcher(text);
        if (!m.find()) {
            return "";
        }
        int depth = 1;
        int i = m.end();
        for (; i < text.length() && depth > 0; i++) {
            depth += text.charAt(i) == '{' ? 1 : text.charAt(i) == '}' ? -1 : 0;
        }
        return text.substring(m.end(), i);
    }

    /** Where the method holding {@code at} starts: just after the last method header before it. */
    private static int methodStart(String text, int at) {
        Matcher m = Pattern.compile("(public|private|protected)[^;{}=]*\\([^;{}]*\\)\\s*\\{").matcher(text.substring(0, at));
        int start = 0;
        while (m.find()) {
            start = m.end();
        }
        return start;
    }

    /** The text with every {@code if (...custom...) { ... }} block cut out: what an authentic world builds. */
    private static String authenticPart(String body) {
        StringBuilder out = new StringBuilder();
        Matcher m = Pattern.compile("if\\s*\\(([^{]*)\\)\\s*\\{").matcher(body);
        int at = 0;
        while (m.find(at)) {
            int depth = 1;
            int i = m.end();
            for (; i < body.length() && depth > 0; i++) {
                depth += body.charAt(i) == '{' ? 1 : body.charAt(i) == '}' ? -1 : 0;
            }
            out.append(body, at, m.start());
            if (!m.group(1).contains("CUSTOM") && !m.group(1).contains("Custom")) {
                out.append(body, m.start(), i);
            }
            at = i;
        }
        out.append(body.substring(Math.min(at, body.length())));
        return out.toString();
    }

    /** The offset in the raw file of the {@code n}th "new Shop(" of the comment-stripped text at {@code at}. */
    private static int lineOffset(String raw, String stripped, int at) {
        int n = 0;
        int i = stripped.indexOf("new Shop(");
        while (i >= 0 && i < at) {
            n++;
            i = stripped.indexOf("new Shop(", i + 1);
        }
        int r = -1;
        for (int k = 0; k <= n; k++) {
            r = raw.indexOf("new Shop(", r + 1);
            while (r >= 0 && commented(raw, r)) {
                r = raw.indexOf("new Shop(", r + 1);
            }
        }
        return Math.max(r, 0);
    }

    private static boolean commented(String raw, int at) {
        int lineStart = raw.lastIndexOf('\n', at) + 1;
        return raw.substring(lineStart, at).contains("//");
    }

    private static int intOr(String s) {
        s = s.strip();
        try {
            if (s.contains("*")) {
                int v = 1;
                for (String f : s.split("\\*")) {
                    v *= Integer.parseInt(f.strip());
                }
                return v;
            }
            return Integer.parseInt(s);
        } catch (NumberFormatException e) {
            return -1;
        }
    }

    private static String stripComments(String s) {
        StringBuilder b = new StringBuilder(s.length());
        int i = 0;
        while (i < s.length()) {
            char c = s.charAt(i);
            if (c == '"') {
                int j = i + 1;
                while (j < s.length() && s.charAt(j) != '"' && s.charAt(j) != '\n') {
                    j += s.charAt(j) == '\\' ? 2 : 1;
                }
                b.append(s, i, Math.min(s.length(), j + 1));
                i = j + 1;
            } else if (s.startsWith("//", i)) {
                while (i < s.length() && s.charAt(i) != '\n') {
                    i++;
                }
            } else if (s.startsWith("/*", i)) {
                int j = s.indexOf("*/", i + 2);
                i = j < 0 ? s.length() : j + 2;
            } else {
                b.append(c);
                i++;
            }
        }
        return b.toString();
    }

    private static int closing(String s, int open) {
        int depth = 0;
        for (int i = open; i < s.length(); i++) {
            char c = s.charAt(i);
            if (c == '"') {
                i++;
                while (i < s.length() && s.charAt(i) != '"') {
                    i += s.charAt(i) == '\\' ? 2 : 1;
                }
            } else if (c == '(') {
                depth++;
            } else if (c == ')' && --depth == 0) {
                return i;
            }
        }
        return s.length();
    }

    private static List<String> topLevel(String args) {
        List<String> out = new ArrayList<>();
        int depth = 0;
        int start = 0;
        for (int i = 0; i < args.length(); i++) {
            char c = args.charAt(i);
            if (c == '(' || c == '{' || c == '[') {
                depth++;
            } else if (c == ')' || c == '}' || c == ']') {
                depth--;
            } else if (c == ',' && depth == 0) {
                out.add(args.substring(start, i));
                start = i + 1;
            }
        }
        out.add(args.substring(start));
        return out;
    }

    /** One pending trade: the item, the stock the client saw, buy or sell, and the coins carried then. */
    private record Trade(int frame, int item, int stock, boolean buy, long coins, String shop) {}

    private void add(Archive.Entry e, Replay r) {
        Map<Integer, Integer> npcIds = new HashMap<>();
        List<int[]> inventory = new ArrayList<>();
        int talked = -1;
        int ci = 0;
        Trade pending = null;
        String shopKey = null;
        int pendingIndex = 0;
        Packet pendingPacket = null;
        for (int i = 0; i < r.server.size(); i++) {
            Packet p = r.server.get(i);
            while (ci < r.client.size() && r.client.get(ci).frame() < p.frame()) {
                Packet c = r.client.get(ci++);
                if (c.connect() || c.scrubbed()) {
                    continue;
                }
                Payload d = c.read();
                try {
                    if ((c.opcode() == 153 || c.opcode() == 202) && c.payload().length == 2) {
                        talked = npcIds.getOrDefault(d.u16(), -1);
                    } else if ((c.opcode() == 236 || c.opcode() == 221) && c.payload().length == 6 && shopKey != null) {
                        int item = d.u16();
                        int stock = d.u16();
                        int amount = d.u16();
                        pending = amount == 1 ? new Trade(c.frame(), item, stock, c.opcode() == 236, coins(inventory), shopKey) : null;
                    }
                } catch (Payload.Overrun ex) {
                    continue;
                }
            }
            if (p.connect()) {
                inventory.clear();
                continue;
            }
            Payload d = p.read();
            try {
                switch (p.opcode()) {
                    case 79 -> npcs(d, npcIds);
                    case 101 -> {
                        int n = d.u8();
                        boolean general = d.u8() == 1;
                        int sell = d.u8();
                        int buy = d.u8();
                        int sens = d.u8();
                        List<int[]> items = new ArrayList<>();
                        for (int k = 0; k < n; k++) {
                            int id = d.u16();
                            d.u16();
                            int base = d.u16();
                            if (base > 0 || !general) {
                                items.add(new int[] {id, base});
                            }
                        }
                        Seen s = new Seen(talked, general, sell, buy, sens, items);
                        shopKey = s.key();
                        seen.putIfAbsent(shopKey, s);
                        seenProof.computeIfAbsent(shopKey, k -> new Proof()).add(e, i, p);
                    }
                    case 137 -> shopKey = null;
                    case 53 -> {
                        inventory.clear();
                        int n = d.u8();
                        for (int k = 0; k < n; k++) {
                            int id = d.u16() & 0x7FFF;
                            inventory.add(new int[] {id, itemDefs.isStackable(id) ? d.shortInt() : 1});
                        }
                    }
                    case 90 -> {
                        int slot = d.u8();
                        int id = d.u16() & 0x7FFF;
                        int amount = itemDefs.isStackable(id) && !d.done() ? d.shortInt() : 1;
                        if (slot < inventory.size()) {
                            inventory.set(slot, new int[] {id, amount});
                        } else if (slot == inventory.size()) {
                            inventory.add(new int[] {id, amount});
                        }
                    }
                    case 123 -> {
                        int slot = d.u8();
                        if (slot < inventory.size()) {
                            inventory.remove(slot);
                        }
                    }
                    default -> { }
                }
            } catch (Payload.Overrun | Layouts.Invalid ex) {
                continue;
            }
            if (pending != null && (p.opcode() == 53 || p.opcode() == 90 || p.opcode() == 123)) {
                long now = coins(inventory);
                if (now != pending.coins()) {
                    long paid = pending.buy() ? pending.coins() - now : now - pending.coins();
                    String key = pending.shop() + "\t" + pending.item() + "\t" + (pending.buy() ? "buy" : "sell") + "\t" + pending.stock();
                    prices.computeIfAbsent(key, k -> new TreeMap<>()).merge((int) paid, 1, Integer::sum);
                    priceProof.computeIfAbsent(key, k -> new Proof()).add(e, i, p);
                    pending = null;
                }
            }
            if (pending != null && p.frame() - pending.frame() > 96) {
                pending = null;
            }
        }
    }

    private static long coins(List<int[]> inventory) {
        long n = 0;
        for (int[] i : inventory) {
            if (i[0] == 10) {
                n += i[1];
            }
        }
        return n;
    }

    private static void npcs(Payload d, Map<Integer, Integer> npcIds) {
        d.startBits();
        int known = d.bits(8);
        for (int k = 0; k < known; k++) {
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

    /** The upstream shop holding the most of the seen shop's items, the talked-to NPC's file first. */
    private Def match(Seen s) {
        Def best = null;
        double bestScore = 0;
        Set<Integer> ids = s.items().stream().map(i -> i[0]).collect(Collectors.toSet());
        for (Def d : defs) {
            Set<Integer> theirs = d.items().stream().map(i -> i[0]).collect(Collectors.toSet());
            Set<Integer> both = new HashSet<>(ids);
            both.retainAll(theirs);
            Set<Integer> either = new HashSet<>(ids);
            either.addAll(theirs);
            double score = either.isEmpty() ? 0 : both.size() / (double) either.size();
            if (d.npcs().contains(s.npc())) {
                score += 0.5;
            }
            if (d.file().contains("/authentic/")) {
                score += 0.01;
            }
            if (d.general() == s.general() && d.sell() == s.sell() && d.buy() == s.buy() && d.sensitivity() == s.sensitivity()) {
                score += 0.1;
            }
            if (score > bestScore) {
                bestScore = score;
                best = d;
            }
        }
        return best;
    }

    private String name(int id) {
        return itemDefs.items.getOrDefault(id, "?");
    }

    private void report(PrintStream md, PrintStream tsv) {
        md.printf("# Shops against upstream's definitions%n%n%d recordings, %d distinct shops seen (by NPC and base items), %d upstream "
            + "shop definitions.%n%n", replays, seen.size(), defs.size());
        tsv.println("finding\tnpc\tupstream\tjagex\tupstream value\tpackets\trecordings\texamples");
        Map<String, List<String>> byDef = new TreeMap<>();
        for (Map.Entry<String, Seen> en : seen.entrySet()) {
            Seen s = en.getValue();
            Proof proof = seenProof.get(en.getKey());
            Def d = match(s);
            String npc = s.npc() + " " + itemDefsNpc(s.npc());
            if (d == null) {
                tsv.printf("no upstream shop\t%s\t\t%s\t\t%d\t%d\t%s%n", npc, describe(s), proof.count, proof.recordings.size(), proof.cites());
                continue;
            }
            List<String> diffs = new ArrayList<>();
            if (d.general() != s.general()) {
                diffs.add("general store: Jagex " + s.general() + ", upstream " + d.general());
            }
            if (d.sell() != s.sell()) {
                diffs.add("sell modifier: Jagex " + s.sell() + ", upstream " + d.sell());
            }
            if (d.buy() != s.buy()) {
                diffs.add("buy modifier: Jagex " + s.buy() + ", upstream " + d.buy());
            }
            if (d.sensitivity() != s.sensitivity()) {
                diffs.add("stock sensitivity: Jagex " + s.sensitivity() + ", upstream " + d.sensitivity());
            }
            List<Integer> jagexOrder = s.items().stream().map(i -> i[0]).toList();
            List<Integer> upstreamOrder = d.items().stream().map(i -> i[0]).toList();
            for (int[] i : s.items()) {
                Integer base = d.base(i[0]);
                if (base == null) {
                    diffs.add("item Jagex stocks, upstream does not: " + i[0] + " " + name(i[0]) + " (base " + i[1] + ")");
                } else if (base != i[1]) {
                    diffs.add("base stock of " + i[0] + " " + name(i[0]) + ": Jagex " + i[1] + ", upstream " + base);
                }
            }
            for (int[] i : d.items()) {
                if (!jagexOrder.contains(i[0])) {
                    diffs.add("item upstream stocks, Jagex does not: " + i[0] + " " + name(i[0]) + " (base " + i[1] + ")");
                }
            }
            List<Integer> common = upstreamOrder.stream().filter(jagexOrder::contains).toList();
            List<Integer> jagexCommon = jagexOrder.stream().filter(upstreamOrder::contains).toList();
            if (!common.equals(jagexCommon)) {
                diffs.add("item order: Jagex " + jagexCommon + ", upstream " + common);
            }
            String key = d.where() + (d.conditional() ? " (conditional items)" : "");
            byDef.computeIfAbsent(key, k -> new ArrayList<>()).add(npc + ": " + (diffs.isEmpty() ? "same" : String.join("; ", diffs))
                + " (" + proof.count + " packets, " + proof.recordings.size() + " recordings)");
            for (String diff : diffs) {
                tsv.printf("%s\t%s\t%s\t%s\t\t%d\t%d\t%s%n", diff, npc, key, describe(s), proof.count, proof.recordings.size(), proof.cites());
            }
        }
        md.printf("## Shops seen, by upstream definition%n%n");
        byDef.forEach((k, v) -> {
            md.printf("- `%s`%n", k);
            v.forEach(x -> md.printf("  - %s%n", x));
        });
        md.println();

        md.printf("## Prices: coins Jagex charged or paid for one item, against upstream's formula%n%n"
            + "| Shop (npc) | Item | Trade | Stock seen | Jagex coins (count) | Upstream | Upstream shop |%n|---|---|---|---|---|---|---|%n");
        int agree = 0;
        int differ = 0;
        for (Map.Entry<String, Map<Integer, Integer>> en : prices.entrySet()) {
            String[] k = en.getKey().split("\t");
            Seen s = seen.get(k[0]);
            Def d = s == null ? null : match(s);
            int item = Integer.parseInt(k[1]);
            boolean buy = k[2].equals("buy");
            int stock = Integer.parseInt(k[3]);
            Integer expected = d == null ? null : price(d, item, stock, buy);
            int mode = en.getValue().entrySet().stream().max(Map.Entry.comparingByValue()).get().getKey();
            int total = en.getValue().values().stream().mapToInt(Integer::intValue).sum();
            boolean same = expected != null && expected == mode;
            if (same) {
                agree += total;
            } else {
                differ += total;
                Proof proof = priceProof.get(en.getKey());
                md.printf("| %d | %d %s | %s | %d | %s | %s | %s |%n", s == null ? -1 : s.npc(), item, name(item), k[2], stock, en.getValue(),
                    expected, d == null ? "" : d.where());
                tsv.printf("price\t%d %s\t%s\t%s %d %s at stock %d: %s\t%s\t%d\t%d\t%s%n", s == null ? -1 : s.npc(), itemDefsNpc(s == null ? -1 : s.npc()),
                    d == null ? "" : d.where(), k[2], item, name(item), stock, en.getValue(), expected, total, proof.recordings.size(), proof.cites());
            }
        }
        md.printf("%nOne-item trades whose coins matched upstream's price: %d; differed: %d.%n", agree, differ);
    }

    private final Map<Integer, String> npcNames = new HashMap<>();

    private String itemDefsNpc(int id) {
        if (npcNames.isEmpty()) {
            npcNames.putAll(itemDefs.npcs);
        }
        return npcNames.getOrDefault(id, "?");
    }

    /** Upstream's price for one item at a stock (S/model/Shop.java:213-224, :259-273, :329-357). */
    private Integer price(Def d, int item, int stock, boolean buy) {
        Integer basePrice = itemDefs.basePrice.get(item);
        if (basePrice == null) {
            return null;
        }
        Integer base = d.base(item);
        int offset;
        if (buy) {
            offset = d.sensitivity() * ((base == null ? 0 : base) - stock);
        } else {
            offset = d.sensitivity() * ((base == null ? 0 : base) + 1 - (stock + 1));
        }
        offset = Math.max(-100, Math.min(100, offset));
        int mod = Math.max(10, (buy ? d.buy() : d.sell()) + offset);
        return mod * basePrice / 100;
    }

    private String describe(Seen s) {
        return (s.general() ? "general, " : "") + "sell " + s.sell() + ", buy " + s.buy() + ", sensitivity " + s.sensitivity() + ", items "
            + s.items().stream().map(i -> i[0] + "x" + i[1]).collect(Collectors.joining(" "));
    }
}
