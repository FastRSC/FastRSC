package fastrsc.tools.authentic;

import java.io.IOException;
import java.io.PrintStream;
import java.nio.file.Files;
import java.nio.file.Path;
import java.time.LocalDateTime;
import java.time.ZoneOffset;
import java.time.format.DateTimeFormatter;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.HashMap;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Locale;
import java.util.Map;
import java.util.TreeMap;
import java.util.regex.Matcher;
import java.util.regex.Pattern;

/**
 * The archive inventory: per replay its format, revision, dates, length, decode health and what the
 * player did (experience by skill, quests completed, areas, interactions), from the packets alone.
 *
 * <p>Usage: {@code Inventory <archive root> <out dir> [--names]}. Writes {@code inventory.csv} (one row per
 * replay) and {@code inventory.md} (the aggregates). A recording is named by its ID and a contributor by its
 * number: contributors are numbered by their recordings' hours in both archives together, most first, a top-level
 * folder of one name in both archives (ignoring case) being one contributor. The folder names are people's handles,
 * and the paths below them can hold account names and e-mail addresses: {@code --names} writes them instead, for
 * local use only, never for a doc.
 */
public final class Inventory {

    static final String[] SKILLS = {"attack", "defense", "strength", "hits", "ranged", "prayer", "magic", "cooking",
        "woodcutting", "fletching", "fishing", "firemaking", "crafting", "smithing", "mining", "herblaw", "agility", "thieving"};

    /** Quest ids as the 235 quest packet indexes them (constants/Quests.java:4-53). */
    static final String[] QUESTS = {"Black Knights' Fortress", "Cook's Assistant", "Demon Slayer", "Doric's Quest",
        "The Restless Ghost", "Goblin Diplomacy", "Ernest the Chicken", "Imp Catcher", "Pirate's Treasure", "Prince Ali Rescue",
        "Romeo & Juliet", "Sheep Shearer", "Shield of Arrav", "The Knight's Sword", "Vampire Slayer", "Witch's Potion",
        "Dragon Slayer", "Witch's House", "Lost City", "Hero's Quest", "Druidic Ritual", "Merlin's Crystal", "Scorpion Catcher",
        "Family Crest", "Tribal Totem", "Fishing Contest", "Monk's Friend", "Temple of Ikov", "Clock Tower", "The Holy Grail",
        "Fight Arena", "Tree Gnome Village", "The Hazeel Cult", "Sheep Herder", "Plague City", "Sea Slug", "Waterfall Quest",
        "Biohazard", "Jungle Potion", "The Grand Tree", "Shilo Village", "Underground Pass", "Observatory Quest", "Tourist Trap",
        "Watchtower", "Dwarf Cannon", "Murder Mystery", "Digsite", "Gertrude's Cat", "Legends' Quest"};

    /** Named areas of the ground plane (model/Point.java:276-346, 412-424). */
    private static final Object[][] AREAS = {
        {"Mage Arena", 217, 119, 239, 141}, {"Varrock", 78, 490, 175, 537}, {"Varrock", 92, 444, 150, 490},
        {"Edgeville", 198, 427, 229, 450}, {"Edgeville", 208, 451, 227, 472}, {"Barbarian Village", 209, 491, 247, 529},
        {"Draynor", 210, 608, 233, 659}, {"Lumbridge", 108, 620, 147, 670}, {"Al Kharid", 48, 659, 96, 703},
        {"Falador", 245, 531, 341, 583}, {"Port Sarim", 246, 621, 286, 670}, {"Taverley", 343, 454, 389, 512},
        {"Entrana", 395, 525, 441, 573}, {"Catherby", 415, 475, 456, 508}, {"Seers' Village", 486, 438, 534, 482},
        {"Gnome Stronghold", 673, 432, 751, 537}, {"Ardougne", 500, 537, 600, 708}, {"Yanille", 577, 741, 647, 767},
        {"Brimhaven", 435, 644, 477, 709}, {"Shilo Village", 384, 817, 430, 860}, {"Karamja", 323, 644, 679, 908},
        {"Dwarven Mine area", 240, 432, 309, 527}};

