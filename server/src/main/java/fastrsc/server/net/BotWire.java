package fastrsc.server.net;

import java.io.EOFException;
import java.io.IOException;
import java.io.InputStream;
import java.nio.charset.StandardCharsets;
import java.util.Arrays;

/**
 * The bot transport's wire (docs/bot-transport.md §3): a preamble, then frames of a varint head, a varint length and the
 * payload. An even head is DATA for channel {@code head >> 1}, an odd one a control frame of type {@code head >> 1}.
 */
public final class BotWire {

    private BotWire() {}

    /** The preamble's last byte is the protocol; a link naming another is answered {@link #UNSUPPORTED}. */
    public static final byte[] PREAMBLE = {'F', 'R', 'B', 'T', 2};
    public static final int PROTOCOL = 2;
    /** The WebSocket subprotocol ({@link WebSocketWire#BOT_SUBPROTOCOL}). */
    public static final String SUBPROTOCOL = WebSocketWire.BOT_SUBPROTOCOL;
    public static final int MAX_FRAME = 1 << 20;

    /** HELLO's and WELCOME's capability bit: zstd, server to client (§3.3, §7). */
    public static final int ZSTD = 1;
    /** The least window a client may offer, zstd's own least ({@code ZSTD_WINDOWLOG_MIN}). */
    public static final int MIN_WINDOW_LOG = 10;
    /** The most window a link is compressed with, whatever the client offers: 64 KiB (§7.4). */
    public static final int MAX_WINDOW_LOG = 16;

    public static final int HELLO = 0;
    public static final int WELCOME = 1;
    public static final int OPEN = 2;
    public static final int OPENED = 3;
    public static final int CLOSE = 4;
    public static final int CLOSED = 5;
    public static final int BATCH = 6;
    public static final int PING = 7;
    public static final int PONG = 8;
    public static final int ERROR = 9;
    /** The answer, at once, to a client BATCH that asks for one, with its sequence number: its round trip (§3.7). */
    public static final int ACK = 10;
    /** A client BATCH's flags, an optional {@code uv} after its sequence number: answer it with ACK. */
    public static final int ACK_WANTED = 1;
    /**
     * {@code uv channel}: a hosted-family OPEN its full world holds in its queue (docs/self-hosted-bots.md §4.2), its
     * OPENED to come once a slot lets it in; until then it is out of the link's opens in flight (D-hosted-family).
     */
    public static final int HELD = 11;

    /**
     * OPEN's flags, an optional {@code uv} after its limits: a reopen after a lost link, which takes up the account's held
     * player or is refused, never a fresh login.
     */
    public static final int REATTACH_ONLY = 1;

    /** OPENED's statuses. */
    public static final int OK = 0;
    public static final int REFUSED = 1;
    /** The character is not the link's user's, or the link's session no longer opens it: the family's 3. */
    public static final int NOT_YOURS = 2;
    public static final int BOT_LIMIT = 3;
    public static final int THROTTLED = 4;
    /** A version of no family the server serves. */
    public static final int NOT_TAKEN = 5;
    /** A world the link's JVM does not run, or no longer does. */
    public static final int NO_WORLD = 6;

    /** CLOSED's reasons. */
    public static final int BY_SERVER = 0;
    public static final int ANSWER = 1;
    /** Dropped by the link's rules: the channel's queue past 4 MiB (U7), its player held as a lost link's. */
    public static final int LINK_RULES = 2;
    public static final int TAKEN_OVER = 3;

    /** ERROR's codes. */
    public static final int BAD_PREAMBLE = 1;
    public static final int UNSUPPORTED = 2;
    public static final int PROTOCOL_ERROR = 3;
    public static final int TOO_LONG = 4;
    public static final int QUEUE_BOUND = 5;
    public static final int TOO_MANY = 6;
    public static final int STOPPING = 7;
    public static final int BANNED = 8;
    public static final int TLS_REQUIRED = 9;
    /** A HELLO from a remote host that offered no zstd, under {@code bot_transport_compression: required}. */
    public static final int COMPRESSION_REQUIRED = 10;
    /** HELLO's session token unknown, lapsed or revoked, or revoked since. */
    public static final int SESSION_REJECTED = 11;

    /** A malformed frame: the link answers ERROR(3) and closes. */
    public static final class ProtocolException extends IOException {
        public final int code;

        public ProtocolException(int code, String message) {
            super(message);
            this.code = code;
        }
    }

    /** A growable buffer the frames are written into. */
    public static final class Out {
        byte[] buf;
        int size;

        public Out(int capacity) {
            buf = new byte[Math.max(16, capacity)];
        }

        public int size() {
            return size;
        }

        public byte[] array() {
            return buf;
        }

        public void reset() {
            size = 0;
        }

        private void room(int n) {
            if (size + n > buf.length) {
                buf = Arrays.copyOf(buf, Math.max(buf.length * 2, size + n));
            }
        }

        public Out u8(int v) {
            room(1);
            buf[size++] = (byte) v;
            return this;
        }

        public Out uv(long v) {
            room(10);
            while ((v & ~0x7FL) != 0) {
                buf[size++] = (byte) ((v & 0x7F) | 0x80);
                v >>>= 7;
            }
            buf[size++] = (byte) v;
            return this;
        }

