import fastrsc.server.event.GameEvent;
import fastrsc.server.model.GameWorld;
import fastrsc.server.model.player.Player;
import fastrsc.server.player.Captcha;
import fastrsc.server.player.Sleep;
import fastrsc.server.player.SleepImage;
import fastrsc.server.player.SleepWords;
import fastrsc.server.player.SleepwordList;
import fastrsc.server.player.SleepwordSettings;
import fastrsc.server.player.SleepwordStrategy;
import fastrsc.server.player.UnpaintedSleepWords;
import fastrsc.server.protocol.ClientProfile;
import fastrsc.server.protocol.Codecs;
import fastrsc.server.rng.Stream;
import fastrsc.server.rng.Streams;
import fastrsc.world.WorldImage;
import fastrsc.world.config.ConfSettings;
import fastrsc.world.config.ConfigParser;
import fastrsc.world.config.ServerConfig;
import java.awt.Font;
import java.awt.image.BufferedImage;
import java.io.PrintStream;
import java.lang.reflect.Field;
import java.lang.reflect.Method;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.List;
import java.util.Map;
import java.util.Random;
import java.util.TreeMap;
import java.util.function.Supplier;

/**
 * Runs a sleep script against the Java server's own classes and writes what happened, which tests/sleep.rs holds the
 * Rust port to line by line: the draws of a sleep word and of each strategy's picture, the authentic client's run-length
 * image both ways, an operator's word list and settings as read, the prerendered words' names, and sleeps of players
 * built directly in a world of the data root, each step with the bytes every player was sent, the players as they then
 * stand, the generic log's rows and the streams drawn.
 *
 * <p>A picture AWT paints is written as {@code painted}: its bytes are the JDK's.
 *
 * <p>{@code java -cp server/build/libs/fastrsc-server.jar rust/server/tests/vectors/SleepVectors.java run <data root>
 * rust/server/tests/vectors/sleep-pure.script > rust/server/tests/vectors/sleep-pure.txt}
 */
public final class SleepVectors {
    static final long SEED = 20260112L;
    static final long CLOCK_ORIGIN = 1_750_000_000_000L;
    static final int PLAYERS = 8;
    static PrintStream out;
    static Path dataRoot;
    static GameWorld world;
    static Sleep sleep;
    static SleepWords words;
    static boolean captcha;
    static SleepwordSettings settings;
    static Player[] players;
    static List<Player> list;
    static String[] written;
    static Path temp;

    static int n(String s) {
        return Integer.parseInt(s);
    }

    static String hex(byte[] b) {
        StringBuilder sb = new StringBuilder();
        for (byte x : b) {
            sb.append(Character.forDigit((x >> 4) & 15, 16)).append(Character.forDigit(x & 15, 16));
        }
        return sb.toString();
    }

    static byte[] unhex(String s) {
        if (s.equals("-")) {
            return new byte[0];
        }
        byte[] b = new byte[s.length() / 2];
        for (int i = 0; i < b.length; i++) {
            b[i] = (byte) Integer.parseInt(s.substring(i * 2, i * 2 + 2), 16);
        }
        return b;
    }

    static String text(String s) {
        return new String(unhex(s), StandardCharsets.UTF_8);
    }

    static String hexText(String s) {
        return s.isEmpty() ? "-" : hex(s.getBytes(StandardCharsets.UTF_8));
    }

    static long fnv(boolean[] white) {
        long h = 0xcbf29ce484222325L;
        for (boolean w : white) {
            h = (h ^ (w ? 1 : 0)) * 0x100000001b3L;
        }
        return h;
    }

    static long fnv(byte[] bytes) {
        long h = 0xcbf29ce484222325L;
        for (byte b : bytes) {
            h = (h ^ (b & 0xff)) * 0x100000001b3L;
        }
        return h;
    }

    static String ints(int[] v) {
        StringBuilder sb = new StringBuilder();
        for (int i = 0; i < v.length; i++) {
            sb.append(i == 0 ? "" : ",").append(v[i]);
        }
        return sb.toString();
    }

    static String thrown(Throwable e) {
        if (e instanceof fastrsc.server.Unreachable) {
            return "threw " + e.getClass().getName() + ": " + e.getMessage();
        }
        return "threw " + e.getClass().getName();
    }

