package openrsc.maprender.bake;

import java.awt.image.BufferedImage;
import java.io.ByteArrayOutputStream;
import java.io.IOException;
import java.nio.ByteBuffer;
import java.nio.ByteOrder;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.List;
import java.util.function.Consumer;
import java.util.function.IntFunction;
import javax.imageio.ImageIO;
import openrsc.bot.render.WorldRenderer;
import openrsc.gamedata.defs.SceneryLocs;
import openrsc.gamedata.geometry.HiddenArea;
import openrsc.gamedata.landscape.LandscapeSource;
import orsc.graphics.three.MeshExporter;
import orsc.graphics.three.RSModel;
import orsc.graphics.three.RegionExporter;

/**
 * What the 3D world draws at each spot of an area, floor by floor, as heights: the ground, and the lowest and highest
 * point of the walls and placed scenery standing over it. The viewer's clouds fade into it, so that what stands in a
 * sheet of cloud shows through it, and a sheet passes under a tree's crown.
 *
 * <p>Baked as {@code occluders.json}, which says where the field lies, and {@code occluders/f<floor>.bin} per floor,
 * gzipped. The field is a grid of {@link #RES} texels to a tile: texel {@code (i, j)} sits at tile {@code x0 + i / RES},
 * floor row {@code z0 + j / RES}, at a tile's centre on whole numbers (as the viewer places a tile), and holds, of what
 * is drawn within half a texel of it, the ground's height there, the lowest point of anything standing and its highest
 * (both the ground's where nothing stands), in engine units up from 0 (128 to a tile). A {@code .bin} holds three
 * planes of {@code width} times {@code height} little-endian u16s, ground, lowest and highest, each row by row of
 * {@code j}.
 */
public final class OccluderField {

    /** Texels to a tile. */
    public static final int RES = 2;

    /** Tiles past the area the field reaches, for the clouds that spill over its edge. */
    public static final int MARGIN = 10;

    private static final int FLOORS = 4;
    private static final int WIN_MIN = 24;
    private static final int WIN_MAX = 72;
    private static final int TILE = 128;
    /** Points sampled along a triangle's edge per texel. */
    private static final int EDGE_STEPS = 2;

    /** Points sampled across a triangle per texel, each way. */
    private static final int SUB = 2;

    /** Points sampled across a see-through texture's triangle per texel, each way: fine enough for its holes. */
    private static final int SUB_SEE_THROUGH = 4;

    /** Where the field lies, as {@code occluders.json} says, and its floors. */
    public record Layout(int res, double x0, double z0, int width, int height, List<Integer> floors) {}

    private final int x0;
    private final int z0;
    private final int width;
    private final int height;
    private final Floor[] floors = new Floor[FLOORS];

    /** One floor's texels: the ground, and the lowest and highest point standing, infinite while none is. */
    private static final class Floor {
        final float[] ground;
        final float[] low;
        final float[] high;

        Floor(int texels) {
            ground = new float[texels];
            low = new float[texels];
            high = new float[texels];
            Arrays.fill(low, Float.POSITIVE_INFINITY);
            Arrays.fill(high, Float.NEGATIVE_INFINITY);
        }
    }

    /** A field over the tiles {@code area} names and {@link #MARGIN} past its edges, empty until {@link #bake}. */
    public OccluderField(HiddenArea.Tiles area) {
        this.x0 = area.x0() - MARGIN;
        this.z0 = area.z0() - MARGIN;
        this.width = (area.x1() - area.x0() + 2 * MARGIN) * RES + 1;
        this.height = (area.z1() - area.z0() + 2 * MARGIN) * RES + 1;
        for (int f = 0; f < FLOORS; f++) {
            floors[f] = new Floor(width * height);
        }
    }

