package fastrsc.server.player;

import static org.junit.jupiter.api.Assertions.assertArrayEquals;
import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;

import fastrsc.server.protocol.Reference;
import java.awt.Color;
import java.awt.Font;
import java.awt.Graphics2D;
import java.awt.image.BufferedImage;
import java.io.IOException;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.Comparator;
import java.util.List;
import java.util.Random;
import javax.imageio.ImageIO;
import org.junit.jupiter.api.AfterAll;
import org.junit.jupiter.api.Assumptions;
import org.junit.jupiter.api.BeforeAll;
import org.junit.jupiter.api.Tag;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

/**
 * {@link Captcha#loadPrerendered} against the reference's {@code loadPrerenderedCaptchas} and
 * {@code loadSpecialPrerenderedCaptchas} (CaptchaGenerator.java:90-186) over one directory of files: each file's word,
 * whether it is known, its bytes and its run-length image (:209-329), for pictures at, under and over the client's 255
 * by 40, ones scaled down, ones with transparency, text as the archived sleep words have it, and a file that is no
 * picture. The reference lists them in the file system's order, so they are compared by name.
 */
@Tag("differential")
class CaptchaDifferentialTest {

    private static final String GENERATOR = "com.openrsc.server.util.rsc.CaptchaGenerator";

    private static Reference ref;

    @BeforeAll
    static void load() throws Exception {
        Assumptions.assumeTrue(Reference.jar() != null, "no server.referenceJar");
        ref = new Reference(Reference.jar());
    }

    @AfterAll
    static void close() throws Exception {
        if (ref != null) {
            ref.close();
        }
    }

    @Test
    void theWordsAndImagesAreTheReferences(@TempDir Path root) throws Exception {
        Path server = root.resolve("conf").resolve("server");
        Files.createDirectories(server.resolve("fonts"));
        Files.write(server.resolve("words.list"), new byte[0]);
        Path ordinary = server.resolve("data").resolve("sleepwords");
        Path special = server.resolve("data").resolve("specialsleepwords");
        int files = fixtures(ordinary, new Random(1)) + fixtures(special, new Random(2));

        // The reference reads its files under this root; the class's own start reads the fonts and the word list.
        ref.callStatic("com.openrsc.server.util.ServerFiles", "setRoot", root);
        ref.callStatic(GENERATOR, "loadPrerenderedCaptchas");
        ref.callStatic(GENERATOR, "loadSpecialPrerenderedCaptchas");
        int same = same(ref, "prerenderedSleepwords", Captcha.loadPrerendered(ordinary, "!INCORRECT!", "!SUDDENLY-AWOKE!"))
                + same(ref, "prerenderedSleepwordsSpecial", Captcha.loadPrerendered(special, "!ACCEPTANY!"));
        assertEquals(files, same);
        System.out.printf("%d sleep word files load as the reference's%n", same);
    }

