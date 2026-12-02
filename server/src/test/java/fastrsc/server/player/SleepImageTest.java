package fastrsc.server.player;

import static org.junit.jupiter.api.Assertions.assertArrayEquals;
import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertThrows;

import java.awt.image.BufferedImage;
import java.io.ByteArrayOutputStream;
import java.io.IOException;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.Arrays;
import java.util.Random;
import java.util.regex.Matcher;
import java.util.regex.Pattern;
import org.junit.jupiter.api.Assumptions;
import org.junit.jupiter.api.Test;

/** The authentic client's sleep image format: {@link SleepImage}'s encoder and decoder against upstream's bytes and conversion. */
class SleepImageTest {

    /** Upstream's checkout, which the build pool ships (.pool-ship). */
    private static final Path UPSTREAM = Path.of(System.getProperty("user.home"), "projects", "openrsc", "openrsc-upstream", "server");

    /** The "ASLEEP" bytes of upstream's source (CaptchaGenerator.java:81), read from it. */
    private static byte[] upstreamAsleep() throws IOException {
        Path source = UPSTREAM.resolve("src/com/openrsc/server/util/rsc/CaptchaGenerator.java");
        Assumptions.assumeTrue(Files.isRegularFile(source), "no upstream checkout");
        String text = Files.readString(source, StandardCharsets.UTF_8);
        int at = text.indexOf("return new byte[]{");
        String array = text.substring(at, text.indexOf('}', at));
        ByteArrayOutputStream out = new ByteArrayOutputStream();
        Matcher m = Pattern.compile("\\(byte\\)\\s*0x([0-9A-Fa-f]{2})").matcher(array);
        while (m.find()) {
            out.write(Integer.parseInt(m.group(1), 16));
        }
        return out.toByteArray();
    }

    @Test
    void upstreamsAsleepDecodesWholeAndEncodesToTheSameBytes() throws IOException {
        byte[] asleep = upstreamAsleep();
        assertEquals(424, asleep.length);
        assertArrayEquals(asleep, Captcha.ASLEEP, "the port's copy is upstream's");
        assertEquals(asleep.length, SleepImage.length(asleep), "the client reads every byte, and no more");
        boolean[] white = SleepImage.decode(asleep);
        assertArrayEquals(asleep, SleepImage.encode(white));
        // Row 0 and rows 1 to 11 are blank: twelve 255s, as the bytes begin.
        for (int i = 0; i < 12 * SleepImage.WIDTH; i++) {
            assertEquals(false, white[i], "pixel " + i);
        }
        int set = 0;
        for (boolean w : white) {
            set += w ? 1 : 0;
        }
        assertEquals(true, set > 500, set + " white pixels: the word");
        // Upstream's conversion of the picture the client draws is the same bytes.
        assertArrayEquals(asleep, SleepImage.runLength(SleepImage.picture(white)));
    }

    /** On every picture upstream converts, its last column made one colour, the encoder writes upstream's bytes. */
    @Test
    void theEncoderWritesUpstreamsConversion() {
        Random r = new Random(11);
        for (int n = 0; n < 200; n++) {
            boolean[] white = random(r, n % 3 == 0 ? 2 : 5);
            boolean top = white[SleepImage.WIDTH - 1];
            for (int y = 0; y < SleepImage.HEIGHT; y++) {
                white[y * SleepImage.WIDTH + SleepImage.WIDTH - 1] = top;
            }
            BufferedImage picture = SleepImage.picture(white);
            assertArrayEquals(Captcha.runLength(picture), SleepImage.encode(white), "picture " + n);
            assertArrayEquals(white, SleepImage.pixels(picture), "picture " + n);
        }
    }

    /**
     * Any image round-trips, its last column too: a row whose last pixel differs from the one above ends there, with no
     * run after it, where upstream's conversion would write a byte the client reads as the next row's.
     */
    @Test
    void anyImageRoundTripsAndARowEndingOnAChangeHasNoRunAfterIt() {
        Random r = new Random(5);
        for (int n = 0; n < 200; n++) {
            boolean[] white = random(r, 1 + n % 7);
            byte[] encoded = SleepImage.encode(white);
            assertEquals(encoded.length, SleepImage.length(encoded));
            assertArrayEquals(white, SleepImage.decode(encoded), "image " + n);
        }
        boolean[] white = new boolean[SleepImage.WIDTH * SleepImage.HEIGHT];
        white[SleepImage.WIDTH + SleepImage.WIDTH - 1] = true;
        byte[] expected = new byte[40];
        Arrays.fill(expected, (byte) 255);
        // Row 1 ends on its white pixel, and row 2 on the black one under it.
        expected[1] = (byte) 254;
        expected[2] = (byte) 254;
        assertArrayEquals(expected, SleepImage.encode(white));
    }

    @Test
    void theDecoderRefusesWhatTheClientWouldMisread() {
        byte[] blank = new byte[40];
        Arrays.fill(blank, (byte) 255);
        assertEquals(40, SleepImage.length(blank));
        assertEquals(-1, SleepImage.length(Arrays.copyOf(blank, 39)));
        assertThrows(IllegalArgumentException.class, () -> SleepImage.decode(Arrays.copyOf(blank, 39)));
        byte[] past = blank.clone();
        past[0] = (byte) 200;
        past[1] = (byte) 100;
        assertThrows(IllegalArgumentException.class, () -> SleepImage.decode(past), "row 0 runs past its end");
        byte[] later = new byte[41];
        Arrays.fill(later, (byte) 255);
        later[1] = (byte) 200;
        later[2] = (byte) 100;
        assertThrows(IllegalArgumentException.class, () -> SleepImage.decode(later), "row 1 runs past its end");
        assertThrows(IllegalArgumentException.class, () -> SleepImage.encode(new boolean[10]));
    }

    /** One pixel in {@code oneIn} white. */
    private static boolean[] random(Random r, int oneIn) {
        boolean[] white = new boolean[SleepImage.WIDTH * SleepImage.HEIGHT];
        for (int i = 0; i < white.length; i++) {
            white[i] = r.nextInt(oneIn) == 0;
        }
        return white;
    }
}
