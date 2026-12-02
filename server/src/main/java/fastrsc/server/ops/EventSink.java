package fastrsc.server.ops;

/**
 * Where a world's {@link OpsEvent}s go. A world has one, {@link #NONE} unless its conf wants Discord's webhooks
 * ({@link DiscordWebhooks}). {@link #accept} is called on the game thread and the live tick driver's, so it hands the
 * event on and returns: what it posts or writes, it does on a thread of its own.
 */
public interface EventSink {

    /** Nothing goes anywhere. */
    EventSink NONE = event -> {};

    void accept(OpsEvent event);

    /** What is still waiting sent, as the world stops. */
    default void close() {}
}
