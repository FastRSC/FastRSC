package fastrsc.server;

import static org.junit.jupiter.api.Assertions.assertNotEquals;
import static org.junit.jupiter.api.Assertions.assertTrue;

import fastrsc.server.login.Logins;
import fastrsc.server.protocol.ClientProfile;
import java.nio.file.Path;
import java.util.Map;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

/**
 * A 233 to 235 client with the appearance screen open is autosaved and timed out as any player is, a
 * deliberate deviation (design §2, U122): upstream sends it the keepalive alone and skips {@code updateTimeouts} (GameStateUpdater.java:63-76).
 * The player logs in as the custom client and is then given 235's profile on the game thread. On a live world over
 * sockets; runs only with {@code -Dfastrsc.dataRoot}.
 */
class AppearanceScreenTimeoutsLiveTest {

    @Test
    void theAppearanceScreenIsSavedAndTimedOut(@TempDir Path dir) throws Exception {
        try (LiveWorld live = LiveWorld.boot(dir, "uranium.conf", Map.of(), new LiveWorld.Character("dresser", 10, 120, 648));
                LiveWorld.Client client = live.logIn("dresser")) {
            live.ticks(2);
            long due = live.call(() -> {
                var p = live.server.world().onlinePlayer.apply(Logins.usernameToHash("dresser"));
                p.profile = ClientProfile.of(235, ClientProfile.LoginLimits.NONE, false);
                p.changingAppearance = true;
                p.lastSaveTime = live.server.world().gameTime() - live.server.world().config.game().autoSave();
                return p.lastSaveTime;
            });
            live.ticks(2);
            assertTrue(live.<Boolean>of("dresser", p -> p.changingAppearance), "the screen still open");
            assertNotEquals(due, (long) live.<Long>of("dresser", p -> p.lastSaveTime), "autosaved");
            live.call(() -> {
                live.server.world().onlinePlayer.apply(Logins.usernameToHash("dresser")).lastClientActivity =
                        live.server.world().gameTime() - 30_000;
                return null;
            });
            LiveWorld.waitFor(() -> live.online("dresser") == null, "timed out for want of a packet");
            LiveWorld.waitFor(client::closed, "the connection closed");
        }
    }
}
