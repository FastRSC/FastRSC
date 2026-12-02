package fastrsc.web.map;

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
 * The part of a realm's ground floor its home card shows: one of its busiest places, the next every {@link #SHOT_MS},
 * the same for every viewer at the same time; while no one is about, a spot of its land at random each shot ({@link
 * Land}), or its {@link #fallback} without a floor image to tell land from void. The places are found again at each
 * shot from where every player stands then, so a shot never opens on a place its players have left, and a shot's place
 * never moves within it. The places are taken in turn, passing over one within {@link #APART} tiles of the place just
 * shown.
 */
final class RealmShot {

    /** The cards' zoom (web/frontend RealmView.tsx, SPOT_ZOOM): on Leaflet's simple CRS a tile is 2^zoom px. */
    static final double ZOOM = 2.2;
    /**
     * The widest and tallest view a realm's map is drawn in, px: the login page's window (home.css, .lg-page and
     * .lg-window, 1,192 by 520 at the page's widest), wider than any card (a lone card just under the 1,024 px
     * breakpoint, about 975 by 340; side by side, 588 by 440).
     */
    static final int VIEW_WIDTH_PX = 1200;
    static final int VIEW_HEIGHT_PX = 540;
    /** Tiles past the view on every side, so a dot whose tile is just outside still shows its part inside. */
    static final int PAD = 2;
    static final int HALF_WIDTH = (int) Math.ceil(VIEW_WIDTH_PX / 2.0 / Math.pow(2, ZOOM)) + PAD;
    static final int HALF_HEIGHT = (int) Math.ceil(VIEW_HEIGHT_PX / 2.0 / Math.pow(2, ZOOM)) + PAD;
    /** The smallest view, two cards side by side (588 by 440 px), whose land a random spot is judged by too. */
    static final int LEAST_HALF_WIDTH = (int) Math.ceil(588 / 2.0 / Math.pow(2, ZOOM));
    static final int LEAST_HALF_HEIGHT = (int) Math.ceil(440 / 2.0 / Math.pow(2, ZOOM));
    static final long SHOT_MS = 7000;
    static final int CELL = 16;
    static final int MAX_SPOTS = 4;
    static final int APART = 64;
    /** The floor below ground (dungeons, mines), the last. */
    static final int UNDERGROUND = 3;

    /** Where a realm's card looks while no one is about: shares of the ground floor's width and height, as Leaflet lays it. */
    private record Share(double x, double y) {}

    private static final Share OTHER = new Share(0.8, 0.6);
    private static final Share AUTHENTIC = new Share(0.84, 0.62);
    private static final Share COLESLAW = new Share(0.72, 0.58);
    private static final Map<String, Share> VIEWS =
            Map.of("authentic", AUTHENTIC, "radium", AUTHENTIC, "cabbage", COLESLAW, "kimchi", COLESLAW);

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
     * The box of shot {@code shot} (wall-clock ms over {@link #SHOT_MS}) as {@code x0, z0, x1, z1}, both corners in:
     * the place it falls on among those found in {@code at} ({@code x, z} pairs, z absolute), or the fallback.
     */
    synchronized long[] box(long shot, long[] at) {
        if (shot != this.shot) {
            this.shot = shot;
            List<Hotspot> spots = hotspots(at, CollisionMap.FLOOR_HEIGHT, CELL, MAX_SPOTS, APART);
            shown = next(spots, shot, shown);
            long[] wander = shown == null && land != null ? wander(land) : null;
            box = shown != null ? around(shown.x(), shown.z()) : wander != null ? wander : fallback;
        }
        return box.clone();
    }

    /**
     * Shot {@code shot}'s place among {@code spots}: the one its turn falls on, or the next after it that is not within
     * {@link #APART} tiles of the place {@code last} shown; null for none.
     */
    static @Nullable Hotspot next(List<Hotspot> spots, long shot, @Nullable Hotspot last) {
        if (spots.isEmpty()) {
            return null;
        }
        int first = Math.floorMod(shot, spots.size());
        for (int i = 0; i < spots.size(); i++) {
            Hotspot s = spots.get((first + i) % spots.size());
            if (last == null || Math.max(Math.abs(s.x() - last.x()), Math.abs(s.z() - last.z())) >= APART) {
                return s;
            }
        }
        return spots.get(first);
    }

    /**
     * The box around a land tile at random whose view is at least {@link #LAND_SHARE} land, the whole box on the floor;
     * null when {@link #TRIES} tiles find none.
     */
    private long @Nullable [] wander(Land land) {
        for (int i = 0; i < TRIES; i++) {
            long x = random.nextInt(CollisionMap.WIDTH);
            long z = random.nextInt(CollisionMap.FLOOR_HEIGHT);
            long[] box = around(x, z);
            long cx = (box[0] + box[2]) / 2;
            long cz = (box[1] + box[3]) / 2;
            long[] least = {cx - LEAST_HALF_WIDTH, cz - LEAST_HALF_HEIGHT, cx + LEAST_HALF_WIDTH, cz + LEAST_HALF_HEIGHT};
            if (land.at(x, z) && land.share(box) >= LAND_SHARE && land.share(least) >= LAND_SHARE) {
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
     * The box around tile {@code x, z} (z absolute), as wide and tall as the widest view at {@link #ZOOM}: centred on it,
     * or moved in just enough to keep inside its floor where it lies near an edge.
     */
    static long[] around(long x, long z) {
        long base = Math.floorDiv(z, CollisionMap.FLOOR_HEIGHT) * CollisionMap.FLOOR_HEIGHT;
        long cx = Math.clamp(x, HALF_WIDTH, CollisionMap.WIDTH - 1 - HALF_WIDTH);
        long cz = base + Math.clamp(z - base, HALF_HEIGHT, CollisionMap.FLOOR_HEIGHT - 1 - HALF_HEIGHT);
        return new long[] {cx - HALF_WIDTH, cz - HALF_HEIGHT, cx + HALF_WIDTH, cz + HALF_HEIGHT};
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
     * floors folded onto it) or the underground, each place on its own floor:
     * the tiles cut into {@code cell}-tile squares, each scored by its players and its eight neighbours', the best taken
     * first and any within {@code apart} tiles of one taken passed over; at most {@code max}, each centred on its
     * players.
     */
    static List<Hotspot> hotspots(long[] at, int floorHeight, int cell, int max, int apart) {
        Map<Long, long[]> cells = new HashMap<>();
        for (int i = 0; i + 1 < at.length; i += 2) {
            long base = at[i + 1] >= (long) UNDERGROUND * floorHeight ? (long) UNDERGROUND * floorHeight : 0;
            long x = at[i];
            long z = base + at[i + 1] % floorHeight;
            long cx = Math.floorDiv(x, cell);
            long cz = Math.floorDiv(z, cell);
            long[] c = cells.computeIfAbsent(cell(cx, cz), k -> new long[] {cx, cz, 0, 0, 0});
            c[2]++;
            c[3] += x;
            c[4] += z;
        }
        record Scored(long x, long z, int players, long cx, long cz) {}
        List<Scored> scored = new ArrayList<>();
        for (long[] c : cells.values()) {
            long n = 0;
            long sx = 0;
            long sz = 0;
            for (long dx = -1; dx <= 1; dx++) {
                for (long dz = -1; dz <= 1; dz++) {
                    long[] o = cells.get(cell(c[0] + dx, c[1] + dz));
                    if (o != null) {
                        n += o[2];
                        sx += o[3];
                        sz += o[4];
                    }
                }
            }
            scored.add(new Scored(Math.round((double) sx / n), Math.round((double) sz / n), (int) n, c[0], c[1]));
        }
        scored.sort(Comparator.comparingInt((Scored s) -> -s.players())
                .thenComparingLong(Scored::cx)
                .thenComparingLong(Scored::cz));
        List<Hotspot> out = new ArrayList<>();
        for (Scored s : scored) {
            if (out.size() >= max) {
                break;
            }
            if (out.stream().anyMatch(o -> Math.max(Math.abs(o.x() - s.x()), Math.abs(o.z() - s.z())) < apart)) {
                continue;
            }
            out.add(new Hotspot(s.x(), s.z(), s.players()));
        }
        return out;
    }

    private static long cell(long cx, long cz) {
        return cx << 32 ^ (cz & 0xffff_ffffL);
    }
}
