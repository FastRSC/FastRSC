package fastrsc.server;

import static org.junit.jupiter.api.Assertions.assertEquals;

import fastrsc.server.persist.CharacterStore;
import java.nio.charset.StandardCharsets;
import java.nio.file.Path;
import java.util.Map;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

/**
 * The welcome box's recovery field at a login: no pending change of the recovery questions is kept, so every login is
 * sent upstream's answer for none, -1 (ActionSender.java:1111-1120, Player.java:1261-1264), which a custom client is sent
 * as 0 (PayloadCustomGenerator.java:792-804), a deliberate deviation (design §2, D-security-details-unkept), on a world
 * with {@code account_recovery} off ({@link AccountRecoveryLiveTest} has the days with it on). On a live world over
 * sockets; needs {@code -Dfastrsc.dataRoot}.
 */
class WelcomeRecoveryLiveTest {

    /** The custom client's SEND_WELCOME_INFO. */
    private static final int WELCOME = 182;

    @Test
    void the_welcome_box_shows_no_pending_recovery_change(@TempDir Path dir) throws Exception {
        try (LiveWorld live = LiveWorld.boot(dir, "uranium.conf", Map.of("account_recovery", "false"),
                new LiveWorld.Character("settled", 10, 120, 648));
                LiveWorld.Client settled = live.logIn("settled")) {
            LiveWorld.waitFor(() -> welcome(settled) != null, "the welcome box");
            assertEquals(0, recovery(welcome(settled)), "no change pending");
        }
    }

    /**
     * With {@code account_recovery} on, the days since the newest pending change of the recovery questions, which the load
     * reads (PlayerService.java:388-395); a custom client is sent 14 less the days within fourteen days of the change,
     * else 0 (PayloadCustomGenerator.java:792-804).
     */
    @Test
    void the_welcome_box_counts_the_days_since_a_pending_recovery_change(@TempDir Path dir) throws Exception {
        long now = System.currentTimeMillis() / 1000;
        java.util.List<String> five = java.util.List.of("q1", "q2", "q3", "q4", "q5");
        try (LiveWorld live = LiveWorld.boot(dir, "uranium.conf", Map.of(), store -> {
            store.addRecovery("pending", new CharacterStore.Recovery(five, five, now - 40 * 86400, "127.0.0.1", null, null), false).join();
            store.addRecovery("pending", new CharacterStore.Recovery(five, five, now - 3 * 86400 - 60, "127.0.0.1", null, null), true).join();
            store.addRecovery("settled", new CharacterStore.Recovery(five, five, now - 40 * 86400, "127.0.0.1", null, null), false).join();
        }, new LiveWorld.Character("pending", 10, 120, 648), new LiveWorld.Character("settled", 10, 120, 648));
                LiveWorld.Client pending = live.logIn("pending"); LiveWorld.Client settled = live.logIn("settled")) {
            LiveWorld.waitFor(() -> welcome(pending) != null && welcome(settled) != null, "both welcome boxes");
            assertEquals(14 - 3, recovery(welcome(pending)), "a change three days old");
            assertEquals(0, recovery(welcome(settled)), "no change pending");
        }
    }

    /** The recovery field of a welcome payload: its last two bytes, after the last IP's line and the days since the login. */
    private static int recovery(byte[] payload) {
        return ((payload[payload.length - 2] & 0xff) << 8) | (payload[payload.length - 1] & 0xff);
    }

    /** The first SEND_WELCOME_INFO's payload the client was sent, null before it: frames of a u16 length, the opcode, the payload. */
    private static byte[] welcome(LiveWorld.Client client) {
        byte[] b = client.text().getBytes(StandardCharsets.ISO_8859_1);
        int at = 0;
        while (at + 3 <= b.length) {
            int length = ((b[at] & 0xff) << 8) | (b[at + 1] & 0xff);
            if (length < 3 || at + length > b.length) {
                return null;
            }
            if ((b[at + 2] & 0xff) == WELCOME) {
                return java.util.Arrays.copyOfRange(b, at + 3, at + length);
            }
            at += length;
        }
        return null;
    }
}
