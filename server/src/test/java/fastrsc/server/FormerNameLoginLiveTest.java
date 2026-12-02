package fastrsc.server;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertNotNull;

import fastrsc.server.login.Logins;
import fastrsc.server.persist.CharacterStore;
import java.nio.file.Path;
import java.util.Map;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

/**
 * A login by a former name counts against the host under the account's name, which the logout takes off
 * (PlayerSaveRequest.java:63): a deliberate deviation (design §2, U29). Upstream counts the name typed (LoginRequest.java:289),
 * which nothing takes off, so each such login holds one of the host's {@code max_players_per_ip} until a restart. On a
 * live world over sockets; runs only with {@code -Dfastrsc.dataRoot}.
 */
class FormerNameLoginLiveTest {

    @Test
    void aFormerNamesLoginLeavesNoCountBehind(@TempDir Path dir) throws Exception {
        try (LiveWorld live = LiveWorld.boot(dir, "uranium.conf", Map.of(), store -> {
            long id = store.load("oldname").join().orElseThrow().id();
            // An inappropriate name changed (1), which a login by it follows (LoginRequest.java:178-185).
            store.rename(new CharacterStore.Rename(id, "oldname", "newname", "oldname", Logins.usernameToHash("oldname"), 1, 0,
                    "a moderator", "inappropriate"), CharacterStore.Renaming.offline(), null).join();
        }, new LiveWorld.Character("oldname", 10, 120, 648))) {
            try (LiveWorld.Client client = live.logIn("oldname", "newname")) {
                assertNotNull(live.online("newname"), "logged in as the account's name");
                assertEquals(1, (int) live.call(() -> live.server.world().packetFilter.playersCount("127.0.0.1")));
                // The logout's cooldowns (Player.java:831-835): 3 s since the login's exchange time, 10 s since its combat timer.
                live.of("newname", p -> p.combatTimer = 0);
                live.ticks(6);
                client.send(102);
                LiveWorld.waitFor(() -> live.online("newname") == null, "logged out");
            }
            LiveWorld.waitFor(() -> live.call(() -> live.server.world().packetFilter.playersCount("127.0.0.1")) == 0, "nothing left counted");
        }
    }
}