    private static final Pattern DATE = Pattern.compile("(\\d{2})-(\\d{2})-(\\d{4}) (\\d{2})\\.(\\d{2})\\.(\\d{2})");

    private Inventory() {}

    /** The area a tile is in: a named box, the wilderness, or a coarse grid cell. */
    static String area(int x, int y) {
        int plane = y / 944;
        int gy = y % 944;
        String suffix = plane == 3 ? " (underground)" : plane > 0 ? " (upstairs)" : "";
        if (plane == 0 && 427 - y > 0 && x + 2304 < 2640) {
            return "Wilderness";
        }
        for (Object[] a : AREAS) {
            if (x >= (int) a[1] && x <= (int) a[3] && gy >= (int) a[2] && gy <= (int) a[4]) {
                return a[0] + suffix;
            }
        }
        return "elsewhere " + (x / 48) + "," + (gy / 48) + suffix;
    }

    /** What one replay shows. */
    static final class Facts {
        long[] firstXp;
        final long[] xp = new long[18];
        final long[] gained = new long[18];
        final boolean[] questDone = new boolean[50];
        boolean[] questsAtStart;
        final List<String> questsCompleted = new ArrayList<>();
        final Map<String, Integer> areaTicks = new HashMap<>();
        final Map<String, Integer> counts = new LinkedHashMap<>();
        int unknownServer;
        int unknownClient;
        int ticks;

        void count(String k) {
            counts.merge(k, 1, Integer::sum);
        }

        String topAreas(int n) {
            return areaTicks.entrySet().stream().sorted((a, b) -> b.getValue() - a.getValue()).limit(n)
                .map(e -> e.getKey() + " " + (100 * e.getValue() / Math.max(1, ticks)) + "%")
                .reduce((a, b) -> a + "; " + b).orElse("");
        }
    }

    static Facts facts(Replay r) {
        Facts f = new Facts();
        for (Packet p : r.server) {
            if (p.connect()) {
                continue;
            }
            if (!Opcodes.knownServer(p.opcode())) {
                f.unknownServer++;
                continue;
            }
            Payload d = p.read();
            try {
                switch (p.opcode()) {
                    case 156 -> {
                        d.skip(36);
                        long[] xp = new long[18];
                        for (int i = 0; i < 18; i++) {
                            xp[i] = d.s32() & 0xFFFFFFFFL;
                        }
                        if (f.firstXp == null) {
                            f.firstXp = xp.clone();
                        }
                        for (int i = 0; i < 18; i++) {
                            observe(f, i, xp[i]);
                        }
                    }
                    case 159 -> {
                        int s = d.u8();
                        d.skip(2);
                        if (s < 18) {
                            observe(f, s, d.s32() & 0xFFFFFFFFL);
                        }
                    }
                    case 33 -> {
                        int s = d.u8();
                        if (s < 18) {
                            observe(f, s, d.s32() & 0xFFFFFFFFL);
                        }
                    }
                    case 5 -> {
                        boolean[] now = new boolean[50];
                        for (int i = 0; i < 50 && !d.done(); i++) {
                            now[i] = d.u8() == 1;
                        }
                        if (f.questsAtStart == null) {
                            f.questsAtStart = now.clone();
                        } else {
                            for (int i = 0; i < 50; i++) {
                                if (now[i] && !f.questDone[i] && !f.questsAtStart[i]) {
                                    f.questsCompleted.add(QUESTS[i]);
                                }
                            }
                        }
                        for (int i = 0; i < 50; i++) {
                            f.questDone[i] |= now[i];
                        }
                    }
                    case 191 -> {
                        d.startBits();
                        int x = d.bits(11);
                        int y = d.bits(13);
                        f.ticks++;
                        f.areaTicks.merge(area(x, y), 1, Integer::sum);
                    }
                    case 101 -> f.count("shops");
                    case 42 -> f.count("banks");
                    case 92 -> f.count("trades");
                    case 176 -> f.count("duels");
                    case 83 -> f.count("deaths");
                    case 117 -> f.count("sleeps");
                    case 245 -> f.count("menus");
                    default -> { }
                }
            } catch (Payload.Overrun e) {
                f.count("undecodable " + p.opcode());
            }
        }
        for (Packet p : r.client) {
            if (p.connect() || p.scrubbed()) {
                continue;
            }
            if (!Opcodes.knownClient(p.opcode())) {
                f.unknownClient++;
                continue;
            }
            switch (p.opcode()) {
                case 153 -> f.count("npc talks");
                case 190 -> f.count("npc attacks");
                case 171 -> f.count("player attacks");
                case 50, 229, 137, 4, 99, 158, 180, 249 -> f.count("casts");
                case 136, 79 -> f.count("scenery actions");
                case 247 -> f.count("item takes");
                default -> { }
            }
        }
        return f;
    }

