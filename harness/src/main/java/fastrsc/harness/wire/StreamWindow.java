package fastrsc.harness.wire;

import java.util.Arrays;

/**
 * The part of a growing byte stream still held: offsets {@code [base, end)}. Bytes before
 * {@link #base()} were let go by {@link #release}; offsets stay those of the whole stream.
 */
public final class StreamWindow {

    private byte[] buf;
    private int size;
    private long base;

    public StreamWindow(int capacity) {
        buf = new byte[Math.max(16, capacity)];
    }

    /** {@code bytes[0, len)} as a whole stream from offset 0. */
    public static StreamWindow of(byte[] bytes, int len) {
        StreamWindow w = new StreamWindow(len);
        w.append(bytes, 0, len);
        return w;
    }

    /** The offset of the first byte still held. */
    public long base() {
        return base;
    }

    /** The offset after the last byte: the stream's length so far. */
    public long end() {
        return base + size;
    }

    public byte at(long offset) {
        return buf[index(offset)];
    }

    private int index(long offset) {
        if (offset < base || offset >= base + size) {
            throw new IndexOutOfBoundsException("offset " + offset + " outside [" + base + ", " + end() + ")");
        }
        return (int) (offset - base);
    }

    /** A copy of {@code [from, to)}, which must lie within the window. */
    public byte[] copy(long from, long to) {
        if (from < base || to > end() || from > to) {
            throw new IndexOutOfBoundsException("[" + from + ", " + to + ") outside [" + base + ", " + end() + ")");
        }
        return Arrays.copyOfRange(buf, (int) (from - base), (int) (to - base));
    }

    /**
     * The first offset in {@code [from, fromEnd)} whose byte differs from the one at the same distance
     * into {@code [to, toEnd)} of {@code other}, as a distance from {@code from}; the shorter length
     * when one range is a prefix of the other; -1 when they are equal.
     */
    public long mismatch(long from, long fromEnd, StreamWindow other, long to, long toEnd) {
        if (from == fromEnd || to == toEnd) {
            return fromEnd - from == toEnd - to ? -1 : Math.min(fromEnd - from, toEnd - to);
        }
        return Arrays.mismatch(buf, index(from), index(fromEnd - 1) + 1, other.buf, other.index(to), other.index(toEnd - 1) + 1);
    }

    public void append(byte[] b) {
        append(b, 0, b.length);
    }

    public void append(byte[] b, int off, int len) {
        if (size + len > buf.length) {
            buf = Arrays.copyOf(buf, Math.max(buf.length * 2, size + len));
        }
        System.arraycopy(b, off, buf, size, len);
        size += len;
    }

    /** Lets go of the bytes before {@code offset}, or of all of them when it lies past the end. */
    public void release(long offset) {
        int n = (int) (Math.min(offset, end()) - base);
        if (n <= 0) {
            return;
        }
        size -= n;
        base += n;
        if (buf.length > 4096 && size < buf.length / 4) {
            buf = Arrays.copyOfRange(buf, n, n + Math.max(size * 2, 4096));
        } else {
            System.arraycopy(buf, n, buf, 0, size);
        }
    }
}
