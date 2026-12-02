package fastrsc.server.protocol;

import java.nio.charset.StandardCharsets;
import java.util.Arrays;

/**
 * A custom-client frame being built: a u16 length that counts itself and the opcode (payload + 3,
 * RSCProtocolEncoderMain.java:33-39), the opcode, the payload. Writes follow upstream's
 * {@code PacketBuilder}.
 */
public final class Out {

    private byte[] buf = new byte[64];
    private int len = 3;

    public Out(int opcode) {
        buf[2] = (byte) opcode;
    }

    private void room(int n) {
        if (len + n > buf.length) {
            buf = Arrays.copyOf(buf, Math.max(buf.length * 2, len + n));
        }
    }

    public Out writeByte(int v) {
        room(1);
        buf[len++] = (byte) v;
        return this;
    }

    public Out writeShort(int v) {
        room(2);
        buf[len++] = (byte) (v >> 8);
        buf[len++] = (byte) v;
        return this;
    }

    public Out writeInt(int v) {
        room(4);
        buf[len++] = (byte) (v >> 24);
        buf[len++] = (byte) (v >> 16);
        buf[len++] = (byte) (v >> 8);
        buf[len++] = (byte) v;
        return this;
    }

    public Out writeLong(long v) {
        writeInt((int) (v >> 32));
        return writeInt((int) v);
    }

    public Out write(byte[] b) {
        room(b.length);
        System.arraycopy(b, 0, buf, len, b.length);
        len += b.length;
        return this;
    }

    /** {@code PacketBuilder.writeString}: the bytes, then a newline (PacketBuilder.java:166-170). */
    public Out writeString(String s) {
        write(s.getBytes(StandardCharsets.UTF_8));
        return writeByte(10);
    }

    /**
     * {@code PacketBuilder.writeUnsignedShortInt}: a short when it fits, else an int with the top bit
     * set (PacketBuilder.java:96-103).
     */
    public Out writeUnsignedShortInt(int value) {
        value &= Integer.MAX_VALUE;
        if (value <= Short.MAX_VALUE) {
            return writeShort(value);
        }
        return writeInt(Integer.MIN_VALUE + value);
    }

    public int payloadLength() {
        return len - 3;
    }

    /** The whole frame. The length field is the frame's own size, truncated to 16 bits. */
    public byte[] frame() {
        buf[0] = (byte) (len >> 8);
        buf[1] = (byte) len;
        return Arrays.copyOf(buf, len);
    }
}
