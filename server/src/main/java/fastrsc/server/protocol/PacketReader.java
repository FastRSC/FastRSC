package fastrsc.server.protocol;

import java.util.Arrays;

/** A payload read as upstream's {@code Packet} reads its Netty buffer (net/Packet.java): a read past the end throws. */
public final class PacketReader {

    private final byte[] b;
    private int at;

    public PacketReader(byte[] b) {
        this.b = b;
    }

    /** {@code getReadableBytes}. */
    public int readable() {
        return b.length - at;
    }

    private void need(int n) {
        if (at + n > b.length) {
            throw new MalformedPacket("readerIndex(" + at + ") + length(" + n + ") exceeds writerIndex(" + b.length + ")");
        }
    }

    public int readByte() {
        need(1);
        return b[at++];
    }

    public int readUnsignedByte() {
        return readByte() & 0xFF;
    }

    public int readShort() {
        need(2);
        int v = (short) ((b[at] & 0xFF) << 8 | b[at + 1] & 0xFF);
        at += 2;
        return v;
    }

    public int readUnsignedShort() {
        return readShort() & 0xFFFF;
    }

    public int readInt() {
        need(4);
        int v = (b[at] & 0xFF) << 24 | (b[at + 1] & 0xFF) << 16 | (b[at + 2] & 0xFF) << 8 | b[at + 3] & 0xFF;
        at += 4;
        return v;
    }

    public long readLong() {
        long high = readInt() & 0xFFFFFFFFL;
        return high << 32 | readInt() & 0xFFFFFFFFL;
    }

    public byte[] readBytes(int n) {
        if (n < 0) {
            throw new MalformedPacket("negative length " + n);
        }
        need(n);
        byte[] out = Arrays.copyOfRange(b, at, at + n);
        at += n;
        return out;
    }

    /** {@code readRemainingData}. */
    public byte[] rest() {
        return readBytes(readable());
    }

    /** {@code Packet.readString}: each byte up to a newline, which it takes, or the end, as {@code (char) b} (Packet.java:160-166). */
    public String readString() {
        StringBuilder s = new StringBuilder();
        while (at < b.length) {
            byte c = b[at++];
            if (c == 10) {
                break;
            }
            s.append((char) c);
        }
        return s.toString();
    }

    /** {@code Packet.readString(int)}: as many bytes as {@code length} and the payload hold, as {@code (char) b} (Packet.java:189-195). */
    public String readFixedString(int length) {
        StringBuilder s = new StringBuilder();
        for (int n = length; at < b.length && n-- > 0; ) {
            s.append((char) b[at++]);
        }
        return s.toString();
    }

    /** {@code Packet.readZeroPaddedString}: "" unless it starts with a zero, else up to the next zero or the end (Packet.java:173-182). */
    public String readZeroPaddedString() {
        if (readByte() != 0) {
            return "";
        }
        StringBuilder s = new StringBuilder();
        while (at < b.length) {
            byte c = b[at++];
            if (c == 0) {
                break;
            }
            s.append((char) c);
        }
        return s.toString();
    }

    /** {@code DataConversions.getEncryptedString}: the rest of the payload deciphered (DataConversions.java:350-363). */
    public String readEncryptedString() {
        return ChatCipher.decode(rest());
    }
}
