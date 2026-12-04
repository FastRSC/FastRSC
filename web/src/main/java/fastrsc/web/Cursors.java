package fastrsc.web;

import fastrsc.backbone.admin.Accounts;
import java.nio.ByteBuffer;
import java.nio.charset.StandardCharsets;
import java.security.GeneralSecurityException;
import java.security.SecureRandom;
import java.util.Base64;
import javax.crypto.Cipher;
import javax.crypto.KeyGenerator;
import javax.crypto.SecretKey;
import javax.crypto.spec.GCMParameterSpec;
import org.jspecify.annotations.Nullable;

/**
 * The staff pages' page cursors as the browser holds them: the backbone's cursor, which names the last row by its id,
 * sealed (AES-GCM under a key of this JVM's) so no page or address carries the id. A cursor this JVM did not seal, one
 * sealed before a restart among them, is refused as one that does not read.
 */
final class Cursors {

    private static final SecureRandom RANDOM = new SecureRandom();
    private static final SecretKey KEY = key();
    private static final int NONCE = 12;
    private static final int TAG_BITS = 128;

    private Cursors() {}

    /** {@code cursor} sealed; null for null. */
    static @Nullable String seal(@Nullable String cursor) {
        if (cursor == null) {
            return null;
        }
        byte[] nonce = new byte[NONCE];
        RANDOM.nextBytes(nonce);
        try {
            Cipher c = Cipher.getInstance("AES/GCM/NoPadding");
            c.init(Cipher.ENCRYPT_MODE, KEY, new GCMParameterSpec(TAG_BITS, nonce));
            byte[] sealed = c.doFinal(cursor.getBytes(StandardCharsets.UTF_8));
            return Base64.getUrlEncoder().withoutPadding().encodeToString(ByteBuffer.allocate(NONCE + sealed.length).put(nonce)
                    .put(sealed).array());
        } catch (GeneralSecurityException e) {
            throw new IllegalStateException(e);
        }
    }

    /** The cursor {@code sealed} holds; null for null or blank; refused ({@link Accounts.Refusal#RULES}) for one not sealed here. */
    static @Nullable String open(@Nullable String sealed) {
        if (sealed == null || sealed.isBlank()) {
            return null;
        }
        try {
            byte[] b = Base64.getUrlDecoder().decode(sealed.strip());
            if (b.length <= NONCE) {
                throw new Accounts.Refused(Accounts.Refusal.RULES, "not a cursor");
            }
            Cipher c = Cipher.getInstance("AES/GCM/NoPadding");
            c.init(Cipher.DECRYPT_MODE, KEY, new GCMParameterSpec(TAG_BITS, b, 0, NONCE));
            return new String(c.doFinal(b, NONCE, b.length - NONCE), StandardCharsets.UTF_8);
        } catch (IllegalArgumentException | javax.crypto.AEADBadTagException e) {
            throw new Accounts.Refused(Accounts.Refusal.RULES, "not a cursor");
        } catch (GeneralSecurityException e) {
            throw new IllegalStateException(e);
        }
    }

    private static SecretKey key() {
        try {
            KeyGenerator g = KeyGenerator.getInstance("AES");
            g.init(256, RANDOM);
            return g.generateKey();
        } catch (GeneralSecurityException e) {
            throw new IllegalStateException(e);
        }
    }
}
