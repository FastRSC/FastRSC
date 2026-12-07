package fastrsc.server.net;

import fastrsc.server.protocol.Isaac;
import java.io.ByteArrayOutputStream;
import java.math.BigInteger;
import java.nio.charset.StandardCharsets;

/**
 * A client's frames as they cross between its socket and its channel of a bot link after its login, in the launcher
 * (docs/launcher-tunnel.md §4) and in the browser client: each whole, so a link lost mid-frame leaves no part of one on
 * either side, and an ISAAC family's opcodes ciphered toward the client alone, the channel carrying them in the clear.
 */
public final class ChannelFrames {

    private ChannelFrames() {}

    /**
     * A frame the client sent, as the channel carries it: the shape it came in, its opcode as the reader decoded it
     * (RSCProtocolDecoder.java:56-100): a one-byte length, the payload's last byte, the opcode and the rest of the
     * payload; a two-byte one ({@code 160 + length / 256}, the low byte), the opcode, the payload; or a u16 length counting
     * the opcode, the opcode, the payload.
     */
    public static byte[] encode(int opcode, byte[] payload, FrameReader.Head head) {
        int n = payload.length;
        switch (head) {
            case ONE -> {
                byte[] f = new byte[n + 2];
                f[0] = (byte) (n + 1);
                if (n == 0) {
                    f[1] = (byte) opcode;
                    return f;
                }
                f[1] = payload[n - 1];
                f[2] = (byte) opcode;
                System.arraycopy(payload, 0, f, 3, n - 1);
                return f;
            }
            case TWO -> {
                byte[] f = new byte[n + 3];
                f[0] = (byte) ((n + 1) / 256 + 160);
                f[1] = (byte) (n + 1);
                f[2] = (byte) opcode;
                System.arraycopy(payload, 0, f, 3, n);
                return f;
            }
            default -> {
                byte[] f = new byte[n + 3];
                f[0] = (byte) ((n + 1) >> 8);
                f[1] = (byte) (n + 1);
                f[2] = (byte) opcode;
                System.arraycopy(payload, 0, f, 3, n);
                return f;
            }
        }
    }

    /**
     * The world's frames for a client of one family, cut whole from a channel's bytes as they come, each handed on as
     * one array; an ISAAC family's opcodes ciphered as they go, as the world's encoder ciphers them
     * (RSCProtocolEncoderMain.java:37-151): the custom client's u16 length counting itself and the opcode, 38 and 69's
     * counting the opcode, the authentic frames' one- or two-byte length counting the opcode, the payload's last byte
     * before the opcode under 160.
     */
    public static final class Outbound {
        /** The custom family's configs frame's opcode. */
        public static final int CONFIGS = 19;

        private final FrameReader.Framing framing;
        private final Isaac cipher;
        private final BigInteger exponent;
        private final BigInteger modulus;
        private final ByteArrayOutputStream pending = new ByteArrayOutputStream();
        /** Frames {@link #inject}ed while a frame of the world's was part-way in: they follow it. */
        private final java.util.List<byte[]> injected = new java.util.ArrayList<>();

        /** @param cipher an ISAAC family's outbound cipher; null for any other */
        public Outbound(FrameReader.Framing framing, Isaac cipher) {
            this(framing, cipher, null, null);
        }

        /**
         * @param exponent with {@code modulus}, the key a custom client's configs frame is given ({@link #withKey}); null for
         *     none. The world sends its configs at each join (opcode 19, PacketHandler.java:272), and the client logs in
         *     next with the key they carry: the world's own would make its next login one the launcher cannot read.
         */
        public Outbound(FrameReader.Framing framing, Isaac cipher, BigInteger exponent, BigInteger modulus) {
            this.framing = framing;
            this.cipher = cipher;
            this.exponent = exponent;
            this.modulus = modulus;
        }

        public interface Sink {
            void frame(byte[] f);
        }

