package openrsc.nav.engine;

import java.util.List;
import java.util.TreeSet;
import java.util.concurrent.ConcurrentHashMap;
import java.util.function.IntFunction;
import openrsc.bot.api.eligibility.AccountFacts;
import openrsc.gamedata.ServerData;
import openrsc.gamedata.data.NpcId;
import openrsc.gamedata.defs.NpcDef;
import openrsc.gamedata.geometry.Point;
import openrsc.gamedata.world.CollisionMap;
import openrsc.gamedata.world.Overlays;
import openrsc.nav.walk.Berth;

/**
 * Where aggressive NPCs make walking costly, for every bot at once: three values per tile, built
 * once from the static spawns of attackable, aggressive NPCs.
 *
 * <ul>
 *   <li>The base, on the tiles a spawn would pick a target on from its box ({@link #stamp}): {@link #PEAK} times the NPC's {@link #threatWeight} on its spawn tile, fading with
 *       distance to nothing just past the tiles it stamps. The most of overlapping spawns, capped at
 *       {@link #TILE_CAP}.
 *   <li>The ceiling: the highest aggression threshold, {@code 2 * npcLevel + 1}, among the spawns
 *       that stamped the tile. A bot whose combat level is below it is charged the base; at or above
 *       it, nothing.
 *   <li>The exposure, on every tile a spawn may pick a target on once another player has drawn it
 *       out of its box ({@link #stampExposure}): the highest threshold among those spawns, or {@link
 *       #ANY_LEVEL} where one would attack any level there. It says who is exposed, never who is
 *       charged.
 * </ul>
 *
 * <p>The distinct thresholds make the rung ladder ({@link #rungOf}).
 *
 * @see <a href="https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/src/com/openrsc/server/model/entity/npc/NpcBehavior.java#L380-L382">NpcBehavior.aggressiveCheck</a>
 */
final class DangerMap {

    /**
     * How far outside its box an NPC still picks a target, in tiles.
     *
     * @see <a href="https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/src/com/openrsc/server/model/entity/npc/NpcBehavior.java#L387-L388">NpcBehavior.canAggro</a>
     */
    static final int AGGRO_BOUNDS = 4;

    static final int PEAK = 24;
    static final int TILE_CAP = PEAK * 3;
    static final double THREAT_REF = 40.0;
    static final double THREAT_MIN = 0.25;
    static final double THREAT_MAX = 2.0;
    /**
     * A cluster's {@link DangerField#clusterPenalty} is its charged tiles' sum over this, at most
     * {@link #CLUSTER_CAP}.
     */
    static final int CLUSTER_DIVISOR = 4;

    static final int CLUSTER_CAP = 400;

    final short[][] baseByCluster;
    final short[][] ceilByCluster;
    final short[][] exposureByCluster;
    final int[] ladder;
    private final boolean any;

    /** Per cluster, the distinct ceilings of its charged tiles, ascending; null where it has none. */
    private final int[][] ceilingsByCluster;

    /** Per cluster, the highest exposure of its tiles. */
    private final int[] maxExposure;

    private final boolean anyExposure;

    /** Danger-aware intra matrices by {@code cluster << 32 | view}: a cache of what the planes make, not data. */
    private final ConcurrentHashMap<Long, int[][]> viewMatrices = new ConcurrentHashMap<>();

    private DangerMap(short[][] base, short[][] ceil, short[][] exposure, int[] ladder, boolean any) {
        this.baseByCluster = base;
        this.ceilByCluster = ceil;
        this.exposureByCluster = exposure;
        this.ladder = ladder;
        this.any = any;
        this.ceilingsByCluster = new int[base.length][];
        this.maxExposure = new int[base.length];
        boolean exposed = false;
        for (int c = 0; c < base.length; c++) {
            if (exposure[c] != null) {
                for (short e : exposure[c]) {
                    maxExposure[c] = Math.max(maxExposure[c], e & 0xFFFF);
                }
                exposed |= maxExposure[c] > 0;
            }
            if (base[c] == null) {
                continue;
            }
            TreeSet<Integer> distinct = new TreeSet<>();
            for (int i = 0; i < base[c].length; i++) {
                if (base[c][i] > 0) {
                    distinct.add((int) ceil[c][i]);
                }
            }
            ceilingsByCluster[c] = distinct.stream().mapToInt(Integer::intValue).toArray();
        }
        this.anyExposure = exposed;
    }

