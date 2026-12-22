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
 * @param hosted whether a hosted bot's engine sent it (docs/hosted-engine.md): its opcode is a typed command's kind and its
 *     payload the command's fields, read with the hosted decoder into the record the custom parser makes.
 * @param relabel whether it is a recorded custom client's packet played on a hosted seat (docs/hosted-engine.md §4, the
 *     relabel replay): read with the custom parser when it is handled, made into the command that reads into the same
 *     record, and read again as that command. Only a host with the test capability makes one.
 * A deliberate deviation (design §2, D-hosted-engine).
 */
public record Frame(int opcode, byte[] payload, int wireBytes, boolean joined, int length, FrameReader.Head head, boolean map,
        boolean hosted, boolean relabel) {

    public Frame(int opcode, byte[] payload, int wireBytes, boolean joined, int length, FrameReader.Head head, boolean map,
            boolean hosted) {
        this(opcode, payload, wireBytes, joined, length, head, map, hosted, false);
    }

    public Frame(int opcode, byte[] payload, int wireBytes, boolean joined, int length, FrameReader.Head head, boolean map) {
        this(opcode, payload, wireBytes, joined, length, head, map, false);
    }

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
