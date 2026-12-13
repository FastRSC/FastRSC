package fastrsc.tools.walklockstep;

import fastrsc.sandbox.Sandbox;
import fastrsc.tools.walklockstep.Stretches.Escape;
import fastrsc.tools.walklockstep.Stretches.Stretch;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.HashMap;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.TreeMap;

/**
 * A walker's walks replayed on the world in lockstep: each stretch's character put down on its start, each tick's walk
 * packet sent before the tick as the walker sent it, and the tile the world shows it on after each tick compared with
 * the walker's; then each step off a fully blocked landing, and whether the world takes it.
 *
 * <pre>walk-lockstep &lt;data root&gt; &lt;conf&gt; &lt;realm&gt;.stretches.tsv &lt;out dir&gt; [--sample &lt;n&gt;] [--set &lt;key&gt;=&lt;value&gt;]...</pre>
 *
 * <p>{@code --sample n}: every stretch of a case named {@code wild98_to_*}, and the others evenly spread to {@code n} in
 * all; all of them by default. {@code --set}: a setting over the conf's. Writes {@code stretches.tsv},
 * {@code escapes.tsv} and {@code summary.txt} into the out dir, the world's log under its {@code logs}.
 */
public final class WalkLockstep {

    /** The cases always run whole: the routes named for this check. */
    static final String NAMED = "wild98_to_";
    /** The most ticks a stretch runs past its last, until the character has stood still {@link #STILL} ticks. */
    private static final int EXTRA = 20;
    private static final int STILL = 3;
    /** The offsets tried, in ticks, between the walker's tick and the world's. */
    private static final int MAX_OFFSET = 3;
    /** The ticks an escape runs after its walk. */
    private static final int ESCAPE_TICKS = 4;

    private WalkLockstep() {}

    /** A stretch played: the character's tile after each tick, 0 its start; its sprite. */
    record Played(Stretch stretch, int[] pos, int[] sprite, boolean cleanLogout) {

        int at(int t) {
            return pos[Math.min(t, pos.length - 1)];
        }

        boolean fighting(int t) {
            return sprite[Math.min(t, sprite.length - 1)] >= Bot.COMBAT_SPRITE;
        }
    }

    /** An escape tried: the tiles after each tick of its walk. */
    record Tried(Escape escape, int[] pos) {

        boolean reached() {
            for (int p : pos) {
                if (p == escape.target()) {
                    return true;
                }
            }
            return false;
        }

        /** The tiles the character stood on, in order, from the landing on. */
        List<Integer> route() {
            List<Integer> r = new ArrayList<>();
            r.add(escape.landing());
            for (int p : pos) {
                if (p != r.getLast()) {
                    r.add(p);
                }
            }
            return r;
        }

        String how() {
            List<Integer> r = route();
            if (r.size() == 1) {
                return "refused";
            }
            if (!reached()) {
                return "elsewhere " + Stretches.show(r.getLast());
            }
            if (r.size() == 2) {
                return "direct";
            }
            StringBuilder s = new StringBuilder("via");
            for (int i = 1; i < r.size() - 1; i++) {
                s.append(' ').append(Stretches.show(r.get(i)));
            }
            return s.toString();
        }
    }

    public static void main(String[] args) throws Exception {
        if (args.length < 4) {
            throw new IllegalArgumentException(
                    "usage: walk-lockstep <data root> <conf> <realm>.stretches.tsv <out dir> [--sample <n>] [--set <key>=<value>]...");
        }
        Path dataRoot = Path.of(args[0]);
        String conf = args[1];
        Path input = Path.of(args[2]);
        Path out = Path.of(args[3]);
        int sample = 0;
        Map<String, String> overrides = new LinkedHashMap<>();
        // Lockstep, as the lab boots its worlds: ticks when told, its clock counting them from a fixed origin.
        overrides.put("lockstep", "true");
        overrides.put("boot_seed", "1");
        overrides.put("clock_origin", "1735689600000");
        // Every character logs in from the one address, and one that cannot log out at once is left behind.
        overrides.put("max_players_per_ip", "100000");
        overrides.put("max_connections_per_ip", "100000");
        for (int i = 4; i < args.length; i++) {
            switch (args[i]) {
                case "--sample" -> sample = Integer.parseInt(args[++i]);
                case "--set" -> {
                    String kv = args[++i];
                    int eq = kv.indexOf('=');
                    overrides.put(kv.substring(0, eq), kv.substring(eq + 1));
                }
                default -> throw new IllegalArgumentException("unknown argument " + args[i]);
            }
        }
        Stretches in = Stretches.parse(Files.readString(input, StandardCharsets.UTF_8));
        List<Stretch> chosen = sample(in.stretches(), sample);
        Files.createDirectories(out);
        Map<Integer, Integer> levels = new HashMap<>();
        for (int skill = 0; skill < 18; skill++) {
            levels.put(skill, 99);
        }
        List<Played> played = new ArrayList<>();
        List<Tried> tried = new ArrayList<>();
        long began = System.nanoTime();
        int forced = 0;
        try (Sandbox world = Sandbox.boot(dataRoot, conf, overrides, Files.createDirectories(out.resolve("logs")))) {
            byte[] limits = world.loginLimits();
            int names = 0;
            for (Stretch st : chosen) {
                Played p = play(world, "wl" + Integer.toString(names++, 36), st, levels, limits);
                forced += p.cleanLogout() ? 0 : 1;
                played.add(p);
                if (played.size() % 100 == 0) {
                    System.err.printf("%d/%d stretches, %.0f s%n", played.size(), chosen.size(), (System.nanoTime() - began) / 1e9);
                }
            }
            for (Escape e : in.escapes()) {
                tried.add(escape(world, "wl" + Integer.toString(names++, 36), e, levels, limits));
            }
        }
        double seconds = (System.nanoTime() - began) / 1e9;
        Report r = new Report(played, tried, in.stretches().size());
        Files.writeString(out.resolve("stretches.tsv"), r.stretchRows(), StandardCharsets.UTF_8);
        Files.writeString(out.resolve("escapes.tsv"), r.escapeRows(), StandardCharsets.UTF_8);
        String summary = r.summary(conf, overrides) + String.format("logouts forced: %d; %.0f s%n", forced, seconds);
        Files.writeString(out.resolve("summary.txt"), summary, StandardCharsets.UTF_8);
        System.out.print(summary);
    }

