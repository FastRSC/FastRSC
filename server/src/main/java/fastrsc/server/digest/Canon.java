package fastrsc.server.digest;

import java.util.Arrays;

/**
 * The canonical bytes of one digest entity (record/replay §10.6), in a buffer reused from entity to
 * entity: every integer a zigzag LEB128 varint, a boolean one byte, a string its UTF-8 length and
 * bytes as {@code String.getBytes(UTF_8)} gives them, a nullable string a "present" boolean first, a
 * list its count then its elements.
 */
public final class Canon implements Fields {

    private byte[] buf = new byte[512];
    private int len;

    public Canon reset() {
        len = 0;
        return this;
    }

    public long hash(long seed) {
        return Xxh64.hash(buf, 0, len, seed);
    }

    public byte[] bytes() {
        return Arrays.copyOf(buf, len);
    }

    public void writeVarint(long v) {
        long z = (v << 1) ^ (v >> 63);
        ensure(10);
        while ((z & ~0x7FL) != 0) {
            buf[len++] = (byte) ((z & 0x7F) | 0x80);
            z >>>= 7;
        }
        buf[len++] = (byte) z;
    }

    public void writeBool(boolean b) {
        ensure(1);
        buf[len++] = (byte) (b ? 1 : 0);
    }

    public void writeString(String s) {
        byte[] utf8 = s.getBytes(java.nio.charset.StandardCharsets.UTF_8);
        writeVarint(utf8.length);
        ensure(utf8.length);
        System.arraycopy(utf8, 0, buf, len, utf8.length);
        len += utf8.length;
    }

    @Override
    public void num(String name, long v) {
        writeVarint(v);
    }

    @Override
    public void bool(String name, boolean v) {
        writeBool(v);
    }

    @Override
    public void str(String name, String v) {
        writeString(v);
    }

    @Override
    public void optStr(String name, String v) {
        writeBool(v != null);
        if (v != null) {
            writeString(v);
        }
    }

    @Override
    public void list(String name, int count) {
        writeVarint(count);
    }

    @Override
    public void item() {}

    @Override
    public void close() {}

    private void ensure(int more) {
        if (len + more > buf.length) {
            buf = Arrays.copyOf(buf, Math.max(buf.length * 2, len + more));
        }
    }
}
