import java.util.List;
import openrsc.gamedata.ServerConf;
import openrsc.gamedata.ServerData;
import openrsc.gamedata.WorldProfile;
import openrsc.gamedata.data.Location;
import openrsc.gamedata.defs.BoundaryLocs;
import openrsc.gamedata.defs.SceneryLocs;
import openrsc.gamedata.geometry.Dest;
import openrsc.gamedata.geometry.Point;
import openrsc.gamedata.geometry.Rect;
import openrsc.gamedata.geometry.Targetable;
import openrsc.gamedata.landscape.LandscapeSource;
import openrsc.gamedata.world.CollisionMap;
import openrsc.gamedata.world.LocalOverlay;
import openrsc.gamedata.world.Overlays;

/**
 * Writes {@code collision_map.txt}, the vectors of game-data's {@code tests/collision_map.rs}: the authentic world's
 * collision map and server data as rsc-map-renderer's game-data answers them, one tab-separated line per query family
 * (its answers' count, its true answers' and an FNV-1a 64 hash over them in a fixed order), one per spell and one per
 * {@code Location}. {@code java -cp <game-data's classes and its dependencies> CollisionMapVectors.java >
 * collision_map.txt}, from inside the checkout, so that {@code ServerConf.resolve} finds the conf tree.
 */
public final class CollisionMapVectors {

    static final class Fnv {
        long h = 0xcbf29ce484222325L;
        int n;
        int trues;

        void add(int v) {
            for (int i = 0; i < 4; i++) {
                h ^= (v >>> (8 * i)) & 0xFF;
                h *= 0x100000001b3L;
            }
            n++;
        }

        void bool(boolean b) {
            add(b ? 1 : 0);
            trues += b ? 1 : 0;
        }

        void points(List<Point> ps) {
            add(ps.size());
            for (Point p : ps) {
                add(p.x());
                add(p.y());
            }
        }

        String line(String name) {
            return name + "\t" + n + "\t" + trues + "\t" + Long.toUnsignedString(h, 16);
        }
    }

    record Target(int id, int x, int z, Kind kind, int dir) implements Targetable {}

    /** Walls and blocks on a deterministic scatter, live in every other chunk. */
    record Scatter(int salt) implements LocalOverlay {
        @Override
        public int flags(int x, int y) {
            int h = (x * 31 + y * 17 + salt) % 13;
            return switch (h) {
                case 0 -> CollisionMap.WALL_NORTH;
                case 1 -> CollisionMap.WALL_EAST | CollisionMap.WALL_SOUTH;
                case 2 -> CollisionMap.FULL_BLOCK_C;
                case 3 -> CollisionMap.FULL_BLOCK_A;
                case 4 -> CollisionMap.PROJECTILE_PASS;
                default -> 0;
            };
        }

        @Override
        public boolean isLive(int x, int y) {
            return (((x >> 3) + (y >> 3)) & 1) == 0;
        }
    }

    static final LocalOverlay A = new Scatter(0);
    static final LocalOverlay B = new Scatter(5);
    static final Overlays AB = new Overlays() {
        @Override
        public LocalOverlay walkOverlay() {
            return A;
        }

        @Override
        public LocalOverlay losOverlay() {
            return B;
        }
    };
    static final CollisionMap.TileOccupancy MOB = (x, y) -> (x * 7 + y * 3) % 5 == 0;

    static final int[][] REGIONS = {
        {100, 620, 160, 680}, {80, 480, 160, 540}, {280, 520, 340, 580}, {100, 1400, 150, 1450}, {200, 3300, 250, 3350},
        {-1, -1, 8, 8}, {CollisionMap.WIDTH - 8, CollisionMap.HEIGHT - 8, CollisionMap.WIDTH, CollisionMap.HEIGHT},
        {300, 935, 330, 955}
    };

    static boolean inRegions(int x, int y) {
        for (int[] r : REGIONS) {
            if (x >= r[0] && x <= r[2] && y >= r[1] && y <= r[3]) {
                return true;
            }
        }
        return false;
    }