    private static void observe(Facts f, int skill, long xp) {
        if (f.xp[skill] != 0 && xp > f.xp[skill]) {
            f.gained[skill] += xp - f.xp[skill];
        }
        f.xp[skill] = xp;
    }

    /** The recording's start: the rscplus directory name's timestamp, else the save time less the length. */
    static LocalDateTime start(Archive.Entry e, Replay r) {
        Matcher m = DATE.matcher(e.relative());
        LocalDateTime last = null;
        while (m.find()) {
            last = LocalDateTime.of(Integer.parseInt(m.group(3)), Integer.parseInt(m.group(1)), Integer.parseInt(m.group(2)),
                Integer.parseInt(m.group(4)), Integer.parseInt(m.group(5)), Integer.parseInt(m.group(6)));
        }
        if (last != null) {
            return last;
        }
        if (r.metadata != null && r.metadata.savedMillis() > 0) {
            long ms = r.metadata.savedMillis() - r.lastFrame() * 20L;
            return LocalDateTime.ofEpochSecond(ms / 1000, 0, ZoneOffset.UTC);
        }
        return null;
    }

    public static void main(String[] args) throws IOException {
        Path root = Archive.root(args[0]);
        Path out = Path.of(args[1]);
        boolean names = args.length > 2 && args[2].equals("--names");
        Files.createDirectories(out);
        List<Archive.Entry> entries = Archive.entries(root);
        java.util.Set<Archive.Entry> kept = new java.util.HashSet<>(Archive.unique(entries));
        Summary sum = new Summary();
        sum.copies = entries.size() - kept.size();
        entries.stream().filter(e -> !kept.contains(e))
            .forEach(e -> sum.copyGroups.merge(e.archive() + " / " + e.contributor(), 1, Integer::sum));
        List<Object[]> rows = new ArrayList<>();
        try (PrintStream csv = new PrintStream(Files.newOutputStream(out.resolve("inventory.csv")), false, "UTF-8")) {
            csv.println("archive,contributor," + (names ? "path" : "recording") + ",kept,format,revision,keys,sessions,start,seconds,server_packets,client_packets,"
                + "in_stop,out_stop,in_checksum,in_flags,unknown_opcodes,xp_gained," + String.join(",", SKILLS)
                + ",quests_completed,top_areas,shops,banks,trades,duels,deaths,sleeps,menus,npc_talks,npc_attacks,player_attacks,casts,scenery_actions,item_takes");
            Archive.each(entries, 4, res -> {
                Archive.Entry e = res.entry();
                if (res.replay() == null) {
                    sum.unreadable.add((names ? e.archive() + "/" + e.relative() : e.id()) + ": " + res.error());
                    return;
                }
                Replay r = res.replay();
                Facts f = facts(r);
                LocalDateTime start = start(e, r);
                double seconds = r.lastFrame() / 50.0;
                if (kept.contains(e)) {
                    sum.add(e, r, f, start, seconds);
                }
                long total = Arrays.stream(f.gained).sum();
                StringBuilder row = new StringBuilder();
                row.append(kept.contains(e)).append(',').append(r.format).append(',').append(r.revision).append(',').append(r.keys.size()).append(',')
                    .append(r.in.sessions()).append(',').append(start == null ? "" : start.toString()).append(',')
                    .append(String.format(Locale.ROOT, "%.1f", seconds)).append(',').append(r.server.size()).append(',')
                    .append(r.client.size()).append(',').append(csv(r.in.stop())).append(',').append(csv(r.out.stop())).append(',')
                    .append(r.in.checksum()).append(',').append(r.in.flags()).append(',').append(f.unknownServer + f.unknownClient)
                    .append(',').append(total);
                for (long g : f.gained) {
                    row.append(',').append(g);
                }
                row.append(',').append(csv(String.join("; ", f.questsCompleted))).append(',').append(csv(f.topAreas(3)));
                for (String k : List.of("shops", "banks", "trades", "duels", "deaths", "sleeps", "menus", "npc talks", "npc attacks",
                    "player attacks", "casts", "scenery actions", "item takes")) {
                    row.append(',').append(f.counts.getOrDefault(k, 0));
                }
                rows.add(new Object[] {e, row.toString()});
            });
            Map<String, String> label = sum.labels(names);
            for (Object[] r : rows) {
                Archive.Entry e = (Archive.Entry) r[0];
                csv.println(csv(e.archive()) + ',' + csv(label.get(e.contributor().toLowerCase(Locale.ROOT))) + ','
                    + csv(names ? e.relative() : e.id()) + ',' + r[1]);
            }
        }
        sum.names = names;
        try (PrintStream md = new PrintStream(Files.newOutputStream(out.resolve("inventory.md")), false, "UTF-8")) {
            sum.report(md);
        }
    }