        public Out i64(long v) {
            room(8);
            for (int i = 7; i >= 0; i--) {
                buf[size++] = (byte) (v >>> (i * 8));
            }
            return this;
        }

        public Out raw(byte[] b, int off, int len) {
            room(len);
            System.arraycopy(b, off, buf, size, len);
            size += len;
            return this;
        }

        public Out bytes(byte[] b) {
            uv(b.length);
            return raw(b, 0, b.length);
        }

        public Out str(String s) {
            return bytes(s.getBytes(StandardCharsets.UTF_8));
        }

        /** A whole frame: {@code head}, then {@code body}'s bytes as the payload. */
        public Out frame(int head, Out body) {
            uv(head);
            uv(body.size);
            return raw(body.buf, 0, body.size);
        }

        /** Every DATA frame for {@code channel} taken out, the other frames kept in order; the bytes it took out. */
        public int dropData(int channel) {
            long head = (long) channel << 1;
            int from = 0;
            int to = 0;
            while (from < size) {
                int start = from;
                long h = 0;
                for (int shift = 0;; shift += 7) {
                    byte c = buf[from++];
                    h |= (long) (c & 0x7F) << shift;
                    if (c >= 0) {
                        break;
                    }
                }
                long length = 0;
                for (int shift = 0;; shift += 7) {
                    byte c = buf[from++];
                    length |= (long) (c & 0x7F) << shift;
                    if (c >= 0) {
                        break;
                    }
                }
                from += (int) length;
                if (h != head) {
                    System.arraycopy(buf, start, buf, to, from - start);
                    to += from - start;
                }
            }
            int dropped = size - to;
            size = to;
            return dropped;
        }

        /** A DATA frame for {@code channel}. */
        public Out data(int channel, byte[] b, int off, int len) {
            uv((long) channel << 1);
            uv(len);
            return raw(b, off, len);
        }
    }

    public static int control(int type) {
        return type << 1 | 1;
    }

    /** A payload read in order. */
    public static final class In {
        final byte[] b;
        int at;

        public In(byte[] b) {
            this.b = b;
        }

        public boolean more() {
            return at < b.length;
        }

        public int u8() throws ProtocolException {
            if (at >= b.length) {
                throw new ProtocolException(PROTOCOL_ERROR, "a frame ends early");
            }
            return b[at++] & 0xFF;
        }

        public long uv() throws ProtocolException {
            long v = 0;
            for (int shift = 0; shift < 64; shift += 7) {
                int c = u8();
                v |= (long) (c & 0x7F) << shift;
                if ((c & 0x80) == 0) {
                    return v;
                }
            }
            throw new ProtocolException(PROTOCOL_ERROR, "a varint past 64 bits");
        }

        public int uvInt(int max) throws ProtocolException {
            long v = uv();
            if (v < 0 || v > max) {
                throw new ProtocolException(PROTOCOL_ERROR, "a value past " + max + ": " + v);
            }
            return (int) v;
        }

        public long i64() throws ProtocolException {
            long v = 0;
            for (int i = 0; i < 8; i++) {
                v = v << 8 | u8();
            }
            return v;
        }

        public byte[] bytes(int max) throws ProtocolException {
            int n = uvInt(max);
            if (b.length - at < n) {
                throw new ProtocolException(PROTOCOL_ERROR, "a frame ends early");
            }
            byte[] out = Arrays.copyOfRange(b, at, at + n);
            at += n;
            return out;
        }

        public String str(int max) throws ProtocolException {
            return new String(bytes(max), StandardCharsets.UTF_8);
        }

        /** What is left of the payload, taken whole. */
        public byte[] rest() {
            byte[] out = Arrays.copyOfRange(b, at, b.length);
            at = b.length;
            return out;
        }
    }

    /** One frame read off a stream. */
    public record Frame(long head, byte[] payload) {
        public boolean data() {
            return (head & 1) == 0;
        }

        public int channel() {
            return (int) (head >>> 1);
        }

        public int type() {
            return (int) (head >>> 1);
        }
    }

    /** The next frame of {@code in}; null at a clean end of the stream. */
    public static Frame read(InputStream in, int maxFrame) throws IOException {
        int first = in.read();
        if (first < 0) {
            return null;
        }
        long head = varint(in, first);
        long length = varint(in, next(in));
        if (length > maxFrame) {
            throw new ProtocolException(TOO_LONG, "a frame of " + length + " bytes, past " + maxFrame);
        }
        if (head > Integer.MAX_VALUE) {
            throw new ProtocolException(PROTOCOL_ERROR, "a head past any channel: " + head);
        }
        byte[] payload = in.readNBytes((int) length);
        if (payload.length < length) {
            throw new EOFException("the stream ended inside a frame");
        }
        return new Frame(head, payload);
    }

    private static int next(InputStream in) throws IOException {
        int c = in.read();
        if (c < 0) {
            throw new EOFException("the stream ended inside a frame");
        }
        return c;
    }

    private static long varint(InputStream in, int first) throws IOException {
        long v = first & 0x7F;
        int c = first;
        for (int shift = 7; (c & 0x80) != 0; shift += 7) {
            if (shift >= 64) {
                throw new ProtocolException(PROTOCOL_ERROR, "a varint past 64 bits");
            }
            c = next(in);
            v |= (long) (c & 0x7F) << shift;
        }
        return v;
    }
}
