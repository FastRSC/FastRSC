package fastrsc.server.player;

import fastrsc.server.model.GameWorld;
import fastrsc.server.model.player.Player;
import fastrsc.server.rng.Stream;
import java.util.concurrent.CompletableFuture;
import java.awt.Color;
import java.awt.Font;
import java.awt.Graphics2D;
import java.awt.image.BufferedImage;
import java.io.BufferedReader;
import java.io.ByteArrayOutputStream;
import java.io.File;
import java.io.IOException;
import java.io.InputStream;
import java.io.UncheckedIOException;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.List;
import javax.imageio.ImageIO;

/**
 * Upstream's {@code CaptchaGenerator} (util/rsc/CaptchaGenerator.java) for one world: the word a moderator
 * queued for the player when there is one, else a sleep word drawn from the prerendered images when the data
 * root has them, else for the custom client a word of {@code words.list} drawn and rendered as upstream renders
 * it and for an authentic client the fixed "asleep"; every draw on (sleepword, player).
 */
public final class Captcha {

    /** The colours a generated word's letters are drawn in (CaptchaGenerator.java:37-47). */
    private static final Color[] COLOURS = {
        Color.GREEN, Color.WHITE, Color.RED, Color.PINK, Color.CYAN, Color.MAGENTA, Color.YELLOW,
    };

    /** The colours, for a test. */
    static Color[] colours() {
        return COLOURS.clone();
    }

    /**
     * {@code PrerenderedSleepword} (PrerenderedSleepword.java:6-19): a file's name, the word its name gives, the
     * file's bytes, which the custom client is sent, and its run-length image, which an authentic client is.
     */
    public record Prerendered(String filename, String correctWord, boolean knowTheCorrectWord, byte[] png, byte[] rle) {}

    /**
     * The sleep word a moderator queued for a player and who queued it ({@code Player.queuedSleepword},
     * {@code queuedSleepwordSender}, Player.java:144-145), which content's view of the player holds
     * ({@code ::queuesleepword}, Moderator.java:1100-1148).
     */
    public interface Queue {
        /** The queued word; null for none. */
        Prerendered queued();

        void clearQueued();

        /** {@code queuedSleepwordSender.message}; nothing when it fails, the moderator having logged out. */
        void tellQueuer(String line);

        /** {@code queuedSleepwordSender.playerServerMessage(MessageType.QUEST, …)}, failing as quietly. */
        void tellQueuerQuest(String line);
    }

    /** The player's queue while it holds a word; null otherwise. */
    static Queue queue(Player p) {
        return p.content instanceof Queue q && q.queued() != null ? q : null;
    }

    private final GameWorld world;
    private final List<String> words;
    /** The fonts before sizing, in file-name order (reference CaptchaGenerator.java:403-416). */
    private final Font[] unsized;
    private final List<Prerendered> prerendered;
    private final List<Prerendered> special;
    private Font[] sized;
    private int sizedGeneration = -1;
    private final SleepwordSettings settings;
    /** The strategy of a generated word for the custom client, and for an authentic one; null for upstream's. */
    private final SleepwordStrategy custom;
    private final SleepwordStrategy authentic;
    /** Where generated pictures are kept and taken again; null for none. */
    private final SleepwordCache cache;

    /** Upstream's sleep words: {@link SleepwordSettings#UPSTREAM}. */
    public Captcha(GameWorld world, Path dataRoot) {
        this(world, dataRoot, SleepwordSettings.UPSTREAM);
    }

