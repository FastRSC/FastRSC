package fastrsc.server.persist;

/**
 * A write refused because this world no longer holds the character's session (design §8): another world claimed it
 * after this one's heartbeat went stale, or this world was declared down. Nothing was written. The world must let the
 * player go without saving; the character stays as the session's holder last saved it.
 */
public final class SessionLost extends RuntimeException {

    public SessionLost(String message) {
        super(message);
    }
}
