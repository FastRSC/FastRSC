package openrsc.maprender.bake;

import java.awt.image.BufferedImage;
import java.io.File;
import java.io.IOException;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.Comparator;
import java.util.List;
import java.util.stream.Stream;
import javax.imageio.ImageIO;

/**
 * Packs the dumped textures into one image for a texture array: texture {@code i} is layer {@code i}, a square the
 * size of the largest texture, stacked top to bottom. A smaller texture is scaled up by repeating its texels, which
 * leaves it looking the same under nearest sampling at the same texture coordinates.
 */
final class TexturePack {

    private TexturePack() {}

    /**
     * Writes {@code count} textures {@code dir/t<i>.png} into {@code out} and deletes {@code dir}. Returns the layers'
     * side in pixels.
     */
    static int pack(File dir, int count, File out) throws IOException {
        List<BufferedImage> textures = new ArrayList<>(count);
        int side = 1;
        for (int i = 0; i < count; i++) {
            BufferedImage img = ImageIO.read(new File(dir, "t" + i + ".png"));
            if (img == null) {
                throw new IOException("texture " + i + " did not read");
            }
            textures.add(img);
            side = Math.max(side, Math.max(img.getWidth(), img.getHeight()));
        }
        BufferedImage sheet = new BufferedImage(side, side * Math.max(1, count), BufferedImage.TYPE_INT_ARGB);
        for (int i = 0; i < count; i++) {
            BufferedImage img = textures.get(i);
            int w = img.getWidth();
            int h = img.getHeight();
            for (int y = 0; y < side; y++) {
                for (int x = 0; x < side; x++) {
                    sheet.setRGB(x, i * side + y, img.getRGB(x * w / side, y * h / side));
                }
            }
        }
        BakePng.write(sheet, out);
        try (Stream<Path> files = Files.walk(dir.toPath())) {
            for (Path p : files.sorted(Comparator.reverseOrder()).toList()) {
                Files.delete(p);
            }
        }
        return side;
    }
}
