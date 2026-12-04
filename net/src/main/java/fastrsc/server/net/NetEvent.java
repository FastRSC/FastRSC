package fastrsc.server.net;

/** What the network threads tell a world, in the order they saw it. */
public sealed interface NetEvent {

    Connection connection();

    record Accepted(Connection connection) implements NetEvent {}

    record Read(Connection connection, Frame frame) implements NetEvent {}

    /**
     * The connection's session id timer ran ({@link PreLoginGate}): the id the world gave it is the connection's from
     * here, after every read before it (RSCSessionIdSender.java:29).
     */
    record SessionIdDecided(Connection connection) implements NetEvent {}

    /** The read side ended: the peer closed, or the server did and the socket is gone. */
    record Closed(Connection connection) implements NetEvent {}
}