    /**
     * @throws fastrsc.world.config.ConfigException for a word list {@code sleepwords} names that is not one
     *     ({@link SleepwordList}), or a cache directory that cannot be made
     */
    public Captcha(GameWorld world, Path dataRoot, SleepwordSettings sleepwords) {
        this.world = world;
        Path server = dataRoot.resolve("conf").resolve("server");
        // A word list of the operator's, a deliberate deviation (design §2, D-sleepword-words): upstream draws from
        // words.list (CaptchaGenerator.java:368-375).
        this.words = sleepwords.words().isPresent() ? SleepwordList.read(sleepwords.wordsFile(dataRoot))
                : readWords(server.resolve("words.list"));
        this.unsized = loadFonts(server.resolve("fonts"));
        this.settings = sleepwords;
        // Upstream's colourful picture is drawn as a strategy too when the cache keeps it.
        this.custom = sleepwords.customStrategy().or(() -> sleepwords.cache().map(c -> SleepwordStrategy.COLOURFUL))
                .map(n -> SleepwordStrategy.of(n, unsized, this::fonts)).orElse(null);
        this.authentic = sleepwords.authenticStrategy().map(n -> SleepwordStrategy.of(n, unsized, this::fonts)).orElse(null);
        this.cache = sleepwords.cache().isPresent()
                ? SleepwordCache.open(sleepwords.cacheDir(dataRoot), sleepwords.cacheVariants(), sleepwords.cacheFiles(), world::log)
                : null;
        // Server.java:391-401: each list where the conf asks for it.
        this.prerendered = world.config.game().loadPrerenderedSleepwords()
                ? loadPrerendered(server.resolve("data").resolve("sleepwords"), "!INCORRECT!", "!SUDDENLY-AWOKE!")
                : List.of();
        this.special = world.config.game().loadSpecialPrerenderedSleepwords()
                ? loadPrerendered(server.resolve("data").resolve("specialsleepwords"), "!ACCEPTANY!")
                : List.of();
    }

    /** {@code usingPrerenderedSleepwords}: the data root held at least one image. */
    public boolean usingPrerendered() {
        return !prerendered.isEmpty();
    }

    /** {@code usingPrerenderedSleepwordsSpecial}: the data root held at least one special image. */
    public boolean usingSpecial() {
        return !special.isEmpty();
    }

    public Prerendered prerendered(int index) {
        return prerendered.get(index);
    }

    /** {@code prerenderedSleepwords}, in the order their indices count. */
    public List<Prerendered> prerendered() {
        return prerendered;
    }

    /** {@code prerenderedSleepwordsSpecial}, in the order their indices count. */
    public List<Prerendered> special() {
        return special;
    }

    /**
     * {@code CaptchaGenerator.generateCaptcha} (CaptchaGenerator.java:49-88): the image's bytes, a custom client's
     * the file's and an authentic client's the run-length image; the word or the image's index kept on the player,
     * a generated word's index by {@link #wordIndex}. A queued word is sent as it is, nothing drawn and nothing kept,
     * and its moderator told (CaptchaGenerator.java:52-63).
     */
    public byte[] generate(Player p) {
        return generateLater(p).join();
    }

    /**
     * {@link #generate}, the image to come: every draw is made here, in {@link #generate}'s order, and a generated
     * word is then drawn and encoded on {@link #renderers}, which nothing but the draws made here reaches.
     */
    public CompletableFuture<byte[]> generateLater(Player p) {
        Stream rng = world.streams.stream("sleepword", p.usernameHash);
        boolean custom = p.profile.customSleepCaptcha();
        Queue queue = queue(p);
        if (!prerendered.isEmpty() || (queue != null && !special.isEmpty())) {
            if (queue != null) {
                queue.tellQueuer(p.username + " is now seeing your queued sleepword...");
                return CompletableFuture.completedFuture(custom ? queue.queued().png() : queue.queued().rle());
            }
            int index = rng.nextInt(prerendered.size());
            p.prerenderedSleepwordIndex = index;
            return CompletableFuture.completedFuture(custom ? prerendered.get(index).png() : prerendered.get(index).rle());
        }
        SleepwordStrategy strategy = custom ? this.custom : this.authentic;
        if (strategy != null) {
            return generated(p, rng, strategy, custom);
        }
        if (!custom) {
            // CaptchaGenerator.java:76-81: the fixed image of "asleep", nothing drawn.
            p.sleepword = "asleep";
            return CompletableFuture.completedFuture(ASLEEP.clone());
        }
        String word = words.get(wordIndex(rng, words.size()));
        p.sleepword = word;
        Font[] fonts = fonts();
        Drawing d = draw(word, rng, fonts.length);
        return CompletableFuture.supplyAsync(() -> render(fonts, d), renderers());
    }

