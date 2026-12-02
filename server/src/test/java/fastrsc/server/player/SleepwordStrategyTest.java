package fastrsc.server.player;

import static org.junit.jupiter.api.Assertions.assertArrayEquals;
import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertThrows;
import static org.junit.jupiter.api.Assertions.assertTrue;

import fastrsc.server.rng.Stream;
import fastrsc.server.rng.Streams;
import java.awt.Font;
import java.awt.image.BufferedImage;
import java.nio.file.Files;
import java.nio.file.Path;
import org.junit.jupiter.api.Test;

/**
 * The sleep word strategies: upstream's colourful picture, the same draws and bytes as the port's generator, and the
 * monochrome ones, whose authentic image is their picture. Another strategy than upstream's is
 * a deliberate deviation (design §2, D-sleepword-strategies).
 */
class SleepwordStrategyTest {

    /** Upstream's font (conf/server/fonts), from its checkout when the build ships it; else none, the JDK's drawn. */
    private static Font[] fonts() {
        Path data = Path.of(System.getProperty("user.home"), "projects", "openrsc", "openrsc-upstream", "server");
        return Files.isDirectory(data.resolve("conf/server/fonts")) ? Captcha.fonts(data) : new Font[] {new Font(Font.DIALOG, Font.PLAIN, 1)};
    }

    private static Stream rng(long seed) {
        return Streams.seeded(seed).stream("sleepword", 1);
    }

    @Test
    void colourfulIsUpstreamsGeneratorDrawForDrawAndByteForByte() {
        Font[] unsized = fonts();
        Font[] sized = Captcha.sized(unsized, Streams.seeded(3));
        SleepwordStrategy colourful = SleepwordStrategy.of(SleepwordStrategy.COLOURFUL, unsized, () -> sized);
        assertFalse(colourful.monochrome());
        for (long seed = 0; seed < 5; seed++) {
            Stream a = rng(seed);
            Stream b = rng(seed);
            byte[] strategy = SleepImage.png(colourful.draw("abattoir", a).get());
            byte[] port = Captcha.render(sized, Captcha.draw("abattoir", b, sized.length));
            assertArrayEquals(port, strategy, "seed " + seed);
            assertEquals(4 * "abattoir".length(), a.counter(), "four draws a letter (CaptchaGenerator.java:337-361)");
            assertEquals(b.counter(), a.counter());
        }
    }

    @Test
    void plainAndNoisyAreWhiteOnBlackAndAnAuthenticClientIsShownExactlyThem() {
        Font[] unsized = fonts();
        for (String name : new String[] {SleepwordStrategy.PLAIN, SleepwordStrategy.NOISY}) {
            SleepwordStrategy s = SleepwordStrategy.of(name, unsized, () -> {
                throw new AssertionError("only the colourful strategy sizes upstream's fonts");
            });
            assertTrue(s.monochrome());
            for (String word : new String[] {"abode", "mechanism", "wwwwwwwwwwww", "lad"}) {
                for (long seed = 0; seed < 4; seed++) {
                    BufferedImage picture = s.draw(word, rng(seed)).get();
                    assertEquals(SleepImage.WIDTH, picture.getWidth());
                    assertEquals(SleepImage.HEIGHT, picture.getHeight());
                    boolean[] white = new boolean[SleepImage.WIDTH * SleepImage.HEIGHT];
                    int set = 0;
                    for (int y = 0; y < SleepImage.HEIGHT; y++) {
                        for (int x = 0; x < SleepImage.WIDTH; x++) {
                            int rgb = picture.getRGB(x, y) & 0xFFFFFF;
                            assertTrue(rgb == 0 || rgb == 0xFFFFFF, name + " " + word + ": black or white only");
                            white[y * SleepImage.WIDTH + x] = rgb != 0;
                            set += rgb != 0 ? 1 : 0;
                        }
                        assertEquals(0, picture.getRGB(SleepImage.WIDTH - 1, y) & 0xFFFFFF, "the last column stays black");
                    }
                    assertTrue(set > 150, name + " " + word + ": " + set + " white pixels");
                    byte[] rle = SleepImage.runLength(picture);
                    assertArrayEquals(white, SleepImage.decode(rle), name + " " + word + " seed " + seed);
                    assertArrayEquals(rle, SleepImage.encode(white));
                }
            }
        }
    }

    @Test
    void aPictureComesFromItsDrawsAloneAndTheStrategiesDiffer() {
        Font[] unsized = fonts();
        SleepwordStrategy plain = SleepwordStrategy.of(SleepwordStrategy.PLAIN, unsized, () -> new Font[0]);
        SleepwordStrategy noisy = SleepwordStrategy.of(SleepwordStrategy.NOISY, unsized, () -> new Font[0]);
        Stream first = rng(9);
        var later = plain.draw("frogs", first);
        long drawn = first.counter();
        first.nextInt(100);
        assertArrayEquals(SleepImage.png(plain.draw("frogs", rng(9)).get()), SleepImage.png(later.get()), "a later draw changes nothing");
        assertEquals(1 + 6 * "frogs".length(), drawn, "the left edge, then six draws a letter");
        assertFalse(java.util.Arrays.equals(SleepImage.png(plain.draw("frogs", rng(9)).get()), SleepImage.png(plain.draw("frogs", rng(10)).get())));
        assertFalse(java.util.Arrays.equals(SleepImage.png(plain.draw("frogs", rng(9)).get()), SleepImage.png(noisy.draw("frogs", rng(9)).get())));
        assertThrows(IllegalArgumentException.class, () -> SleepwordStrategy.of("asleep", unsized, () -> new Font[0]));
    }
}
