package fastrsc.harness.rrec;

/**
 * The on-disk layout of a {@code .rrec} file (record/replay design §3, §9.11):
 *
 * <pre>
 * header  16 B   magic "RRC\1", u16 format version (1 to 3), u16 flags, 8 reserved bytes
 * chunk*         u8 codec (0 none, 1 zstd), u32 raw length, u32 stored length, u32 CRC-32 of the raw
 *                bytes, stored bytes
 * footer  16 B   u64 file offset of the chunk holding END, u32 chunk count, magic "RRC\1"
 * </pre>
 *
 * All integers are big-endian. A chunk's raw bytes are whole records; a zstd chunk is one frame. END
 * sits alone in the last chunk. A file without the footer is read chunk by chunk up to its last whole
 * chunk.
 */
public final class Layout {

    public static final byte[] MAGIC = {'R', 'R', 'C', 1};
    /** What this writer writes; the reader also reads formats 1 and 2. */
    public static final int FORMAT_VERSION = 3;
    public static final int HEADER_BYTES = 16;
    public static final int CHUNK_HEADER_BYTES = 13;
    public static final int FOOTER_BYTES = 16;

    public static final int FLAG_WALL_CLOCK = 1;
    public static final int FLAG_CLIENT_PACED = 1 << 1;
    public static final int FLAG_TRUNCATED = 1 << 2;

    public static final int CODEC_NONE = 0;
    public static final int CODEC_ZSTD = 1;

    private Layout() {}

    public static String flagNames(int flags) {
        StringBuilder s = new StringBuilder();
        if ((flags & FLAG_WALL_CLOCK) != 0) {
            s.append("wall-clock ");
        }
        if ((flags & FLAG_CLIENT_PACED) != 0) {
            s.append("client-paced ");
        }
        if ((flags & FLAG_TRUNCATED) != 0) {
            s.append("truncated ");
        }
        int rest = flags & ~(FLAG_WALL_CLOCK | FLAG_CLIENT_PACED | FLAG_TRUNCATED);
        if (rest != 0) {
            s.append("0x").append(Integer.toHexString(rest)).append(' ');
        }
        return s.isEmpty() ? "-" : s.toString().trim();
    }

    public static String codecName(int codec) {
        return switch (codec) {
            case CODEC_NONE -> "none";
            case CODEC_ZSTD -> "zstd";
            default -> "codec" + codec;
        };
    }
}
