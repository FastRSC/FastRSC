package fastrsc.world.map;

import java.io.ByteArrayInputStream;
import java.io.IOException;
import java.io.InputStream;
import java.nio.file.Files;
import java.nio.file.Path;
import org.apache.commons.compress.compressors.bzip2.BZip2CompressorInputStream;

/**
 * A Jagex archive, read as {@code io/JContent.java} reads one: a six-byte header of uncompressed and
 * compressed length, then the archive, compressed whole unless the two lengths match; inside, an entry
 * table of name hash, uncompressed and compressed length.
 *
 * <p>In bzip2 mode, decompressing an entry ignores the entry: upstream writes a {@code BZh1} header over
 * bytes 2 to 5 of the archive, which are the first entry's hash, and decompresses from byte 2
 * ({@code JContent.java:19-30}). So a compressed entry reads as missing, and the first entry can no
 * longer be found afterwards. Kept, though latent: map archives 28 and up store their entries
 * uncompressed inside an archive compressed whole.
 *
 * <p>The old mode (maps before 28) decodes with upstream's {@code util/BZLib.java}, a bzip2 decoder for
 * a stream without its four-byte header; here a stream decoder is fed {@code BZh1} and the stream, which
 * gives the same bytes for a well-formed stream. Upstream would also start that decoder at byte 0 of a
 * whole-compressed archive, the header, rather than byte 6 ({@code JContent.java:50}); no map archive in
 * the old mode is compressed whole, and that case here leaves the archive zeroed rather than guessing
 * what {@code BZLib} makes of a header.
 */
final class JagArchive {

    private byte[] data;
    private final boolean bzip2;

    private JagArchive(boolean bzip2) {
        this.bzip2 = bzip2;
    }

    /** {@code JContent.open}: null where upstream's open fails. */
    static JagArchive open(Path file, boolean bzip2) {
        byte[] raw;
        try {
            raw = Files.readAllBytes(file);
        } catch (IOException e) {
            return null;
        }
        JagArchive a = new JagArchive(bzip2);
        a.data = raw;
        int uncompressed = (raw[0] & 0xFF) << 16 | (raw[1] & 0xFF) << 8 | raw[2] & 0xFF;
        int compressed = (raw[3] & 0xFF) << 16 | (raw[4] & 0xFF) << 8 | raw[5] & 0xFF;
        if (uncompressed == compressed) {
            byte[] stored = new byte[uncompressed];
            System.arraycopy(raw, 6, stored, 0, uncompressed);
            a.data = stored;
        } else {
            byte[] out = a.decompress(new byte[uncompressed], uncompressed, raw, compressed, 0);
            if (out == null) {
                return null;
            }
            a.data = out;
        }
        return a;
    }

    private byte[] decompress(byte[] dest, int uncompressedLength, byte[] src, int compressedLength, int offset) {
        if (!bzip2) {
            return headerless(dest, src, offset, compressedLength);
        }
        data[2] = 0x42;
        data[3] = 0x5A;
        data[4] = 0x68;
        data[5] = 0x31;
        return stream(data, 2, compressedLength + 4 + 4, dest);
    }

    /** {@code BZLib.decompress}: a bzip2 stream with its four-byte header left off. */
    private static byte[] headerless(byte[] dest, byte[] src, int offset, int length) {
        byte[] withHeader = new byte[4 + Math.max(0, Math.min(length, src.length - offset))];
        withHeader[0] = 0x42;
        withHeader[1] = 0x5A;
        withHeader[2] = 0x68;
        withHeader[3] = 0x31;
        System.arraycopy(src, offset, withHeader, 4, withHeader.length - 4);
        byte[] out = stream(withHeader, 0, withHeader.length, dest);
        return out == null ? dest : out;
    }

    /** {@code util/BZip2.java}: one {@code read} of the whole output; null on any failure. */
    private static byte[] stream(byte[] src, int offset, int length, byte[] dest) {
        try (InputStream in = new BZip2CompressorInputStream(new ByteArrayInputStream(src, offset, length))) {
            in.read(dest);
        } catch (IOException | RuntimeException e) {
            return null;
        }
        return dest;
    }

    /** {@code JContent.unpack}: an entry by name, case-insensitively; null when absent or unreadable. */
    Reader unpack(String name) {
        int entryCount = (data[0] & 0xFF) << 8 | data[1] & 0xFF;
        name = name.toUpperCase();
        int hash = 0;
        for (int i = 0; i < name.length(); i++) {
            hash = 61 * hash + (name.charAt(i) - 32);
        }
        int offset = 2 + 10 * entryCount;
        for (int i = 0; i < entryCount; i++) {
            int e = i * 10;
            int entryHash = (data[2 + e] & 0xFF) << 24 | (data[3 + e] & 0xFF) << 16 | (data[4 + e] & 0xFF) << 8
                    | data[5 + e] & 0xFF;
            int uncompressed = (data[6 + e] & 0xFF) << 16 | (data[7 + e] & 0xFF) << 8 | data[8 + e] & 0xFF;
            int compressed = (data[9 + e] & 0xFF) << 16 | (data[10 + e] & 0xFF) << 8 | data[11 + e] & 0xFF;
            if (hash == entryHash) {
                byte[] out = new byte[uncompressed];
                if (uncompressed == compressed) {
                    System.arraycopy(data, offset, out, 0, uncompressed);
                } else {
                    out = decompress(out, uncompressed, data, compressed, offset);
                    if (out == null) {
                        return null;
                    }
                }
                return new Reader(out);
            }
            offset += compressed;
        }
        return null;
    }

    /** {@code io/JContentFile.java}: a cursor over one entry. Reading past the end throws, as upstream's does. */
    static final class Reader {
        private final byte[] data;
        private int position;

        Reader(byte[] data) {
            this.data = data;
        }

        byte readByte() {
            return data[position++];
        }

        int readUnsignedByte() {
            return data[position++] & 0xFF;
        }
    }
}