    private static String csv(String s) {
        if (s == null) {
            return "";
        }
        return s.contains(",") || s.contains("\"") ? "\"" + s.replace("\"", "\"\"") + "\"" : s;
    }

    /** The aggregates. */
    private static final class Summary {
        final List<String> unreadable = new ArrayList<>();
        boolean names;
        final Map<String, Integer> copyGroups = new TreeMap<>();
        int copies;
        final Map<String, Integer> clientRepairs = new TreeMap<>();
        final Map<String, long[]> byGroup = new TreeMap<>();
        final Map<String, Integer> formats = new TreeMap<>();
        final Map<Integer, Integer> revisions = new TreeMap<>();
        final Map<String, Integer> months = new TreeMap<>();
        final Map<String, Integer> stops = new TreeMap<>();
        final Map<String, Integer> checksums = new TreeMap<>();
        final Map<String, Integer> flags = new TreeMap<>();
        final Map<String, Integer> lengthBuckets = new LinkedHashMap<>();
        final long[] xpBySkill = new long[18];
        final int[] replaysBySkill = new int[18];
        final Map<String, Integer> quests = new TreeMap<>();
        final Map<String, Long> areaTicks = new HashMap<>();
        final Map<String, Long> interactions = new LinkedHashMap<>();
        final List<Double> lengths = new ArrayList<>();
        LocalDateTime first;
        LocalDateTime last;
        long unknown;
        long serverPackets;
        long clientPackets;
        int sessions;

        Summary() {
            for (String b : List.of("< 1 min", "1-10 min", "10-60 min", "1-3 h", "> 3 h")) {
                lengthBuckets.put(b, 0);
            }
        }

