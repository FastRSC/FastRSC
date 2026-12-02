package fastrsc.web.map;

import static org.junit.jupiter.api.Assertions.assertArrayEquals;
import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertTrue;

import java.awt.Color;
import java.awt.image.BufferedImage;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.function.Function;
import javax.imageio.ImageIO;
import openrsc.gamedata.world.CollisionMap;
import openrsc.mapbake.BakedTree;
import openrsc.mapbake.FloorTiles;
import org.jspecify.annotations.Nullable;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

/** A realm's link-preview image ({@link RealmCard#draw}) over a floor image of a pixel a tile. */
class RealmCardTest {

    private static final int SEA = 0xff5091ff;
    private static final int CENTRE = 0xffff0000;
    private static final int WEST = 0xff00ff00;
    private static final int SOUTH = 0xffffff00;

    @TempDir
    Path dir;

    /**
     * The ground floor's terrain, all sea but three tiles each with the eight about it: 400, 500, 410, 500 west of it and
     * 400, 510 south of it.
     */
    private Path terrain(boolean tiles) throws Exception {
        BufferedImage im = new BufferedImage(CollisionMap.WIDTH, CollisionMap.FLOOR_HEIGHT, BufferedImage.TYPE_INT_ARGB);
        for (int y = 0; y < im.getHeight(); y++) {
            for (int x = 0; x < im.getWidth(); x++) {
                im.setRGB(x, y, SEA);
            }
        }
        // Tile x is column width - 1 - x, tile z row z (TerrainRenderer: x mirrored, rows north to south).
        for (int d = -1; d <= 1; d++) {
            for (int e = -1; e <= 1; e++) {
                im.setRGB(CollisionMap.WIDTH - 1 - 400 + d, 500 + e, CENTRE);
                im.setRGB(CollisionMap.WIDTH - 1 - 410 + d, 500 + e, WEST);
                im.setRGB(CollisionMap.WIDTH - 1 - 400 + d, 510 + e, SOUTH);
            }
        }
        Path root = Files.createDirectories(dir.resolve(tiles ? "tiles" : "whole"));
        String name = BakedTree.floorFile(0, ".png", BakedTree.PUBLIC_SET);
        Path f = root.resolve(name);
        Files.createDirectories(f.getParent());
        ImageIO.write(im, "png", f.toFile());
        if (tiles) {
            Path level = Files.createDirectories(root.resolve(FloorTiles.dir(name)).resolve("0"));
            for (int row = 0; row * FloorTiles.PX < im.getHeight(); row++) {
                for (int col = 0; col * FloorTiles.PX < im.getWidth(); col++) {
                    int x = col * FloorTiles.PX;
                    int y = row * FloorTiles.PX;
                    BufferedImage t = im.getSubimage(x, y, Math.min(FloorTiles.PX, im.getWidth() - x),
                            Math.min(FloorTiles.PX, im.getHeight() - y));
                    ImageIO.write(t, "png", level.resolve(col + "_" + row + ".png").toFile());
                }
            }
        }
        return root;
    }

    private static Function<String, @Nullable Path> files(Path root) {
        return p -> Files.isRegularFile(root.resolve(p)) ? root.resolve(p) : null;
    }

    private static Color at(BufferedImage im, double u, double v) {
        return new Color(im.getRGB((int) Math.round(u), (int) Math.round(v)));
    }

    @Test
    void theBoxsCentreAtTheMiddleXMirroredZDownAndThePlayersDots() throws Exception {
        long[] box = RealmShot.around(400, 500);
        BufferedImage card = RealmCard.draw(files(terrain(false)), box, new long[] {380, 520}, "test");
        assertEquals(RealmCard.WIDTH, card.getWidth());
        assertEquals(RealmCard.HEIGHT, card.getHeight());
        double scale = Math.max(
                (double) RealmCard.WIDTH / (box[2] - box[0] + 1), (double) RealmCard.HEIGHT / (box[3] - box[1] + 1));
        double u = RealmCard.WIDTH / 2.0;
        double v = RealmCard.HEIGHT / 2.0;
        assertEquals(new Color(CENTRE), at(card, u, v), "the box's centre tile in the middle");
        assertEquals(new Color(WEST), at(card, u - 10 * scale, v), "a higher x is further west, to the left");
        assertEquals(new Color(SOUTH), at(card, u, v + 10 * scale), "a higher z is further south, down");
        assertEquals(new Color(SEA), at(card, 20, 20));
        Color dot = at(card, u + 20 * scale, v + 20 * scale);
        Color sea = new Color(SEA);
        assertEquals(Math.round(0.9 * 0xff + 0.1 * sea.getRed()), dot.getRed(), 2, "the dot's fill at 0.9 over the sea: " + dot);
        assertEquals(Math.round(0.9 * 0x9e + 0.1 * sea.getGreen()), dot.getGreen(), 2, dot.toString());
        Color edge = at(card, u + 20 * scale + RealmCard.DOT_RADIUS, v + 20 * scale);
        assertTrue(edge.getRed() < 80 && edge.getGreen() < 80 && edge.getBlue() < 100, "its dark edge: " + edge);
    }

    @Test
    void aBoxPastTheWorldsEdgeIsDrawnInsideIt() throws Exception {
        // A box over the east edge (x 0 is the image's right): the card keeps to the floor, nothing of the backdrop.
        BufferedImage card = RealmCard.draw(files(terrain(false)), new long[] {-200, 400, 66, 522}, new long[0], "test");
        assertEquals(new Color(SEA), at(card, RealmCard.WIDTH - 1, RealmCard.HEIGHT / 2.0), "the floor to the card's right edge");
    }

    @Test
    void theTilesAndTheWholeImageDrawTheSameCard() throws Exception {
        long[] box = RealmShot.around(400, 500);
        BufferedImage whole = RealmCard.draw(files(terrain(false)), box, new long[0], "test");
        BufferedImage tiles = RealmCard.draw(files(terrain(true)), box, new long[0], "test");
        assertArrayEquals(whole.getRGB(0, 0, RealmCard.WIDTH, RealmCard.HEIGHT, null, 0, RealmCard.WIDTH),
                tiles.getRGB(0, 0, RealmCard.WIDTH, RealmCard.HEIGHT, null, 0, RealmCard.WIDTH));
    }

    @Test
    void withoutAFloorImageTheBackdropAlone() throws Exception {
        Path root = Files.createDirectories(dir.resolve("text"));
        Path f = root.resolve(BakedTree.floorFile(0, ".png", BakedTree.PUBLIC_SET));
        Files.createDirectories(f.getParent());
        Files.writeString(f, "not an image");
        BufferedImage card = RealmCard.draw(files(root), RealmShot.around(400, 500), new long[0], "test");
        assertEquals(RealmCard.BACKDROP, at(card, RealmCard.WIDTH / 2.0, RealmCard.HEIGHT / 2.0));
        byte[] png = RealmCard.png(card);
        assertTrue(png.length < 20_000, png.length + " bytes");
    }
}
