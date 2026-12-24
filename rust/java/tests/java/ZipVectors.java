import java.io.IOException;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.Arrays;
import java.util.HexFormat;
import java.util.Random;
import java.util.zip.Adler32;
import java.util.zip.CRC32;
import java.util.zip.Deflater;

/**
 * Writes zip.txt, the vectors of fastrsc-java's {@code zip}: inputs of each kind drawn from fixed seeds, each deflated
 * by {@code new Deflater(level)} as a caller that gives all its input and finishes does, with the stream's length and
 * CRC-32, and the whole stream of the shorter ones at level 4; and the CRC-32 and Adler-32 of some inputs.
 * {@code java rust/java/tests/java/ZipVectors.java rust/java/tests/vectors}, with the JDK the server runs. The kinds
 * reach every branch of zlib's lazy matching: stored, fixed and dynamic blocks, full symbol buffers, a window that
 * slides, matches cut at the lookahead, and length-3 matches too far to keep.
 */
public final class ZipVectors {

    static final String[] KINDS = {"random", "text", "runs", "skewed", "rows"};
    static final int[] LENGTHS = {0, 1, 2, 3, 4, 5, 17, 258, 262, 300, 1000, 4097, 29440, 32768, 65536, 65537, 100000, 300000};
    static final int[] LEVELS = {4, 5, 6, 7, 8, 9};
    static final int FULL = 300;

    public static void main(String[] args) throws IOException {
        StringBuilder out = new StringBuilder();
        for (String kind : KINDS) {
            for (int length : LENGTHS) {
                for (int level : LEVELS) {
                    for (long seed = 1; seed <= 2; seed++) {
                        byte[] input = input(kind, length, seed);
                        byte[] deflated = deflate(level, input, seed == 1 ? 1 << 20 : 64);
                        if (!Arrays.equals(deflated, deflate(level, input, 1 << 20))) {
                            throw new IllegalStateException("the output's room changed the stream");
                        }
                        CRC32 crc = new CRC32();
                        crc.update(deflated);
                        out.append("deflate\t").append(kind).append('\t').append(level).append('\t').append(length).append('\t')
                                .append(seed).append('\t').append(deflated.length).append('\t')
                                .append(String.format("%08x", crc.getValue())).append('\t')
                                .append(length <= FULL && level == 4 && seed == 1 ? HexFormat.of().formatHex(deflated) : "-").append('\n');
                    }
                }
            }
            for (int length : new int[] {0, 1, 100, 5552, 5553, 100000}) {
                byte[] input = input(kind, length, 3);
                CRC32 crc = new CRC32();
                crc.update(input);
                Adler32 adler = new Adler32();
                adler.update(input);
                out.append("checksums\t").append(kind).append('\t').append(length).append('\t')
                        .append(String.format("%08x", crc.getValue())).append('\t')
                        .append(String.format("%08x", adler.getValue())).append('\n');
            }
        }
        Files.writeString(Path.of(args[0]).resolve("zip.txt"), out, StandardCharsets.US_ASCII);
    }

    /** Deflated with {@code room} bytes of output a call, as a caller that grows nothing does. */
    static byte[] deflate(int level, byte[] input, int room) {
        Deflater d = new Deflater(level);
        d.setInput(input);
        d.finish();
        byte[] buf = new byte[room];
        java.io.ByteArrayOutputStream out = new java.io.ByteArrayOutputStream();
        while (!d.finished()) {
            int n = d.deflate(buf);
            out.write(buf, 0, n);
        }
        d.end();
        return out.toByteArray();
    }

    /** An input of {@code kind}: every draw is {@code nextInt(bound)} of {@code new Random(seed)}. */
    static byte[] input(String kind, int length, long seed) {
        Random r = new Random(seed);
        byte[] b = new byte[length];
        switch (kind) {
            case "random" -> {
                for (int i = 0; i < length; i++) {
                    b[i] = (byte) r.nextInt(256);
                }
            }
            case "text" -> {
                // Words of a small vocabulary, so matches repeat at every distance.
                byte[][] words = new byte[200][];
                for (int w = 0; w < words.length; w++) {
                    words[w] = new byte[2 + r.nextInt(9)];
                    for (int i = 0; i < words[w].length; i++) {
                        words[w][i] = (byte) ('a' + r.nextInt(26));
                    }
                }
                int i = 0;
                while (i < length) {
                    byte[] w = words[r.nextInt(r.nextInt(8) == 0 ? words.length : 20)];
                    for (int k = 0; k < w.length && i < length; k++) {
                        b[i++] = w[k];
                    }
                    if (i < length) {
                        b[i++] = (byte) (r.nextInt(10) == 0 ? '\n' : ' ');
                    }
                }
            }
            case "runs" -> {
                int i = 0;
                while (i < length) {
                    int v = r.nextInt(4) == 0 ? r.nextInt(256) : 0;
                    int n = 1 + r.nextInt(r.nextInt(2) == 0 ? 8 : 600);
                    for (int k = 0; k < n && i < length; k++) {
                        b[i++] = (byte) v;
                    }
                }
            }
            case "skewed" -> {
                for (int i = 0; i < length; i++) {
                    b[i] = (byte) (r.nextInt(6) * r.nextInt(6));
                }
            }
            case "rows" -> {
                // A sleep word's picture: rows of 1 + 245 * 3 bytes, black with runs of one of seven colours.
                int[] colours = {0x00FF00, 0xFFFFFF, 0xFF0000, 0xFFAFAF, 0x00FFFF, 0xFF00FF, 0xFFFF00};
                int i = 0;
                int x = 0;
                int colour = 0;
                int left = 0;
                while (i < length) {
                    if (x == 0) {
                        b[i++] = 0;
                    } else {
                        if (left-- <= 0) {
                            left = r.nextInt(12);
                            colour = r.nextInt(3) == 0 ? colours[r.nextInt(colours.length)] : 0;
                        }
                        for (int k = 2; k >= 0 && i < length; k--) {
                            b[i++] = (byte) (colour >> (8 * k));
                        }
                    }
                    x = (x + 1) % 246;
                }
            }
            default -> throw new IllegalArgumentException(kind);
        }
        return b;
    }
}
