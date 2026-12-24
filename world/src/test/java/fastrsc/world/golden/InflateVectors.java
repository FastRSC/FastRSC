package fastrsc.world.golden;

import java.io.ByteArrayInputStream;
import java.io.ByteArrayOutputStream;
import java.io.EOFException;
import java.io.IOException;
import java.io.InputStream;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.Arrays;
import java.util.HexFormat;
import java.util.zip.Deflater;
import java.util.zip.Inflater;
import java.util.zip.InflaterInputStream;
import java.util.zip.ZipEntry;
import java.util.zip.ZipException;
import java.util.zip.ZipFile;
import java.util.zip.ZipOutputStream;

/**
 * What {@code java.util.zip} reads from deflate streams, whole, cut short and damaged, for the Rust port's inflater
 * ({@code rust/world}'s {@code io::inflate}) and zip reader to be held to: {@code InflateVectors <file>} writes
 * <ul>
 * <li>{@code stream <name> <hex>}: a raw deflate stream;
 * <li>{@code read <name> <edit> <outcome>}: what an {@code InflaterInputStream} over the stream reads to its end, the
 *     stream as it is ({@code whole}), its first bytes ({@code cut:<n>}) or with a byte changed
 *     ({@code xor:<at>:<mask>}): {@code ok <hash of the bytes>}, {@code eof} or {@code error <message>};
 * <li>{@code zip <name> <edit> <wanted> <outcome>}: what {@code readNBytes(wanted)} of the stream as a zip entry
 *     reads, the edit made to the entry's data in the archive: {@code ok <count> <hash>}, {@code eof <message>} or
 *     {@code error <message>}.
 * </ul>
 */
public final class InflateVectors {

    private InflateVectors() {
    }

    public static void main(String[] args) throws IOException {
        StringBuilder out = new StringBuilder();
        byte[] text = text(6000);
        stream(out, "default", deflate(text, Deflater.DEFAULT_COMPRESSION, Deflater.DEFAULT_STRATEGY), 23, 1500);
        stream(out, "huffman", deflate(text, Deflater.DEFAULT_COMPRESSION, Deflater.HUFFMAN_ONLY), 61, 1500);
        stream(out, "stored", deflate(Arrays.copyOf(text, 700), Deflater.NO_COMPRESSION, Deflater.DEFAULT_STRATEGY), 13, 300);
        stream(out, "fixed", deflate("a fixed block, a fixed block".getBytes(StandardCharsets.US_ASCII),
                Deflater.DEFAULT_COMPRESSION, Deflater.DEFAULT_STRATEGY), 1, 10);
        stream(out, "best", deflate(noisy(40000), Deflater.BEST_COMPRESSION, Deflater.DEFAULT_STRATEGY), 211, 30000);
        stream(out, "empty", deflate(new byte[0], Deflater.DEFAULT_COMPRESSION, Deflater.DEFAULT_STRATEGY), 1, 1);
        Files.writeString(Path.of(args[0]), out, StandardCharsets.UTF_8);
    }

    private static void stream(StringBuilder out, String name, byte[] stream, int step, int wanted) throws IOException {
        out.append("stream ").append(name).append(' ').append(HexFormat.of().formatHex(stream)).append('\n');
        out.append("read ").append(name).append(" whole ").append(read(stream)).append('\n');
        for (int n = 0; n < stream.length; n += step) {
            out.append("read ").append(name).append(" cut:").append(n).append(' ').append(read(Arrays.copyOf(stream, n))).append('\n');
        }
        int[] masks = {0x01, 0x80, 0x5a, 0xff, 0x10, 0x06};
        for (int at = 0, i = 0; at < stream.length; at += step, i++) {
            int mask = masks[i % masks.length];
            byte[] damaged = stream.clone();
            damaged[at] ^= (byte) mask;
            out.append("read ").append(name).append(" xor:").append(at).append(':').append(mask).append(' ').append(read(damaged)).append('\n');
        }
        // A block's header and its codes are where most of what zlib refuses lies.
        for (int at = 0; at < Math.min(40, stream.length); at++) {
            for (int mask : masks) {
                byte[] damaged = stream.clone();
                damaged[at] ^= (byte) mask;
                out.append("read ").append(name).append(" xor:").append(at).append(':').append(mask).append(' ').append(read(damaged)).append('\n');
                out.append("zip ").append(name).append(" xor:").append(at).append(':').append(mask).append(' ').append(wanted).append(' ')
                        .append(zip(stream, at, mask, -1, wanted)).append('\n');
            }
        }
        for (int w : new int[] {wanted, 1, wanted * 100}) {
            out.append("zip ").append(name).append(" whole ").append(w).append(' ').append(zip(stream, -1, 0, -1, w)).append('\n');
            for (int n = 0; n < stream.length; n += step * 3) {
                out.append("zip ").append(name).append(" cut:").append(n).append(' ').append(w).append(' ')
                        .append(zip(stream, -1, 0, n, w)).append('\n');
            }
            for (int at = 0, i = 0; at < stream.length; at += step, i++) {
                int mask = masks[i % masks.length];
                out.append("zip ").append(name).append(" xor:").append(at).append(':').append(mask).append(' ').append(w).append(' ')
                        .append(zip(stream, at, mask, -1, w)).append('\n');
            }
        }
    }

