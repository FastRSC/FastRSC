import java.awt.image.BufferedImage;
import java.awt.image.DataBufferByte;
import java.awt.image.DataBufferInt;
import java.io.ByteArrayOutputStream;
import java.io.IOException;
import java.nio.ByteBuffer;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.security.MessageDigest;
import java.security.NoSuchAlgorithmException;
import java.util.Arrays;
import java.util.HexFormat;
import java.util.Random;
import java.util.zip.Deflater;
import javax.imageio.IIOImage;
import javax.imageio.ImageIO;
import javax.imageio.ImageWriteParam;
import javax.imageio.ImageWriter;
import javax.imageio.stream.ImageOutputStream;

/**
 * Writes images.txt, the vectors of fastrsc-imageio: images drawn from fixed seeds, each written by the JDK's PNG writer
 * as {@code ImageIO.write} does and with {@code MODE_EXPLICIT} and a quality as the bake's {@code BakePng} does, and by
 * its JPEG writer with {@code MODE_EXPLICIT} and a quality as the website's {@code CardEncoder.jpeg} does; for each
 * the file's length, its SHA-256, and the whole file when it is short. {@code java
 * rust/imageio/tests/java/ImageVectors.java rust/imageio/tests/vectors}, with the JDK the server runs.
 *
 * <p>It also checks that the PNG's IDAT data is the one-shot deflate of its rows, which the Rust writer relies on.
 */
public final class ImageVectors {

    static final String[] TYPES = {"INT_ARGB", "INT_RGB", "3BYTE_BGR", "4BYTE_ABGR"};
    static final String[] KINDS = {"random", "flat", "gradient", "noise"};
    static final int[][] SIZES = {
        {1, 1}, {1, 7}, {7, 1}, {2, 2}, {3, 5}, {8, 8}, {15, 17}, {16, 16}, {17, 33}, {31, 9}, {33, 16}, {64, 48},
        {100, 75}, {257, 130}, {9000, 3}, {1024, 768},
    };
    /** The sizes written at every quality: the rest only at the qualities the callers use. */
    static final int ALL_QUALITIES = 8;
    static final float[] PNG_QUALITIES = {0f, 0.1f, 0.2f, 0.3f, 0.4f, 0.5f};
    static final float[] JPEG_QUALITIES = {0.85f, 0.75f, 0.5f, 0.3f, 0.05f, 1f, 0f};
    /** The longest file written whole; the JPEG of a 1x1 image at 0.85 is too, for its headers. */
    static final int FULL = 100;

    public static void main(String[] args) throws IOException {
        StringBuilder out = new StringBuilder();
        long seed = 0;
        for (String type : TYPES) {
            for (String kind : KINDS) {
                for (int s = 0; s < SIZES.length; s++) {
                    int w = SIZES[s][0];
                    int h = SIZES[s][1];
                    seed++;
                    BufferedImage img = image(type, kind, w, h, seed);
                    String at = type + "\t" + kind + "\t" + w + "\t" + h + "\t" + seed + "\t";
                    line(out, "png", at + "default", png(img, -1), false);
                    for (float q : PNG_QUALITIES) {
                        if (q == 0f || s < ALL_QUALITIES) {
                            line(out, "png", at + q, png(img, q), false);
                        }
                    }
                    if (type.equals("INT_RGB") || type.equals("3BYTE_BGR")) {
                        for (float q : JPEG_QUALITIES) {
                            if (q == 0.85f || s < ALL_QUALITIES) {
                                line(out, "jpeg", at + q, jpeg(img, q), q == 0.85f && w * h == 1);
                            }
                        }
                    }
                }
            }
        }
        Files.writeString(Path.of(args[0]).resolve("images.txt"), out, StandardCharsets.US_ASCII);
    }

