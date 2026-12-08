// SPDX-License-Identifier: MIT
package openrsc.botlink;

import java.io.ByteArrayOutputStream;
import java.nio.charset.StandardCharsets;

/**
 * The fastrsc bot transport's wire, protocol 2: a preamble, then frames of a varint head, a varint length and that many
 * bytes. An even head is DATA for channel {@code head >> 1}; an odd head a control frame of type {@code head >> 1}.
 */
public final class Wire {

    private Wire() {}

    public static final int PROTOCOL = 2;

    private static final byte[] PREAMBLE = {'F', 'R', 'B', 'T', PROTOCOL};

    /** What a client sends first: {@code F R B T} and the protocol version. */
    public static byte[] preamble() {
        return PREAMBLE.clone();
    }

    /** The WebSocket subprotocol a link asks for: it names the transport, not its protocol, which the preamble does. */
    public static final String SUBPROTOCOL = "fastrsc-bot.1";

    /** The most one frame's payload may hold unless WELCOME says otherwise. */
    public static final int MAX_FRAME = 1 << 20;

    /** HELLO's and WELCOME's capability bit: every server byte after WELCOME is one zstd stream. */
    public static final int ZSTD = 1;

    /** The window a link offers to decode zstd with, as a log: 1 MiB, the most a server compresses with. */
    public static final int ZSTD_WINDOW_LOG = 20;

    /** The most bytes one client WebSocket message may carry: the server's frame limit. */
    public static final int MAX_WS_MESSAGE = 65536;

    /** OPEN's flag, in the optional {@code uv flags} after the limits: reattach only, never a fresh login. */
    public static final int REATTACH_ONLY = 1;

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
    /**
     * The server's answer, at once, to a client BATCH that asks for one (bit 0 of an optional {@code uv flags} after its
     * sequence number), carrying that number: the batch's round trip.
     */
    public static final int ACK = 10;

    /** CLOSED reasons. */
    public static final int CLOSED_BY_SERVER = 0;

    public static final int CLOSED_ANSWER = 1;
    public static final int CLOSED_LINK_RULES = 2;
    public static final int CLOSED_TAKEN_OVER = 3;

    /** ERROR's code for a link whose preamble names a protocol the server does not speak. */
    public static final int ERROR_UNSUPPORTED = 2;

    /** ERROR's code for a malformed frame, DATA on a channel not open, or a second OPEN of an open id. */
    public static final int ERROR_PROTOCOL = 3;

    /** ERROR's code for a link from a remote host whose HELLO offered no zstd. */
    public static final int ERROR_COMPRESSION_REQUIRED = 10;

    /** ERROR's code for a session token unknown, lapsed or revoked, at HELLO or since. */
    public static final int ERROR_SESSION_REJECTED = 11;

    /** A frame builder; not thread-safe. */
    public static final class Out {
        private final ByteArrayOutputStream body = new ByteArrayOutputStream(64);

        public Out uv(long v) {
            writeUv(body, v);
            return this;
        }

        public Out u8(int v) {
            body.write(v);
            return this;
        }

        public Out i64(long v) {
            for (int i = 7; i >= 0; i--) {
                body.write((int) (v >>> (i * 8)));
            }
            return this;
        }

        public Out str(String s) {
            return bytes(s.getBytes(StandardCharsets.UTF_8));
        }

        public Out bytes(byte[] b) {
            writeUv(body, b.length);
            body.write(b, 0, b.length);
            return this;
        }

        /** This body as a control frame of {@code type}. */
        public byte[] control(int type) {
            return frame(type * 2L + 1, body.toByteArray());
        }
    }

    /** A whole frame: head, length, payload. */
    public static byte[] frame(long head, byte[] payload) {
        return frame(head, payload, 0, payload.length);
    }

    public static byte[] frame(long head, byte[] payload, int off, int len) {
        ByteArrayOutputStream f = new ByteArrayOutputStream(len + 10);
        writeUv(f, head);
        writeUv(f, len);
        f.write(payload, off, len);
        return f.toByteArray();
    }

    /** A DATA frame's head for {@code channel}. */
    public static long dataHead(int channel) {
        return (long) channel << 1;
    }

    public static void writeUv(ByteArrayOutputStream out, long v) {
        if (v < 0) {
            throw new IllegalArgumentException("negative varint " + v);
        }
        while ((v & ~0x7FL) != 0) {
            out.write((int) ((v & 0x7F) | 0x80));
            v >>>= 7;
        }
        out.write((int) v);
    }

