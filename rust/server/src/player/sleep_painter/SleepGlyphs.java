import java.awt.Color;
import java.awt.Font;
import java.awt.Graphics2D;
import java.awt.image.BufferedImage;
import java.io.InputStream;
import java.nio.file.Files;
import java.nio.file.Path;
import java.security.MessageDigest;
import java.util.HexFormat;
import java.util.zip.CRC32;

/**
 * Writes glyphs.txt, the letters the Rust server paints a generated sleep word with: each character of printable ASCII
 * in the sleep word font at each size a font is drawn at ({@code 25 + nextInt(11)}, Captcha.java:389-397), drawn as
 * {@code Captcha.paint} draws a letter (Captcha.java:356-366): {@code drawString} of the one character on a
 * {@code TYPE_INT_RGB} image's own graphics, nothing hinted, so AWT's text is not smoothed and each pixel is the
 * colour or untouched. Each glyph's line is {@code glyph SIZE CODE ADVANCE X Y WIDTH HEIGHT ROWS}: the advance
 * {@code FontMetrics.charWidth} gives, the box of the pixels drawn from the pen at (X, Y), and its rows, each in hex,
 * the leftmost pixel the high bit, padded to whole digits; a glyph that draws nothing has the box 0 0 0 0 and no rows.
 *
 * <p>Refuses (exits 1) where a pixel is neither the colour nor untouched in any colour of {@code Captcha.COLOURS}, or a
 * glyph drawn one pixel over draws other pixels: what is written is then not all AWT does.
 *
 * <p>{@code java rust/server/src/player/sleep_painter/SleepGlyphs.java hbj/openrsc/server/conf/server/fonts/runescape_uf.ttf
 * > rust/server/src/player/sleep_painter/glyphs.txt}, with the JDK the server runs.
 */
public final class SleepGlyphs {

    private static final int SMALLEST = 25;
    private static final int LARGEST = 35;
    private static final Color[] COLOURS = {
        Color.GREEN, Color.WHITE, Color.RED, Color.PINK, Color.CYAN, Color.MAGENTA, Color.YELLOW,
    };
    private static final int SIDE = 256;
    private static final int PEN = 96;

    public static void main(String[] args) throws Exception {
        System.setProperty("java.awt.headless", "true");
        Path file = Path.of(args[0]);
        byte[] bytes = Files.readAllBytes(file);
        Font unsized;
        try (InputStream in = Files.newInputStream(file)) {
            unsized = Font.createFont(Font.TRUETYPE_FONT, in);
        }
        CRC32 crc = new CRC32();
        crc.update(bytes);
        StringBuilder out = new StringBuilder();
        out.append("# The sleep word font's glyphs as AWT draws them; written by SleepGlyphs.java beside this file:\n");
        out.append("# java rust/server/src/player/sleep_painter/SleepGlyphs.java ").append(args[0])
                .append(" > rust/server/src/player/sleep_painter/glyphs.txt\n");
        out.append("# Drawn by ").append(System.getProperty("java.vm.vendor")).append(' ')
                .append(System.getProperty("java.runtime.version")).append(" (").append(System.getProperty("os.name"))
                .append(' ').append(System.getProperty("os.arch")).append(").\n");
        out.append("# The font: \"").append(unsized.getFontName()).append("\", ").append(name(bytes, 0)).append(", ")
                .append(name(bytes, 12)).append("; licensed ").append(name(bytes, 13)).append(" (").append(name(bytes, 14))
                .append("). The glyphs are AWT's renderings of it, unaltered.\n");
        out.append("# Its file's SHA-256 ").append(HexFormat.of().formatHex(MessageDigest.getInstance("SHA-256").digest(bytes)))
                .append(".\n");
        out.append("font ").append(bytes.length).append(' ').append(String.format("%08x", crc.getValue())).append('\n');
        for (int size = SMALLEST; size <= LARGEST; size++) {
            Font font = unsized.deriveFont((float) size);
            for (char c = ' '; c <= '~'; c++) {
                out.append(glyph(font, size, c)).append('\n');
            }
        }
        System.out.print(out);
    }

