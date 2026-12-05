package fastrsc.tools.sleepwords;

import fastrsc.server.player.Captcha;
import fastrsc.server.player.SleepImage;
import fastrsc.server.player.SleepwordList;
import fastrsc.server.player.SleepwordStrategy;
import fastrsc.server.rng.Streams;
import fastrsc.world.config.ConfigException;
import java.awt.Font;
import java.awt.image.BufferedImage;
import java.io.IOException;
import java.io.PrintStream;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.HashMap;
import java.util.List;
import java.util.Map;
import java.util.TreeMap;
import java.util.concurrent.ExecutorService;
import java.util.concurrent.Executors;
import java.util.concurrent.Future;
import java.util.function.Supplier;

/**
 * Bakes a set of prerendered sleep words: every word of a list, drawn {@code variants} times by a
 * {@link SleepwordStrategy}, written as upstream's prerendered files into a data root's
 * {@code conf/server/data/sleepwords/}, from which {@code DataRootTool --sleepwords} takes them. A world with
 * {@code load_prerendered_sleepwords} loads them as upstream does (CaptchaGenerator.java:90-140), so they are upstream's
 * own mode: one draw picks a file, the custom client is sent its bytes and an authentic client its run-length image, and
 * the answer is checked against the word its name gives (SleepHandler.java:53-64).
 *
 * <pre>
 * SleepwordBake bake &lt;data root&gt; &lt;out&gt; --strategy plain|noisy|colourful --seed &lt;n&gt; [--words &lt;file&gt;] [--variants &lt;n&gt;] [--custom-only]
 * SleepwordBake hashes &lt;sleepwords directory&gt; &lt;out.properties&gt;
 * </pre>
 *
 * <ul>
 *   <li>{@code bake}: the fonts are the data root's {@code conf/server/fonts}, the words {@code --words}' or its
 *   {@code conf/server/words.list}, each checked as {@code sleepword_words} is ({@link SleepwordList}). Each word's
 *   pictures come from its own stream under {@code --seed}, so a set is the same for the same seed, words, fonts and
 *   JDK. Files are named {@code sleep_<word>_<strategy>_<k>.png}. The written directory is read back by upstream's
 *   loader ({@link Captcha#loadPrerendered}) and every file proven: its word, its bytes, and for a monochrome strategy its
 *   run-length image, as the client decodes it, the picture pixel for pixel. A colourful set is refused without
 *   {@code --custom-only}: one set serves every client, and an authentic client is shown only its white letters.</li>
 *   <li>{@code hashes}: the bot's dictionary for a sleep word directory, {@code <hash>=<word>} per file whose name gives
 *   its word, the hash the 32-bit FNV-1 of the file's bytes, which is what the custom client is sent
 *   (headless-bot-java's {@code HashDictResolver}, read from {@code OPENRSC_SLEEPWORDS}).</li>
 * </ul>
 * A usage error exits 2; a refusal prints why and exits 1.
 */
public final class SleepwordBake {

    /** What {@code bake} wrote. */
    public record Baked(Path dir, int words, int files, long bytes) {

        public void print(PrintStream out) {
            out.printf("%d files, %d words, %,d bytes (%.1f MB) in %s, each read back by upstream's loader and proven%n", files, words, bytes,
                    bytes / 1e6, dir);
        }
    }

    private SleepwordBake() {}

    public static void main(String[] args) throws Exception {
        int code = run(args, System.out, System.err);
        if (code != 0) {
            System.exit(code);
        }
    }

