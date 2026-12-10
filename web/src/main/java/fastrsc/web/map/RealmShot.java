package fastrsc.web.map;

import fastrsc.map.PublicScope;
import fastrsc.web.map.card3d.CardCamera;
import java.awt.image.BufferedImage;
import java.io.IOException;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.Comparator;
import java.util.HashMap;
import java.util.List;
import java.util.Map;
import java.util.SplittableRandom;
import javax.imageio.ImageIO;
import openrsc.gamedata.world.CollisionMap;
import org.jspecify.annotations.Nullable;

/**
 * The part of a realm's ground floor its 3D card's crowd is found in ({@link RealmCard3d}): one of its busiest places,
 * the next at each shot, the same for every viewer; while no one is about, a spot of its land at random each shot
 * ({@link Land}), or its {@link #fallback} without a floor image to tell land from void. The places are found again at each
 * shot from where every player stands then, so a shot never opens on a place its players have left, and a shot's place
 * never moves within it. The places are taken in turn, passing over one within {@link #APART} tiles of the place just
 * shown.
 */
final class RealmShot {

    /**
     * Half the box's side, tiles: the ground the card's camera shows at its farthest ({@link CardCamera#MIN_PX_PER_TILE}),
     * its height on the ground at the lowest pitch, 45 degrees; the camera gathers its crowd from within it
     * ({@link CardCamera#CROWD_REACH}).
     */
    static final int HALF = (int) Math.ceil(RealmCard3d.HEIGHT / CardCamera.MIN_PX_PER_TILE / Math.sin(Math.PI / 4) / 2);
    /**
     * Tiles round a place its players are counted in: the radius the camera shows at every angle at its farthest, half
     * its height less the room it keeps above.
     */
    static final int REACH = (int) ((RealmCard3d.HEIGHT / CardCamera.MIN_PX_PER_TILE - CardCamera.HEADROOM_UNITS / 128) / 2);
    static final int MAX_SPOTS = 4;
    static final int APART = 64;
    /** The floor below ground (dungeons, mines), the last. */
    static final int UNDERGROUND = 3;

    /** Where a realm's card looks while no one is about: shares of the ground floor's width and height, west to east mirrored. */
    private record Share(double x, double y) {}

    private static final Share OTHER = new Share(0.8, 0.6);
    private static final Map<String, Share> VIEWS = Map.of("radium", new Share(0.84, 0.62), "kimchi", new Share(0.72, 0.58));

    /** A busy place: its centre tile (z absolute: on the ground floor, or the underground's) and its players. */
    record Hotspot(long x, long z, int players) {}

    /** How much of a random spot's view must be land, and how many spots are tried for one. */
    static final double LAND_SHARE = 0.6;
    static final int TRIES = 64;
    /** Every how many tiles a view's land is sampled. */
    private static final int SAMPLE = 4;

    private final long[] fallback;
    private final @Nullable Land land;
    private final SplittableRandom random;
    private long shot = Long.MIN_VALUE;
    private @Nullable Hotspot shown;
    private long[] box = new long[0];

    RealmShot(String realm) {
        this(realm, null, new SplittableRandom());
    }

    RealmShot(String realm, @Nullable Land land, SplittableRandom random) {
        this.fallback = fallback(realm);
        this.land = land;
        this.random = random;
    }

    /**
     * The box of shot {@code shot} (the card's crowd's number) as {@code x0, z0, x1, z1}, both corners in:
     * the place it falls on among those found in {@code at} ({@code x, z} pairs, z absolute), or the fallback.
     */
    synchronized long[] box(long shot, long[] at) {
        return shot == this.shot ? box.clone() : take(shot, choices(shot, at).getFirst());
    }

    /** A place a shot may show: the busy place it is on, null for a spot of land or the fallback, and its box. */
    record Choice(@Nullable Hotspot spot, long[] box) {}

    /** How many spots of land at random a shot offers after its busy places. */
    static final int WANDERS = 8;

