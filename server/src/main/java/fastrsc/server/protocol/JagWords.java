package fastrsc.server.protocol;

import java.io.IOException;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.List;

/**
 * The jag word lists the 115 parser decodes chat with and censors it by: {@code conf/server/wordsJag.txt} and
 * {@code badwordsJag.txt} under the data root, each line lower-cased and ROT13'd, none when the file is missing
 * (StringUtil.java:402-446).
 */
public record JagWords(String[] good, String[] bad) {

    public static final JagWords NONE = new JagWords(new String[0], new String[0]);

    public static JagWords load(Path dataRoot) {
        Path dir = dataRoot.resolve("conf").resolve("server");
        return new JagWords(lines(dir.resolve("wordsJag.txt")), lines(dir.resolve("badwordsJag.txt")));
    }

    private static String[] lines(Path file) {
        try {
            List<String> lines = Files.readAllLines(file);
            String[] out = new String[lines.size()];
            for (int i = 0; i < out.length; i++) {
                out[i] = rot13(lines.get(i).toLowerCase());
            }
            return out;
        } catch (IOException e) {
            return new String[0];
        }
    }

    /** {@code StringUtil.rot13} (StringUtil.java:448-459). */
    static String rot13(String word) {
        StringBuilder sb = new StringBuilder(word.length());
        for (int i = 0; i < word.length(); i++) {
            char c = word.charAt(i);
            if (c >= 'a' && c <= 'm' || c >= 'A' && c <= 'M') {
                c += 13;
            } else if (c >= 'n' && c <= 'z' || c >= 'N' && c <= 'Z') {
                c -= 13;
            }
            sb.append(c);
        }
        return sb.toString();
    }
}
