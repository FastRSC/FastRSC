package fastrsc.load;

import fastrsc.world.WorldImage;
import fastrsc.world.defs.Definitions;
import fastrsc.world.defs.FishDef;
import fastrsc.world.defs.FishingDef;
import fastrsc.world.defs.MiningDef;
import fastrsc.world.defs.NpcDef;
import fastrsc.world.defs.SceneryDef;
import fastrsc.world.defs.WoodcuttingDef;
import fastrsc.world.spawn.NpcLoc;
import fastrsc.world.spawn.SceneryLoc;
import java.util.ArrayList;
import java.util.Comparator;
import java.util.HashMap;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Locale;
import java.util.Map;
import java.util.Set;

/**
 * Where each activity happens, read once from a realm's world image: the rocks, trees, fishing spots, stalls, NPC camps,
 * pickpocket marks and talkers of the ground floor outside the wilderness, gathered into sites of a 16-tile cell; each
 * site's nearest reachable bank and the route there and back; the banks as towns, and the routes between neighbouring
 * towns. Clients only read it.
 */
final class Atlas {

    enum Kind { MINE, CHOP, FISH, STALL, PICKPOCKET, FIGHT, TALK, TOWN }

    /** A target: a scenery tile (with the command that works it and the level it needs), or an NPC id. */
    record Target(int tile, int id, int command, int level) {}

    /**
     * A site: where its players stand, what they work, the bank they use (null: they drop what they gather) and its
     * routes, and its rank by distance to a bank (0 nearest), which crowding weights.
     */
    record Site(Kind kind, String name, int start, List<Target> targets, int bankTile, int[] toBank, int[] fromBank, int rank) {}

    final WorldImage image;
    final Grid grid;
    final Map<Kind, List<Site>> sites = new LinkedHashMap<>();
    /** Bankers' NPC ids. */
    final Set<Integer> bankers = new java.util.HashSet<>();
    /** Towns (the banks) and their neighbours' routes: {@code routes.get(i).get(j)} from town i to j. */
    final List<Site> towns = new ArrayList<>();
    final List<Map<Integer, int[]>> routes = new ArrayList<>();
    /** The townsfolk's spawn tiles: where the idle crowd stands, as before. */
    final List<Integer> homes = new ArrayList<>();

    private static final int CELL = 16;

    /** NPCs whose dialogue is a menu or two and stays where it is (no travel, no fight). */
    private static final Set<String> TALKERS = Set.of("man", "woman", "hans", "shopkeeper", "shop assistant", "bartender",
            "barmaid", "cook", "doric", "romeo", "juliet", "apothecary", "gertrude", "aggie", "baraek", "horvik", "lowe", "zaff",
            "thessalia", "bob", "gerrant", "wydin", "betty", "brian", "louie legs", "ranael", "harry", "arhein", "gaius",
            "dommik", "zeke", "peksa", "thurgo", "wayne", "herquin", "rommik", "grum", "jiminua", "frincos", "jakut",
            "fishing tutor", "father aereck", "guide", "monk", "drunken man", "tramp", "valaine", "scavvo", "hickton");

    /** Pickpocketing's level per mark (Thieving.java's {@code Pickpocket}), by name. */
    private static final Map<String, Integer> MARKS = Map.ofEntries(Map.entry("man", 1), Map.entry("woman", 1),
            Map.entry("farmer", 10), Map.entry("warrior", 25), Map.entry("warrior woman", 25), Map.entry("workman", 25),
            Map.entry("rogue", 32), Map.entry("guard", 40), Map.entry("knight", 55), Map.entry("watchman", 65),
            Map.entry("paladin", 70), Map.entry("hero", 80));

