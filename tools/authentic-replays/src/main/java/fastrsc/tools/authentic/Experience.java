package fastrsc.tools.authentic;

import java.io.IOException;
import java.io.PrintStream;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.HashMap;
import java.util.HashSet;
import java.util.List;
import java.util.Locale;
import java.util.Map;
import java.util.Set;
import java.util.TreeMap;
import java.util.TreeSet;
import java.util.regex.Matcher;
import java.util.regex.Pattern;
import java.util.stream.Collectors;
import java.util.stream.Stream;

/**
 * Experience per action in the replays against upstream's definitions. Every rise of a skill's
 * experience (SEND_STATS, SEND_STAT, SEND_EXPERIENCE, in protocol units, upstream's units too) is
 * attributed to what happened in the same tick: the server message, the items that entered or
 * left the inventory, an NPC the player was fighting dying.
 *
 * <ul>
 *   <li>Skilling: each (skill, item gained or lost) and (skill, message) with its experience
 *       counts; where an upstream definition with an {@code exp} field names the item
 *       (conf/server/defs/extras, SpellDef.xml), the definition's values are compared.</li>
 *   <li>Kills: the Hits experience on a kill (Jagex sends no final hit, only the "victory" sound and the
 *       experience; the NPC is the one the player attacked and last saw hit), against upstream's
 *       share for a player that did all the damage: {@code (int) (combatXp / hits * hits)} with
 *       {@code combatXp = 2 * level + 20} and the NPC's level from its definition's stats
 *       (S/model/entity/npc/Npc.java:668-750, S/util/rsc/Formulae.java:236-242, :424-444).</li>
 * </ul>
 * Usage: {@code Experience <archive root> <upstream checkout> <out dir>}; writes
 * {@code experience.md} and {@code experience.tsv}.
 */
public final class Experience {

    /**
     * An upstream definition carrying experience: its file and entry, the item fields an action
     * yields ({@code products}), and the entry's key and the fields it consumes ({@code inputs}).
     */
    record XpDef(String file, String entry, int exp, Set<Integer> products, Set<Integer> inputs, String skill) {}

    private static final Set<String> INPUT_FIELDS = Set.of("secondID", "unfinishedID", "gemID", "reqOreId");

    /** The skill a definition file's experience goes to. */
    private static String skillOf(String file) {
        return file.startsWith("ObjectWoodcutting") ? "woodcutting" : file.startsWith("ObjectMining") ? "mining"
            : file.startsWith("ObjectFishing") ? "fishing" : file.contains("Cooking") ? "cooking" : file.startsWith("Firemaking") ? "firemaking"
            : file.startsWith("ItemSmelting") || file.startsWith("ItemSmithing") ? "smithing"
            : file.startsWith("ItemCrafting") || file.startsWith("ItemGem") ? "crafting" : file.startsWith("ItemHerb") || file.startsWith("ItemUnIdentHerb") ? "herblaw"
            : file.startsWith("ItemLogCut") || file.startsWith("ItemBowString") || file.startsWith("ItemArrowHead") || file.startsWith("ItemDartTip") ? "fletching"
            : file.startsWith("SpellDef") ? "magic" : "?";
    }

    record Event(int frame, int packet, Packet p) {}

    private final Defs defs;
    private final Map<Integer, int[]> npcStats = new HashMap<>();
    private final Map<Integer, List<XpDef>> xpByItem = new HashMap<>();
    private final Map<String, TreeMap<Integer, Integer>> byItem = new TreeMap<>();
    private final Map<String, TreeMap<Integer, Integer>> byMessage = new TreeMap<>();
    private final Map<Integer, TreeMap<Integer, Integer>> kills = new TreeMap<>();
    private final Map<String, Proof> proofs = new HashMap<>();
    private int replays;
    private long deathsSeen;
    private long gainsSeen;

    private Experience(Defs defs) {
        this.defs = defs;
    }

    public static void main(String[] args) throws IOException {
        Path root = Archive.root(args[0]);
        Path upstream = Path.of(args[1]);
        Path out = Path.of(args[2]);
        Experience x = new Experience(Defs.read(upstream));
        x.readDefs(upstream);
        List<Archive.Entry> entries = Archive.unique(Archive.entries(root));
        if (args.length > 3) {
            entries = entries.subList(0, Math.min(entries.size(), Integer.parseInt(args[3])));
        }
        Archive.each(entries, 4, res -> {
            if (res.replay() != null) {
                x.replays++;
                x.add(res.entry(), res.replay());
            }
        });
        Files.createDirectories(out);
        try (PrintStream md = new PrintStream(Files.newOutputStream(out.resolve("experience.md")), false, "UTF-8");
             PrintStream tsv = new PrintStream(Files.newOutputStream(out.resolve("experience.tsv")), false, "UTF-8")) {
            x.report(md, tsv);
        }
    }

