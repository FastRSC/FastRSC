package fastrsc.tools.authentic;

import java.io.IOException;
import java.io.PrintStream;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.HashMap;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.TreeMap;

/**
 * The order of the entries in Jagex's SEND_UPDATE_PLAYERS (234), against upstream's: every bubble (type 0), then the
 * chat queue in its own order (1 public chat and 6 quest chat), damage (2), projectiles (3, 4), appearances (5)
 * (GameStateUpdater.java:714-842). For each pair of types in one packet: all of one before all of the other, or
 * interleaved; the same for one player's own entries and for two players' entries; whether one player's entries
 * sit together; and in what order the players come (by server index, by place in the viewer's list). Names and chat
 * are read only to skip them. Usage: {@code UpdateOrder <archive root> <out dir>}; writes {@code update-order.md}.
 */
public final class UpdateOrder {

    private static final String[] TYPE = {"bubble", "chat", "hit", "projectile", "projectile", "appearance", "quest chat"};
    /** Upstream's group for each type: 3 and 4 are one group, 1 and 6 one queue. */
    private static final int[] GROUP = {0, 1, 2, 3, 3, 4, 1};
    private static final String[] GROUPS = {"bubble", "chat or quest chat", "hit", "projectile", "appearance"};

    private final Map<String, Proof> findings = new LinkedHashMap<>();
    private final Map<String, Map<String, Integer>> distributions = new LinkedHashMap<>();
    private int replays;
    private long packets;

    private UpdateOrder() {}

    public static void main(String[] args) throws IOException {
        Path root = Archive.root(args[0]);
        Path out = Path.of(args[1]);
        UpdateOrder u = new UpdateOrder();
        Archive.each(Archive.unique(Archive.entries(root)), 4, res -> {
            if (res.replay() != null) {
                u.replays++;
                u.add(res.entry(), res.replay());
            }
        });
        Files.createDirectories(out);
        try (PrintStream md = new PrintStream(Files.newOutputStream(out.resolve("update-order.md")), false, "UTF-8")) {
            u.report(md);
        }
    }

    private void found(String key, Archive.Entry e, int index, Packet p) {
        findings.computeIfAbsent(key, k -> new Proof()).add(e, index, p);
    }

    private void dist(String key, String value) {
        distributions.computeIfAbsent(key, k -> new TreeMap<>()).merge(value, 1, Integer::sum);
    }

    private record Entry(int player, int type) {}

    private void add(Archive.Entry e, Replay r) {
        List<Integer> view = new ArrayList<>();
        int self = -1;
        for (int i = 0; i < r.server.size(); i++) {
            Packet p = r.server.get(i);
            if (p.connect()) {
                view.clear();
                continue;
            }
            Payload d = p.read();
            try {
                switch (p.opcode()) {
                    case 25 -> self = d.u16();
                    case 191 -> {
                        d.startBits();
                        d.bits(11);
                        d.bits(13);
                        d.bits(4);
                        int known = d.bits(8);
                        List<Integer> kept = new ArrayList<>();
                        for (int k = 0; k < known; k++) {
                            int index = k < view.size() ? view.get(k) : -1;
                            if (d.bits(1) == 1) {
                                if (d.bits(1) == 0) {
                                    d.bits(3);
                                } else if (d.bits(2) == 3) {
                                    continue;
                                } else {
                                    d.bits(2);
                                }
                            }
                            kept.add(index);
                        }
                        while (d.bitsLeft() >= 25) {
                            kept.add(d.bits(11));
                            d.bits(14);
                        }
                        view = kept;
                    }
                    case 234 -> packet(e, i, p, d, view, self);
                    default -> { }
                }
            } catch (Payload.Overrun | Layouts.Invalid ex) {
                dist("probe failures", Integer.toString(p.opcode()));
            }
        }
    }