    private static byte[] text(int length) {
        byte[] b = new byte[length];
        long x = 88172645463325252L;
        for (int i = 0; i < length; i++) {
            x ^= x << 13;
            x ^= x >>> 7;
            x ^= x << 17;
            b[i] = (byte) ((x >>> 59) == 0 ? (x >>> 33) : "the quick brown fox ".charAt((i / 3 + (int) ((x >>> 40) & 1)) % 20));
        }
        return b;
    }

    private static byte[] noisy(int length) {
        byte[] b = text(length);
        for (int i = 0; i < length; i += 7) {
            b[i] = (byte) (i * 31 >> 3);
        }
        for (int i = 9000; i < 15000; i++) {
            b[i] = 0;
        }
        return b;
    }

    private static byte[] deflate(byte[] raw, int level, int strategy) {
        Deflater d = new Deflater(level, true);
        d.setStrategy(strategy);
        d.setInput(raw);
        d.finish();
        ByteArrayOutputStream out = new ByteArrayOutputStream();
        byte[] buf = new byte[4096];
        while (!d.finished()) {
            out.write(buf, 0, d.deflate(buf));
        }
        d.end();
        return out.toByteArray();
    }

    private static String read(byte[] stream) {
        ByteArrayOutputStream got = new ByteArrayOutputStream();
        Inflater inflater = new Inflater(true);
        try (InputStream in = new InflaterInputStream(new ByteArrayInputStream(stream), inflater, 512)) {
            in.transferTo(got);
            return "ok " + fnv(got.toByteArray(), got.size());
        } catch (EOFException e) {
            return "eof";
        } catch (ZipException e) {
            return "error " + e.getMessage();
        } catch (IOException e) {
            throw new IllegalStateException(e);
        } finally {
            inflater.end();
        }
    }

    /**
     * {@code readNBytes(wanted)} of an entry whose data is {@code stream}: with {@code at} not negative, the data's
     * byte there changed by {@code mask}; with {@code cut} not negative, the entry said to hold only that many bytes
     * of it.
     */
    private static String zip(byte[] stream, int at, int mask, int cut, int wanted) throws IOException {
        // A stored entry of the stream's bytes, then its headers changed to say it is deflated.
        ByteArrayOutputStream bytes = new ByteArrayOutputStream();
        java.util.zip.CRC32 crc = new java.util.zip.CRC32();
        crc.update(stream);
        try (ZipOutputStream zip = new ZipOutputStream(bytes)) {
            ZipEntry e = new ZipEntry("e");
            e.setMethod(ZipEntry.STORED);
            e.setSize(stream.length);
            e.setCompressedSize(stream.length);
            e.setCrc(crc.getValue());
            zip.putNextEntry(e);
            zip.write(stream);
            zip.closeEntry();
        }
        byte[] archive = bytes.toByteArray();
        int data = 30 + 1;
        int cen = data + stream.length;
        archive[8] = 8;
        archive[cen + 10] = 8;
        if (at >= 0) {
            archive[data + at] ^= (byte) mask;
        }
        if (cut >= 0) {
            for (int i = 0; i < 4; i++) {
                archive[cen + 20 + i] = (byte) (cut >>> (8 * i));
            }
        }
        Path file = Files.createTempFile("fastrsc-inflate", ".zip");
        try {
            Files.write(file, archive);
            try (ZipFile zip = new ZipFile(file.toFile()); InputStream in = zip.getInputStream(zip.getEntry("e"))) {
                byte[] got = new byte[wanted];
                int n = in.readNBytes(got, 0, wanted);
                return "ok " + n + " " + fnv(got, n);
            } catch (EOFException e) {
                return "eof " + e.getMessage();
            } catch (ZipException e) {
                return "error " + e.getMessage();
            }
        } finally {
            Files.delete(file);
        }
    }

    /** FNV-1a, 64 bits, in hex, of the first {@code length} bytes. */
    private static String fnv(byte[] bytes, int length) {
        long h = 0xcbf29ce484222325L;
        for (int i = 0; i < length; i++) {
            h ^= bytes[i] & 0xff;
            h *= 0x100000001b3L;
        }
        return String.format("%016x", h);
    }
}
