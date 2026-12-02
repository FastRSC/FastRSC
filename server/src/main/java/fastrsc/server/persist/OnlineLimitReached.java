package fastrsc.server.persist;

/**
 * A session claim refused because the account's user has as many characters logged in as their online limit, over
 * every world of every realm (docs/2026-11-27-users-and-accounts.md, The online limit). Nothing was claimed.
 */
public final class OnlineLimitReached extends RuntimeException {

    public OnlineLimitReached(String message) {
        super(message, null, false, false);
    }
}
