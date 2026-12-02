package fastrsc.server;

import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertNotNull;

import java.nio.file.Path;
import java.util.Map;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

/**
 * A cache value of the wrong type, as a staff member's {@code ::setcache} leaves it (SuperModerator.java:50-139): the
 * read throws what upstream's {@code Cache} throws (Cache.java:87-158), and what read it ends as upstream's does, counted
 * as an engine exception and not as a gap. Runs only with {@code -Dfastrsc.dataRoot}.
 */
class CacheTypeLiveTest {

    private static final int USER = 10;

    /**
     * A line of chat with {@code mute_expires} a String: {@code Cache.getLong} throws an IllegalArgumentException
     * (Cache.java:153-155), the handler's catch answers false and the player is asked to leave
     * (PayloadProcessorManager.java:166-168, Player.java:2515-2525). The bystander stays in.
     */
    @Test
    void aMuteOfTheWrongTypeFailsThePacketAsUpstreamsCacheDoes(@TempDir Path dir) throws Exception {
        try (LiveWorld live = LiveWorld.boot(dir, "uranium.conf", Map.of(), new LiveWorld.Character("typed", USER, 120, 648),
                new LiveWorld.Character("bystander", USER, 121, 648));
                LiveWorld.Client client = live.logIn("typed"); LiveWorld.Client other = live.logIn("bystander")) {
            assertNotNull(other);
            live.of("typed", p -> p.cache.put("mute_expires", "soon"));
            // CHAT_MESSAGE (216): an encrypted line of four characters.
            client.send(216, (byte) 4, (byte) 'h', (byte) 'e', (byte) 'l', (byte) 'l');
            LiveWorld.waitFor(() -> live.online("typed") == null, "the player asked to leave is out:\n" + live.log());
            live.ticks(3);
            String log = live.log();
            assertFalse(log.contains("NOT BUILT"), log);
            assertFalse(log.contains("UNREACHABLE"), log);
            assertFalse(log.contains("exception in server tick"), log);
            assertNotNull(live.online("bystander"), "the bystander stays in");
        }
    }
}
