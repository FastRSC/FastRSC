package fastrsc.server.player;

import static org.junit.jupiter.api.Assertions.assertArrayEquals;
import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertThrows;
import static org.junit.jupiter.api.Assertions.assertTrue;

import fastrsc.server.rng.Stream;
import fastrsc.server.rng.Streams;
import fastrsc.world.config.ConfigException;
import java.awt.Font;
import java.io.IOException;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.HashSet;
import java.util.List;
import java.util.Set;
import java.util.stream.Collectors;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

/**
 * The runtime cache of generated pictures and its bounds: a word painted at most {@code variants} times, then one of
 * them sent; at most {@code files} files; upstream's prerendered names, which its loader reads. The cache is
 * a deliberate deviation (design §2, D-sleepword-cache).
 */
class SleepwordCacheTest {

    private static final SleepwordStrategy PLAIN = SleepwordStrategy.of(SleepwordStrategy.PLAIN, new Font[0], () -> new Font[0]);

    private static final List<String> lines = new ArrayList<>();

    private static byte[] serve(SleepwordCache cache, String word, Stream rng, boolean custom) {
        return cache.serve(PLAIN.name(), word, PLAIN.draw(word, rng), rng, custom, Runnable::run).join();
    }

    private static Set<String> names(Path dir) throws IOException {
        try (var s = Files.list(dir)) {
            return s.map(p -> p.getFileName().toString()).collect(Collectors.toCollection(java.util.TreeSet::new));
        }
    }

    @Test
    void aWordIsPaintedAtMostVariantsTimesThenOneOfThemIsSent(@TempDir Path dir) throws IOException {
        SleepwordCache cache = SleepwordCache.scanned(dir.resolve("cache"), 3, 1000);
        Stream rng = Streams.seeded(4).stream("sleepword", 1);
        Set<String> sent = new HashSet<>();
        for (int i = 0; i < 40; i++) {
            sent.add(java.util.HexFormat.of().formatHex(serve(cache, "salmon", rng, true)));
        }
        Path plain = dir.resolve("cache").resolve("plain");
        assertEquals(Set.of("sleep_salmon_0.png", "sleep_salmon_1.png", "sleep_salmon_2.png"), names(plain));
        assertEquals(3, sent.size(), "every picture sent is one of the three kept");
        for (String name : names(plain)) {
            assertTrue(sent.contains(java.util.HexFormat.of().formatHex(Files.readAllBytes(plain.resolve(name)))), name);
        }
        // An authentic client is sent a kept picture's run-length image, as for a prerendered file.
        byte[] rle = serve(cache, "salmon", rng, false);
        Set<String> images = new HashSet<>();
        for (Captcha.Prerendered p : Captcha.loadPrerendered(plain, "!INCORRECT!", "!SUDDENLY-AWOKE!")) {
            assertEquals("salmon", p.correctWord(), "upstream's loader reads the word from the name");
            images.add(java.util.HexFormat.of().formatHex(p.rle()));
        }
        assertTrue(images.contains(java.util.HexFormat.of().formatHex(rle)));
        assertEquals(3, cache.files());
    }

    @Test
    void theCacheHoldsAtMostItsFilesAndAWordPastItIsPaintedAndNotKept(@TempDir Path dir) throws IOException {
        SleepwordCache cache = SleepwordCache.scanned(dir.resolve("cache"), 2, 5);
        Stream rng = Streams.seeded(5).stream("sleepword", 1);
        for (String word : List.of("salmon", "cargo", "trout", "pike")) {
            for (int i = 0; i < 4; i++) {
                assertTrue(serve(cache, word, rng, true).length > 0);
            }
        }
        assertEquals(5, names(dir.resolve("cache").resolve("plain")).size());
        assertEquals(5, cache.files());
        assertEquals(Set.of(), names(dir.resolve("cache").resolve(".partial")), "no partial file is left");
    }

    @Test
    void aBootReadsWhatIsKeptAndCountsEveryFile(@TempDir Path dir) throws IOException {
        Path root = dir.resolve("cache");
        SleepwordCache first = SleepwordCache.scanned(root, 2, 100);
        Stream rng = Streams.seeded(6).stream("sleepword", 1);
        serve(first, "salmon", rng, true);
        serve(first, "salmon", rng, true);
        Files.writeString(root.resolve("plain").resolve("notes.txt"), "kept by hand");
        Files.write(root.resolve("plain").resolve("sleep_cargo_9.png"), new byte[] {1});
        byte[] kept0 = Files.readAllBytes(root.resolve("plain").resolve("sleep_salmon_0.png"));

        // Another JVM: the variants on disk are taken, the other files counted towards the bound.
        SleepwordCache again = SleepwordCache.scanned(root, 2, 4);
        assertEquals(4, again.files());
        byte[] sent = serve(again, "salmon", Streams.seeded(7).stream("sleepword", 1), true);
        assertTrue(java.util.Arrays.equals(kept0, sent) || java.util.Arrays.equals(Files.readAllBytes(root.resolve("plain").resolve("sleep_salmon_1.png")), sent));
        serve(again, "cargo", Streams.seeded(7).stream("sleepword", 1), true);
        assertEquals(4, again.files(), "full: cargo painted and not kept");
        assertEquals(Set.of("notes.txt", "sleep_cargo_9.png", "sleep_salmon_0.png", "sleep_salmon_1.png"), names(root.resolve("plain")));
    }

