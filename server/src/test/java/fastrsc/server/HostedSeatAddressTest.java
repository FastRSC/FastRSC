package fastrsc.server;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertTrue;

import fastrsc.server.model.player.Player;
import fastrsc.server.net.EngineLinks;
import fastrsc.server.protocol.HostedGenerator;
import java.nio.file.Path;
import java.util.List;
import java.util.Map;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

/**
 * A hosted seat's address (docs/hosted-engine.md §4): a seat logs in under {@code public_clients_only}, its token and not
 * its address opening it; it logs in from its OPEN's address, else from the one its wanted bot carries, its user's as
 * the website recorded it, else from 0.0.0.0, which names no host; an address that is not public is recorded nowhere, a
 * public one as any login's; and an admin's seat makes no admin host of its address.
 * A deliberate deviation (design §2, D-hosted-engine). Needs {@code -Dfastrsc.dataRoot}.
 */
class HostedSeatAddressTest {

    private static final long SEED = 11;
    /** A public address of the user's, as the website recorded it. */
    private static final String HOME = "5.6.7.8";

    private static Player player(SteppedWorld w, String name) {
        return w.server.world().onlinePlayer.apply(fastrsc.server.login.Logins.usernameToHash(name));
    }

    @Test
    void underPublicClientsOnlyEverySeatLogsInFromItsUsersAddressOrNone(@TempDir Path dir) throws Exception {
        String none = "noaddress";
        String given = "givenaddr";
        String wanted = "wantedaddr";
        try (SteppedWorld w = SteppedWorld.boot(dir, SEED, Map.of("public_clients_only", "true", "max_players_per_ip", "1"),
                List.of(new SteppedWorld.Character(none, 120, 648), new SteppedWorld.Character(given, 121, 648),
                        new SteppedWorld.Character(wanted, 122, 648)))) {
            try (java.sql.Connection c = java.sql.DriverManager.getConnection(w.database.url(), w.database.user(), w.database.password());
                    java.sql.PreparedStatement p = c.prepareStatement("UPDATE users SET rank = 1 WHERE id = (SELECT user_id FROM accounts WHERE lower(username) = ?)")) {
                p.setString(1, none);
                assertEquals(1, p.executeUpdate(), "an admin's character");
            }
            EngineLinks links = w.server.engineLinksForTest();
            int world = links.worldNumbers().getFirst();
            links.want(world, List.of(new EngineLinks.Wanted(1, "u1", wanted, SteppedWorld.token(wanted), "00".repeat(32), "{}",
                    new long[0], HOME)));
            w.login(none, true);
            w.login(given, true, HostedGenerator.ALL, HOME);
            w.login(wanted, true);
            w.loginAll(20);
            assertTrue(w.online().values().containsAll(List.of(none, given, wanted)),
                    "every seat logs in under public_clients_only: " + w.controls());
            assertEquals("0.0.0.0", w.call(() -> player(w, none).loginIp), "a seat of no known address logs in from none");
            assertEquals(HOME, w.call(() -> player(w, given).loginIp), "a seat logs in from its OPEN's address");
            assertEquals(HOME, w.call(() -> player(w, wanted).loginIp), "a seat logs in from its wanted bot's address");
            assertTrue(w.call(() -> player(w, none).operatorLocal), "its address, not public, recorded nowhere");
            assertFalse(w.call(() -> player(w, wanted).operatorLocal), "a public one recorded as any login's");
            assertFalse(w.call(() -> w.server.filterForTest().isHostAdmin("0.0.0.0")), "an admin's seat makes no admin host");
        }
    }
}
