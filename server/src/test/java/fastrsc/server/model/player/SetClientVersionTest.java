package fastrsc.server.model.player;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;

import fastrsc.server.protocol.ClientProfile;
import org.junit.jupiter.api.Test;

/**
 * A deliberate deviation (design §2, U116): {@code ::setversion} takes any version from 15 to 92
 * (RegularPlayer.java:1276-1302), and upstream serves one of no family as the custom client (Player.java:2485-2513).
 * fastrsc refuses it and the client keeps the protocol it logged in with.
 */
class SetClientVersionTest {

    @Test
    void a_version_of_no_family_is_refused_and_the_login_protocol_kept() {
        Player p = new Player("retro", 1L, 18, 14);
        p.clientVersion = 69;
        p.profile = ClientProfile.of(69, ClientProfile.LoginLimits.NONE, false);
        for (int version : new int[] {15, 37, 41, 50, 61, 68, 70, 75, 92}) {
            assertFalse(p.setClientVersion(null, version), "version " + version);
            assertEquals(69, p.clientVersion);
            assertEquals(ClientProfile.Family.R69, p.profile.family());
            assertEquals(69, p.profile.version());
        }
    }
}
