package openrsc.map.render;

import java.awt.Color;
import java.awt.Graphics2D;
import java.awt.RenderingHints;
import java.awt.image.BufferedImage;
import java.awt.image.DataBufferInt;
import java.awt.image.SinglePixelPackedSampleModel;
import java.awt.image.WritableRaster;
import java.io.ByteArrayOutputStream;
import java.io.IOException;
import java.nio.ByteBuffer;
import java.nio.charset.StandardCharsets;
import java.util.zip.CRC32;
import java.util.zip.Deflater;
import javax.imageio.IIOImage;
import javax.imageio.ImageIO;
import javax.imageio.ImageWriteParam;
import javax.imageio.ImageWriter;
import javax.imageio.stream.ImageOutputStream;

/** Composites the separate map layers into the flattened preview images and thumbnails. */
public final class MapPreview {

    /**
     * Paints {@code overlays} over {@code base} in order, each scaled bilinearly to the base's size, so
     * a layer drawn at more pixels per tile still registers, on white. Returns a new opaque image.
     */
    public static BufferedImage flatten(BufferedImage base, BufferedImage... overlays) {
        int w = base.getWidth();
        int h = base.getHeight();
        BufferedImage out = new BufferedImage(w, h, BufferedImage.TYPE_INT_RGB);
        Graphics2D g = out.createGraphics();
        g.setRenderingHint(RenderingHints.KEY_INTERPOLATION, RenderingHints.VALUE_INTERPOLATION_BILINEAR);
        g.setColor(Color.WHITE);
        g.fillRect(0, 0, w, h);
        g.drawImage(base, 0, 0, null);
        for (BufferedImage overlay : overlays) {
            g.drawImage(overlay, 0, 0, w, h, null);
        }
        g.dispose();
        return out;
    }

    /**
     * Crops to the bounding box of every non-white pixel, padded by 8 px: white is the colour
     * {@link TerrainRenderer} gives ground texture 0. An all-white image is returned as it is.
     */
    public static BufferedImage cropToContent(BufferedImage img) {
        int w = img.getWidth();
        int h = img.getHeight();
        int[] px = img.getRGB(0, 0, w, h, null, 0, w);
        int minX = w;
        int minY = h;
        int maxX = -1;
        int maxY = -1;
        for (int y = 0; y < h; y++) {
            int row = y * w;
            for (int x = 0; x < w; x++) {
                if ((px[row + x] & 0xFFFFFF) != 0xFFFFFF) {
                    if (x < minX) {
                        minX = x;
                    }
                    if (x > maxX) {
                        maxX = x;
                    }
                    if (y < minY) {
                        minY = y;
                    }
                    if (y > maxY) {
                        maxY = y;
                    }
                }
            }
        }
        if (maxX < 0) {
            return img;
        }
        int margin = 8;
        minX = Math.max(0, minX - margin);
        minY = Math.max(0, minY - margin);
        maxX = Math.min(w - 1, maxX + margin);
        maxY = Math.min(h - 1, maxY + margin);
        BufferedImage out = new BufferedImage(maxX - minX + 1, maxY - minY + 1, img.getType());
        Graphics2D g = out.createGraphics();
        g.drawImage(img, -minX, -minY, null);
        g.dispose();
        return out;
    }

    /** Scales down bilinearly to {@code targetWidth} px, keeping the aspect ratio; never scales up. */
    public static BufferedImage scaleToWidth(BufferedImage img, int targetWidth) {
        if (img.getWidth() <= targetWidth) {
            return img;
        }
        int targetHeight = Math.round((float) img.getHeight() * targetWidth / img.getWidth());
        BufferedImage out = new BufferedImage(targetWidth, targetHeight, BufferedImage.TYPE_INT_RGB);
        Graphics2D g = out.createGraphics();
        g.setRenderingHint(RenderingHints.KEY_INTERPOLATION, RenderingHints.VALUE_INTERPOLATION_BILINEAR);
        g.drawImage(img, 0, 0, targetWidth, targetHeight, null);
        g.dispose();
        return out;
    }

    /** The PNG signature. */
    private static final byte[] SIGNATURE = {(byte) 0x89, 'P', 'N', 'G', '\r', '\n', 0x1A, '\n'};

    /** The data bytes of each IDAT chunk but the last, as {@link ImageIO}'s PNG writer cuts them. */
    private static final int IDAT_BYTES = 32768;

