package fastrsc.server.ops;

/**
 * The world's inbound log: each packet a player sends, as its frame's bytes, with a small header, kept in a ring of a
 * fixed size in memory (for crash reports and quick looks) and, where configured, appended to compressed segment files
 * on disk by a writer thread of its own ({@link InboundLogWriter}). The game thread copies into preallocated buffers and
 * allocates nothing; it never waits for the writer: when the writer falls behind, the disk loses packets, which are
 * counted, and the ring keeps them. What a player keeps secret (a password, recovery answers or details, a bank PIN) is
 * withheld at capture, as is the payload of a packet that would not parse. Nothing here replays; {@link InboundRecords}
 * reads it, parsing only then.
 *
 * <p>A record is its type byte, its body's length as a varint, and the body ({@link InboundRecords} has the layouts).
 * Game thread, but for {@link #flush} and {@link #close}, which the stop calls once the game thread is done.
 */
public final class InboundLog {

    static final int TICK = 1;
    static final int PACKET = 2;
    static final int PLAYER = 3;
    static final int LOST = 4;
    static final int SEGMENT = 5;
    static final int SESSION = 6;

    /** The packet's payload is withheld: a secret, or a packet that would not parse. */
    public static final int WITHHELD = 1;
    /** The parser refused the packet. */
    public static final int MALFORMED = 2;
    /** The parser took the packet as nothing to process. */
    public static final int IGNORED = 4;
    /** A duel was open to decline as the packet came, which decides what its opcode means to the custom parser. */
    public static final int DUEL_DECLINABLE = 8;
    /** A map control sent it, a custom client's packet whatever the session's family: a deliberate deviation (design §2, D-map-control). */
    public static final int MAP = 16;
    /**
     * A hosted bot's engine sent it, a typed command read by the hosted decoder.
     * A deliberate deviation (design §2, D-hosted-engine).
     */
    public static final int HOSTED = 32;

    /** The longest payload a record keeps; a longer one is cut there, its length recorded whole. */
    static final int MAX_PAYLOAD = 5_000;

    private final byte[] ring;
    private int start;
    private int end;
    private int used;
    private long lastTick = Long.MIN_VALUE;
    private final byte[] scratch = new byte[64];
    private final InboundLogWriter writer;
    private long packets;
    private long ringBytesWritten;

    /**
     * @param ringBytes the ring's size
     * @param writer the disk's writer, or null for none
     */
    public InboundLog(int ringBytes, InboundLogWriter writer) {
        if (ringBytes < 1024) {
            throw new IllegalArgumentException("an inbound ring of " + ringBytes + " bytes");
        }
        this.ring = new byte[ringBytes];
        this.writer = writer;
    }

    public InboundLogWriter writer() {
        return writer;
    }

    /** The ring's size, and how many bytes it holds. */
    public int capacity() {
        return ring.length;
    }

    public int used() {
        return used;
    }

    /** Packets taken since boot, and bytes written to the ring. */
    public long packets() {
        return packets;
    }

    public long ringBytesWritten() {
        return ringBytesWritten;
    }

    /**
     * A player entered the world at {@code index}: its character, name and client family, which a reader names its
     * packets by.
     */
    public void player(long tick, long wallMs, int index, long databaseId, String name, int family) {
        tick(tick, wallMs);
        int n = 0;
        n = putShort(scratch, n, index);
        n = putVarLong(scratch, n, databaseId);
        scratch[n++] = (byte) family;
        int nameAt = n;
        int len = 0;
        for (int i = 0; i < name.length() && len < 12 + 20; i++) {
            char c = name.charAt(i);
            scratch[nameAt + 1 + len++] = (byte) (c < 128 ? c : '?');
        }
        scratch[nameAt] = (byte) len;
        n = nameAt + 1 + len;
        append(PLAYER, scratch, n, null, 0, 0);
    }

    /**
     * A packet of {@code opcode} and {@code payload}, its frame's length {@code length} as the parser reads it
     * ({@code Frame.length}), from the player at {@code index} with {@code databaseId}, taken at {@code tick};
     * {@code flags} as {@link #WITHHELD} and its siblings say.
     */
    public void packet(long tick, long wallMs, int index, long databaseId, int opcode, int flags, byte[] payload, int length) {
        tick(tick, wallMs);
        int kept = (flags & WITHHELD) != 0 ? 0 : Math.min(payload.length, MAX_PAYLOAD);
        int n = 0;
        n = putShort(scratch, n, index);
        n = putVarLong(scratch, n, databaseId);
        scratch[n++] = (byte) opcode;
        scratch[n++] = (byte) flags;
        n = putVarLong(scratch, n, length);
        append(PACKET, scratch, n, payload, 0, kept);
        packets++;
    }

