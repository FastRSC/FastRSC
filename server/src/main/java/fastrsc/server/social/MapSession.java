package fastrsc.server.social;

import java.nio.charset.StandardCharsets;
import java.security.GeneralSecurityException;
import java.security.MessageDigest;
import java.util.Arrays;
import java.util.Base64;

/**
 * News of a website session for the map links its tokens signed in (docs/2026-11-24-world-map.md §7.2), on the bus to
 * every world: the session ended, or what its tokens name changed (its group, its reads, its characters). Each JVM ends
 * the session's links at once, ERROR 11, so the page asks the website for a token as the session stands now, and refuses
 * a token of the session the website answered for before {@code atMs}.
 * A deliberate deviation (design §2, D-map-link).
 *
 * @param key the session's key ({@link #key})
 * @param ended whether the session ended; else its scope changed
 * @param atMs when, epoch ms
 */
public record MapSession(String key, boolean ended, long atMs) {

    /**
     * The key a map token and the bus name the website session {@code id} by: the first 12 bytes of the id's SHA-256,
     * base64url, so the session's id stays the website's.
     */
    public static String key(String id) {
        try {
            byte[] d = MessageDigest.getInstance("SHA-256").digest(id.getBytes(StandardCharsets.UTF_8));
            return Base64.getUrlEncoder().withoutPadding().encodeToString(Arrays.copyOf(d, 12));
        } catch (GeneralSecurityException e) {
            throw new IllegalStateException(e);
        }
    }
}
