package fastrsc.server.net;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertTrue;

import fastrsc.server.TestWorld;
import fastrsc.server.model.GameWorld;
import org.junit.jupiter.api.Test;

/**
 * A host's login reads in a second, held to {@code login_reads_per_second} or twice {@code max_logins_per_second}: a
 * deliberate deviation (design §2, D-login-read-rate). Runs only with {@code -Dfastrsc.dataRoot}.
 */
class LoginReadRateTest {

    @Test
    void a_hosts_reads_past_the_rate_are_refused_its_network_counted_once() throws Exception {
        GameWorld world = TestWorld.of("uranium.conf");
        long[] now = {0};
        PacketFilter f = new PacketFilter(world.config, () -> now[0], () -> now[0], line -> {});
        f.loginReadsPerSecond = 1;
        int limit = Math.max(1, 2 * world.config.game().maxLoginsPerSecond());
        for (int i = 0; i < limit; i++) {
            assertTrue(f.loginReadAllowed("2001:db8:1:2:0:0:0:" + i));
        }
        assertFalse(f.loginReadAllowed("2001:db8:1:2:ffff:0:0:1"), "the /64's reads are one host's");
        assertTrue(f.loginReadAllowed("2001:db8:1:3:0:0:0:1"), "another /64");
        assertTrue(f.loginReadAllowed("127.0.0.1"), "never 127.0.0.1");
        now[0] += 1_000;
        assertTrue(f.loginReadAllowed("2001:db8:1:2:0:0:0:1"), "a second later");
        assertEquals("10.1.2.3", PacketFilter.network("10.1.2.3"));
    }
}
