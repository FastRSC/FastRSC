package openrsc.maprender.bake;

import java.awt.image.RenderedImage;
import java.io.File;
import java.io.IOException;
import java.io.OutputStream;
import java.nio.file.Files;
import javax.imageio.IIOImage;
import javax.imageio.ImageIO;
import javax.imageio.ImageWriteParam;
import javax.imageio.ImageWriter;
import javax.imageio.stream.ImageOutputStream;

/**
 * The bake's PNGs at the strongest compression, which is what every page that loads one downloads: the same pixels as
 * {@link ImageIO#write}'s, in about a quarter fewer bytes, for a slower encode.
 */
final class BakePng {

    private BakePng() {}

    static void write(RenderedImage img, File file) throws IOException {
        try (OutputStream out = Files.newOutputStream(file.toPath())) {
            write(img, out);
        }
    }

    static void write(RenderedImage img, OutputStream out) throws IOException {
        ImageWriter writer = ImageIO.getImageWritersByFormatName("png").next();
        try (ImageOutputStream ios = ImageIO.createImageOutputStream(out)) {
            ImageWriteParam param = writer.getDefaultWriteParam();
            param.setCompressionMode(ImageWriteParam.MODE_EXPLICIT);
            // Quality 0 is deflate's level 9.
            param.setCompressionQuality(0f);
            writer.setOutput(ios);
            writer.write(null, new IIOImage(img, null, null), param);
        } finally {
            writer.dispose();
        }
    }
}
