package fastrsc.server.net;

import fastrsc.server.protocol.Isaac;
import java.util.function.Consumer;

/**
 * A connection's {@link FrameReader}, its frames handed on as the world's {@link Frame}s, each marked with whether the
 * connection had a player when it was read.
 */
public final class FrameDecoder implements FrameReader.Sink {

    /** {@code ConnectionAttachment.authenticClient}: null, -1, or the joined client's version. */
    public enum Client { UNKNOWN, CUSTOM, AUTHENTIC }

    /** The most bytes any framing's frame takes ({@link FrameReader#MAX_FRAME}). */
    static final int MAX_FRAME = FrameReader.MAX_FRAME;

    private final FrameReader reader = new FrameReader();
    /** The feed under way's: its connection's state and where its frames go. One IO thread feeds a decoder. */
    private boolean joined;
    private Consumer<Frame> out;

    /** Takes {@code n} more bytes and hands every packet they complete to {@code out}. */
    public void feed(byte[] in, int n, boolean joined, Consumer<Frame> out) {
        this.joined = joined;
        this.out = out;
        try {
            reader.feed(in, n, this);
        } finally {
            this.out = null;
        }
    }

    @Override
    public void frame(int opcode, byte[] payload, int length, int wireBytes, FrameReader.Head head) {
        out.accept(new Frame(opcode, payload, wireBytes, joined, length, head));
    }

    /** Whether the stream is stuck for good: past any frame's size, its head a zero length under every framing it may take. */
    public boolean stalled() {
        return reader.stalled();
    }

    /**
     * {@code loadingComplete} for an ISAAC family (LoginPacketHandler.java:209-217, :291-299): the inbound cipher, then
     * the connection's client version, which picks the check. Game thread; the reader takes it up before its next frame.
     */
    public void authentic(Isaac in, FrameReader.OpcodeCheck check) {
        reader.authentic(in, check);
    }

    /**
     * {@code loadingComplete} for a family without ISAAC (LoginPacketHandler.java:377-395, :445-462): the connection's
     * client version, which selects clear opcodes from 93 to 182 or the u16 frames from 14 to 92
     * (RSCProtocolDecoder.java:239-324).
     */
    public void plain(FrameReader.Framing framing) {
        reader.plain(framing);
    }

    /**
     * A bot channel's stream (docs/bot-transport.md §3.4): the custom client's from its first byte, as its login frame is
     * the transport's and never sniffed. Before any byte is fed.
     */
    void markCustom() {
        reader.markCustom();
    }

    /**
     * A bot channel reattached on another link (docs/bot-transport.md §3.10): the bytes of a frame the lost link left
     * part-way are dropped, and the next byte starts a frame; the framing stays.
     */
    void discardPartial() {
        reader.discardPartial();
    }

    /** The connection's {@code authenticClient} as it stands, for the login handler (LoginPacketHandler.java:84-92). */
    public Client client() {
        return Client.values()[reader.client().ordinal()];
    }

    /** Whether the stream broke as upstream's decoder throws on it, which closes the connection. */
    public boolean broken() {
        return reader.broken();
    }
}
