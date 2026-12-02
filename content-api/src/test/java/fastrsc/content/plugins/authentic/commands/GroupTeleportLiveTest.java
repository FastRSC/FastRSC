package fastrsc.content.plugins.authentic.commands;

import static org.junit.jupiter.api.Assertions.assertEquals;

import fastrsc.server.ContentLiveWorld;
import java.nio.file.Path;
import java.util.Map;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

/**
 * A group teleport moves and tells each player near the staff member once, a deliberate deviation (design §2, U99):
 * upstream walks the region's live player list (Event.java:1327-1350, Region.java:29, :102-104), where a teleport within
 * the region puts the player at its end, so the player is moved and told twice. On a live Uranium world with its content
 * over sockets; runs only with {@code -Dfastrsc.dataRoot}.
 */
class GroupTeleportLiveTest {

    /** The admin group (Player.isAdmin). */
    private static final int ADMIN = 1;
    private static final int USER = 10;
    private static final String TOLD = "You have been teleported to";

    @Test
    void eachPlayerIsTeleportedOnce(@TempDir Path dir) throws Exception {
        try (ContentLiveWorld live = ContentLiveWorld.boot(dir, "uranium.conf", Map.of(),
                new ContentLiveWorld.Character("staffer", ADMIN, 120, 648), new ContentLiveWorld.Character("first", USER, 121, 648),
                new ContentLiveWorld.Character("second", USER, 120, 649));
                ContentLiveWorld.Client staff = live.logIn("staffer");
                ContentLiveWorld.Client first = live.logIn("first");
                ContentLiveWorld.Client second = live.logIn("second")) {
            live.ticks(2);
            staff.command("grouptp 124 652 5");
            ContentLiveWorld.waitFor(() -> first.text().contains(TOLD) && second.text().contains(TOLD), "both told");
            live.ticks(3);
            assertEquals(1, count(first.text()), "first told once");
            assertEquals(1, count(second.text()), "second told once");
        }
    }

    private static int count(String text) {
        return text.split(TOLD, -1).length - 1;
    }
}
