package fastrsc.backbone.bus;

import fastrsc.server.CheckResult;
import java.sql.Connection;
import java.sql.SQLException;
import java.util.List;
import java.util.concurrent.CompletableFuture;

/**
 * One world's place on the bus. Posts keep their order; deliveries come in the bus's order, which every world sees the
 * same. The game thread posts and takes what has arrived at its tick boundary; nothing here blocks it, except a post
 * while the bus is a bounded backlog behind it ({@code PgBus}), which waits for room.
 *
 * <p>Live, writes and reads run in the background, a reader woken by a doorbell or a poll. Stepped (lockstep tests),
 * nothing moves until the host calls {@link #flush} and {@link #catchUp}, so every world sees the same messages at the
 * same boundary on every run.
 */
public interface Endpoint extends AutoCloseable {

    int world();

    long instance();

    /** Whether writes and reads run in the background, or only when the host steps them. */
    Mode mode();

    /** What the bus kept when this endpoint joined, and the id it follows from. */
    Snapshot joined();

    /** Queues {@code m} to be written after everything posted before it, and after what is held. Any thread. */
    void post(Message m);

    /**
     * Queues {@code m}, a keyed message that replaces what the bus keeps under its key at the epoch of the one before it
     * (a presence sent again within its session), to be written after everything posted before it. Live, it is held until
     * the next post or {@link #release}, and a later hold under the same key and epoch takes its place, keeping its turn:
     * a world applying the two with nothing between them is left with the later alone. Stepped, it is posted as it is.
     */
    default void hold(Message m) {
        post(m);
    }

    /**
     * Queues {@code m} after everything posted before it but ahead of what is held: for a message whose receivers read
     * nothing what is held changes.
     */
    default void postAheadOfHeld(Message m) {
        post(m);
    }

    /** What is held, queued in the order it was held. The game thread, at the end of its tick. */
    default void release() {}

    /** The bytes posted and held that the bus has yet to write; 0 on a bus that writes at once. */
    default long backlog() {
        return 0;
    }

    /**
     * Writes {@code m} as part of the open transaction on {@code c}, when the bus lives in that database, so it is on the
     * bus exactly when the transaction commits. False when it does not: the caller posts it after the commit.
     */
    @CheckResult
    boolean postWithin(Connection c, Message m) throws SQLException;

    /** What has arrived since the last call, in the bus's order. Game thread, at a tick boundary. */
    List<Delivery> arrived();

    /** Done once everything posted before the call is on the bus. Stepped: the write happens now. */
    CompletableFuture<Void> flush();

    /** Done once everything on the bus for this world when called has arrived. Stepped: the read happens now. */
    CompletableFuture<Void> catchUp();

    /** Whether the bus refused this endpoint's writes because its world instance is no longer up. */
    boolean fenced();

    /** Where the background writer and reader log their failures; a bus with neither logs nothing. */
    default void log(java.util.function.Consumer<String> log) {}

    /** The id of the last message this endpoint has read off a bus in the database; -1 on a bus with none. */
    default long readThrough() {
        return -1;
    }

    @Override
    void close();

    /** What the bus kept at a moment, and the last id written by then. */
    record Snapshot(long head, List<Message> state) {}

    /** One thing that arrived. */
    sealed interface Delivery {
        record Received(Message message) implements Delivery {}

        /** A world instance declared down: what it kept is gone from the bus, and its world's players are offline. */
        record WorldDown(int world, long instance) implements Delivery {}

        /** Messages were lost to pruning while this endpoint was away: start over from this snapshot. */
        record Resync(Snapshot snapshot) implements Delivery {}
    }

    /** A bus's transport, for every world it serves. */
    interface Bus extends AutoCloseable {
        /** The endpoint for {@code world}'s instance {@code instance}, following from the bus's head now. */
        Endpoint join(int world, long instance);

        /**
         * Writes {@code m} as no world's (world 0, which no world is: an import), as part of the open transaction on
         * {@code c} when the bus lives in that database, so it is on the bus exactly when the transaction commits. False
         * when it does not: the caller hands it to {@link #announce} after the commit.
         */
        @CheckResult
        boolean announceWithin(Connection c, Message m) throws SQLException;

        /** {@code m} as no world's, after everything on the bus now. */
        void announce(Message m);

        @Override
        void close();
    }

    /** How a bus moves messages. */
    enum Mode {
        /** In the background, as soon as it can. */
        LIVE,
        /** Only when the host calls flush and catch-up. */
        STEPPED
    }
}