    /**
     * Fills the field from {@code r}'s loads of every sector the field reaches on each floor that has any, with
     * {@code scenery} placed. {@code provider} must serve {@code r}, and is left serving every wall. {@code textures}
     * gives each texture's image by number ({@link #readTextures}), null for none, to leave out what it does not draw.
     */
    public void bake(
            WorldRenderer r,
            LandscapeSectorProvider provider,
            LandscapeSource landscape,
            List<SceneryLocs.Loc> scenery,
            IntFunction<BufferedImage> textures,
            Consumer<String> log) {
        provider.setStripping(false);
        int loads = 0;
        for (int plane = 0; plane < FLOORS; plane++) {
            for (int a = sectorFrom(x0, 49); a <= sectorTo(x0 + (width - 1) / RES, 49); a++) {
                for (int b = sectorFrom(z0, 38); b <= sectorTo(z0 + (height - 1) / RES, 38); b++) {
                    if (plane != 0 && !hasSectors(landscape, plane, a, b)) {
                        continue;
                    }
                    try {
                        r.loadRegion(a * 48 + 23, b * 48 + 23, plane);
                    } catch (RuntimeException e) {
                        log.accept("occluders: p" + plane + " " + a + "," + b + " load failed: " + e);
                        continue;
                    }
                    cell(r, plane, (a - 49) * 48, (b - 38) * 48, scenery, textures);
                    loads++;
                }
            }
        }
        log.accept(
                "occluders: " + width + " by " + height + " texels on " + FLOORS + " floors from " + loads + " loads");
    }

    /** The first sector whose load's window reaches tile {@code from}; {@code base} its sector offset (49 x, 38 z). */
    private static int sectorFrom(int from, int base) {
        return Math.floorDiv(from - WIN_MAX + 1, 48) + base;
    }

    private static int sectorTo(int to, int base) {
        return Math.floorDiv(to - WIN_MIN, 48) + base;
    }

    private static boolean hasSectors(LandscapeSource landscape, int plane, int a, int b) {
        for (int dx = -1; dx <= 0; dx++) {
            for (int dy = -1; dy <= 0; dy++) {
                if (landscape.exists(plane, a + dx, b + dy)) {
                    return true;
                }
            }
        }
        return false;
    }

    /** What the load at {@code loadX, loadZ} (its first tile) builds in its window, local tiles 24 to 71. */
    private void cell(
            WorldRenderer r,
            int plane,
            int loadX,
            int loadZ,
            List<SceneryLocs.Loc> scenery,
            IntFunction<BufferedImage> textures) {
        Floor f = floors[plane];
        int winX0 = loadX + WIN_MIN;
        int winZ0 = loadZ + WIN_MIN;
        // The ground under each texel whose centre lies in the window.
        for (int j = 0; j < height; j++) {
            double tz = z0 + (double) j / RES;
            if (tz + 0.5 < winZ0 || tz + 0.5 >= winZ0 + (WIN_MAX - WIN_MIN)) {
                continue;
            }
            for (int i = 0; i < width; i++) {
                double tx = x0 + (double) i / RES;
                if (tx + 0.5 < winX0 || tx + 0.5 >= winX0 + (WIN_MAX - WIN_MIN)) {
                    continue;
                }
                int ex = (int) Math.round((tx + 0.5 - loadX) * TILE);
                int ez = (int) Math.round((tz + 0.5 - loadZ) * TILE);
                f.ground[j * width + i] = r.elevation(ex, ez);
            }
        }
        // The floor's walls, every boundary among them; not its roofs, which the view leaves off unless asked.
        MeshExporter walls = new MeshExporter();
        walls.setWindow(WIN_MIN * TILE, WIN_MIN * TILE, WIN_MAX * TILE, WIN_MAX * TILE);
        RegionExporter.exportWalls(r.world(), walls, plane);
        triangles(f, walls, loadX + WIN_MIN, loadZ + WIN_MIN, textures);
        for (SceneryLocs.Loc loc : scenery) {
            int y = loc.pos().y();
            if (y / 944 != plane) {
                continue;
            }
            int lx = loc.pos().x() - loadX;
            int lz = (y % 944) - loadZ;
            if (lx < WIN_MIN || lx >= WIN_MAX || lz < WIN_MIN || lz >= WIN_MAX) {
                continue;
            }
            RSModel m = r.placeObjectClient(loc.id(), lx, lz, loc.direction());
            if (m == null) {
                continue;
            }
            MeshExporter placed = new MeshExporter();
            RegionExporter.exportPlaced(m, placed);
            r.removeModel(m);
            triangles(f, placed, loadX, loadZ, textures);
        }
    }

