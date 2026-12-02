package fastrsc.server;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertNotNull;
import static org.junit.jupiter.api.Assertions.assertTrue;

import fastrsc.server.login.WorldEntry;
import java.lang.reflect.Field;
import java.nio.file.Path;
import java.util.Map;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

/**
 * A stored {@code client_version} of no protocol family, which only an imported character holds, is ignored at a login
 * below 61 and the login's version kept,
 * a deliberate deviation (design §2, U116):
 * upstream would serve such a client the custom payloads (LoginPacketHandler.java:971-1018, Player.java:2511-2513). The
 * player logs in as the custom client and is given a version of 40 on the game thread, where the world's entry is sent
 * again as a login of 40 would have it sent. On a live world over sockets; runs only with {@code -Dfastrsc.dataRoot}.
 */
class StoredVersionLoginLiveTest {

    @Test
    void aStoredVersionOfNoFamilyIsIgnoredAtLogin(@TempDir Path dir) throws Exception {
        try (LiveWorld live = LiveWorld.boot(dir, "uranium.conf", Map.of(), new LiveWorld.Character("import", 10, 120, 648));
                LiveWorld.Client client = live.logIn("import")) {
            live.ticks(2);
            Field field = GameServer.class.getDeclaredField("worldEntry");
            field.setAccessible(true);
            WorldEntry entry = (WorldEntry) field.get(live.server);
            int welcomes = count(client.text(), "Welcome to ");
            int kept = live.of("import", p -> {
                int was = p.clientVersion;
                p.clientVersion = 40;
                p.cache.put("client_version", 50);
                try {
                    entry.send(p);
                    return p.clientVersion;
                } finally {
                    p.clientVersion = was;
                }
            });
            assertEquals(40, kept, "the login's version stands");
            LiveWorld.waitFor(() -> count(client.text(), "Welcome to ") > welcomes, "the world's entry sent");
            live.ticks(3);
            assertNotNull(live.online("import"), "the player stays in");
            String log = live.log();
            assertTrue(!log.contains("exception in server tick") && !log.contains("Exception during"), log);
            assertTrue(!log.contains("NOT BUILT, contained: "), log);
        }
    }

    private static int count(String text, String part) {
        int n = 0;
        for (int at = text.indexOf(part); at >= 0; at = text.indexOf(part, at + 1)) {
            n++;
        }
        return n;
    }
}