    static Object field(Object o, String name) throws Exception {
        Field f = o.getClass().getDeclaredField(name);
        f.setAccessible(true);
        return f.get(o);
    }

    static Stream stream(String owner) {
        return world.streams.stream("sleepword", Long.parseLong(owner));
    }

    static void rngLines() {
        for (Streams.Row r : world.streams.drawn(true)) {
            out.println("rng " + r.purpose() + " " + r.owner() + " " + r.counter());
        }
    }

    static ServerConfig config(String conf, Map<String, String> overrides) throws Exception {
        return ConfigParser.parse(ConfSettings.empty().read(dataRoot.resolve("connections.conf")).read(dataRoot.resolve(conf))
                .override(overrides), dataRoot, conf);
    }

    static Map<String, String> pairs(String[] a, int from, boolean hexed) {
        Map<String, String> m = new TreeMap<>();
        for (int i = from; i < a.length; i++) {
            String v = a[i].substring(a[i].indexOf('=') + 1);
            m.put(a[i].substring(0, a[i].indexOf('=')), hexed ? text(v) : v);
        }
        return m;
    }

    /** The pixels of an image of the script's: {@code mode} picks how {@code r} fills it. */
    static boolean[] white(Random r, int mode) {
        boolean[] w = new boolean[SleepImage.WIDTH * SleepImage.HEIGHT];
        switch (mode) {
            case 0 -> {
                for (int i = 0; i < w.length; i++) {
                    w[i] = r.nextBoolean();
                }
            }
            case 1 -> {
                boolean colour = r.nextBoolean();
                for (int i = 0; i < w.length; ) {
                    int run = 1 + r.nextInt(60);
                    for (int k = 0; k < run && i < w.length; k++) {
                        w[i++] = colour;
                    }
                    colour = !colour;
                }
            }
            case 2 -> {
                for (int i = 0; i < w.length; i++) {
                    w[i] = r.nextInt(40) == 0;
                }
            }
            case 3 -> {
                for (int i = 0; i < w.length; i++) {
                    w[i] = i < SleepImage.WIDTH ? r.nextInt(8) == 0 : w[i - SleepImage.WIDTH] ^ (r.nextInt(50) == 0);
                }
            }
            case 4 -> {}
            case 5 -> java.util.Arrays.fill(w, true);
            default -> {
                for (int i = 0; i < w.length; i++) {
                    w[i] = i % SleepImage.WIDTH == SleepImage.WIDTH - 1 ? r.nextBoolean() : r.nextInt(6) == 0;
                }
            }
        }
        return w;
    }

    static int argb(Random r, int mode) {
        return switch (mode) {
            case 0 -> r.nextBoolean() ? 0xFFFFFFFF : 0xFF000000;
            case 1 -> r.nextInt();
            case 2 -> -5000 + r.nextInt(21) - 10;
            default -> (r.nextInt(256) << 24) | 0xFFFFFF;
        };
    }

    static String letters(Object drawing) throws Exception {
        StringBuilder sb = new StringBuilder();
        sb.append(hexText((String) field(drawing, "word"))).append(' ').append(field(drawing, "left")).append(' ');
        for (Object l : (Object[]) field(drawing, "letters")) {
            sb.append(field(l, "font")).append('/').append(field(l, "size")).append('/').append(field(l, "bold")).append('/')
                    .append(field(l, "slant")).append('/').append(field(l, "lift")).append('/').append(field(l, "turn")).append('/')
                    .append(field(l, "gap")).append(';');
        }
        sb.append(' ').append(field(drawing, "wave")).append(' ').append(field(drawing, "period")).append(' ')
                .append(field(drawing, "phase")).append(" [").append(ints((int[]) field(drawing, "lines"))).append("] [")
                .append(ints((int[]) field(drawing, "specks"))).append("] [").append(ints((int[]) field(drawing, "holes"))).append(']');
        return sb.toString();
    }

    static Path tempDir() throws Exception {
        if (temp == null) {
            temp = Files.createTempDirectory("sleep-vectors");
        }
        return Files.createTempDirectory(temp, "d");
    }

