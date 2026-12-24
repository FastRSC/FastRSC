import java.awt.Font;
import java.awt.image.BufferedImage;
import java.io.OutputStream;
import java.lang.reflect.Constructor;
import java.lang.reflect.Method;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.Arrays;
import java.util.HexFormat;
import java.util.List;
import java.util.Random;
import java.util.zip.CRC32;
import java.util.zip.GZIPOutputStream;

/**
 * Writes sleep-paint.txt.gz: generated sleep words' colourful pictures as the server's Java paints them, with AWT and
 * the JDK's PNG writer, for the Rust painter to match byte for byte. Run against the server's jar, with the data root
 * whose {@code conf/server} holds the words and the font:
 *
 * <pre>java -cp fastrsc-server.jar rust/server/tests/vectors/SleepPaintVectors.java DATA_ROOT rust/server/tests/vectors/sleep</pre>
 *
 * <p>Each picture is drawn in two fonts, both the data root's first at its own size, as a world with two font files
 * draws: {@code new Random(seed * 1000003 + index)} draws the two sizes, {@code 25 + nextInt(11)}, then per letter as
 * {@code SleepDraws.draw} does, its colour {@code nextInt(7)}, its font {@code nextInt(2)}, its baseline
 * {@code 25 + nextInt(11)} and its gap {@code 5 + nextInt(6)}. Lines are tab-separated:
 * <ul>
 *   <li>{@code word INDEX WORD PNG RLE}, for every word of {@code words.list} and seeds 1 to 3, PNG the CRC-32 of the
 *   custom client's PNG ({@code Captcha.render}, which the generator holds to {@code SleepImage.png} of
 *   {@code Captcha.picture}) for each seed, comma-separated, and RLE that of the authentic client's run-length image
 *   ({@code SleepImage.runLength});
 *   <li>{@code glyphs SIZE TEXT PNG RLE}, seed 1's draws of TEXT with both fonts at SIZE: printable ASCII eight
 *   characters a picture, every character at every size;
 *   <li>{@code full INDEX SEED PNG RLE}, the whole of a few words' pictures, in hex.
 * </ul>
 */
public final class SleepPaintVectors {

    static final int SEEDS = 3;
    static Method render;
    static Method picture;
    static Constructor<?> drawing;

    public static void main(String[] args) throws Exception {
        System.setProperty("java.awt.headless", "true");
        Class<?> captcha = Class.forName("fastrsc.server.player.Captcha");
        render = captcha.getDeclaredMethod("render", Font[].class, Class.forName("fastrsc.server.player.Captcha$Drawing"));
        render.setAccessible(true);
        picture = captcha.getDeclaredMethod("picture", Font[].class, Class.forName("fastrsc.server.player.Captcha$Drawing"));
        picture.setAccessible(true);
        drawing = Class.forName("fastrsc.server.player.Captcha$Drawing").getDeclaredConstructor(String.class, int[].class,
                int[].class, int[].class, int[].class);
        drawing.setAccessible(true);
        Path root = Path.of(args[0]);
        Font[] unsized = (Font[]) captcha.getMethod("fonts", Path.class).invoke(null, root);
        Font font = unsized[0];
        List<String> words = Files.readAllLines(root.resolve("conf/server/words.list"), StandardCharsets.UTF_8);

        StringBuilder out = new StringBuilder();
        int longest = 0;
        int shortest = 0;
        for (int i = 0; i < words.size(); i++) {
            String word = words.get(i);
            longest = word.length() > words.get(longest).length() ? i : longest;
            shortest = word.length() < words.get(shortest).length() ? i : shortest;
            String[] png = new String[SEEDS];
            String[] rle = new String[SEEDS];
            for (int seed = 1; seed <= SEEDS; seed++) {
                byte[][] p = paint(font, word, new Random(seed * 1000003L + i), -1);
                png[seed - 1] = crc(p[0]);
                rle[seed - 1] = crc(p[1]);
            }
            out.append("word\t").append(i).append('\t').append(word).append('\t').append(String.join(",", png)).append('\t')
                    .append(String.join(",", rle)).append('\n');
        }
        for (int size = 25; size <= 35; size++) {
            for (char from = ' '; from <= '~'; from += 8) {
                StringBuilder text = new StringBuilder();
                for (char c = from; c < from + 8 && c <= '~'; c++) {
                    text.append(c);
                }
                byte[][] p = paint(font, text.toString(), new Random(1), size);
                out.append("glyphs\t").append(size).append('\t').append(HexFormat.of().formatHex(text.toString().getBytes(StandardCharsets.US_ASCII)))
                        .append('\t').append(crc(p[0])).append('\t').append(crc(p[1])).append('\n');
            }
        }
        for (int i : new int[] {words.indexOf("excepting"), longest, shortest}) {
            byte[][] p = paint(font, words.get(i), new Random(1000003L + i), -1);
            out.append("full\t").append(i).append("\t1\t").append(HexFormat.of().formatHex(p[0])).append('\t')
                    .append(HexFormat.of().formatHex(p[1])).append('\n');
        }
        try (OutputStream o = new GZIPOutputStream(Files.newOutputStream(Path.of(args[1]).resolve("sleep-paint.txt.gz")))) {
            o.write(out.toString().getBytes(StandardCharsets.US_ASCII));
        }
    }

    /** The custom client's PNG and the authentic client's run-length image of {@code word}; {@code size} both fonts' unless -1. */
    static byte[][] paint(Font font, String word, Random r, int size) throws Exception {
        int s0 = 25 + r.nextInt(11);
        int s1 = 25 + r.nextInt(11);
        if (size >= 0) {
            s0 = size;
            s1 = size;
        }
        Font[] fonts = {font.deriveFont((float) s0), font.deriveFont((float) s1)};
        int n = word.length();
        int[] colour = new int[n];
        int[] which = new int[n];
        int[] baseline = new int[n];
        int[] gap = new int[n];
        for (int k = 0; k < n; k++) {
            colour[k] = r.nextInt(7);
            which[k] = r.nextInt(2);
            baseline[k] = 25 + r.nextInt(11);
            gap[k] = 5 + r.nextInt(6);
        }
        Object d = drawing.newInstance(word, colour, which, baseline, gap);
        byte[] png = (byte[]) render.invoke(null, fonts, d);
        BufferedImage image = (BufferedImage) picture.invoke(null, fonts, d);
        byte[] written = fastrsc.server.player.SleepImage.png(image);
        if (!Arrays.equals(png, written)) {
            System.err.println("SleepPaintVectors: Captcha.render and SleepImage.png differ for " + word);
            System.exit(1);
        }
        return new byte[][] {png, fastrsc.server.player.SleepImage.runLength(image)};
    }

    static String crc(byte[] b) {
        CRC32 crc = new CRC32();
        crc.update(b);
        return String.format("%08x", crc.getValue());
    }
}
