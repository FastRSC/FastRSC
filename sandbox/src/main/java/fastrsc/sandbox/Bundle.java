package fastrsc.sandbox;

import java.io.ByteArrayOutputStream;
import java.io.DataOutputStream;
import java.io.IOException;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.List;
import java.util.Map;
import java.util.SortedMap;

/**
 * A world's data root as one file: each file's path under the root and its bytes, in the order given. A world
 * compiled to WebAssembly has no disk; its host fetches the bundle and the world unpacks it before it boots.
 */
public final class Bundle {

    private static final byte[] MAGIC = "fastrsc-bundle-1\n".getBytes(StandardCharsets.US_ASCII);

    private Bundle() {}

    /** {@code files}, by their paths under a data root ({@code /} between names), in path order. */
    public static byte[] pack(SortedMap<String, byte[]> files) throws IOException {
        ByteArrayOutputStream bytes = new ByteArrayOutputStream();
        DataOutputStream out = new DataOutputStream(bytes);
        out.write(MAGIC);
        for (Map.Entry<String, byte[]> f : files.entrySet()) {
            String p = f.getKey();
            if (p.isEmpty() || p.startsWith("/") || p.contains("\\") || List.of(p.split("/")).contains("..")) {
                throw new IllegalArgumentException("not a path under a data root: " + p);
            }
            byte[] name = p.getBytes(StandardCharsets.UTF_8);
            out.writeInt(name.length);
            out.write(name);
            out.writeInt(f.getValue().length);
            out.write(f.getValue());
        }
        return bytes.toByteArray();
    }

    /** Writes the bundle's files under {@code root}; their number. */
    public static int unpack(byte[] b, Path root) throws IOException {
        for (int i = 0; i < MAGIC.length; i++) {
            if (b.length < MAGIC.length || b[i] != MAGIC[i]) {
                throw new IOException("not a fastrsc data bundle");
            }
        }
        int at = MAGIC.length;
        int files = 0;
        while (at < b.length) {
            int n = at + 4 <= b.length ? readInt(b, at) : -1;
            at += 4;
            if (n < 0 || at + n + 4 > b.length) {
                throw new IOException("a truncated data bundle");
            }
            String name = new String(b, at, n, StandardCharsets.UTF_8);
            at += n;
            int length = readInt(b, at);
            at += 4;
            if (length < 0 || at + length > b.length) {
                throw new IOException("a truncated data bundle: " + name);
            }
            if (name.isEmpty() || name.startsWith("/") || name.contains("\\") || List.of(name.split("/")).contains("..")) {
                throw new IOException("not a path under a data root: " + name);
            }
            Path file = root.resolve(name);
            Files.createDirectories(file.getParent());
            byte[] data = new byte[length];
            System.arraycopy(b, at, data, 0, length);
            Files.write(file, data);
            at += length;
            files++;
        }
        return files;
    }

    private static int readInt(byte[] b, int at) {
        return (b[at] & 0xFF) << 24 | (b[at + 1] & 0xFF) << 16 | (b[at + 2] & 0xFF) << 8 | b[at + 3] & 0xFF;
    }
}
