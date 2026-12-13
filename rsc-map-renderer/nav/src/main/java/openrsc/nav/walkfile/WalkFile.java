package openrsc.nav.walkfile;

import java.io.BufferedOutputStream;
import java.io.DataOutputStream;
import java.io.IOException;
import java.io.OutputStream;
import java.nio.charset.StandardCharsets;
import java.util.ArrayList;
import java.util.HashSet;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.Set;
import openrsc.bot.api.Nullable;
import openrsc.bot.api.eligibility.AccountFacts;
import openrsc.gamedata.ServerData;
import openrsc.gamedata.geometry.Point;
import openrsc.gamedata.geometry.TeleportRegion;
import openrsc.gamedata.world.CollisionMap;
import openrsc.nav.NavPolicy;
import openrsc.nav.Pathfinder;
import openrsc.nav.eligibility.EligibilityInputs;
import openrsc.nav.eligibility.RouteContext;
import openrsc.nav.planner.PathfinderReach;
import openrsc.nav.probe.NavProbe;
import openrsc.nav.transports.Banks;
import openrsc.nav.transports.EngageSpec;

/**
 * A world's walker file ({@code <realm>.walk}): the static map's legal steps, the transports and the facts their gates
 * read, the regions teleports are cast from, and the banks. Big-endian throughout; a str is a u16 length and UTF-8.
 *
 * <pre>
 * "RSCWALK1"  width height floor_height: i32
 * steps       width * height bytes: per tile, bit (dy + 1) * 3 + dx + 1 (less one past the centre) per legal step
 * facts       n: i32, then per fact: kind: u8, kind name: str, item, skill, threshold: i32, cache key: str,
 *             its truth for the on-foot and the all-eligible probe accounts: u8, u8
 * regions     n: i32, then per region a bitset of every tile: tile y * width + x = i is bit i % 8, least
 *             significant first, of byte i / 8
 * transports  n: i32, then per transport: name, kind: str, cost, price: i32, its gate's postfix program (length:
 *             i32, ops: i32), usable by the two probes: u8, u8, whether a use consumes items: u8, its boundary (id,
 *             x, y, dir: i32, -1 for none), its scenery anchor (x, y: i32), region: i32 (-1 for none), then for a
 *             region transport its landing (x, y: i32) and 0, else -1, -1 and its entries (n: i32, then per entry
 *             entry x, y and landing x, y: i32)
 * banks       n: i32, then x, y: i32 each
 * </pre>
 *
 * The two probe accounts are {@link NavProbe#onFootFacts} and {@link NavProbe#allEligibleFacts} at (0, 0). The steps are
 * those of the tiles a character can be on ({@link #reachableSteps}); every other tile has none.
 */
