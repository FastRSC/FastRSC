package fastrsc.server.persist;

/**
 * A session claim refused because the login token that opened the login's read was revoked or lapsed before the claim
 * could name it the session's opener (docs/launcher.md §5.3): the session taken is let go, and the login is answered as a
 * wrong password, as a read after the revocation would answer it.
 */
public final class SessionTokenRefused extends RuntimeException {

    public SessionTokenRefused(String message) {
        super(message, null, false, false);
    }
}