    /**
     * A generated word drawn by {@code strategy}, or taken from the cache: the word drawn as upstream draws it, then the
     * strategy's draws, then the cache's. Another strategy than upstream's, or upstream's for an authentic client, is a
     * deliberate deviation (design §2, D-sleepword-strategies): upstream draws its colourful picture for the custom client
     * and sends an authentic one its fixed "asleep" (CaptchaGenerator.java:77-87).
     */
    private CompletableFuture<byte[]> generated(Player p, Stream rng, SleepwordStrategy strategy, boolean custom) {
        String word = words.get(wordIndex(rng, words.size()));
        p.sleepword = word;
        java.util.function.Supplier<BufferedImage> picture = strategy.draw(word, rng);
        if (cache != null) {
            return cache.serve(strategy.name(), word, picture, rng, custom, renderers());
        }
        return CompletableFuture.supplyAsync(() -> {
            BufferedImage image = picture.get();
            return custom ? SleepImage.png(image) : SleepImage.runLength(image);
        }, renderers());
    }

    /**
     * Whether a generated word's answer is checked against it; upstream checks only a prerendered or queued word's
     * (SleepHandler.java:46-50, :53-64).
     */
    public boolean checksGenerated() {
        return settings.checkGenerated();
    }

    /** Where generated words are drawn and encoded: a few daemon threads of the world's own, unless set. */
    private java.util.concurrent.Executor renderers;

    /** Draws and encodes on {@code e} from now on; {@code Runnable::run} draws on the caller. */
    void renderOn(java.util.concurrent.Executor e) {
        renderers = e;
    }

    private java.util.concurrent.Executor renderers() {
        if (renderers == null) {
            int n = Math.max(1, Math.min(4, Runtime.getRuntime().availableProcessors() / 2));
            renderers = java.util.concurrent.Executors.newFixedThreadPool(n, Thread.ofPlatform().daemon().name("captcha render ", 0).factory());
        }
        return renderers;
    }

    /**
     * A generated word's index, drawn over one more than the list holds as upstream draws it
     * (CaptchaGenerator.java:83, {@code random} being inclusive, DataConversions.java:493-494), and drawn
     * again while it is past the list. Upstream's runs off the list one sleep in n + 1 and throws, leaving
     * the player asleep with no sleep screen (ActionSender.java:423); a deliberate deviation (design §2, U13).
     * Every draw within the list keeps its word.
     */
    static int wordIndex(Stream rng, int size) {
        int index;
        do {
            index = rng.nextInt(size + 1);
        } while (index == size);
        return index;
    }

    /** CaptchaGenerator.java:81: the word "asleep" in the authentic client's run-length image format, 424 bytes. */
    static final byte[] ASLEEP = java.util.Base64.getDecoder().decode(
            "////////////////KgAAQAAAAAUAAAAAAAAAAA8AAABtKQMAAAAAPwAAAAASAAAAAAAEAABqLAUAEEAAAA1pKAIBAAAAAA8AACoAAAAEAAAAAAAAAAAG"
            + "CAAAAARoFQAAAA4CBwAKAAAWAAAAAAAAAA4bAAAAAARsRRkAAAAAAAAPHWsUBCQGuRMCAg0cFQAAAACgEQAXFAADGgAAAAAAAJkUAAACDQMAFDQA"
            + "AAAAAAAACAIJaxYCDQUAAABECBAAAAADaA8AAgUOAAAARhcAAAAABmkSAwISAAACEAIQAh0AAAAAAAAAFWoNAAcYGw0AAAAAGBgAAAAAaxEgGAAR"
            + "AAAAAAAmAAAAAHALAAQAAAIYAhACAwA7AnQUADEAAA8AAAAAFIwJAAMAABUHFAkQAAAAAACbDAADABQAAAAAFgooAAAAAAAAAIETAAAWAAMQBwAA"
            + "sgcAAQAMDQAAAAAEABYAALUHEBIAAAAUAAAAMAAAAAAAAIEIAAxcAAAAEQJzFkIAAAAAFBYAAHNeAAAAAAAAAJn/VgAAAAAAAAChFkcAAAAAAAAAmQ==");