    /** Every stretch of the named cases, and the rest spread evenly to {@code n} in all; all when {@code n} is 0. */
    static List<Stretch> sample(List<Stretch> all, int n) {
        if (n <= 0 || n >= all.size()) {
            return all;
        }
        List<Stretch> named = all.stream().filter(s -> s.name().startsWith(NAMED)).toList();
        List<Stretch> rest = all.stream().filter(s -> !s.name().startsWith(NAMED)).toList();
        int want = Math.max(0, n - named.size());
        List<Stretch> out = new ArrayList<>();
        for (Stretch s : all) {
            boolean take = s.name().startsWith(NAMED);
            if (!take && want > 0) {
                int i = rest.indexOf(s);
                take = (long) i * want / rest.size() != (long) (i + 1) * want / rest.size();
            }
            if (take) {
                out.add(s);
            }
        }
        return out;
    }

    private static Played play(Sandbox world, String name, Stretch st, Map<Integer, Integer> levels, byte[] limits)
            throws InterruptedException {
        Bot b = Bot.login(world, name, st.start(), levels, limits);
        int n = st.ticks().size();
        int[] pos = new int[n + EXTRA + 1];
        int[] sprite = new int[pos.length];
        pos[0] = b.tile();
        sprite[0] = b.sprite;
        int t = 0;
        for (Stretches.Tick k : st.ticks()) {
            if (k.walk().length > 0) {
                b.walk(k.walk());
            }
            b.tick();
            t++;
            pos[t] = b.tile();
            sprite[t] = b.sprite;
        }
        int still = 0;
        while (t < n + EXTRA && still < STILL) {
            b.tick();
            t++;
            pos[t] = b.tile();
            sprite[t] = b.sprite;
            still = pos[t] == pos[t - 1] ? still + 1 : 0;
        }
        boolean clean = b.logout(10);
        return new Played(st, java.util.Arrays.copyOf(pos, t + 1), java.util.Arrays.copyOf(sprite, t + 1), clean);
    }

    private static Tried escape(Sandbox world, String name, Escape e, Map<Integer, Integer> levels, byte[] limits)
            throws InterruptedException {
        Bot b = Bot.login(world, name, e.landing(), levels, limits);
        if (b.tile() != e.landing()) {
            throw new IllegalStateException(name + " put down on " + Stretches.show(b.tile()) + ", not " + Stretches.show(e.landing()));
        }
        b.walk(new int[] {e.target()});
        int[] pos = new int[ESCAPE_TICKS];
        for (int i = 0; i < ESCAPE_TICKS; i++) {
            b.tick();
            pos[i] = b.tile();
        }
        b.logout(10);
        return new Tried(e, pos);
    }

    /** What the plays show, against the walker's ticks. */
    static final class Report {
        private final List<Played> played;
        private final List<Tried> tried;
        private final int total;
        /** The offset each play matched the walker at exactly, -1 for none. */
        private final int[] exact;
        /** The offset taken for every play: the commonest exact one. */
        final int offset;

