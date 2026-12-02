package fastrsc.tools.sleepwords;

import static org.junit.jupiter.api.Assertions.assertArrayEquals;
import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertThrows;
import static org.junit.jupiter.api.Assertions.assertTrue;

import fastrsc.server.player.Captcha;
import fastrsc.server.player.SleepImage;
import java.awt.image.BufferedImage;
import java.io.IOException;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.List;
import java.util.Random;
import java.util.TreeMap;
import java.util.stream.Stream;
import javax.imageio.ImageIO;
import org.junit.jupiter.api.Assumptions;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

/**
 * {@link SleepwordPictures} on an archive made here in the real one's shape: originals as the servers sent them, and
 * pictures of them two rows higher and a column wider. And, with {@code -Psleepwords.archive}, on the real archive:
 * the proof's counts over every file, printed; the data root it fills is {@code -Psleepwords.out}, which must hold no
 * sleep words yet, or a temporary one.
 */
class SleepwordPicturesTest {

    /** A picture's original: 255 by 40, its first two rows and last column empty, as the archive's are. */
    private static boolean[][] original(Random r) {
        boolean[][] image = new boolean[40][255];
        for (int y = 2; y < 40; y++) {
            for (int x = 0; x < 254; x++) {
                image[y][x] = r.nextInt(4) == 0;
            }
        }
        return image;
    }

    /** The image as a 1-bit PNG of that width, {@code up} rows higher. */
    private static void picture(boolean[][] image, int width, int up, Path file) throws IOException {
        BufferedImage picture = new BufferedImage(width, 40, BufferedImage.TYPE_BYTE_BINARY);
        for (int y = up; y < 40; y++) {
            for (int x = 0; x < 255; x++) {
                if (image[y][x]) {
                    picture.setRGB(x, y - up, 0xFFFFFFFF);
                }
            }
        }
        ImageIO.write(picture, "png", file.toFile());
    }

    /** The bytes the servers sent for the image: upstream's conversion of the image in place. */
    private static byte[] sent(boolean[][] image, Path scratch) throws IOException {
        picture(image, 255, 0, scratch);
        return Captcha.runLength(scratch.toFile());
    }

