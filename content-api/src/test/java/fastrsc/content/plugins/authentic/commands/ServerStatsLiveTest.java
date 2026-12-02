package fastrsc.content.plugins.authentic.commands;

import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertTrue;

import fastrsc.server.ContentLiveWorld;
import java.nio.file.Path;
import java.util.Map;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

/**
 * {@code ::serverstats} counts and lists the event store's events, a deliberate deviation (design §2, U93, U115): upstream
 * clears its counts in the same pass that makes them (GameEventHandler.java:73-82), so it always says "Events: 0" and
 * lists none. On a live Uranium world with its content over sockets; runs only with {@code -Dfastrsc.dataRoot}.
 */
class ServerStatsLiveTest {

    /** The admin group (Player.isAdmin), which {@code isDev} takes. */
    private static final int ADMIN = 1;

    @Test
    void theStatsListTheEvents(@TempDir Path dir) throws Exception {
        try (ContentLiveWorld live = ContentLiveWorld.boot(dir, "uranium.conf", Map.of(),
                new ContentLiveWorld.Character("staffer", ADMIN, 120, 648));
                ContentLiveWorld.Client staff = live.logIn("staffer")) {
            live.ticks(2);
            staff.command("serverstats");
            ContentLiveWorld.waitFor(() -> staff.text().contains("Threads: "), "the stats");
            assertFalse(staff.text().contains("Events: 0,"), "events counted");
            assertTrue(staff.text().contains(" : 0ms : 0us : "), "events listed");
        }
    }
}