    Atlas(WorldImage image) {
        this.image = image;
        this.grid = new Grid(image.landscape());
        Definitions defs = image.definitions();
        for (int i = 0; i < defs.npcs().size(); i++) {
            NpcDef d = defs.npcs().get(i);
            if (d != null && d.name() != null && d.name().toLowerCase(Locale.ROOT).contains("banker")) {
                bankers.add(i);
            }
        }
        List<int[]> bankTiles = new ArrayList<>();
        for (NpcLoc n : image.spawns().npcs()) {
            if (usable(n.startX(), n.startY()) && bankers.contains(n.id())) {
                bankTiles.add(new int[] {n.startX(), n.startY()});
            }
            if (usable(n.startX(), n.startY()) && (n.id() == 11 || bankers.contains(n.id()))) {
                int t = grid.nearestStandable(n.startX(), n.startY(), 2);
                if (t >= 0) {
                    homes.add(t);
                }
            }
        }
        buildTowns(bankTiles);
        Map<Kind, Map<Long, List<Target>>> cells = new LinkedHashMap<>();
        for (SceneryLoc s : image.spawns().scenery()) {
            if (s.type() != 0 || !usable(s.x(), s.y())) {
                continue;
            }
            SceneryDef d = s.id() >= 0 && s.id() < defs.gameObjects().size() ? defs.gameObjects().get(s.id()) : null;
            MiningDef mine = defs.objectMining().get(s.id());
            WoodcuttingDef wood = defs.objectWoodcutting().get(s.id());
            List<FishingDef> fish = defs.objectFishing().get(s.id());
            int tile = Grid.pack(s.x(), s.y());
            if (mine != null && mine.oreId() > 0) {
                add(cells, Kind.MINE, tile, new Target(tile, s.id(), 1, mine.requiredLvl()));
            } else if (wood != null) {
                add(cells, Kind.CHOP, tile, new Target(tile, s.id(), 1, wood.requiredLevel()));
            } else if (fish != null) {
                for (int c = 0; c < fish.size() && c < 2; c++) {
                    int level = Integer.MAX_VALUE;
                    for (FishDef f : fish.get(c).defs()) {
                        level = Math.min(level, f.requiredLevel());
                    }
                    add(cells, Kind.FISH, tile, new Target(tile, s.id(), c + 1, level));
                }
            } else if (d != null && d.name() != null && d.name().toLowerCase(Locale.ROOT).contains("stall")
                    && !d.name().equalsIgnoreCase("empty stall")) {
                int c = "steal from".equalsIgnoreCase(d.command1()) ? 1 : "steal from".equalsIgnoreCase(d.command2()) ? 2 : 0;
                if (c > 0) {
                    add(cells, Kind.STALL, tile, new Target(tile, s.id(), c, 5));
                }
            }
        }
        for (NpcLoc n : image.spawns().npcs()) {
            if (!usable(n.startX(), n.startY()) || n.id() < 0 || n.id() >= defs.npcs().size()) {
                continue;
            }
            NpcDef d = defs.npcs().get(n.id());
            String name = d.name() == null ? "" : d.name().toLowerCase(Locale.ROOT);
            int tile = Grid.pack(n.startX(), n.startY());
            int pick = "pickpocket".equalsIgnoreCase(d.command1()) ? 1 : "pickpocket".equalsIgnoreCase(d.command2()) ? 2 : 0;
            if (pick > 0) {
                add(cells, Kind.PICKPOCKET, tile, new Target(tile, n.id(), pick, MARKS.getOrDefault(name, 50)));
            }
            if (d.attackable() && d.combatLevel() >= 2 && d.combatLevel() <= 40 && d.hits() >= 3 && !bankers.contains(n.id())) {
                add(cells, Kind.FIGHT, tile, new Target(tile, n.id(), 0, d.combatLevel()));
            }
            if (TALKERS.contains(name)) {
                add(cells, Kind.TALK, tile, new Target(tile, n.id(), 0, 1));
            }
        }
        for (var e : cells.entrySet()) {
            List<Site> out = new ArrayList<>();
            for (var cell : e.getValue().entrySet()) {
                Site s = site(e.getKey(), cell.getKey(), cell.getValue());
                if (s != null) {
                    out.add(s);
                }
            }
            sites.put(e.getKey(), rank(out));
        }
        sites.put(Kind.TOWN, towns);
    }

