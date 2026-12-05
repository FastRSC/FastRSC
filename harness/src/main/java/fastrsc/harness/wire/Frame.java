package fastrsc.harness.wire;

import java.util.Arrays;

/**
 * One unit of a connection's byte stream: a protocol frame, or a run of pre-login bytes the server
 * writes raw. {@link #bytes} is the whole unit, header included; a normaliser may rewrite it in place.
 */
public final class Frame {

    public enum Kind {
        SESSION_ID,
        LOGIN_RESPONSE,
        FRAME,
        /** A frame cut off by the end of the bytes at hand. */
        PARTIAL,
        /** Bytes that do not frame: an authentic stream whose keys are not known, or garbage. */
        RAW
    }

    public final Kind kind;
    public final long start;
    public final int opcode;
    public final String name;
    /** The bytes of a {@link Kind#FRAME} before its payload: the length and the opcode. */
    public final int overhead;
    private byte[] bytes;

    /** A unit of the custom protocol, whose frames have a u16 length. */
    public Frame(Kind kind, long start, int opcode, String name, byte[] bytes) {
        this(kind, start, opcode, name, bytes, 3);
    }

    public Frame(Kind kind, long start, int opcode, String name, byte[] bytes, int overhead) {
        this.kind = kind;
        this.start = start;
        this.opcode = opcode;
        this.name = name;
        this.bytes = bytes;
        this.overhead = overhead;
    }

    public int payloadLength() {
        return bytes.length - overhead;
    }

    public byte[] bytes() {
        return bytes;
    }

    public void bytes(byte[] replacement) {
        this.bytes = replacement;
    }

    public int length() {
        return bytes.length;
    }

    public long end() {
        return start + bytes.length;
    }

    public boolean contains(long offset) {
        return offset >= start && offset < end();
    }

    public String label() {
        return switch (kind) {
            case FRAME, PARTIAL -> Opcodes.label(opcode, name) + (kind == Kind.PARTIAL ? " (partial)" : "");
            case SESSION_ID -> "session ID";
            case LOGIN_RESPONSE -> "login response " + (bytes.length > 0 ? bytes[0] & 0xFF : -1);
            case RAW -> "raw";
        };
    }

    public Frame copy() {
        return new Frame(kind, start, opcode, name, bytes.clone(), overhead);
    }

    @Override
    public boolean equals(Object o) {
        return o instanceof Frame f && kind == f.kind && opcode == f.opcode && Arrays.equals(bytes, f.bytes);
    }

    @Override
    public int hashCode() {
        return Arrays.hashCode(bytes);
    }

    @Override
    public String toString() {
        return label() + " @" + start + " " + bytes.length + " B";
    }
}
