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

    /** A stored password from before bcrypt is compared with every character read, whatever the first difference. */
    @Test
    void a_legacy_password_is_compared_as_text_in_full() {
        String compat = Logins.compatible("secret", "S@lt`x");
        for (String other : new String[] {compat.substring(1), compat + "0", "x" + compat.substring(1),
                compat.substring(0, compat.length() - 1) + "x", ""}) {
            org.junit.jupiter.api.Assertions.assertFalse(Logins.sameText(other, compat), other);
            org.junit.jupiter.api.Assertions.assertFalse(Logins.sameText(compat, other), other);
        }
        org.junit.jupiter.api.Assertions.assertTrue(Logins.sameText(compat, new String(compat.toCharArray())));
        org.junit.jupiter.api.Assertions.assertTrue(Logins.sameText("", ""));
        org.junit.jupiter.api.Assertions.assertFalse(Logins.sameText("\uD800", "\uDC00"), "lone surrogates are not alike");
        org.junit.jupiter.api.Assertions.assertTrue(Logins.checkPassword("plain", "", "plain"), "stored as its text");
        org.junit.jupiter.api.Assertions.assertFalse(Logins.checkPassword("plain", "", "plaim"));
    }

    @Test
    void username_hashes_are_base_37_over_the_first_twelve_characters() {
        assertEquals(1, Logins.usernameToHash("a"));
        assertEquals(37 + 2, Logins.usernameToHash("ab"));
        assertEquals(Logins.usernameToHash("wornslot0"), Logins.usernameToHash("WornSlot0"));
        assertEquals(Logins.usernameToHash("abcdefghijkl"), Logins.usernameToHash("abcdefghijklmnop"));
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