    /** The ground floor outside the wilderness (NpcAi.wildernessLevel). */
    static boolean usable(int x, int y) {
        return y > 0 && y < Grid.H && x > 0 && x < Grid.W && fastrsc.server.npc.NpcAi.wildernessLevel(x, y) == 0;
    }

    private static void add(Map<Kind, Map<Long, List<Target>>> cells, Kind k, int tile, Target t) {
        long key = (long) (Grid.x(tile) / CELL) << 32 | Grid.y(tile) / CELL;
        cells.computeIfAbsent(k, x -> new LinkedHashMap<>()).computeIfAbsent(key, x -> new ArrayList<>()).add(t);
    }

    /**
     * A cell's site: its start beside the first target it can reach, the targets reachable from there within 40 steps,
     * and the nearest bank within 160 steps. Fewer than {@code min} reachable targets make no site.
     */
    private Site site(Kind kind, long key, List<Target> targets) {
        int min = switch (kind) {
            case MINE, CHOP, FIGHT -> 2;
            default -> 1;
        };
        boolean npc = kind == Kind.PICKPOCKET || kind == Kind.FIGHT || kind == Kind.TALK;
        int start = -1;
        for (Target t : targets) {
            start = npc ? grid.nearestStandable(Grid.x(t.tile()), Grid.y(t.tile()), 2) : beside(t.tile());
            if (start >= 0) {
                break;
            }
        }
        if (start < 0) {
            return null;
        }
        grid.flood(start, 40);
        List<Target> reachable = new ArrayList<>();
        for (Target t : targets) {
            int tx = Grid.x(t.tile());
            int ty = Grid.y(t.tile());
            boolean ok = false;
            for (int dy = -1; dy <= 1 && !ok; dy++) {
                for (int dx = -1; dx <= 1 && !ok; dx++) {
                    if (grid.inside(tx + dx, ty + dy) && grid.reached(Grid.pack(tx + dx, ty + dy)) >= 0) {
                        ok = true;
                    }
                }
            }
            if (ok) {
                reachable.add(t);
            }
        }
        if (reachable.size() < min) {
            return null;
        }
        int[] path = bankPath(start);
        int bank = path == null ? -1 : path[path.length - 1];
        int[] to = path == null ? null : grid.waypoints(path);
        int[] back = path == null ? null : grid.waypoints(Grid.reversed(path));
        String name = kind.name().toLowerCase(Locale.ROOT) + "@" + (key >> 32) * CELL + "," + (key & 0xFFFFFFFFL) * CELL;
        return new Site(kind, name, start, List.copyOf(reachable), bank, to, back, path == null ? Integer.MAX_VALUE : path.length);
    }

    /** A standable tile next to a scenery tile. */
    private int beside(int tile) {
        int x = Grid.x(tile);
        int y = Grid.y(tile);
        int[][] order = {{0, 1}, {0, -1}, {1, 0}, {-1, 0}, {1, 1}, {-1, -1}, {1, -1}, {-1, 1}};
        for (int[] o : order) {
            if (grid.standable(x + o[0], y + o[1])) {
                return Grid.pack(x + o[0], y + o[1]);
            }
        }
        return -1;
    }

    private final List<int[]> bankStands = new ArrayList<>();

    /**
     * The path to the nearest tile next to a banker's spawn with no wall between, 160 steps at most: a talk reaches a
     * banker only from next to it (WalkToMobAction's radius 1, checkAdjacentDistance on the walls).
     */
    private int[] bankPath(int start) {
        if (bankStands.isEmpty()) {
            return null;
        }
        return grid.path(start, t -> {
            int tx = Grid.x(t);
            int ty = Grid.y(t);
            for (int[] b : bankStands) {
                if (Math.abs(b[0] - tx) <= 1 && Math.abs(b[1] - ty) <= 1 && (b[0] != tx || b[1] != ty) && grid.canStep(tx, ty, b[0], b[1])) {
                    return true;
                }
            }
            return false;
        }, 160);
    }

