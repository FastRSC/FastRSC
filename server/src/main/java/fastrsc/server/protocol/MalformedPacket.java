package fastrsc.server.protocol;

/**
 * A packet the parser throws on: a read past its payload, an opcode outside the family's map, an option the parser
 * has no case for. Nothing catches it before {@code guardPlayer} (Player.java:2512, Server.java:673-685), which skips
 * the rest of the player's tick and counts it.
 */
public final class MalformedPacket extends RuntimeException {
    private static final long serialVersionUID = 1L;

    public MalformedPacket(String message) {
        super(message);
    }
}
