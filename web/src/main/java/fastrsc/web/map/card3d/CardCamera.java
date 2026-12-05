package fastrsc.web.map.card3d;

import java.util.ArrayList;
import java.util.HashMap;
import java.util.List;
import java.util.Map;

/**
 * Where a card looks: at the point {@code x, z} (tiles as the 3D map's URL names them, z on floor {@code floor}) {@code
 * y} engine units up, {@code zoom} tiles high at the card's height, from any {@link CardAngle}. The map's own camera
 * looks at the ground's level 0 (World3DView, adoptShared): this one at the crowd's own ground, so a crowd on a hill
 * stays in the middle at every angle.
 */
public record CardCamera(double x, double z, int floor, double y, double zoom) {

    static final int FLOOR_HEIGHT = 944;
    /** How fine a card draws the ground, pixels a tile across: sprites readable at the least, a crowd's few in view at the most. */
    static final double MIN_PX_PER_TILE = 14;
    static final double MAX_PX_PER_TILE = 40;
    /** Tiles round a crowd's busiest part it is judged by, and the share of it at each edge left out as strays. */
    static final int CROWD_REACH = 24;
    static final double STRAYS = 0.1;
    /** Tiles of ground kept round the crowd; and above it, the height of a sprite standing on its far edge (sprites face the camera). */
    static final double MARGIN = 3;
    static final double HEADROOM_UNITS = 2 * 128;

    /** The look point's place on {@code angle}'s image plane: U, V (engine units). */
    double[] uv(CardAngle angle, int botXTiles) {
        double x3 = botXTiles * 128.0 - x * 128;
        double z3 = z * 128;
        return new double[] {
            x3 * angle.cosYaw() - z3 * angle.sinYaw(),
            -x3 * angle.sinPitch() * angle.sinYaw() + y * angle.cosPitch() - z3 * angle.sinPitch() * angle.cosYaw()
        };
    }

    /**
     * The 3D map's own camera for this view at {@code angle}: the point on the ground's level 0 it looks at, {@code x,
     * z} tiles as its URL names them, and its zoom, for a view {@code h} px high of the same pixels as a card {@code
     * cardH} px high.
     */
    public double[] mapView(CardAngle angle, int cardH, int h) {
        // Back along the view to Y 0: x3, z3 move by y / sin(pitch) * cos(pitch) toward the camera's foot.
        double t = y / angle.sinPitch() * angle.cosPitch() / 128;
        return new double[] {x + t * angle.sinYaw(), z - t * angle.cosYaw(), zoom * h / cardH};
    }

    /**
     * The camera on a crowd ({@code players}, {@code x, z} pairs floor-local, of floor {@code floor}), its busiest part
     * the tiles within {@link #CROWD_REACH} of {@code cx, cz} or, with none there, of its busiest 8-tile square: centred
     * on it, standing at {@code standY} there, as close as shows all but its strays at every one of {@code angles}, for a
     * card {@code w} by {@code h} px, between {@link #MIN_PX_PER_TILE} and {@link #MAX_PX_PER_TILE}. With no one, at
     * {@code cx, cz} at the farthest.
     */
    public static CardCamera ofCrowd(long[] players, int floor, double cx, double cz, List<CardAngle> angles, int w, int h,
            StandHeight standY) {
        List<long[]> in = new ArrayList<>();
        for (int i = 0; i + 1 < players.length; i += 2) {
            in.add(new long[] {players[i], players[i + 1]});
        }
        if (in.isEmpty()) {
            return new CardCamera(cx, cz, floor, standY.at((int) Math.floor(cx), (int) Math.floor(cz)), h / MIN_PX_PER_TILE);
        }
        List<long[]> crowd = around(in, cx, cz);
        if (crowd.isEmpty()) {
            Map<Long, int[]> cells = new HashMap<>();
            for (long[] p : in) {
                cells.computeIfAbsent((p[0] >> 3) << 32 | (p[1] >> 3), k -> new int[1])[0]++;
            }
            long best = 0;
            int most = -1;
            for (long k : cells.keySet()) {
                int n = 0;
                for (int dx = -1; dx <= 1; dx++) {
                    for (int dz = -1; dz <= 1; dz++) {
                        int[] c = cells.get(((k >> 32) + dx) << 32 | ((k & 0xffffffffL) + dz));
                        n += c == null ? 0 : c[0];
                    }
                }
                if (n > most || (n == most && k < best)) {
                    most = n;
                    best = k;
                }
            }
            crowd = around(in, (best >> 32) * 8 + 4, (best & 0xffffffffL) * 8 + 4);
        }
        double[] xs = crowd.stream().mapToDouble(p -> p[0]).sorted().toArray();
        double[] zs = crowd.stream().mapToDouble(p -> p[1]).sorted().toArray();
        double x0 = quantile(xs, STRAYS) - MARGIN;
        double x1 = quantile(xs, 1 - STRAYS) + 1 + MARGIN;
        double z0 = quantile(zs, STRAYS) - MARGIN;
        double z1 = quantile(zs, 1 - STRAYS) + 1 + MARGIN;
        double mx = (x0 + x1) / 2;
        double mz = (z0 + z1) / 2;
        // The view's height in tiles: the box's corners round its middle at each angle, the tallest or the widest at
        // the card's shape, with room above for the sprites.
        double zoom = 0;
        for (CardAngle a : angles) {
            double halfU = 0;
            double halfV = 0;
            for (double[] c : new double[][] {{x0, z0}, {x1, z0}, {x0, z1}, {x1, z1}}) {
                double dx = -(c[0] - mx);
                double dz = c[1] - mz;
                halfU = Math.max(halfU, Math.abs(dx * a.cosYaw() - dz * a.sinYaw()));
                halfV = Math.max(halfV, Math.abs(-dx * a.sinPitch() * a.sinYaw() - dz * a.sinPitch() * a.cosYaw()));
            }
            zoom = Math.max(zoom, Math.max(2 * halfV + HEADROOM_UNITS / 128, 2 * halfU * h / w));
        }
        zoom = Math.clamp(zoom, h / MAX_PX_PER_TILE, h / MIN_PX_PER_TILE);
        return new CardCamera(mx, mz, floor, standY.at((int) Math.floor(mx), (int) Math.floor(mz)), zoom);
    }

    /** The height things stand at on a tile of the camera's floor. */
    @FunctionalInterface
    public interface StandHeight {
        double at(int x, int z);
    }

    private static List<long[]> around(List<long[]> in, double cx, double cz) {
        List<long[]> out = new ArrayList<>();
        for (long[] p : in) {
            if (Math.abs(p[0] - cx) <= CROWD_REACH && Math.abs(p[1] - cz) <= CROWD_REACH) {
                out.add(p);
            }
        }
        return out;
    }

    private static double quantile(double[] sorted, double q) {
        if (sorted.length == 0) {
            return 0;
        }
        return sorted[Math.clamp(Math.round(q * (sorted.length - 1)), 0, sorted.length - 1)];
    }
}
