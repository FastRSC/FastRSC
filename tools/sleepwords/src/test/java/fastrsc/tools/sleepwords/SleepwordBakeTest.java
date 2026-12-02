package fastrsc.tools.sleepwords;

import static org.junit.jupiter.api.Assertions.assertArrayEquals;
import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertThrows;
import static org.junit.jupiter.api.Assertions.assertTrue;

import fastrsc.server.player.Captcha;
import fastrsc.server.player.SleepImage;
import java.io.ByteArrayOutputStream;
import java.io.IOException;
import java.io.PrintStream;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.List;
import java.util.Map;
import java.util.Properties;
import java.util.TreeMap;
import java.util.stream.Stream;
import org.junit.jupiter.api.Assumptions;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

/**
 * {@link SleepwordBake}: a set baked for a word list, read back by upstream's loader, the same for the same seed; the
 * bot's dictionary of a set. With {@code -Psleepwords.archive}, the dictionary of the archive's own pictures is the
 * bot's bundled one.
 */
class SleepwordBakeTest {

    /** Upstream's data root (its conf/server: fonts and words.list), which the build pool ships. */
    private static final Path UPSTREAM = Path.of(System.getProperty("user.home"), "projects", "openrsc", "openrsc-upstream", "server");

    /** A data root holding upstream's font, or none when the checkout is missing (the JDK's font drawn). */
    private static Path dataRoot(Path dir) throws IOException {
        Path root = dir.resolve("root");
        Path fonts = Files.createDirectories(root.resolve("conf/server/fonts"));
        Path font = UPSTREAM.resolve("conf/server/fonts/runescape_uf.ttf");
        if (Files.isRegularFile(font)) {
            Files.copy(font, fonts.resolve("runescape_uf.ttf"));
        }
        Files.writeString(root.resolve("conf/server/words.list"), "salmon\ncargo\ntrout\n");
        return root;
    }

    private static Map<String, byte[]> files(Path dir) throws IOException {
        Map<String, byte[]> out = new TreeMap<>();
        try (Stream<Path> s = Files.list(dir)) {
            for (Path f : s.toList()) {
                out.put(f.getFileName().toString(), Files.readAllBytes(f));
            }
        }
        return out;
    }

    @Test
    void aBakedSetIsUpstreamsPrerenderedFormatAndTheSameForTheSameSeed(@TempDir Path dir) throws IOException {
        Path root = dataRoot(dir);
        SleepwordBake.Baked baked = SleepwordBake.bake(root, dir.resolve("a"), "noisy", 42, null, 2, false);
        assertEquals(3, baked.words());
        assertEquals(6, baked.files());
        Path set = dir.resolve("a/conf/server/data/sleepwords");
        assertEquals(set.toRealPath(), baked.dir());
        Map<String, byte[]> a = files(set);
        assertEquals(List.of("sleep_cargo_noisy_0.png", "sleep_cargo_noisy_1.png", "sleep_salmon_noisy_0.png", "sleep_salmon_noisy_1.png",
                "sleep_trout_noisy_0.png", "sleep_trout_noisy_1.png"), List.copyOf(a.keySet()));

        // Upstream's loader reads each file's word from its name, and its run-length image is the whole client image.
        List<Captcha.Prerendered> loaded = Captcha.loadPrerendered(set, "!INCORRECT!", "!SUDDENLY-AWOKE!");
        assertEquals(6, loaded.size());
        for (Captcha.Prerendered p : loaded) {
            assertTrue(p.knowTheCorrectWord());
            assertEquals(p.filename().substring(6, p.filename().indexOf('_', 6)), p.correctWord());
            assertArrayEquals(a.get(p.filename()), p.png());
            assertEquals(p.rle().length, SleepImage.length(p.rle()));
        }

        SleepwordBake.bake(root, dir.resolve("b"), "noisy", 42, null, 2, false);
        Map<String, byte[]> b = files(dir.resolve("b/conf/server/data/sleepwords"));
        for (String name : a.keySet()) {
            assertArrayEquals(a.get(name), b.get(name), name + ": the same seed bakes the same bytes");
        }
        SleepwordBake.bake(root, dir.resolve("c"), "noisy", 43, null, 2, false);
        Map<String, byte[]> c = files(dir.resolve("c/conf/server/data/sleepwords"));
        assertFalse(java.util.Arrays.equals(a.get("sleep_cargo_noisy_0.png"), c.get("sleep_cargo_noisy_0.png")), "another seed, another set");
        assertFalse(java.util.Arrays.equals(a.get("sleep_cargo_noisy_0.png"), a.get("sleep_cargo_noisy_1.png")), "two variants differ");
    }