    /**
     * How many of cluster {@code c}'s ceilings a bot at combat level {@code gateCl} has reached. Two
     * levels with the same view are charged exactly the same tiles of {@code c}, so what is built per
     * cluster keys on the view rather than the rung.
     */
    int viewOf(int c, int gateCl) {
        int[] ceilings = ceilingsByCluster[c];
        if (ceilings == null) {
            return 0;
        }
        int lo = 0;
        int hi = ceilings.length;
        while (lo < hi) {
            int mid = (lo + hi) >>> 1;
            if (ceilings[mid] <= gateCl) {
                lo = mid + 1;
            } else {
                hi = mid;
            }
        }
        return lo;
    }

    /** {@code field}'s danger-aware matrices for {@code c}, {@code {weights, times}}, built once per view. */
    int[][] viewMatrices(ClusterGraph graph, DangerField field, int c) {
        long key = (long) c << 32 | (field.viewSignature(c) & 0xFFFFFFFFL);
        return viewMatrices.computeIfAbsent(key, k -> {
            int n = graph.clusterNodeCount(c);
            int[] times = new int[n * n];
            int[] weights = graph.computeDangerAwareMatrix(c, field, times);
            return new int[][] {weights, times};
        });
    }

    /** The map of {@code spawns}, which may be null for none. */
    static DangerMap build(List<ServerData.NpcSpawn> spawns, IntFunction<NpcDef> defs, CollisionMap map) {
        int total = ClusterGeometry.TOTAL_CLUSTERS;
        short[][] base = new short[total][];
        short[][] ceil = new short[total][];
        short[][] exposure = new short[total][];
        TreeSet<Integer> ceilings = new TreeSet<>();
        boolean any = false;
        if (spawns != null) {
            for (ServerData.NpcSpawn s : spawns) {
                NpcDef def = defs.apply(s.id());
                if (def == null || !def.attackable() || !def.aggressive() || draynorManorSkeleton(s)) {
                    continue;
                }
                int threshold = def.combatLevel() * 2 + 1;
                if (stamp(base, ceil, s, def.combatLevel(), threshold, Berth.aggroRadius(def), map)) {
                    any = true;
                }
                stampExposure(exposure, s, threshold);
                ceilings.add(threshold);
            }
        }
        int[] ladder = ceilings.stream().mapToInt(Integer::intValue).toArray();
        return new DangerMap(base, ceil, exposure, ladder, any);
    }

    /**
     * The skeletons of Draynor Manor's cellar, which the server never lets pick a target.
     *
     * @see <a href="https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/src/com/openrsc/server/model/entity/npc/NpcBehavior.java#L47-L49">NpcBehavior.NpcBehavior</a>
     * @see <a href="https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/src/com/openrsc/server/model/entity/npc/NpcBehavior.java#L106">NpcBehavior.handleRoam</a>
     */
    private static boolean draynorManorSkeleton(ServerData.NpcSpawn s) {
        return s.id() == NpcId.SKELETON_LVL21.id()
                && s.startX() >= 208
                && s.startX() <= 211
                && s.startZ() >= 545
                && s.startZ() <= 546;
    }

    boolean any() {
        return any;
    }

    /** How many thresholds lie at or below {@code combatLevel}: every level on one rung sees the same tiles charged. */
    int rungOf(int combatLevel) {
        int lo = 0, hi = ladder.length;
        while (lo < hi) {
            int mid = (lo + hi) >>> 1;
            if (ladder[mid] <= combatLevel) {
                lo = mid + 1;
            } else {
                hi = mid;
            }
        }
        return lo;
    }

    /** A combat level on {@code rung}. */
    int representativeCl(int rung) {
        return rung == 0 ? 0 : ladder[rung - 1];
    }

