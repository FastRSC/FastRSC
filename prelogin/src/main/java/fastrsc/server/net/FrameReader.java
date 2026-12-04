package fastrsc.server.net;

import fastrsc.server.protocol.Isaac;
import java.util.Arrays;

/**
 * Upstream's {@code RSCProtocolDecoder} (RSCProtocolDecoder.java) over the bytes of one connection as they
 * arrive, the server's and the launcher's alike, for a connection not known yet, a custom client's, an ISAAC family's (196 to 203, 235), and the families
 * without ISAAC (38 and 69, 115 to 177).
 *
 * <ul>
 *   <li><b>Not known</b> ({@code authenticClient} null, :35-146): a frame starting with a one- or two-byte
 *       length the authentic way is read whole once it is in, the payload's last byte travelling before the
 *       opcode below 160. A custom client's first byte is the high byte of its u16 length, 0, which reads as a
 *       length of 0 and falls through to the custom sniff: a config request ({@code 00 01 13}) and a custom
 *       login mark the connection custom. An authentic client stays not known until its player joins.
 *   <li><b>Custom</b> (-1, :325-340): a u16 length counting the opcode, the opcode, the payload.
 *   <li><b>ISAAC</b> (:147-238), from the join on: the authentic framing with each opcode ISAAC-decoded; a frame
 *       with a one-byte length whose decoded opcode fails the family's check ({@link OpcodeCheck}) is decoded
 *       again with the next value, up to 256 times, and dropped after that, its bytes spent.
 *   <li><b>Clear</b> (:239-306), 115 to 177 from the join on: the authentic framing, the opcode as sent.
 *   <li><b>U16</b> (:307-324), 38 and 69 from the join on: as the custom client's, the length counting the opcode.
 * </ul>
 *
 * <p>Bytes consumed without producing a packet count towards the next packet's wire bytes, as the reference
 * attributes them (reference RSCProtocolDecoder.java:22-37).
 */
public final class FrameReader {

    /** {@code ReverseOpcodeLookup}: LOGIN, REGISTER_ACCOUNT and RELOGIN (ReverseOpcodeLookup.java:13-19). */
    private static final int LOGIN = 0;
    private static final int REGISTER_ACCOUNT = 2;
    private static final int RELOGIN = 19;

    /** {@code ConnectionAttachment.authenticClient}: null, -1, or the joined client's version. */
    public enum Client { UNKNOWN, CUSTOM, AUTHENTIC }

    /**
     * A family's framing once its player joins, as {@code authenticClient} selects it (RSCProtocolDecoder.java:147-340,
     * RSCProtocolEncoderMain.java:37-151): the custom client's u16 frames; from 183 the authentic frames with ISAAC
     * opcodes; from 93 to 182 the same frames with clear opcodes; from 14 to 92 a u16 length that counts the opcode and
     * the payload both ways.
     */
    public enum Framing { CUSTOM, ISAAC, CLEAR, U16 }

    /**
     * {@code isPossiblyValid}, which the decoder asks of an ISAAC family's frame with a one-byte length and decodes it
     * again on false (RSCProtocolDecoder.java:180-214). {@code length} counts the opcode.
     */
    public interface OpcodeCheck {
        boolean possiblyValid(int opcode, int length);
    }

    /** How a frame was framed on the wire: an authentic one- or two-byte length, or a u16 one. */
    public enum Head { ONE, TWO, U16 }

    /** Where the frames go. */
    public interface Sink {
        /**
         * @param length upstream's {@code Packet.getLength}: the payload's length, but for an authentic frame with a
         *     one-byte length, and any of 93 to 182's, the opcode's byte too
         * @param wireBytes the bytes it took, framing included, and those of what was dropped before it
         */
        void frame(int opcode, byte[] payload, int length, int wireBytes, Head head);
    }

    private record Read(int opcode, byte[] payload, int length, Head head) {}

    private byte[] buf = new byte[4096];
    private int start;
    private int end;
    private int unattributed;
    private volatile Client client = Client.UNKNOWN;
    /**
     * The family's framing, with an ISAAC family's inbound cipher and check, installed by the game thread at the join;
     * taken up before the next frame.
     */
    private volatile Installed installed;
    private Isaac isaac;
    private OpcodeCheck check;
    private Framing framing;

    private record Installed(Framing framing, Isaac in, OpcodeCheck check) {}
    /** The stream broke as upstream's decoder throws on it: nothing more is read, and the connection closes. */
    private boolean broken;

    /**
     * The most bytes any framing's frame takes: a u16 length and up to 65535 after it (RSCProtocolDecoder.java:313-314,
     * :329-330). An authentic length is at most 24575 (:42-43).
     */
    public static final int MAX_FRAME = 2 + 0xFFFF;
    /**
     * The stream's head reads as a length of zero, so no frame ever comes again: every framing waits for a length above
     * zero (RSCProtocolDecoder.java:50, :120, :160, :252, :286, :314, :330) and leaves its reader index where it was.
     */
    private boolean stalled;