    private static final Pattern NPC = Pattern.compile("\"id\"\\s*:\\s*(\\d+)[^{}]*?\"attack\"\\s*:\\s*(\\d+)[^{}]*?\"strength\"\\s*:\\s*(\\d+)"
        + "[^{}]*?\"hits\"\\s*:\\s*(\\d+)[^{}]*?\"defense\"\\s*:\\s*(\\d+)[^{}]*?\"ranged\"\\s*:\\s*(\\w+)");
    private static final Pattern EXP = Pattern.compile("<exp>(\\d+)</exp>");
    private static final Pattern CONTAINER = Pattern.compile("<(\\w+)>\\s*<");

    /** The innermost element holding {@code at} whose content is other elements: the definition an {@code <exp>} belongs to. */
    private static int[] enclosing(String text, int at) {
        Matcher m = CONTAINER.matcher(text);
        int[] best = null;
        while (m.find() && m.start() < at) {
            int close = text.indexOf("</" + m.group(1) + ">", m.end());
            if (close > at) {
                best = new int[] {m.start(), close};
            }
        }
        return best;
    }
    private static final Pattern FIELD = Pattern.compile("<(\\w+)>(-?\\d+)</\\1>");
    private static final Pattern KEY = Pattern.compile("<int>(-?\\d+)</int>");

    private void readDefs(Path upstream) throws IOException {
        Path d = upstream.resolve("server/conf/server/defs");
        Matcher m = NPC.matcher(Files.readString(d.resolve("NpcDefs.json")));
        while (m.find()) {
            npcStats.put(Integer.parseInt(m.group(1)), new int[] {Integer.parseInt(m.group(2)), Integer.parseInt(m.group(3)),
                Integer.parseInt(m.group(4)), Integer.parseInt(m.group(5)), m.group(6).equals("true") ? 1 : 0});
        }
        List<Path> files = new ArrayList<>();
        try (Stream<Path> s = Files.list(d.resolve("extras"))) {
            s.filter(p -> p.toString().endsWith(".xml")).sorted().forEach(files::add);
        }
        files.add(d.resolve("SpellDef.xml"));
        for (Path f : files) {
            String text = Files.readString(f);
            String name = f.getFileName().toString();
            boolean keyIsItem = name.startsWith("Item") || name.startsWith("Firemaking");
            Matcher x = EXP.matcher(text);
            while (x.find()) {
                int[] span = enclosing(text, x.start());
                if (span == null) {
                    continue;
                }
                String body = text.substring(span[0], span[1]);
                Set<Integer> products = new TreeSet<>();
                Set<Integer> inputs = new TreeSet<>();
                Matcher fm = FIELD.matcher(body);
                while (fm.find()) {
                    String field = fm.group(1);
                    if (field.endsWith("Id") || field.endsWith("ID") || field.equals("id")) {
                        boolean input = INPUT_FIELDS.contains(field) && !name.startsWith("ItemGem");
                        (input ? inputs : products).add(Integer.parseInt(fm.group(2)));
                    }
                }
                String before = text.substring(0, span[0]);
                Matcher km = KEY.matcher(before);
                String key = "";
                while (km.find()) {
                    key = km.group(1);
                }
                if (keyIsItem && !key.isEmpty()) {
                    inputs.add(Integer.parseInt(key));
                }
                int line = (int) before.chars().filter(c -> c == '\n').count() + 1;
                XpDef def = new XpDef("conf/server/defs/" + (name.equals("SpellDef.xml") ? "" : "extras/") + name + ":" + line, key,
                    Integer.parseInt(x.group(1)), products, inputs, skillOf(name));
                Set<Integer> all = new TreeSet<>(products);
                all.addAll(inputs);
                for (int id : all) {
                    xpByItem.computeIfAbsent(id, k -> new ArrayList<>()).add(def);
                }
            }
        }
    }

    /** Upstream's NPC level for experience (S/util/rsc/Formulae.java:424-444 with isSpecial; magic and prayer at their minimum, 1). */
    static int npcLevel(int att, int str, int hits, int def, int ranged) {
        double attack = 2.0 * (att + str);
        double defense = 2.0 * def + hits;
        double mage = (1 + 1) / 8D;
        double range = 2.0 * ranged;
        double level = attack < range * 1.5D ? (2 * defense + 3 * range) / 14D + mage : (attack + defense) / 7D + mage;
        return (int) Math.floor(level);
    }

