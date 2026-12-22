package fastrsc.server.net;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertTrue;

import java.util.concurrent.LinkedBlockingQueue;
import java.util.concurrent.TimeUnit;
import org.junit.jupiter.api.Test;

/**
 * The frames a connection with no player hands the game: every one the pre-login read acts on (PreLogin.read,
 * RSCConnectionHandler.java:65-122), and of a flood of short ones that reach no handler, only the first. Its session id,
 * on its own timer from the accept: four bytes when nothing was read, eight after a session request, none after any other
 * frame, the id the connection's either way (RSCSessionIdSender.java:26-44).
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

    /** The bytes written to it. */
    private static final class Written {
        final LinkedBlockingQueue<byte[]> bytes = new LinkedBlockingQueue<>();
        final Connection connection = (Connection) java.lang.reflect.Proxy.newProxyInstance(Connection.class.getClassLoader(),
                new Class<?>[] {Connection.class}, (proxy, m, args) -> {
                    if (m.getName().equals("write") && args.length == 1) {
                        bytes.add((byte[]) args[0]);
                    }
                    return null;
                });
    }

    @Test
    void a_client_that_sent_nothing_is_sent_four_bytes_at_the_timer() throws Exception {
        Written w = new Written();
        LinkedBlockingQueue<Integer> decided = new LinkedBlockingQueue<>();
        long[] deadline = {0};
        java.util.concurrent.FutureTask<?>[] timer = {null};
        long accepted = System.nanoTime();
        PreLoginGate g;
        PreLoginGate.timers((gate, r, at) -> {
            deadline[0] = at;
            timer[0] = new java.util.concurrent.FutureTask<>(r, null);
            return timer[0];
        });
        try {
            g = PreLoginGate.sendingSessionId(w.connection, accepted, PreLoginGate.SESSION_ID_MS, decided::add);
        } finally {
            PreLoginGate.timers(null);
        }
        assertEquals(accepted + TimeUnit.MILLISECONDS.toNanos(640), deadline[0], "the timer set 640 ms from the accept");
        g.id(0x01020304);
        assertEquals(-1, g.sessionId(), "none before the timer");
        assertEquals(null, w.bytes.poll(), "nothing before the timer");
        timer[0].run();
        assertArrayEqualsBytes(new byte[] {1, 2, 3, 4}, w.bytes.poll());
        assertEquals(0x01020304, decided.poll());
        assertEquals(0x01020304, g.sessionId());
        assertFalse(g.pending());
    }

    @Test
    void a_session_request_is_answered_with_eight_bytes_and_any_other_frame_with_none() throws Exception {
        Written w = new Written();
        LinkedBlockingQueue<Integer> decided = new LinkedBlockingQueue<>();
        PreLoginGate g = PreLoginGate.sendingSessionId(w.connection, System.nanoTime(), 50, decided::add);
        g.passes(sessionRequest(5));
        g.id(7);
        assertArrayEqualsBytes(new byte[] {0, 0, 0, 0, 0, 0, 0, 7}, w.bytes.poll(5, TimeUnit.SECONDS));

        assertEquals(7, decided.poll(5, TimeUnit.SECONDS));

        Written quiet = new Written();
        PreLoginGate h = PreLoginGate.sendingSessionId(quiet.connection, System.nanoTime(), 50, decided::add);
        h.passes(frame(77, 3, false));
        h.id(9);
        assertEquals(9, decided.poll(5, TimeUnit.SECONDS));
        assertEquals(9, h.sessionId(), "the id the connection's though none was sent");
        assertEquals(null, quiet.bytes.poll(100, TimeUnit.MILLISECONDS));
    }

    @Test
    void an_id_given_after_the_timer_goes_at_once_and_a_cancelled_gate_sends_nothing() throws Exception {
        Written w = new Written();
        PreLoginGate g = PreLoginGate.sendingSessionId(w.connection, System.nanoTime() - TimeUnit.SECONDS.toNanos(1), 640, id -> {});
        Thread.sleep(100);
        assertEquals(null, w.bytes.poll(), "nothing until the id is given");
        g.id(3);
        assertArrayEqualsBytes(new byte[] {0, 0, 0, 3}, w.bytes.poll());

        Written c = new Written();
        PreLoginGate h = PreLoginGate.sendingSessionId(c.connection, System.nanoTime(), 50, id -> {});
        h.id(4);
        h.cancel();
        assertEquals(null, c.bytes.poll(300, TimeUnit.MILLISECONDS));
        assertFalse(h.pending());
    }

    private static void assertArrayEqualsBytes(byte[] expected, byte[] got) {
        org.junit.jupiter.api.Assertions.assertArrayEquals(expected, got);
    }
}
