package fastrsc.server.protocol;

import java.util.Arrays;

/**
 * The nibble code the 177 to 204 clients send and are sent chat in: {@code StringUtil.compressMessage} and
 * {@code decompressMessage} (util/rsc/StringUtil.java:297-399). The thirteen commonest characters take four bits,
 * the other forty-eight eight; anything else is sent as a space.
 */
public final class ChatCompression {

    private ChatCompression() {}

    private static final char[] DICTIONARY = {' ', 'e', 't', 'a', 'o', 'i', 'h', 'n', 's', 'r', 'd', 'l', 'u', 'm', 'w', 'c', 'y',
        'f', 'g', 'p', 'b', 'v', 'k', 'x', 'j', 'q', 'z', '0', '1', '2', '3', '4', '5', '6', '7', '8', '9', ' ', '!', '?', '.', ',',
        ':', ';', '(', ')', '-', '&', '*', '\\', '\'', '@', '#', '+', '=', '£', '$', '%', '"', '[', ']'};

    /** The index of each character below 256 in {@link #DICTIONARY}, its first occurrence; 0 for one it lacks. */
    private static final byte[] INDEX = new byte[256];

    static {
        for (int i = DICTIONARY.length - 1; i >= 0; i--) {
            INDEX[DICTIONARY[i]] = (byte) i;
        }
    }

    /** {@code compressMessage} (StringUtil.java:297-344): the first 80 characters lower-cased, then coded. */
    public static byte[] compress(String message) {
        byte[] out = new byte[100];
        if (message.length() > 80) {
            message = message.substring(0, 80);
        }
        message = message.toLowerCase();
        int n = 0;
        int pending = -1;
        for (int i = 0; i < message.length(); i++) {
            char c = message.charAt(i);
            int index = c < 256 ? INDEX[c] : 0;
            if (index > 12) {
                index += 195;
            }
            if (pending == -1) {
                if (index < 13) {
                    pending = index;
                } else {
                    out[n++] = (byte) index;
                }
            } else if (index < 13) {
                out[n++] = (byte) ((pending << 4) + index);
                pending = -1;
            } else {
                out[n++] = (byte) ((pending << 4) + (index >> 4));
                pending = index & 15;
            }
        }
        if (pending != -1) {
            out[n++] = (byte) (pending << 4);
        }
        return Arrays.copyOf(out, n);
    }

    /**
     * {@code decompressMessage} (StringUtil.java:346-399): decoded, then an '@' past the fifth character and every '%'
     * made a space, and the first letter of the line and after each '.' or '!' upper-cased. Upstream decodes into a
     * hundred characters, so more than that throws, as it does there.
     */
    public static String decompress(byte[] data) {
        char[] out = new char[100];
        int n = 0;
        int pending = -1;
        for (byte b : data) {
            int c = b & 255;
            for (int shift = 4; shift >= 0; shift -= 4) {
                int nibble = c >> shift & 15;
                if (pending == -1) {
                    if (nibble < 13) {
                        out[n++] = DICTIONARY[nibble];
                    } else {
                        pending = nibble;
                    }
                } else {
                    out[n++] = DICTIONARY[(pending << 4) + nibble - 195];
                    pending = -1;
                }
            }
        }
        boolean capital = true;
        for (int i = 0; i < n; i++) {
            char c = out[i];
            if (i > 4 && c == '@') {
                out[i] = ' ';
            }
            if (c == '%') {
                out[i] = ' ';
            }
            if (capital && c >= 'a' && c <= 'z') {
                out[i] = (char) (out[i] - 32);
                capital = false;
            }
            if (c == '.' || c == '!') {
                capital = true;
            }
        }
        return new String(out, 0, n);
    }
}
