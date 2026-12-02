package fastrsc.content.plugins.authentic.commands;

import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertNotNull;
import static org.junit.jupiter.api.Assertions.assertNull;

import fastrsc.server.ContentLiveWorld;
import fastrsc.server.model.Regions;
import java.nio.file.Path;
import java.util.Map;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

/**
 * Staff commands' deliberate deviations (design §2, U78, U79). {@code ::becomenpc} reads the NPC's definition and makes no NPC,
 * where upstream's stays in the region at (0, 0) for good (PlayerModerator.java:1202, Npc.java:137). {@code ::shootme}
 * reads its damage and type from its second and third arguments and needs no NPC 11 near, where upstream reads the
 * third and fourth and refuses without one (Admins.java:2529-2554). {@code ::npcrangeevent} tests the shooter before it
 * reads it (:2581-2582). On a live Uranium world with its content and the test capability over sockets; runs only with
 * {@code -Dfastrsc.dataRoot}.
 */
class StaffCommandsLiveTest {

    /** The admin group (Player.isAdmin). */
    private static final int ADMIN = 1;
    /** {@code NpcId.MAN}. */
    private static final int MAN = 11;

    @Test
    void becomeNpcLeavesNoNpcBehind(@TempDir Path dir) throws Exception {
        try (ContentLiveWorld live = ContentLiveWorld.boot(dir, "uranium.conf", Map.of(),
                new ContentLiveWorld.Character("staffer", ADMIN, 120, 648));
                ContentLiveWorld.Client client = live.logIn("staffer")) {
            assertNull(live.call(world -> world.regions.firstNpc(Regions.regionOf(0, 0))), "no NPC at (0, 0) first");
            live.ticks(2);
            client.command("becomenpc " + MAN);
            ContentLiveWorld.waitFor(() -> client.text().contains("Transforming into"), "the morph");
            live.ticks(2);
            assertNull(live.call(world -> world.regions.firstNpc(Regions.regionOf(0, 0))), "no NPC left at (0, 0)");
            assertFalse(live.log().contains("content: plugin threw"), live.log());
        }
    }

    @Test
    void shootMeReadsItsOwnArguments(@TempDir Path dir) throws Exception {
        try (ContentLiveWorld live = ContentLiveWorld.boot(dir, "uranium.conf", Map.of(),
                new ContentLiveWorld.Character("staffer", ADMIN, 120, 648));
                ContentLiveWorld.Client client = live.logIn("staffer")) {
            assertNotNull(live.besideNpc("staffer", MAN), "a man with a free tile beside him");
            live.ticks(3);
            client.command("shootme " + MAN + " 2");
            ContentLiveWorld.waitFor(() -> client.text().contains("has shot you"), "the shot");
            live.ticks(3);
            assertFalse(live.log().contains("content: plugin threw"), live.log());
        }
    }

    @Test
    void npcRangeEventWithNoShooterSaysSo(@TempDir Path dir) throws Exception {
        try (ContentLiveWorld live = ContentLiveWorld.boot(dir, "uranium.conf", Map.of(),
                new ContentLiveWorld.Character("staffer", ADMIN, 120, 648));
                ContentLiveWorld.Client client = live.logIn("staffer")) {
            live.ticks(2);
            client.command("npcrangeevent 9999 " + MAN);
            ContentLiveWorld.waitFor(() -> client.text().contains("Unable to find the specified NPC"), "the refusal");
            assertFalse(live.log().contains("content: plugin threw"), live.log());
        }
    }
}