    /**
     * {@code img} as a PNG at the strongest compression: the same pixels as {@link ImageIO#write}'s, in about a quarter
     * fewer bytes, for a slower encode. A {@link BufferedImage#TYPE_INT_ARGB} image is encoded here, to the bytes
     * {@link ImageIO}'s writer gives it (8-bit RGBA, each row unfiltered, deflate's level 9, IDAT chunks of
     * {@value #IDAT_BYTES} bytes), without its conversion of each sample through the image's sample model; any other
     * by that writer.
     */
    public static byte[] png(BufferedImage img) throws IOException {
        if (img.getType() == BufferedImage.TYPE_INT_ARGB) {
            return pngArgb(img.getWidth(), img.getHeight(), argb(img));
        }
        ImageWriter writer = ImageIO.getImageWritersByFormatName("png").next();
        try (ByteArrayOutputStream baos = new ByteArrayOutputStream()) {
            try (ImageOutputStream ios = ImageIO.createImageOutputStream(baos)) {
                ImageWriteParam param = writer.getDefaultWriteParam();
                param.setCompressionMode(ImageWriteParam.MODE_EXPLICIT);
                // Quality 0 is deflate's level 9.
                param.setCompressionQuality(0f);
                writer.setOutput(ios);
                writer.write(null, new IIOImage(img, null, null), param);
            }
            return baos.toByteArray();
        } finally {
            writer.dispose();
        }
    }

    /**
     * {@code img}'s pixels row by row, each as {@link BufferedImage#getRGB(int, int)} gives it: for a
     * {@link BufferedImage#TYPE_INT_ARGB} image that is the whole of its raster, the raster's own array, so writing it
     * draws on the image; for any other a copy. {@code getRGB} and {@code setRGB} convert each pixel through the colour
     * model.
     */
    public static int[] argb(BufferedImage img) {
        int w = img.getWidth();
        int h = img.getHeight();
        if (img.getType() == BufferedImage.TYPE_INT_ARGB) {
            WritableRaster r = img.getRaster();
            if (r.getParent() == null
                    && r.getMinX() == 0
                    && r.getMinY() == 0
                    && r.getSampleModelTranslateX() == 0
                    && r.getSampleModelTranslateY() == 0
                    && r.getSampleModel() instanceof SinglePixelPackedSampleModel sm
                    && sm.getScanlineStride() == w
                    && r.getDataBuffer() instanceof DataBufferInt db
                    && db.getNumBanks() == 1
                    && db.getOffset() == 0
                    && db.getSize() == w * h) {
                return db.getData();
            }
        }
        return img.getRGB(0, 0, w, h, null, 0, w);
    }

    private static byte[] pngArgb(int w, int h, int[] argb) throws IOException {
        ByteArrayOutputStream out = new ByteArrayOutputStream();
        out.write(SIGNATURE);
        ByteBuffer ihdr = ByteBuffer.allocate(13);
        // 8 bits a sample, colour type 6 (RGBA), deflate, the adaptive filters' method, no interlace.
        ihdr.putInt(w).putInt(h).put((byte) 8).put((byte) 6).put((byte) 0).put((byte) 0).put((byte) 0);
        chunk(out, "IHDR", ihdr.array(), 13);
        byte[] row = new byte[1 + 4 * w];
        byte[] idat = new byte[IDAT_BYTES];
        byte[] buf = new byte[1 << 16];
        int fill = 0;
        Deflater def = new Deflater(9);
        try {
            for (int y = 0; y < h; y++) {
                // Filter type 0, then the row's samples.
                int at = 1;
                for (int i = y * w, end = i + w; i < end; i++) {
                    int p = argb[i];
                    row[at] = (byte) (p >> 16);
                    row[at + 1] = (byte) (p >> 8);
                    row[at + 2] = (byte) p;
                    row[at + 3] = (byte) (p >>> 24);
                    at += 4;
                }
                def.setInput(row);
                while (!def.needsInput()) {
                    fill = idat(out, idat, fill, buf, def.deflate(buf));
                }
            }
            def.finish();
            while (!def.finished()) {
                fill = idat(out, idat, fill, buf, def.deflate(buf));
            }
        } finally {
            def.end();
        }
        chunk(out, "IDAT", idat, fill);
        chunk(out, "IEND", idat, 0);
        return out.toByteArray();
    }

    /**
     * Adds {@code n} bytes of {@code buf} to the IDAT chunk {@code idat} holds {@code fill} bytes of, writing it out
     * first once it is full; how many it holds after.
     */
    private static int idat(ByteArrayOutputStream out, byte[] idat, int fill, byte[] buf, int n) {
        int off = 0;
        while (off < n) {
            if (fill == idat.length) {
                chunk(out, "IDAT", idat, fill);
                fill = 0;
            }
            int k = Math.min(n - off, idat.length - fill);
            System.arraycopy(buf, off, idat, fill, k);
            fill += k;
            off += k;
        }
        return fill;
    }

    private static void chunk(ByteArrayOutputStream out, String type, byte[] data, int len) {
        byte[] t = type.getBytes(StandardCharsets.US_ASCII);
        CRC32 crc = new CRC32();
        crc.update(t);
        crc.update(data, 0, len);
        out.writeBytes(ByteBuffer.allocate(4).putInt(len).array());
        out.writeBytes(t);
        out.write(data, 0, len);
        out.writeBytes(ByteBuffer.allocate(4).putInt((int) crc.getValue()).array());
    }

    private MapPreview() {}
}
