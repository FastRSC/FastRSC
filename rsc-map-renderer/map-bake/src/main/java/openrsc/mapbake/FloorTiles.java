package openrsc.mapbake;

import java.awt.image.BufferedImage;
import java.awt.image.DataBufferInt;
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
        Pixels level = Pixels.of(img);
        for (int k = 0; k < levels(img.getWidth(), img.getHeight()); k++) {
            if (k > 0) {
                level = level.half();
            }
            List<Path> outs = new ArrayList<>();
            for (Path dir : dirs) {
                outs.add(Files.createDirectories(dir.resolve(Integer.toString(k))));
            }
            for (Tile t : tiles(level.w(), level.h())) {
                byte[] png = MapPreview.png(level.cut(t));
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
        Pixels half = Pixels.of(img).half();
        return half.cut(new Tile(0, 0, 0, 0, half.w(), half.h()));
    }

    /**
     * An image's pixels, row by row, as {@link BufferedImage#getRGB(int, int)} gives them ({@link MapPreview#argb}):
     * read and written as arrays, since {@code getRGB} and {@code setRGB} convert each pixel through the colour model.
     * Never written: the array may be an image's own.
     */
    private record Pixels(int w, int h, int[] argb) {

        static Pixels of(BufferedImage img) {
            return new Pixels(img.getWidth(), img.getHeight(), MapPreview.argb(img));
        }

        /** The pixels {@code t} covers, as a {@link BufferedImage#TYPE_INT_ARGB} image of their own. */
        BufferedImage cut(Tile t) {
            BufferedImage out = new BufferedImage(t.w(), t.h(), BufferedImage.TYPE_INT_ARGB);
            int[] dst = ((DataBufferInt) out.getRaster().getDataBuffer()).getData();
            for (int y = 0; y < t.h(); y++) {
                System.arraycopy(argb, (t.y() + y) * w + t.x(), dst, y * t.w(), t.w());
            }
            return out;
        }

        Pixels half() {
            int hw = (w + 1) / 2;
            int hh = (h + 1) / 2;
            int[] src = argb;
            int[] dst = new int[hw * hh];
            for (int y = 0; y < hh; y++) {
                boolean below = 2 * y + 1 < h;
                for (int x = 0; x < hw; x++) {
                    boolean right = 2 * x + 1 < w;
                    int i = 2 * y * w + 2 * x;
                    int p0 = src[i];
                    int p1 = right ? src[i + 1] : 0;
                    int p2 = below ? src[i + w] : 0;
                    int p3 = right && below ? src[i + w + 1] : 0;
                    int n = (right ? 2 : 1) * (below ? 2 : 1);
                    int a0 = p0 >>> 24;
                    int a1 = p1 >>> 24;
                    int a2 = p2 >>> 24;
                    int a3 = p3 >>> 24;
                    int a = a0 + a1 + a2 + a3;
                    if (a == 0) {
                        continue;
                    }
                    // Each mean rounded half up: (2 * sum + count) / (2 * count).
                    int r = ((p0 >> 16) & 0xFF) * a0 + ((p1 >> 16) & 0xFF) * a1 + ((p2 >> 16) & 0xFF) * a2
                            + ((p3 >> 16) & 0xFF) * a3;
                    int g = ((p0 >> 8) & 0xFF) * a0 + ((p1 >> 8) & 0xFF) * a1 + ((p2 >> 8) & 0xFF) * a2
                            + ((p3 >> 8) & 0xFF) * a3;
                    int b = (p0 & 0xFF) * a0 + (p1 & 0xFF) * a1 + (p2 & 0xFF) * a2 + (p3 & 0xFF) * a3;
                    dst[y * hw + x] = (((2 * a + n) / (2 * n)) << 24)
                            | (((2 * r + a) / (2 * a)) << 16)
                            | (((2 * g + a) / (2 * a)) << 8)
                            | ((2 * b + a) / (2 * a));
                }
            }
            return new Pixels(hw, hh, dst);
        }
    }
}