        synchronized void add(Archive.Entry e, Replay r, Facts f, LocalDateTime start, double seconds) {
            long[] g = byGroup.computeIfAbsent(e.archive() + " / " + e.contributor(), k -> new long[2]);
            g[0]++;
            g[1] += (long) seconds;
            formats.merge(r.format < 0 ? "none (0 assumed)" : Integer.toString(r.format), 1, Integer::sum);
            revisions.merge(r.revision, 1, Integer::sum);
            if (start != null) {
                months.merge(start.format(DateTimeFormatter.ofPattern("yyyy-MM")), 1, Integer::sum);
                first = first == null || start.isBefore(first) ? start : first;
                last = last == null || start.isAfter(last) ? start : last;
            }
            clientRepairs.merge(r.out.scrubbed() + r.out.gaps() + r.out.resyncs() == 0 ? "none"
                : "zeroed opcodes " + (r.out.scrubbed() > 0) + ", zeroed runs " + (r.out.gaps() > 0) + ", resyncs " + (r.out.resyncs() > 0), 1, Integer::sum);
            stops.merge("in: " + (r.in.stop() == null ? "complete" : r.in.stop().replaceAll("\\d+", "N")), 1, Integer::sum);
            stops.merge("out: " + (r.out.stop() == null ? "complete" : r.out.stop().replaceAll("\\d+", "N")), 1, Integer::sum);
            checksums.merge(r.in.checksum() + "/" + r.out.checksum(), 1, Integer::sum);
            flags.merge(Integer.toString(r.in.flags()), 1, Integer::sum);
            lengths.add(seconds);
            String bucket = seconds < 60 ? "< 1 min" : seconds < 600 ? "1-10 min" : seconds < 3600 ? "10-60 min"
                : seconds < 10800 ? "1-3 h" : "> 3 h";
            lengthBuckets.merge(bucket, 1, Integer::sum);
            for (int i = 0; i < 18; i++) {
                xpBySkill[i] += f.gained[i];
                if (f.gained[i] > 0) {
                    replaysBySkill[i]++;
                }
            }
            for (String q : f.questsCompleted) {
                quests.merge(q, 1, Integer::sum);
            }
            f.areaTicks.forEach((k, v) -> areaTicks.merge(k, (long) v, Long::sum));
            f.counts.forEach((k, v) -> interactions.merge(k, (long) v, Long::sum));
            unknown += f.unknownServer + f.unknownClient;
            serverPackets += r.server.size();
            clientPackets += r.client.size();
            sessions += r.in.sessions();
        }