    /**
     * {@code makeColourfulRSCLCaptcha} (CaptchaGenerator.java:337-361): per letter a colour, a font, the
     * baseline and the gap after it, in that order ({@link #draw}); a JDK PNG of 245 by 40. Any thread. Each render
     * thread keeps its image and its {@link Png} for the next word: the black fill covers the whole image.
     */
    static byte[] render(Font[] fonts, Drawing d) {
        Renderer r = RENDERER.get();
        Graphics2D gfx = r.image.createGraphics();
        try {
            paint(gfx, fonts, d);
        } finally {
            gfx.dispose();
        }
        return r.png.encode(r.pixels, r.image.getWidth(), r.image.getHeight());
    }

    /** A render thread's image, its pixels and its encoder, made at its first word. */
    private static final class Renderer {
        final BufferedImage image = new BufferedImage(255 - 10, 40, BufferedImage.TYPE_INT_RGB);
        final int[] pixels = ((java.awt.image.DataBufferInt) image.getRaster().getDataBuffer()).getData();
        final Png png = new Png();
    }

    private static final ThreadLocal<Renderer> RENDERER = ThreadLocal.withInitial(Renderer::new);

    /**
     * The bytes the JDK's {@code ImageIO.write(image, "PNG", out)} gives an opaque {@code TYPE_INT_RGB} image, which its
     * PNGImageWriter writes as: the signature; IHDR of 8-bit RGB, not interlaced; the rows each with filter 0, as its
     * RowFilter picks for any image without a palette, deflated at its level 4 into IDAT chunks of at most 32 KiB;
     * IEND. CaptchaRenderTest holds the two to the same bytes.
     */
    static final class Png {
        private static final byte[] SIGNATURE = {(byte) 0x89, 'P', 'N', 'G', '\r', '\n', 0x1a, '\n'};
        private static final int IDAT_MAX = 32768;
        private final java.util.zip.Deflater deflater = new java.util.zip.Deflater(4);
        private final java.util.zip.CRC32 crc = new java.util.zip.CRC32();
        private byte[] raw = new byte[0];
        private byte[] deflated = new byte[8192];
        private byte[] out = new byte[8192];
        private int size;

        byte[] encode(int[] rgb, int width, int height) {
            int rowBytes = 1 + width * 3;
            if (raw.length < rowBytes * height) {
                raw = new byte[rowBytes * height];
            }
            int at = 0;
            for (int y = 0; y < height; y++) {
                raw[at++] = 0;
                for (int x = 0, i = y * width; x < width; x++, i++) {
                    int v = rgb[i];
                    raw[at++] = (byte) (v >> 16);
                    raw[at++] = (byte) (v >> 8);
                    raw[at++] = (byte) v;
                }
            }
            deflater.reset();
            deflater.setInput(raw, 0, at);
            deflater.finish();
            int n = 0;
            while (!deflater.finished()) {
                if (n == deflated.length) {
                    deflated = Arrays.copyOf(deflated, deflated.length * 2);
                }
                n += deflater.deflate(deflated, n, deflated.length - n);
            }
            size = 0;
            put(SIGNATURE, 0, SIGNATURE.length);
            byte[] ihdr = new byte[13];
            putInt(ihdr, 0, width);
            putInt(ihdr, 4, height);
            ihdr[8] = 8;
            ihdr[9] = 2;
            chunk('I', 'H', 'D', 'R', ihdr, 0, 13);
            for (int off = 0; off < n; off += IDAT_MAX) {
                chunk('I', 'D', 'A', 'T', deflated, off, Math.min(IDAT_MAX, n - off));
            }
            chunk('I', 'E', 'N', 'D', deflated, 0, 0);
            return Arrays.copyOf(out, size);
        }

