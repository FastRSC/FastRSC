package openrsc.map.render;

import static org.junit.jupiter.api.Assertions.assertArrayEquals;
import static org.junit.jupiter.api.Assertions.assertEquals;

import java.awt.image.BufferedImage;
import java.io.ByteArrayInputStream;
import java.io.ByteArrayOutputStream;
import java.util.Random;
import javax.imageio.IIOImage;
import javax.imageio.ImageIO;
import javax.imageio.ImageWriteParam;
import javax.imageio.ImageWriter;
import javax.imageio.stream.ImageOutputStream;
import org.junit.jupiter.api.Test;

class MapPreviewTest {

    @Test
    void anArgbImageIsTheBytesImageIosWriterGivesIt() throws Exception {
        // Noise, which deflate cannot shrink, spans several IDAT chunks; the rest is runs, as a floor's walls are.
        BufferedImage img = new BufferedImage(301, 157, BufferedImage.TYPE_INT_ARGB);
        Random rnd = new Random(7);
        for (int y = 0; y < img.getHeight(); y++) {
            for (int x = 0; x < img.getWidth(); x++) {
                img.setRGB(x, y, y < 120 ? rnd.nextInt() : (x / 9 % 2 == 0 ? 0x60000000 : 0x00123456));
            }
        }
        byte[] png = MapPreview.png(img);
        assertArrayEquals(imageIo(img), png);

        BufferedImage read = ImageIO.read(new ByteArrayInputStream(png));
        for (int y = 0; y < img.getHeight(); y++) {
            for (int x = 0; x < img.getWidth(); x++) {
                assertEquals(img.getRGB(x, y), read.getRGB(x, y), "pixel " + x + "," + y);
            }
        }
    }

    @Test
    void aPartOfAnImageIsItsOwnPixels() throws Exception {
        BufferedImage img = new BufferedImage(20, 10, BufferedImage.TYPE_INT_ARGB);
        for (int y = 0; y < 10; y++) {
            for (int x = 0; x < 20; x++) {
                img.setRGB(x, y, 0xFF000000 | (x << 8) | y);
            }
        }
        BufferedImage part = img.getSubimage(3, 2, 5, 4);
        assertArrayEquals(part.getRGB(0, 0, 5, 4, null, 0, 5), MapPreview.argb(part));
        assertArrayEquals(imageIo(part), MapPreview.png(part));
    }

    private static byte[] imageIo(BufferedImage img) throws Exception {
        ImageWriter writer = ImageIO.getImageWritersByFormatName("png").next();
        try (ByteArrayOutputStream baos = new ByteArrayOutputStream()) {
            try (ImageOutputStream ios = ImageIO.createImageOutputStream(baos)) {
                ImageWriteParam param = writer.getDefaultWriteParam();
                param.setCompressionMode(ImageWriteParam.MODE_EXPLICIT);
                param.setCompressionQuality(0f);
                writer.setOutput(ios);
                writer.write(null, new IIOImage(img, null, null), param);
            }
            return baos.toByteArray();
        } finally {
            writer.dispose();
        }
    }
}
