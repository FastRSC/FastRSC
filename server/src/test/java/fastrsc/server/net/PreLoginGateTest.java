package fastrsc.server.net;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertTrue;

import org.junit.jupiter.api.Test;

/**
 * The frames a connection with no player hands the game: every one the pre-login read acts on (PreLogin.read,
 * RSCConnectionHandler.java:65-122), and of a flood of short ones that reach no handler, only the first.
 */
class PreLoginGateTest {

    private static Frame frame(int opcode, int length, boolean joined) {
        return new Frame(opcode, new byte[length], length + 2, joined);
    }

    private static Frame sessionRequest(int halfHash) {
        return new Frame(32, new byte[] {(byte) halfHash, 0}, 4, false);
    }

    @Test
    void the_first_frame_and_every_frame_a_handler_takes_pass() {
        PreLoginGate g = new PreLoginGate();
        assertTrue(g.passes(frame(77, 3, false)), "the first read clears the session id's sending");
        assertFalse(g.passes(frame(77, 3, false)));
        assertFalse(g.passes(frame(0, 10, false)), "10 bytes reach no handler");
        assertTrue(g.passes(frame(0, 11, false)), "a login");
        assertTrue(g.passes(frame(19, 0, false)), "the configs");
        assertFalse(g.passes(frame(19, 2, false)));
        assertTrue(g.passes(frame(4, 1, false)), "a forgotten password, at any length for the custom client (U64)");
        assertTrue(g.passes(frame(5, 1, true)), "a player's");
    }

    @Test
    void a_session_request_passes_the_first_time_only() {
        PreLoginGate g = new PreLoginGate();
        g.passes(frame(77, 3, false));
        assertFalse(g.passes(sessionRequest(40)), "a half hash out of range changes nothing");
        assertTrue(g.passes(sessionRequest(12)));
        assertFalse(g.passes(sessionRequest(12)), "the long session id is set already");
        PreLoginGate first = new PreLoginGate();
        assertTrue(first.passes(sessionRequest(3)));
        assertFalse(first.passes(sessionRequest(3)));
    }

    /** The cost bound: a flood of a million short frames before a login hands the game one. */
    @Test
    void a_flood_before_a_login_hands_the_game_one_frame() {
        PreLoginGate g = new PreLoginGate();
        int passed = 0;
        for (int i = 0; i < 1_000_000; i++) {
            if (g.passes(frame(50 + i % 150, i % 11, false))) {
                passed++;
            }
        }
        assertEquals(1, passed);
    }
}
