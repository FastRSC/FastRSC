// SPDX-License-Identifier: MIT
package openrsc.botlink;

import java.io.ByteArrayOutputStream;
import java.io.IOException;
import java.io.InputStream;
import java.io.OutputStream;
import java.nio.charset.StandardCharsets;
import java.security.MessageDigest;
import java.util.Base64;
import java.util.Locale;
import java.util.concurrent.atomic.AtomicInteger;

/** A WebSocket server's side of one connection, for tests: the upgrade, client frames in, binary frames out. */
final class WsStreams {

    private WsStreams() {}

    /** Answers the upgrade with the bot subprotocol; the stream of the client's binary payloads after it. */
    static In accept(InputStream in, OutputStream out) throws IOException {
        String key = null;
        String protocols = "";
        ByteArrayOutputStream line = new ByteArrayOutputStream();
        while (true) {
            int b = in.read();
            if (b < 0) {
                throw new IOException("no upgrade");
            }
            if (b != '\n') {
                line.write(b);
                continue;
            }
            String l = line.toString(StandardCharsets.ISO_8859_1).strip();
            line.reset();
            if (l.isEmpty()) {
                break;
            }
            int colon = l.indexOf(':');
            if (colon > 0) {
                String name = l.substring(0, colon).strip().toLowerCase(Locale.ROOT);
                String value = l.substring(colon + 1).strip();
                if (name.equals("sec-websocket-key")) {
                    key = value;
                } else if (name.equals("sec-websocket-protocol")) {
                    protocols = value;
                }
            }
        }
        String accept;
        try {
            accept = Base64.getEncoder()
                    .encodeToString(MessageDigest.getInstance("SHA-1")
                            .digest((key + "258EAFA5-E914-47DA-95CA-C5AB0DC85B11")
                                    .getBytes(StandardCharsets.US_ASCII)));
        } catch (java.security.NoSuchAlgorithmException e) {
            throw new IOException(e);
        }
        String proto =
                protocols.contains(Wire.SUBPROTOCOL) ? "sec-websocket-protocol: " + Wire.SUBPROTOCOL + "\r\n" : "";
        out.write(("HTTP/1.1 101 Switching Protocols\r\n"
                        + "upgrade: websocket\r\n"
                        + "connection: upgrade\r\n"
                        + "sec-websocket-accept: "
                        + accept + "\r\n" + proto + "\r\n")
                .getBytes(StandardCharsets.ISO_8859_1));
        out.flush();
        return new In(in);
    }

    /** What a server does with the client's Close, the frame's payload in hand. */
    interface CloseAnswer {
        void answer(byte[] payload) throws IOException;
    }

    /**
     * The client's binary payloads as a stream, ended by its Close, whose status it keeps; with {@link #holdOpen}, read
     * on past the Close until the client's end of the connection.
     */
    static final class In extends InputStream {
        private final InputStream in;
        private byte[] pending = new byte[0];
        private int at;
        /** The status of the client's first Close: -1 before one, 1005 for one with none. */
        volatile int closeStatus = -1;
        /** When the client's first Close came in, by {@link System#nanoTime}. */
        volatile long closeNanos;

        final AtomicInteger closes = new AtomicInteger();
        volatile boolean holdOpen;
        /** Called with each Close of the client's, before it is counted; null to answer none. */
        volatile CloseAnswer onClose;

        In(InputStream in) {
            this.in = in;
        }

        @Override
        public int read() throws IOException {
            byte[] one = new byte[1];
            return read(one, 0, 1) < 0 ? -1 : one[0] & 0xFF;
        }

        @Override
        public int read(byte[] b, int off, int len) throws IOException {
            while (at >= pending.length) {
                int b0 = in.read();
                if (b0 < 0) {
                    return -1;
                }
                int b1 = in.read();
                long n = b1 & 0x7F;
                if (n == 126) {
                    int hi = in.read();
                    int lo = in.read();
                    n = hi * 256L + lo;
                } else if (n == 127) {
                    n = 0;
                    for (int i = 0; i < 8; i++) {
                        n = n << 8 | in.read();
                    }
                }
                byte[] mask = in.readNBytes(4);
                byte[] p = in.readNBytes((int) n);
                for (int i = 0; i < p.length; i++) {
                    p[i] ^= mask[i & 3];
                }
                int opcode = b0 & 0x0F;
                if (opcode == 8) {
                    if (closes.get() == 0) {
                        closeNanos = System.nanoTime();
                        closeStatus = p.length >= 2 ? ((p[0] & 0xFF) << 8) | (p[1] & 0xFF) : 1005;
                    }
                    CloseAnswer a = onClose;
                    if (a != null) {
                        a.answer(p);
                    }
                    closes.incrementAndGet();
                    if (!holdOpen) {
                        return -1;
                    }
                    continue;
                }
                if (opcode == 2 || opcode == 0) {
                    if (n > Wire.MAX_WS_MESSAGE) {
                        throw new IOException("a client message of " + n + " bytes");
                    }
                    pending = p;
                    at = 0;
                }
            }
            int n = Math.min(len, pending.length - at);
            System.arraycopy(pending, at, b, off, n);
            at += n;
            return n;
        }
    }

    /** One unmasked frame of {@code opcode}, final, as a server sends it. */
    static byte[] frame(int opcode, byte[] payload) {
        ByteArrayOutputStream f = new ByteArrayOutputStream(payload.length + 2);
        f.write(0x80 | opcode);
        f.write(payload.length);
        f.writeBytes(payload);
        return f.toByteArray();
    }

    /** Each write one binary frame. */
    static final class Out extends OutputStream {
        private final OutputStream out;

        Out(OutputStream out) {
            this.out = out;
        }

        @Override
        public void write(int b) throws IOException {
            write(new byte[] {(byte) b}, 0, 1);
        }

        @Override
        public void write(byte[] b, int off, int len) throws IOException {
            ByteArrayOutputStream f = new ByteArrayOutputStream(len + 10);
            f.write(0x82);
            if (len < 126) {
                f.write(len);
            } else if (len < 65536) {
                f.write(126);
                f.write(len >> 8);
                f.write(len);
            } else {
                f.write(127);
                for (int i = 7; i >= 0; i--) {
                    f.write((int) ((long) len >> (i * 8)));
                }
            }
            f.write(b, off, len);
            out.write(f.toByteArray());
        }

        @Override
        public void flush() throws IOException {
            out.flush();
        }
    }
}
