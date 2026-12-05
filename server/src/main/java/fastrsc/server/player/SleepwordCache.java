package fastrsc.server.player;

import fastrsc.server.rng.Stream;
import fastrsc.world.config.ConfigException;
import java.awt.image.BufferedImage;
import java.io.ByteArrayInputStream;
import java.io.IOException;
import java.nio.file.Files;
import java.nio.file.LinkOption;
import java.nio.file.Path;
import java.nio.file.StandardCopyOption;
import java.util.Map;
import java.util.concurrent.CompletableFuture;
import java.util.concurrent.ConcurrentHashMap;
import java.util.concurrent.Executor;
import java.util.concurrent.atomic.AtomicBoolean;
import java.util.concurrent.atomic.AtomicInteger;
import java.util.function.Consumer;
import java.util.function.Supplier;
import java.util.regex.Matcher;
import java.util.regex.Pattern;
import javax.imageio.ImageIO;

/**
 * Generated sleep word pictures kept on disk ({@code sleepword_cache}) and sent again, so a word is painted at most
 * {@code variants} times. A deliberate deviation (design §2, D-sleepword-cache): upstream paints every generated word
 * afresh (CaptchaGenerator.java:83-87, :337-361).
 *
 * <p>Each strategy's pictures are a directory of their own, {@code <cache>/<strategy>/sleep_<word>_<k>.png} for k below
 * {@code variants}: upstream's prerendered names and format (CaptchaGenerator.java:90-140), so a monochrome strategy's
 * directory can be a data root's {@code sleepwords/} as it stands. A word's picture is painted and kept until it has
 * {@code variants}; from then on one of them is read and sent, the custom client the file and an authentic client its
 * run-length image, as for a prerendered file. Which one is drawn on the player's stream for every word, kept or not, so
 * the draws a sleep takes never depend on the disk or on the render threads. The cache holds at most {@code files}
 * files, counted over every strategy's directory as found when it is opened and as written since, so at most
 * {@code min(files, words × variants × strategies)}; past it, pictures are painted and not kept, as is a word that is
 * not letters a to z alone (upstream's list unchecked). Files are written whole (under {@code .partial/}, then moved
 * into place); a kept file that cannot be read as a picture is painted again. One JVM opens a directory once and its
 * worlds share it, a world booting again included; another JVM's writes are taken when it next opens it. A write that
 * fails stops the writes until the JVM restarts, logged once.
 */
final class SleepwordCache {

    private static final Pattern NAME = Pattern.compile("sleep_([a-z]+)_(\\d+)\\.png");
    private static final Pattern WORD = Pattern.compile("[a-z]{1,64}");
    private static final String PARTIAL = ".partial";
    /** How old a file left in {@code .partial/} is before an opening deletes it: older than any write in flight. */
    private static final long STALE_MS = 3_600_000;

    /** One JVM's caches, by directory. */
    private static final Map<Path, SleepwordCache> OPEN = new ConcurrentHashMap<>();

    private final Path dir;
    private final int variants;
    private final int maxFiles;
    private final AtomicInteger files = new AtomicInteger();
    private final AtomicBoolean writes = new AtomicBoolean(true);
    /** Per strategy and word, the variants on disk and those being written. */
    private final Map<String, Map<String, Slots>> slots = new ConcurrentHashMap<>();
    /** What the opening found, for each world's boot line. */
    private String found;

    private SleepwordCache(Path dir, int variants, int maxFiles) {
        this.dir = dir;
        this.variants = variants;
        this.maxFiles = maxFiles;
    }

    /**
     * The cache in {@code dir}, made when missing, its pictures read at its first opening in this JVM; the opening's
     * findings logged to {@code log}.
     *
     * @throws ConfigException for a directory that cannot be made or read, or one this JVM opened with other bounds
     */
    static SleepwordCache open(Path dir, int variants, int maxFiles, Consumer<String> log) {
        Path abs = dir.toAbsolutePath().normalize();
        SleepwordCache c = OPEN.computeIfAbsent(abs, d -> scanned(d, variants, maxFiles));
        if (c.variants != variants || c.maxFiles != maxFiles) {
            throw new ConfigException("sleepword_cache " + abs + " is open in this JVM with " + c.variants + " variants and " + c.maxFiles
                    + " files; every world naming it names those");
        }
        log.accept(c.found);
        return c;
    }

    /** A cache of {@code dir} read afresh, as another JVM opens it. */
    static SleepwordCache scanned(Path dir, int variants, int maxFiles) {
        SleepwordCache c = new SleepwordCache(dir.toAbsolutePath().normalize(), variants, maxFiles);
        c.scan();
        return c;
    }