        private void chunk(char a, char b, char c, char d, byte[] data, int off, int len) {
            byte[] head = new byte[8];
            putInt(head, 0, len);
            head[4] = (byte) a;
            head[5] = (byte) b;
            head[6] = (byte) c;
            head[7] = (byte) d;
            put(head, 0, 8);
            put(data, off, len);
            crc.reset();
            crc.update(head, 4, 4);
            crc.update(data, off, len);
            byte[] tail = new byte[4];
            putInt(tail, 0, (int) crc.getValue());
            put(tail, 0, 4);
        }

        private static void putInt(byte[] b, int at, int v) {
            b[at] = (byte) (v >>> 24);
            b[at + 1] = (byte) (v >>> 16);
            b[at + 2] = (byte) (v >>> 8);
            b[at + 3] = (byte) v;
        }

        private void put(byte[] b, int off, int len) {
            if (size + len > out.length) {
                out = Arrays.copyOf(out, Math.max(out.length * 2, size + len));
            }
            System.arraycopy(b, off, out, size, len);
            size += len;
        }
    }

    /** {@code makeColourfulRSCLCaptcha}'s picture (CaptchaGenerator.java:337-361), 245 by 40. Any thread. */
    static BufferedImage picture(Font[] fonts, Drawing d) {
        BufferedImage image = new BufferedImage(255 - 10, 40, BufferedImage.TYPE_INT_RGB);
        Graphics2D gfx = image.createGraphics();
        try {
            paint(gfx, fonts, d);
        } finally {
            gfx.dispose();
        }
        return image;
    }

    /** {@code makeColourfulRSCLCaptcha}'s painting (CaptchaGenerator.java:341-349): black, then each letter in turn. */
    private static void paint(Graphics2D gfx, Font[] fonts, Drawing d) {
        gfx.setColor(Color.BLACK);
        gfx.fillRect(0, 0, 255, 40);
        int currentX = 10;
        for (int i = 0; i < d.word.length(); i++) {
            gfx.setColor(COLOURS[d.colour[i]]);
            gfx.setFont(fonts[d.font[i]]);
            gfx.drawString(String.valueOf(d.word.charAt(i)), currentX, d.baseline[i]);
            currentX += gfx.getFontMetrics().charWidth(d.word.charAt(i)) + d.gap[i];
        }
    }

    /** A generated word's draws, per letter: the colour's and the font's index, the baseline, the gap after it. */
    record Drawing(String word, int[] colour, int[] font, int[] baseline, int[] gap) {}

    /** The draws {@code makeColourfulRSCLCaptcha} makes as it draws (CaptchaGenerator.java:337-361), in its order. */
    static Drawing draw(String word, Stream rng, int fonts) {
        int n = word.length();
        int[] colour = new int[n];
        int[] font = new int[n];
        int[] baseline = new int[n];
        int[] gap = new int[n];
        for (int i = 0; i < n; i++) {
            colour[i] = rng.nextInt(COLOURS.length);
            font[i] = rng.nextInt(fonts);
            baseline[i] = 25 + rng.nextInt(11);
            gap[i] = 5 + rng.nextInt(6);
        }
        return new Drawing(word, colour, font, baseline, gap);
    }

    /**
     * The fonts at their sizes under the world's current key (rng-streams §5): font i, in file-name
     * order, sized {@code 25 + nextInt(11)} from draw 0 of (captcha-font, i), at the first generated
     * word under each key, and kept until the key changes (reference CaptchaGenerator.java:418-447).
     */
    private Font[] fonts() {
        int generation = world.streams.generation();
        if (sized == null || sizedGeneration != generation) {
            sized = sized(unsized, world.streams);
            sizedGeneration = generation;
        }
        return sized;
    }