    /** Reads one frame's fields from a payload, in order; any read past the end throws {@link ProtocolException}. */
    public static final class In {
        private final byte[] b;
        private int at;

        public In(byte[] b) {
            this.b = b;
        }

        public long uv() throws ProtocolException {
            long v = 0;
            for (int shift = 0; shift < 64; shift += 7) {
                int x = u8();
                v |= (long) (x & 0x7F) << shift;
                if ((x & 0x80) == 0) {
                    return v;
                }
            }
            throw new ProtocolException("varint too long");
        }

        public int uvInt() throws ProtocolException {
            long v = uv();
            if (v > Integer.MAX_VALUE) {
                throw new ProtocolException("varint " + v + " out of range");
            }
            return (int) v;
        }

        public int u8() throws ProtocolException {
            if (at >= b.length) {
                throw new ProtocolException("frame ends early");
            }
            return b[at++] & 0xFF;
        }

        public long i64() throws ProtocolException {
            long v = 0;
            for (int i = 0; i < 8; i++) {
                v = v << 8 | u8();
            }
            return v;
        }

        public byte[] bytes() throws ProtocolException {
            int n = uvInt();
            if (n > b.length - at) {
                throw new ProtocolException("field longer than its frame");
            }
            byte[] out = java.util.Arrays.copyOfRange(b, at, at + n);
            at += n;
            return out;
        }

        public String str() throws ProtocolException {
            return new String(bytes(), StandardCharsets.UTF_8);
        }

        /** Bytes of the payload not read yet. */
        public int remaining() {
            return b.length - at;
        }
    }

    /** A malformed frame or field. */
    public static final class ProtocolException extends java.io.IOException {
        public ProtocolException(String message) {
            super(message);
        }
    }

    /**
     * Splits a byte stream into frames as it arrives, in pieces of any size. One per link, used by its reader alone.
     */
    public static final class Reader {

        /** One whole frame. */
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

        private byte[] buf = new byte[8192];
        private int start;
        private int end;
        private final int maxFrame;
        private boolean paused;

        public Reader(int maxFrame) {
            this.maxFrame = maxFrame;
        }

        /** Takes {@code n} bytes and hands every frame they complete to {@code out}. */
        public void feed(byte[] in, int off, int n, FrameSink out) throws java.io.IOException {
            if (end + n > buf.length) {
                int live = end - start;
                byte[] next = live + n > buf.length ? new byte[Math.max(buf.length * 2, live + n)] : buf;
                System.arraycopy(buf, start, next, 0, live);
                buf = next;
                end = live;
                start = 0;
            }
            System.arraycopy(in, off, buf, end, n);
            end += n;
            while (true) {
                int at = start;
                long[] head = readUv(at);
                if (head == null) {
                    return;
                }
                at = (int) head[1];
                long[] length = readUv(at);
                if (length == null) {
                    return;
                }
                at = (int) length[1];
                if (length[0] > maxFrame) {
                    throw new ProtocolException("frame of " + length[0] + " bytes, past " + maxFrame);
                }
                int len = (int) length[0];
                if (end - at < len) {
                    return;
                }
                byte[] payload = java.util.Arrays.copyOfRange(buf, at, at + len);
                start = at + len;
                out.accept(new Frame(head[0], payload));
                if (paused) {
                    return;
                }
            }
        }

        /**
         * Stops the {@link #feed} under way after the frame it is handing out, from inside its sink: the bytes after that
         * frame are not this stream's, and {@link #takeRest} hands them back.
         */
        public void pause() {
            paused = true;
        }

        /** The bytes fed but not yet framed, taken out; feeding goes on from nothing. */
        public byte[] takeRest() {
            byte[] rest = java.util.Arrays.copyOfRange(buf, start, end);
            start = 0;
            end = 0;
            paused = false;
            return rest;
        }

        /** The varint at {@code at} and the index after it; null when it is not all in yet. */
        private long[] readUv(int at) throws ProtocolException {
            long v = 0;
            for (int shift = 0; shift < 64; shift += 7) {
                if (at >= end) {
                    return null;
                }
                int x = buf[at++] & 0xFF;
                v |= (long) (x & 0x7F) << shift;
                if ((x & 0x80) == 0) {
                    return new long[] {v, at};
                }
            }
            throw new ProtocolException("varint too long");
        }
    }

    /** Where a {@link Reader} hands its frames. */
    @FunctionalInterface
    public interface FrameSink {
        void accept(Reader.Frame f) throws java.io.IOException;
    }
}