    @Test
    void aPictureIsWrittenTwoRowsLowerOnlyWhenItIsItsOriginalsImage(@TempDir Path dir) throws IOException {
        Path archive = dir.resolve("archive");
        Path png = Files.createDirectories(archive.resolve("png"));
        Path bin = Files.createDirectories(archive.resolve("RLE.packet.data"));
        Path scratch = dir.resolve("scratch.png");
        Random r = new Random(7);

        boolean[][] apple = original(r);
        picture(apple, 256, 2, png.resolve("sleep_apple_replay a_1.png"));
        Files.write(bin.resolve("sleep_apple_replay a_1.bin"), sent(apple, scratch));

        // Filed under another replay's name than its original, the word the same.
        boolean[][] cargo = original(r);
        picture(cargo, 256, 2, png.resolve("sleep_cargo_replay b_1.png"));
        Files.write(bin.resolve("sleep_cargo_replay c_1.bin"), sent(cargo, scratch));

        // Not its original's image: another picture under the name.
        picture(original(r), 256, 2, png.resolve("sleep_!INCORRECT!lad_replay d_3.png"));
        Files.write(bin.resolve("sleep_!INCORRECT!lad_replay d_3.bin"), sent(original(r), scratch));

        // Its original's image, but under another word.
        boolean[][] trout = original(r);
        picture(trout, 256, 2, png.resolve("sleep_trout_replay e_1.png"));
        Files.write(bin.resolve("sleep_salmon_replay e_1.bin"), sent(trout, scratch));

        // An original with no picture at all, and one whose last column the conversion cannot give back
        // (CaptchaGenerator.java:305-313): its image is the first one's with the last pixel of row 5 set.
        boolean[][] alone = original(r);
        Files.write(bin.resolve("sleep_!INCORRECT!alone_replay j_2.bin"), sent(alone, scratch));
        byte[] edge = edgePacket(sent(apple, scratch));
        Files.write(bin.resolve("sleep_edge_replay k_1.bin"), edge);
        Files.write(bin.resolve("sleep_short_replay l_1.bin"), new byte[] {(byte) 255, 3});

        // Ink in the rows that would fall off, a wrong size, no picture, and a link, which is not read.
        boolean[][] low = original(r);
        low[39][10] = true;
        picture(low, 256, 0, png.resolve("sleep_low_replay f_1.png"));
        ImageIO.write(new BufferedImage(300, 40, BufferedImage.TYPE_BYTE_BINARY), "png", png.resolve("sleep_wide_replay g_1.png").toFile());
        Files.write(png.resolve("sleep_broken_replay h_1.png"), new byte[] {1, 2, 3});
        Files.createSymbolicLink(png.resolve("sleep_link_replay i_1.png"), png.resolve("sleep_apple_replay a_1.png"));

        byte[] before = Files.readAllBytes(png.resolve("sleep_apple_replay a_1.png"));
        Path root = dir.resolve("dataroot");
        SleepwordPictures.Report report = SleepwordPictures.run(archive, root);

        Path out = root.resolve("conf").resolve("server").resolve("data").resolve("sleepwords");
        try (Stream<Path> written = Files.list(out)) {
            assertEquals(List.of("sleep_!INCORRECT!alone_replay j_2.png", "sleep_!INCORRECT!lad_replay d_3.png", "sleep_apple_replay a_1.png",
                    "sleep_cargo_replay b_1.png", "sleep_salmon_replay e_1.png"), written.map(p -> p.getFileName().toString()).sorted().toList());
        }
        assertArrayEquals(sent(apple, scratch), Captcha.runLength(out.resolve("sleep_apple_replay a_1.png").toFile()));
        assertArrayEquals(sent(cargo, scratch), Captcha.runLength(out.resolve("sleep_cargo_replay b_1.png").toFile()));
        assertEquals(7, report.pictures());
        assertEquals(2, report.written());
        assertEquals(1, report.ownOriginal());
        assertEquals(1, report.otherOriginal());
        assertEquals(2, report.sameBytes());
        // The originals left without a picture are made from their packets, under their own names, and convert back.
        assertEquals(List.of("sleep_!INCORRECT!alone_replay j_2.png", "sleep_!INCORRECT!lad_replay d_3.png", "sleep_salmon_replay e_1.png"),
                report.fromPacket());
        for (String made : report.fromPacket()) {
            assertArrayEquals(Files.readAllBytes(bin.resolve(made.replace(".png", ".bin"))), Captcha.runLength(out.resolve(made).toFile()), made);
        }
        assertEquals(List.of("sleep_edge_replay k_1.bin", "sleep_short_replay l_1.bin"),
                report.leftOut().stream().map(SleepwordPictures.Unproven::filename).toList());
        assertTrue(report.leftOut().get(0).why().contains("is not the packet's bytes"));
        assertTrue(report.leftOut().get(1).why().contains("does not decode"));
        TreeMap<String, String> why = new TreeMap<>();
        report.unproven().forEach(u -> why.put(u.filename(), u.why()));
        assertEquals(List.of("sleep_!INCORRECT!lad_replay d_3.png", "sleep_broken_replay h_1.png", "sleep_low_replay f_1.png",
                "sleep_trout_replay e_1.png", "sleep_wide_replay g_1.png"), List.copyOf(why.keySet()));
        assertTrue(why.get("sleep_!INCORRECT!lad_replay d_3.png").contains("not the image of its original"));
        assertTrue(why.get("sleep_low_replay f_1.png").contains("rows are not empty"));
        assertArrayEquals(before, Files.readAllBytes(png.resolve("sleep_apple_replay a_1.png")), "the archive is untouched");
        try (Stream<Path> left = Files.list(png)) {
            assertEquals(8, left.count());
        }

        // A directory that already holds files is refused, as is one inside the archive.
        assertThrows(IllegalArgumentException.class, () -> SleepwordPictures.run(archive, root));
        assertThrows(IllegalArgumentException.class, () -> SleepwordPictures.run(archive, archive.resolve("png")));
        assertFalse(Files.exists(archive.resolve("png").resolve("conf")), "nothing is made in the archive");
    }