        /**
         * The world's bytes, each frame they complete handed to {@code out} in order, and after the first any frame
         * {@link #inject}ed while one was part-way in.
         */
        public synchronized void feed(byte[] b, int off, int n, Sink out) {
            pending.write(b, off, n);
            byte[] all = pending.toByteArray();
            int at = 0;
            while (true) {
                int size = size(all, at);
                if (size < 0 || all.length - at < size) {
                    break;
                }
                byte[] f = java.util.Arrays.copyOfRange(all, at, at + size);
                if (exponent != null && framing == FrameReader.Framing.CUSTOM && size > 2 && f[2] == CONFIGS) {
                    f = withKey(f, exponent, modulus);
                }
                out.frame(cipher(f));
                at += size;
                for (byte[] i : injected) {
                    out.frame(cipher(i));
                }
                injected.clear();
            }
            pending.reset();
            pending.write(all, at, all.length - at);
        }

        /**
         * A frame of the launcher's own, whole and in the clear as the world would send it, handed to {@code out} between
         * the world's frames: at once when none is part-way in, else right after that one, so no frame is split and an
         * ISAAC family's cipher stays in step.
         */
        public synchronized void inject(byte[] frame, Sink out) {
            if (pending.size() == 0) {
                out.frame(cipher(frame.clone()));
            } else {
                injected.add(frame.clone());
            }
        }

        /**
         * {@code f} with an ISAAC family's opcode ciphered, the cipher's next value spent. A frame of no opcode, a length
         * of 0, goes as it came and spends none: the world's lengths count the opcode (RSCProtocolEncoderMain.java:50),
         * so only bytes not from a world make one.
         */
        private byte[] cipher(byte[] f) {
            if (cipher != null && f.length > 1) {
                int op = f[0] == 1 ? 1 : 2;
                if (op < f.length) {
                    f[op] = (byte) cipher.encode(f[op] & 0xFF);
                }
            }
            return f;
        }

        /** A frame cut part-way by a lost link: dropped, as the next starts a frame. */
        public synchronized void discardPartial() {
            pending.reset();
        }

        /** The bytes of the frame at {@code at}, its head included; -1 while its head is not all in. */
        private int size(byte[] b, int at) {
            int left = b.length - at;
            switch (framing) {
                case CUSTOM, U16 -> {
                    if (left < 2) {
                        return -1;
                    }
                    int length = (b[at] & 0xFF) << 8 | b[at + 1] & 0xFF;
                    return framing == FrameReader.Framing.CUSTOM ? Math.max(length, 2) : length + 2;
                }
                default -> {
                    if (left < 1) {
                        return -1;
                    }
                    int first = b[at] & 0xFF;
                    if (first < 160) {
                        return first + 1;
                    }
                    if (left < 2) {
                        return -1;
                    }
                    return (first - 160) * 256 + (b[at + 1] & 0xFF) + 2;
                }
            }
        }
    }

    /**
     * The custom configs frame (a u16 length counting itself, opcode 19, the body; ServerConfigs) with the RSA key it
     * ends with, the exponent and the modulus as decimal lines before the last two settings, made {@code e} and
     * {@code n}.
     */
    public static byte[] withKey(byte[] frame, BigInteger e, BigInteger n) {
        int end = frame.length - 2;
        if (end < 4 || frame[end - 1] != '\n') {
            throw new IllegalArgumentException("not a configs frame");
        }
        int modulusStart = digitsBack(frame, end - 1);
        if (modulusStart < 1 || frame[modulusStart - 1] != '\n') {
            throw new IllegalArgumentException("a configs frame with no modulus");
        }
        int exponentStart = digitsBack(frame, modulusStart - 1);
        ByteArrayOutputStream b = new ByteArrayOutputStream(frame.length + 64);
        b.write(frame, 0, exponentStart);
        byte[] key = (e + "\n" + n + "\n").getBytes(StandardCharsets.US_ASCII);
        b.write(key, 0, key.length);
        b.write(frame, end, 2);
        byte[] out = b.toByteArray();
        out[0] = (byte) (out.length >> 8);
        out[1] = (byte) out.length;
        return out;
    }

    /** Where the decimal digits ending just before {@code end} start. */
    private static int digitsBack(byte[] b, int end) {
        int i = end;
        while (i > 3 && b[i - 1] >= '0' && b[i - 1] <= '9') {
            i--;
        }
        if (i == end) {
            throw new IllegalArgumentException("a configs frame with no key");
        }
        return i;
    }
}
