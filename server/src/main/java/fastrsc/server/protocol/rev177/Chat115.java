package fastrsc.server.protocol.rev177;

import fastrsc.server.protocol.JagWords;
import java.io.IOException;
import java.io.InputStream;
import java.nio.charset.StandardCharsets;
import java.util.Arrays;

/**
 * The word code a 115 client sends and is sent chat in: a byte per letter, digit or mark, or one or two bytes naming a
 * word of a dictionary, a colour code first. The server decodes with the data root's jag words and censors with its bad
 * words (Payload115Parser.java:685-930), and encodes with a list of its own written into the generator
 * (Payload115Generator.java:550-726).
 */
public final class Chat115 {

    private Chat115() {}

    /** The generator's dictionary, all 4229 of which it searches (Payload115Generator.java:553-555). */
    public static final String[] GENERATOR_WORDS = generatorWords();

    private static final char[] LETTERS = {'A', 'B', 'C', 'D', 'E', 'F', 'G', 'H', 'I', 'J', 'K', 'L', 'M', 'N', 'O', 'P', 'Q', 'R',
        'S', 'T', 'U', 'V', 'W', 'X', 'Y', 'Z', '0', '1', '2', '3', '4', '5', '6', '7', '8', '9', ' ', '!', '?', '.', ',', ':', ';', '(',
        ')', '-', '&', '*', '\\', '\''};
    private static final String[] COLOURS = {"@red@", "@gre@", "@blu@", "@cya@", "@ran@", "@whi@", "@bla@", "@ora@", "@yel@", "@mag@"};

    private static String[] generatorWords() {
        try (InputStream in = Chat115.class.getResourceAsStream("words115.txt")) {
            return new String(in.readAllBytes(), StandardCharsets.UTF_8).split("\n");
        } catch (IOException e) {
            throw new IllegalStateException(e);
        }
    }

    /**
     * {@code read115RSCString} (Payload115Parser.java:685-790): decoded with the jag words, censored up to twice
     * ({@link #censor}), cut to 80, lower-cased, a capital after each '.', '!' or '?', the colour first; a code past the
     * end or a word past the list is "eep!".
     */
    public static String decode(byte[] data, JagWords words) {
        String[] good = words.good();
        StringBuilder text = new StringBuilder();
        String colour = "";
        try {
            for (int i = 0; i < data.length; i++) {
                int c = data[i] & 255;
                if (c < 50) {
                    text.append(LETTERS[c]);
                } else if (c < 70) {
                    i++;
                    text.append(good[(c - 50) * 256 + (data[i] & 255)]).append(' ');
                } else if (c < 90) {
                    i++;
                    text.append(good[(c - 70) * 256 + (data[i] & 255)]);
                } else if (c < 255) {
                    text.append(good[c - 90]).append(' ');
                } else {
                    i++;
                    int code = data[i] & 255;
                    if (code < COLOURS.length) {
                        colour = COLOURS[code];
                    }
                }
            }
        } catch (ArrayIndexOutOfBoundsException e) {
            return "eep!";
        }
        String s = text.toString();
        for (int pass = 0; pass < 2; pass++) {
            String before = s;
            s = censor(s, words.bad());
            if (s.equals(before)) {
                break;
            }
        }
        if (s.length() > 80) {
            s = s.substring(0, 80);
        }
        s = s.toLowerCase();
        StringBuilder out = new StringBuilder(colour);
        boolean capital = true;
        for (int i = 0; i < s.length(); i++) {
            char c = s.charAt(i);
            if (c >= 'a' && c <= 'z' && capital) {
                capital = false;
                c = (char) (c + 'A' - 'a');
            }
            if (c == '.' || c == '!' || c == '?') {
                capital = true;
            }
            out.append(c);
        }
        return out.toString();
    }

    /**
     * {@code hn} (Payload115Parser.java:792-868): each bad word of the first 200 matched loosely ({@link #alike}, gaps by
     * {@link #filler}) from each character on; a match holding a capital has its capitals, digits and marks starred. Any
     * failure, as a list shorter than 200, is "wibble!".
     */
    static String censor(String s, String[] bad) {
        char[] lower = new char[1000];
        try {
            int n = s.length();
            s.toLowerCase().getChars(0, n, lower, 0);
            for (int from = 0; from < n; from++) {
                char first = lower[from];
                for (int w = 0; w < 200; w++) {
                    String word = bad[w];
                    char prev = word.charAt(0);
                    if (!alike(prev, first, 0)) {
                        continue;
                    }
                    int matched = 1;
                    int length = word.length();
                    char next = word.charAt(1);
                    int slack = length >= 6 ? 1 : 0;
                    for (int at = from + 1; at < n; at++) {
                        char c = lower[at];
                        if (alike(next, c, length)) {
                            matched++;
                            if (matched >= length) {
                                boolean capital = false;
                                for (int k = from; k <= at; k++) {
                                    if (s.charAt(k) >= 'A' && s.charAt(k) <= 'Z') {
                                        capital = true;
                                        break;
                                    }
                                }
                                if (!capital) {
                                    break;
                                }
                                StringBuilder starred = new StringBuilder(s.length());
                                for (int k = 0; k < s.length(); k++) {
                                    char o = s.charAt(k);
                                    starred.append(k < from || k > at || o == ' ' || o >= 'a' && o <= 'z' ? o : '*');
                                }
                                s = starred.toString();
                                break;
                            }
                            prev = next;
                            next = word.charAt(matched);
                        } else if (!filler(prev, c, length)) {
                            slack--;
                            if (slack < 0) {
                                break;
                            }
                        }
                    }
                }
            }
            return s;
        } catch (RuntimeException e) {
            return "wibble!";
        }
    }