    @Test
    void aKeptFileThatCannotBeReadIsPaintedAgain(@TempDir Path dir) throws IOException {
        Path root = dir.resolve("cache");
        SleepwordCache cache = SleepwordCache.scanned(root, 1, 100);
        Stream rng = Streams.seeded(8).stream("sleepword", 1);
        byte[] first = serve(cache, "salmon", rng, true);
        Files.delete(root.resolve("plain").resolve("sleep_salmon_0.png"));
        byte[] again = cache.serve(PLAIN.name(), "salmon", PLAIN.draw("salmon", Streams.seeded(8).stream("sleepword", 1)),
                rng, true, Runnable::run).join();
        assertArrayEquals(first, again, "the same draws paint the same picture");
    }

    @Test
    void aDirectoryThatCannotBeMadeIsRefusedAndOneDirectoryIsOneCache(@TempDir Path dir) throws IOException {
        Path file = dir.resolve("file");
        Files.writeString(file, "x");
        assertThrows(ConfigException.class, () -> SleepwordCache.open(file.resolve("cache"), 2, 10, lines::add));
        SleepwordCache first = SleepwordCache.open(dir.resolve("cache"), 2, 10, lines::add);
        assertTrue(first == SleepwordCache.open(dir.resolve("cache").resolve("..").resolve("cache"), 2, 10, lines::add));
        assertThrows(ConfigException.class, () -> SleepwordCache.open(dir.resolve("cache"), 3, 10, lines::add), "other bounds");
    }

    /** Every generated word takes the variant's draw, kept or not, so the stream does not depend on the disk. */
    @Test
    void theDrawsDoNotDependOnWhatIsKept(@TempDir Path dir) throws IOException {
        SleepwordCache cache = SleepwordCache.scanned(dir.resolve("cache"), 2, 1000);
        Stream rng = Streams.seeded(9).stream("sleepword", 1);
        for (int i = 0; i < 6; i++) {
            long before = rng.counter();
            serve(cache, "salmon", rng, true);
            assertEquals(1 + 6 * "salmon".length() + 1, rng.counter() - before, "the strategy's draws and the variant's, sleep " + i);
        }
        // A word that is not letters alone is painted and never kept: it names no file.
        assertTrue(serve(cache, "../up", Streams.seeded(9).stream("sleepword", 2), true).length > 0);
        assertEquals(Set.of("plain", ".partial"), names(dir.resolve("cache")));
    }

    /** A kept file that is no picture is painted again for either client. */
    @Test
    void aDamagedKeptFileIsPaintedAgain(@TempDir Path dir) throws IOException {
        SleepwordCache cache = SleepwordCache.scanned(dir.resolve("cache"), 1, 1000);
        byte[] first = serve(cache, "salmon", Streams.seeded(8).stream("sleepword", 1), true);
        Files.write(dir.resolve("cache/plain/sleep_salmon_0.png"), java.util.Arrays.copyOf(first, 20));
        assertArrayEquals(first, serve(cache, "salmon", Streams.seeded(8).stream("sleepword", 1), true));
        byte[] rle = serve(cache, "salmon", Streams.seeded(8).stream("sleepword", 1), false);
        assertEquals(rle.length, SleepImage.length(rle));
    }

    /** Words served on many threads at once keep at most their variants, each file whole, and the count agrees. */
    @Test
    void manyThreadsKeepAtMostTheBounds(@TempDir Path dir) throws Exception {
        SleepwordCache cache = SleepwordCache.scanned(dir.resolve("cache"), 3, 10);
        java.util.concurrent.ExecutorService pool = java.util.concurrent.Executors.newFixedThreadPool(8);
        try {
            List<java.util.concurrent.CompletableFuture<byte[]>> sent = new ArrayList<>();
            Stream rng = Streams.seeded(10).stream("sleepword", 1);
            for (int i = 0; i < 200; i++) {
                String word = List.of("salmon", "cargo", "trout", "pike", "perch").get(i % 5);
                sent.add(cache.serve(PLAIN.name(), word, PLAIN.draw(word, rng), rng, i % 2 == 0, pool));
            }
            for (var f : sent) {
                assertTrue(f.get().length > 0);
            }
        } finally {
            pool.shutdown();
        }
        Set<String> kept = names(dir.resolve("cache/plain"));
        assertEquals(10, kept.size(), kept.toString());
        assertEquals(10, cache.files());
        for (String name : kept) {
            assertTrue(javax.imageio.ImageIO.read(dir.resolve("cache/plain").resolve(name).toFile()) != null, name + " is whole");
            assertTrue(Integer.parseInt(name.substring(name.lastIndexOf('_') + 1, name.length() - 4)) < 3, name);
        }
        assertEquals(Set.of(), names(dir.resolve("cache/.partial")));
    }
}
