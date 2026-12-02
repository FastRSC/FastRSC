package fastrsc.tools.authentic;

/**
 * One decoded packet of a replay.
 *
 * @param fromServer in.bin (server to client) or out.bin (client to server)
 * @param frame      rscplus's clock: 50 frames a second, so 20 ms a frame and 32 frames a 640 ms tick.
 *                   A server packet carries the frame of the read that completed it; a client packet
 *                   the frame of its write
 * @param session    0 for the first login of the replay, one more for each reconnect
 * @param opcode     the decoded opcode, or {@link #CONNECT} for a login: the server's is its response
 *                   byte, the client's its login packet with the credentials zeroed by the recorder;
 *                   or {@link #SCRUBBED}
 * @param payload    the payload, its last byte back in place (the frame moves it before the opcode)
 */
public record Packet(boolean fromServer, int frame, int session, int opcode, byte[] payload) {

    public static final int CONNECT = -1;
    /** A client packet whose opcode byte rscplus's recorder zeroed; it spent one ISAAC value. */
    public static final int SCRUBBED = -2;

    public boolean connect() {
        return opcode == CONNECT;
    }

    public boolean scrubbed() {
        return opcode == SCRUBBED;
    }

    public String name() {
        if (connect()) {
            return "CONNECT";
        }
        if (scrubbed()) {
            return "SCRUBBED";
        }
        return fromServer ? Opcodes.server(opcode) : Opcodes.client(opcode);
    }

    public double seconds() {
        return frame / 50.0;
    }

    public Payload read() {
        return new Payload(payload);
    }
}
