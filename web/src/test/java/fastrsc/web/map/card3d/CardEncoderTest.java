package fastrsc.web.map.card3d;

import static org.junit.jupiter.api.Assertions.assertArrayEquals;

import java.awt.image.BufferedImage;
import java.io.ByteArrayOutputStream;
import java.io.IOException;
import java.util.Random;
import javax.imageio.IIOImage;
import javax.imageio.ImageIO;
import javax.imageio.ImageWriteParam;
import javax.imageio.ImageWriter;
import javax.imageio.stream.ImageOutputStream;
import org.junit.jupiter.api.Test;

/** A card's JPEG is the one the JPEG writer makes of the card as drawn, in ints, byte for byte. */
class CardEncoderTest {

    @Test
    void theJpegIsTheWritersOfTheImageAsDrawn() throws IOException {
        Random random = new Random(7);
        BufferedImage im = new BufferedImage(301, 157, BufferedImage.TYPE_INT_RGB);
        for (int y = 0; y < im.getHeight(); y++) {
            for (int x = 0; x < im.getWidth(); x++) {
                im.setRGB(x, y, x < 150 ? random.nextInt() : (x * 0x010203 + y * 0x030201));
            }
        }
        for (float q : new float[] {0.85f, 0.5f}) {
            assertArrayEquals(writersJpeg(im, q), CardEncoder.jpeg(im, q), "quality " + q);
        }
        BufferedImage part = im.getSubimage(10, 20, 200, 100);
        assertArrayEquals(writersJpeg(part, 0.85f), CardEncoder.jpeg(part, 0.85f), "a part of an image");
    }

    private static byte[] writersJpeg(BufferedImage im, float quality) throws IOException {
        ImageWriter w = ImageIO.getImageWritersByFormatName("jpeg").next();
        ByteArrayOutputStream out = new ByteArrayOutputStream();
        try (ImageOutputStream ios = ImageIO.createImageOutputStream(out)) {
            w.setOutput(ios);
            ImageWriteParam p = w.getDefaultWriteParam();
            p.setCompressionMode(ImageWriteParam.MODE_EXPLICIT);
            p.setCompressionQuality(quality);
            w.write(null, new IIOImage(im, null, null), p);
        } finally {
            w.dispose();
        }
        return out.toByteArray();
    }
}
