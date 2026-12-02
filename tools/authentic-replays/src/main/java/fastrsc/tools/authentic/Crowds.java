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

/**
 * How Jagex's server filled a 235 client's player view, as evidence for fastrsc's deviations there (docs/deviations.md):
 * <ul>
 *   <li>U45: the most players a view held, from SEND_PLAYER_COORDS (191), whose count is 8 bits;</li>
 *   <li>U101: the largest SEND_UPDATE_PLAYERS (234), against the client's 5,000-byte packet buffer, and how a login
 *       into a crowd had its appearances spread over ticks;</li>
 *   <li>U102: whether an appearance's second name is the first in full, also in a packet of 65 or more appearances,
 *       where upstream cuts it to one letter (GameStateUpdater.java:849-853);</li>
 *   <li>U103: for a player who came into view in the tick it spoke, whether its appearance came before its chat in
 *       the packet; upstream writes every chat before every appearance (GameStateUpdater.java:722, :831).</li>
 * </ul>
 * Names and chat are read only to compare their lengths and equality; nothing of either is written. Usage:
 * {@code Crowds <archive root> <out dir>}; writes {@code crowds.tsv} (one row per finding: count, recordings,
 * examples by ID) and {@code crowds.md} (the distributions).
 */
public final class Crowds {

    /** A login is watched for this many frames: 20 ticks. */
    private static final int WATCH = 32 * 20;
    /** A crowded login: at least this many other players in view within its first three ticks. */
    private static final int CROWD = 40;
    /** An arrival among a crowd: this many players added in one SEND_PLAYER_COORDS. */
    private static final int ARRIVAL = 120;

    private final Map<String, Proof> findings = new LinkedHashMap<>();
    private final Map<String, Map<String, Integer>> distributions = new LinkedHashMap<>();
    private final Map<String, Long> totals = new TreeMap<>();
    private final List<String> logins = new ArrayList<>();
    private final List<String> arrivals = new ArrayList<>();
    private int largest234;
    private String largest234At = "";
    private int largestView;
    private String largestViewAt = "";
    private int replays;

    private Crowds() {}

    public static void main(String[] args) throws IOException {
        Path root = Archive.root(args[0]);
        Path out = Path.of(args[1]);
        Crowds c = new Crowds();
        for (String key : List.of("U45 view of 255 players or more", "U45 view of 252 to 254 players", "U45 view of 251 players",
            "U45 view of 200 players or more", "U45 coords count unlike the view",
            "U101 player update of 4,500 bytes or more", "U101 player update of 5,000 bytes or more",
            "U101 crowded login (40 or more in view within 3 ticks)", "U101 arrival of 120 or more players at once",
            "U102 appearance whose second name is the first", "U102 appearance whose second name is one letter of the first",
            "U102 appearance whose second name is neither", "U102 packet of 65 or more appearances",
            "U102 second name in full in a packet of 65 or more appearances", "U102 second name of one letter in a packet of 65 or more appearances",
            "U103 new player's appearance before its chat", "U103 new player's chat before its appearance",
            "U103 new player's chat with no appearance in the packet", "U103 known player's appearance before its chat",
            "U103 known player's chat before its appearance")) {
            c.findings.put(key, new Proof());
        }
        Archive.each(Archive.unique(Archive.entries(root)), 4, res -> {
            if (res.replay() != null) {
                c.replays++;
                c.add(res.entry(), res.replay());
            }
        });
        Files.createDirectories(out);
        try (PrintStream tsv = new PrintStream(Files.newOutputStream(out.resolve("crowds.tsv")), false, "UTF-8");
             PrintStream md = new PrintStream(Files.newOutputStream(out.resolve("crowds.md")), false, "UTF-8")) {
            c.report(tsv, md);
        }
    }

    private void found(String key, Archive.Entry e, int index, Packet p) {
        findings.get(key).add(e, index, p);
    }

    private void dist(String key, String value) {
        distributions.computeIfAbsent(key, k -> new TreeMap<>()).merge(value, 1, Integer::sum);
    }

    private void total(String key) {
        totals.merge(key, 1L, Long::sum);
    }

    private static String bucket(int n, int width) {
        int lo = n / width * width;
        return String.format("%5d-%-5d", lo, lo + width - 1);
    }

