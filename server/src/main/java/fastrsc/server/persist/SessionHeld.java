package fastrsc.server.persist;

/** A stored character's rows were asked to change outside a save while a world holds its session. */
public final class SessionHeld extends RuntimeException {
    public SessionHeld(String message) {
        super(message);
    }
}