        Report(List<Played> played, List<Tried> tried, int total) {
            this.played = played;
            this.tried = tried;
            this.total = total;
            this.exact = new int[played.size()];
            int[] count = new int[MAX_OFFSET + 1];
            for (int i = 0; i < played.size(); i++) {
                exact[i] = exactOffset(played.get(i));
                if (exact[i] >= 0) {
                    count[exact[i]]++;
                }
            }
            int best = 0;
            for (int k = 1; k <= MAX_OFFSET; k++) {
                if (count[k] > count[best]) {
                    best = k;
                }
            }
            offset = best;
        }

        static int exactOffset(Played p) {
            int n = p.stretch().ticks().size();
            for (int k = 0; k <= MAX_OFFSET; k++) {
                boolean all = true;
                for (int t = 1; t <= n && all; t++) {
                    all = p.at(t + k) == p.stretch().expected(t);
                }
                if (all) {
                    return k;
                }
            }
            return -1;
        }

        /** The first of the walker's ticks the play disagrees with at the offset, 0 for none. */
        int mismatch(Played p) {
            for (int t = 1; t <= p.stretch().ticks().size(); t++) {
                if (p.at(t + offset) != p.stretch().expected(t)) {
                    return t;
                }
            }
            return 0;
        }

        /** The tick, the world's, from which the character stands on the stretch's end for good; -1 when it never does. */
        static int arrival(Played p) {
            int end = p.stretch().end();
            if (p.pos()[p.pos().length - 1] != end) {
                return -1;
            }
            int t = p.pos().length - 1;
            while (t > 0 && p.pos()[t - 1] == end) {
                t--;
            }
            return t;
        }

        String kind(Played p, int t) {
            int w = t + offset;
            int cur = p.at(w);
            int prev = p.at(w - 1);
            if (p.fighting(w)) {
                return "fighting";
            }
            if (Math.abs(Stretches.x(cur) - Stretches.x(prev)) > 1 || Math.abs(Stretches.y(cur) - Stretches.y(prev)) > 1) {
                return "jumped";
            }
            return cur == prev ? "stood" : "other-tile";
        }

        /** The walk last sent at or before the walker's tick {@code t}: its tick and its first tiles. */
        static String lastWalk(Played p, int t) {
            for (int k = t; k >= 1; k--) {
                int[] w = p.stretch().ticks().get(k - 1).walk();
                if (w.length > 0) {
                    StringBuilder s = new StringBuilder("t").append(k).append(':');
                    for (int i = 0; i < Math.min(w.length, 6); i++) {
                        s.append(' ').append(Stretches.show(w[i]));
                    }
                    return s.append(w.length > 6 ? " .." : "").toString();
                }
            }
            return "-";
        }

        String stretchRows() {
            StringBuilder s = new StringBuilder("ordinal\tcase\tprobe\tstart\tticks\texact_offset\tmismatch_tick\texpected\tactual\t"
                    + "previous\tkind\tstep\tlast_walk\tarrival\tmodel_arrival\tfinal\tend\n");
            for (int i = 0; i < played.size(); i++) {
                Played p = played.get(i);
                Stretch st = p.stretch();
                int m = mismatch(p);
                int arrival = arrival(p);
                s.append(st.ordinal()).append('\t').append(st.name()).append('\t').append(st.probe()).append('\t')
                        .append(Stretches.show(st.start())).append('\t').append(st.ticks().size()).append('\t').append(exact[i]).append('\t');
                if (m == 0) {
                    s.append("0\t-\t-\t-\t-\t-\t-\t");
                } else {
                    int e = st.expected(m);
                    int e0 = st.expected(m - 1);
                    s.append(m).append('\t').append(Stretches.show(e)).append('\t').append(Stretches.show(p.at(m + offset))).append('\t')
                            .append(Stretches.show(p.at(m + offset - 1))).append('\t').append(kind(p, m)).append('\t')
                            .append(Stretches.x(e) - Stretches.x(e0)).append(',').append(Stretches.y(e) - Stretches.y(e0)).append('\t')
                            .append(lastWalk(p, m)).append('\t');
                }
                s.append(arrival).append('\t').append(st.endTicks() + offset).append('\t').append(Stretches.show(p.pos()[p.pos().length - 1]))
                        .append('\t').append(Stretches.show(st.end())).append('\n');
            }
            return s.toString();
        }

        String escapeRows() {
            StringBuilder s = new StringBuilder("landing\tdx\tdy\tdiagonal\tours\tserver\thow\n");
            for (Tried t : tried) {
                Escape e = t.escape();
                s.append(Stretches.show(e.landing())).append('\t').append(e.dx()).append('\t').append(e.dy()).append('\t')
                        .append(e.diagonal() ? 1 : 0).append('\t').append(e.ours() ? 1 : 0).append('\t').append(t.reached() ? 1 : 0)
                        .append('\t').append(t.how()).append('\n');
            }
            return s.toString();
        }