    /**
     * The towns: one per cell of bankers, standing where its bankers can be talked to; each town's routes to the towns
     * it reaches within 400 steps, its four nearest by path.
     */
    private void buildTowns(List<int[]> bankTiles) {
        bankStands.addAll(bankTiles);
        Map<Long, List<int[]>> byCell = new LinkedHashMap<>();
        for (int[] b : bankTiles) {
            byCell.computeIfAbsent((long) (b[0] / CELL) << 32 | b[1] / CELL, k -> new ArrayList<>()).add(b);
        }
        for (var e : byCell.entrySet()) {
            int[] b = e.getValue().getFirst();
            int stand = -1;
            // In front of the counter: a standable tile two from the banker that a flood from it can reach.
            for (int r = 1; r <= 3 && stand < 0; r++) {
                for (int dy = -r; dy <= r && stand < 0; dy++) {
                    for (int dx = -r; dx <= r && stand < 0; dx++) {
                        if (Math.max(Math.abs(dx), Math.abs(dy)) == r && grid.standable(b[0] + dx, b[1] + dy) && r >= 2) {
                            stand = Grid.pack(b[0] + dx, b[1] + dy);
                        }
                    }
                }
            }
            if (stand < 0) {
                continue;
            }
            towns.add(new Site(Kind.TOWN, "bank@" + b[0] + "," + b[1], stand,
                    List.of(new Target(Grid.pack(b[0], b[1]), 0, 0, 1)), stand, new int[] {stand}, new int[] {stand}, 0));
        }
        for (Site t : towns) {
            grid.flood(t.start(), 400);
            List<int[]> reach = new ArrayList<>();
            for (int j = 0; j < towns.size(); j++) {
                int d = grid.reached(towns.get(j).start());
                if (towns.get(j) != t && d > 0) {
                    reach.add(new int[] {j, d});
                }
            }
            reach.sort(Comparator.comparingInt(a -> a[1]));
            Map<Integer, int[]> out = new HashMap<>();
            for (int k = 0; k < Math.min(4, reach.size()); k++) {
                int j = reach.get(k)[0];
                out.put(j, grid.waypoints(grid.traceTo(towns.get(j).start())));
            }
            routes.add(out);
        }
    }

    /** Sites in rank order, nearest a bank first, ties by name. */
    private static List<Site> rank(List<Site> in) {
        List<Site> s = new ArrayList<>(in);
        s.sort(Comparator.comparingInt(Site::rank).thenComparing(Site::name));
        List<Site> out = new ArrayList<>();
        for (int i = 0; i < s.size(); i++) {
            Site x = s.get(i);
            out.add(new Site(x.kind(), x.name(), x.start(), x.targets(), x.bankTile(), x.toBank(), x.fromBank(), i));
        }
        return List.copyOf(out);
    }

    String summary() {
        StringBuilder b = new StringBuilder();
        for (var e : sites.entrySet()) {
            int banked = 0;
            int targets = 0;
            for (Site s : e.getValue()) {
                if (s.toBank() != null) {
                    banked++;
                }
                targets += s.targets().size();
            }
            b.append(e.getKey()).append(": ").append(e.getValue().size()).append(" sites, ").append(targets).append(" targets, ")
                    .append(banked).append(" with a bank\n");
        }
        int edges = 0;
        for (var r : routes) {
            edges += r.size();
        }
        b.append("towns ").append(towns.size()).append(", routes ").append(edges).append(", homes ").append(homes.size()).append('\n');
        return b.toString();
    }
}