    static String prerendered(List<Captcha.Prerendered> l) {
        StringBuilder sb = new StringBuilder();
        for (Captcha.Prerendered w : l) {
            sb.append(hexText(w.filename())).append('|').append(hexText(w.correctWord())).append('|').append(w.knowTheCorrectWord())
                    .append('|').append(w.png() == null ? "null" : hex(w.png())).append('|').append(Long.toHexString(fnv(w.rle())))
                    .append(' ');
        }
        return sb.toString().trim();
    }

    /** A queue as content's view of a player holds one, its tellings written as lines. */
    static final class Queue implements Captcha.Queue {
        final int k;
        Captcha.Prerendered queued;

        Queue(int k, Captcha.Prerendered queued) {
            this.k = k;
            this.queued = queued;
        }

        @Override
        public Captcha.Prerendered queued() {
            return queued;
        }

        @Override
        public void clearQueued() {
            out.println("cleared " + k);
            queued = null;
        }

        @Override
        public void tellQueuer(String line) {
            out.println("queuer " + k + " " + line);
        }

        @Override
        public void tellQueuerQuest(String line) {
            out.println("queuerquest " + k + " " + line);
        }
    }

    static String playerLine(Player q) {
        Object waiting = q.attributes.get("sleepword_waiting");
        StringBuilder sb = new StringBuilder();
        sb.append("sleeping=").append(q.sleeping).append(" fat=").append(q.fatigue).append('/').append(q.sleepStateFatigue)
                .append(" word=").append(q.sleepword == null ? "~" : hexText(q.sleepword)).append(" idx=")
                .append(q.prerenderedSleepwordIndex).append(" tries=").append(q.incorrectSleepTries).append(" sent=")
                .append(q.attributes.containsKey("sleepword_sent_tick") ? q.attributes.get("sleepword_sent_tick") : "-")
                .append(" waiting=").append(waiting instanceof GameEvent e ? (e.running() ? "run" : "stopped") : "-")
                .append(" tutorial=").append(q.cache.get("tutorial")).append(" freezexp=").append(q.cache.get("freezexp"))
                .append(" ev=");
        for (GameEvent e : world.events.playerEvents(q)) {
            sb.append(e.name()).append(e.running() ? "+" : "-").append(';');
        }
        return sb.toString();
    }

    static void dump() {
        for (int k = 0; k < PLAYERS; k++) {
            Player q = players[k];
            if (q == null) {
                continue;
            }
            byte[] taken = q.out.take();
            if (taken.length > 0) {
                out.println("out " + k + " " + hex(taken));
            }
            String line = playerLine(q);
            if (!line.equals(written[k])) {
                written[k] = line;
                out.println("p " + k + " " + line);
            }
        }
        rngLines();
    }

    interface Act {
        void run() throws Exception;
    }

    static void act(Act a) throws Exception {
        try {
            a.run();
        } catch (RuntimeException e) {
            out.println(thrown(e));
        }
        dump();
    }