        String summary(String conf, Map<String, String> overrides) {
            StringBuilder s = new StringBuilder();
            s.append("conf ").append(conf).append(", settings ").append(overrides).append('\n');
            long lost = played.stream().filter(p -> p.stretch().lost()).count();
            int[] count = new int[MAX_OFFSET + 2];
            for (int e : exact) {
                count[e + 1]++;
            }
            s.append(String.format("stretches: %d run of %d (%d the walker lost)%n", played.size(), total, lost));
            s.append(String.format("offset taken: %d tick(s); exact matches by offset:", offset));
            for (int k = 0; k <= MAX_OFFSET; k++) {
                s.append(' ').append(k).append('=').append(count[k + 1]);
            }
            s.append(", none=").append(count[0]).append('\n');
            Map<String, Integer> kinds = new TreeMap<>();
            Map<Integer, Integer> arrivalDelta = new TreeMap<>();
            int arrived = 0;
            for (Played p : played) {
                int m = mismatch(p);
                if (m > 0) {
                    kinds.merge(kind(p, m), 1, Integer::sum);
                }
                int a = arrival(p);
                if (a >= 0) {
                    arrived++;
                    arrivalDelta.merge(a - (p.stretch().endTicks() + offset), 1, Integer::sum);
                }
            }
            s.append(String.format("mismatches at the offset: %d %s%n", kinds.values().stream().mapToInt(Integer::intValue).sum(), kinds));
            s.append(String.format("arrived on the end tile: %d; arrival minus the walker's (at the offset), by ticks: %s%n", arrived,
                    arrivalDelta));
            // Each step the world did not take as the walker did, out of a fight: where from, where to, what the world did.
            Map<String, List<String>> sites = new TreeMap<>();
            for (Played p : played) {
                int m = mismatch(p);
                if (m == 0 || kind(p, m).equals("fighting")) {
                    continue;
                }
                String key = Stretches.show(p.at(m + offset - 1)) + " -> " + Stretches.show(p.stretch().expected(m)) + ": "
                        + kind(p, m) + (kind(p, m).equals("other-tile") ? " " + Stretches.show(p.at(m + offset)) : "");
                sites.computeIfAbsent(key, k -> new ArrayList<>()).add(p.stretch().name() + "/" + p.stretch().probe() + " t" + m);
            }
            s.append("mismatch sites out of a fight: ").append(sites.size()).append('\n');
            for (var e : sites.entrySet()) {
                s.append("  ").append(e.getKey()).append("  x").append(e.getValue().size()).append("  ")
                        .append(String.join(", ", e.getValue().subList(0, Math.min(3, e.getValue().size()))))
                        .append(e.getValue().size() > 3 ? ", .." : "").append('\n');
            }
            s.append("named routes (").append(NAMED).append("*): case, probe, start, walker's ticks, world's arrival tick, final tile\n");
            Map<String, int[]> totals = new LinkedHashMap<>();
            for (Played p : played) {
                Stretch st = p.stretch();
                if (!st.name().startsWith(NAMED)) {
                    continue;
                }
                int a = arrival(p);
                s.append(String.format("  %s\t%d\t%s\t%d\t%d\t%s%s%n", st.name(), st.probe(), Stretches.show(st.start()), st.endTicks(), a,
                        Stretches.show(p.pos()[p.pos().length - 1]), mismatch(p) > 0 ? "\tmismatch t" + mismatch(p) : ""));
                int[] tt = totals.computeIfAbsent(st.name() + " probe " + st.probe(), k -> new int[3]);
                tt[0] += st.endTicks();
                tt[1] += a >= 0 ? a - offset : 0;
                tt[2] += a >= 0 ? 0 : 1;
            }
            for (var e : totals.entrySet()) {
                s.append(String.format("  total %s: walker %d ticks, world %d ticks (less the offset a stretch)%s%n", e.getKey(),
                        e.getValue()[0], e.getValue()[1], e.getValue()[2] > 0 ? ", " + e.getValue()[2] + " not arrived" : ""));
            }
            s.append("escapes: (cardinal|diagonal, ours, server) count, how\n");
            Map<String, Map<String, Integer>> table = new TreeMap<>();
            for (Tried t : tried) {
                String key = (t.escape().diagonal() ? "diagonal" : "cardinal") + " ours=" + (t.escape().ours() ? 1 : 0) + " server="
                        + (t.reached() ? 1 : 0);
                String how = t.how().startsWith("via") ? "via flank" : t.how().startsWith("elsewhere") ? "elsewhere" : t.how();
                table.computeIfAbsent(key, k -> new TreeMap<>()).merge(how, 1, Integer::sum);
            }
            for (var e : table.entrySet()) {
                s.append(String.format("  %s: %d %s%n", e.getKey(), e.getValue().values().stream().mapToInt(Integer::intValue).sum(),
                        e.getValue()));
            }
            return s.toString();
        }
    }
}