    @Test
    void theCommandRefusesWhatItCannotBake(@TempDir Path dir) throws IOException {
        Path root = dataRoot(dir);
        ByteArrayOutputStream err = new ByteArrayOutputStream();
        PrintStream e = new PrintStream(err, true, StandardCharsets.UTF_8);
        PrintStream o = new PrintStream(new ByteArrayOutputStream(), true, StandardCharsets.UTF_8);
        String out = dir.resolve("out").toString();
        assertEquals(2, SleepwordBake.run(new String[] {"bake", root.toString(), out, "--seed", "1"}, o, e), "no strategy");
        assertEquals(2, SleepwordBake.run(new String[] {"bake", root.toString(), out, "--strategy", "plain", "--seed", "x"}, o, e));
        assertEquals(1, SleepwordBake.run(new String[] {"bake", root.toString(), out, "--strategy", "wavy", "--seed", "1"}, o, e));
        assertEquals(1, SleepwordBake.run(new String[] {"bake", root.toString(), out, "--strategy", "colourful", "--seed", "1"}, o, e));
        assertTrue(err.toString(StandardCharsets.UTF_8).contains("white letters"));
        Files.writeString(dir.resolve("bad.txt"), "salmon\nsalmon\n");
        assertEquals(1, SleepwordBake.run(new String[] {"bake", root.toString(), out, "--strategy", "plain", "--seed", "1", "--words",
                dir.resolve("bad.txt").toString()}, o, e));
        assertTrue(err.toString(StandardCharsets.UTF_8).contains("repeats"));

        // A colourful set is drawn in upstream's font.
        Assumptions.assumeTrue(Files.isRegularFile(root.resolve("conf/server/fonts/runescape_uf.ttf")), "no upstream checkout");
        assertEquals(0, SleepwordBake.run(new String[] {"bake", root.toString(), out, "--strategy", "colourful", "--seed", "1",
                "--custom-only"}, o, e));
        assertEquals(1, SleepwordBake.run(new String[] {"bake", root.toString(), out, "--strategy", "plain", "--seed", "1"}, o, e),
                "a directory that holds files");
    }

    /** The dictionary: per file whose name gives its word, the bot's FNV-1 hash of its bytes. */
    @Test
    void theDictionaryHashesEachFileTheBotsWay(@TempDir Path dir) throws IOException {
        assertEquals(0x811c9dc5, SleepwordBake.fnv1(new byte[0]));
        assertEquals((int) 3671647190L, SleepwordBake.fnv1("sleep".getBytes(StandardCharsets.US_ASCII)));
        Path set = Files.createDirectories(dir.resolve("set"));
        Files.write(set.resolve("sleep_salmon_x_1.png"), new byte[] {1, 2});
        Files.write(set.resolve("sleep_!INCORRECT!cargo_x_1.png"), new byte[] {3});
        Files.write(set.resolve("trout.png"), new byte[] {4});
        Path out = dir.resolve("dict.properties");
        assertEquals(2, SleepwordBake.hashes(set, out));
        Properties p = new Properties();
        p.load(Files.newBufferedReader(out));
        assertEquals("salmon", p.getProperty(Long.toString(Integer.toUnsignedLong(SleepwordBake.fnv1(new byte[] {1, 2})))));
        assertEquals("trout", p.getProperty(Long.toString(Integer.toUnsignedLong(SleepwordBake.fnv1(new byte[] {4})))));
        Files.write(set.resolve("sleep_pike_x_1.png"), new byte[] {1, 2});
        assertThrows(IllegalArgumentException.class, () -> SleepwordBake.hashes(set, out), "one hash, two words");
    }

    /**
     * The archive's pictures installed verbatim ({@code SleepwordPictures --verbatim}), hashed as the tool hashes a set,
     * are the bot's bundled dictionary, headless-bot-java's {@code core/src/main/resources/sleep/words.json}: a world
     * given them sends the custom client the bytes the bots know.
     */
    @Test
    void theVerbatimArchiveSetsDictionaryIsTheBotsBundledOne(@TempDir Path dir) throws IOException {
        String archive = System.getProperty("sleepwords.archive", "");
        Path bundled = Path.of(System.getProperty("user.home"), "projects", "openrsc", "headless-bot-java", "core", "src", "main",
                "resources", "sleep", "words.json");
        Assumptions.assumeTrue(!archive.isEmpty() && Files.isRegularFile(bundled), "no sleepwords.archive or bot checkout");
        int copied = SleepwordPictures.verbatim(Path.of(archive), dir.resolve("root"));
        assertTrue(copied > 8000, copied + " pictures");
        Path out = dir.resolve("dict.properties");
        SleepwordBake.hashes(dir.resolve("root/conf/server/data/sleepwords"), out);
        Properties p = new Properties();
        p.load(Files.newBufferedReader(out));
        Map<String, String> ours = new TreeMap<>();
        p.stringPropertyNames().forEach(k -> ours.put(k, p.getProperty(k)));
        Map<String, String> bots = new TreeMap<>();
        String json = Files.readString(bundled);
        java.util.regex.Matcher m = java.util.regex.Pattern.compile("\"(\\d+)\"\\s*:\\s*\"([^\"]*)\"").matcher(json);
        while (m.find()) {
            bots.put(m.group(1), m.group(2));
        }
        assertEquals(bots, ours);
    }

    /** Every packet the original servers sent, as the archive holds them, decodes whole and encodes back to its bytes. */
    @Test
    void theArchivesPacketsEncodeAsTheOriginalServersEncodedThem() throws IOException {
        String archive = System.getProperty("sleepwords.archive", "");
        Assumptions.assumeTrue(!archive.isEmpty() && Files.isDirectory(Path.of(archive, "RLE.packet.data")), "no sleepwords.archive");
        List<String> wrong = new ArrayList<>();
        int n = 0;
        try (Stream<Path> s = Files.list(Path.of(archive, "RLE.packet.data"))) {
            for (Path f : s.sorted().toList()) {
                byte[] packet = Files.readAllBytes(f);
                n++;
                try {
                    if (SleepImage.length(packet) != packet.length || !java.util.Arrays.equals(packet, SleepImage.encode(SleepImage.decode(packet)))) {
                        wrong.add(f.getFileName().toString());
                    }
                } catch (IllegalArgumentException e) {
                    wrong.add(f.getFileName() + ": " + e.getMessage());
                }
            }
        }
        System.out.println(n + " packets, " + wrong.size() + " not re-encoded exactly: " + wrong);
        assertTrue(n > 8000, n + " packets");
        assertEquals(List.of(), wrong);
    }
}