    public static void main(String[] args) throws Exception {
        ServerConf conf = ServerConf.resolve();
        WorldProfile world = WorldProfile.authentic();
        ServerData data;
        try (LandscapeSource landscape = world.openLandscape(conf)) {
            data = ServerData.load(conf, world, landscape);
        }
        CollisionMap map = data.collisionMap();
        StringBuilder out = new StringBuilder();

        Fnv components = new Fnv();
        Fnv steps = new Fnv();
        byte[] st = map.staticSteps();
        for (int y = 0; y < CollisionMap.HEIGHT; y++) {
            for (int x = 0; x < CollisionMap.WIDTH; x++) {
                components.add(map.componentId(x, y));
                steps.add(st[y * CollisionMap.WIDTH + x] & 0xFF);
            }
        }
        out.append("component_count\t").append(map.componentCount()).append('\n');
        out.append(components.line("component_id")).append('\n');
        out.append(steps.line("static_steps")).append('\n');

        Fnv flags = new Fnv(), canStep = new Fnv(), adjacent = new Fnv(), reachMob = new Fnv(), path = new Fnv();
        Fnv distance = new Fnv(), reachScenery = new Fnv(), misc = new Fnv(), around = new Fnv(), range = new Fnv();
        Fnv mobTargets = new Fnv(), closestMob = new Fnv();
        for (int[] r : REGIONS) {
            for (int y = r[1]; y <= r[3]; y++) {
                for (int x = r[0]; x <= r[2]; x++) {
                    flags.add(map.flags(x, y, A));
                    flags.add(map.flags(x, y, null));
                    flags.bool(map.fullyBlocked(x, y, B));
                    flags.bool(map.fullyBlocked(x, y, AB));
                    flags.bool(map.projectileAllowed(x, y));
                    for (int dy = -1; dy <= 1; dy++) {
                        for (int dx = -1; dx <= 1; dx++) {
                            canStep.bool(map.canStep(x, y, x + dx, y + dy));
                            canStep.bool(map.canStep(x, y, x + dx, y + dy, A));
                            canStep.bool(map.canStep(x, y, x + dx, y + dy, A, MOB));
                            canStep.bool(map.canStep(x, y, x + dx, y + dy, AB, MOB));
                            canStep.bool(map.canStep(x, y, x + dx, y + dy, Overlays.NONE));
                            adjacent.bool(map.checkAdjacent(x, y, x + dx, y + dy));
                            adjacent.bool(map.checkAdjacent(x, y, x + dx, y + dy, B, MOB));
                            for (int f = 0; f < 4; f++) {
                                distance.bool(
                                        map.checkAdjacentDistance(x, y, x + dx, y + dy, (f & 1) != 0, (f & 2) != 0, A));
                            }
                        }
                    }
                    for (int dy = -2; dy <= 2; dy++) {
                        for (int dx = -2; dx <= 2; dx++) {
                            reachMob.bool(map.canReachMob(x, y, x + dx, y + dy, B));
                            reachMob.bool(map.canReachMob(x, y, x + dx, y + dy, AB));
                            reachMob.bool(map.reachesMobInPlace(x, y, x + dx, y + dy, A));
                        }
                    }
                    path.bool(map.checkPath(x, y, x + 3, y - 2, A));
                    path.bool(map.checkPath(x, y, x - 4, y + 4, (LocalOverlay) null));
                    path.bool(map.checkPath(x, y, x, y, B));
                    path.bool(map.checkPath(x, y, x + 1, y + 5, AB));
                    reachScenery.bool(map.canReachScenery(x, y, x + 1, x + 2, y - 1, y, A));
                    reachScenery.bool(map.canReachScenery(x, y, x + 1, x + 1, y + 1, y + 1, null));
                    reachScenery.bool(map.canReachScenery(x, y, x - 1, x, y - 2, y - 1, B));
                    reachScenery.bool(map.canReachScenery(x, y, x + 2, x + 1, y, y, null));
                    misc.bool(map.withinTradeRange(x, y, x + 3, y + 2, A));
                    misc.bool(map.canTakeGroundItem(x, y, x, y + 1, A));
                    misc.bool(map.canTakeGroundItem(x, y, x + 1, y + 1, null));
                    misc.bool(map.canTakeGroundItem(x, y, x, y, B));
                    misc.bool(map.canReachPlayer(x, y, x + 2, y + 1, A));
                    misc.bool(map.canReachPlayer(x, y, x - 3, y - 3, null));
                    misc.bool(map.resolvesFrom(x, y, x + 3, y + 3, 4, A));
                    misc.bool(map.resolvesFrom(x, y, x - 2, y + 1, 4, AB));
                    misc.bool(CollisionMap.sameServerRegion(x, y, x + 5, y - 7));
                    misc.bool(CollisionMap.atBoundary(x, y, x + 1, y, (x + y) & 3));
                    if ((x + y) % 3 == 0) {
                        for (int w = 1; w <= 2; w++) {
                            for (int h = 1; h <= 2; h++) {
                                Rect rect = Rect.of(x, y, x + w - 1, y + h - 1);
                                around.points(map.engageTilesAround(rect, Overlays.NONE));
                                around.points(map.engageTilesAround(rect, A));
                                Dest ring = map.blockedGoalRing(rect, Overlays.NONE);
                                around.add(ring == null ? 0 : ring == rect ? 1 : 2);
                                if (ring instanceof Dest.AnyOf any) {
                                    around.add(any.options().size());
                                }
                            }
                        }
                    }
                    if ((x * 3 + y) % 9 == 0) {
                        range.points(map.rangeTiles(x, y, 4, A));
                        range.points(map.rangeTiles(x, y, 2, Overlays.NONE));
                    }
                    if ((x + 2 * y) % 7 == 0) {
                        for (Targetable.Kind kind : new Targetable.Kind[] {
                            Targetable.Kind.NPC, Targetable.Kind.PLAYER, Targetable.Kind.PLAYER_TRADE,
                            Targetable.Kind.PLAYER_USE, Targetable.Kind.GROUND, Targetable.Kind.NPC_SPAWN
                        }) {
                            Target t = new Target(0, x, y, kind, 0);
                            mobTargets.points(map.engageTiles(t, A));
                            mobTargets.points(map.engageTiles(t, Overlays.NONE));
                            mobTargets.bool(map.canEngage(x + 1, y, t, AB));
                            Point c = map.closestEngageTile(x + 5, y - 3, t, Overlays.NONE);
                            closestMob.add(c == null ? Integer.MIN_VALUE : c.x());
                            closestMob.add(c == null ? Integer.MIN_VALUE : c.y());
                            c = map.closestEngageTile(x - 4, y + 2, t, AB);
                            closestMob.add(c == null ? Integer.MIN_VALUE : c.x());
                            closestMob.add(c == null ? Integer.MIN_VALUE : c.y());
                        }
                    }
                }
            }
        }
        for (Fnv f : new Fnv[] {flags, canStep, adjacent, reachMob, path, distance, reachScenery, misc, around, range,
            mobTargets, closestMob}) {
            if (f.n == 0) {
                throw new IllegalStateException();
            }
        }
        out.append(flags.line("flags")).append('\n');
        out.append(canStep.line("can_step")).append('\n');
        out.append(adjacent.line("check_adjacent")).append('\n');
        out.append(reachMob.line("reach_mob")).append('\n');
        out.append(path.line("check_path")).append('\n');
        out.append(distance.line("check_adjacent_distance")).append('\n');
        out.append(reachScenery.line("can_reach_scenery")).append('\n');
        out.append(misc.line("misc")).append('\n');
        out.append(around.line("engage_tiles_around")).append('\n');
        out.append(range.line("range_tiles")).append('\n');
        out.append(mobTargets.line("mob_targets")).append('\n');
        out.append(closestMob.line("closest_mob")).append('\n');

        Fnv scenery = new Fnv();
        for (SceneryLocs.Loc l : data.sceneryLocs()) {
            int x = l.pos().x(), y = l.pos().y();
            if (!inRegions(x, y) && !(l.id() >= 1190 && l.id() <= 1232)) {
                continue;
            }
            Target t = new Target(l.id(), x, y, Targetable.Kind.SCENERY, l.direction());
            scenery.add(l.id());
            scenery.points(map.engageTiles(t, (LocalOverlay) null));
            scenery.points(map.engageTiles(t, AB));
            for (int dy = -4; dy <= 4; dy++) {
                for (int dx = -4; dx <= 4; dx++) {
                    scenery.bool(map.atScenery(x + dx, y + dy, l.id(), x, y, l.direction(), A));
                }
            }
            Point c = map.closestEngageTile(x + 4, y + 3, t, Overlays.NONE);
            scenery.add(c == null ? Integer.MIN_VALUE : c.x());
            scenery.add(c == null ? Integer.MIN_VALUE : c.y());
        }
        out.append(scenery.line("scenery_targets")).append('\n');

        Fnv boundary = new Fnv();
        for (BoundaryLocs.Loc l : data.boundaryLocs()) {
            int x = l.pos().x(), y = l.pos().y();
            if (!inRegions(x, y)) {
                continue;
            }
            Target t = new Target(l.id(), x, y, Targetable.Kind.BOUNDARY, l.direction());
            boundary.points(map.engageTiles(t, A));
            Point c = map.closestEngageTile(x - 3, y + 3, t, AB);
            boundary.add(c == null ? Integer.MIN_VALUE : c.x());
            boundary.add(c == null ? Integer.MIN_VALUE : c.y());
        }
        out.append(boundary.line("boundary_targets")).append('\n');

        Fnv items = new Fnv();
        for (int a = -2; a < 1300; a++) {
            items.bool(data.isStackable(a));
            items.bool(data.ridesAsStack(a));
            items.bool(data.ridesAsNotes(a));
            items.add(data.healFor(a));
            items.bool(data.item(a) == null);
            for (int b = -2; b < 1300; b += 1) {
                if (data.displaces(a, b)) {
                    items.add(a);
                    items.add(b);
                }
            }
        }
        out.append(items.line("items")).append('\n');

        Fnv npcs = new Fnv();
        for (ServerData.NpcSpawn s : data.npcSpawns()) {
            for (int shift = -2; shift <= 2; shift++) {
                ServerData.NpcSpawn got = data.npcSpawnOf(s.serverIndex() + shift, s.id(), s.startX(), s.startZ());
                npcs.add(got == null ? -1 : got.serverIndex());
                got = data.npcSpawnOf(s.serverIndex() + shift, s.id(), s.maxX() + 1, s.minZ());
                npcs.add(got == null ? -1 : got.serverIndex());
            }
        }
        for (int id = -2; id < 900; id++) {
            for (int i : data.npcServerIndicesOf(id)) {
                npcs.add(i);
            }
            npcs.bool(data.npc(id) == null);
        }
        out.append(npcs.line("npcs")).append('\n');

        for (int i = -1; i < 60; i++) {
            var sp = data.spell(i);
            if (sp != null) {
                out.append("spell\t").append(i).append('\t').append(sp.id()).append('\t').append(sp.name())
                        .append('\t').append(sp.requiredLevel()).append('\n');
            }
        }

        for (Location l : Location.values()) {
            out.append("location\t").append(l.name()).append('\t').append(l.label()).append('\t').append(l.kind)
                    .append('\t').append(l.x()).append('\t').append(l.z()).append('\t').append(l.area())
                    .append('\t').append(l.bankArea()).append('\t').append(l.chest()).append('\t')
                    .append(l.existsIn(data)).append('\t').append(java.util.Arrays.toString(l.staffIds(data)))
                    .append('\t').append(java.util.Arrays.toString(l.npcIds())).append('\t')
                    .append(java.util.Arrays.toString(l.npcIndexes())).append('\t').append(l.isScenery())
                    .append('\n');
        }
        System.out.print(out);
    }
}
