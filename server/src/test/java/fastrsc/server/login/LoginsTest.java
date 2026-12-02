package fastrsc.server.login;

import static org.junit.jupiter.api.Assertions.assertEquals;

import org.junit.jupiter.api.Test;

class LoginsTest {

    /** {@code hashPasswordCompatibility} against Python's hashlib: sha512(salt + md5(password)), lower-case hex. */
    @Test
    void a_legacy_salt_hashes_the_password_before_bcrypt() {
        assertEquals("76a0a34debc0b800d01f146e2fb60a864256fb2ee99e74c06cfc07a2c8f9e92c597d3d55adf4704eca6574a88f88776748cb23234040a10c4d399525a5a8d34a", Logins.compatible("secret", "S@lt`x"));
        assertEquals("secret", Logins.compatible("secret", ""));
        assertEquals("secret", Logins.compatible("secret", null));
        String compat = Logins.compatible("secret", "S@lt`x");
        org.junit.jupiter.api.Assertions.assertTrue(Logins.checkPassword("secret", "S@lt`x", compat), "stored before bcrypt");
        org.junit.jupiter.api.Assertions.assertFalse(Logins.checkPassword("secret", "", compat));
        String bcrypt = Logins.hashPassword("secret", "S@lt`x", BCrypt.gensalt(4, fastrsc.server.rng.Streams.seeded(1).stream("bcrypt-salt", 0)));
        org.junit.jupiter.api.Assertions.assertTrue(bcrypt.startsWith("$2y$04$"), bcrypt);
        org.junit.jupiter.api.Assertions.assertTrue(BCrypt.checkpw(compat, bcrypt));
        org.junit.jupiter.api.Assertions.assertFalse(Logins.checkPassword("secret", "S@lt`x", ""));
    }

    @Test
    void username_hashes_are_base_37_over_the_first_twelve_characters() {
        assertEquals(1, Logins.usernameToHash("a"));
        assertEquals(37 + 2, Logins.usernameToHash("ab"));
        assertEquals(Logins.usernameToHash("wornslot0"), Logins.usernameToHash("WornSlot0"));
        assertEquals(Logins.usernameToHash("abcdefghijkl"), Logins.usernameToHash("abcdefghijklmnop"));
    }

    /**
     * The welcome box's days since a pending recovery change (ActionSender.java:1115-1117, Player.java:1261-1264): -1 with
     * none (0), else the whole days, which past fourteen the clients show as no notice.
     */
    @Test
    void the_welcome_box_counts_whole_days_since_a_pending_recovery_change() {
        long now = 1_794_618_000_000L;
        assertEquals(-1, WorldEntry.daysSinceRecoveryChange(now, 0));
        assertEquals(0, WorldEntry.daysSinceRecoveryChange(now, now / 1000 - 86_399));
        assertEquals(3, WorldEntry.daysSinceRecoveryChange(now, now / 1000 - 3 * 86_400 - 1));
        assertEquals(20, WorldEntry.daysSinceRecoveryChange(now, now / 1000 - 20 * 86_400));
    }

    @Test
    void sanitizing_keeps_letters_digits_commas_and_equals() {
        assertEquals("a b", Logins.sanitize("a_b"));
        assertEquals("x,y=z", Logins.sanitize("x,y=z"));
    }

    /**
     * A pass's joints go as one group up to 256 characters; past them the pass splits by joint, never within one, and a
     * joint larger than the cap is a group of its own (docs/item-integrity.md §14.3).
     */
    @Test
    void a_pass_past_the_cap_splits_by_joint() {
        assertEquals(java.util.List.of(0, 0, 0), Logins.split(java.util.List.of(2, 2, 2), 256));
        assertEquals(java.util.List.of(0, 0, 1), Logins.split(java.util.List.of(100, 100, 100), 256));
        assertEquals(java.util.List.of(0, 0, 1), Logins.split(java.util.List.of(128, 128, 1), 256));
        assertEquals(java.util.List.of(0, 1, 2), Logins.split(java.util.List.of(10, 300, 10), 256));
        assertEquals(java.util.List.of(0), Logins.split(java.util.List.of(400), 256));
        assertEquals(java.util.List.of(), Logins.split(java.util.List.of(), 256));
    }
}
