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
import java.util.TreeMap;
import openrsc.bot.api.Extension;
import openrsc.bot.api.Nullable;
import openrsc.bot.api.container.Inventory;
import openrsc.bot.api.container.InventorySlot;
import openrsc.bot.api.eligibility.AccountFacts;
import openrsc.gamedata.ServerData;
import openrsc.gamedata.WorldProfile;
import openrsc.gamedata.data.ItemId;
import openrsc.gamedata.data.Location;
import openrsc.gamedata.defs.BoundaryLocs;
import openrsc.gamedata.defs.ItemDef;
import openrsc.gamedata.defs.ObjectDef;
import openrsc.gamedata.defs.SceneryLocs;
import openrsc.gamedata.geometry.Point;
import openrsc.gamedata.geometry.TeleportRegion;
import openrsc.gamedata.world.CollisionMap;
import openrsc.gamedata.world.LocStamps;
import openrsc.gamedata.world.StaticLocIndex;
import openrsc.nav.Charge;
import openrsc.nav.NavPolicy;
import openrsc.nav.Pathfinder;
import openrsc.nav.eligibility.EligibilityInputs;
import openrsc.nav.eligibility.Meals;
import openrsc.nav.eligibility.RouteContext;
import openrsc.nav.engine.Engine;
import openrsc.nav.planner.PathfinderReach;
import openrsc.nav.probe.NavProbe;
import openrsc.nav.transports.Banks;
import openrsc.nav.transports.DeclarativeTransport;
import openrsc.nav.transports.EngageSpec;

