package fastrsc.server;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertNull;
import static org.junit.jupiter.api.Assertions.assertTrue;

import fastrsc.server.model.player.Player;
import fastrsc.server.net.Frame;
import fastrsc.server.protocol.ClientProfile;
import java.nio.file.Path;
import java.util.Map;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

/**
 * The hide-status byte of a 38 to 69 client's privacy packet (Payload69Parser.java:485): stored in the cache unless it is
 * 2 (PlayerSettings.java:63-67, Player.java:582-584) and set again from there at each login (PlayerService.java:69). The
 * player logs in as the custom client and is given 69's profile on the game thread for the one packet, queued there as
 * the connection queues it. On a live world over sockets; runs only with {@code -Dfastrsc.dataRoot}.
 */
class HideStatusLiveTest {

    /** {@code PRIVACY_SETTINGS_CHANGED} on a 69 client. */
    private static final int PRIVACY_SETTINGS = 31;

    @Test
    void theHideStatusByteIsStoredAndSetAgainAtLogin(@TempDir Path dir) throws Exception {
        try (LiveWorld live = LiveWorld.boot(dir, "uranium.conf", Map.of(), new LiveWorld.Character("hider", 10, 120, 648))) {
            try (LiveWorld.Client client = live.logIn("hider")) {
                live.ticks(2);
                privacy(live, (byte) 1);
                assertEquals(Integer.valueOf(1), live.<Integer>of("hider", p -> p.privacy[4]));
                assertEquals((Object) 1, live.<Object>of("hider", p -> p.cache.get("setting_hide_online")));
                assertEquals((Object) false, live.<Object>of("hider", p -> p.cache.get("setting_hide_all_status")));
                // A value of 2 is the block-all flag alone: the stored value stays (PlayerSettings.java:64-66).
                privacy(live, (byte) 2);
                assertEquals(Integer.valueOf(2), live.<Integer>of("hider", p -> p.privacy[4]));
                assertEquals((Object) 1, live.<Object>of("hider", p -> p.cache.get("setting_hide_online")));
                assertEquals((Object) true, live.<Object>of("hider", p -> p.cache.get("setting_hide_all_status")));
                // A logout is refused for the first seconds after a login (Player.java:818): asked until it is taken.
                for (int i = 0; i < 20 && live.online("hider") != null; i++) {
                    client.send(102);
                    live.ticks(3);
                }
                assertNull(live.online("hider"), "logged out:\n" + live.log());
            }
            live.ticks(3);
            try (LiveWorld.Client again = live.logIn("hider")) {
                live.ticks(2);
                assertTrue(!again.closed(), "the login stands");
                // The login sets the stored 1, which is not block-all, so the flag is cleared (PlayerSettings.java:50-55).
                assertEquals(Integer.valueOf(1), live.<Integer>of("hider", p -> p.privacy[4]));
                assertEquals((Object) 1, live.<Object>of("hider", p -> p.cache.get("setting_hide_online")));
                assertEquals((Object) false, live.<Object>of("hider", p -> p.cache.get("setting_hide_all_status")));
            }
            String log = live.log();
            assertTrue(!log.contains("exception in server tick") && !log.contains("Exception during"), log);
            assertTrue(!log.contains("NOT BUILT, contained: "), log);
        }
    }

    /** A 69 client's privacy packet: hide status, block chat, block private, block trade, and a byte it ignores. */
    private static void privacy(LiveWorld live, byte hideStatus) throws Exception {
        ClientProfile custom = live.of("hider", p -> {
            ClientProfile was = p.profile;
            p.profile = ClientProfile.of(69, ClientProfile.LoginLimits.NONE, false);
            p.incoming.add(new Frame(PRIVACY_SETTINGS, new byte[] {hideStatus, 0, 0, 0, 0}, 6, true));
            return was;
        });
        LiveWorld.waitFor(() -> live.of("hider", p -> p.incoming.isEmpty()), "the packet handled");
        live.of("hider", (Player p) -> p.profile = custom);
    }
}
