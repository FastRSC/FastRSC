package fastrsc.tools.authentic;

/**
 * A cursor over a packet payload with protocol-235's field types. Every read throws
 * {@link Overrun} when it runs past the end, so a layout that does not fit a packet is detected.
 */
public final class Payload {

    /** A read past the end of the payload. */
    public static final class Overrun extends RuntimeException {
        Overrun(String what, int at, int length) {
            super(what + " at " + at + " of " + length);
        }
    }

    private final byte[] data;
    private int pos;
    private int bitPos;

    public Payload(byte[] data) {
        this.data = data;
    }

    public int position() {
        return pos;
    }

    public int remaining() {
        return data.length - pos;
    }

    public boolean done() {
        return pos == data.length;
    }

    public int length() {
        return data.length;
    }

    private void need(int n, String what) {
        if (pos + n > data.length) {
            throw new Overrun(what, pos, data.length);
        }
    }

    public int u8() {
        need(1, "byte");
        return data[pos++] & 0xFF;
    }

    public int s8() {
        need(1, "byte");
        return data[pos++];
    }

    public int peek() {
        need(1, "byte");
        return data[pos] & 0xFF;
    }

    public int u16() {
        need(2, "short");
        int v = (data[pos] & 0xFF) << 8 | data[pos + 1] & 0xFF;
        pos += 2;
        return v;
    }

    public int s16() {
        return (short) u16();
    }

    public int s32() {
        need(4, "int");
        int v = (data[pos] & 0xFF) << 24 | (data[pos + 1] & 0xFF) << 16 | (data[pos + 2] & 0xFF) << 8 | data[pos + 3] & 0xFF;
        pos += 4;
        return v;
    }

    public long u64() {
        long hi = s32() & 0xFFFFFFFFL;
        return hi << 32 | s32() & 0xFFFFFFFFL;
    }

    /** {@code writeUnsignedShortInt}: a short when the top bit is clear, else an int less its top bit (PacketBuilder.java:96-102). */
    public int shortInt() {
        need(1, "short-int");
        if ((data[pos] & 0x80) == 0) {
            return u16();
        }
        return s32() & Integer.MAX_VALUE;
    }

    /** {@code writeSmart08_16}: a byte under 128, else a short less 32768. */
    public int smart() {
        need(1, "smart");
        if ((data[pos] & 0x80) == 0) {
            return u8();
        }
        return u16() - 32768;
    }

    /** {@code writeZeroQuotedString}: a zero, the bytes, a zero (PacketBuilder.java:309-313). */
    public String quoted() {
        int z = u8();
        if (z != 0) {
            throw new Overrun("quoted string without its leading zero", pos - 1, data.length);
        }
        return terminated();
    }

    /** Bytes up to a zero, the zero consumed. */
    public String terminated() {
        int start = pos;
        while (true) {
            need(1, "string terminator");
            if (data[pos++] == 0) {
                return ChatText.text(data, start, pos - 1 - start);
            }
        }
    }

    /** {@code writeRSCString}: the smart count of characters, then the enciphered bytes (PacketBuilder.java:301-307). */
    public String rscString() {
        int count = smart();
        ChatText.Deciphered d = ChatText.decipher(data, pos, count);
        if (d == null) {
            throw new Overrun("enciphered string", pos, data.length);
        }
        pos += d.bytes();
        return d.text();
    }

    public byte[] bytes(int n) {
        need(n, "bytes");
        byte[] b = java.util.Arrays.copyOfRange(data, pos, pos + n);
        pos += n;
        return b;
    }

    public void skip(int n) {
        need(n, "bytes");
        pos += n;
    }

    public void startBits() {
        bitPos = pos * 8;
    }

    public int bits(int n) {
        if (bitPos + n > data.length * 8) {
            throw new Overrun(n + " bits", bitPos / 8, data.length);
        }
        int v = 0;
        for (int i = 0; i < n; i++) {
            int b = data[bitPos >> 3] >> (7 - (bitPos & 7)) & 1;
            v = v << 1 | b;
            bitPos++;
        }
        return v;
    }

    public int bitsLeft() {
        return data.length * 8 - bitPos;
    }

    public void endBits() {
        pos = (bitPos + 7) >> 3;
    }
}
