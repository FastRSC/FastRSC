package fastrsc.server.player;

import java.awt.image.BufferedImage;
import java.io.ByteArrayOutputStream;
import java.io.IOException;
import java.io.UncheckedIOException;
import javax.imageio.ImageIO;

/**
 * The authentic client's sleep image: 255 by 40 pixels, each black or white, sent as run lengths of one byte each (the
 * 177 client's {@code Surface.method_237}, mudclient177 Surface.java:676-745; the client port's
 * {@code surface_read_sleep_word}, rsc-c surface.c:935-980, its size surface.h:105-106). The client reads, after the
 * opcode:
 * <ul>
 *   <li>row 0 as runs of black and white in turn, black first, a run of 0 allowed, until the runs cover its 255 pixels;
 *   <li>each later row as runs of pixels the same as the one above, each run but the row's last followed by one pixel
 *   that is not; a row the same as the one above is the single byte 255, and one whose last pixel differs from above
 *   ends at that pixel, with no run after it.
 * </ul>
 * There is no header, length or terminator: the client stops after row 39. Upstream's conversion
 * ({@link Captcha#runLength}, CaptchaGenerator.java:259-296) writes a run after every row, so a row whose last pixel
 * differs from the one above would take a byte too many; its last column is made one colour first (:298-329), so
 * {@link #encode} gives its bytes for every picture it converts.
 */
public final class SleepImage {

    public static final int WIDTH = 255;
    public static final int HEIGHT = 40;

    private SleepImage() {}

    /** The run lengths of {@code white}, row after row, true a white pixel, {@value #WIDTH} by {@value #HEIGHT}. */
    public static byte[] encode(boolean[] white) {
        if (white.length != WIDTH * HEIGHT) {
            throw new IllegalArgumentException("a sleep image is " + WIDTH + " by " + HEIGHT + ", not " + white.length + " pixels");
        }
        ByteArrayOutputStream out = new ByteArrayOutputStream(WIDTH);
        boolean colour = false;
        int run = 0;
        for (int x = 0; x < WIDTH; x++) {
            if (white[x] == colour) {
                run++;
            } else {
                out.write(run);
                run = 1;
                colour = !colour;
            }
        }
        out.write(run);
        for (int y = 1; y < HEIGHT; y++) {
            int at = y * WIDTH;
            run = 0;
            boolean flipped = false;
            for (int x = 0; x < WIDTH; x++) {
                flipped = white[at + x] != white[at + x - WIDTH];
                if (flipped) {
                    out.write(run);
                    run = 0;
                } else {
                    run++;
                }
            }
            if (!flipped) {
                out.write(run);
            }
        }
        return out.toByteArray();
    }

    /**
     * The image the client draws from {@code data}, true a white pixel.
     *
     * @throws IllegalArgumentException where the client would read past the end, or a row's runs pass its end (the
     *     client writes on into the next row)
     */
    public static boolean[] decode(byte[] data) {
        boolean[] white = new boolean[WIDTH * HEIGHT];
        int read = decode(data, white);
        if (read < 0) {
            throw new IllegalArgumentException("the image ends after " + data.length + " bytes, before its last row");
        }
        return white;
    }

    /**
     * How many bytes of {@code data} the client reads for its image; -1 where it would read past the end.
     *
     * @throws IllegalArgumentException where a row's runs pass its end
     */
    public static int length(byte[] data) {
        return decode(data, new boolean[WIDTH * HEIGHT]);
    }

    private static int decode(byte[] data, boolean[] white) {
        int offset = 0;
        int index = 0;
        boolean colour = false;
        while (index < WIDTH) {
            if (offset == data.length) {
                return -1;
            }
            int run = data[offset++] & 0xff;
            if (index + run > WIDTH) {
                throw new IllegalArgumentException("row 0's runs pass its end");
            }
            for (int i = 0; i < run; i++) {
                white[index++] = colour;
            }
            colour = !colour;
        }
        for (int y = 1; y < HEIGHT; y++) {
            for (int x = 0; x < WIDTH; ) {
                if (offset == data.length) {
                    return -1;
                }
                int run = data[offset++] & 0xff;
                if (x + run > WIDTH) {
                    throw new IllegalArgumentException("row " + y + "'s runs pass its end");
                }
                for (int i = 0; i < run; i++) {
                    white[index] = white[index - WIDTH];
                    index++;
                    x++;
                }
                if (x < WIDTH) {
                    white[index] = !white[index - WIDTH];
                    index++;
                    x++;
                }
            }
        }
        return offset;
    }

    /**
     * The pixels upstream's conversion reads from {@code picture} (CaptchaGenerator.java:209-296): its top left
     * {@value #WIDTH} by {@value #HEIGHT}, white where its ARGB as an int is above -5000, after its last column is made
     * one colour or a larger picture is scaled down ({@link Captcha#runLength(BufferedImage)}). The picture is left as
     * it was.
     */
    public static boolean[] pixels(BufferedImage picture) {
        return decode(Captcha.runLength(copy(picture)));
    }

    /** The authentic client's image of {@code picture}, as a prerendered file's is made (CaptchaGenerator.java:209-296). */
    public static byte[] runLength(BufferedImage picture) {
        return Captcha.runLength(copy(picture));
    }

    /** {@code white} as a picture: 255 by 40, one bit a pixel, white on black, as the authentic client shows it. */
    public static BufferedImage picture(boolean[] white) {
        if (white.length != WIDTH * HEIGHT) {
            throw new IllegalArgumentException("a sleep image is " + WIDTH + " by " + HEIGHT + ", not " + white.length + " pixels");
        }
        BufferedImage picture = new BufferedImage(WIDTH, HEIGHT, BufferedImage.TYPE_BYTE_BINARY);
        for (int i = 0; i < white.length; i++) {
            if (white[i]) {
                picture.setRGB(i % WIDTH, i / WIDTH, 0xFFFFFFFF);
            }
        }
        return picture;
    }

    /** {@code picture} as the JDK writes it as a PNG: the bytes a custom client is sent of a prerendered file. */
    public static byte[] png(BufferedImage picture) {
        ByteArrayOutputStream out = new ByteArrayOutputStream();
        try {
            if (!ImageIO.write(picture, "png", out)) {
                throw new IOException("no PNG writer for the picture");
            }
        } catch (IOException e) {
            throw new UncheckedIOException(e);
        }
        return out.toByteArray();
    }

    /** A copy for upstream's conversion, which makes the last column one colour in place (CaptchaGenerator.java:305-313). */
    private static BufferedImage copy(BufferedImage picture) {
        return new BufferedImage(picture.getColorModel(), picture.copyData(null), picture.isAlphaPremultiplied(), null);
    }
}