    /** {@code unsized} at their sizes under {@code streams}' key: font i {@code 25 + nextInt(11)} from (captcha-font, i). */
    public static Font[] sized(Font[] unsized, fastrsc.server.rng.Streams streams) {
        Font[] f = new Font[unsized.length];
        for (int i = 0; i < f.length; i++) {
            int size = 25 + streams.once("captcha-font", i).nextInt(11);
            f[i] = unsized[i] == null ? null : unsized[i].deriveFont((float) size);
        }
        return f;
    }

    /** The fonts of a data root's {@code conf/server/fonts}, before sizing, as a world loads them. */
    public static Font[] fonts(Path dataRoot) {
        return loadFonts(dataRoot.resolve("conf").resolve("server").resolve("fonts"));
    }

    /** {@code loadFonts}' word list (CaptchaGenerator.java:368-375): every line; none when the file is missing. */
    private static List<String> readWords(Path file) {
        List<String> out = new ArrayList<>();
        if (!Files.isRegularFile(file)) {
            return out;
        }
        try (BufferedReader r = Files.newBufferedReader(file, StandardCharsets.UTF_8)) {
            for (String line; (line = r.readLine()) != null; ) {
                out.add(line);
            }
        } catch (IOException e) {
            throw new UncheckedIOException(e);
        }
        return out;
    }

    /**
     * {@code loadFonts}' fonts (CaptchaGenerator.java:376-386), sorted by file name; one that fails to
     * load stays null, as upstream's array slot does. Rendering needs no display, so AWT runs headless
     * unless the host chose otherwise: an unreachable X server would fail every sleep.
     */
    private static Font[] loadFonts(Path dir) {
        String[] names = dir.toFile().list();
        if (names == null) {
            return new Font[0];
        }
        Arrays.sort(names);
        headless();
        Font[] fonts = new Font[names.length];
        for (int i = 0; i < names.length; i++) {
            try (InputStream in = Files.newInputStream(dir.resolve(names[i]))) {
                fonts[i] = Font.createFont(Font.TRUETYPE_FONT, in);
            } catch (Exception e) {
                fonts[i] = null;
            }
        }
        return fonts;
    }

    private static void headless() {
        if (System.getProperty("java.awt.headless") == null) {
            System.setProperty("java.awt.headless", "true");
        }
    }

    /**
     * {@code loadPrerenderedCaptchas} and {@code loadSpecialPrerenderedCaptchas} (CaptchaGenerator.java:90-186):
     * every file of the directory, sorted by name, its word from its name: {@code sleep_<word>_…}, a word holding
     * one of {@code unknownMarkers} unknown ({@code !INCORRECT!} or {@code !SUDDENLY-AWOKE!}, :113-114;
     * {@code !ACCEPTANY!} of a special one, :165); a name without that shape is the word itself, its four-character
     * extension dropped. Upstream takes the order the file system lists them in (CaptchaGenerator.java:96, :148),
     * so one data root draws other images on another file system; a deliberate deviation (design §2, U90).
     */
    public static List<Prerendered> loadPrerendered(Path dir, String... unknownMarkers) {
        File[] files = dir.toFile().listFiles();
        if (files == null) {
            return List.of();
        }
        Arrays.sort(files, java.util.Comparator.comparing(File::getName));
        headless();
        List<Prerendered> out = new ArrayList<>();
        for (File f : files) {
            String name = f.getName();
            String correctWord = "-null-";
            boolean knowTheWord;
            int endOfWordIndex = name.indexOf('_', 6);
            if (endOfWordIndex < 6) {
                knowTheWord = true;
                correctWord = name.substring(0, name.length() - 4);
            } else {
                String candidate = name.substring(6, endOfWordIndex);
                knowTheWord = true;
                for (String marker : unknownMarkers) {
                    knowTheWord &= !candidate.contains(marker);
                }
                if (knowTheWord) {
                    correctWord = candidate;
                }
            }
            byte[] png;
            try {
                png = Files.readAllBytes(f.toPath());
            } catch (IOException e) {
                png = null;
            }
            out.add(new Prerendered(name, correctWord, knowTheWord, png, runLength(f)));
        }
        return out;
    }

