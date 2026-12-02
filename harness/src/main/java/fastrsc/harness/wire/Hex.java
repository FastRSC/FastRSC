package fastrsc.harness.wire;

import java.util.HexFormat;

/** Hex for reports. */
public final class Hex {

    private static final HexFormat HEX = HexFormat.of();

    private Hex() {}

    public static String of(byte[] b, int off, int len) {
        StringBuilder s = new StringBuilder(len * 3);
        for (int i = 0; i < len; i++) {
            if (i > 0) {
                s.append(' ');
            }
            s.append(HEX.toHexDigits(b[off + i]));
        }
        return s.toString();
    }

    public static String of(byte[] b) {
        return of(b, 0, b.length);
    }

    /**
     * {@code radius} bytes either side of offset {@code at}, the byte at {@code at} in brackets, within
     * the first {@code len} bytes of the stream and the part of it {@code b} holds. Ellipses mark that
     * the stream goes on.
     */
    public static String window(StreamWindow b, long len, long at, int radius) {
        long from = Math.max(b.base(), at - radius);
        long to = Math.min(len, at + radius + 1);
        StringBuilder s = new StringBuilder();
        if (from > 0) {
            s.append("… ");
        }
        for (long i = from; i < to; i++) {
            if (i > from) {
                s.append(' ');
            }
            if (i == at) {
                s.append('[').append(HEX.toHexDigits(b.at(i))).append(']');
            } else {
                s.append(HEX.toHexDigits(b.at(i)));
            }
        }
        if (at >= len) {
            s.append(to > from ? " " : "").append("[end]");
        }
        if (to < len) {
            s.append(" …");
        }
        return s.toString();
    }
}