    /** The font file's name-table entry {@code id}, its Windows English one (copyright 0, designer's URL 12, licence 13, its URL 14). */
    private static String name(byte[] ttf, int id) {
        java.nio.ByteBuffer b = java.nio.ByteBuffer.wrap(ttf);
        int tables = b.getShort(4) & 0xFFFF;
        for (int t = 0; t < tables; t++) {
            int at = 12 + 16 * t;
            if (b.getInt(at) != 0x6E616D65) {
                continue;
            }
            int table = b.getInt(at + 8);
            int count = b.getShort(table + 2) & 0xFFFF;
            int strings = table + (b.getShort(table + 4) & 0xFFFF);
            for (int r = 0; r < count; r++) {
                int rec = table + 6 + 12 * r;
                if (b.getShort(rec) == 3 && b.getShort(rec + 2) == 1 && b.getShort(rec + 4) == 0x409 && b.getShort(rec + 6) == id) {
                    int length = b.getShort(rec + 8) & 0xFFFF;
                    int offset = b.getShort(rec + 10) & 0xFFFF;
                    return new String(ttf, strings + offset, length, java.nio.charset.StandardCharsets.UTF_16BE);
                }
            }
        }
        return "-";
    }

    private static String glyph(Font font, int size, char c) {
        int[] drawn = null;
        int advance = -1;
        for (Color colour : COLOURS) {
            for (int shift = 0; shift < 2; shift++) {
                BufferedImage image = new BufferedImage(SIDE, SIDE, BufferedImage.TYPE_INT_RGB);
                Graphics2D gfx = image.createGraphics();
                gfx.setColor(Color.BLACK);
                gfx.fillRect(0, 0, SIDE, SIDE);
                gfx.setColor(colour);
                gfx.setFont(font);
                gfx.drawString(String.valueOf(c), PEN + shift, PEN + shift);
                int width = gfx.getFontMetrics().charWidth(c);
                gfx.dispose();
                if (advance >= 0 && width != advance) {
                    throw fail(size, c, "advance " + width + " after " + advance);
                }
                advance = width;
                int[] pixels = new int[SIDE * SIDE];
                for (int y = 0; y < SIDE; y++) {
                    for (int x = 0; x < SIDE; x++) {
                        int p = image.getRGB(x, y) & 0xFFFFFF;
                        if (p != 0 && p != (colour.getRGB() & 0xFFFFFF)) {
                            throw fail(size, c, String.format("pixel %06x in %06x", p, colour.getRGB() & 0xFFFFFF));
                        }
                        // As drawn from the first pen: one pixel over is read one pixel over.
                        int ux = x - shift;
                        int uy = y - shift;
                        if (p != 0) {
                            if (ux < 0 || uy < 0) {
                                throw fail(size, c, "drawn at the image's edge");
                            }
                            pixels[uy * SIDE + ux] = 1;
                        }
                    }
                }
                if (drawn == null) {
                    drawn = pixels;
                } else if (!java.util.Arrays.equals(drawn, pixels)) {
                    throw fail(size, c, "other pixels in " + colour + " or one pixel over");
                }
            }
        }
        int left = SIDE;
        int top = SIDE;
        int right = -1;
        int bottom = -1;
        for (int y = 0; y < SIDE; y++) {
            for (int x = 0; x < SIDE; x++) {
                if (drawn[y * SIDE + x] != 0) {
                    left = Math.min(left, x);
                    top = Math.min(top, y);
                    right = Math.max(right, x);
                    bottom = Math.max(bottom, y);
                }
            }
        }
        if (left == 0 || top == 0 || right >= SIDE - 2 || bottom >= SIDE - 2) {
            throw fail(size, c, "drawn at the image's edge");
        }
        StringBuilder line = new StringBuilder().append("glyph ").append(size).append(' ').append((int) c).append(' ')
                .append(advance).append(' ');
        if (right < 0) {
            return line.append("0 0 0 0").toString();
        }
        int width = right - left + 1;
        int height = bottom - top + 1;
        line.append(left - PEN).append(' ').append(top - PEN).append(' ').append(width).append(' ').append(height);
        int digits = (width + 3) / 4;
        for (int y = top; y <= bottom; y++) {
            line.append(y == top ? ' ' : ',');
            for (int d = 0; d < digits; d++) {
                int v = 0;
                for (int b = 0; b < 4; b++) {
                    int x = left + d * 4 + b;
                    v = v << 1 | (x <= right ? drawn[y * SIDE + x] : 0);
                }
                line.append(Character.forDigit(v, 16));
            }
        }
        return line.toString();
    }

    private static IllegalStateException fail(int size, char c, String what) {
        System.err.println("SleepGlyphs: size " + size + ", character " + (int) c + ": " + what);
        System.exit(1);
        return new IllegalStateException();
    }
}