    /**
     * The sleep words archived from the replays of the original game ({@code rsc-captcha-archives}'
     * {@code rscplus-replay-sleepwords/png}, which CaptchaGenerator.java:114 points at), every twentieth by name, through
     * both loaders, the reference in a class loader of its own, its lists being loaded once (CaptchaGenerator.java:91-93); and how our
     * run-length images compare with the bytes the original servers sent ({@code RLE.packet.data}), both decoded as
     * the client decodes them, printed, not asserted: upstream makes its own from the picture, and the archive's
     * pictures sit two rows higher than what was sent. {@code -Pserver.sleepwords.stride=1} takes every file. Runs only with {@code -Pserver.sleepwords}.
     */
    @Test
    void theArchivedWordsLoadAsTheReferences(@TempDir Path root) throws Exception {
        String archive = System.getProperty("server.sleepwords", "");
        Assumptions.assumeTrue(!archive.isEmpty() && Files.isDirectory(Path.of(archive, "png")), "no server.sleepwords");
        Reference fresh = new Reference(Reference.jar());
        try {
            Path server = root.resolve("conf").resolve("server");
            Files.createDirectories(server.resolve("fonts"));
            Files.write(server.resolve("words.list"), new byte[0]);
            Path dir = server.resolve("data").resolve("sleepwords");
            Files.createDirectories(dir);
            String[] names = Path.of(archive, "png").toFile().list();
            java.util.Arrays.sort(names);
            int stride = Integer.getInteger("server.sleepwords.stride", 20);
            for (int i = 0; i < names.length; i += stride) {
                Files.createSymbolicLink(dir.resolve(names[i]), Path.of(archive, "png", names[i]));
            }
            fresh.callStatic("com.openrsc.server.util.ServerFiles", "setRoot", root);
            fresh.callStatic(GENERATOR, "loadPrerenderedCaptchas");
            List<Captcha.Prerendered> ours = Captcha.loadPrerendered(dir, "!INCORRECT!", "!SUDDENLY-AWOKE!");
            int same = same(fresh, "prerenderedSleepwords", ours);
            int original = 0;
            int known = 0;
            int compared = 0;
            int identical = 0;
            int twoRowsUp = 0;
            int other = 0;
            for (Captcha.Prerendered word : ours) {
                known += word.knowTheCorrectWord() ? 1 : 0;
                Path sent = Path.of(archive, "RLE.packet.data", word.filename().replaceAll("\\.png$", ".bin"));
                if (!Files.isRegularFile(sent)) {
                    continue;
                }
                byte[] theirs = Files.readAllBytes(sent);
                if (java.util.Arrays.equals(theirs, word.rle())) {
                    original++;
                }
                boolean[] a = decode(theirs);
                boolean[] b = decode(word.rle());
                compared++;
                if (java.util.Arrays.equals(a, b)) {
                    identical++;
                } else if (java.util.Arrays.equals(a, 2 * 255, 40 * 255, b, 0, 38 * 255) && blank(a, 0, 2 * 255) && blank(b, 38 * 255, 40 * 255)) {
                    twoRowsUp++;
                } else {
                    other++;
                }
            }
            System.out.printf("%d archived sleep words load as the reference's, %d with a known word; %d run-length images are the"
                    + " original servers' bytes%n", same, known, original);
            System.out.printf("decoded as the client decodes them: %d compared with the original servers' image, %d pixel-identical, %d"
                    + " the same picture two rows higher with nothing lost, %d otherwise different%n", compared, identical, twoRowsUp, other);
        } finally {
            fresh.close();
        }
    }

    private static boolean blank(boolean[] pixels, int from, int to) {
        for (int i = from; i < to; i++) {
            if (pixels[i]) {
                return false;
            }
        }
        return true;
    }

    /**
     * The authentic client's reading of a sleep image, 255 by 40, true a white pixel (the client port's
     * {@code surface_read_sleep_word}, rsc-c surface.c:935-980): the first row's runs, black first, then per later row
     * runs of pixels equal to the one above, each but a row's last followed by one that is not.
     */
    private static boolean[] decode(byte[] data) {
        boolean[] pixels = new boolean[255 * 40];
        boolean colour = false;
        int offset = 0;
        int index = 0;
        while (index < 255) {
            int length = data[offset++] & 0xff;
            for (int i = 0; i < length; i++) {
                pixels[index++] = colour;
            }
            colour = !colour;
        }
        for (int y = 1; y < 40; y++) {
            for (int x = 0; x < 255; ) {
                int length = data[offset++] & 0xff;
                for (int i = 0; i < length; i++) {
                    pixels[index] = pixels[index - 255];
                    index++;
                    x++;
                }
                if (x < 255) {
                    pixels[index] = !pixels[index - 255];
                    index++;
                    x++;
                }
            }
        }
        return pixels;
    }

