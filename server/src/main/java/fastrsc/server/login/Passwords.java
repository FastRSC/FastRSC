package fastrsc.server.login;

import fastrsc.server.rng.Purpose;
import fastrsc.server.rng.Streams;

/**
 * The password hash every login checks, for what writes an identity's password outside a world (the operator's tools):
 * {@link Logins#hashPassword} and {@link Logins#checkPassword}, bcrypt at upstream's work factor over the text under the
 * account's legacy salt (DataConversions.java:133-163), the bcrypt salt drawn from streams under a fresh secret key.
 */
public final class Passwords {

    private Passwords() {}

    /** {@code plain} hashed as a password change hashes it for an account with {@code legacySalt} ("" for none). */
    public static String hash(String username, String plain, String legacySalt) {
        String salt = BCrypt.gensalt(10, Streams.secret().stream(Purpose.BCRYPT_SALT, Logins.usernameToHash(username)));
        return Logins.hashPassword(plain, legacySalt, salt);
    }

    /** Whether {@code plain} is the password stored as {@code stored}, as a login checks it. */
    public static boolean check(String plain, String legacySalt, String stored) {
        return Logins.checkPassword(plain, legacySalt, stored);
    }
}
