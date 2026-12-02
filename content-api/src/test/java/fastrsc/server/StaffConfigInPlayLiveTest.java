package fastrsc.server;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertTrue;

import fastrsc.server.protocol.ChatCipher;
import java.nio.file.Path;
import java.util.Map;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

/**
 * Staff commands that set a config field in play (Moderator.java:162-222, Admins.java:367-427) on a live Uranium world,
 * over sockets: the engine's readers see the value from their next read, as upstream's readers of its one mutable
 * config do. Runs only with {@code -Dfastrsc.dataRoot}.
 */
class StaffConfigInPlayLiveTest {

    private static final int ADMIN = 1;
    private static final int USER = 10;
    private static final String BABY_MODE = "New accounts are not allowed to speak until they've reached 100 total level during this time.";

    /**
     * {@code ::babymode 100} (Moderator.java:179-222), then a new account's public chat line is answered with baby mode's
     * two lines (ChatHandler.java:38-43), which it was not before.
     */
    @Test
    void babyModeSetInPlayRefusesANewAccountsChat(@TempDir Path dir) throws Exception {
        try (ContentLiveWorld live = ContentLiveWorld.boot(dir, "uranium.conf", Map.of(), new ContentLiveWorld.Character("staffer", ADMIN, 120, 648),
                        new ContentLiveWorld.Character("newbie", USER, 121, 648));
                ContentLiveWorld.Client staffer = live.logIn("staffer");
                ContentLiveWorld.Client newbie = live.logIn("newbie")) {
            live.ticks(2);
            assertTrue(live.of("newbie", p -> p.totalLevel()) < 100, "a new account's total level");
            newbie.send(216, ChatCipher.encode("hello"));
            live.ticks(3);
            assertTrue(!newbie.text().contains("New accounts are not allowed to speak"), "the conf's baby mode is off");
            staffer.command("babymode 100");
            ContentLiveWorld.waitFor(() -> staffer.text().contains("Set Baby Mode threshold to at least 100 total level."), "the command's answer");
            newbie.send(216, ChatCipher.encode("hello"));
            ContentLiveWorld.waitFor(() -> newbie.text().contains(BABY_MODE), "baby mode's answer to the chat line");
            assertTrue(newbie.text().contains("Sorry, but someone we banned for breaking our rules is actively throwing a tantrum right now."));
        }
    }

    /**
     * {@code ::smppi 1} (Admins.java:367-377), then a second login from a host that has one player on is answered 6, the
     * address in use (LoginRequest.java:248-252).
     */
    @Test
    void theMaxPlayersPerIpSetInPlayRefusesAHostsSecondLogin(@TempDir Path dir) throws Exception {
        try (ContentLiveWorld live = ContentLiveWorld.boot(dir, "uranium.conf", Map.of(), new ContentLiveWorld.Character("staffer", ADMIN, 120, 648),
                        new ContentLiveWorld.Character("first", USER, 121, 648), new ContentLiveWorld.Character("second", USER, 122, 648));
                ContentLiveWorld.Client staffer = live.logIn("staffer")) {
            live.ticks(2);
            assertTrue(live.call(world -> world.config.game().maxPlayersPerIp()) > 1, "the conf allows a host two players");
            staffer.command("smppi 1");
            ContentLiveWorld.waitFor(() -> staffer.text().contains("set player.getConfig().MAX_PLAYERS_PER_IP to 1"), "the command's answer");
            try (ContentLiveWorld.Client first = live.logInFrom("first", "127.0.0.2")) {
                live.ticks(2);
                assertTrue(first.text().contains("Welcome"), "the host's first player is in");
                assertEquals(6, live.loginAnswerFrom("second", "127.0.0.2"), "the address is in use");
            }
        }
    }
}
