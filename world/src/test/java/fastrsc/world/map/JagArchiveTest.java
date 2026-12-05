package fastrsc.world.map;

import static org.junit.jupiter.api.Assertions.assertArrayEquals;
import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertNotNull;
import static org.junit.jupiter.api.Assertions.assertNull;

import java.io.ByteArrayOutputStream;
import java.io.IOException;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.Arrays;
import org.apache.commons.compress.compressors.bzip2.BZip2CompressorOutputStream;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

class JagArchiveTest {

    @TempDir
    Path dir;

    private static int hash(String name) {
        name = name.toUpperCase();
        int h = 0;
        for (int i = 0; i < name.length(); i++) {
            h = 61 * h + (name.charAt(i) - 32);
        }
        return h;
    }

    /** A bzip2 stream without its four-byte {@code BZh1} header, as Jagex archives hold one. */
    private static byte[] headerless(byte[] raw) throws IOException {
        ByteArrayOutputStream out = new ByteArrayOutputStream();
        try (BZip2CompressorOutputStream bz = new BZip2CompressorOutputStream(out, 1)) {
            bz.write(raw);
        }
        byte[] b = out.toByteArray();
        return Arrays.copyOfRange(b, 4, b.length);
    }

    /** An archive of entries, each stored as given, behind a header saying the archive is stored. */
    private Path archive(String[] names, byte[][] stored, int[] uncompressed) throws IOException {
        ByteArrayOutputStream body = new ByteArrayOutputStream();
        body.write(names.length >> 8);
        body.write(names.length);
        for (int i = 0; i < names.length; i++) {
            int h = hash(names[i]);
            body.write(new byte[] {(byte) (h >> 24), (byte) (h >> 16), (byte) (h >> 8), (byte) h});
            int u = uncompressed[i];
            int c = stored[i].length;
            body.write(new byte[] {(byte) (u >> 16), (byte) (u >> 8), (byte) u, (byte) (c >> 16), (byte) (c >> 8), (byte) c});
        }
        for (byte[] s : stored) {
            body.write(s);
        }
        byte[] b = body.toByteArray();
        ByteArrayOutputStream file = new ByteArrayOutputStream();
        file.write(new byte[] {(byte) (b.length >> 16), (byte) (b.length >> 8), (byte) b.length,
            (byte) (b.length >> 16), (byte) (b.length >> 8), (byte) b.length});
        file.write(b);
        Path p = dir.resolve("a.jag");
        Files.write(p, file.toByteArray());
        return p;
    }

    @Test
    void storedEntriesReadBack() throws IOException {
        Path p = archive(new String[] {"m1.jm", "m2.jm"}, new byte[][] {{1, 2, 3}, {4, 5}}, new int[] {3, 2});
        JagArchive a = JagArchive.open(p, true);
        assertNotNull(a);
        assertEquals(4, a.unpack("M2.JM").readUnsignedByte());
        assertEquals(1, a.unpack("m1.jm").readByte());
        assertNull(a.unpack("m3.jm"));
    }

    @Test
    void oldModeDecompressesEachEntry() throws IOException {
        byte[] raw = "sector bytes".getBytes();
        Path p = archive(new String[] {"m0.dat"}, new byte[][] {headerless(raw)}, new int[] {raw.length});
        JagArchive.Reader r = JagArchive.open(p, false).unpack("m0.dat");
        byte[] got = new byte[raw.length];
        for (int i = 0; i < got.length; i++) {
            got[i] = r.readByte();
        }
        assertArrayEquals(raw, got);
    }

    @Test
    void bzip2ModeLosesACompressedEntryAndTheFirstEntrysName() throws IOException {
        byte[] raw = "sector bytes".getBytes();
        Path p = archive(new String[] {"first", "packed"}, new byte[][] {{9}, headerless(raw)}, new int[] {1, raw.length});
        JagArchive a = JagArchive.open(p, true);
        assertNotNull(a.unpack("first"));
        assertNull(a.unpack("packed"), "decompression starts at byte 2 of the archive, not at the entry");
        assertNull(a.unpack("first"), "and the BZh1 written over bytes 2-5 replaced the first entry's hash");
    }
}