    private void scan() {
        try {
            Path partial = Files.createDirectories(dir.resolve(PARTIAL));
            long stale = System.currentTimeMillis() - STALE_MS;
            try (java.util.stream.Stream<Path> left = Files.list(partial)) {
                for (Path f : (Iterable<Path>) left::iterator) {
                    if (Files.getLastModifiedTime(f, LinkOption.NOFOLLOW_LINKS).toMillis() < stale) {
                        Files.deleteIfExists(f);
                    }
                }
            }
            int all = 0;
            int kept = 0;
            try (java.util.stream.Stream<Path> strategies = Files.list(dir)) {
                for (Path s : (Iterable<Path>) strategies::iterator) {
                    String strategy = s.getFileName().toString();
                    if (!Files.isDirectory(s, LinkOption.NOFOLLOW_LINKS) || strategy.equals(PARTIAL)) {
                        continue;
                    }
                    try (java.util.stream.Stream<Path> pictures = Files.list(s)) {
                        for (Path f : (Iterable<Path>) pictures::iterator) {
                            all++;
                            Matcher m = NAME.matcher(f.getFileName().toString());
                            if (m.matches() && m.group(2).length() <= 2 && Files.isRegularFile(f, LinkOption.NOFOLLOW_LINKS)) {
                                int k = Integer.parseInt(m.group(2));
                                if (k < variants) {
                                    slots(strategy, m.group(1)).written(k);
                                    kept++;
                                }
                            }
                        }
                    }
                }
            }
            files.set(all);
            found = "sleepword cache " + dir + ": " + kept + " pictures of " + all + " files, up to " + variants + " a word and "
                    + maxFiles + " files";
        } catch (IOException e) {
            throw new ConfigException("sleepword_cache " + dir + ": cannot be made or read (" + e + ")");
        }
    }

    private Slots slots(String strategy, String word) {
        return slots.computeIfAbsent(strategy, s -> new ConcurrentHashMap<>()).computeIfAbsent(word, w -> new Slots());
    }

    /**
     * A generated word's bytes for the client: once the word has every variant, the one drawn on {@code rng}, read on
     * {@code executor}; else {@code picture} painted there, and kept when there is room. The draw is made here, on the
     * game thread, whether or not it is used.
     */
    CompletableFuture<byte[]> serve(String strategy, String word, Supplier<BufferedImage> picture, Stream rng, boolean custom,
            Executor executor) {
        int variant = rng.nextInt(variants);
        if (!WORD.matcher(word).matches()) {
            return CompletableFuture.supplyAsync(() -> bytes(picture.get(), null, custom), executor);
        }
        Slots s = slots(strategy, word);
        if (s.full(variants)) {
            Path file = file(strategy, word, variant);
            return CompletableFuture.supplyAsync(() -> {
                try {
                    byte[] png = Files.readAllBytes(file);
                    BufferedImage read = ImageIO.read(new ByteArrayInputStream(png));
                    if (read != null) {
                        return custom ? png : SleepImage.runLength(read);
                    }
                } catch (IOException | RuntimeException e) {
                    // Painted afresh below.
                }
                return bytes(picture.get(), null, custom);
            }, executor);
        }
        int claimed = writes.get() && files.get() < maxFiles ? s.claim(variants) : -1;
        if (claimed >= 0 && files.incrementAndGet() > maxFiles) {
            files.decrementAndGet();
            s.release(claimed);
            claimed = -1;
        }
        int k = claimed;
        return CompletableFuture.supplyAsync(() -> {
            byte[] png;
            BufferedImage image;
            try {
                image = picture.get();
                png = SleepImage.png(image);
            } catch (RuntimeException | Error e) {
                if (k >= 0) {
                    s.release(k);
                    files.decrementAndGet();
                }
                throw e;
            }
            if (k >= 0) {
                keep(strategy, word, k, png, s);
            }
            return bytes(image, png, custom);
        }, executor);
    }

    /** The client's bytes of a picture: the custom client's PNG ({@code png} when made already), else its run-length image. */
    private static byte[] bytes(BufferedImage image, byte[] png, boolean custom) {
        if (!custom) {
            return SleepImage.runLength(image);
        }
        return png != null ? png : SleepImage.png(image);
    }

    private void keep(String strategy, String word, int k, byte[] png, Slots s) {
        Path target = file(strategy, word, k);
        Path partial = null;
        try {
            Files.createDirectories(target.getParent());
            partial = Files.createTempFile(dir.resolve(PARTIAL), "sleep", ".png");
            Files.write(partial, png);
            Files.move(partial, target, StandardCopyOption.ATOMIC_MOVE, StandardCopyOption.REPLACE_EXISTING);
            s.written(k);
        } catch (IOException e) {
            s.release(k);
            files.decrementAndGet();
            if (partial != null) {
                try {
                    Files.deleteIfExists(partial);
                } catch (IOException ignored) {
                    // Left in .partial/, which no loader reads, until a later opening finds it stale.
                }
            }
            if (writes.getAndSet(false)) {
                System.err.println("sleepword cache " + dir + ": a write failed, so pictures are no longer kept (" + e + ")");
            }
        }
    }

    private Path file(String strategy, String word, int k) {
        return dir.resolve(strategy).resolve("sleep_" + word + "_" + k + ".png");
    }

    /** The files the cache counts, for a test. */
    int files() {
        return files.get();
    }

    /** One word's variants: those on disk and those claimed for a write, a bit each. */
    private static final class Slots {
        private long written;
        private long claimed;

        synchronized boolean full(int variants) {
            return Long.bitCount(written) >= variants;
        }

        /** A variant neither on disk nor being written, now claimed; -1 for none. */
        synchronized int claim(int variants) {
            long free = ~(written | claimed) & (variants == 64 ? -1L : (1L << variants) - 1);
            if (free == 0) {
                return -1;
            }
            int k = Long.numberOfTrailingZeros(free);
            claimed |= 1L << k;
            return k;
        }

        synchronized void written(int k) {
            written |= 1L << k;
            claimed &= ~(1L << k);
        }

        synchronized void release(int k) {
            claimed &= ~(1L << k);
        }
    }
}
