package fastrsc.server;

import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertNotNull;
import static org.junit.jupiter.api.Assertions.assertTrue;

import java.nio.file.Path;
import java.util.Map;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

/**
 * A custom client's game setting 3 is refused, as one past 99 is (GameSettingHandler.java:15-18), and the player stays: a
 * deliberate deviation (design §2, U104). Upstream stores it past its three settings (GameSettingHandler.java:117,
 * PlayerSettings.java:108), and the packet's exception logs the player out (Player.java:2520-2523). On a live world over
 * sockets; runs only with {@code -Dfastrsc.dataRoot}.
 */
class GameSettingLiveTest {

    @Test
    void settingThreeLeavesThePlayerIn(@TempDir Path dir) throws Exception {
        try (LiveWorld live = LiveWorld.boot(dir, "uranium.conf", Map.of(), new LiveWorld.Character("setter", 10, 120, 648));
                LiveWorld.Client client = live.logIn("setter")) {
            live.ticks(2);
            client.send(111, (byte) 3, (byte) 1);
            client.send(111, (byte) 2, (byte) 1);
            LiveWorld.waitFor(() -> live.online("setter") == null || live.of("setter", p -> p.gameSettings[2]), "the next setting handled");
            live.ticks(3);
            assertNotNull(live.online("setter"), "still in the world");
            assertFalse(client.closed(), "the connection open");
            assertTrue(live.<Boolean>of("setter", p -> p.gameSettings[2]), "the setting after it applied");
        }
    }
}