    private void add(Archive.Entry e, Replay r) {
        List<Integer> view = new ArrayList<>();
        Set<Integer> added = new HashSet<>();
        int addedFrame = -100;
        int loginFrame = -1;
        int loginIndex = -1;
        Packet loginPacket = null;
        int crowdAt3 = 0;
        Set<Integer> seen = new HashSet<>();
        Set<Integer> appeared = new HashSet<>();
        List<String> perTick = new ArrayList<>();
        StringBuilder arrival = null;
        int arrivalUpdates = 0;
        for (int i = 0; i < r.server.size(); i++) {
            Packet p = r.server.get(i);
            if (p.connect()) {
                if (arrival != null) {
                    arrivals.add(arrival.toString());
                    arrival = null;
                }
                if (loginPacket != null) {
                    login(e, loginIndex, loginPacket, crowdAt3, seen, appeared, perTick);
                }
                view.clear();
                added.clear();
                loginFrame = p.frame();
                loginIndex = i;
                loginPacket = p;
                crowdAt3 = 0;
                seen.clear();
                appeared.clear();
                perTick.clear();
                continue;
            }
            boolean watching = loginPacket != null && p.frame() - loginFrame <= WATCH;
            Payload d = p.read();
            try {
                switch (p.opcode()) {
                    case 191 -> {
                        d.startBits();
                        d.bits(11);
                        d.bits(13);
                        d.bits(4);
                        int known = d.bits(8);
                        if (known != (view.size() & 0xFF)) {
                            found("U45 coords count unlike the view", e, i, p);
                        }
                        List<Integer> kept = new ArrayList<>();
                        for (int k = 0; k < known; k++) {
                            int index = k < view.size() ? view.get(k) : -1;
                            if (d.bits(1) == 1) {
                                if (d.bits(1) == 0) {
                                    d.bits(3);
                                } else {
                                    int t = d.bits(2);
                                    if (t == 3) {
                                        continue;
                                    }
                                    d.bits(2);
                                }
                            }
                            kept.add(index);
                        }
                        added.clear();
                        while (d.bitsLeft() >= 25) {
                            int index = d.bits(11);
                            d.bits(5);
                            d.bits(5);
                            d.bits(4);
                            kept.add(index);
                            added.add(index);
                        }
                        addedFrame = p.frame();
                        view = kept;
                        if (added.size() >= ARRIVAL) {
                            if (arrival != null) {
                                arrivals.add(arrival.toString());
                            }
                            found("U101 arrival of 120 or more players at once", e, i, p);
                            arrival = new StringBuilder(Proof.cite(e.id(), p.session(), i, p.frame()) + ": " + added.size()
                                + " added; the next updates' appearances:");
                            arrivalUpdates = 0;
                        }
                        dist("U45 players in view (per coords packet)", bucket(view.size(), 25));
                        if (view.size() >= 240) {
                            dist("U45 views of 240 players or more, by size (per coords packet)", Integer.toString(view.size()));
                        }
                        if (view.size() > largestView) {
                            largestView = view.size();
                            largestViewAt = Proof.cite(e.id(), p.session(), i, p.frame());
                        }
                        if (view.size() >= 255) {
                            found("U45 view of 255 players or more", e, i, p);
                        } else if (view.size() >= 252) {
                            found("U45 view of 252 to 254 players", e, i, p);
                        } else if (view.size() == 251) {
                            found("U45 view of 251 players", e, i, p);
                            dist("U45 coords packets at 251 players, by recording", e.id());
                        }
                        if (view.size() >= 200) {
                            found("U45 view of 200 players or more", e, i, p);
                        }
                        if (watching) {
                            if (p.frame() - loginFrame <= 32 * 3) {
                                crowdAt3 = Math.max(crowdAt3, view.size());
                            }
                            seen.addAll(added);
                        }
                    }
                    case 234 -> {
                        int appearances = players(e, i, p, d, added, p.frame() - addedFrame <= 2, watching ? appeared : null,
                            watching ? perTick : null);
                        if (arrival != null) {
                            arrival.append(' ').append(appearances);
                            if (++arrivalUpdates == 8) {
                                arrivals.add(arrival.toString());
                                arrival = null;
                            }
                        }
                    }
                    default -> { }
                }
            } catch (Payload.Overrun | Layouts.Invalid ex) {
                total("probe failures on opcode " + p.opcode());
            }
        }
        if (loginPacket != null) {
            login(e, loginIndex, loginPacket, crowdAt3, seen, appeared, perTick);
        }
        if (arrival != null) {
            arrivals.add(arrival.toString());
        }
    }

    private void login(Archive.Entry e, int index, Packet p, int crowdAt3, Set<Integer> seen, Set<Integer> appeared, List<String> perTick) {
        total("logins");
        if (crowdAt3 < CROWD) {
            return;
        }
        found("U101 crowded login (40 or more in view within 3 ticks)", e, index, p);
        Set<Integer> missing = new HashSet<>(seen);
        missing.removeAll(appeared);
        if (logins.size() < 200) {
            logins.add(Proof.cite(e.id(), p.session(), index, p.frame()) + ": " + crowdAt3 + " in view by tick 3, " + seen.size()
                + " seen in 20 ticks, " + (seen.size() - missing.size()) + " of them given an appearance; appearances per packet: "
                + String.join(" ", perTick));
        }
    }