    /** Cluster {@code c}'s base at local row-major index {@code idx}, before any gate; 0 where it has none. */
    int rawBaseAt(int c, int idx) {
        short[] a = baseByCluster[c];
        return a == null ? 0 : a[idx];
    }

    /** As {@link #rawBaseAt}, the ceiling. */
    int ceilingAt(int c, int idx) {
        short[] a = ceilByCluster[c];
        return a == null ? 0 : a[idx];
    }

    /** As {@link #rawBaseAt}, the exposure: 0 for none, {@link #ANY_LEVEL} for any level. */
    int exposureAt(int c, int idx) {
        short[] a = exposureByCluster[c];
        return a == null ? 0 : a[idx] & 0xFFFF;
    }

    /** Cluster {@code c}'s exposure by local index, or null where it has none. */
    short[] exposureCells(int c) {
        return exposureByCluster[c];
    }

    /** Whether any tile exposes any level of bot. */
    boolean anyExposure() {
        return anyExposure;
    }

    boolean clusterHasDanger(int c) {
        return baseByCluster[c] != null;
    }

    /** Whether a tile of cluster {@code c} exposes a bot at combat level {@code gateCl} ({@link #exposesAt}). */
    boolean exposesIn(int c, int gateCl) {
        return maxExposure[c] > gateCl;
    }

    /** Whether the tile of cluster {@code c} at local index {@code idx} exposes a bot at combat level {@code gateCl}. */
    boolean exposesAt(int c, int idx, int gateCl) {
        return exposureAt(c, idx) > gateCl;
    }

    /** Cluster {@code c}'s base by local index, or null where it has no danger. */
    short[] baseCells(int c) {
        return baseByCluster[c];
    }

    /** Cluster {@code c}'s ceilings by local index, or null where it has no danger. */
    short[] ceilCells(int c) {
        return ceilByCluster[c];
    }

    int clusterCount() {
        return baseByCluster.length;
    }

    /**
     * Stamps spawn {@code s} on the tiles it would pick a target on: those within {@code radius}
     * (Chebyshev) of a tile of its box it can stand on and inside the box grown by {@link
     * #AGGRO_BOUNDS}, that it reaches from that tile, or for a radius past one step walks to inside the
     * grown box. Whether it stamped any.
     *
     * @see <a href="https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/src/com/openrsc/server/model/entity/npc/NpcBehavior.java#L111">NpcBehavior.handleRoam</a>
     * @see <a href="https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/src/com/openrsc/server/model/entity/npc/NpcBehavior.java#L387-L388">NpcBehavior.canAggro</a>
     * @see <a href="https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/src/com/openrsc/server/model/entity/Entity.java#L62">Entity.withinRange</a>
     */
    private static boolean stamp(
            short[][] base,
            short[][] ceil,
            ServerData.NpcSpawn s,
            int npcCl,
            int threshold,
            int radius,
            CollisionMap map) {
        int cs = ClusterGeometry.CLUSTER_SIZE;
        double w = threatWeight(npcCl);
        int spawnX = s.startX(), spawnZ = s.startZ();
        int minX = s.minX(), minZ = s.minZ(), maxX = s.maxX(), maxZ = s.maxZ();
        int out = Math.min(radius, AGGRO_BOUNDS);
        int roamReach = Math.max(Math.max(maxX - spawnX, spawnX - minX), Math.max(maxZ - spawnZ, spawnZ - minZ));
        int reach = roamReach + out;
        boolean[] standable = reachableInBox(map, s, spawnX, spawnZ);
        int wx0 = minX - out, wz0 = minZ - out;
        int winW = maxX - minX + 1 + 2 * out, winH = maxZ - minZ + 1 + 2 * out;
        boolean[] walked =
                standable == null || radius <= 1 ? null : walkedFrom(map, s, standable, wx0, wz0, winW, winH);
        boolean any = false;
        for (int x = wx0; x < wx0 + winW; x++) {
            for (int z = wz0; z < wz0 + winH; z++) {
                int dSpawn = Point.chebyshev(x, z, spawnX, spawnZ);
                if (dSpawn > reach) {
                    continue;
                }
                // The fade never takes a tile the server would pick a target on to nothing.
                int add = Math.max(1, (int) Math.round(PEAK * w * (reach + 1 - dSpawn) / (double) (reach + 1)));
                boolean walkedTo = walked != null && walked[(z - wz0) * winW + (x - wx0)];
                if (standable != null && !threatenedFrom(standable, s, x, z, radius, walkedTo, map)) {
                    continue;
                }
                int c = ClusterGeometry.clusterOf(x, z);
                if (c < 0 || c >= base.length) {
                    continue;
                }
                int lx = x - ClusterGeometry.minX(c);
                int ly = z - ClusterGeometry.minY(c);
                if (lx < 0 || ly < 0 || lx >= cs || ly >= cs) {
                    continue;
                }
                if (base[c] == null) {
                    base[c] = new short[cs * cs];
                    ceil[c] = new short[cs * cs];
                }
                int idx = ly * cs + lx;
                base[c][idx] = (short) Math.min(TILE_CAP, Math.max(base[c][idx], add));
                ceil[c][idx] = (short) Math.max(ceil[c][idx], Math.min(Short.MAX_VALUE, threshold));
                any = true;
            }
        }
        return any;
    }