/**
 * A world's walker file ({@code <realm>.walk}): the world's traits, the static map's legal steps, its traversal
 * masks, the scenery and boundary defs, the transports, how each is taken and the facts their gates read, the regions
 * teleports are cast from, the banks and what opens them, the gear the gates refuse, the items a crossing or a gate
 * reads by what they are, and where aggressive NPCs make walking dangerous. Big-endian throughout; a str is a u16
 * length and UTF-8.
 *
 * <pre>
 * "RSCWALK9"  width height floor_height: i32, traits: i32 ({@code TRAIT_*} bits)
 * steps       width * height bytes: per tile, bit (dy + 1) * 3 + dx + 1 (less one past the centre) per legal step
 * reach       three planes of width * height bytes, bit per neighbour as the steps', where the server's
 *             checkAdjacentDistance passes from the tile to it, with (ignoreProjectileAllowed, wantDiagCheck)
 *             (true, false), (false, true) and (true, true) in that order
 * mask        width * height bytes: per tile, its traversal mask as the world boots (CollisionFlag bits)
 * loc mask    width * height bytes: per tile, the bits of its mask the static scenery and boundaries put there
 * scenery     n: i32, then per scenery def from id 0: width, height, type: u8
 * boundaries  n: i32, then per boundary def from id 0: door type: u8
 * facts       n: i32, then per fact: kind: u8, kind name: str, item, skill, threshold: i32, cache key: str,
 *             its truth for the on-foot and the all-eligible probe accounts: u8, u8, whether it refuses an item's
 *             notes as well as the item: u8; the facts the gates and the fares' conditions read
 * regions     n: i32, then per region a bitset of every tile: tile y * width + x = i is bit i % 8, least
 *             significant first, of byte i / 8
 * consumables n: i32, then per id a fare spends, ascending: id: i32, an item's id or a charge's negative one, and
 *             for a charge, the item that holds it: i32, the player-cache int that counts the uses of the one in
 *             use: str, and the charges an item holds: i32 ({@link Consumable})
 * transports  n: i32, then per transport: name, kind: str, cost, price: i32, its gate's postfix program (length:
 *             i32, ops: i32), usable by the two probes: u8, u8, its fare (n: u8, then per clause its condition's
 *             postfix program, length: i32, ops: i32, read over the facts' carried truth for the account a plan
 *             starts with, and what it spends, id, count: i32), its boundary (id,
 *             x, y, dir: i32, -1 for none), its scenery anchor (x, y: i32), region: i32 (-1 for none), then for a
 *             region transport its landing (x, y: i32) and 0, else -1, -1 and its entries (n: i32, then per entry
 *             entry x, y and landing x, y: i32), then how it is taken ({@link EngageSpec}): u8 0 when no interpreter
 *             takes it, 1 for a bespoke script (its name: str), 2 for an engagement declared as data:
 *             its target (u8: 0 scenery, its id, x, y: i32 and the other ids that answer it, n: u8 then i32 each;
 *             1 a boundary, id, x, y, dir: i32; 2 NPCs, their server indexes and their ids, each n: u8 then i32 each;
 *             3 the player), its action (u8: 0 the target's command, 1 an NPC's command, command: u8; 2 an item used
 *             on the target, 3 an item's own command, item: i32, -1 for the best cutter; 4 a spell cast, its id: i32),
 *             where it is sent from (u8: 0 on the entry, 1 in reach, 2 in view), whether it awaits its conversation
 *             and answers its menus in order: u8, u8, then its menus' keyword groups (n: u8, then per menu n: u8 and
 *             each keyword: str); then the pairs of items its gate wants worn that displace each other (n: u8, then
 *             per pair both ids: i32)
 * banks       n: i32, then per bank x, y: i32, its chest x, y: i32 (-1, -1 for none), whether {@code ::b} alone
 *             opens it: u8, and its bankers (n: u8, then server index, NPC id: i32 each)
 * refusals    n: i32, then per kind of fact that refuses carried gear: its kind name: str, the items it refuses
 *             carried and the items whose notes it refuses (each n: i32, then i32 each)
 * items       the knife: i32, the melee weapons and the meals (each n: i32, then i32 each)
 * danger      the rung ladder (n: i32, then each threshold: i32, ascending), then the 64-tile clusters with danger
 *             or exposure (n: i32, then per cluster its first tile x, y: i32 and per tile, row by row, base: u8, ceiling: u16,
 *             exposure: u16, the combat level from which no aggressor picks a target there, 0xFFFF for any level)
 * </pre>
 *
 * The two probe accounts are {@link NavProbe#onFootFacts} and {@link NavProbe#allEligibleFacts} at (0, 0). The steps are
 * those of the tiles a character can be on ({@link #reachableSteps}); every other tile has none. The reach is every
 * tile's ({@link #reach}): the server asks it from where an NPC stands too. The masks are the server's as it boots
 * ({@link #mask}), the loc mask a part of the mask.
 *
 * @see <a href="https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/src/com/openrsc/server/model/entity/npc/NpcBehavior.java#L387-L388">NpcBehavior.canAggro</a> (exposure)
 * @see <a href="https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/src/com/openrsc/server/model/entity/npc/NpcBehavior.java#L380-L382">NpcBehavior.aggressiveCheck</a> (exposure)
 * @see <a href="https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/src/com/openrsc/server/model/PathValidation.java#L118">PathValidation.checkAdjacentDistance</a> (reach)
 * @see <a href="https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/src/com/openrsc/server/util/rsc/CollisionFlag.java#L4">CollisionFlag</a> (masks)
 *
 * @param traits {@code TRAIT_*} bits
 * @param doorTypes each boundary def's door type, by id
 */
