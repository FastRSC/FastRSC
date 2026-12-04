package fastrsc.server;

import static org.junit.jupiter.api.Assertions.assertEquals;

import java.nio.charset.StandardCharsets;
import java.nio.file.Path;
import java.util.Map;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

/**
 * The welcome box's recovery field at a login: no pending change of the recovery questions is kept, so every login is
 * sent upstream's answer for none, -1 (ActionSender.java:1111-1120, Player.java:1261-1264), which a custom client is sent
 * as 0 (PayloadCustomGenerator.java:792-804), a deliberate deviation (design §2, D-security-details-unkept). On a live
 * world over sockets; runs only with {@code -Dfastrsc.dataRoot}.
 */
class WelcomeRecoveryLiveTest {

    /** The custom client's SEND_WELCOME_INFO. */
    private static final int WELCOME = 182;

    @Test
    void the_welcome_box_shows_no_pending_recovery_change(@TempDir Path dir) throws Exception {
        try (LiveWorld live = LiveWorld.boot(dir, "uranium.conf", Map.of(), new LiveWorld.Character("settled", 10, 120, 648));
                LiveWorld.Client settled = live.logIn("settled")) {
            LiveWorld.waitFor(() -> welcome(settled) != null, "the welcome box");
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