    /**
     * The tiles of the window ({@code wx0}, {@code wz0}, {@code winW} by {@code winH}) the spawn walks
     * to from a tile of its box it can stand on, without leaving the window.
     */
    private static boolean[] walkedFrom(
            CollisionMap map, ServerData.NpcSpawn s, boolean[] standable, int wx0, int wz0, int winW, int winH) {
        int boxW = s.maxX() - s.minX() + 1;
        boolean[] seen = new boolean[winW * winH];
        int[] queue = new int[winW * winH];
        int tail = 0;
        for (int i = 0; i < standable.length; i++) {
            if (standable[i]) {
                int at = (s.minZ() + i / boxW - wz0) * winW + (s.minX() + i % boxW - wx0);
                seen[at] = true;
                queue[tail++] = at;
            }
        }
        for (int head = 0; head < tail; head++) {
            int cx = wx0 + queue[head] % winW, cz = wz0 + queue[head] / winW;
            for (int dz = -1; dz <= 1; dz++) {
                for (int dx = -1; dx <= 1; dx++) {
                    int nx = cx + dx, nz = cz + dz;
                    if ((dx == 0 && dz == 0) || nx < wx0 || nz < wz0 || nx >= wx0 + winW || nz >= wz0 + winH) {
                        continue;
                    }
                    int n = (nz - wz0) * winW + (nx - wx0);
                    if (!seen[n] && map.canStep(cx, cz, nx, nz, Overlays.NONE)) {
                        seen[n] = true;
                        queue[tail++] = n;
                    }
                }
            }
        }
        return seen;
    }

    private static boolean[] reachableInBox(CollisionMap map, ServerData.NpcSpawn s, int spawnX, int spawnZ) {
        if (map == null) {
            return null;
        }
        int minX = s.minX(), minZ = s.minZ(), maxX = s.maxX(), maxZ = s.maxZ();
        if (spawnX < minX || spawnX > maxX || spawnZ < minZ || spawnZ > maxZ || map.componentId(spawnX, spawnZ) == 0) {
            return null;
        }
        int boxW = maxX - minX + 1, boxH = maxZ - minZ + 1;
        boolean[] seen = new boolean[boxW * boxH];
        int[] queue = new int[boxW * boxH];
        int head = 0, tail = 0;
        int seed = (spawnZ - minZ) * boxW + (spawnX - minX);
        seen[seed] = true;
        queue[tail++] = seed;
        while (head < tail) {
            int cur = queue[head++];
            int cx = minX + (cur % boxW);
            int cz = minZ + (cur / boxW);
            for (int dz = -1; dz <= 1; dz++) {
                for (int dx = -1; dx <= 1; dx++) {
                    if (dx == 0 && dz == 0) {
                        continue;
                    }
                    int nx = cx + dx, nz = cz + dz;
                    if (nx < minX || nx > maxX || nz < minZ || nz > maxZ) {
                        continue;
                    }
                    int nIdx = (nz - minZ) * boxW + (nx - minX);
                    if (seen[nIdx] || !map.canStep(cx, cz, nx, nz, Overlays.NONE)) {
                        continue;
                    }
                    seen[nIdx] = true;
                    queue[tail++] = nIdx;
                }
            }
        }
        return seen;
    }

