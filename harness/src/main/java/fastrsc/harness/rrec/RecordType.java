package fastrsc.harness.rrec;

/** The record type byte of record/replay design §3. */
public enum RecordType {
    META(0x01),
    INIT(0x02),
    TICK_START(0x03),
    TICK_END(0x04),
    CONN_OPEN(0x10),
    IN(0x11),
    OUT(0x12),
    OUT_FENCE(0x13),
    DELIVER(0x14),
    CLIENT_CLOSE(0x15),
    SERVER_CLOSE(0x16),
    PEER_CLOSE(0x17),
    ADMIT(0x18),
    LOGIN(0x20),
    JOIN(0x21),
    LOGOUT(0x22),
    SESSION_ID(0x23),
    HOST(0x30),
    HOOK(0x31),
    MARK(0x32),
    ASYNC(0x40),
    SAVED(0x50),
    BUS(0x60),
    END(0x7F),
    UNKNOWN(-1);

    private static final RecordType[] BY_BYTE = new RecordType[256];

    static {
        for (RecordType t : values()) {
            if (t.code >= 0) {
                BY_BYTE[t.code] = t;
            }
        }
    }

    public final int code;

    RecordType(int code) {
        this.code = code;
    }

    /** The type for {@code code}, or {@link #UNKNOWN}. */
    public static RecordType of(int code) {
        RecordType t = BY_BYTE[code & 0xFF];
        return t == null ? UNKNOWN : t;
    }
}
