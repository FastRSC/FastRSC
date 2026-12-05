package fastrsc.load;

import java.util.ArrayList;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.SplittableRandom;

/**
 * Who does what where: each account's activity, drawn from the mix's weights, and its site, drawn from that activity's
 * sites with weight {@code (rank + 1)^-crowding}, rank 0 being the site nearest a bank. Crowding 0 spreads players
 * evenly over every site of the map; 1 and above gathers most of them at the few sites by the busiest banks, as a full
 * world's do. Traders come in pairs on one bank; idlers stand at the townsfolk's spawns.
 */
final class Mix {

    enum Activity { MINE, CHOP, FISH, STALL, PICKPOCKET, FIGHT, TALK, TRADE, WANDER, IDLE }

    /** One account's plan: its activity, its site, and for a trader its partner's account number. */
    record Plan(Activity activity, Atlas.Kind kind, Atlas.Site site, int partner) {}

    /**
     * Shaped on the live worlds the bot's recordings show (a sample of Uranium's and Coleslaw's evenings): most players
     * stand still at rocks, fishing spots and thieving marks or about the banks, one in five walks, under one in a
     * hundred fights at a time.
     */
    static final String DEFAULT = "mine=20,fish=12,pickpocket=12,stall=4,chop=7,fight=8,talk=4,trade=4,wander=7,idle=22";

    private final Map<Activity, Double> weights = new LinkedHashMap<>();
    private final double crowding;
    private final Atlas atlas;

    Mix(String spec, double crowding, Atlas atlas) {
        this.crowding = crowding;
        this.atlas = atlas;
        for (String part : spec.split(",")) {
            String[] kv = part.trim().split("=");
            weights.put(Activity.valueOf(kv[0].trim().toUpperCase()), Double.parseDouble(kv[1].trim()));
        }
    }

    /** Plans for accounts 0 to {@code count - 1}, the same for the same seed. */
    List<Plan> plans(int count, long seed) {
        SplittableRandom r = new SplittableRandom(seed);
        double total = 0;
        for (double w : weights.values()) {
            total += w;
        }
        List<Plan> out = new ArrayList<>();
        while (out.size() < count) {
            double pick = r.nextDouble() * total;
            Activity a = null;
            for (var e : weights.entrySet()) {
                pick -= e.getValue();
                if (pick < 0) {
                    a = e.getKey();
                    break;
                }
            }
            if (a == null) {
                a = Activity.IDLE;
            }
            Atlas.Kind kind = kind(a);
            List<Atlas.Site> sites = atlas.sites.getOrDefault(kind, List.of());
            if (a == Activity.IDLE) {
                sites = homes();
            }
            if (sites.isEmpty()) {
                continue;
            }
            Atlas.Site site = sites.get(draw(sites.size(), r));
            if (a == Activity.TRADE) {
                if (out.size() + 1 >= count) {
                    continue;
                }
                int me = out.size();
                out.add(new Plan(a, kind, site, me + 1));
                out.add(new Plan(a, kind, site, me));
            } else {
                out.add(new Plan(a, kind, site, -1));
            }
        }
        return out;
    }

    private List<Atlas.Site> idleHomes;

    /** The idle crowd's sites: the townsfolk's tiles, in the bank-rank order of their town. */
    private List<Atlas.Site> homes() {
        if (idleHomes == null) {
            List<Atlas.Site> out = new ArrayList<>();
            List<Atlas.Site> towns = atlas.towns;
            List<Integer> hs = new ArrayList<>(atlas.homes);
            hs.sort(java.util.Comparator.comparingInt(h -> {
                int best = Integer.MAX_VALUE;
                for (int i = 0; i < towns.size(); i++) {
                    if (Grid.chebyshev(h, towns.get(i).start()) < 24) {
                        best = Math.min(best, i);
                    }
                }
                return best;
            }));
            for (int h : hs) {
                out.add(new Atlas.Site(Atlas.Kind.TOWN, "home@" + Grid.x(h) + "," + Grid.y(h), h, List.of(), -1, null, null, out.size()));
            }
            idleHomes = out;
        }
        return idleHomes;
    }

    static Atlas.Kind kind(Activity a) {
        return switch (a) {
            case MINE -> Atlas.Kind.MINE;
            case CHOP -> Atlas.Kind.CHOP;
            case FISH -> Atlas.Kind.FISH;
            case STALL -> Atlas.Kind.STALL;
            case PICKPOCKET -> Atlas.Kind.PICKPOCKET;
            case FIGHT -> Atlas.Kind.FIGHT;
            case TALK -> Atlas.Kind.TALK;
            case TRADE, WANDER, IDLE -> Atlas.Kind.TOWN;
        };
    }

    /** A site index, weighted {@code (rank + 1)^-crowding}. */
    private int draw(int n, SplittableRandom r) {
        if (crowding == 0) {
            return r.nextInt(n);
        }
        double total = 0;
        for (int i = 0; i < n; i++) {
            total += Math.pow(i + 1, -crowding);
        }
        double pick = r.nextDouble() * total;
        for (int i = 0; i < n; i++) {
            pick -= Math.pow(i + 1, -crowding);
            if (pick < 0) {
                return i;
            }
        }
        return n - 1;
    }

    /** How the plans fall: per activity, its accounts, the sites used and the largest site's count. */
    static String summary(List<Plan> plans) {
        Map<Activity, Map<String, Integer>> by = new LinkedHashMap<>();
        for (Plan p : plans) {
            by.computeIfAbsent(p.activity(), k -> new LinkedHashMap<>()).merge(p.site().name(), 1, Integer::sum);
        }
        StringBuilder b = new StringBuilder();
        for (var e : by.entrySet()) {
            int total = 0;
            int max = 0;
            for (int v : e.getValue().values()) {
                total += v;
                max = Math.max(max, v);
            }
            b.append(e.getKey()).append(": ").append(total).append(" accounts on ").append(e.getValue().size())
                    .append(" sites, the busiest ").append(max).append('\n');
        }
        return b.toString();
    }
}