    static void line(StringBuilder out, String format, String at, byte[] file, boolean whole) {
        out.append(format).append('\t').append(at).append('\t').append(file.length).append('\t')
                .append(HexFormat.of().formatHex(sha256(file))).append('\t')
                .append(whole || file.length <= FULL ? HexFormat.of().formatHex(file) : "-").append('\n');
    }

    /**
     * An image of {@code type}, its raster's array filled with {@link #argb}'s pixels as that type holds them: an
     * {@code INT_RGB} pixel keeps the alpha byte, which every reader of the raster masks off.
     */
    static BufferedImage image(String type, String kind, int w, int h, long seed) {
        int[] argb = argb(kind, w, h, seed);
        BufferedImage img = switch (type) {
            case "INT_ARGB" -> new BufferedImage(w, h, BufferedImage.TYPE_INT_ARGB);
            case "INT_RGB" -> new BufferedImage(w, h, BufferedImage.TYPE_INT_RGB);
            case "3BYTE_BGR" -> new BufferedImage(w, h, BufferedImage.TYPE_3BYTE_BGR);
            case "4BYTE_ABGR" -> new BufferedImage(w, h, BufferedImage.TYPE_4BYTE_ABGR);
            default -> throw new IllegalArgumentException(type);
        };
        if (img.getRaster().getDataBuffer() instanceof DataBufferInt ints) {
            System.arraycopy(argb, 0, ints.getData(), 0, argb.length);
        } else {
            byte[] b = ((DataBufferByte) img.getRaster().getDataBuffer()).getData();
            boolean alpha = type.equals("4BYTE_ABGR");
            int o = 0;
            for (int p : argb) {
                if (alpha) {
                    b[o++] = (byte) (p >>> 24);
                }
                b[o++] = (byte) p;
                b[o++] = (byte) (p >> 8);
                b[o++] = (byte) (p >> 16);
            }
        }
        return img;
    }

    /** {@code w * h} ARGB pixels of {@code kind}, row by row: every draw is from {@code new Random(seed)}. */
    static int[] argb(String kind, int w, int h, long seed) {
        Random r = new Random(seed);
        int[] p = new int[w * h];
        switch (kind) {
            case "random" -> {
                for (int i = 0; i < p.length; i++) {
                    p[i] = r.nextInt();
                }
            }
            case "flat" -> {
                // A background and rectangles over it, each wholly transparent, opaque or of one alpha.
                Arrays.fill(p, r.nextInt());
                int n = 1 + r.nextInt(6);
                for (int k = 0; k < n; k++) {
                    int x0 = r.nextInt(w);
                    int y0 = r.nextInt(h);
                    int x1 = x0 + 1 + r.nextInt(w - x0);
                    int y1 = y0 + 1 + r.nextInt(h - y0);
                    int a = switch (r.nextInt(3)) {
                        case 0 -> 0;
                        case 1 -> 255;
                        default -> r.nextInt(256);
                    };
                    int c = (r.nextInt() & 0xFFFFFF) | (a << 24);
                    for (int y = y0; y < y1; y++) {
                        Arrays.fill(p, y * w + x0, y * w + x1, c);
                    }
                }
            }
            case "gradient", "noise" -> {
                boolean noise = kind.equals("noise");
                int r0 = r.nextInt(256);
                int g0 = r.nextInt(256);
                int b0 = r.nextInt(256);
                for (int y = 0; y < h; y++) {
                    for (int x = 0; x < w; x++) {
                        int red = (r0 + x * 255 / Math.max(1, w - 1)) & 255;
                        int green = (g0 + y * 255 / Math.max(1, h - 1)) & 255;
                        int blue = (b0 + (x + y) * 3) & 255;
                        int a = (x + y) * 255 / Math.max(1, w + h - 2);
                        if (noise) {
                            red = Math.clamp(red + r.nextInt(17) - 8, 0, 255);
                            green = Math.clamp(green + r.nextInt(17) - 8, 0, 255);
                            blue = Math.clamp(blue + r.nextInt(17) - 8, 0, 255);
                            a = 255;
                        }
                        p[y * w + x] = (a << 24) | (red << 16) | (green << 8) | blue;
                    }
                }
            }
            default -> throw new IllegalArgumentException(kind);
        }
        return p;
    }