    /**
     * The places shot {@code shot} may show, in the order it would take them, its players at {@code at} as {@link #box}
     * takes them: its busy places from the one its turn falls on, those within {@link #APART} tiles of the place last
     * shown after the rest; then up to {@link #WANDERS} spots of land at random; then the fallback. {@link #take} makes
     * one of them the shot's.
     */
    synchronized List<Choice> choices(long shot, long[] at) {
        List<Hotspot> spots = hotspots(at, CollisionMap.FLOOR_HEIGHT, REACH, MAX_SPOTS, APART);
        List<Choice> apart = new ArrayList<>();
        List<Choice> close = new ArrayList<>();
        int first = spots.isEmpty() ? 0 : Math.floorMod(shot, spots.size());
        for (int i = 0; i < spots.size(); i++) {
            Hotspot s = spots.get((first + i) % spots.size());
            boolean far = shown == null || Math.max(Math.abs(s.x() - shown.x()), Math.abs(s.z() - shown.z())) >= APART;
            (far ? apart : close).add(new Choice(s, around(s.x(), s.z())));
        }
        List<Choice> out = new ArrayList<>(apart);
        out.addAll(close);
        for (int i = 0; land != null && i < WANDERS; i++) {
            long[] w = wander(land);
            if (w != null) {
                out.add(new Choice(null, w));
            }
        }
        out.add(new Choice(null, fallback.clone()));
        return out;
    }

    /** Makes {@code c} shot {@code shot}'s place, held through the shot; the next passes over places near it. */
    synchronized long[] take(long shot, Choice c) {
        this.shot = shot;
        shown = c.spot();
        box = c.box().clone();
        return box.clone();
    }

    /**
     * The box around a land tile at random at least {@link #LAND_SHARE} land, the whole box on the floor,
     * its middle not a tile the public is sent nothing on ({@link PublicScope#hiddenTile});
     * null when {@link #TRIES} tiles find none.
     */
    private long @Nullable [] wander(Land land) {
        for (int i = 0; i < TRIES; i++) {
            long x = random.nextInt(CollisionMap.WIDTH);
            long z = random.nextInt(CollisionMap.FLOOR_HEIGHT);
            long[] box = around(x, z);
            long cx = (box[0] + box[2]) / 2;
            long cz = (box[1] + box[3]) / 2;
            if (land.at(x, z) && !PublicScope.hiddenTile(cx, cz) && land.share(box) >= LAND_SHARE) {
                return box;
            }
        }
        return null;
    }

    /**
     * Which ground-floor tiles are land: those whose centre pixel in the realm's public terrain image differs from the
     * image's commonest colour, the sea and the void around the world.
     */
    static final class Land {

        private final boolean[] land;

        Land(boolean[] land) {
            if (land.length != CollisionMap.WIDTH * CollisionMap.FLOOR_HEIGHT) {
                throw new IllegalArgumentException("a land map is " + CollisionMap.WIDTH + " by " + CollisionMap.FLOOR_HEIGHT);
            }
            this.land = land;
        }

        /**
         * The land of the terrain image at {@code png}, drawn as the 2D map draws it (tile x from the image's right, z
         * from its top, the image's own pixels a tile); null for an image that cannot be read or is not of the floor.
         */
        static @Nullable Land of(Path png) {
            BufferedImage im;
            try {
                im = ImageIO.read(png.toFile());
            } catch (IOException e) {
                return null;
            }
            if (im == null || im.getWidth() % CollisionMap.WIDTH != 0
                    || im.getWidth() / CollisionMap.WIDTH * CollisionMap.FLOOR_HEIGHT != im.getHeight()) {
                return null;
            }
            int px = im.getWidth() / CollisionMap.WIDTH;
            int[] centres = new int[CollisionMap.WIDTH * CollisionMap.FLOOR_HEIGHT];
            Map<Integer, Integer> counts = new HashMap<>();
            for (int z = 0; z < CollisionMap.FLOOR_HEIGHT; z++) {
                for (int x = 0; x < CollisionMap.WIDTH; x++) {
                    int ix = (CollisionMap.WIDTH - 1 - x) * px + px / 2;
                    int iy = z * px + px / 2;
                    int c = im.getRGB(ix, iy);
                    centres[z * CollisionMap.WIDTH + x] = c;
                    counts.merge(c, 1, Integer::sum);
                }
            }
            int sea = counts.entrySet().stream().max(Map.Entry.comparingByValue()).orElseThrow().getKey();
            boolean[] out = new boolean[centres.length];
            for (int i = 0; i < centres.length; i++) {
                out[i] = centres[i] != sea;
            }
            return new Land(out);
        }

        boolean at(long x, long z) {
            return x >= 0 && z >= 0 && x < CollisionMap.WIDTH && z < CollisionMap.FLOOR_HEIGHT
                    && land[(int) (z * CollisionMap.WIDTH + x)];
        }

        /** The share of {@code box}'s tiles that are land, sampled every {@link #SAMPLE} tiles. */
        double share(long[] box) {
            int n = 0;
            int in = 0;
            for (long z = box[1]; z <= box[3]; z += SAMPLE) {
                for (long x = box[0]; x <= box[2]; x += SAMPLE) {
                    n++;
                    if (at(x, z)) {
                        in++;
                    }
                }
            }
            return n == 0 ? 0 : (double) in / n;
        }
    }

