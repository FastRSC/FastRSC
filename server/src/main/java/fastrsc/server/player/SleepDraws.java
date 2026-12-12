package fastrsc.server.player;

import fastrsc.server.model.player.Player;
import fastrsc.server.rng.Stream;
import java.io.BufferedReader;
import java.io.IOException;
import java.io.UncheckedIOException;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.List;

/** What {@code CaptchaGenerator} draws and reads before it paints: the same for every {@link SleepWords}. */
final class SleepDraws {

    private SleepDraws() {}

    /** The colours a generated word's letters are drawn in (CaptchaGenerator.java:37-47): {@code Captcha}'s seven. */
    static final int COLOURS = 7;

    /** CaptchaGenerator.java:81: the word "asleep" in the authentic client's run-length image format, 424 bytes. */
    static final byte[] ASLEEP = java.util.Base64.getDecoder().decode(
            "////////////////KgAAQAAAAAUAAAAAAAAAAA8AAABtKQMAAAAAPwAAAAASAAAAAAAEAABqLAUAEEAAAA1pKAIBAAAAAA8AACoAAAAEAAAAAAAAAAAG"
            + "CAAAAARoFQAAAA4CBwAKAAAWAAAAAAAAAA4bAAAAAARsRRkAAAAAAAAPHWsUBCQGuRMCAg0cFQAAAACgEQAXFAADGgAAAAAAAJkUAAACDQMAFDQA"
            + "AAAAAAAACAIJaxYCDQUAAABECBAAAAADaA8AAgUOAAAARhcAAAAABmkSAwISAAACEAIQAh0AAAAAAAAAFWoNAAcYGw0AAAAAGBgAAAAAaxEgGAAR"
            + "AAAAAAAmAAAAAHALAAQAAAIYAhACAwA7AnQUADEAAA8AAAAAFIwJAAMAABUHFAkQAAAAAACbDAADABQAAAAAFgooAAAAAAAAAIETAAAWAAMQBwAA"
            + "sgcAAQAMDQAAAAAEABYAALUHEBIAAAAUAAAAMAAAAAAAAIEIAAxcAAAAEQJzFkIAAAAAFBYAAHNeAAAAAAAAAJn/VgAAAAAAAAChFkcAAAAAAAAAmQ==");

    /**
     * A generated word's index, drawn over one more than the list holds as upstream draws it
     * (CaptchaGenerator.java:83, {@code random} being inclusive, DataConversions.java:493-494), and drawn
     * again while it is past the list, a deliberate deviation (design §2, U13).
     * Every draw within the list keeps its word.
     */
    static int wordIndex(Stream rng, int size) {
        int index;
        do {
            index = rng.nextInt(size + 1);
        } while (index == size);
        return index;
    }

    /** The draws {@code makeColourfulRSCLCaptcha} makes as it draws (CaptchaGenerator.java:337-361), in its order. */
    static Captcha.Drawing draw(String word, Stream rng, int fonts) {
        int n = word.length();
        int[] colour = new int[n];
        int[] font = new int[n];
        int[] baseline = new int[n];
        int[] gap = new int[n];
        for (int i = 0; i < n; i++) {
            colour[i] = rng.nextInt(COLOURS);
            font[i] = rng.nextInt(fonts);
            baseline[i] = 25 + rng.nextInt(11);
            gap[i] = 5 + rng.nextInt(6);
        }
        return new Captcha.Drawing(word, colour, font, baseline, gap);
    }

    /**
     * The sizes of {@code fonts} fonts under {@code streams}' key (rng-streams §5): font i, in file-name order, sized
     * {@code 25 + nextInt(11)} from draw 0 of (captcha-font, i) (reference CaptchaGenerator.java:418-447).
     */
    static int[] fontSizes(fastrsc.server.rng.Streams streams, int fonts) {
        int[] sizes = new int[fonts];
        for (int i = 0; i < fonts; i++) {
            sizes[i] = 25 + streams.once("captcha-font", i).nextInt(11);
        }
        return sizes;
    }

    /** {@code loadFonts}' files (CaptchaGenerator.java:376-386), sorted by name; null when the directory is missing. */
    static String[] fontNames(Path dir) {
        String[] names = dir.toFile().list();
        if (names != null) {
            Arrays.sort(names);
        }
        return names;
    }

    /** {@code loadFonts}' word list (CaptchaGenerator.java:368-375): every line; none when the file is missing. */
    static List<String> readWords(Path file) {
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

    /** The player's queue while it holds a word; null otherwise. */
    static Captcha.Queue queue(Player p) {
        return p.content instanceof Captcha.Queue q && q.queued() != null ? q : null;
    }
}