    /** Reads one player update into the findings; returns its appearances. */
    private int players(Archive.Entry e, int i, Packet p, Payload d, Set<Integer> added, boolean sameTick, Set<Integer> appeared,
                        List<String> perTick) {
        int length = p.payload().length;
        total("player update packets");
        dist("U101 player update size (bytes)", bucket(length, 500));
        if (length > largest234) {
            largest234 = length;
            largest234At = Proof.cite(e.id(), p.session(), i, p.frame());
        }
        if (length >= 4500) {
            found("U101 player update of 4,500 bytes or more", e, i, p);
        }
        if (length >= 5000) {
            found("U101 player update of 5,000 bytes or more", e, i, p);
        }
        int n = d.u16();
        Map<Integer, Integer> chatAt = new HashMap<>();
        Map<Integer, Integer> appearanceAt = new HashMap<>();
        int full = 0;
        int letter = 0;
        int other = 0;
        for (int k = 0; k < n; k++) {
            int index = d.u16();
            int type = d.u8();
            switch (type) {
                case 0 -> d.skip(2);
                case 1 -> {
                    d.u8();
                    d.rscString();
                    chatAt.putIfAbsent(index, k);
                }
                case 2 -> d.skip(3);
                case 3, 4 -> d.skip(4);
                case 5 -> {
                    d.u16();
                    String first = d.quoted();
                    String second = d.quoted();
                    d.skip(d.u8());
                    d.skip(6);
                    appearanceAt.putIfAbsent(index, k);
                    if (second.equals(first)) {
                        full++;
                    } else if (second.length() == 1 && first.startsWith(second)) {
                        letter++;
                    } else {
                        other++;
                    }
                }
                case 6 -> d.rscString();
                default -> throw new Layouts.Invalid("type " + type);
            }
        }
        int appearances = full + letter + other;
        dist("U102 appearances per player update", bucket(appearances, 10));
        if (full > 0) {
            found("U102 appearance whose second name is the first", e, i, p);
        }
        if (letter > 0) {
            found("U102 appearance whose second name is one letter of the first", e, i, p);
        }
        if (other > 0) {
            found("U102 appearance whose second name is neither", e, i, p);
        }
        if (appearances >= 65) {
            found("U102 packet of 65 or more appearances", e, i, p);
            if (full > 0) {
                found("U102 second name in full in a packet of 65 or more appearances", e, i, p);
            }
            if (letter > 0) {
                found("U102 second name of one letter in a packet of 65 or more appearances", e, i, p);
            }
        }
        for (Map.Entry<Integer, Integer> chat : chatAt.entrySet()) {
            Integer appearance = appearanceAt.get(chat.getKey());
            boolean fresh = sameTick && added.contains(chat.getKey());
            if (appearance == null) {
                if (fresh) {
                    found("U103 new player's chat with no appearance in the packet", e, i, p);
                }
                continue;
            }
            boolean before = appearance < chat.getValue();
            found("U103 " + (fresh ? "new" : "known") + " player's " + (before ? "appearance before its chat" : "chat before its appearance"), e, i, p);
        }
        if (appeared != null) {
            appeared.addAll(appearanceAt.keySet());
            if (appearances > 0 && perTick.size() < 30) {
                perTick.add(Integer.toString(appearances));
            }
        }
        return appearances;
    }

    private void report(PrintStream tsv, PrintStream md) {
        tsv.println("finding\tcount\trecordings\texamples");
        findings.forEach((k, v) -> tsv.printf("%s\t%d\t%d\t%s%n", k, v.count, v.recordings.size(), v.cites()));
        md.printf("# Crowds: Jagex's player view%n%n%d recordings.%n%n", replays);
        md.printf("- Largest player update: %,d bytes, %s%n", largest234, largest234At);
        md.printf("- Most players in one view: %d, %s%n%n", largestView, largestViewAt);
        md.println("## Findings\n\n| Finding | Count | Recordings | Examples |\n|---|---|---|---|");
        findings.forEach((k, v) -> md.printf("| %s | %,d | %,d | %s |%n", k, v.count, v.recordings.size(), v.cites()));
        md.println("\n## Totals\n");
        totals.forEach((k, v) -> md.printf("- %s: %,d%n", k, v));
        for (Map.Entry<String, Map<String, Integer>> dd : distributions.entrySet()) {
            md.printf("%n## %s%n%n| Value | Count |%n|---|---|%n", dd.getKey());
            dd.getValue().forEach((v, n) -> md.printf("| %s | %,d |%n", v.strip(), n));
        }
        md.println("\n## Crowded logins\n");
        logins.forEach(l -> md.println("- " + l));
        md.println("\n## Arrivals of 120 or more players at once, with the next eight updates in the session\n");
        arrivals.stream().sorted().forEach(l -> md.println("- " + l));
    }
}