    static void exec(String[] a) throws Exception {
        switch (a[0]) {
            case "world" -> {
                ServerConfig config = config(a[1], pairs(a, 2, false));
                world = new GameWorld(config, WorldImage.build(dataRoot, config), Streams.seeded(SEED), CLOCK_ORIGIN, config.game().gameTick());
                world.gameLogs.tap = row -> out.println("gamelog " + row.table() + " " + row.actor() + " " + row.values().get(0));
                players = new Player[PLAYERS];
                written = new String[PLAYERS];
                list = new ArrayList<>();
                sleep = null;
                words = null;
            }
            case "seed" -> world.streams.seed(Long.parseLong(a[1]));
            case "rng" -> rngLines();
            case "index" -> {
                StringBuilder sb = new StringBuilder("=");
                Method m = Captcha.class.getDeclaredMethod("wordIndex", Stream.class, int.class);
                m.setAccessible(true);
                for (int i = 0; i < n(a[3]); i++) {
                    sb.append(' ').append(m.invoke(null, stream(a[1]), n(a[2])));
                }
                out.println(sb);
            }
            case "draw" -> {
                Method m = Captcha.class.getDeclaredMethod("draw", String.class, Stream.class, int.class);
                m.setAccessible(true);
                try {
                    Object d = m.invoke(null, text(a[2]), stream(a[1]), n(a[3]));
                    out.println("= " + ints((int[]) field(d, "colour")) + "|" + ints((int[]) field(d, "font")) + "|"
                            + ints((int[]) field(d, "baseline")) + "|" + ints((int[]) field(d, "gap")));
                } catch (java.lang.reflect.InvocationTargetException e) {
                    out.println(thrown(e.getCause()));
                }
            }
            case "sizes" -> {
                Method m = Class.forName("fastrsc.server.player.SleepDraws").getDeclaredMethod("fontSizes", Streams.class, int.class);
                m.setAccessible(true);
                out.println("= " + ints((int[]) m.invoke(null, world.streams, n(a[1]))));
            }
            case "letter" -> {
                Font[] fonts = new Font[n(a[4]) + n(a[5])];
                for (int i = 0; i < n(a[4]); i++) {
                    fonts[n(a[5]) + i] = new Font(Font.SANS_SERIF, Font.PLAIN, 1);
                }
                SleepwordStrategy s = SleepwordStrategy.of(a[1], fonts, () -> fonts);
                Supplier<BufferedImage> picture = s.draw(text(a[3]), stream(a[2]));
                Object drawing = null;
                for (Field f : picture.getClass().getDeclaredFields()) {
                    f.setAccessible(true);
                    Object v = f.get(picture);
                    if (v != null && v.getClass().getSimpleName().equals("Drawing")) {
                        drawing = v;
                    }
                }
                out.println("= " + s.name() + " " + s.monochrome() + " " + letters(drawing));
            }
            case "encode" -> {
                boolean[] w = white(new Random(Long.parseLong(a[1])), n(a[2]));
                byte[] data = SleepImage.encode(w);
                out.println("= " + hex(data) + " " + SleepImage.length(data) + " " + java.util.Arrays.equals(SleepImage.decode(data), w));
            }
            case "decode" -> {
                byte[] data = unhex(a[1]);
                String length;
                String pixels;
                try {
                    length = String.valueOf(SleepImage.length(data));
                } catch (IllegalArgumentException e) {
                    length = "threw " + e.getMessage();
                }
                try {
                    pixels = Long.toHexString(fnv(SleepImage.decode(data)));
                } catch (IllegalArgumentException e) {
                    pixels = "threw " + e.getMessage();
                }
                out.println("= " + length + " | " + pixels);
            }
            case "rle" -> {
                int w = n(a[1]);
                int h = n(a[2]);
                BufferedImage picture = null;
                if (w > 0) {
                    Random r = new Random(Long.parseLong(a[3]));
                    picture = new BufferedImage(w, h, BufferedImage.TYPE_INT_ARGB);
                    for (int y = 0; y < h; y++) {
                        for (int x = 0; x < w; x++) {
                            picture.setRGB(x, y, argb(r, n(a[4])));
                        }
                    }
                }
                String pixels = "";
                if (picture != null) {
                    try {
                        pixels = " " + Long.toHexString(fnv(SleepImage.pixels(picture)));
                    } catch (IllegalArgumentException e) {
                        pixels = " threw " + e.getMessage();
                    }
                }
                out.println("= " + hex(Captcha.runLength(picture)) + pixels);
            }
            case "list" -> {
                Path file = tempDir().resolve("FILE");
                Files.write(file, unhex(a[1]));
                try {
                    out.println("= " + String.join(",", SleepwordList.read(file)));
                } catch (fastrsc.world.config.ConfigException e) {
                    out.println("threw " + e.getMessage().replace(file.toString(), "FILE"));
                }
            }
            case "settings" -> {
                try {
                    SleepwordSettings s = SleepwordSettings.read(ConfSettings.empty().override(pairs(a, 1, true)));
                    out.println("= " + s.customStrategy().orElse("~") + " " + s.authenticStrategy().orElse("~") + " "
                            + s.words().map(SleepVectors::hexText).orElse("~") + " " + s.checkGenerated() + " "
                            + s.cache().map(SleepVectors::hexText).orElse("~") + " " + s.cacheVariants() + " " + s.cacheFiles() + " "
                            + s.intervalTicks());
                } catch (fastrsc.world.config.ConfigException e) {
                    out.println("threw " + e.getMessage());
                }
            }
            case "names" -> {
                Path dir = tempDir();
                for (int i = 2; i < a.length; i++) {
                    Files.write(dir.resolve(text(a[i])), ("PNG:" + text(a[i])).getBytes(StandardCharsets.UTF_8));
                }
                try {
                    out.println("= " + prerendered(Captcha.loadPrerendered(dir, markers(n(a[1])))));
                } catch (RuntimeException e) {
                    out.println(thrown(e));
                }
            }
            case "sleep" -> {
                try {
                    if (a[1].equals("unpainted")) {
                        settings = SleepwordSettings.read(ConfSettings.empty().override(pairs(a, 2, true)));
                        words = new UnpaintedSleepWords(world, dataRoot, settings);
                        captcha = false;
                    } else {
                        // A data root of the script's: the real word list and fonts, and the prerendered files it names.
                        Path root = tempDir();
                        Path server = root.resolve("conf").resolve("server");
                        Files.createDirectories(server.resolve("fonts"));
                        Files.copy(dataRoot.resolve("conf/server/words.list"), server.resolve("words.list"));
                        try (var fonts = Files.list(dataRoot.resolve("conf/server/fonts"))) {
                            for (Path f : (Iterable<Path>) fonts::iterator) {
                                Files.copy(f, server.resolve("fonts").resolve(f.getFileName()));
                            }
                        }
                        int at = 4;
                        for (String dir : new String[] {"sleepwords", "specialsleepwords"}) {
                            int count = n(a[dir.equals("sleepwords") ? 2 : 3]);
                            if (count > 0) {
                                Files.createDirectories(server.resolve("data").resolve(dir));
                            }
                            for (int i = 0; i < count; i++, at++) {
                                Files.write(server.resolve("data").resolve(dir).resolve(text(a[at])),
                                        ("PNG:" + text(a[at])).getBytes(StandardCharsets.UTF_8));
                            }
                        }
                        Map<String, String> keys = pairs(a, at, true);
                        if (keys.containsKey("sleepword_words")) {
                            Files.writeString(root.resolve(keys.get("sleepword_words")), "Alpha\nbravo\nCHARLIE\ndelta\n");
                        }
                        settings = SleepwordSettings.read(ConfSettings.empty().override(keys));
                        Captcha c = new Captcha(world, root, settings);
                        Method on = Captcha.class.getDeclaredMethod("renderOn", java.util.concurrent.Executor.class);
                        on.setAccessible(true);
                        on.invoke(c, (java.util.concurrent.Executor) Runnable::run);
                        words = c;
                        captcha = true;
                    }
                    sleep = new Sleep(world, list, settings, words);
                    world.sleep = sleep;
                    out.println("= " + words.usingPrerendered() + " " + words.usingSpecial() + " " + words.checksGenerated() + " "
                            + prerendered(words.prerendered()) + " / " + prerendered(words.special()));
                } catch (fastrsc.world.config.ConfigException e) {
                    out.println("threw " + e.getMessage());
                }
            }
            case "player" -> {
                int k = n(a[1]);
                Player q = new Player("p" + k, 500 + k, 18, 14);
                q.index = k;
                q.membership.admitted();
                q.loggedIn = true;
                q.groupId = n(a[3]);
                q.profile = ClientProfile.of(n(a[2]), ClientProfile.LoginLimits.NONE, false);
                ClientProfile.Family f = q.profile.family();
                switch (Codecs.framing(f)) {
                    case CUSTOM -> {}
                    case ISAAC -> q.out.authentic(new fastrsc.server.protocol.Isaac(new int[] {k + 1, 2, 3, 4}), f);
                    case CLEAR, U16 -> q.out.plain(Codecs.framing(f), Codecs.generator(f, world));
                }
                players[k] = q;
                list.add(q);
            }
            case "fatigue" -> players[n(a[1])].fatigue = n(a[2]);
            case "tries" -> players[n(a[1])].incorrectSleepTries = n(a[2]);
            case "tutorial" -> players[n(a[1])].cache.put("tutorial", n(a[2]));
            case "removed" -> players[n(a[1])].removed = a[2].equals("1");
            case "queue" -> {
                int k = n(a[1]);
                players[k].content = switch (a[2]) {
                    case "none" -> null;
                    case "empty" -> new Queue(k, null);
                    case "s" -> new Queue(k, words.special().get(n(a[3])));
                    default -> new Queue(k, words.prerendered().get(n(a[3])));
                };
            }
            case "gen" -> {
                Player q = players[n(a[1])];
                boolean fromFile = words.usingPrerendered() || (q.content instanceof Queue c && c.queued != null && words.usingSpecial());
                boolean painted = captcha && !fromFile
                        && (q.profile.customSleepCaptcha() || settings.authenticStrategy().isPresent());
                try {
                    byte[] bytes = words.generate(q);
                    out.println("= " + (painted ? "painted" : hex(bytes)));
                } catch (RuntimeException e) {
                    out.println(thrown(e instanceof java.util.concurrent.CompletionException c ? c.getCause() : e));
                }
                // What the picture was painted from is not sent.
                dump();
            }
            case "enter" -> act(() -> sleep.enterSleep(players[n(a[1])]));
            case "bed" -> act(() -> sleep.startSleepEvent(players[n(a[1])], a[2].equals("1")));
            case "resend" -> act(() -> sleep.resend(players[n(a[1])]));
            case "word" -> act(() -> sleep.sleepWord(players[n(a[1])], text(a[2])));
            case "right" -> {
                // The answer the world takes for the word the player has, as the script's mode writes it.
                Player q = players[n(a[1])];
                String w = q.content instanceof Queue c && c.queued != null ? c.queued.correctWord()
                        : words.usingPrerendered() ? words.prerendered(q.prerenderedSleepwordIndex).correctWord()
                        : q.sleepword == null ? "asleep" : q.sleepword;
                String answer = switch (n(a[2])) {
                    case 0 -> w;
                    case 1 -> w.toUpperCase(java.util.Locale.ROOT);
                    case 2 -> "  " + w + " \t";
                    default -> w + "x";
                };
                act(() -> sleep.sleepWord(q, answer));
            }
            case "wake" -> act(() -> sleep.wakeUp(players[n(a[1])], a[2].equals("1"), a[3].equals("1")));
            case "logout" -> act(() -> sleep.alertQueuedSleepwordCancelledByLogout(players[n(a[1])]));
            case "tick" -> {
                for (int i = 0; i < n(a[1]); i++) {
                    for (Player q : players) {
                        if (q != null) {
                            world.events.runPlayer(q);
                        }
                    }
                    world.events.cleanup();
                    world.advanceTick();
                    out.println("tick " + world.tick());
                    dump();
                }
            }
            default -> throw new IllegalArgumentException(String.join(" ", a));
        }
    }

