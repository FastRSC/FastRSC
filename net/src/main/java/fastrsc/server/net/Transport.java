package fastrsc.server.net;

import java.io.IOException;
import java.util.function.Consumer;

/**
 * Accepts client connections and moves their bytes, off the game thread. Every event goes to
 * {@code sink} in the order it happened on its connection; a connection's {@link NetEvent.Accepted}
 * comes before anything else of it.
 */
public interface Transport extends AutoCloseable {

    void start(int port, Consumer<NetEvent> sink) throws IOException;

    int port();

    /** The next accept ordinal, for a connection the world makes of its own (a bot channel, a hosted seat). */
    int takeOrdinal();

    /**
     * The connection from {@code clientPort} to this transport's {@code listenPort}, once accepted and until forgotten;
     * null otherwise. A client port names a connection only together with the port it reached, and only until the host
     * is done with it: the system hands a client port out again once its connection has closed.
     */
    Connection connectionFrom(int listenPort, int clientPort);

    /** Every connection a test host may still ask about, accepted and not forgotten. */
    java.util.Collection<? extends Connection> hostConnections();

    /** Waits until the connection from {@code clientPort} to {@code listenPort} is accepted; null on timeout. */
    Connection awaitAccepted(int listenPort, int clientPort, long timeoutMs) throws InterruptedException;

    /**
     * The host is done with the connection from {@code clientPort} to {@code listenPort}, which has ended: a later one
     * from that port is a new connection, which {@link #awaitAccepted} waits for.
     */
    void forget(int listenPort, int clientPort);

    @Override
    void close();
}