public record WalkFile(
        int width,
        int height,
        int floorHeight,
        int traits,
        byte[] steps,
        byte[] reach,
        byte[] mask,
        byte[] locMask,
        List<SceneryDef> scenery,
        byte[] doorTypes,
        List<Fact> facts,
        List<byte[]> regions,
        List<Consumable> consumables,
        List<Transport> transports,
        List<Bank> banks,
        List<Refusal> refusals,
        Items items,
        int[] dangerLadder,
        List<Engine.DangerPlane> danger) {

    private static final byte[] MAGIC = "RSCWALK9".getBytes(StandardCharsets.US_ASCII);

    /** The world batches a repeated action: a skilling action's attempts one after another from a single click. */
    public static final int TRAIT_BATCHING = 1;

    /** A scenery def's footprint, in tiles, and its type. */
    public record SceneryDef(int width, int height, int type) {}

    /** The {@code checkAdjacentDistance} flags of a reach plane. */
    public record ReachFlags(boolean ignoreProjectileAllowed, boolean wantDiagCheck) {}

    /** The reach planes' flags, in the file's order: the three pairs the server asks. */
    public static final List<ReachFlags> REACH_FLAGS =
            List.of(new ReachFlags(true, false), new ReachFlags(false, true), new ReachFlags(true, true));

    /** Where a region transport is cast from to find its landing, which is the same from any tile of its region. */
    private static final Point REGION_CAST_FROM = Point.of(120, 650);

    /**
     * A fact a transport's gate reads.
     *
     * @param skill the skill's ordinal, -1 for none
     * @param onFoot its truth for the on-foot probe account
     * @param allEligible its truth for the all-eligible probe account
     * @param refusesNotes whether it refuses an item's notes as well as the item
     */
    public record Fact(
            int kind,
            String kindName,
            int item,
            int skill,
            int threshold,
            String cacheKey,
            boolean onFoot,
            boolean allEligible,
            boolean refusesNotes) {}

    /**
     * Something a fare spends: an item, or a {@link Charge}. What an account holds of a charge is
     * {@code perItem} for each {@code item} it carries, worn or not, less the int {@code usesKey} its
     * player cache holds (0 untracked, held to 0 to {@code perItem}); none without the item.
     *
     * @param id an item's id, or a charge's negative {@link Charge#id()}
     * @param item for a charge, the item that holds it; for an item, {@code id}
     * @param usesKey for a charge, the cache int counting the uses of the item in use; empty for an item
     * @param perItem for a charge, the charges an item holds; 0 for an item
     */
    public record Consumable(int id, int item, String usesKey, int perItem) {

        static Consumable of(int id) {
            Charge c = Charge.of(id);
            return c == null
                    ? new Consumable(id, id, "", 0)
                    : new Consumable(id, c.item().id(), c.usesKey(), c.perItem());
        }
    }

    /**
     * One clause of a transport's fare ({@link openrsc.nav.Transport#fares()}): {@code count} of {@code id}
     * whenever {@code when} holds. A fare's clauses add up.
     *
     * @param when its condition as a postfix program over {@link #facts()}' indices, read as a gate is, for
     *     the account a plan starts with
     * @param id what it spends: one of {@link #consumables()}
     */
    public record FareClause(int[] when, int id, int count) {}

    /**
     * One of the planner's transports, as the walker reads it.
     *
     * @param cost deci-ticks a use takes
     * @param price the weight a use adds beyond its cost, 0 or more
     * @param gate its gate as a postfix program over {@link #facts()}' indices
     * @param onFoot whether the on-foot probe account may take it
     * @param allEligible whether the all-eligible probe account may take it
     * @param fares what one use spends, as clauses
     * @param boundary the wall object it goes through; null for none
     * @param scenery the anchor of the scenery it uses; null for none
     * @param region its index in {@link #regions()}, -1 for one taken from its entries
     * @param landing a region transport's landing; null for one taken from its entries
     * @param entries an entry transport's entries; empty for a region transport
     * @param engage how it is taken; null for one no interpreter takes, a transport of its own code
     * @param wornApart the pairs of items its gate wants worn that displace each other, a pair's ids in turn: of
     *     those, the crossing puts on one ({@link openrsc.nav.Transport#wornGate(Inventory, ServerData)})
     */
    public record Transport(
            String name,
            String kind,
            int cost,
            int price,
            int[] gate,
            boolean onFoot,
            boolean allEligible,
            List<FareClause> fares,
            EngageSpec.Target.@Nullable Boundary boundary,
            @Nullable Point scenery,
            int region,
            @Nullable Point landing,
            List<Entry> entries,
            @Nullable EngageSpec engage,
            int[] wornApart) {}

    /**
     * A bank stop the planner plans, and what opens it.
     *
     * @param chest the chest it is opened at; null for none
     * @param quick whether {@code ::b} alone opens it
     * @param staff its bankers
     */
    public record Bank(Point tile, @Nullable Point chest, boolean quick, List<Banker> staff) {}

    /** A banker, by its spawn's server index and its NPC id. */
    public record Banker(int index, int id) {}

    /**
     * The gear a kind of fact refuses carried ({@link EligibilityInputs.Fact#refusesNotes}).
     *
     * @param banned the items it refuses carried unnoted
     * @param noted the items whose notes it refuses
     */
    public record Refusal(String kindName, int[] banned, int[] noted) {}

    /**
     * The items a crossing or a gate reads by what they are.
     *
     * @param knife the item the best cutter picks first ({@link EngageSpec.ItemSelector.BestCutter})
     * @param meleeWeapons the items it picks from after the knife
     * @param meals the foods whose carrying lets a Hits gate read the base level ({@link Meals})
     */
    public record Items(int knife, int[] meleeWeapons, int[] meals) {}

    /** An entry tile and the tile taking the transport from it lands on. */
    public record Entry(Point entry, Point landing) {}

    /** The walker file of {@code data}'s world, with {@code pf}'s transports; {@code pf} plans over {@code data}. */
    public static WalkFile of(ServerData data, Pathfinder pf) {
        int width = CollisionMap.WIDTH;
        int height = CollisionMap.HEIGHT;
        NavPolicy policy = NavPolicy.DEFAULT.withDanger(NavPolicy.DangerAvoidance.OFF);
        Engine engine = switch (pf.nav()) {
            case Engine e -> e;
            case Engine.Backed b -> b.engine();
            default ->
                throw new IllegalArgumentException("a walker file is written from an Engine's planner: " + pf.nav());
        };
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
        for (openrsc.nav.Transport t : ts) {
            for (openrsc.nav.Transport.Fare fare : declaredFares(t)) {
                for (EligibilityInputs.Fact f : fare.when().facts()) {
                    factIndex.putIfAbsent(f, factIndex.size());
                }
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
                    f.test(eligible),
                    f.refusesNotes()));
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

        TreeMap<Integer, Consumable> consumables = new TreeMap<>();
        List<Transport> transports = new ArrayList<>();
        for (openrsc.nav.Transport t : ts) {
            List<FareClause> fares = new ArrayList<>();
            for (openrsc.nav.Transport.Fare fare : declaredFares(t)) {
                int id = fare.spent().id();
                if (fare.spent().count() <= 0 || fare.spent().count() > Integer.MAX_VALUE) {
                    throw new IllegalStateException(
                            t.name() + " spends " + fare.spent().count() + " of " + id);
                }
                if (id < 0 && Charge.of(id) == null) {
                    throw new IllegalStateException(t.name() + " spends an unknown charge " + id);
                }
                consumables.computeIfAbsent(id, Consumable::of);
                fares.add(new FareClause(fare.when().compile(factIndex::get), id, (int)
                        fare.spent().count()));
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
                    List.copyOf(fares),
                    t.boundary(),
                    t.sceneryAnchor(),
                    region,
                    region >= 0 ? t.destinationFrom(REGION_CAST_FROM) : null,
                    entries,
                    t instanceof DeclarativeTransport d ? d.engageSpec() : null,
                    wornApart(t, data)));
        }
        byte[] steps = reachableSteps(pf);
        List<SceneryDef> scenery = new ArrayList<>(data.objectDefs().size());
        for (int id = 0; id < data.objectDefs().size(); id++) {
            ObjectDef d = data.objectDefs().get(id);
            scenery.add(new SceneryDef(d.width(), d.height(), d.typ()));
        }
        byte[] doorTypes = new byte[data.doorDefs().size()];
        for (int id = 0; id < doorTypes.length; id++) {
            doorTypes[id] = u8(data.doorDefs().doorType(id), "door type");
        }
        return new WalkFile(
                width,
                height,
                CollisionMap.FLOOR_HEIGHT,
                traits(data.world()),
                steps,
                reach(data.collisionMap()),
                mask(data, false),
                mask(data, true),
                scenery,
                doorTypes,
                facts,
                regions,
                List.copyOf(consumables.values()),
                transports,
                banks(data),
                refusals(data, factIndex.keySet()),
                items(data),
                engine.dangerLadder(),
                engine.dangerPlanes());
    }

    /**
     * {@code t}'s fare clauses. A transport whose {@link openrsc.nav.Transport#consumes} is its own code rather
     * than its clauses' sum is refused: no file could carry what it spends.
     */
    static List<openrsc.nav.Transport.Fare> declaredFares(openrsc.nav.Transport t) {
        try {
            if (t.getClass().getMethod("consumes", AccountFacts.class).getDeclaringClass()
                    != openrsc.nav.Transport.class) {
                throw new IllegalStateException(
                        t.name() + " (" + t.getClass().getSimpleName() + ") computes its fare in code, not as clauses");
            }
        } catch (NoSuchMethodException e) {
            throw new IllegalStateException(e);
        }
        return t.fares();
    }

    /** The bank stops the planner plans ({@link Banks#tiles}), each with what opens it ({@link Location#bankAt}). */
    static List<Bank> banks(ServerData data) {
        List<Bank> banks = new ArrayList<>();
        for (Point tile : Banks.tiles(data)) {
            Location at = Location.bankAt(tile.x(), tile.y());
            if (at == null) {
                banks.add(new Bank(tile, null, false, List.of()));
                continue;
            }
            List<Banker> staff = new ArrayList<>();
            for (int index : at.npcIndexes()) {
                ServerData.NpcSpawn spawn = data.npcSpawnByServerIndex(index);
                if (spawn != null) {
                    staff.add(new Banker(index, spawn.id()));
                }
            }
            banks.add(new Bank(tile, at.chest(), at.quickBankOnly(), staff));
        }
        return banks;
    }

    /** By kind, the gear the first of {@code facts} of that kind that refuses notes refuses, kinds in name order. */
    static List<Refusal> refusals(ServerData data, Set<EligibilityInputs.Fact> facts) {
        Map<String, Refusal> byKind = new TreeMap<>();
        for (EligibilityInputs.Fact f : facts) {
            if (f.refusesNotes()) {
                byKind.computeIfAbsent(
                        f.kind().name(), k -> new Refusal(k, refused(f, data, false), refused(f, data, true)));
            }
        }
        return List.copyOf(byKind.values());
    }

    /** The items {@code f} refuses carried, one of each alone in the pack, noted or not. */
    private static int[] refused(EligibilityInputs.Fact f, ServerData data, boolean noted) {
        List<Integer> out = new ArrayList<>();
        for (int id = 0; id < data.itemDefs().size(); id++) {
            if (ItemId.getById(id) == null) {
                continue;
            }
            Inventory pack = Inventory.of(List.of(new InventorySlot(0, id, 1, false, noted)));
            if (f.refused(pack, data).containsKey(id)) {
                out.add(id);
            }
        }
        return out.stream().mapToInt(Integer::intValue).toArray();
    }

    static Items items(ServerData data) {
        List<Integer> melee = new ArrayList<>();
        for (int id = 0; id < data.itemDefs().size(); id++) {
            ItemDef def = data.item(id);
            if (def != null && def.isMeleeWeapon()) {
                melee.add(id);
            }
        }
        return new Items(
                ItemId.KNIFE.id(),
                melee.stream().mapToInt(Integer::intValue).toArray(),
                Meals.IDS.stream().mapToInt(Integer::intValue).sorted().toArray());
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

    /**
     * The reach planes ({@link #REACH_FLAGS}) of every tile of {@code map}.
     * Each bit is {@link CollisionMap#checkAdjacentDistance} from the tile to that neighbour on its floor, on the static
     * map.
     */
    public static byte[] reach(CollisionMap map) {
        int tiles = CollisionMap.WIDTH * CollisionMap.HEIGHT;
        byte[] out = new byte[REACH_FLAGS.size() * tiles];
        for (int i = 0; i < tiles; i++) {
            int x = i % CollisionMap.WIDTH;
            int y = i / CollisionMap.WIDTH;
            for (int bit = 0, d = 0; d < 9; d++) {
                if (d == 4) {
                    continue;
                }
                int nx = x + d % 3 - 1;
                int ny = y + d / 3 - 1;
                if (map.inBounds(nx, ny) && ny / CollisionMap.FLOOR_HEIGHT == y / CollisionMap.FLOOR_HEIGHT) {
                    for (int k = 0; k < REACH_FLAGS.size(); k++) {
                        if (map.checkAdjacentDistance(
                                x,
                                y,
                                nx,
                                ny,
                                REACH_FLAGS.get(k).ignoreProjectileAllowed(),
                                REACH_FLAGS.get(k).wantDiagCheck(),
                                null)) {
                            out[k * tiles + i] |= (byte) (1 << bit);
                        }
                    }
                }
                bit++;
            }
        }
        return out;
    }

    /** {@code world}'s {@code TRAIT_*} bits. */
    public static int traits(WorldProfile world) {
        return Extension.BATCHING.on(world) ? TRAIT_BATCHING : 0;
    }

    /**
     * Every tile's traversal mask as the server boots {@code data}'s world, or with {@code locs} the part of it its
     * static locs put there: {@link CollisionMap#flags} or {@link CollisionMap#objectFlags} without {@link
     * CollisionMap#PROJECTILE_PASS}, the standing generic free doors the map reads open stamped closed, as the server
     * spawns them, a tile of no sector ({@link CollisionMap#inSector}) every {@link CollisionMap#FULL_BLOCK} bit, and
     * the walls the map seals each floor's seam with left out where no loc stands there. Both rest on the landscape,
     * which puts no wall on a seam, and on {@code inSector} reading it exactly.
     *
     * @see <a href="https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/src/com/openrsc/server/model/world/region/TileValue.java#L6">TileValue.traversalMask</a>
     */
    public static byte[] mask(ServerData data, boolean locs) {
        CollisionMap map = data.collisionMap();
        byte[] out = new byte[CollisionMap.WIDTH * CollisionMap.HEIGHT];
        for (int i = 0; i < out.length; i++) {
            int x = i % CollisionMap.WIDTH;
            int y = i / CollisionMap.WIDTH;
            int f = locs ? map.objectFlags(x, y) : map.flags(x, y);
            if (!locs && !map.inSector(x, y)) {
                f |= CollisionMap.FULL_BLOCK;
            }
            if (!locs && y + 1 < CollisionMap.HEIGHT && (y + 1) % CollisionMap.FLOOR_HEIGHT == 0) {
                f &= ~(CollisionMap.WALL_SOUTH & ~map.objectFlags(x, y));
            }
            if (!locs && y > 0 && y % CollisionMap.FLOOR_HEIGHT == 0) {
                f &= ~(CollisionMap.WALL_NORTH & ~map.objectFlags(x, y));
            }
            out[i] = (byte) (f & ~CollisionMap.PROJECTILE_PASS);
        }
        LocStamps.TileMask closed = (x, y, bits) -> out[y * CollisionMap.WIDTH + x] |= (byte) bits;
        StaticLocIndex index = map.staticLocIndex();
        for (int id = 0; id < data.objectDefs().size(); id++) {
            if (!data.objectDefs().isGenericFreeDoor(id)) {
                continue;
            }
            for (int h : index.sceneryWithId(id)) {
                if (index.sceneryStands(h)) {
                    SceneryLocs.Loc l = new SceneryLocs.Loc(
                            id, new SceneryLocs.Pos(index.sceneryX(h), index.sceneryY(h)), index.sceneryDir(h));
                    LocStamps.enumerateScenery(l, data.objectDefs(), true, closed);
                }
            }
        }
        for (int id = 0; id < data.doorDefs().size(); id++) {
            if (!data.doorDefs().isGenericFreeDoor(id)) {
                continue;
            }
            for (int h : index.boundariesWithId(id)) {
                if (index.boundaryStands(h)) {
                    BoundaryLocs.Loc l = new BoundaryLocs.Loc(
                            id, new BoundaryLocs.Pos(index.boundaryX(h), index.boundaryY(h)), index.boundaryDir(h));
                    LocStamps.enumerateBoundary(l, data.doorDefs(), true, closed);
                }
            }
        }
        return out;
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
        o.writeInt(traits);
        o.write(steps);
        o.write(reach);
        o.write(mask);
        o.write(locMask);
        o.writeInt(scenery.size());
        for (SceneryDef d : scenery) {
            o.writeByte(u8(d.width(), "scenery width"));
            o.writeByte(u8(d.height(), "scenery height"));
            o.writeByte(u8(d.type(), "scenery type"));
        }
        o.writeInt(doorTypes.length);
        o.write(doorTypes);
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
            o.writeByte(f.refusesNotes() ? 1 : 0);
        }
        o.writeInt(regions.size());
        for (byte[] r : regions) {
            o.write(r);
        }
        o.writeInt(consumables.size());
        for (Consumable c : consumables) {
            o.writeInt(c.id());
            if (c.id() < 0) {
                o.writeInt(c.item());
                str(o, c.usesKey());
                o.writeInt(c.perItem());
            }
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
            o.writeByte(u8(t.fares().size(), "fare clauses"));
            for (FareClause f : t.fares()) {
                o.writeInt(f.when().length);
                for (int op : f.when()) {
                    o.writeInt(op);
                }
                o.writeInt(f.id());
                o.writeInt(f.count());
            }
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
            engage(o, t.engage());
            o.writeByte(u8(t.wornApart().length / 2, "pairs worn apart"));
            for (int id : t.wornApart()) {
                o.writeInt(id);
            }
        }
        o.writeInt(banks.size());
        for (Bank b : banks) {
            o.writeInt(b.tile().x());
            o.writeInt(b.tile().y());
            o.writeInt(b.chest() == null ? -1 : b.chest().x());
            o.writeInt(b.chest() == null ? -1 : b.chest().y());
            o.writeByte(b.quick() ? 1 : 0);
            o.writeByte(u8(b.staff().size(), "bankers"));
            for (Banker s : b.staff()) {
                o.writeInt(s.index());
                o.writeInt(s.id());
            }
        }
        o.writeInt(refusals.size());
        for (Refusal r : refusals) {
            str(o, r.kindName());
            ints(o, r.banned());
            ints(o, r.noted());
        }
        o.writeInt(items.knife());
        ints(o, items.meleeWeapons());
        ints(o, items.meals());
        o.writeInt(dangerLadder.length);
        for (int t : dangerLadder) {
            o.writeInt(t);
        }
        o.writeInt(danger.size());
        for (Engine.DangerPlane d : danger) {
            o.writeInt(d.x0());
            o.writeInt(d.y0());
            for (int i = 0; i < d.base().length; i++) {
                o.writeByte(d.base()[i]);
                o.writeShort(d.ceiling()[i]);
                o.writeShort(d.exposure()[i]);
            }
        }
        o.flush();
    }

    /** The pairs of items {@code t}'s gate wants worn that displace each other, a pair's ids in turn. */
    static int[] wornApart(openrsc.nav.Transport t, ServerData data) {
        List<Integer> worn = List.copyOf(t.wornGate());
        List<Integer> pairs = new ArrayList<>();
        for (int i = 0; i < worn.size(); i++) {
            for (int j = i + 1; j < worn.size(); j++) {
                int a = worn.get(i);
                int b = worn.get(j);
                if (data.displaces(a, b) || data.displaces(b, a)) {
                    pairs.add(a);
                    pairs.add(b);
                }
            }
        }
        return pairs.stream().mapToInt(Integer::intValue).toArray();
    }

    private static void engage(DataOutputStream o, @Nullable EngageSpec spec) throws IOException {
        if (spec == null) {
            o.writeByte(0);
            return;
        }
        if (spec.action() instanceof EngageSpec.Action.Bespoke b) {
            o.writeByte(1);
            str(o, b.script().name());
            return;
        }
        o.writeByte(2);
        switch (spec.target()) {
            case EngageSpec.Target.Scenery sc -> {
                o.writeByte(0);
                o.writeInt(sc.objectId());
                o.writeInt(sc.x());
                o.writeInt(sc.y());
                o.writeByte(u8(sc.alsoIds().size(), "other scenery ids"));
                for (int id : sc.alsoIds()) {
                    o.writeInt(id);
                }
            }
            case EngageSpec.Target.Boundary b -> {
                o.writeByte(1);
                o.writeInt(b.boundaryId());
                o.writeInt(b.x());
                o.writeInt(b.y());
                o.writeInt(b.dir());
            }
            case EngageSpec.Target.Npcs n -> {
                o.writeByte(2);
                smallInts(o, n.serverIndexes(), "NPC spawns");
                smallInts(o, n.npcIds(), "NPC ids");
            }
            case EngageSpec.Target.Self s -> o.writeByte(3);
        }
        switch (spec.action()) {
            case EngageSpec.Action.Interact i -> {
                o.writeByte(0);
                o.writeByte(i.command());
            }
            case EngageSpec.Action.NpcCommand n -> {
                o.writeByte(1);
                o.writeByte(n.command());
            }
            case EngageSpec.Action.UseItem u -> {
                o.writeByte(2);
                o.writeInt(item(u.selector()));
            }
            case EngageSpec.Action.ItemCommand c -> {
                o.writeByte(3);
                o.writeInt(item(c.selector()));
            }
            case EngageSpec.Action.Cast c -> {
                o.writeByte(4);
                o.writeInt(c.spellId());
            }
            case EngageSpec.Action.Bespoke b -> throw new IllegalStateException("written above");
        }
        o.writeByte(spec.stand().ordinal());
        o.writeByte(spec.awaitsDialog() ? 1 : 0);
        o.writeByte(spec.sequencedDialog() ? 1 : 0);
        o.writeByte(u8(spec.dialog().size(), "menus"));
        for (String[] group : spec.dialog()) {
            o.writeByte(u8(group.length, "keywords"));
            for (String k : group) {
                str(o, k);
            }
        }
    }

    /** The item {@code s} names; -1 for the best cutter. */
    private static int item(EngageSpec.ItemSelector s) {
        return switch (s) {
            case EngageSpec.ItemSelector.Fixed f -> f.itemId();
            case EngageSpec.ItemSelector.BestCutter c -> -1;
        };
    }

    private static void ints(DataOutputStream o, int[] vs) throws IOException {
        o.writeInt(vs.length);
        for (int v : vs) {
            o.writeInt(v);
        }
    }

    private static void smallInts(DataOutputStream o, int[] vs, String what) throws IOException {
        o.writeByte(u8(vs.length, what));
        for (int v : vs) {
            o.writeInt(v);
        }
    }

    private static byte u8(int v, String what) {
        if ((v & ~0xFF) != 0) {
            throw new IllegalArgumentException(what + " " + v + " for a u8");
        }
        return (byte) v;
    }

    private static void str(DataOutputStream o, String s) throws IOException {
        byte[] b = s.getBytes(StandardCharsets.UTF_8);
        o.writeShort(b.length);
        o.write(b);
    }
}