    /** The command's exit code: 0 done, 1 refused, 2 a usage error. */
    public static int run(String[] args, PrintStream out, PrintStream err) throws IOException {
        if (args.length == 3 && args[0].equals("hashes")) {
            int n = hashes(Path.of(args[1]), Path.of(args[2]));
            out.println(n + " words written to " + args[2]);
            return 0;
        }
        if (args.length < 3 || !args[0].equals("bake")) {
            usage(err);
            return 2;
        }
        String strategy = null;
        Long seed = null;
        Path words = null;
        int variants = 1;
        boolean customOnly = false;
        for (int i = 3; i < args.length; i++) {
            String flag = args[i];
            if (flag.equals("--custom-only")) {
                customOnly = true;
                continue;
            }
            if (i + 1 >= args.length) {
                usage(err);
                return 2;
            }
            String value = args[++i];
            try {
                switch (flag) {
                    case "--strategy" -> strategy = value;
                    case "--seed" -> seed = Long.parseLong(value);
                    case "--words" -> words = Path.of(value);
                    case "--variants" -> variants = Integer.parseInt(value);
                    default -> {
                        usage(err);
                        return 2;
                    }
                }
            } catch (NumberFormatException e) {
                usage(err);
                return 2;
            }
        }
        if (strategy == null || seed == null || variants < 1 || variants > 1000) {
            usage(err);
            return 2;
        }
        try {
            bake(Path.of(args[1]), Path.of(args[2]), strategy, seed, words, variants, customOnly).print(out);
            return 0;
        } catch (IllegalArgumentException | ConfigException e) {
            err.println(e.getMessage());
            return 1;
        }
    }

    private static void usage(PrintStream err) {
        err.println("usage: SleepwordBake bake <data root> <out> --strategy " + String.join("|", SleepwordStrategy.NAMES)
                + " --seed <n> [--words <file>] [--variants <1 to 1000>] [--custom-only]");
        err.println("       SleepwordBake hashes <sleepwords directory> <out.properties>");
    }

    /**
     * Bakes the set into {@code out}'s {@code conf/server/data/sleepwords/}, which must be new or empty.
     *
     * @param words the word list; null for the data root's {@code words.list}
     * @throws IllegalArgumentException for a strategy that is not one, a colourful one without {@code customOnly}, or an
     *     output directory that holds files
     * @throws ConfigException for a word list that is not one
     */
    public static Baked bake(Path dataRoot, Path out, String strategy, long seed, Path words, int variants, boolean customOnly)
            throws IOException {
        List<String> list = SleepwordList.read(words != null ? words : dataRoot.resolve("conf").resolve("server").resolve("words.list"));
        Streams streams = Streams.seeded(seed);
        streams.untracked();
        Font[] fonts = Captcha.fonts(dataRoot);
        Font[] sized = Captcha.sized(fonts, streams);
        SleepwordStrategy s = SleepwordStrategy.of(strategy, fonts, () -> sized);
        if (!s.monochrome() && !customOnly) {
            throw new IllegalArgumentException("a " + strategy + " set shows an authentic client only its white letters, and one set serves"
                    + " every client: bake a monochrome strategy, or pass --custom-only for a world only custom clients play on");
        }
        Path dir = SleepwordsDir.of(out);
        SleepwordsDir.makeEmpty(dir);

        // Every draw on this thread, word by word, each word on a stream of its own; the painting after, in parallel.
        Map<String, Supplier<BufferedImage>> pictures = new TreeMap<>();
        Map<String, String> wordOf = new HashMap<>();
        for (int w = 0; w < list.size(); w++) {
            String word = list.get(w);
            fastrsc.server.rng.Stream rng = streams.stream("sleepword-bake", w);
            for (int k = 0; k < variants; k++) {
                String name = "sleep_" + word + "_" + s.name() + "_" + k + ".png";
                pictures.put(name, s.draw(word, rng));
                wordOf.put(name, word);
            }
        }
        Map<String, boolean[]> painted = paint(pictures, dir, s.monochrome());

        // Read back as a world reads it, and proven file by file.
        List<Captcha.Prerendered> loaded = Captcha.loadPrerendered(dir, "!INCORRECT!", "!SUDDENLY-AWOKE!");
        if (loaded.size() != pictures.size()) {
            throw new IllegalStateException("the loader read " + loaded.size() + " files of the " + pictures.size() + " written");
        }
        long bytes = 0;
        for (Captcha.Prerendered p : loaded) {
            String word = wordOf.get(p.filename());
            if (word == null || !p.knowTheCorrectWord() || !p.correctWord().equals(word)) {
                throw new IllegalStateException(p.filename() + ": the loader reads the word " + p.correctWord() + ", not " + word);
            }
            if (!Arrays.equals(p.png(), Files.readAllBytes(dir.resolve(p.filename())))) {
                throw new IllegalStateException(p.filename() + ": the loader's bytes are not the file's");
            }
            if (SleepImage.length(p.rle()) != p.rle().length) {
                throw new IllegalStateException(p.filename() + ": its run-length image is not the client's whole image");
            }
            if (s.monochrome() && !Arrays.equals(SleepImage.decode(p.rle()), painted.get(p.filename()))) {
                throw new IllegalStateException(p.filename() + ": an authentic client would not be shown the picture");
            }
            bytes += p.png().length;
        }
        return new Baked(dir, list.size(), loaded.size(), bytes);
    }