    /** {@code dn} (Payload115Parser.java:870-903): a character, or one written for it. */
    private static boolean alike(char want, char c, int length) {
        if (want == c) {
            return true;
        }
        return switch (want) {
            case 'i' -> c == 'y' || c == '1' || c == '!' || c == ':' || c == ';' || length >= 4 && c == 'l';
            case 's' -> c == '5' || c == 'z';
            case 'e' -> c == '3';
            case 'a' -> c == '4';
            case 'o' -> c == '0' || c == '*';
            case 'u', 'w' -> c == 'v';
            case 'c', 'k' -> c == '(' || c == (want == 'c' ? 'k' : 'c');
            default -> false;
        };
    }

    /** {@code qn} (Payload115Parser.java:905-929): a character that may stand between two of a bad word's. */
    private static boolean filler(char prev, char c, int length) {
        if (prev == c) {
            return true;
        }
        if (c < 'a' || c > 'u' && c != 'y') {
            return true;
        }
        if (prev == 'i' && c == 'y' || prev == 'c' && c == 'k' || prev == 'k' && c == 'c') {
            return true;
        }
        return length >= 5 && vowel(prev) && vowel(c);
    }

    private static boolean vowel(char c) {
        return c == 'a' || c == 'e' || c == 'i' || c == 'o' || c == 'u' || c == 'y';
    }

    /**
     * {@code make115ChatMessage} (Payload115Generator.java:550-673): the first 80 characters lower-cased with a space
     * after, a leading colour code as 255 and its index, then each run of letters, digits and apostrophes as a word of
     * {@code dictionary} where it is one (with the space after it folded in when it is one of the first 165), else its
     * letters, and each other character as its code, the last space dropped. What overflows the 200 bytes is cut. The
     * generator's dictionary is {@link #GENERATOR_WORDS}.
     */
    public static byte[] encode(String message, String[] dictionary) {
        byte[] out = new byte[200];
        int n = 0;
        try {
            if (message.length() > 80) {
                message = message.substring(0, 80);
            }
            message = message.toLowerCase() + " ";
            for (int i = 0; i < COLOURS.length; i++) {
                if (message.startsWith(COLOURS[i])) {
                    out[n++] = -1;
                    out[n++] = (byte) i;
                    message = message.substring(5);
                }
            }
            StringBuilder run = new StringBuilder();
            for (int j = 0; j < message.length(); j++) {
                char c = message.charAt(j);
                if (c >= 'a' && c <= 'z' || c >= '0' && c <= '9' || c == '\'') {
                    run.append(c);
                    continue;
                }
                int code = code(c);
                if (run.length() > 0) {
                    String word = run.toString();
                    for (int m = 0; m < dictionary.length; m++) {
                        if (word.equals(dictionary[m])) {
                            if (code == 36 && m < 165) {
                                out[n++] = (byte) (m + 90);
                                code = -1;
                            } else if (code == 36) {
                                out[n++] = (byte) (m / 256 + 50);
                                out[n++] = (byte) (m & 0xFF);
                                code = -1;
                            } else {
                                out[n++] = (byte) (m / 256 + 70);
                                out[n++] = (byte) (m & 0xFF);
                            }
                            run.setLength(0);
                            break;
                        }
                    }
                }
                for (int m = 0; m < run.length(); m++) {
                    out[n++] = (byte) code(run.charAt(m));
                }
                run.setLength(0);
                if (code != -1 && j < message.length() - 1) {
                    out[n++] = (byte) code;
                }
            }
        } catch (ArrayIndexOutOfBoundsException e) {
            // the bytes written so far
        }
        return Arrays.copyOf(out, n);
    }

    /** {@code xn} (Payload115Generator.java:675-726): a letter, a digit or a mark's code; a space for anything else. */
    private static int code(char c) {
        if (c >= 'a' && c <= 'z') {
            return c - 'a';
        }
        if (c >= '0' && c <= '9') {
            return c + 26 - '0';
        }
        int mark = " !?.,:;()-&*\\'".indexOf(c);
        return mark < 0 ? 36 : 36 + mark;
    }
}
