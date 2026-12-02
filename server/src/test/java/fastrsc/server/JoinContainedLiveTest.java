package fastrsc.server;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertNotNull;
import static org.junit.jupiter.api.Assertions.assertNull;
import static org.junit.jupiter.api.Assertions.assertTrue;

import java.net.Socket;
import java.nio.file.Path;
import java.util.Map;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

/**
 * A login whose character the load or its join cannot read is that login's alone ({@code Logins.load}): its reads are made
 * before the answer goes, and one that throws refuses it, the tick running through and whoever is in staying in. Upstream
 * answers the success, then throws on the login thread or in the join, where it leaves the joiner half logged in, a
 * deliberate deviation (design §2, D-unloadable-character-refused).
 * Runs only with {@code -Dfastrsc.dataRoot}.
 */
@SuppressWarnings("try")
class JoinContainedLiveTest {

    private static final int USER = 10;

    /**
     * {@code openpk_points} stored as a String: the join reads it with {@code Cache.getLong}, which throws for a value
     * that is not a Long (ActionSender.java:2116, Cache.java:154-156).
     */
    @Test
    void aJoinThatThrowsClosesThatSessionAndTheTickRunsOn(@TempDir Path dir) throws Exception {
        try (LiveWorld live = LiveWorld.boot(dir, "uranium.conf", Map.of(), new LiveWorld.Character("bystander", USER, 120, 648),
                new LiveWorld.Character("broken", USER, 121, 648)); LiveWorld.Client bystander = live.logIn("bystander")) {
            try (LiveWorld.Client first = live.logIn("broken")) {
                live.of("broken", p -> p.cache.put("openpk_points", "many"));
                // A logout is refused for the first seconds after a login (Player.java:818): asked until it is taken.
                for (int i = 0; i < 20 && live.online("broken") != null; i++) {
                    first.send(102);
                    live.ticks(3);
                }
                assertNull(live.online("broken"), "logged out:\n" + live.log());
            }
            live.ticks(3);
            try (Socket again = refused(live, "broken")) {
                LiveWorld.waitFor(() -> live.log().contains("ALERT could not load broken, its login refused"), "the refusal logged");
                assertEquals(1, live.log().split("login name=broken ip=", -1).length - 1, "the second login published nothing");
                long sent = bystander.text().length();
                live.ticks(5);
                String log = live.log();
                assertTrue(!log.contains("exception in server tick"), "no tick failed:\n" + log);
                assertNotNull(live.online("bystander"), "the bystander stays in");
                assertNull(live.online("broken"), "the joiner is out");
                assertTrue(bystander.text().length() > sent, "the bystander goes on being sent its ticks");
            }
        }
    }

    /**
     * A refusal of the port in a join: experience elixirs, which the login's timer packet needs (ActionSender.java:2127).
     * A live boot refuses the key ({@code UnsupportedSettings}); a world booted past that check reaches the guard behind it.
     */
    @Test
    void aRefusalInAJoinIsContainedAsThatPlayers(@TempDir Path dir) throws Exception {
        try (LiveWorld live = LiveWorld.boot(dir, "uranium.conf", Map.of("want_experience_elixirs", "true"),
                new LiveWorld.Character("drinker", USER, 120, 648)); Socket client = refused(live, "drinker")) {
            LiveWorld.waitFor(() -> live.log().contains("UNREACHABLE, contained: its login of player drinker failed: unreachable: want_experience_elixirs"),
                    "the refusal contained with the player and the login");
            live.ticks(3);
            String log = live.log();
            assertTrue(!log.contains("exception in server tick"), "no tick failed:\n" + log);
            assertNull(live.online("drinker"), "the joiner is out");
        }
    }

    /** A login refused as a database failure is ({@code LOGIN_UNSUCCESSFUL}, 0), its connection then closed. */
    private static Socket refused(LiveWorld live, String name) throws Exception {
        Socket s = live.connect();
        s.getOutputStream().write(live.loginFrame(name));
        s.getOutputStream().flush();
        s.setSoTimeout(10_000);
        assertEquals(0, s.getInputStream().read(), name + " refused");
        assertEquals(-1, s.getInputStream().read(), name + "'s connection closed");
        return s;
    }
}
