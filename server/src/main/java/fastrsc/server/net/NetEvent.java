package fastrsc.server.net;

/** What the network threads tell a world, in the order they saw it. */
public sealed interface NetEvent {

    Connection connection();

    record Accepted(Connection connection) implements NetEvent {}

    record Read(Connection connection, Frame frame) implements NetEvent {}

    /** The read side ended: the peer closed, or the server did and the socket is gone. */
    record Closed(Connection connection) implements NetEvent {}
}
