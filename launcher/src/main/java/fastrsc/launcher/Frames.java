package fastrsc.launcher;

import fastrsc.server.login.RsaKeys;
import fastrsc.server.net.FrameReader;
import fastrsc.server.protocol.Isaac;
import java.io.ByteArrayOutputStream;

/**
 * A client's frames as they cross the launcher after its login: each whole, so a link lost mid-frame leaves no part of
 * one on either side, and an ISAAC family's opcodes ciphered toward the client alone, the channel carrying them in the
 * clear (docs/launcher-tunnel.md §4).
 */
final class Frames {

    private Frames() {}

    /**
     * A frame the client sent, as the channel carries it: the shape it came in, its opcode as the reader decoded it
     * (RSCProtocolDecoder.java:56-100): a one-byte length, the payload's last byte, the opcode and the rest of the
     * payload; a two-byte one ({@code 160 + length / 256}, the low byte), the opcode, the payload; or a u16 length counting
     * the opcode, the opcode, the payload.
     */
    static byte[] encode(int opcode, byte[] payload, FrameReader.Head head) {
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
    static final class Outbound {
        /** The custom family's configs frame's opcode. */
        static final int CONFIGS = 19;

        private final FrameReader.Framing framing;
        private final Isaac cipher;
        private final RsaKeys key;
        private final ByteArrayOutputStream pending = new ByteArrayOutputStream();

        /** @param cipher an ISAAC family's outbound cipher; null for any other */
        Outbound(FrameReader.Framing framing, Isaac cipher) {
            this(framing, cipher, null);
        }

        /**
         * @param key the key a custom client's configs frame is given ({@link Tunnel#withKey}); null for none. The world
         *     sends its configs at each join (opcode 19, PacketHandler.java:272), and the client logs in next with the key
         *     they carry: the world's own would make its next login one the launcher cannot read.
         */
        Outbound(FrameReader.Framing framing, Isaac cipher, RsaKeys key) {
            this.framing = framing;
            this.cipher = cipher;
            this.key = key;
        }

        interface Sink {
            void frame(byte[] f);
        }

        void feed(byte[] b, int off, int n, Sink out) {
            pending.write(b, off, n);
            byte[] all = pending.toByteArray();
            int at = 0;
            while (true) {
                int size = size(all, at);
                if (size < 0 || all.length - at < size) {
                    break;
                }
                byte[] f = java.util.Arrays.copyOfRange(all, at, at + size);
                if (key != null && framing == FrameReader.Framing.CUSTOM && size > 2 && f[2] == CONFIGS) {
                    f = Tunnel.withKey(f, key.exponent(), key.modulus());
                }
                if (cipher != null && size > 1) {
                    int op = f[0] == 1 ? 1 : 2;
                    f[op] = (byte) cipher.encode(f[op] & 0xFF);
                }
                out.frame(f);
                at += size;
            }
            pending.reset();
            pending.write(all, at, all.length - at);
        }

        /** A frame cut part-way by a lost link: dropped, as the next starts a frame. */
        void discardPartial() {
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
}