    /**
     * Whether the spawn would pick a target on tile {@code (x, z)} from a tile of its box it can stand
     * on within {@code radius}. Within one step it must reach the tile from there; farther, {@code
     * walkedTo} says it walks there.
     */
    private static boolean threatenedFrom(
            boolean[] standable, ServerData.NpcSpawn s, int x, int z, int radius, boolean walkedTo, CollisionMap map) {
        int minX = s.minX(), minZ = s.minZ(), maxX = s.maxX(), maxZ = s.maxZ();
        int boxW = maxX - minX + 1;
        for (int rz = Math.max(minZ, z - radius); rz <= Math.min(maxZ, z + radius); rz++) {
            for (int rx = Math.max(minX, x - radius); rx <= Math.min(maxX, x + radius); rx++) {
                if (!standable[(rz - minZ) * boxW + (rx - minX)]) {
                    continue;
                }
                boolean reaches = (Point.chebyshev(rx, rz, x, z) <= 1 && map.canReachMob(rx, rz, x, z, Overlays.NONE))
                        || walkedTo;
                if (reaches) {
                    return true;
                }
            }
        }
        return false;
    }

    /** The exposure of a tile where an aggressor would pick a bot of any level. */
    static final int ANY_LEVEL = 0xFFFF;

    /**
     * Stamps spawn {@code s}'s exposure on every tile of its box grown by {@link #AGGRO_BOUNDS}: an
     * NPC another player drew out of its box picks a target anywhere it chases within those bounds.
     * The tile takes {@code threshold}, or {@link #ANY_LEVEL} where the grown box reaches into the
     * wilderness and the tile lies in it.
     *
     * @see <a href="https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/src/com/openrsc/server/model/entity/npc/NpcBehavior.java#L380-L382">NpcBehavior.aggressiveCheck</a>
     * @see <a href="https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/src/com/openrsc/server/model/entity/npc/NpcBehavior.java#L387-L388">NpcBehavior.canAggro</a>
     */
    private static void stampExposure(short[][] exposure, ServerData.NpcSpawn s, int threshold) {
        int cs = ClusterGeometry.CLUSTER_SIZE;
        int x0 = s.minX() - AGGRO_BOUNDS, x1 = s.maxX() + AGGRO_BOUNDS;
        int z0 = s.minZ() - AGGRO_BOUNDS, z1 = s.maxZ() + AGGRO_BOUNDS;
        boolean wild = false;
        for (int z = z0; z <= z1 && !wild; z++) {
            for (int x = x0; x <= x1 && !wild; x++) {
                wild = AccountFacts.wildernessLevel(x, z) > 0;
            }
        }
        for (int z = z0; z <= z1; z++) {
            for (int x = x0; x <= x1; x++) {
                int c = ClusterGeometry.clusterOf(x, z);
                if (c < 0 || c >= exposure.length) {
                    continue;
                }
                int lx = x - ClusterGeometry.minX(c);
                int ly = z - ClusterGeometry.minY(c);
                if (lx < 0 || ly < 0 || lx >= cs || ly >= cs) {
                    continue;
                }
                if (exposure[c] == null) {
                    exposure[c] = new short[cs * cs];
                }
                int idx = ly * cs + lx;
                int v = wild && AccountFacts.wildernessLevel(x, z) > 0 ? ANY_LEVEL : Math.min(threshold, ANY_LEVEL - 1);
                exposure[c][idx] = (short) Math.max(exposure[c][idx] & 0xFFFF, v);
            }
        }
    }

    /**
     * An NPC's weight against the others: its combat level over {@link #THREAT_REF}, clamped to
     * {@link #THREAT_MIN} and {@link #THREAT_MAX}. The bot's level enters only through the ceiling.
     */
    static double threatWeight(int npcCombatLevel) {
        return Math.max(THREAT_MIN, Math.min(THREAT_MAX, npcCombatLevel / THREAT_REF));
    }
}