    private void packet(Archive.Entry e, int i, Packet p, Payload d, List<Integer> view, int self) {
        int n = d.u16();
        List<Entry> entries = new ArrayList<>(n);
        for (int k = 0; k < n; k++) {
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
                    d.quoted();
                    d.quoted();
                    d.skip(d.u8());
                    d.skip(6);
                }
                case 6 -> d.rscString();
                default -> throw new Layouts.Invalid("type " + type);
            }
            entries.add(new Entry(index, type));
        }
        packets++;
        if (entries.size() < 2) {
            return;
        }
        // Upstream's order: the groups never go backwards.
        boolean upstreamOrder = true;
        for (int k = 1; k < entries.size(); k++) {
            if (GROUP[entries.get(k).type] < GROUP[entries.get(k - 1).type]) {
                upstreamOrder = false;
                break;
            }
        }
        found(upstreamOrder ? "packets of 2+ entries in upstream's group order" : "packets of 2+ entries not in upstream's group order", e, i, p);
        // The type sequence with runs collapsed.
        StringBuilder seq = new StringBuilder();
        int last = -1;
        for (Entry x : entries) {
            if (x.type != last) {
                seq.append(seq.isEmpty() ? "" : " ").append(x.type);
                last = x.type;
            }
        }
        dist("type sequences, runs collapsed (types: 0 bubble, 1 chat, 2 hit, 3/4 projectile, 5 appearance, 6 quest chat)", seq.toString());
        // Pairs of types, over all entries, one player's own, and two players'.
        for (int a = 0; a < 7; a++) {
            for (int b = a + 1; b < 7; b++) {
                pair(e, i, p, entries, a, b, "any players", (x, y) -> true);
                pair(e, i, p, entries, a, b, "one player", (x, y) -> x.player == y.player);
                pair(e, i, p, entries, a, b, "two players", (x, y) -> x.player != y.player);
            }
        }
        // The appearances as one block at the packet's start, and each player's other entries together.
        int firstOther = -1;
        int lastAppearance = -1;
        for (int k = 0; k < entries.size(); k++) {
            if (entries.get(k).type == 5) {
                lastAppearance = k;
            } else if (firstOther < 0) {
                firstOther = k;
            }
        }
        if (lastAppearance >= 0 && firstOther >= 0) {
            found("appearances and other entries: every appearance before every other entry " + (lastAppearance < firstOther ? "yes" : "no"),
                e, i, p);
        }
        Map<Integer, List<Integer>> others = new LinkedHashMap<>();
        int o = 0;
        for (Entry x : entries) {
            if (x.type != 5) {
                others.computeIfAbsent(x.player, z -> new ArrayList<>()).add(o++);
            }
        }
        if (others.size() >= 2) {
            boolean together = true;
            for (List<Integer> ks : others.values()) {
                if (ks.getLast() - ks.getFirst() != ks.size() - 1) {
                    together = false;
                }
            }
            found("2+ players, appearances aside: each player's other entries together " + (together ? "yes" : "no"), e, i, p);
        }
        // One player's entries together, and the players' order.
        Map<Integer, List<Integer>> at = new LinkedHashMap<>();
        for (int k = 0; k < entries.size(); k++) {
            at.computeIfAbsent(entries.get(k).player, x -> new ArrayList<>()).add(k);
        }
        if (at.size() >= 2) {
            boolean together = true;
            for (List<Integer> ks : at.values()) {
                if (ks.getLast() - ks.getFirst() != ks.size() - 1) {
                    together = false;
                }
            }
            found(together ? "2+ players: each player's entries together" : "2+ players: some player's entries apart", e, i, p);
            List<Integer> players = new ArrayList<>(at.keySet());
            boolean ascending = true;
            boolean viewOrder = true;
            Map<Integer, Integer> place = new HashMap<>();
            for (int k = 0; k < view.size(); k++) {
                place.put(view.get(k), k);
            }
            for (int k = 1; k < players.size(); k++) {
                if (players.get(k) < players.get(k - 1)) {
                    ascending = false;
                }
                int pa = players.get(k - 1) == self ? -1 : place.getOrDefault(players.get(k - 1), Integer.MAX_VALUE);
                int pb = players.get(k) == self ? -1 : place.getOrDefault(players.get(k), Integer.MAX_VALUE);
                if (pb < pa) {
                    viewOrder = false;
                }
            }
            found("2+ players: players in ascending server index " + (ascending ? "yes" : "no"), e, i, p);
            found("2+ players: players in the viewer's list order (self first) " + (viewOrder ? "yes" : "no"), e, i, p);
            if (together) {
                found("2+ players, each together: in the viewer's list order " + (viewOrder ? "yes" : "no"), e, i, p);
            }
        }
    }

    private interface Match {
        boolean test(Entry x, Entry y);
    }

    /** Whether every a comes before every b, every b before every a, or they interleave, over the pairs {@code m} keeps. */
    private void pair(Archive.Entry e, int i, Packet p, List<Entry> entries, int a, int b, String who, Match m) {
        boolean ab = false;
        boolean ba = false;
        for (int x = 0; x < entries.size(); x++) {
            for (int y = x + 1; y < entries.size(); y++) {
                Entry ex = entries.get(x);
                Entry ey = entries.get(y);
                if (!m.test(ex, ey)) {
                    continue;
                }
                if (ex.type == a && ey.type == b) {
                    ab = true;
                } else if (ex.type == b && ey.type == a) {
                    ba = true;
                }
            }
        }
        if (!ab && !ba) {
            return;
        }
        String how = ab && ba ? "interleaved" : ab ? TYPE[a] + " first" : TYPE[b] + " first";
        found(who + ": " + a + " " + TYPE[a] + " / " + b + " " + TYPE[b] + ": " + how, e, i, p);
    }

    private void report(PrintStream md) {
        md.printf("# The order of Jagex's player-update entries%n%n%d recordings, %,d player updates.%n%n", replays, packets);
        md.println("Upstream: " + String.join(", then ", GROUPS) + " (GameStateUpdater.java:714-842).\n");
        md.println("| Finding | Packets | Recordings | Examples |\n|---|---|---|---|");
        new TreeMap<>(findings).forEach((k, v) -> md.printf("| %s | %,d | %,d | %s |%n", k, v.count, v.recordings.size(), v.cites()));
        for (Map.Entry<String, Map<String, Integer>> dd : distributions.entrySet()) {
            md.printf("%n## %s%n%n| Value | Count |%n|---|---|%n", dd.getKey());
            dd.getValue().entrySet().stream().sorted((x, y) -> y.getValue() - x.getValue()).limit(60)
                .forEach(v -> md.printf("| %s | %,d |%n", v.getKey(), v.getValue()));
        }
    }
}