    /**
     * Raises the field under every triangle {@code ex} holds, its positions in engine units from tile {@code ox, oz}:
     * where a textured one's texture is see-through, not at all, as the view discards those pixels.
     */
    private void triangles(Floor f, MeshExporter ex, int ox, int oz, IntFunction<BufferedImage> textures) {
        double[] u = new double[3];
        double[] v = new double[3];
        double[] h = new double[3];
        double[] tu = new double[3];
        double[] tv = new double[3];
        for (MeshExporter.Group g : ex.groups()) {
            BufferedImage tex = g.texture >= 0 ? textures.apply(g.texture) : null;
            List<float[]> ps = g.positions;
            for (int t = 0; t + 2 < ps.size(); t += 3) {
                for (int k = 0; k < 3; k++) {
                    float[] p = ps.get(t + k);
                    // Texel units, a texel's centre on whole numbers; the engine's y grows downward.
                    u[k] = ((ox + p[0] / TILE) - 0.5 - x0) * RES;
                    v[k] = ((oz + p[2] / TILE) - 0.5 - z0) * RES;
                    h[k] = -p[1];
                    if (tex != null) {
                        tu[k] = g.uvs.get(t + k)[0];
                        tv[k] = g.uvs.get(t + k)[1];
                    }
                }
                triangle(f, u, v, h, tex, tu, tv);
            }
        }
    }

    private void triangle(Floor f, double[] u, double[] v, double[] h, BufferedImage tex, double[] tu, double[] tv) {
        for (int k = 0; k < 3; k++) {
            int n = (k + 1) % 3;
            int steps = (int) Math.ceil(Math.hypot(u[n] - u[k], v[n] - v[k]) * EDGE_STEPS) + 1;
            for (int s = 0; s <= steps; s++) {
                double w = (double) s / steps;
                if (tex == null || opaque(tex, tu[k] + (tu[n] - tu[k]) * w, tv[k] + (tv[n] - tv[k]) * w)) {
                    raise(f, u[k] + (u[n] - u[k]) * w, v[k] + (v[n] - v[k]) * w, h[k] + (h[n] - h[k]) * w);
                }
            }
        }
        double den = (v[1] - v[2]) * (u[0] - u[2]) + (u[2] - u[1]) * (v[0] - v[2]);
        if (Math.abs(den) < 1e-9) {
            return;
        }
        int sub = tex == null ? SUB : SUB_SEE_THROUGH;
        int i0 = (int) Math.floor(Math.min(u[0], Math.min(u[1], u[2])));
        int i1 = (int) Math.ceil(Math.max(u[0], Math.max(u[1], u[2])));
        int j0 = (int) Math.floor(Math.min(v[0], Math.min(v[1], v[2])));
        int j1 = (int) Math.ceil(Math.max(v[0], Math.max(v[1], v[2])));
        for (int j = j0; j <= j1; j++) {
            for (int i = i0; i <= i1; i++) {
                for (int sj = 0; sj < sub; sj++) {
                    for (int si = 0; si < sub; si++) {
                        double pu = i - 0.5 + (si + 0.5) / sub;
                        double pv = j - 0.5 + (sj + 0.5) / sub;
                        double b0 = ((v[1] - v[2]) * (pu - u[2]) + (u[2] - u[1]) * (pv - v[2])) / den;
                        double b1 = ((v[2] - v[0]) * (pu - u[2]) + (u[0] - u[2]) * (pv - v[2])) / den;
                        double b2 = 1 - b0 - b1;
                        if (b0 < 0 || b1 < 0 || b2 < 0) {
                            continue;
                        }
                        if (tex != null
                                && !opaque(
                                        tex,
                                        b0 * tu[0] + b1 * tu[1] + b2 * tu[2],
                                        b0 * tv[0] + b1 * tv[1] + b2 * tv[2])) {
                            continue;
                        }
                        raise(f, pu, pv, b0 * h[0] + b1 * h[1] + b2 * h[2]);
                    }
                }
            }
        }
    }

