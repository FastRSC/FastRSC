import fastrsc.server.player.Captcha;
import fastrsc.server.player.SleepImage;
import java.awt.image.BufferedImage;
import java.awt.image.IndexColorModel;
import java.io.File;
import java.nio.ByteBuffer;
import java.util.Random;
import java.util.zip.CRC32;
import javax.imageio.ImageIO;

/**
 * Pictures as the JDK writes them, one of each kind a sleep word's file may be, and what the server reads of each:
 * {@code java -cp fastrsc-server.jar SleepPictureVectors.java <directory>} writes the files there and prints, per file,
 * its size, the CRC-32 of its {@code getRGB} pixels row after row, and the authentic client's image as a prerendered
 * file's is made ({@code Captcha.runLength}) and as a kept one's is ({@code SleepImage.runLength}).
 */
public final class SleepPictureVectors {

    /** Colours either side of where a pixel counts as white: an ARGB above -5000. */
    private static final int[] EDGE = {0xFFFFFFFF, 0xFFFFEC79, 0xFFFFEC78, 0xFFFFEC77, 0xFFFEFFFF, 0xFF000000, 0xFFFDFDFD, 0xFFFEFEFE,
        0xFFFCFCFC, 0xFF808080};

    public static void main(String[] args) throws Exception {
        File dir = new File(args[0]);
        dir.mkdirs();
        Random r = new Random(7);
        write(dir, "binary", fill(new BufferedImage(255, 40, BufferedImage.TYPE_BYTE_BINARY), r, false));
        write(dir, "grey", fill(new BufferedImage(255, 40, BufferedImage.TYPE_BYTE_GRAY), r, false));
        write(dir, "rgb", fill(new BufferedImage(255, 40, BufferedImage.TYPE_INT_RGB), r, false));
        write(dir, "rgba", fill(new BufferedImage(255, 40, BufferedImage.TYPE_INT_ARGB), r, true));
        write(dir, "wide", fill(new BufferedImage(260, 45, BufferedImage.TYPE_INT_RGB), r, false));
        write(dir, "small", fill(new BufferedImage(100, 20, BufferedImage.TYPE_INT_ARGB), r, true));
        write(dir, "palette16", fill(new BufferedImage(255, 40, BufferedImage.TYPE_BYTE_BINARY, palette(16, false)), r, false));
        write(dir, "palette4", fill(new BufferedImage(255, 40, BufferedImage.TYPE_BYTE_BINARY, palette(4, false)), r, false));
        write(dir, "palette200", fill(new BufferedImage(255, 40, BufferedImage.TYPE_BYTE_INDEXED, palette(200, true)), r, true));
    }

    private static IndexColorModel palette(int size, boolean alpha) {
        Random r = new Random(size);
        byte[] red = new byte[size], green = new byte[size], blue = new byte[size], a = new byte[size];
        for (int i = 0; i < size; i++) {
            int c = i < EDGE.length ? EDGE[i] : 0xFF000000 | r.nextInt(1 << 24);
            red[i] = (byte) (c >> 16);
            green[i] = (byte) (c >> 8);
            blue[i] = (byte) c;
            a[i] = (byte) (alpha && i % 5 == 3 ? r.nextInt(256) : 255);
        }
        int bits = size <= 4 ? 2 : size <= 16 ? 4 : 8;
        return alpha ? new IndexColorModel(bits, size, red, green, blue, a) : new IndexColorModel(bits, size, red, green, blue);
    }

    /** Runs of the edge colours and of others, so the rows hold runs as a word's picture does. */
    private static BufferedImage fill(BufferedImage image, Random r, boolean alpha) {
        int colour = 0;
        int left = 0;
        for (int y = 0; y < image.getHeight(); y++) {
            for (int x = 0; x < image.getWidth(); x++) {
                if (left-- <= 0) {
                    left = r.nextInt(9);
                    colour = r.nextInt(4) > 0 ? EDGE[r.nextInt(EDGE.length)] : 0xFF000000 | r.nextInt(1 << 24);
                    if (alpha && r.nextInt(4) == 0) {
                        colour = colour & 0xFFFFFF | r.nextInt(256) << 24;
                    }
                }
                image.setRGB(x, y, colour);
            }
        }
        return image;
    }

    private static void write(File dir, String name, BufferedImage image) throws Exception {
        File file = new File(dir, name + ".png");
        if (!ImageIO.write(image, "PNG", file)) {
            throw new IllegalStateException(name);
        }
        BufferedImage read = ImageIO.read(file);
        ByteBuffer pixels = ByteBuffer.allocate(read.getWidth() * read.getHeight() * 4);
        for (int y = 0; y < read.getHeight(); y++) {
            for (int x = 0; x < read.getWidth(); x++) {
                pixels.putInt(read.getRGB(x, y));
            }
        }
        CRC32 crc = new CRC32();
        crc.update(pixels.array());
        System.out.println(name + " " + read.getWidth() + " " + read.getHeight() + " " + Long.toHexString(crc.getValue()));
        System.out.println("prerendered " + hex(Captcha.runLength(file)));
        System.out.println("kept " + hex(SleepImage.runLength(ImageIO.read(file))));
    }

    private static String hex(byte[] b) {
        StringBuilder s = new StringBuilder();
        for (byte v : b) {
            s.append(String.format("%02x", v));
        }
        return s.toString();
    }
}
