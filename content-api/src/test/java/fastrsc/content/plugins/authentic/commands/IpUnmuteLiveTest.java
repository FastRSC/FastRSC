package fastrsc.content.plugins.authentic.commands;

import static org.junit.jupiter.api.Assertions.assertEquals;

import fastrsc.server.ContentLiveWorld;
import fastrsc.server.login.Logins;
import java.nio.file.Path;
import java.util.Map;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

/**
 * {@code ::ipmute <ip> 0} lifts the mutes of the players on that IP alone, a deliberate deviation (design §2, U109):
 * upstream lifts the mute of every player of the world (SuperModerator.java:666-668). Every client here connects from
 * 127.0.0.1, so one player's address is set on the game thread. On a live Uranium world with its content over sockets;
 * runs only with {@code -Dfastrsc.dataRoot}.
 */
class IpUnmuteLiveTest {

    /** The admin group (Player.isAdmin). */
    private static final int ADMIN = 1;
    private static final int USER = 10;
    private static final String IP = "10.1.2.9";

    @Test
    void anIpUnmuteLiftsThatIpsMutesAlone(@TempDir Path dir) throws Exception {
        try (ContentLiveWorld live = ContentLiveWorld.boot(dir, "uranium.conf", Map.of(),
                new ContentLiveWorld.Character("staffer", ADMIN, 120, 648), new ContentLiveWorld.Character("onip", USER, 121, 648),
                new ContentLiveWorld.Character("elsewhere", USER, 120, 649));
                ContentLiveWorld.Client staff = live.logIn("staffer")) {
            live.logIn("onip");
            live.logIn("elsewhere");
            live.ticks(2);
            live.call(world -> {
                var muted = world.onlinePlayer.apply(Logins.usernameToHash("onip"));
                muted.loginIp = IP;
                muted.flags = muted.flags.with(fastrsc.server.persist.CharacterStore.Flag.MUTE_EXPIRES, -1L);
                var other = world.onlinePlayer.apply(Logins.usernameToHash("elsewhere"));
                other.flags = other.flags.with(fastrsc.server.persist.CharacterStore.Flag.MUTE_EXPIRES, -1L);
                return null;
            });
            staff.command("ipmute " + IP + " 0");
            ContentLiveWorld.waitFor(() -> staff.text().contains("IP " + IP + " has been unmuted"), "the unmute");
            assertEquals(0L, (long) live.<Long>of("onip", p -> p.flags.muteExpires()), "the IP's player unmuted");
            assertEquals(-1L, (long) live.<Long>of("elsewhere", p -> p.flags.muteExpires()), "another player still muted");
        }
    }
}