    /** Whether {@code tex} is drawn at {@code u, v}, repeating as the view's textures do: alpha half or more. */
    private static boolean opaque(BufferedImage tex, double u, double v) {
        int x = (int) Math.floor((u - Math.floor(u)) * tex.getWidth());
        int y = (int) Math.floor((v - Math.floor(v)) * tex.getHeight());
        return (tex.getRGB(Math.min(x, tex.getWidth() - 1), Math.min(y, tex.getHeight() - 1)) >>> 24) >= 128;
    }

    private void raise(Floor f, double u, double v, double h) {
        int i = (int) Math.round(u);
        int j = (int) Math.round(v);
        if (i < 0 || j < 0 || i >= width || j >= height) {
            return;
        }
        int at = j * width + i;
        f.low[at] = Math.min(f.low[at], (float) h);
        f.high[at] = Math.max(f.high[at], (float) h);
    }

    /** Texel {@code i, j} of {@code floor} as baked: its ground, lowest and highest; all 0 off the field. */
    public int[] texel(int floor, int i, int j) {
        if (i < 0 || j < 0 || i >= width || j >= height) {
            return new int[3];
        }
        Floor f = floors[floor];
        int at = j * width + i;
        float g = f.ground[at];
        boolean stands = f.high[at] >= f.low[at];
        return new int[] {
            quantize(g), quantize(stands ? Math.max(g, f.low[at]) : g), quantize(stands ? Math.max(g, f.high[at]) : g)
        };
    }

    /** The texel nearest tile {@code x}, floor row {@code z}'s centre, as {@link #texel}. */
    public int[] atTile(int floor, int x, int z) {
        return texel(floor, (x - x0) * RES, (z - z0) * RES);
    }

    /** The highest point of {@code floor} within tile {@code x}, floor row {@code z}: its texels' highest. */
    public int highestOnTile(int floor, int x, int z) {
        int best = 0;
        for (int j = (z - z0) * RES - RES / 2; j <= (z - z0) * RES + RES / 2; j++) {
            for (int i = (x - x0) * RES - RES / 2; i <= (x - x0) * RES + RES / 2; i++) {
                best = Math.max(best, texel(floor, i, j)[2]);
            }
        }
        return best;
    }

    private static int quantize(float h) {
        return (int) Math.max(0, Math.min(0xffff, Math.round(h)));
    }

    /**
     * The {@code count} textures {@link WorldRenderer#dumpTextures} wrote into {@code dir}, by number; null past them.
     */
    public static IntFunction<BufferedImage> readTextures(Path dir, int count) throws IOException {
        List<BufferedImage> images = new ArrayList<>();
        for (int i = 0; i < count; i++) {
            images.add(ImageIO.read(dir.resolve("t" + i + ".png").toFile()));
        }
        return i -> i >= 0 && i < images.size() ? images.get(i) : null;
    }

    /** Writes {@code occluders.json} and the floors' files into {@code outDir}. */
    public void write(Path outDir) throws IOException {
        Path dir = Files.createDirectories(outDir.resolve("occluders"));
        int texels = width * height;
        for (int f = 0; f < FLOORS; f++) {
            ByteBuffer buf = ByteBuffer.allocate(texels * 2 * 3).order(ByteOrder.LITTLE_ENDIAN);
            for (int plane = 0; plane < 3; plane++) {
                for (int at = 0; at < texels; at++) {
                    buf.putShort((short) texel(f, at % width, at / width)[plane]);
                }
            }
            Files.write(dir.resolve("f" + f + ".bin"), MeshBundles.gzip(buf.array()));
        }
        ByteArrayOutputStream json = new ByteArrayOutputStream();
        BakeJson.MAPPER.writeValue(json, new Layout(RES, x0, z0, width, height, List.of(0, 1, 2, 3)));
        Files.write(outDir.resolve("occluders.json"), json.toByteArray());
    }
}