    static String[] markers(int set) {
        return set == 0 ? new String[] {"!INCORRECT!", "!SUDDENLY-AWOKE!"} : new String[] {"!ACCEPTANY!"};
    }

    public static void main(String[] args) throws Exception {
        out = new PrintStream(System.out, false, StandardCharsets.UTF_8);
        // The world's log, each line without its "[name] tick n: ".
        System.setErr(new PrintStream(new java.io.OutputStream() {
            private final java.io.ByteArrayOutputStream line = new java.io.ByteArrayOutputStream();

            @Override
            public void write(int b) {
                if (b != '\n') {
                    line.write(b);
                    return;
                }
                String text = line.toString(StandardCharsets.UTF_8);
                line.reset();
                int at = text.indexOf("] tick ");
                String logged = at < 0 ? text : text.substring(text.indexOf(": ", at) + 2);
                // What the cache found in the script's own directory names it.
                if (!logged.startsWith("sleepword cache ")) {
                    out.println("log " + logged);
                }
            }
        }, true, StandardCharsets.UTF_8));
        dataRoot = Path.of(args[1]);
        for (String line : Files.readAllLines(Path.of(args[2]))) {
            if (line.isEmpty() || line.startsWith("#")) {
                continue;
            }
            out.println("> " + line);
            exec(line.split(" "));
        }
        out.flush();
        System.exit(0);
    }
}