    /**
     * Paints and writes every picture, on as many threads as there are processors; returns, with {@code keep}, each one's
     * pixels as the authentic client would draw them, by file name.
     */
    private static Map<String, boolean[]> paint(Map<String, Supplier<BufferedImage>> pictures, Path dir, boolean keep) throws IOException {
        ExecutorService pool = Executors.newFixedThreadPool(Math.max(1, Runtime.getRuntime().availableProcessors()));
        try {
            Map<String, Future<boolean[]>> futures = new TreeMap<>();
            for (Map.Entry<String, Supplier<BufferedImage>> e : pictures.entrySet()) {
                futures.put(e.getKey(), pool.submit(() -> {
                    BufferedImage image = e.getValue().get();
                    Files.write(dir.resolve(e.getKey()), SleepImage.png(image));
                    return keep ? white(image) : null;
                }));
            }
            Map<String, boolean[]> painted = new HashMap<>();
            for (Map.Entry<String, Future<boolean[]>> e : futures.entrySet()) {
                try {
                    painted.put(e.getKey(), e.getValue().get());
                } catch (InterruptedException ex) {
                    Thread.currentThread().interrupt();
                    throw new IOException("interrupted", ex);
                } catch (java.util.concurrent.ExecutionException ex) {
                    throw ex.getCause() instanceof IOException io ? io : new IOException(ex.getCause());
                }
            }
            return painted;
        } finally {
            pool.shutdownNow();
        }
    }

    /** The picture's pixels as the authentic client draws them: white where it is, black elsewhere. */
    private static boolean[] white(BufferedImage picture) {
        boolean[] white = new boolean[SleepImage.WIDTH * SleepImage.HEIGHT];
        for (int y = 0; y < SleepImage.HEIGHT; y++) {
            for (int x = 0; x < SleepImage.WIDTH; x++) {
                white[y * SleepImage.WIDTH + x] = (picture.getRGB(x, y) & 0xFFFFFF) == 0xFFFFFF;
            }
        }
        return white;
    }

    /**
     * Writes the bot's dictionary of {@code dir}: per file whose name gives its word, as upstream's loader reads it, the
     * FNV-1 hash of its bytes and the word. Returns how many it wrote.
     *
     * @throws IllegalArgumentException for two files of one hash and different words
     */
    public static int hashes(Path dir, Path out) throws IOException {
        TreeMap<Long, String> dict = new TreeMap<>();
        for (Captcha.Prerendered p : Captcha.loadPrerendered(dir, "!INCORRECT!", "!SUDDENLY-AWOKE!")) {
            if (!p.knowTheCorrectWord() || p.png() == null) {
                continue;
            }
            long hash = Integer.toUnsignedLong(fnv1(p.png()));
            String before = dict.putIfAbsent(hash, p.correctWord());
            if (before != null && !before.equals(p.correctWord())) {
                throw new IllegalArgumentException(p.filename() + " has the hash of a file of the word " + before);
            }
        }
        List<String> lines = new ArrayList<>();
        lines.add("# Sleep words by the FNV-1 hash of the bytes the custom client is sent: " + dir.getFileName());
        dict.forEach((h, w) -> lines.add(h + "=" + w));
        Files.write(out, lines, StandardCharsets.UTF_8);
        return dict.size();
    }

    /** headless-bot-java's {@code HashDictResolver.fnv1_32}: per byte, multiply by the prime, then xor. */
    static int fnv1(byte[] data) {
        int hash = 0x811c9dc5;
        for (byte b : data) {
            hash *= 16777619;
            hash ^= b & 0xff;
        }
        return hash;
    }
}