    /**
     * A session attached to the player at {@code index} beside another, or one of its sessions let go of while another
     * stays ({@code attached} false): the connection's accept ordinal. A deliberate deviation (design §2, D-attach).
     */
    public void session(long tick, long wallMs, int index, long databaseId, boolean attached, int ordinal) {
        tick(tick, wallMs);
        int n = 0;
        n = putShort(scratch, n, index);
        n = putVarLong(scratch, n, databaseId);
        scratch[n++] = (byte) (attached ? 1 : 0);
        n = putVarLong(scratch, n, ordinal);
        append(SESSION, scratch, n, null, 0, 0);
    }

    /** A tick's mark, once a tick, before its first record. */
    private void tick(long tick, long wallMs) {
        if (tick == lastTick) {
            return;
        }
        lastTick = tick;
        int n = putVarLong(scratch, 0, tick);
        n = putLong(scratch, n, wallMs);
        append(TICK, scratch, n, null, 0, 0);
    }

    /** At a tick's end: the disk's writer is handed what it has waited for long enough. */
    public void tickEnd(long wallMs) {
        if (writer != null) {
            writer.tickEnd(wallMs);
        }
    }

    private void append(int type, byte[] head, int headLen, byte[] payload, int from, int payloadLen) {
        int body = headLen + payloadLen;
        int n = 1 + varLongSize(body) + body;
        if (n <= ring.length) {
            while (used + n > ring.length) {
                dropOldest();
            }
            put(end, (byte) type);
            int at = end + 1;
            at = putVarLongRing(at, body);
            copyIn(at, head, 0, headLen);
            copyIn(at + headLen, payload, from, payloadLen);
            end = (end + n) % ring.length;
            used += n;
            ringBytesWritten += n;
        }
        if (writer != null) {
            writer.append(type, body, head, headLen, payload, from, payloadLen);
        }
    }

    private void dropOldest() {
        int at = start + 1;
        long body = 0;
        int shift = 0;
        int read = 0;
        while (true) {
            int b = get(at + read) & 0xFF;
            read++;
            body |= (long) (b & 0x7F) << shift;
            if (b < 0x80) {
                break;
            }
            shift += 7;
        }
        int n = 1 + read + (int) body;
        start = (start + n) % ring.length;
        used -= n;
    }

    /** The ring's records, oldest first, as one array: what {@link InboundRecords} reads. */
    public byte[] ringBytes() {
        byte[] out = new byte[used];
        copyOut(start, out, used);
        return out;
    }

    /** Whatever the writer holds goes to disk now, and the disk's file is synced: a crash's, or a stop's. */
    public void flush() {
        if (writer != null) {
            writer.flush();
        }
    }

    public void close() {
        if (writer != null) {
            writer.close();
        }
    }

    private byte get(int i) {
        return ring[i % ring.length];
    }

    private void put(int i, byte b) {
        ring[i % ring.length] = b;
    }

    private int putVarLongRing(int at, long v) {
        while ((v & ~0x7FL) != 0) {
            put(at++, (byte) ((v & 0x7F) | 0x80));
            v >>>= 7;
        }
        put(at++, (byte) v);
        return at;
    }

    private void copyIn(int at, byte[] src, int from, int len) {
        if (len == 0) {
            return;
        }
        int to = at % ring.length;
        int first = Math.min(len, ring.length - to);
        System.arraycopy(src, from, ring, to, first);
        System.arraycopy(src, from + first, ring, 0, len - first);
    }

    private void copyOut(int at, byte[] dst, int len) {
        int from = at % ring.length;
        int first = Math.min(len, ring.length - from);
        System.arraycopy(ring, from, dst, 0, first);
        System.arraycopy(ring, 0, dst, first, len - first);
    }

    static int putShort(byte[] b, int n, int v) {
        b[n] = (byte) (v >>> 8);
        b[n + 1] = (byte) v;
        return n + 2;
    }

    static int putLong(byte[] b, int n, long v) {
        for (int k = 7; k >= 0; k--) {
            b[n + k] = (byte) v;
            v >>>= 8;
        }
        return n + 8;
    }

    static int putVarLong(byte[] b, int n, long v) {
        while ((v & ~0x7FL) != 0) {
            b[n++] = (byte) ((v & 0x7F) | 0x80);
            v >>>= 7;
        }
        b[n++] = (byte) v;
        return n;
    }

    static int varLongSize(long v) {
        int n = 1;
        while ((v & ~0x7FL) != 0) {
            n++;
            v >>>= 7;
        }
        return n;
    }
}
