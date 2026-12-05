package fastrsc.web.map.card3d;

import java.awt.image.BufferedImage;
import java.awt.image.DataBufferByte;
import java.awt.image.DataBufferInt;
import java.awt.image.SinglePixelPackedSampleModel;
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
            w.write(null, new IIOImage(bgr(im), null, null), p);
        } finally {
            w.dispose();
        }
        return out.toByteArray();
    }

    /**
     * {@code im} in bytes as the JPEG writer holds its pixels, which it then copies a row at a time; from ints it would
     * unpack every pixel's samples one by one. The same image: the JPEG is the same, byte for byte.
     */
    static BufferedImage bgr(BufferedImage im) {
        if (im.getType() != BufferedImage.TYPE_INT_RGB
                || !(im.getRaster().getDataBuffer() instanceof DataBufferInt ints)
                || !(im.getSampleModel() instanceof SinglePixelPackedSampleModel sm)) {
            return im;
        }
        int w = im.getWidth();
        int h = im.getHeight();
        int[] src = ints.getData();
        int stride = sm.getScanlineStride();
        int base = -im.getRaster().getSampleModelTranslateY() * stride - im.getRaster().getSampleModelTranslateX()
                + ints.getOffset();
        BufferedImage out = new BufferedImage(w, h, BufferedImage.TYPE_3BYTE_BGR);
        byte[] dst = ((DataBufferByte) out.getRaster().getDataBuffer()).getData();
        int o = 0;
        for (int y = 0; y < h; y++) {
            for (int i = base + y * stride, end = i + w; i < end; i++) {
                int c = src[i];
                dst[o++] = (byte) c;
                dst[o++] = (byte) (c >> 8);
                dst[o++] = (byte) (c >> 16);
            }
        }
        return out;
    }

    /** {@code im} as a PNG. */
    public static byte[] png(BufferedImage im) throws IOException {
        ByteArrayOutputStream out = new ByteArrayOutputStream(1 << 20);
        ImageIO.write(im, "png", out);
        return out.toByteArray();
    }
}