    /** The reference's list of that static field against ours, by file name: how many were compared. */
    private static int same(Reference ref, String field, List<Captcha.Prerendered> ours) throws Exception {
        List<?> theirs = new ArrayList<>((List<?>) ref.type(GENERATOR).getField(field).get(null));
        theirs.sort(Comparator.comparing(o -> (String) Reference.get(o, "filename")));
        assertEquals(theirs.size(), ours.size(), field);
        boolean anyImage = false;
        for (int i = 0; i < ours.size(); i++) {
            Object their = theirs.get(i);
            Captcha.Prerendered our = ours.get(i);
            String name = our.filename();
            assertEquals(Reference.get(their, "filename"), name);
            assertEquals(Reference.get(their, "correctWord"), our.correctWord(), name);
            assertEquals(Reference.get(their, "knowTheCorrectWord"), our.knowTheCorrectWord(), name);
            assertArrayEquals((byte[]) Reference.get(their, "pngData"), our.png(), name);
            assertArrayEquals((byte[]) Reference.get(their, "rleData"), our.rle(), name);
            anyImage |= our.rle().length > 40;
        }
        assertFalse(ours.isEmpty() || !anyImage, field + ": some image is not blank");
        return ours.size();
    }

    /** Pictures of many shapes under names of every form the loaders read; how many files. */
    private static int fixtures(Path dir, Random r) throws IOException {
        Files.createDirectories(dir);
        List<String> names = new ArrayList<>(List.of(
                "sleep_!INCORRECT!instar__some one_replay_06-18-2018 06.23.47_455.png",
                "sleep_!SUDDENLY-AWOKE!_someone_1.png", "sleep_crushing_Recorder_Player_06-13-2018 20.09.59_70.png",
                "sleep_!ACCEPTANY!how_many_planes__special.png", "sleep_thirteen__special.png", "trout.png", "sleep_.png",
                "sleep_x.bmp", "abcd"));
        int[][] sizes = {{255, 40}, {254, 40}, {256, 40}, {260, 45}, {261, 45}, {260, 46}, {100, 20}, {1, 1}, {510, 80}, {640, 480},
                {300, 30}, {255, 39}, {253, 41}};
        int n = 0;
        for (int[] size : sizes) {
            for (int type : new int[] {BufferedImage.TYPE_INT_RGB, BufferedImage.TYPE_INT_ARGB, BufferedImage.TYPE_BYTE_GRAY,
                    BufferedImage.TYPE_BYTE_BINARY}) {
                String name = n < names.size() ? names.get(n) : "sleep_w" + n + "_" + size[0] + "x" + size[1] + "_" + type + ".png";
                boolean bmp = name.endsWith(".bmp");
                BufferedImage image = picture(size[0], size[1], bmp ? BufferedImage.TYPE_INT_RGB : type, r, n);
                if (!ImageIO.write(image, bmp ? "bmp" : "png", dir.resolve(name).toFile())) {
                    throw new IOException("no writer for " + name);
                }
                n++;
            }
        }
        Files.write(dir.resolve("sleep_notapicture_1.png"), new byte[] {1, 2, 3, 4, 5});
        Files.createDirectories(dir.resolve("sleep_adirectory_1.png"));
        return n + 2;
    }

    /** Noise, text on black, a ramp of greys or half-transparent noise, by turn. */
    private static BufferedImage picture(int w, int h, int type, Random r, int n) {
        BufferedImage image = new BufferedImage(w, h, type);
        switch (n % 4) {
            case 0 -> {
                for (int y = 0; y < h; y++) {
                    for (int x = 0; x < w; x++) {
                        image.setRGB(x, y, r.nextBoolean() ? 0xFFFFFFFF : 0xFF000000);
                    }
                }
            }
            case 1 -> {
                Graphics2D g = image.createGraphics();
                g.setColor(Color.BLACK);
                g.fillRect(0, 0, w, h);
                g.setColor(Color.WHITE);
                g.setFont(new Font(Font.MONOSPACED, Font.BOLD, Math.max(8, h * 3 / 4)));
                g.drawString("sleepword " + n, 2, Math.max(8, h * 3 / 4));
                g.fillRect(w - 3, 0, 3, h / 2);
                g.dispose();
            }
            case 2 -> {
                for (int y = 0; y < h; y++) {
                    for (int x = 0; x < w; x++) {
                        int grey = 200 + (x * 7 + y * 13) % 56;
                        image.setRGB(x, y, 0xFF000000 | grey << 16 | grey << 8 | grey);
                    }
                }
            }
            default -> {
                for (int y = 0; y < h; y++) {
                    for (int x = 0; x < w; x++) {
                        image.setRGB(x, y, r.nextInt());
                    }
                }
            }
        }
        return image;
    }
}
