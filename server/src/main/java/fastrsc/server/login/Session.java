package fastrsc.server.login;

import fastrsc.server.model.player.Player;
import fastrsc.server.net.Connection;
import fastrsc.server.net.Frame;
import java.util.ArrayDeque;

/** A connection as its world sees it: admitted or not, its packets waiting for a pass, its player. Game thread. */
public final class Session {

    public final Connection connection;
    boolean admitted;
    /** Admitted while the session-id timer had not run out: when (game ms) it started. */
    long admittedAt = -1;
    /** Nothing has been read yet: upstream's {@code canSendSessionId} (RSCConnectionHandler.java:72). */
    boolean canSendSessionId = true;
    /** A 196 to 204 client asked for the 8-byte session id: upstream's {@code isLongSessionId} (RSCConnectionHandler.java:76-93). */
    boolean longSessionId;
    final ArrayDeque<Frame> waiting = new ArrayDeque<>();
    public Player player;
    public boolean closed;
    /** The packet filter refused the connection at its admission: it reads nothing more. */
    boolean refused;
    /** The session id once drawn ({@code attachment.sessionId}, RSCSessionIdSender.java:28-29); -1 before, which no draw gives. */
    public int sessionId = -1;
    /** The session id drawn at the admission for the connection's timer, the session's once the timer has run. */
    int drawnSessionId = -1;
    /** The login packet the pass handed over, until the login handler takes it. */
    public Frame loginFrame;

    Session(Connection connection) {
        this.connection = connection;
    }

    public int ordinal() {
        return connection.ordinal();
    }
}
