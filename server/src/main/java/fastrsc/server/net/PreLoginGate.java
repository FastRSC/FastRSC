package fastrsc.server.net;

/**
 * Which frames a connection with no player hands the game, as its IO reads them: upstream's channel read sends a short
 * packet with no player nowhere (RSCConnectionHandler.java:94-107), so one that changes nothing in the pre-login read
 * ({@code PreLogin.read}) is dropped here and never queued for the game thread. What every frame read changes, the
 * session id no longer to be sent (RSCConnectionHandler.java:67), the connection's first frame changes; a session request
 * of a 196 to 204 client (RSCConnectionHandler.java:76-93) changes something the first time only. One a connection, used
 * by its IO thread alone.
 */
public final class PreLoginGate {

    private boolean read;
    private boolean sessionRequest;

    /** Whether the game thread is handed {@code f}. */
    public boolean passes(Frame f) {
        if (f.joined()) {
            return true;
        }
        if (!read) {
            read = true;
            sessionRequest = sessionRequest(f);
            return true;
        }
        if (f.opcode() == 19 && f.length() < 2 || f.length() > 10 || f.opcode() == 4) {
            return true;
        }
        if (!sessionRequest && sessionRequest(f)) {
            sessionRequest = true;
            return true;
        }
        return false;
    }

    private static boolean sessionRequest(Frame f) {
        return f.length() == 2 && f.opcode() == 32 && f.payload().length > 0 && f.payload()[0] >= 0 && f.payload()[0] <= 31;
    }
}
