package fastrsc.tools.authentic;

import java.io.IOException;
import java.io.PrintStream;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.HashMap;
import java.util.List;
import java.util.Map;
import java.util.TreeMap;

/**
 * Tick timings in the replays, against the delays upstream's code sets.
 *
 * <ul>
 *   <li>Skilling: ticks from an attempt's message ("You swing your pick at the rock...") to its
 *       outcome ("You manage to obtain some coal", "You only succeed in scratching the rock").</li>
 *   <li>Combat: the rhythm of a fight with one NPC, as the ticks between a hit on the NPC (the
 *       player's round) and the next hit on the player (the NPC's round) and back, for fights the
 *       player opened (an NPC_ATTACK first) and fights the NPC opened.</li>
 * </ul>
 * A tick is 32 frames; the interval between two packets is rounded to whole ticks. Usage:
 * {@code Cadence <archive root> <out dir>}; writes {@code cadence.md}.
 */
public final class Cadence {

    /** An attempt, its outcomes, and the ticks upstream waits between them. */
    record Skill(String name, String start, List<String> outcomes, int upstreamTicks, String upstreamWhere) {}

    static final List<Skill> SKILLS = List.of(
        new Skill("woodcutting", "at the tree...", List.of("You get some", "You slip and fail to hit the tree"), 3,
            "plugins/.../skills/woodcutting/Woodcutting.java:85"),
        new Skill("mining", "You swing your pick at the rock...", List.of("You manage to obtain", "You only succeed in scratching the rock",
            "You just found a", "There is currently no ore available"), 3, "plugins/.../skills/mining/Mining.java:227"),
        new Skill("prospecting", "You examine the rock for ores...", List.of("This rock contains", "There is currently no ore available",
            "You fail to find anything interesting"), 3, "plugins/.../skills/mining/Mining.java:159"),
        new Skill("fishing", "You attempt to catch", List.of("You catch", "You fail to catch anything"), 4,
            "plugins/.../skills/fishing/Fishing.java:187"),
        new Skill("stall thieving", "You attempt to steal", List.of("You steal", "You fail", "Hey thats mine"), 3,
            "plugins/.../skills/thieving/Thieving.java:64"),
        new Skill("pickpocketing", "You attempt to pick the", List.of("You pick the", "You fail to pick the"), 1,
            "plugins/.../skills/thieving/Thieving.java:385"));

    private final Map<String, TreeMap<Integer, Integer>> skillTicks = new TreeMap<>();
    /** The same, by the attempt's whole text and the outcome, for the activities whose delay could depend on them. */
    private final Map<String, TreeMap<Integer, Integer>> attemptTicks = new TreeMap<>();
    private final Map<String, TreeMap<String, Integer>> rhythm = new TreeMap<>();
    private final Map<String, Integer> fights = new TreeMap<>();
    private int replays;

    private Cadence() {}

    public static void main(String[] args) throws IOException {
        Path root = Archive.root(args[0]);
        Path out = Path.of(args[1]);
        Cadence c = new Cadence();
        Archive.each(Archive.unique(Archive.entries(root)), 4, res -> {
            if (res.replay() != null) {
                c.replays++;
                c.add(res.replay());
            }
        });
        Files.createDirectories(out);
        try (PrintStream p = new PrintStream(Files.newOutputStream(out.resolve("cadence.md")), false, "UTF-8")) {
            c.report(p);
        }
    }

    private static int ticks(int fromFrame, int toFrame) {
        return Math.round((toFrame - fromFrame) / 32f);
    }

    /** A hit: on the NPC fought ({@code onNpc}) or on the player. */
    record Hit(int frame, boolean onNpc, int npc, int hpLeft) {}