    /** Upstream's Hits experience for a kill by one player who did all of the NPC's hits in damage (S/model/entity/npc/Npc.java:730-746). */
    Integer upstreamKillHitsXp(int npc) {
        int[] s = npcStats.get(npc);
        if (s == null || s[2] <= 0) {
            return null;
        }
        int combatXp = npcLevel(s[0], s[1], s[2], s[3], s[4]) * 2 + 20;
        return (int) (((double) combatXp / (double) s[2]) * (double) s[2]);
    }

    private void add(Archive.Entry e, Replay r) {
        long[] xp = new long[18];
        java.util.Arrays.fill(xp, -1);
        List<int[]> inventory = new ArrayList<>();
        Map<Integer, Integer> npcIds = new HashMap<>();
        Set<String> names = new HashSet<>();
        List<Object[]> gains = new ArrayList<>();
        List<Object[]> messages = new ArrayList<>();
        List<Object[]> changes = new ArrayList<>();
        List<int[]> deaths = new ArrayList<>();
        Map<Integer, Integer> attacked = new HashMap<>();
        int lastHit = -1;
        int ci = 0;
        for (int i = 0; i < r.server.size(); i++) {
            Packet p = r.server.get(i);
            while (ci < r.client.size() && r.client.get(ci).frame() <= p.frame()) {
                Packet c = r.client.get(ci++);
                if (!c.connect() && !c.scrubbed() && c.opcode() == 190 && c.payload().length == 2) {
                    attacked.put((c.payload()[0] & 0xFF) << 8 | c.payload()[1] & 0xFF, c.frame());
                }
            }
            if (p.connect()) {
                java.util.Arrays.fill(xp, -1);
                inventory.clear();
                continue;
            }
            Payload d = p.read();
            try {
                switch (p.opcode()) {
                    case 156 -> {
                        d.skip(36);
                        for (int s = 0; s < 18; s++) {
                            gain(xp, s, d.s32(), i, p, gains);
                        }
                    }
                    case 159 -> {
                        int s = d.u8();
                        d.u8();
                        d.u8();
                        gain(xp, s, d.s32(), i, p, gains);
                    }
                    case 33 -> {
                        int s = d.u8();
                        gain(xp, s, d.s32(), i, p, gains);
                    }
                    case 131 -> {
                        int type = d.u8();
                        int info = d.u8();
                        String text = d.quoted();
                        if (type != 6 && (info & 1) == 0) {
                            messages.add(new Object[] {p.frame(), text});
                        }
                    }
                    case 234 -> {
                        int n = d.u16();
                        for (int k = 0; k < n; k++) {
                            d.u16();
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
                                    names.add(Dialogue.fold(d.quoted()));
                                    names.add(Dialogue.fold(d.quoted()));
                                    d.skip(d.u8());
                                    d.skip(6);
                                }
                                case 6 -> d.rscString();
                                default -> throw new Layouts.Invalid("type " + type);
                            }
                        }
                    }
                    case 149 -> {
                        names.add(Dialogue.fold(d.quoted()));
                        names.add(Dialogue.fold(d.quoted()));
                    }
                    case 79 -> npcs(d, npcIds);
                    case 204 -> {
                        if (d.quoted().equals("victory") && lastHit >= 0) {
                            deaths.add(new int[] {p.frame(), npcIds.getOrDefault(lastHit, -1), i});
                            lastHit = -1;
                        }
                    }
                    case 104 -> {
                        int n = d.u16();
                        for (int k = 0; k < n; k++) {
                            int index = d.u16();
                            int type = d.u8();
                            if (type == 1) {
                                d.u16();
                                d.rscString();
                            } else {
                                d.skip(3);
                                Integer at = attacked.get(index);
                                if (at != null && p.frame() - at < 50 * 120) {
                                    lastHit = index;
                                }
                            }
                        }
                    }
                    case 53 -> {
                        Map<Integer, Long> before = counts(inventory);
                        inventory.clear();
                        int n = d.u8();
                        for (int k = 0; k < n; k++) {
                            int id = d.u16() & 0x7FFF;
                            inventory.add(new int[] {id, defs.isStackable(id) ? d.shortInt() : 1});
                        }
                        diff(before, counts(inventory), p.frame(), changes);
                    }
                    case 90 -> {
                        Map<Integer, Long> before = counts(inventory);
                        int slot = d.u8();
                        int id = d.u16() & 0x7FFF;
                        int amount = defs.isStackable(id) && !d.done() ? d.shortInt() : 1;
                        if (slot < inventory.size()) {
                            inventory.set(slot, new int[] {id, amount});
                        } else if (slot == inventory.size()) {
                            inventory.add(new int[] {id, amount});
                        }
                        diff(before, counts(inventory), p.frame(), changes);
                    }
                    case 123 -> {
                        Map<Integer, Long> before = counts(inventory);
                        int slot = d.u8();
                        if (slot < inventory.size()) {
                            inventory.remove(slot);
                        }
                        diff(before, counts(inventory), p.frame(), changes);
                    }
                    default -> { }
                }
            } catch (Payload.Overrun | Layouts.Invalid ex) {
                continue;
            }
        }
        deathsSeen += deaths.size();
        gainsSeen += gains.size();
        Set<Integer> killGains = new HashSet<>();
        int first = 0;
        for (int[] death : deaths) {
            while (first < gains.size() && (int) gains.get(first)[0] < death[0] - 4) {
                first++;
            }
            for (int g = first; g < gains.size() && (int) gains.get(g)[0] <= death[0] + 40; g++) {
                Object[] gain = gains.get(g);
                int skill = (int) gain[1];
                if (skill <= 4) {
                    killGains.add(g);
                    if (skill == 3 && death[1] >= 0) {
                        int delta = (int) (long) gain[2];
                        kills.computeIfAbsent(death[1], k -> new TreeMap<>()).merge(delta, 1, Integer::sum);
                        proofs.computeIfAbsent("kill\t" + death[1], k -> new Proof()).add(e, (int) gain[3], (Packet) gain[4]);
                    }
                }
            }
        }
        names.remove("");
        int mi = 0;
        int chi = 0;
        for (int g = 0; g < gains.size(); g++) {
            if (killGains.contains(g)) {
                continue;
            }
            Object[] gain = gains.get(g);
            int frame = (int) gain[0];
            int skill = (int) gain[1];
            int delta = (int) (long) gain[2];
            String skillName = Inventory.SKILLS[skill];
            String label = null;
            while (mi < messages.size() && (int) messages.get(mi)[0] < frame - 4) {
                mi++;
            }
            if (mi < messages.size() && (int) messages.get(mi)[0] <= frame + 4) {
                label = (String) messages.get(mi)[1];
            }
            if (label != null) {
                String key = skillName + "\t" + (mentions(label, names) ? "<a message naming a player>" : label.replaceAll("\\d+", "N"));
                byMessage.computeIfAbsent(key, k -> new TreeMap<>()).merge(delta, 1, Integer::sum);
                proofs.computeIfAbsent("message\t" + key, k -> new Proof()).add(e, (int) gain[3], (Packet) gain[4]);
            }
            while (chi < changes.size() && (int) changes.get(chi)[0] < frame - 4) {
                chi++;
            }
            for (int ch = chi; ch < changes.size() && (int) changes.get(ch)[0] <= frame + 4; ch++) {
                Object[] c = changes.get(ch);
                {
                    String key = skillName + "\t" + ((long) c[2] > 0 ? "+" : "-") + c[1];
                    byItem.computeIfAbsent(key, k -> new TreeMap<>()).merge(delta, 1, Integer::sum);
                    proofs.computeIfAbsent("item\t" + key, k -> new Proof()).add(e, (int) gain[3], (Packet) gain[4]);
                }
            }
        }
    }

    private static void gain(long[] xp, int skill, long value, int index, Packet p, List<Object[]> gains) {
        if (skill < 0 || skill >= 18) {
            return;
        }
        if (xp[skill] >= 0 && value > xp[skill]) {
            gains.add(new Object[] {p.frame(), skill, value - xp[skill], index, p});
        }
        xp[skill] = value;
    }

    private static Map<Integer, Long> counts(List<int[]> inventory) {
        Map<Integer, Long> out = new HashMap<>();
        for (int[] i : inventory) {
            out.merge(i[0], (long) i[1], Long::sum);
        }
        return out;
    }

    private static void diff(Map<Integer, Long> before, Map<Integer, Long> after, int frame, List<Object[]> changes) {
        Set<Integer> ids = new HashSet<>(before.keySet());
        ids.addAll(after.keySet());
        for (int id : ids) {
            long d = after.getOrDefault(id, 0L) - before.getOrDefault(id, 0L);
            if (d != 0) {
                changes.add(new Object[] {frame, id, d});
            }
        }
    }

    private static boolean mentions(String text, Set<String> names) {
        String f = Dialogue.fold(text);
        for (String n : names) {
            if (n.length() >= 3 && f.contains(n)) {
                return true;
            }
        }
        return false;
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

    private static int mode(Map<Integer, Integer> m) {
        return m.entrySet().stream().max(Map.Entry.comparingByValue()).get().getKey();
    }

    private static int total(Map<Integer, Integer> m) {
        return m.values().stream().mapToInt(Integer::intValue).sum();
    }

    private void report(PrintStream md, PrintStream tsv) {
        md.printf("# Experience per action against upstream%n%n%d recordings, %d experience gains, %d deaths of NPCs the player attacked; "
            + "%d upstream definitions with experience name an item.%n%n", replays, gainsSeen, deathsSeen, xpByItem.size());
        tsv.println("check\tsubject\tjagex (xp: count)\tjagex mode\tupstream\tupstream where\tverdict\tcount\trecordings\texamples");

        md.printf("## Kills: Hits experience on the death of an NPC the player attacked%n%n| NPC | Jagex (xp: count) | Upstream | |%n|---|---|---|---|%n");
        int[] tally = new int[3];
        kills.forEach((npc, m) -> {
            Integer up = upstreamKillHitsXp(npc);
            int mode = mode(m);
            int n = total(m);
            String verdict = up == null ? "no upstream stats" : up == mode ? "same" : "differs";
            tally[up == null ? 2 : up == mode ? 0 : 1] += n;
            Proof proof = proofs.get("kill\t" + npc);
            if (n >= 3) {
                md.printf("| %d %s | %s | %s | %s |%n", npc, defs.npcs.getOrDefault(npc, "?"), top(m), up, verdict);
                tsv.printf("kill hits xp\t%d %s\t%s\t%d\t%s\tS/util/rsc/Formulae.java:236-242, S/model/entity/npc/Npc.java:730\t%s\t%d\t%d\t%s%n", npc,
                    defs.npcs.getOrDefault(npc, "?"), top(m), mode, up, verdict, n, proof.recordings.size(), proof.cites());
            }
        });
        md.printf("%nKills whose most common Hits experience is upstream's: %d; differs: %d; no stats: %d.%n%n", tally[0], tally[1], tally[2]);

        md.printf("## Skilling by item gained (+) or lost (-) in the same tick%n%n| Skill | Item | Jagex (xp: count) | Upstream definitions | |%n"
            + "|---|---|---|---|---|%n");
        byItem.forEach((k, m) -> {
            if (total(m) < 3) {
                return;
            }
            String[] f = k.split("\t");
            int id = Integer.parseInt(f[1].substring(1));
            boolean gained = f[1].startsWith("+");
            List<XpDef> ups = xpByItem.getOrDefault(id, List.of()).stream().filter(x -> x.skill().equals(f[0])
                && (gained ? x.products() : x.inputs()).contains(id)).toList();
            int mode = mode(m);
            String verdict = ups.isEmpty() ? "no definition" : ups.stream().anyMatch(x -> x.exp() == mode) ? "same" : "differs";
            String up = ups.stream().map(x -> x.exp() + " (" + x.file() + ")").distinct().collect(Collectors.joining("; "));
            Proof proof = proofs.get("item\t" + k);
            md.printf("| %s | %s %s | %s | %s | %s |%n", f[0], f[1], defs.items.getOrDefault(id, "?"), top(m), up, verdict);
            tsv.printf("item xp\t%s %s %s\t%s\t%d\t%s\t\t%s\t%d\t%d\t%s%n", f[0], f[1], defs.items.getOrDefault(id, "?"), top(m), mode, up, verdict,
                total(m), proof.recordings.size(), proof.cites());
        });
        md.printf("%n## Skilling by the message in the same tick%n%n| Skill | Message | Jagex (xp: count) |%n|---|---|---|%n");
        byMessage.forEach((k, m) -> {
            if (total(m) < 3) {
                return;
            }
            String[] f = k.split("\t");
            Proof proof = proofs.get("message\t" + k);
            md.printf("| %s | %s | %s |%n", f[0], f[1].replace("|", "\\|"), top(m));
            tsv.printf("message xp\t%s: %s\t%s\t%d\t\t\t\t%d\t%d\t%s%n", f[0], f[1], top(m), mode(m), total(m), proof.recordings.size(), proof.cites());
        });
    }

    private static String top(Map<Integer, Integer> m) {
        return m.entrySet().stream().sorted((a, b) -> b.getValue() - a.getValue()).limit(5)
            .map(x -> String.format(Locale.ROOT, "%d: %d", x.getKey(), x.getValue())).collect(Collectors.joining(", "));
    }
}
