package fastrsc.server.persist;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertNull;

import fastrsc.server.model.player.Player;
import org.junit.jupiter.api.Test;

/**
 * Which unregister request's end a session's login history row takes: the one the logout phase takes, never one it
 * refused, and a fight's wait forcing the logout keeps the end of the request that waited, but against a ban, a kick or
 * another world's claim.
 */
class LogoutEndTest {

    @Test
    void a_taken_requests_end_stands_and_a_refused_ones_goes() {
        Player p = new Player("Alice", 1, 18, 14);
        p.unregister(Player.Force.WAIT_UNTIL_COMBAT_ENDS, LoginHistory.End.CONNECTION_LOST, null);
        p.unregisterRequested = false;
        p.requestTaken();
        assertEquals(LoginHistory.End.CONNECTION_LOST, p.logoutEnd, "the wait took it");

        p.unregister(Player.Force.FAIL_IN_COMBAT, LoginHistory.End.LOGOUT, null);
        p.unregisterRequested = false;
        p.requestRefused();
        assertEquals(LoginHistory.End.CONNECTION_LOST, p.logoutEnd, "a logout refused in the fight changes nothing");

        p.unregister(Player.Force.WAIT_UNTIL_COMBAT_ENDS, LoginHistory.End.CLIENT_TIMEOUT, null);
        p.unregisterRequested = false;
        p.requestTaken();
        assertEquals(LoginHistory.End.CONNECTION_LOST, p.logoutEnd, "a time-out while the lost connection waits out the fight");

        p.unregister(Player.Force.FORCED);
        p.unregisterRequested = false;
        p.requestTaken();
        assertEquals(LoginHistory.End.CONNECTION_LOST, p.logoutEnd, "the wait's end forcing it keeps the end");

        p.unregister(Player.Force.FORCED, LoginHistory.End.BANNED, null);
        p.unregisterRequested = false;
        p.requestTaken();
        assertEquals(LoginHistory.End.BANNED, p.logoutEnd, "a ban during the wait ends it as a ban");

        Player q = new Player("Bob", 2, 18, 14);
        q.unregister(Player.Force.FORCED, LoginHistory.End.KICKED, "You have been kicked by Mod");
        q.unregister(Player.Force.FORCED, LoginHistory.End.BANNED, null);
        q.unregisterRequested = false;
        q.requestTaken();
        assertEquals(LoginHistory.End.KICKED, q.logoutEnd, "one request at a time: the second is not taken");
        assertEquals("You have been kicked by Mod", q.logoutDetail);
        assertNull(new Player("Carol", 3, 18, 14).logoutEnd);
    }
}
