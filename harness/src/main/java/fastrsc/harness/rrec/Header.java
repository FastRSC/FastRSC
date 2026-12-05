package fastrsc.harness.rrec;

import java.util.Arrays;

/** The 16-byte plain header of a {@code .rrec} file. */
public record Header(int formatVersion, int flags) {

    public boolean has(int flag) {
        return (flags & flag) != 0;
    }

    public byte[] encode() {
        ByteSink s = new ByteSink(Layout.HEADER_BYTES);
        s.bytes(Layout.MAGIC).u16(formatVersion).u16(flags).i64(0);
        return s.toByteArray();
    }

    public static Header decode(byte[] b) {
        if (b.length < Layout.HEADER_BYTES || !Arrays.equals(b, 0, 4, Layout.MAGIC, 0, 4)) {
            throw new FormatException("not an .rrec file: bad magic");
        }
        ByteSource s = new ByteSource(b, 4, Layout.HEADER_BYTES - 4);
        Header h = new Header(s.u16(), s.u16());
        if (h.formatVersion < 1 || h.formatVersion > Layout.FORMAT_VERSION) {
            throw new FormatException("format version " + h.formatVersion + ", this reader knows 1 to " + Layout.FORMAT_VERSION);
        }
        return h;
    }
}