    /** {@code ImageIO.write(img, "png", out)} for a quality below 0, else the writer at that quality. */
    static byte[] png(BufferedImage img, float quality) throws IOException {
        ByteArrayOutputStream baos = new ByteArrayOutputStream();
        if (quality < 0) {
            ImageIO.write(img, "png", baos);
        } else {
            ImageWriter writer = ImageIO.getImageWritersByFormatName("png").next();
            try (ImageOutputStream ios = ImageIO.createImageOutputStream(baos)) {
                ImageWriteParam param = writer.getDefaultWriteParam();
                param.setCompressionMode(ImageWriteParam.MODE_EXPLICIT);
                param.setCompressionQuality(quality);
                writer.setOutput(ios);
                writer.write(null, new IIOImage(img, null, null), param);
            } finally {
                writer.dispose();
            }
        }
        byte[] file = baos.toByteArray();
        checkIdat(file, quality < 0 ? 4 : 9 - Math.round(9f * quality));
        return file;
    }

    /** {@code CardEncoder.jpeg}'s writer. */
    static byte[] jpeg(BufferedImage img, float quality) throws IOException {
        ImageWriter w = ImageIO.getImageWritersByFormatName("jpeg").next();
        ByteArrayOutputStream out = new ByteArrayOutputStream();
        try (ImageOutputStream ios = ImageIO.createImageOutputStream(out)) {
            w.setOutput(ios);
            ImageWriteParam p = w.getDefaultWriteParam();
            p.setCompressionMode(ImageWriteParam.MODE_EXPLICIT);
            p.setCompressionQuality(quality);
            w.write(null, new IIOImage(img, null, null), p);
        } finally {
            w.dispose();
        }
        return out.toByteArray();
    }

    /** That the IDAT chunks hold, in order, the one-shot deflate at {@code level} of the data they inflate to. */
    static void checkIdat(byte[] png, int level) {
        ByteBuffer b = ByteBuffer.wrap(png, 8, png.length - 8);
        ByteArrayOutputStream idat = new ByteArrayOutputStream();
        while (b.hasRemaining()) {
            int length = b.getInt();
            byte[] type = new byte[4];
            b.get(type);
            byte[] data = new byte[length];
            b.get(data);
            b.getInt();
            if (new String(type, StandardCharsets.US_ASCII).equals("IDAT")) {
                idat.write(data, 0, length);
            }
        }
        byte[] deflated = idat.toByteArray();
        java.util.zip.Inflater inf = new java.util.zip.Inflater();
        inf.setInput(deflated);
        ByteArrayOutputStream rows = new ByteArrayOutputStream();
        byte[] buf = new byte[1 << 16];
        try {
            while (!inf.finished()) {
                int n = inf.inflate(buf);
                rows.write(buf, 0, n);
            }
        } catch (java.util.zip.DataFormatException e) {
            throw new IllegalStateException(e);
        }
        inf.end();
        Deflater d = new Deflater(level);
        d.setInput(rows.toByteArray());
        d.finish();
        ByteArrayOutputStream once = new ByteArrayOutputStream();
        while (!d.finished()) {
            int n = d.deflate(buf);
            once.write(buf, 0, n);
        }
        d.end();
        if (!Arrays.equals(deflated, once.toByteArray())) {
            throw new IllegalStateException("the IDAT data is not the one-shot deflate of its rows");
        }
    }

    static byte[] sha256(byte[] b) {
        try {
            return MessageDigest.getInstance("SHA-256").digest(b);
        } catch (NoSuchAlgorithmException e) {
            throw new IllegalStateException(e);
        }
    }
}