public record WalkFile(
        int width,
        int height,
        int floorHeight,
        byte[] steps,
        List<Fact> facts,
        List<byte[]> regions,
        List<Transport> transports,
        List<Point> banks) {

    private static final byte[] MAGIC = "RSCWALK1".getBytes(StandardCharsets.US_ASCII);

    /** Where a region transport is cast from to find its landing, which is the same from any tile of its region. */
    private static final Point REGION_CAST_FROM = Point.of(120, 650);

    /**
     * A fact a transport's gate reads.
     *
     * @param skill the skill's ordinal, -1 for none
     * @param onFoot its truth for the on-foot probe account
     * @param allEligible its truth for the all-eligible probe account
     */
    public record Fact(
            int kind,
            String kindName,
            int item,
            int skill,
            int threshold,
            String cacheKey,
            boolean onFoot,
            boolean allEligible) {}

    /**
     * One of the planner's transports, as the walker reads it.
     *
     * @param cost deci-ticks a use takes
     * @param price the weight a use adds beyond its cost, 0 or more
     * @param gate its gate as a postfix program over {@link #facts()}' indices
     * @param onFoot whether the on-foot probe account may take it
     * @param allEligible whether the all-eligible probe account may take it
     * @param boundary the wall object it goes through; null for none
     * @param scenery the anchor of the scenery it uses; null for none
     * @param region its index in {@link #regions()}, -1 for one taken from its entries
     * @param landing a region transport's landing; null for one taken from its entries
     * @param entries an entry transport's entries; empty for a region transport
     */
    public record Transport(
            String name,
            String kind,
            int cost,
            int price,
            int[] gate,
            boolean onFoot,
            boolean allEligible,
            boolean consumes,
            EngageSpec.Target.@Nullable Boundary boundary,
            @Nullable Point scenery,
            int region,
            @Nullable Point landing,
            List<Entry> entries) {}

    /** An entry tile and the tile taking the transport from it lands on. */
    public record Entry(Point entry, Point landing) {}

    /** The walker file of {@code data}'s world, with {@code pf}'s transports; {@code pf} plans over {@code data}. */
    public static WalkFile of(ServerData data, Pathfinder pf) {
        int width = CollisionMap.WIDTH;
        int height = CollisionMap.HEIGHT;
        NavPolicy policy = NavPolicy.DEFAULT.withDanger(NavPolicy.DangerAvoidance.OFF);
        AccountFacts all = NavProbe.allEligibleFacts(pf, 0, 0);
        RouteContext foot = new RouteContext(NavProbe.onFootFacts(data, 0, 0), policy, data);
        RouteContext eligible = new RouteContext(all, policy.withAllEligible(), data);

        List<openrsc.nav.Transport> ts = pf.transports();
        Map<EligibilityInputs.Fact, Integer> factIndex = new LinkedHashMap<>();
        for (openrsc.nav.Transport t : ts) {
            for (EligibilityInputs.Fact f : t.prereq().facts()) {
                factIndex.putIfAbsent(f, factIndex.size());
            }
        }
        List<Fact> facts = new ArrayList<>();
        for (EligibilityInputs.Fact f : factIndex.keySet()) {
            facts.add(new Fact(
                    f.kind().ordinal(),
                    f.kind().name(),
                    f.itemId(),
                    f.skill() == null ? -1 : f.skill().ordinal(),
                    f.threshold(),
                    f.cacheKey() == null ? "" : f.cacheKey(),
                    f.test(foot),
                    f.test(eligible)));
        }

        List<TeleportRegion> regionsOf = new ArrayList<>();
        for (openrsc.nav.Transport t : ts) {
            if (t.region() != null && !regionsOf.contains(t.region())) {
                regionsOf.add(t.region());
            }
        }
        List<byte[]> regions = new ArrayList<>();
        for (TeleportRegion r : regionsOf) {
            byte[] bits = new byte[(width * height + 7) / 8];
            for (int y = 0; y < height; y++) {
                for (int x = 0; x < width; x++) {
                    if (r.contains(x, y)) {
                        int i = y * width + x;
                        bits[i >> 3] |= (byte) (1 << (i & 7));
                    }
                }
            }
            regions.add(bits);
        }

        List<Transport> transports = new ArrayList<>();
        for (openrsc.nav.Transport t : ts) {
            boolean consumes;
            try {
                consumes = !t.consumes(all).isEmpty();
            } catch (RuntimeException e) {
                // A fare it cannot price for the probe is still a fare.
                consumes = true;
            }
            int region = t.region() == null ? -1 : regionsOf.indexOf(t.region());
            List<Entry> entries = new ArrayList<>();
            if (region < 0) {
                for (Point e : t.entries()) {
                    entries.add(new Entry(e, t.destinationFrom(e)));
                }
            }
            transports.add(new Transport(
                    t.name(),
                    t.getClass().getSimpleName(),
                    t.cost(),
                    Math.max(0, t.price()),
                    t.prereq().compile(factIndex::get),
                    t.prereq().test(foot),
                    t.prereq().test(eligible),
                    consumes,
                    t.boundary(),
                    t.sceneryAnchor(),
                    region,
                    region >= 0 ? t.destinationFrom(REGION_CAST_FROM) : null,
                    entries));
        }
        return new WalkFile(
                width,
                height,
                CollisionMap.FLOOR_HEIGHT,
                reachableSteps(pf),
                facts,
                regions,
                transports,
                Banks.tiles(data));
    }

    /**
     * The map's static steps ({@link CollisionMap#staticSteps}) of the tiles a character can be on, every other tile's
     * cleared: what {@link PathfinderReach#components} reaches for {@link NavProbe#allEligibleFacts}, every transport
     * and teleport open, from the first login and respawn points ({@link openrsc.gamedata.WorldProfile#firstLogin}), and
     * what the transports lead on to from each tile a plugin puts a player down on ({@link Placements}). A fully blocked
     * landing or placement keeps the steps that lead into a reached component.
     */
    public static byte[] reachableSteps(Pathfinder pf) {
        NavPolicy policy = new NavPolicy(NavPolicy.DangerAvoidance.OFF, true, true, Map.of(), true);
        ServerData data = pf.serverData();
        CollisionMap map = data.collisionMap();
        boolean[] reached = new boolean[map.componentCount() + 1];
        for (Point from : List.of(data.world().firstLogin(), data.world().respawn())) {
            AccountFacts facts = NavProbe.allEligibleFacts(pf, from.x(), from.y());
            for (int c : PathfinderReach.components(pf, facts, from, policy)) {
                reached[c] = true;
            }
        }
        Set<Point> blocked = new HashSet<>();
        List<Point> landed = new ArrayList<>();
        for (Placements.Placement p : Placements.ALL) {
            landed.add(p.tile());
        }
        while (!landed.isEmpty()) {
            List<Integer> fresh = new ArrayList<>();
            for (Point p : landed) {
                if (!map.inBounds(p.x(), p.y())) {
                    continue;
                }
                if (map.componentId(p.x(), p.y()) != 0) {
                    fresh.add(map.componentId(p.x(), p.y()));
                    continue;
                }
                blocked.add(p);
                for (int d = 0; d < 9; d++) {
                    int nx = p.x() + d % 3 - 1;
                    int ny = p.y() + d / 3 - 1;
                    if (d != 4 && map.componentId(nx, ny) != 0 && map.canStep(p.x(), p.y(), nx, ny)) {
                        fresh.add(map.componentId(nx, ny));
                    }
                }
            }
            fresh.removeIf(c -> reached[c]);
            fresh.forEach(c -> reached[c] = true);
            landed = new ArrayList<>();
            for (openrsc.nav.Transport t : pf.transports()) {
                for (Point e : t.entries()) {
                    if (map.inBounds(e.x(), e.y()) && fresh.contains(map.componentId(e.x(), e.y()))) {
                        Point to = t.destinationFrom(e);
                        if (to != null) {
                            landed.add(to);
                        }
                    }
                }
            }
        }
        blocked.addAll(landings(pf.transports()));
        byte[] steps = map.staticSteps();
        byte[] kept = new byte[steps.length];
        for (int i = 0; i < steps.length; i++) {
            if (reached[map.componentId(i % CollisionMap.WIDTH, i / CollisionMap.WIDTH)]) {
                kept[i] = steps[i];
            }
        }
        for (Point p : blocked) {
            if (!map.inBounds(p.x(), p.y()) || map.componentId(p.x(), p.y()) != 0) {
                continue;
            }
            int i = p.y() * CollisionMap.WIDTH + p.x();
            for (int bit = 0, d = 0; d < 9; d++) {
                if (d == 4) {
                    continue;
                }
                int to = map.componentId(p.x() + d % 3 - 1, p.y() + d / 3 - 1);
                if ((steps[i] & 1 << bit) != 0 && reached[to]) {
                    kept[i] |= (byte) (1 << bit);
                }
                bit++;
            }
        }
        return kept;
    }

    private static Set<Point> landings(List<openrsc.nav.Transport> transports) {
        Set<Point> out = new HashSet<>();
        for (openrsc.nav.Transport t : transports) {
            List<Point> from = t.region() != null ? List.of(REGION_CAST_FROM) : t.entries();
            for (Point e : from) {
                Point to = t.destinationFrom(e);
                if (to != null) {
                    out.add(to);
                }
            }
        }
        return out;
    }

    /** Writes the file to {@code out}, which it leaves open. */
    public void write(OutputStream out) throws IOException {
        DataOutputStream o = new DataOutputStream(new BufferedOutputStream(out, 1 << 16));
        o.write(MAGIC);
        o.writeInt(width);
        o.writeInt(height);
        o.writeInt(floorHeight);
        o.write(steps);
        o.writeInt(facts.size());
        for (Fact f : facts) {
            o.writeByte(f.kind());
            str(o, f.kindName());
            o.writeInt(f.item());
            o.writeInt(f.skill());
            o.writeInt(f.threshold());
            str(o, f.cacheKey());
            o.writeByte(f.onFoot() ? 1 : 0);
            o.writeByte(f.allEligible() ? 1 : 0);
        }
        o.writeInt(regions.size());
        for (byte[] r : regions) {
            o.write(r);
        }
        o.writeInt(transports.size());
        for (Transport t : transports) {
            str(o, t.name());
            str(o, t.kind());
            o.writeInt(t.cost());
            o.writeInt(t.price());
            o.writeInt(t.gate().length);
            for (int op : t.gate()) {
                o.writeInt(op);
            }
            o.writeByte(t.onFoot() ? 1 : 0);
            o.writeByte(t.allEligible() ? 1 : 0);
            o.writeByte(t.consumes() ? 1 : 0);
            EngageSpec.Target.Boundary b = t.boundary();
            o.writeInt(b == null ? -1 : b.boundaryId());
            o.writeInt(b == null ? -1 : b.x());
            o.writeInt(b == null ? -1 : b.y());
            o.writeInt(b == null ? -1 : b.dir());
            o.writeInt(t.scenery() == null ? -1 : t.scenery().x());
            o.writeInt(t.scenery() == null ? -1 : t.scenery().y());
            o.writeInt(t.region());
            if (t.landing() != null) {
                o.writeInt(t.landing().x());
                o.writeInt(t.landing().y());
                o.writeInt(0);
            } else {
                o.writeInt(-1);
                o.writeInt(-1);
                o.writeInt(t.entries().size());
                for (Entry e : t.entries()) {
                    o.writeInt(e.entry().x());
                    o.writeInt(e.entry().y());
                    o.writeInt(e.landing().x());
                    o.writeInt(e.landing().y());
                }
            }
        }
        o.writeInt(banks.size());
        for (Point p : banks) {
            o.writeInt(p.x());
            o.writeInt(p.y());
        }
        o.flush();
    }

    private static void str(DataOutputStream o, String s) throws IOException {
        byte[] b = s.getBytes(StandardCharsets.UTF_8);
        o.writeShort(b.length);
        o.write(b);
    }
}
