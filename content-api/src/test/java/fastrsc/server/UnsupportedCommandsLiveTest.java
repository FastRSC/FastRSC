package fastrsc.server;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertNotNull;

import java.nio.file.Path;
import java.util.Map;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

/**
 * The staff commands this server does not support, on a live Uranium world: each, sent by a player of the rank its plugin
 * blocks for, is answered one line, logged with the command and the player, and counted neither as a gap nor as a guard;
 * the player stays in. Runs only with {@code -Dfastrsc.dataRoot}.
 */
class UnsupportedCommandsLiveTest {

    private static final int ADMIN = 1;
    private static final int SUPER_MOD = 2;
    private static final int DEV = 5;
    private static final int USER = 10;
    private static final String REPLY = "That command is not supported on this server.";

    /** {@code ::droptest} as a developer (Development.java:42-44, :95-96), with the arguments upstream would simulate on. */
    @Test
    void aDevelopersDropTestIsAnsweredUnsupported(@TempDir Path dir) throws Exception {
        refused(dir, DEV, "droptest 477 10");
    }

    /** {@code ::simlogin} as a super moderator (SuperModerator.java:38-40, :79-80). */
    @Test
    void aSuperModeratorsSimLoginIsAnsweredUnsupported(@TempDir Path dir) throws Exception {
        refused(dir, SUPER_MOD, "simlogin someone 1.1.1.1");
    }

    /** {@code ::simregister} as a super moderator (SuperModerator.java:81-82). */
    @Test
    void aSuperModeratorsSimRegisterIsAnsweredUnsupported(@TempDir Path dir) throws Exception {
        refused(dir, SUPER_MOD, "simregister someone 1.1.1.1");
    }

    /** {@code ::resetevent} as an admin (Admins.java:88-90, :232-233): no hourly reset is started. */
    @Test
    void anAdminsResetEventIsAnsweredUnsupported(@TempDir Path dir) throws Exception {
        refused(dir, ADMIN, "resetevent 1 0");
    }

    /** A player below the rank is not blocked for, so the plugin's refusal is not theirs: nothing is said, as upstream. */
    @Test
    void aPlayerBelowTheRankIsToldNothing(@TempDir Path dir) throws Exception {
        try (ContentLiveWorld live = ContentLiveWorld.boot(dir, "uranium.conf", Map.of(), new ContentLiveWorld.Character("pleb", USER, 120, 648));
                ContentLiveWorld.Client client = live.logIn("pleb")) {
            live.ticks(2);
            client.command("droptest 477 10");
            client.command("resetevent 1 0");
            live.ticks(5);
            assertFalse(client.text().contains(REPLY), client.text());
            assertFalse(live.log().contains("unsupported command"), live.log());
        }
    }

    private static void refused(Path dir, int group, String command) throws Exception {
        String name = command.substring(0, command.indexOf(' '));
        try (ContentLiveWorld live = ContentLiveWorld.boot(dir, "uranium.conf", Map.of(), new ContentLiveWorld.Character("staffer", group, 120, 648));
                ContentLiveWorld.Client client = live.logIn("staffer")) {
            live.ticks(2);
            client.command(command);
            ContentLiveWorld.waitFor(() -> client.text().contains(REPLY), "::" + name + " answered:\n" + live.log());
            ContentLiveWorld.waitFor(() -> live.log().contains("unsupported command ::" + name + " of player staffer: refused"),
                    "the refusal logged:\n" + live.log());
            live.ticks(5);
            String text = client.text();
            assertEquals(text.indexOf(REPLY), text.lastIndexOf(REPLY), "answered once: " + text);
            assertNotNull(live.of("staffer", p -> p), "the player stays in");
            String log = live.log();
            assertFalse(log.contains("NOT BUILT"), log);
            assertFalse(log.contains("UNREACHABLE"), log);
            assertFalse(log.contains("exception in server tick"), log);
            long contained = live.<Long>call(w -> w.metrics.notBuiltCount() + w.metrics.unreachableCount());
            assertEquals(0L, contained, "counted neither as a gap nor as a guard");
            boolean reset = live.<Boolean>call(w -> w.events.tracked().stream().anyMatch(e -> e.name().contains("Hourly Scenery Reset")));
            assertFalse(reset, "no reset event queued");
        }
    }
}
