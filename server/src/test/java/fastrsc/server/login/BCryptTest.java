package fastrsc.server.login;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertTrue;

import fastrsc.server.rng.Stream;
import fastrsc.server.rng.Streams;
import org.junit.jupiter.api.Test;

class BCryptTest {

    /** The hash upstream's BCrypt makes of this password and salt. */
    @Test
    void a_hash_matches_upstreams() {
        String hash = BCrypt.hashpw("freshpass1", "$2y$10$abcdefghijklmnopqrstuv");
        assertEquals("$2y$10$abcdefghijklmnopqrstuukF.3yw1g17CQIbv1.arO9U8QYgEPM0S", hash);
        assertTrue(BCrypt.checkpw("freshpass1", hash));
        assertFalse(BCrypt.checkpw("freshpass2", hash));
    }

    /** {@code Random.nextBytes} of 16: four {@code nextInt()}, each giving its bytes low first. */
    @Test
    void a_salt_takes_four_draws() {
        Stream s = Streams.seeded(42).stream("bcrypt-salt", 1);
        Stream copy = Streams.seeded(42).stream("bcrypt-salt", 1);
        String salt = BCrypt.gensalt(10, s);
        assertEquals(4, s.counter());
        byte[] want = new byte[16];
        for (int i = 0; i < 16; i += 4) {
            int r = copy.nextInt();
            for (int j = 0; j < 4; j++) {
                want[i + j] = (byte) (r >> (8 * j));
            }
        }
        assertEquals("$2y$10$" + BCrypt.encode_base64(want, 16), salt);
        assertEquals(salt, BCrypt.hashpw("x", salt).substring(0, 29));
    }
}
