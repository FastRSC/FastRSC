package fastrsc.server.login;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertTrue;

import java.nio.file.Files;
import java.nio.file.Path;
import java.util.concurrent.atomic.AtomicLong;
import org.junit.jupiter.api.Test;

/**
 * A login's password check with what it kept of the passwords it found right: every answer bcrypt's, bcrypt spared only
 * for the same text against the same stored hash, inside the time kept and the count kept.
 */
class VerifiedPasswordsTest {

    private static final long HOUR = 3_600_000_000_000L;

    private final AtomicLong now = new AtomicLong();
    private final java.util.List<Long> pauses = new java.util.ArrayList<>();

    private VerifiedPasswords cache(int capacity) {
        return new VerifiedPasswords(new byte[32], capacity, 24 * HOUR, now::get, pauses::add);
    }

    @Test
    void a_password_found_right_is_found_right_again_without_bcrypt() {
        VerifiedPasswords v = cache(16);
        String stored = Passwords.hash("alpha", "hunter22", "");
        assertTrue(Logins.isBcrypt(stored));
        assertTrue(v.check("hunter22", "", stored));
        assertEquals(1, v.bcrypts());
        assertTrue(v.check("hunter22", "", stored));
        assertTrue(v.check("hunter22", "", stored));
        assertEquals(1, v.bcrypts(), "the hits spared bcrypt");
    }

    @Test
    void a_wrong_password_is_bcrypts_to_refuse_with_or_without_an_entry() {
        VerifiedPasswords v = cache(16);
        String stored = Passwords.hash("alpha", "hunter22", "");
        assertFalse(v.check("hunter23", "", stored), "a miss");
        assertEquals(1, v.bcrypts());
        assertEquals(0, v.size(), "a refusal keeps nothing");
        assertTrue(v.check("hunter22", "", stored));
        assertFalse(v.check("hunter23", "", stored), "a wrong one against an entry");
        assertFalse(v.check("Hunter22", "", stored));
        assertFalse(v.check("hunter22 ", "", stored));
        assertEquals(5, v.bcrypts(), "each wrong one went to bcrypt");
        assertTrue(v.check("hunter22", "", stored));
        assertEquals(5, v.bcrypts(), "the entry stands");
    }

    @Test
    void a_new_password_is_a_new_stored_hash_that_no_entry_is_under() {
        VerifiedPasswords v = cache(16);
        String old = Passwords.hash("alpha", "hunter22", "");
        assertTrue(v.check("hunter22", "", old));
        String changed = Passwords.hash("alpha", "swordfish", "");
        assertFalse(v.check("hunter22", "", changed), "the old password against the new hash");
        assertTrue(v.check("swordfish", "", changed));
        assertEquals(3, v.bcrypts());
        v.forget(old);
        assertEquals(1, v.size());
        assertTrue(v.check("hunter22", "", old), "a forgotten entry is bcrypt's again");
        assertEquals(4, v.bcrypts());
    }

    @Test
    void a_legacy_salt_is_kept_as_the_text_it_makes() {
        VerifiedPasswords v = cache(16);
        String stored = Passwords.hash("alpha", "hunter22", "salty");
        assertTrue(v.check("hunter22", "salty", stored));
        assertFalse(v.check("hunter22", "", stored));
        assertTrue(v.check("hunter22", "salty", stored));
        assertEquals(2, v.bcrypts());
    }

    @Test
    void an_entry_lasts_its_time() {
        VerifiedPasswords v = cache(16);
        String stored = Passwords.hash("alpha", "hunter22", "");
        assertTrue(v.check("hunter22", "", stored));
        now.addAndGet(24 * HOUR - 1);
        assertTrue(v.check("hunter22", "", stored));
        assertEquals(1, v.bcrypts());
        now.addAndGet(1);
        assertTrue(v.check("hunter22", "", stored), "past its time, bcrypt's");
        assertEquals(2, v.bcrypts());
        assertTrue(v.check("hunter22", "", stored), "kept again from then");
        assertEquals(2, v.bcrypts());
    }

    @Test
    void the_least_recently_checked_goes_past_the_count() {
        VerifiedPasswords v = cache(2);
        String a = Passwords.hash("a", "pass-a", "");
        String b = Passwords.hash("b", "pass-b", "");
        String c = Passwords.hash("c", "pass-c", "");
        assertTrue(v.check("pass-a", "", a));
        assertTrue(v.check("pass-b", "", b));
        assertTrue(v.check("pass-a", "", a));
        assertTrue(v.check("pass-c", "", c));
        assertEquals(2, v.size());
        assertEquals(3, v.bcrypts());
        assertTrue(v.check("pass-a", "", a));
        assertTrue(v.check("pass-c", "", c));
        assertEquals(3, v.bcrypts(), "a and c kept");
        assertTrue(v.check("pass-b", "", b));
        assertEquals(4, v.bcrypts(), "b went");
    }

    @Test
    void a_password_not_hashed_by_bcrypt_is_checked_as_ever_and_not_kept() {
        VerifiedPasswords v = cache(16);
        assertTrue(v.check("plain", "", "plain"));
        assertFalse(v.check("plain", "", "other"));
        assertFalse(v.check("", "", "plain"));
        assertFalse(v.check(null, "", "plain"));
        assertFalse(v.check("plain", "", null));
        assertEquals(0, v.size());
        assertEquals(0, v.bcrypts());
    }

    /** The kept MAC is compared in constant time, and no other comparison of it is made. */
    @Test
    void the_comparison_takes_the_same_time_whatever_the_bytes() throws Exception {
        String source = Files.readString(Path.of("src/main/java/fastrsc/server/login/VerifiedPasswords.java"));
        assertTrue(source.contains("MessageDigest.isEqual(e.mac, mac)"));
        assertFalse(source.contains("Arrays.equals("));
    }

    /** A match from an entry waits as long as the bcrypt check that made the entry took. */
    @Test
    void a_match_from_an_entry_takes_as_long_as_its_bcrypt_did() {
        VerifiedPasswords v = new VerifiedPasswords(new byte[32], 16, 24 * HOUR, () -> now.getAndAdd(70_000_000L), pauses::add);
        String stored = Passwords.hash("alpha", "hunter22", "");
        assertTrue(v.check("hunter22", "", stored));
        assertEquals(java.util.List.of(), pauses, "bcrypt's own check waits for nothing more");
        assertTrue(v.check("hunter22", "", stored));
        assertEquals(java.util.List.of(70_000_000L), pauses);
        assertFalse(v.check("hunter23", "", stored));
        assertEquals(1, pauses.size(), "a refusal is bcrypt's, no wait added");
    }
}
