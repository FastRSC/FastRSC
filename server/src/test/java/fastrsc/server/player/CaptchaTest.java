package fastrsc.server.player;

import static org.junit.jupiter.api.Assertions.assertArrayEquals;
import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertTrue;

import fastrsc.server.rng.Streams;
import java.awt.image.BufferedImage;
import java.io.ByteArrayOutputStream;
import java.io.IOException;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.List;
import javax.imageio.ImageIO;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

/**
 * The sleep word: two deliberate deviations (design §2, U13, U90), a prerendered word's name read and its image in the
 * authentic client's run-length format.
 */
class CaptchaTest {

    /**
     * A generated word's index is drawn over one more than the list holds (CaptchaGenerator.java:83) and drawn again while
     * it is past the list, where upstream's throws; a draw within the list keeps its word.
     */
    @Test
    void aWordIsAlwaysOneOfTheList() {
        int redrawn = 0;
        for (long seed = 0; seed < 200; seed++) {
            int first = Streams.seeded(seed).stream("sleepword", 7).nextInt(3);
            int index = Captcha.wordIndex(Streams.seeded(seed).stream("sleepword", 7), 2);
            assertTrue(index >= 0 && index < 2, "seed " + seed + ": " + index);
            if (first < 2) {
                assertEquals(first, index, "seed " + seed + ": a draw within the list keeps its word");
            } else {
                redrawn++;
            }
        }
        assertTrue(redrawn > 0, "some first draw ran off the list");
    }

    /** Prerendered images in their file names' order, where upstream takes the file system's (CaptchaGenerator.java:96). */
    @Test
    void prerenderedImagesLoadInNameOrder(@TempDir Path dir) throws IOException {
        List<String> names = new ArrayList<>();
        for (int i = 0; i < 30; i++) {
            String name = String.format("sleep_word%02d_%d.png", i, i * 7 % 30);
            names.add(name);
            Files.write(dir.resolve(name), new byte[] {(byte) i});
        }
        List<String> loaded = Captcha.loadPrerendered(dir).stream().map(Captcha.Prerendered::filename).toList();
        assertEquals(names, loaded);
        assertEquals("word00", Captcha.loadPrerendered(dir).get(0).correctWord());
    }

    /**
     * A file's word is what stands between {@code sleep_} and the next underscore, unknown when it holds a marker:
     * {@code !INCORRECT!} or {@code !SUDDENLY-AWOKE!} of an ordinary word (CaptchaGenerator.java:107-118),
     * {@code !ACCEPTANY!} of a special one (:160-168); another name is the word, less four characters (:103-106).
     */
    @Test
    void aFilesNameGivesItsWord(@TempDir Path dir) throws IOException {
        for (String name : List.of("sleep_!ACCEPTANY!how_many_planes__special.png", "sleep_!INCORRECT!instar__x_455.png",
                "sleep_!SUDDENLY-AWOKE!_x_1.png", "sleep_crushing_Recorder_70.png", "trout.png")) {
            Files.write(dir.resolve(name), new byte[0]);
        }
        List<Captcha.Prerendered> ordinary = Captcha.loadPrerendered(dir, "!INCORRECT!", "!SUDDENLY-AWOKE!");
        assertEquals(List.of("!ACCEPTANY!how", "-null-", "-null-", "crushing", "trout"),
                ordinary.stream().map(Captcha.Prerendered::correctWord).toList());
        assertEquals(List.of(true, false, false, true, true), ordinary.stream().map(Captcha.Prerendered::knowTheCorrectWord).toList());
        List<Captcha.Prerendered> special = Captcha.loadPrerendered(dir, "!ACCEPTANY!");
        assertEquals(List.of("-null-", "!INCORRECT!instar", "!SUDDENLY-AWOKE!", "crushing", "trout"),
                special.stream().map(Captcha.Prerendered::correctWord).toList());
    }

    /**
     * The run-length image (CaptchaGenerator.java:259-296) of a 255 by 40 picture, black but for row 0's pixels 10 to
     * 19: the first row's runs, 10 clear, 10 set, 235 clear; row 1, where those ten differ from the pixels above, 10
     * alike and then nine runs of none, and 235 alike; every later row 255 alike.
     */
    @Test
    void anImageIsRunLengthEncodedAsTheAuthenticClientReadsIt(@TempDir Path dir) throws IOException {
        BufferedImage image = new BufferedImage(255, 40, BufferedImage.TYPE_INT_RGB);
        for (int x = 10; x < 20; x++) {
            image.setRGB(x, 0, 0xFFFFFF);
        }
        ByteArrayOutputStream expected = new ByteArrayOutputStream();
        expected.write(new byte[] {10, 10, (byte) 235, 10, 0, 0, 0, 0, 0, 0, 0, 0, 0, (byte) 235});
        for (int y = 2; y < 40; y++) {
            expected.write(255);
        }
        assertArrayEquals(expected.toByteArray(), Captcha.runLength(write(image, dir.resolve("a.png"))));
    }

    /**
     * What is not white stays clear (the threshold is the pixel's ARGB above -5000, CaptchaGenerator.java:235); the
     * last column takes its top pixel's colour all the way down (:305-313); a picture smaller than 255 by 40 fills
     * its corner (:222, :233-234); a file that is no picture is the blank image (:249-251).
     */
    @Test
    void anImageIsCutToWhatTheAuthenticClientDraws(@TempDir Path dir) throws IOException {
        byte[] blank = new byte[40];
        java.util.Arrays.fill(blank, (byte) 255);

        BufferedImage grey = new BufferedImage(255, 40, BufferedImage.TYPE_INT_RGB);
        for (int y = 0; y < 40; y++) {
            for (int x = 0; x < 254; x++) {
                grey.setRGB(x, y, 0xEEEEEE);
            }
            grey.setRGB(254, y, y == 0 ? 0 : 0xFFFFFF);
        }
        assertArrayEquals(blank, Captcha.runLength(write(grey, dir.resolve("grey.png"))));

        BufferedImage small = new BufferedImage(3, 2, BufferedImage.TYPE_INT_RGB);
        small.setRGB(2, 1, 0xFFFFFF);
        ByteArrayOutputStream expected = new ByteArrayOutputStream();
        expected.write(new byte[] {(byte) 255, 2, (byte) 252, 2, (byte) 252});
        for (int y = 3; y < 40; y++) {
            expected.write(255);
        }
        assertArrayEquals(expected.toByteArray(), Captcha.runLength(write(small, dir.resolve("small.png"))));

        Files.write(dir.resolve("not.png"), new byte[] {1, 2, 3});
        assertArrayEquals(blank, Captcha.runLength(dir.resolve("not.png").toFile()));
    }

    private static java.io.File write(BufferedImage image, Path file) throws IOException {
        ImageIO.write(image, "png", file.toFile());
        return file.toFile();
    }
}