    /** Takes {@code n} more bytes and hands every packet they complete to {@code out}. */
    public void feed(byte[] in, int n, Sink out) {
        if (stalled) {
            // Upstream's cumulation keeps these bytes and never reads them (ByteToMessageDecoder grows without a bound);
            // dropped here, which nothing can see.
            return;
        }
        if (end + n > buf.length) {
            int live = end - start;
            if (live + n > buf.length) {
                byte[] grown = new byte[Math.max(buf.length * 2, live + n)];
                System.arraycopy(buf, start, grown, 0, live);
                buf = grown;
            } else {
                System.arraycopy(buf, start, buf, 0, live);
            }
            end = live;
            start = 0;
        }
        System.arraycopy(in, 0, buf, end, n);
        end += n;
        while (!broken) {
            int before = start;
            Read f = decodeOne();
            unattributed += start - before;
            if (f != null) {
                int wire = unattributed;
                unattributed = 0;
                out.frame(f.opcode(), f.payload(), f.length(), wire, f.head());
            } else if (start == before) {
                // A deliberate deviation (design §2, U5): upstream's decoders wait for a length above zero and keep every
                // byte after it (RSCProtocolDecoder.java:50).
                if (readable() > MAX_FRAME && zeroLengthHead()) {
                    stalled = true;
                    buf = new byte[0];
                    start = 0;
                    end = 0;
                }
                return;
            }
        }
    }

    /** Whether the stream is stuck for good: past any frame's size, its head a zero length under every framing it may take. */
    public boolean stalled() {
        return stalled;
    }

    /**
     * The head as a zero length: {@code 00 00} reads as zero in every framing, so it stays stuck whatever framing the join
     * installs; an authentic framing, the last one a connection takes, also reads zero from {@code 00} or {@code A0 00}.
     */
    private boolean zeroLengthHead() {
        int b0 = u8(start);
        int b1 = u8(start + 1);
        if (b0 == 0 && b1 == 0) {
            return true;
        }
        boolean authentic = framing == Framing.ISAAC || framing == Framing.CLEAR;
        return authentic && (b0 == 0 || b0 == 160 && b1 == 0);
    }

    /**
     * {@code loadingComplete} for an ISAAC family (LoginPacketHandler.java:209-217, :291-299): the inbound cipher, then
     * the connection's client version, which picks the check. Game thread; the reader takes it up before its next frame.
     */
    public void authentic(Isaac in, OpcodeCheck check) {
        installed = new Installed(Framing.ISAAC, in, check);
    }

    /**
     * {@code loadingComplete} for a family without ISAAC (LoginPacketHandler.java:377-395, :445-462): the connection's
     * client version, which selects clear opcodes from 93 to 182 or the u16 frames from 14 to 92
     * (RSCProtocolDecoder.java:239-324).
     */
    public void plain(Framing framing) {
        installed = new Installed(framing, null, null);
    }

    /**
     * A bot channel's stream (docs/bot-transport.md §3.4): the custom client's from its first byte, as its login frame is
     * the transport's and never sniffed. Before any byte is fed.
     */
    public void markCustom() {
        client = Client.CUSTOM;
    }

    /**
     * A bot channel reattached on another link (docs/bot-transport.md §3.10): the bytes of a frame the lost link left
     * part-way are dropped, and the next byte starts a frame; the framing stays.
     */
    public void discardPartial() {
        start = 0;
        end = 0;
        unattributed = 0;
    }

    /** The connection's {@code authenticClient} as it stands, for the login handler (LoginPacketHandler.java:84-92). */
    public Client client() {
        Installed i = installed;
        return i != null ? Client.AUTHENTIC : client;
    }

    /** Whether the stream broke as upstream's decoder throws on it, which closes the connection. */
    public boolean broken() {
        return broken;
    }

    private int readable() {
        return end - start;
    }

    private int u8(int at) {
        return buf[at] & 0xFF;
    }

    private Read decodeOne() {
        if (framing == null && installed != null) {
            framing = installed.framing();
            isaac = installed.in();
            check = installed.check();
            client = Client.AUTHENTIC;
        }
        return switch (client) {
            case UNKNOWN -> unknown();
            case CUSTOM -> custom();
            case AUTHENTIC -> switch (framing) {
                case CLEAR -> clear();
                case U16 -> u16();
                default -> authentic();
            };
        };
    }