    /** The authentic client's sleep image: 255 by 40, one bit a pixel (CaptchaGenerator.java:219-221). */
    private static final int WIDTH = 255;
    private static final int HEIGHT = 40;
    /** The last column, which the authentic client draws wrongly unless it is one colour (CaptchaGenerator.java:257, :302). */
    private static final int BUGGY_COLUMN = 254;

    /**
     * {@code imageFileToRLE} (CaptchaGenerator.java:209-296): the file read as an image, its top left 255 by 40
     * taken, a pixel set where its ARGB as an int is above -5000, so near white and opaque, or at all transparent;
     * then run lengths, a byte each: the first row's runs of clear and set pixels in turn, starting clear, and for
     * each later row the count of pixels equal to the one above between each two that differ. A file that is no
     * image is the blank one (:249-251).
     */
    public static byte[] runLength(File file) {
        BufferedImage picture;
        try {
            picture = ImageIO.read(file);
        } catch (Exception e) {
            picture = null;
        }
        return runLength(picture);
    }

    /**
     * {@link #runLength(File)} of a picture already read; null is the blank image. The picture's last column is made one
     * colour in place.
     */
    public static byte[] runLength(BufferedImage picture) {
        boolean[][] image = new boolean[WIDTH][HEIGHT];
        try {
            BufferedImage read = resizeSanitize(picture);
            for (int y = 0; y < read.getHeight() && y < HEIGHT; y++) {
                for (int x = 0; x < read.getWidth() && x < WIDTH; x++) {
                    image[x][y] = read.getRGB(x, y) > -5000;
                }
            }
        } catch (Exception e) {
            // Upstream prints the trace and goes on with what it has.
        }
        ByteArrayOutputStream out = new ByteArrayOutputStream();
        boolean lastColour = false;
        int length = 0;
        for (int x = 0; x < WIDTH; x++) {
            if (image[x][0] == lastColour) {
                length++;
            } else {
                out.write(length);
                length = 1;
                lastColour = !lastColour;
            }
        }
        out.write(length);
        for (int y = 1; y < HEIGHT; y++) {
            length = 0;
            for (int x = 0; x < WIDTH; x++) {
                if (image[x][y] == image[x][y - 1]) {
                    length++;
                } else {
                    out.write(length);
                    length = 0;
                }
            }
            out.write(length);
        }
        return out.toByteArray();
    }

    /**
     * {@code resizeSanitize} (CaptchaGenerator.java:298-329): an image of up to 260 by 45 is kept, its last column
     * made the colour of that column's top pixel when it reaches it; a larger one is scaled smoothly to 254 by 40.
     */
    private static BufferedImage resizeSanitize(BufferedImage img) {
        int height = img.getHeight();
        int width = img.getWidth();
        if (width <= 260 && height <= 45) {
            if (width <= BUGGY_COLUMN) {
                return img;
            }
            int topRowColour = img.getRGB(BUGGY_COLUMN, 0);
            for (int y = 1; y < height; y++) {
                img.setRGB(BUGGY_COLUMN, y, topRowColour);
            }
            return img;
        }
        java.awt.Image scaled = img.getScaledInstance(BUGGY_COLUMN, HEIGHT, java.awt.Image.SCALE_SMOOTH);
        BufferedImage out = new BufferedImage(BUGGY_COLUMN, HEIGHT, BufferedImage.TYPE_INT_ARGB);
        Graphics2D g = out.createGraphics();
        g.drawImage(scaled, 0, 0, null);
        g.dispose();
        return out;
    }
}
