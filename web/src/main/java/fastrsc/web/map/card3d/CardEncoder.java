package fastrsc.web.map.card3d;

import java.awt.image.BufferedImage;
import java.io.ByteArrayOutputStream;
import java.io.IOException;
import javax.imageio.IIOImage;
import javax.imageio.ImageIO;
import javax.imageio.ImageWriteParam;
import javax.imageio.ImageWriter;
import javax.imageio.stream.ImageOutputStream;

/** A card's image as the files a browser is sent. */
public final class CardEncoder {

    private CardEncoder() {}

    /** {@code im} as a baseline JPEG of {@code quality} (0 to 1). */
    public static byte[] jpeg(BufferedImage im, float quality) throws IOException {
        ImageWriter w = ImageIO.getImageWritersByFormatName("jpeg").next();
        ByteArrayOutputStream out = new ByteArrayOutputStream(1 << 18);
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

    /** {@code im} as a PNG. */
    public static byte[] png(BufferedImage im) throws IOException {
        ByteArrayOutputStream out = new ByteArrayOutputStream(1 << 20);
        ImageIO.write(im, "png", out);
        return out.toByteArray();
    }
}