    /** RSCProtocolDecoder.java:38-146: no cipher yet, so opcodes are as sent. */
    private Read unknown() {
        if (readable() <= 2) {
            return null;
        }
        int at = start;
        int length = u8(at++);
        int lengthLength = 1;
        if (length >= 160) {
            length = 256 * length - (40960 - u8(at++));
            lengthLength = 2;
        }
        int after = end - at;
        if (after >= length && length > 0) {
            return authenticFrame(at, length, lengthLength, false);
        }
        if (after <= 0) {
            return null;
        }
        int bLength = buf[at++];
        if (bLength == 1) {
            client = Client.CUSTOM;
            if (at >= end) {
                // readByte past the buffer's end throws, and the connection's exception handler closes it.
                broken = true;
                return null;
            }
            if (buf[at++] == 19) {
                start = at;
                return new Read(19, new byte[0], 1, Head.U16);
            }
            // The reader index is reset: these bytes wait, now read as custom frames.
            return null;
        }
        // RSCProtocolDecoder.java:115-140: likely a custom login.
        int loginLength = u8(start) << 8 | u8(start + 1);
        if (readable() - 2 < loginLength || loginLength == 0) {
            return null;
        }
        int opcode = u8(start + 2);
        int afterOpcode = readable() - 3;
        if (afterOpcode >= 38 && opcode == LOGIN) {
            client = Client.CUSTOM;
        } else if (afterOpcode < 80 && opcode == REGISTER_ACCOUNT) {
            client = Client.CUSTOM;
        } else if (opcode > 2 && opcode != RELOGIN) {
            client = Client.CUSTOM;
        }
        byte[] payload = Arrays.copyOfRange(buf, start + 3, start + 2 + loginLength);
        start += 2 + loginLength;
        return new Read(opcode, payload, payload.length, Head.U16);
    }

    /** RSCProtocolDecoder.java:147-238: an ISAAC family's frame, at least two bytes readable. */
    private Read authentic() {
        if (readable() < 2) {
            return null;
        }
        int at = start;
        int length = u8(at++);
        int lengthLength = 1;
        if (length >= 160) {
            length = 256 * length - (40960 - u8(at++));
            lengthLength = 2;
        }
        if (end - at >= length && length > 0) {
            return authenticFrame(at, length, lengthLength, true);
        }
        return null;
    }

    /**
     * RSCProtocolDecoder.java:239-306, 93 to 182: the authentic frame with its opcode in the clear. Either length's buffer
     * holds the opcode, so {@code Packet.getLength} counts it for both (:254-263, :287-297).
     */
    private Read clear() {
        if (readable() < 2) {
            return null;
        }
        int at = start;
        int length = u8(at++);
        int lengthLength = 1;
        if (length >= 160) {
            length = 256 * length - (40960 - u8(at++));
            lengthLength = 2;
        }
        if (end - at < length || length <= 0) {
            return null;
        }
        Read f = authenticFrame(at, length, lengthLength, false);
        return new Read(f.opcode(), f.payload(), length, f.head());
    }

    /** RSCProtocolDecoder.java:307-324, 14 to 92: a u16 length counting the opcode, the opcode, the payload. */
    private Read u16() {
        if (readable() < 2) {
            return null;
        }
        int length = u8(start) << 8 | u8(start + 1);
        if (readable() - 2 < length || length == 0) {
            return null;
        }
        int opcode = u8(start + 2);
        byte[] payload = Arrays.copyOfRange(buf, start + 3, start + 2 + length);
        start += 2 + length;
        return new Read(opcode, payload, payload.length, Head.U16);
    }

    /**
     * One authentic frame of {@code length} bytes (the opcode's included) from {@code at}. With a one-byte length
     * the payload's last byte comes first and the buffer holds the opcode too, so {@code Packet.getLength} counts it
     * (RSCProtocolDecoder.java:56-68, :166-214); with two, the opcode is read off the stream and the buffer holds the
     * payload alone (:71-73, :93-100, :217-231).
     */
    private Read authenticFrame(int at, int length, int lengthLength, boolean ciphered) {
        if (lengthLength == 1) {
            byte[] ordered = new byte[length];
            System.arraycopy(buf, at + 1, ordered, 0, length - 1);
            ordered[length - 1] = buf[at];
            start = at + length;
            int sent = ordered[0] & 0xFF;
            byte[] payload = Arrays.copyOfRange(ordered, 1, length);
            if (!ciphered) {
                return new Read(sent, payload, length, Head.ONE);
            }
            for (int tries = 0; tries < 256; tries++) {
                int opcode = isaac.decode(sent);
                if (check.possiblyValid(opcode, length)) {
                    return new Read(opcode, payload, length, Head.ONE);
                }
            }
            return null;
        }
        int sent = u8(at);
        int opcode = ciphered ? isaac.decode(sent) : sent;
        byte[] payload = Arrays.copyOfRange(buf, at + 1, at + length);
        start = at + length;
        return new Read(opcode, payload, payload.length, Head.TWO);
    }

    /** RSCProtocolDecoder.java:325-340. */
    private Read custom() {
        if (readable() <= 2) {
            return null;
        }
        int length = u8(start) << 8 | u8(start + 1);
        if (readable() - 2 < length || length == 0) {
            return null;
        }
        int opcode = u8(start + 2);
        byte[] payload = Arrays.copyOfRange(buf, start + 3, start + 2 + length);
        start += 2 + length;
        return new Read(opcode, payload, payload.length, Head.U16);
    }
}
