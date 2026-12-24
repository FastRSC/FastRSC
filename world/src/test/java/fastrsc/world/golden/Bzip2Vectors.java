package fastrsc.world.golden;

import java.io.ByteArrayInputStream;
import java.io.ByteArrayOutputStream;
import java.io.IOException;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.Arrays;
import org.apache.commons.compress.compressors.bzip2.BZip2CompressorInputStream;
import org.apache.commons.compress.compressors.bzip2.BZip2CompressorOutputStream;

/**
 * What commons-compress 1.18 reads from a bzip2 stream, whole and damaged, for the Rust port's decoder
 * ({@code rust/world}'s {@code io::bzip2}) to be held to: {@code Bzip2Vectors <directory>} writes {@code blocks.bz2},
 * 260,000 bytes compressed at block size 1 (noise, runs, text with noise in it, a pattern with runs of zero), and
 * {@code bzip2.txt}, a line for each way of reading it: its name, whether the one read {@code JagArchive} makes ended
 * or threw, and a hash of the destination afterwards, which started as {@code 0x55} bytes.
 */
public final class Bzip2Vectors {

    private Bzip2Vectors() {
    }

    public static void main(String[] args) throws IOException {
        byte[] raw = new byte[260000];
        long x = 88172645463325252L;
        for (int i = 0; i < raw.length; i++) {
            x ^= x << 13;
            x ^= x >>> 7;
            x ^= x << 17;
            if (i < 20000) {
                raw[i] = (byte) (x >>> 40);
            } else if (i < 60000) {
                raw[i] = (byte) ((i / 300) * 7);
            } else if (i < 230000) {
                raw[i] = (byte) ((x >>> 56) == 0 ? (x >>> 33) : 'a' + (i % 7));
            } else {
                raw[i] = (byte) (i % 251 < 3 ? 0 : (i >> 9));
            }
        }
        ByteArrayOutputStream compressed = new ByteArrayOutputStream();
        try (BZip2CompressorOutputStream bz = new BZip2CompressorOutputStream(compressed, 1)) {
            bz.write(raw);
        }
        byte[] s = compressed.toByteArray();
        Path dir = Path.of(args[0]);
        Files.write(dir.resolve("blocks.bz2"), s);

        StringBuilder out = new StringBuilder();
        out.append("raw ").append(fnv(raw)).append('\n');
        out.append(read("whole", s, raw.length));
        out.append(read("longer", s, raw.length + 10));
        out.append(read("shorter", s, 150000));
        out.append(read("cut-2000", Arrays.copyOf(s, s.length - 2000), raw.length));
        out.append(read("first-3000", Arrays.copyOf(s, 3000), raw.length));
        out.append(read("headerless", Arrays.copyOfRange(s, 4, s.length), raw.length));
        out.append(read("flip-middle", flipped(s, s.length / 2, 0x10), raw.length));
        out.append(read("flip-end", flipped(s, s.length - 3, 0x01), raw.length));
        out.append(read("flip-20", flipped(s, 20, 0x04), raw.length));
        out.append(read("flip-12", flipped(s, 12, 0x80), raw.length));
        out.append(read("flip-level", flipped(s, 3, 0x08), raw.length));
        out.append(read("empty", new byte[0], raw.length));
        Files.writeString(dir.resolve("bzip2.txt"), out, StandardCharsets.UTF_8);
    }

    private static byte[] flipped(byte[] stream, int at, int bits) {
        byte[] out = stream.clone();
        out[at] ^= (byte) bits;
        return out;
    }

    private static String read(String name, byte[] stream, int length) {
        byte[] dest = new byte[length];
        Arrays.fill(dest, (byte) 0x55);
        String how = "ok";
        try (BZip2CompressorInputStream in = new BZip2CompressorInputStream(new ByteArrayInputStream(stream))) {
            int _ = in.read(dest, 0, dest.length);
        } catch (IOException | RuntimeException e) {
            how = "error";
        }
        return name + " " + how + " " + fnv(dest) + "\n";
    }

    /** FNV-1a, 64 bits, in hex. */
    private static String fnv(byte[] bytes) {
        long h = 0xcbf29ce484222325L;
        for (byte b : bytes) {
            h ^= b & 0xff;
            h *= 0x100000001b3L;
        }
        return String.format("%016x", h);
    }
}
