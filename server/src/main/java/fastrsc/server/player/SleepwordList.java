package fastrsc.server.player;

import fastrsc.world.config.ConfigException;
import java.io.IOException;
import java.nio.ByteBuffer;
import java.nio.charset.CharacterCodingException;
import java.nio.charset.CodingErrorAction;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.HashMap;
import java.util.List;
import java.util.Locale;
import java.util.Map;
import java.util.regex.Pattern;

/**
 * An operator's sleep word list ({@code sleepword_words}): UTF-8 text, one word a line, each of {@value #MIN} to
 * {@value #MAX} letters a to z, either case; no blank line and no word twice; at least one word and at most
 * {@value #MOST}. Words are kept in lower case, in the file's order. The letters bound what a word becomes: the
 * answer is compared ignoring case (SleepHandler.java:64), and a word names its prerendered and cached files, whose
 * loader reads the word up to the next underscore (CaptchaGenerator.java:101-118).
 */
public final class SleepwordList {

    public static final int MIN = 3;
    public static final int MAX = 12;
    public static final int MOST = 100_000;

    private static final Pattern WORD = Pattern.compile("[A-Za-z]{" + MIN + "," + MAX + "}");

    private SleepwordList() {}

    /** @throws ConfigException naming the file, and the line, that is not a word list */
    public static List<String> read(Path file) {
        byte[] bytes;
        try {
            bytes = Files.readAllBytes(file);
        } catch (IOException e) {
            throw new ConfigException("sleepword_words " + file + ": not a file that can be read (" + e.getMessage() + ")");
        }
        String text;
        try {
            text = StandardCharsets.UTF_8.newDecoder().onMalformedInput(CodingErrorAction.REPORT)
                    .onUnmappableCharacter(CodingErrorAction.REPORT).decode(ByteBuffer.wrap(bytes)).toString();
        } catch (CharacterCodingException e) {
            throw new ConfigException("sleepword_words " + file + ": not UTF-8 text");
        }
        List<String> words = new ArrayList<>();
        Map<String, Integer> seen = new HashMap<>();
        String[] lines = text.split("\r?\n", -1);
        int count = lines.length > 0 && lines[lines.length - 1].isEmpty() ? lines.length - 1 : lines.length;
        for (int i = 0; i < count; i++) {
            String line = lines[i];
            int number = i + 1;
            if (!WORD.matcher(line).matches()) {
                throw new ConfigException("sleepword_words " + file + ": line " + number + " is "
                        + (line.isBlank() ? "blank" : "\"" + shown(line) + "\"") + ", not a word of " + MIN + " to " + MAX + " letters a to z");
            }
            String word = line.toLowerCase(Locale.ROOT);
            Integer before = seen.putIfAbsent(word, number);
            if (before != null) {
                throw new ConfigException("sleepword_words " + file + ": line " + number + " repeats \"" + word + "\" of line " + before);
            }
            words.add(word);
            if (words.size() > MOST) {
                throw new ConfigException("sleepword_words " + file + ": more than " + MOST + " words");
            }
        }
        if (words.isEmpty()) {
            throw new ConfigException("sleepword_words " + file + ": no words");
        }
        return List.copyOf(words);
    }

    private static String shown(String line) {
        String cut = line.length() > 40 ? line.substring(0, 40) + "..." : line;
        StringBuilder b = new StringBuilder();
        cut.codePoints().forEach(c -> {
            if (c < 0x20 || c == 0x7f) {
                b.append(String.format("\\x%02x", c));
            } else {
                b.appendCodePoint(c);
            }
        });
        return b.toString();
    }
}