    /**
     * The box around tile {@code x, z} (z absolute), {@link #HALF} tiles each way: centred on it, or moved in just enough
     * to keep inside its floor where it lies near an edge.
     */
    static long[] around(long x, long z) {
        long base = Math.floorDiv(z, CollisionMap.FLOOR_HEIGHT) * CollisionMap.FLOOR_HEIGHT;
        long cx = Math.clamp(x, HALF, CollisionMap.WIDTH - 1 - HALF);
        long cz = base + Math.clamp(z - base, HALF, CollisionMap.FLOOR_HEIGHT - 1 - HALF);
        return new long[] {cx - HALF, cz - HALF, cx + HALF, cz + HALF};
    }

    /**
     * The box of the realm's fallback view, its shares turned into a tile as the 2D map places one (live-map-web
     * coords.ts, a tile's centre at {@code lat = z + 0.5}, {@code lng = width - x - 0.5}).
     */
    static long[] fallback(String realm) {
        Share s = VIEWS.getOrDefault(realm, OTHER);
        return around(
                Math.round(CollisionMap.WIDTH * (1 - s.x()) - 0.5), Math.round(CollisionMap.FLOOR_HEIGHT * s.y() - 0.5));
    }

    /**
     * The busiest places of the players at {@code at} ({@code x, z} pairs, z absolute), on the ground floor (the upper
     * floors folded onto it) or the underground, each place on its own floor: each player scored by the players within
     * {@code reach} tiles of it, the best taken first and any whose place is within {@code apart} tiles of one taken
     * passed over; at most {@code max}. A place is the middle of the players within {@code reach} of its player, or
     * where that is a tile the public is sent nothing on, its player's own tile: always among its players, never in the
     * hidden area or the wilderness.
     */
    static List<Hotspot> hotspots(long[] at, int floorHeight, int reach, int max, int apart) {
        int n = at.length / 2;
        long[] xs = new long[n];
        long[] zs = new long[n];
        Map<Long, List<Integer>> cells = new HashMap<>();
        for (int i = 0; i < n; i++) {
            long base = at[2 * i + 1] >= (long) UNDERGROUND * floorHeight ? (long) UNDERGROUND * floorHeight : 0;
            xs[i] = at[2 * i];
            zs[i] = base + at[2 * i + 1] % floorHeight;
            cells.computeIfAbsent(cell(Math.floorDiv(xs[i], reach), Math.floorDiv(zs[i], reach)), k -> new ArrayList<>())
                    .add(i);
        }
        long r2 = (long) reach * reach;
        List<List<Integer>> near = new ArrayList<>(n);
        for (int i = 0; i < n; i++) {
            List<Integer> mine = new ArrayList<>();
            long cx = Math.floorDiv(xs[i], reach);
            long cz = Math.floorDiv(zs[i], reach);
            for (long dx = -1; dx <= 1; dx++) {
                for (long dz = -1; dz <= 1; dz++) {
                    for (int j : cells.getOrDefault(cell(cx + dx, cz + dz), List.of())) {
                        long ex = xs[j] - xs[i];
                        long ez = zs[j] - zs[i];
                        if (ex * ex + ez * ez <= r2) {
                            mine.add(j);
                        }
                    }
                }
            }
            near.add(mine);
        }
        List<Integer> order = new ArrayList<>();
        for (int i = 0; i < n; i++) {
            order.add(i);
        }
        order.sort(Comparator.comparingInt((Integer i) -> -near.get(i).size())
                .thenComparingLong(i -> xs[i])
                .thenComparingLong(i -> zs[i]));
        List<Hotspot> out = new ArrayList<>();
        for (int i : order) {
            if (out.size() >= max) {
                break;
            }
            long sx = 0;
            long sz = 0;
            for (int j : near.get(i)) {
                sx += xs[j];
                sz += zs[j];
            }
            int k = near.get(i).size();
            long x = Math.round((double) sx / k);
            long z = Math.round((double) sz / k);
            if (PublicScope.hiddenTile(x, z)) {
                x = xs[i];
                z = zs[i];
            }
            long px = x;
            long pz = z;
            if (out.stream().anyMatch(o -> Math.max(Math.abs(o.x() - px), Math.abs(o.z() - pz)) < apart)) {
                continue;
            }
            out.add(new Hotspot(x, z, k));
        }
        return out;
    }

    private static long cell(long cx, long cz) {
        return cx << 32 ^ (cz & 0xffff_ffffL);
    }
}
