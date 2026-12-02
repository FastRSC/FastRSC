package openrsc.maprender.bake;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;

import java.awt.image.BufferedImage;
import java.io.File;
import java.nio.file.Path;
import javax.imageio.ImageIO;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

/** The texture array's image as the 3D viewer reads it: texture i the square at row i, the largest one's size. */
class TexturePackTest {

    @TempDir
    Path tmp;

    private static BufferedImage checker(int side, int a, int b) {
        BufferedImage img = new BufferedImage(side, side, BufferedImage.TYPE_INT_ARGB);
        for (int y = 0; y < side; y++) {
            for (int x = 0; x < side; x++) {
                img.setRGB(x, y, ((x + y) & 1) == 0 ? a : b);
            }
        }
        return img;
    }

    @Test
    void stacksTexturesAsLayersAndScalesTheSmallOnesByRepeatingTexels() throws Exception {
        File dir = tmp.resolve("tex").toFile();
        dir.mkdirs();
        ImageIO.write(checker(4, 0xFFFF0000, 0x00000000), "png", new File(dir, "t0.png"));
        ImageIO.write(checker(8, 0xFF00FF00, 0xFF0000FF), "png", new File(dir, "t1.png"));
        File out = tmp.resolve("tex.png").toFile();

        assertEquals(8, TexturePack.pack(dir, 2, out));

        BufferedImage sheet = ImageIO.read(out);
        assertEquals(8, sheet.getWidth());
        assertEquals(16, sheet.getHeight());
        // Layer 0, texel (1, 0) of the 4px texture, covers pixels 2-3 of row 0-1.
        assertEquals(0x00000000, sheet.getRGB(2, 1) & 0xFF000000);
        assertEquals(0xFFFF0000, sheet.getRGB(0, 1));
        // Layer 1 as it was.
        assertEquals(0xFF00FF00, sheet.getRGB(0, 8));
        assertEquals(0xFF0000FF, sheet.getRGB(1, 8));
        assertFalse(dir.exists(), "the loose textures are gone");
    }
}