    /**
     * A packet of the image with the last pixel of row 5 flipped, encoded as the client reads it: a row that ends on a
     * pixel unlike the one above has no run after it (surface.c:967-980). The client draws it, and no picture converts
     * to it, upstream's conversion keeping the last column one colour (CaptchaGenerator.java:305-313).
     */
    private static byte[] edgePacket(byte[] packet) {
        boolean[] pixels = SleepImage.decode(packet);
        pixels[5 * 255 + 254] = !pixels[5 * 255 + 254];
        return SleepImage.encode(pixels);
    }

    /** {@code --verbatim}: every picture of {@code png/} copied under its own name, byte for byte, and nothing else. */
    @Test
    void verbatimCopiesThePicturesAsTheyAre(@TempDir Path dir) throws IOException {
        Path archive = dir.resolve("archive");
        Path png = Files.createDirectories(archive.resolve("png"));
        Files.createDirectories(archive.resolve("RLE.packet.data"));
        Random r = new Random(4);
        picture(original(r), 256, 2, png.resolve("sleep_apple_replay a_1.png"));
        picture(original(r), 256, 2, png.resolve("sleep_!INCORRECT!lad_replay d_3.png"));
        Files.writeString(png.resolve("notes.txt"), "not a picture");
        Path root = dir.resolve("root");
        assertEquals(2, SleepwordPictures.verbatim(archive, root));
        Path out = root.resolve("conf/server/data/sleepwords");
        try (Stream<Path> written = Files.list(out)) {
            assertEquals(List.of("sleep_!INCORRECT!lad_replay d_3.png", "sleep_apple_replay a_1.png"),
                    written.map(p -> p.getFileName().toString()).sorted().toList());
        }
        for (String name : List.of("sleep_!INCORRECT!lad_replay d_3.png", "sleep_apple_replay a_1.png")) {
            assertArrayEquals(Files.readAllBytes(png.resolve(name)), Files.readAllBytes(out.resolve(name)), name);
        }
        assertThrows(IllegalArgumentException.class, () -> SleepwordPictures.verbatim(archive, root), "a directory that holds files");
    }

    /** The client's decoder reads upstream's conversion back to the picture. */
    @Test
    void theDecoderReadsTheConversionBack(@TempDir Path dir) throws IOException {
        boolean[][] image = original(new Random(3));
        boolean[] decoded = SleepImage.decode(sent(image, dir.resolve("p.png")));
        for (int y = 0; y < 40; y++) {
            for (int x = 0; x < 255; x++) {
                assertEquals(image[y][x], decoded[y * 255 + x], x + "," + y);
            }
        }
    }

    /** The real archive, into a scratch data root: every written picture is proven, and the counts are printed. */
    @Test
    void theArchivesPicturesAreProvenAgainstTheOriginals(@TempDir Path dir) throws IOException {
        String archive = System.getProperty("sleepwords.archive", "");
        Assumptions.assumeTrue(!archive.isEmpty() && Files.isDirectory(Path.of(archive, "png")), "no sleepwords.archive");
        String out = System.getProperty("sleepwords.out", "");
        SleepwordPictures.Report report = SleepwordPictures.run(Path.of(archive), out.isEmpty() ? dir : Path.of(out));
        report.print(System.out);
        assertEquals(report.pictures(), report.written() + report.unproven().size());
        assertEquals(report.unproven().size() + 4, report.fromPacket().size() + report.leftOut().size(), "every original is accounted for");
        assertEquals(report.written(), report.ownOriginal() + report.otherOriginal());
        assertTrue(report.written() > 8000, "most of the archive is proven");
    }
}
