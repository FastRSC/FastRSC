package openrsc.mapbake;

import java.awt.image.BufferedImage;
import java.io.IOException;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.List;
import openrsc.map.render.MapPreview;

/**
 * A 2D floor image as a pyramid of square tiles, so a page decodes only what it shows, at about the resolution it
 * shows it: level 0 is the image itself and each level after it half the one before, each pixel the mean of the
 * (up to) four under it, alpha-weighted; the last level is the first that fits in one tile. Level {@code k} is cut into
 * tiles of {@link #PX} pixels from its top left, at {@code <k>/<column>_<row>.png} under the image's tile directory
 * ({@link #dir}), the last column and row narrower where the level does not divide evenly.
 */
public final class FloorTiles {

    /** A tile's side, in pixels. */
    public static final int PX = 512;

    private FloorTiles() {}

    /** The tile directory of the floor image at {@code imageFile}, a path ending {@code .png}: {@code <name>.tiles}. */
    public static String dir(String imageFile) {
        if (!imageFile.endsWith(".png")) {
            throw new IllegalArgumentException("not a PNG: " + imageFile);
        }
        return imageFile.substring(0, imageFile.length() - ".png".length()) + ".tiles";
    }

    /** How many levels an image of {@code w} by {@code h} pixels has: 1 when it fits one tile. */
    public static int levels(int w, int h) {
        int n = 1;
        while (w > PX || h > PX) {
            w = (w + 1) / 2;
            h = (h + 1) / 2;
            n++;
        }
        return n;
    }

    /** Writes every level of {@code img}'s tiles under each of {@code dirs}, which it creates. */
    public static void write(BufferedImage img, List<Path> dirs) throws IOException {
        BufferedImage level = img;
        for (int k = 0; k < levels(img.getWidth(), img.getHeight()); k++) {
            if (k > 0) {
                level = half(level);
            }
            List<Path> outs = new ArrayList<>();
            for (Path dir : dirs) {
                outs.add(Files.createDirectories(dir.resolve(Integer.toString(k))));
            }
            for (Tile t : tiles(level.getWidth(), level.getHeight())) {
                BufferedImage tile = new BufferedImage(t.w(), t.h(), BufferedImage.TYPE_INT_ARGB);
                tile.setRGB(0, 0, t.w(), t.h(), level.getRGB(t.x(), t.y(), t.w(), t.h(), null, 0, t.w()), 0, t.w());
                byte[] png = MapPreview.png(tile);
                for (Path out : outs) {
                    Files.write(out.resolve(t.column() + "_" + t.row() + ".png"), png);
                }
            }
        }
    }

    /** One tile of a level: its column and row, and the pixels of the level it covers. */
    record Tile(int column, int row, int x, int y, int w, int h) {}

    /** The tiles of a level of {@code w} by {@code h} pixels, row by row. */
    static List<Tile> tiles(int w, int h) {
        List<Tile> out = new ArrayList<>();
        for (int row = 0; row * PX < h; row++) {
            for (int column = 0; column * PX < w; column++) {
                int x = column * PX;
                int y = row * PX;
                out.add(new Tile(column, row, x, y, Math.min(PX, w - x), Math.min(PX, h - y)));
            }
        }
        return out;
    }

    /** {@code img} at half its size, rounded up: each pixel the alpha-weighted mean of the up to four under it. */
    static BufferedImage half(BufferedImage img) {
        int w = img.getWidth();
        int h = img.getHeight();
        int hw = (w + 1) / 2;
        int hh = (h + 1) / 2;
        int[] src = img.getRGB(0, 0, w, h, null, 0, w);
        int[] dst = new int[hw * hh];
        for (int y = 0; y < hh; y++) {
            for (int x = 0; x < hw; x++) {
                long a = 0;
                long r = 0;
                long g = 0;
                long b = 0;
                int n = 0;
                for (int dy = 0; dy < 2; dy++) {
                    for (int dx = 0; dx < 2; dx++) {
                        int sx = 2 * x + dx;
                        int sy = 2 * y + dy;
                        if (sx >= w || sy >= h) {
                            continue;
                        }
                        int p = src[sy * w + sx];
                        int pa = p >>> 24;
                        a += pa;
                        r += (long) ((p >> 16) & 0xFF) * pa;
                        g += (long) ((p >> 8) & 0xFF) * pa;
                        b += (long) (p & 0xFF) * pa;
                        n++;
                    }
                }
                int outA = (int) Math.round((double) a / n);
                dst[y * hw + x] = a == 0
                        ? 0
                        : (outA << 24)
                                | ((int) Math.round((double) r / a) << 16)
                                | ((int) Math.round((double) g / a) << 8)
                                | (int) Math.round((double) b / a);
            }
        }
        BufferedImage out = new BufferedImage(hw, hh, BufferedImage.TYPE_INT_ARGB);
        out.setRGB(0, 0, hw, hh, dst, 0, hw);
        return out;
    }
}