        void report(PrintStream p) {
            int n = lengths.size();
            double hours = lengths.stream().mapToDouble(Double::doubleValue).sum() / 3600;
            p.printf("# Archive inventory%n%n%d distinct recordings (%d further copies left out; %d unreadable), %.0f hours, %d logins, "
                + "%d server and %d client packets, %d packets with an unknown opcode.%n%n", n, copies, unreadable.size(), hours, sessions,
                serverPackets, clientPackets, unknown);
            p.printf("Recordings start between %s and %s.%n%n", first, last);
            p.printf("## By archive and contributor%n%n| Archive / contributor | Replays | Hours |%n|---|---|---|%n");
            Map<String, String> label = labels(names);
            byGroup.entrySet().stream().sorted(java.util.Comparator.comparing((Map.Entry<String, long[]> g) -> archiveOf(g.getKey()))
                    .thenComparingInt(g -> rank(label, g.getKey())))
                .forEach(g -> p.printf("| %s | %d | %.1f |%n", relabel(label, g.getKey()), g.getValue()[0], g.getValue()[1] / 3600.0));
            p.println();
            Map<String, Integer> copiesBy = new TreeMap<>();
            copyGroups.forEach((k, v) -> copiesBy.merge(relabel(label, k), v, Integer::sum));
            table(p, "Copies left out, by where they sit", copiesBy);
            table(p, "Recording format (version.bin)", formats);
            table(p, "Client revision", revisions);
            table(p, "Start month", months);
            table(p, "Length", lengthBuckets);
            double[] sorted = lengths.stream().mapToDouble(Double::doubleValue).sorted().toArray();
            if (sorted.length > 0) {
                p.printf("Median %.0f s, 90th percentile %.0f s, longest %.0f s.%n%n", sorted[sorted.length / 2],
                    sorted[(int) (sorted.length * 0.9)], sorted[sorted.length - 1]);
            }
            table(p, "Decoding", stops);
            table(p, "Checksums (in/out)", checksums);
            table(p, "Client-stream repairs (recorder-zeroed opcodes and runs, ISAAC resyncs)", clientRepairs);
            table(p, "rscminus sanitising flags (in.bin trailer; -1 none, 1 public chat, 2 private, 4 friends)", flags);
            p.printf("## Experience gained by skill%n%n| Skill | XP gained | Replays with gains |%n|---|---|---|%n");
            for (int i = 0; i < 18; i++) {
                p.printf("| %s | %d | %d |%n", SKILLS[i], xpBySkill[i], replaysBySkill[i]);
            }
            p.println();
            table(p, "Quests completed during a recording", quests);
            p.printf("## Time by area (ticks of SEND_PLAYER_COORDS, top 40)%n%n| Area | Hours |%n|---|---|%n");
            areaTicks.entrySet().stream().sorted((a, b) -> Long.compare(b.getValue(), a.getValue())).limit(40)
                .forEach(e -> p.printf("| %s | %.1f |%n", e.getKey(), e.getValue() * 0.64 / 3600));
            p.println();
            p.printf("## Interactions%n%n| What | Count |%n|---|---|%n");
            interactions.forEach((k, v) -> p.printf("| %s | %d |%n", k, v));
            p.println();
            if (!unreadable.isEmpty()) {
                p.printf("## Unreadable%n%n");
                unreadable.forEach(u -> p.printf("- %s%n", u));
            }
        }

        /**
         * Each contributor's label by its folder name in lower case: its number by hours in both archives together,
         * most first, or with {@code names} the folder's name.
         */
        Map<String, String> labels(boolean names) {
            Map<String, Long> seconds = new HashMap<>();
            byGroup.forEach((k, v) -> seconds.merge(contributorOf(k), v[1], Long::sum));
            copyGroups.keySet().forEach(k -> seconds.putIfAbsent(contributorOf(k), 0L));
            List<String> ranked = seconds.entrySet().stream()
                .sorted(Map.Entry.<String, Long>comparingByValue().reversed().thenComparing(Map.Entry.comparingByKey()))
                .map(Map.Entry::getKey).toList();
            Map<String, String> out = new HashMap<>();
            Map<String, String> folder = new HashMap<>();
            byGroup.keySet().forEach(k -> folder.putIfAbsent(contributorOf(k), k.substring(k.indexOf(" / ") + 3)));
            for (int i = 0; i < ranked.size(); i++) {
                String c = ranked.get(i);
                out.put(c, names ? folder.getOrDefault(c, c) : Integer.toString(i + 1));
            }
            return out;
        }

        private static String archiveOf(String group) {
            return group.substring(0, group.indexOf(" / "));
        }

        private static String contributorOf(String group) {
            return group.substring(group.indexOf(" / ") + 3).toLowerCase(Locale.ROOT);
        }

        private static String relabel(Map<String, String> label, String group) {
            return archiveOf(group) + " / " + label.get(contributorOf(group));
        }

        private static int rank(Map<String, String> label, String group) {
            String l = label.get(contributorOf(group));
            return l.chars().allMatch(Character::isDigit) ? Integer.parseInt(l) : 0;
        }

        private static <K> void table(PrintStream p, String title, Map<K, Integer> m) {
            p.printf("## %s%n%n| Value | Replays |%n|---|---|%n", title);
            m.forEach((k, v) -> p.printf("| %s | %d |%n", k, v));
            p.println();
        }
    }
}
