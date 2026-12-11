package fastrsc.server.net;

/**
 * One decoded inbound packet: its opcode, its payload, and the wire bytes it took, framing included.
 *
 * @param joined whether the connection had a player in the world when the packet was read: upstream's
 *     handler and decoder decide a packet's path then (RSCConnectionHandler.java:65-122)
 * @param length upstream's {@code Packet.getLength}, the payload buffer's capacity (Packet.java:63-65): the
 *     payload's length, but for an authentic frame with a one-byte length the opcode's byte too, as the decoder
 *     sizes that buffer before it reads the opcode out of it (RSCProtocolDecoder.java:56-66, :166-172)
 * @param head how it was framed on the wire; null for a frame not read off one
 * @param map whether a map control sent it (docs/2026-11-24-world-map.md §7.8): a custom client's packet whatever the
 *     session's family, read with the custom parser. A deliberate deviation (design §2, D-map-control).
 */
public record Frame(int opcode, byte[] payload, int wireBytes, boolean joined, int length, FrameReader.Head head, boolean map) {

    public Frame(int opcode, byte[] payload, int wireBytes, boolean joined, int length, FrameReader.Head head) {
        this(opcode, payload, wireBytes, joined, length, head, false);
    }

    public Frame(int opcode, byte[] payload, int wireBytes, boolean joined, int length) {
        this(opcode, payload, wireBytes, joined, length, null);
    }

    public Frame(int opcode, byte[] payload, int wireBytes, boolean joined) {
        this(opcode, payload, wireBytes, joined, payload.length);
    }
}
