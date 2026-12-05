package fastrsc.server.login;

/**
 * What the world does with a custom client's frame read before its login ({@code RSCConnectionHandler.read} for a
 * connection marked custom, PreLogin), for a carrier that answers in the world's place: the launcher's port
 * (docs/launcher-tunnel.md §4) and the browser client's link.
 */
public final class CustomPreLogin {

    private CustomPreLogin() {}

    private static final int LOGIN = 0;
    private static final int REGISTER_ACCOUNT = 2;
    private static final int FORGOT_PASSWORD = 4;
    private static final int RECOVERY_ATTEMPT = 8;
    private static final int CONFIGS = 19;

    public enum Answer {
        /** Nothing: the frame is not a request. */
        NONE,
        /** The configs frame, then the close (ActionSender.java:788-789). */
        CONFIGS,
        /** The login ({@link CustomLogin}). */
        LOGIN,
        /** One byte, 0, then the close: a recovery with password recovery off (D-no-recovery). */
        ZERO,
        /** The close, unanswered. */
        CLOSE
    }

    /**
     * The answer to a frame of {@code opcode}, {@code payload} and upstream's {@code Packet.getLength}, {@code length}. A
     * frame of 10 bytes or fewer but FORGOT_PASSWORD is none (PreLogin); RELOGIN returns at once for a custom client, and
     * an opcode ReverseOpcodeLookup does not name is no request at all (LoginPacketHandler.java:79-81, :467-470).
     */
    public static Answer answer(int opcode, byte[] payload, int length) {
        if (opcode == CONFIGS && length < 2) {
            return Answer.CONFIGS;
        }
        if (length <= 10 && opcode != FORGOT_PASSWORD) {
            return Answer.NONE;
        }
        return switch (opcode) {
            case LOGIN -> Answer.LOGIN;
            case FORGOT_PASSWORD -> Answer.ZERO;
            case RECOVERY_ATTEMPT -> recovery(payload);
            case REGISTER_ACCOUNT -> Answer.CLOSE;
            default -> Answer.NONE;
        };
    }

    /**
     * RECOVERY_ATTEMPT with recovery off: the account and both passwords, each a line, then the uid, whose read past the
     * end closes the connection unanswered (LoginPacketHandler.java:953-966, RSCConnectionHandler.java:154-173); else 0
     * and the close (RecoveryAttemptRequest.java:122-131).
     */
    private static Answer recovery(byte[] b) {
        int at = 0;
        for (int i = 0; i < 3; i++) {
            while (at < b.length && b[at++] != 10) {
                // to the line's end
            }
        }
        return b.length - at < 8 ? Answer.CLOSE : Answer.ZERO;
    }
}
