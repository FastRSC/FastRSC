package fastrsc.server.login;

import java.nio.charset.StandardCharsets;
import java.security.MessageDigest;
import java.security.NoSuchAlgorithmException;
import java.security.SecureRandom;

/**
 * Session tokens (docs/bot-transport.md §4, docs/2026-11-27-users-and-accounts.md, Login tokens; docs/launcher.md §4):
 * a random secret that opens game sessions in place of the game password, stored as its SHA-256 alone, in {@code
 * session_tokens}. The browser kind, which the website mints for its signed-in user's browser client, travels in the
 * login's password field, so its text is what that field carries: {@link #LENGTH} characters of {@code [A-Za-z0-9]},
 * the 20-character block the clients send (the custom client's {@code DataOperations.addCharacters(password, 20)},
 * LoginPacketHandler.java:486-494), every other character sent as {@code _}. 20 base-62 characters are 119 bits.
 */
public final class SessionTokens {

    /** A browser token's length: the whole password block. */
    public static final int LENGTH = 20;

    /**
     * What a token opens now, as a bot link's HELLO is told (docs/bot-transport.md §12.2): nothing; a sign-in's, every
     * account of its user (a launcher's or a runner's session, or a token the operator minted); or the website's browser
     * client's, one account in one realm, minted for a website session.
     */
    public enum Kind {
        NONE,
        SESSION,
        BROWSER
    }

    /**
     * What a token opens, and whose it is: its user's number, 0 where none is kept. A hosted-family channel's held OPEN
     * waits as its user's (D-hosted-family).
     */
    public record Opens(Kind kind, long user) {

        public static Opens of(Kind kind) {
            return new Opens(kind, 0);
        }
    }

    private static final String ALPHABET = "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789";

    private SessionTokens() {}

    /** A new browser token from {@code random}. */
    public static String mint(SecureRandom random) {
        char[] out = new char[LENGTH];
        for (int i = 0; i < LENGTH; i++) {
            out[i] = ALPHABET.charAt(random.nextInt(ALPHABET.length()));
        }
        return new String(out);
    }

    /** Whether {@code password} has a browser token's shape, which a game password may have too. */
    public static boolean shaped(String password) {
        if (password == null || password.length() != LENGTH) {
            return false;
        }
        for (int i = 0; i < LENGTH; i++) {
            char c = password.charAt(i);
            if (!(c >= 'A' && c <= 'Z' || c >= 'a' && c <= 'z' || c >= '0' && c <= '9')) {
                return false;
            }
        }
        return true;
    }

    /** The SHA-256 a token is stored and looked up by. */
    public static byte[] digest(String token) {
        try {
            return MessageDigest.getInstance("SHA-256").digest(token.getBytes(StandardCharsets.US_ASCII));
        } catch (NoSuchAlgorithmException e) {
            throw new IllegalStateException(e);
        }
    }

    /** The digest of {@code password} when it has a token's shape, else null: what a login looks a token up by. */
    public static byte[] lookup(String password) {
        return shaped(password) ? digest(password) : null;
    }
}