    private void add(Replay r) {
        Map<String, Integer> open = new HashMap<>();
        Map<String, String> openText = new HashMap<>();
        int self = -1;
        List<Hit> hits = new ArrayList<>();
        for (Packet p : r.server) {
            if (p.connect()) {
                continue;
            }
            Payload d = p.read();
            try {
                switch (p.opcode()) {
                    case 25 -> self = d.u16();
                    case 131 -> {
                        d.u8();
                        int info = d.u8();
                        String m = d.quoted();
                        if ((info & 1) != 0) {
                            continue;
                        }
                        for (Skill s : SKILLS) {
                            Integer started = open.get(s.name());
                            if (started != null) {
                                for (String o : s.outcomes()) {
                                    if (m.startsWith(o)) {
                                        int t = ticks(started, p.frame());
                                        if (t <= 20) {
                                            skillTicks.computeIfAbsent(s.name(), k -> new TreeMap<>()).merge(t, 1, Integer::sum);
                                            attemptTicks.computeIfAbsent(s.name() + ": " + openText.get(s.name()) + " / " + o, k -> new TreeMap<>())
                                                .merge(t, 1, Integer::sum);
                                        }
                                        open.remove(s.name());
                                        break;
                                    }
                                }
                            }
                            if (s.name().equals("woodcutting") ? m.startsWith("You swing your") && m.endsWith(s.start()) : m.startsWith(s.start())) {
                                open.put(s.name(), p.frame());
                                openText.put(s.name(), m);
                            }
                        }
                    }
                    case 104 -> {
                        int n = d.u16();
                        for (int i = 0; i < n; i++) {
                            int index = d.u16();
                            int type = d.u8();
                            if (type == 1) {
                                d.u16();
                                d.rscString();
                            } else if (type == 2) {
                                d.u8();
                                int cur = d.u8();
                                d.u8();
                                hits.add(new Hit(p.frame(), true, index, cur));
                            } else {
                                throw new Layouts.Invalid("type " + type);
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
                                case 2 -> {
                                    d.u8();
                                    int cur = d.u8();
                                    d.u8();
                                    if (index == self) {
                                        hits.add(new Hit(p.frame(), false, -1, cur));
                                    }
                                }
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
                        }
                    }
                    default -> { }
                }
            } catch (Payload.Overrun | Layouts.Invalid e) {
                continue;
            }
        }
        List<int[]> attacks = new ArrayList<>();
        for (Packet p : r.client) {
            if (!p.connect() && !p.scrubbed() && p.opcode() == 190 && p.payload().length == 2) {
                attacks.add(new int[] {p.frame(), (p.payload()[0] & 0xFF) << 8 | p.payload()[1] & 0xFF});
            }
        }
        fights(hits, attacks);
    }

    /**
     * Splits the hits into fights: a run of hits on the player and on one NPC with no gap over 8 ticks,
     * ended by the NPC's death. A fight is the player's when an NPC_ATTACK on that NPC came in the 10
     * seconds before its first hit.
     */
    private void fights(List<Hit> hits, List<int[]> attacks) {
        int i = 0;
        while (i < hits.size()) {
            Hit first = hits.get(i);
            int npc = -1;
            for (int j = i; j < hits.size() && ticks(first.frame(), hits.get(j).frame()) <= 6; j++) {
                if (hits.get(j).onNpc()) {
                    npc = hits.get(j).npc();
                    break;
                }
            }
            if (npc < 0) {
                i++;
                continue;
            }
            List<Hit> fight = new ArrayList<>();
            int last = first.frame();
            int j = i;
            for (; j < hits.size(); j++) {
                Hit h = hits.get(j);
                if (ticks(last, h.frame()) > 8) {
                    break;
                }
                if (h.onNpc() && h.npc() != npc) {
                    continue;
                }
                fight.add(h);
                last = h.frame();
                if (h.onNpc() && h.hpLeft() == 0) {
                    j++;
                    break;
                }
            }
            i = Math.max(j, i + 1);
            if (fight.size() < 4) {
                continue;
            }
            boolean mine = false;
            for (int[] a : attacks) {
                if (a[1] == npc && a[0] <= fight.getFirst().frame() && fight.getFirst().frame() - a[0] <= 500) {
                    mine = true;
                }
            }
            String who = mine ? "player opened" : "npc opened";
            fights.merge(who, 1, Integer::sum);
            StringBuilder pattern = new StringBuilder();
            for (int k = 1; k < fight.size(); k++) {
                Hit a = fight.get(k - 1);
                Hit b = fight.get(k);
                if (a.onNpc() == b.onNpc()) {
                    continue;
                }
                String step = (a.onNpc() ? "npc hit -> player hit" : "player hit -> npc hit");
                rhythm.computeIfAbsent(who + ": " + step, x -> new TreeMap<>()).merge(Integer.toString(ticks(a.frame(), b.frame())), 1,
                    Integer::sum);
                if (pattern.length() < 24) {
                    pattern.append(ticks(a.frame(), b.frame()));
                }
            }
            rhythm.computeIfAbsent(who + ": first alternations", x -> new TreeMap<>()).merge(pattern.length() > 8 ? pattern.substring(0, 8) : pattern.toString(),
                1, Integer::sum);
        }
    }

    private void report(PrintStream p) {
        p.printf("# Tick cadences against upstream%n%n%d recordings.%n%n## Skilling: attempt message to outcome message%n%n", replays);
        p.printf("| Activity | Upstream waits | Measured ticks (count) |%n|---|---|---|%n");
        for (Skill s : SKILLS) {
            TreeMap<Integer, Integer> m = skillTicks.getOrDefault(s.name(), new TreeMap<>());
            p.printf("| %s | %d (%s) | %s |%n", s.name(), s.upstreamTicks(), s.upstreamWhere(), m);
        }
        p.printf("%n### By attempt and outcome (fishing, thieving)%n%n| Attempt / outcome | Measured ticks (count) |%n|---|---|%n");
        attemptTicks.forEach((k, m) -> {
            if ((k.startsWith("fishing") || k.contains("thieving")) && m.values().stream().mapToInt(Integer::intValue).sum() >= 5) {
                p.printf("| %s | %s |%n", k, m);
            }
        });
        p.printf("%n## Combat rhythm with one NPC%n%nFights: %s. Upstream: 3 ticks after the player's round and 1 after the NPC's "
            + "when the player attacked, 2 and 2 when the NPC did (event/rsc/impl/combat/CombatEvent.java:141-161).%n%n", fights);
        p.printf("| Step | Ticks (count) |%n|---|---|%n");
        rhythm.forEach((k, m) -> {
            String top = m.entrySet().stream().sorted((a, b) -> b.getValue() - a.getValue()).limit(12)
                .map(e -> e.getKey() + "=" + e.getValue()).reduce((a, b) -> a + ", " + b).orElse("");
            p.printf("| %s | %s |%n", k, top);
        });
    }
}
