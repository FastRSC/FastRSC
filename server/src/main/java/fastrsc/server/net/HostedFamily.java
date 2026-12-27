package fastrsc.server.net;

/**
 * The hosted family (docs/self-hosted-bots.md §3): a launcher link's channel of OPEN's version {@link #VERSION} carries
 * one hosted seat, its limits the seat's {@code u16 interests}. Its DATA is a stream of messages, each a {@code u32}
 * length counting its type and body, a {@code u8} type and the body, big-endian, as {@link EngineFrames} writes a frame.
 * The world logs its player in with the link's session as the custom client at the world's own limits; its commands go
 * to the packet filter and the packet queue as a client's packets do, and its join costs a bot channel's. The link is
 * not trusted: only a seat's messages are read on it, and any other type is the link's protocol error.
 * A deliberate deviation (design §2, D-hosted-family).
 */
public final class HostedFamily {

    private HostedFamily() {}

    /** OPEN's version of a hosted-family channel, beside the custom family's 10001 to 19999. */
    public static final int VERSION = 20001;

    /**
     * Server to engine, once a tick in the world's batch while the player is in the world or records wait:
     * {@code u32 tick, u8 flags} ({@link EngineFrames#IN_WORLD}, {@link EngineFrames#WALKING}){@code , u16 index, u16 x,
     * u16 y}, then the seat's records ({@link fastrsc.server.protocol.HostedGenerator}) to the message's end.
     */
    public static final int SEAT = 1;
    /**
     * Server to engine: {@code u8 kind, u8 code}, as a TICK's control gives them ({@link EngineFrames#CLOSED} and its
     * code), before the channel's CLOSED.
     */
    public static final int CONTROL = 2;
    /**
     * Server to engine, first on the channel each time its open is answered OK, a login's or a reattach's:
     * {@code u32 idle_ms}, the world's {@code idle_timer}, which an engine waits out after an idle logout as the hosted
     * engine does.
     */
    public static final int RULES = 3;

    /** Engine to server: {@code u8 command} and its fields, as a COMMAND entry's body ({@link EngineFrames#COMMAND}). */
    public static final int COMMAND = 1;
    /** Engine to server: {@code u16 interests}, from the seat's next tick on ({@link EngineFrames#INTEREST}). */
    public static final int INTEREST = 2;

    /** The longest message the engine may send, its type and body: a COMMAND entry's body is u16-sized. */
    public static final int MAX_IN = 1 + 0xFFFF;

    /** What takes the engine's messages, each its type and body, in order. */
    interface Sink {
        void message(int type, byte[] body) throws BotWire.ProtocolException;
    }

    /** The engine's messages as they come in across a channel's DATA frames. */
    static final class Reader {
        private byte[] buf = new byte[64];
        private int len;

        /**
         * {@code b} after what came before, each whole message to {@code out} in order; a length past {@link #MAX_IN},
         * or of no type, is the link's protocol error.
         */
        void feed(byte[] b, Sink out) throws BotWire.ProtocolException {
            if (len + b.length > buf.length) {
                buf = java.util.Arrays.copyOf(buf, Math.max(len + b.length, buf.length * 2));
            }
            System.arraycopy(b, 0, buf, len, b.length);
            len += b.length;
            int at = 0;
            while (len - at >= 4) {
                long n = ((buf[at] & 0xFFL) << 24) | ((buf[at + 1] & 0xFF) << 16) | ((buf[at + 2] & 0xFF) << 8) | (buf[at + 3] & 0xFF);
                if (n < 1 || n > MAX_IN) {
                    throw new BotWire.ProtocolException(BotWire.PROTOCOL_ERROR, "a hosted message of " + n + " bytes");
                }
                if (len - at - 4 < n) {
                    break;
                }
                int type = buf[at + 4] & 0xFF;
                out.message(type, java.util.Arrays.copyOfRange(buf, at + 5, at + 4 + (int) n));
                at += 4 + (int) n;
            }
            System.arraycopy(buf, at, buf, 0, len - at);
            len -= at;
        }

        /** A part message dropped, as a reattach's new stream starts whole. */
        void reset() {
            len = 0;
        }
    }

    /** A SEAT message: its header and {@code records}. */
    static byte[] seat(int tick, int flags, int index, int x, int y, byte[] records, int recordsLength) {
        EngineFrames.Out o = new EngineFrames.Out(16 + recordsLength);
        o.u32(recordsLength + 12L).u8(SEAT).u32(tick & 0xFFFFFFFFL).u8(flags).u16(index).u16(x).u16(y);
        o.bytes(records, 0, recordsLength);
        return o.toByteArray();
    }

    /** A CONTROL message. */
    static byte[] control(int kind, int code) {
        return EngineFrames.frame(CONTROL, new byte[] {(byte) kind, (byte) code});
    }

    /** A RULES message. */
    static byte[] rules(int idleMs) {
        return EngineFrames.frame(RULES, new byte[] {(byte) (idleMs >>> 24), (byte) (idleMs >>> 16), (byte) (idleMs >>> 8), (byte) idleMs});
    }
}
