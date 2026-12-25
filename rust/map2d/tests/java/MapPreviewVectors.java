import java.awt.image.BufferedImage;
import java.io.ByteArrayOutputStream;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.security.MessageDigest;
import java.util.HexFormat;
import java.util.Random;
import javax.imageio.IIOImage;
import javax.imageio.ImageIO;
import javax.imageio.ImageWriteParam;
import javax.imageio.ImageWriter;
import javax.imageio.stream.ImageOutputStream;

/**
 * Writes map_preview.txt, the vectors of map2d's MapPreviewTest: the images of {@code MapPreviewTest.java}, each as the
 * JDK's PNG writer writes it at quality 0 (the test's {@code imageIo}), by length and SHA-256. {@code java
 * rust/map2d/tests/java/MapPreviewVectors.java rust/map2d/tests/vectors}, with the JDK the server runs.
 */
public final class MapPreviewVectors {

    public static void main(String[] args) throws Exception {
        StringBuilder out = new StringBuilder();
        // MapPreviewTest.java:22-28.
        BufferedImage noise = new BufferedImage(301, 157, BufferedImage.TYPE_INT_ARGB);
        Random rnd = new Random(7);
        for (int y = 0; y < noise.getHeight(); y++) {
            for (int x = 0; x < noise.getWidth(); x++) {
                noise.setRGB(x, y, y < 120 ? rnd.nextInt() : (x / 9 % 2 == 0 ? 0x60000000 : 0x00123456));
            }
        }
        line(out, "noise", imageIo(noise));
        // MapPreviewTest.java:42-48.
        BufferedImage img = new BufferedImage(20, 10, BufferedImage.TYPE_INT_ARGB);
        for (int y = 0; y < 10; y++) {
            for (int x = 0; x < 20; x++) {
                img.setRGB(x, y, 0xFF000000 | (x << 8) | y);
            }
        }
        line(out, "part", imageIo(img.getSubimage(3, 2, 5, 4)));
        Path dir = Path.of(args[0]);
        Files.createDirectories(dir);
        Files.writeString(dir.resolve("map_preview.txt"), out.toString(), StandardCharsets.UTF_8);
    }

    static void line(StringBuilder out, String name, byte[] png) throws Exception {
        String sha = HexFormat.of().formatHex(MessageDigest.getInstance("SHA-256").digest(png));
        out.append(name).append(' ').append(png.length).append(' ').append(sha).append('\n');
    }

    /** MapPreviewTest.java:53-67. */
    static byte[] imageIo(BufferedImage img) throws Exception {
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
