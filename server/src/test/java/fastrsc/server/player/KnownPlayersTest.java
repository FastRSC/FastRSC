package fastrsc.server.player;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertTrue;

import fastrsc.server.model.player.Player;
import fastrsc.server.protocol.Inbound;
import org.junit.jupiter.api.Test;

/**
 * A client's KNOWN_PLAYERS (KnownPlayersHandler.java:10-16), two deliberate deviations (design §2, U55, U86): the server indices it
 * lists are what the known-player bit tests (GameStateUpdater.java:441-443, Player.java:4096-4103), where upstream stores
 * each entry's appearance id (KnownPlayersHandler.java:13); and a list past the 500 kept is cut there, where upstream's
 * array overruns and the sender is logged out.
 */
class KnownPlayersTest {

    private static Inbound.KnownPlayers known(int count, int indexBase, int appearanceBase) {
        int[] indices = new int[count];
        int[] appearances = new int[count];
        for (int i = 0; i < count; i++) {
            indices[i] = indexBase + i;
            appearances[i] = appearanceBase + i;
        }
        return new Inbound.KnownPlayers(Inbound.Op.KNOWN_PLAYERS, count, indices, appearances);
    }

    @Test
    void theListedIndicesAreKnown() {
        Player p = new Player("viewer", 1, 18, 0);
        Packets.knownPlayers(p, known(2, 40, 7));
        assertTrue(p.knownPlayer(40));
        assertTrue(p.knownPlayer(41));
        assertFalse(p.knownPlayer(7), "an appearance id is not an index");
        assertFalse(p.knownPlayer(8));
    }

    @Test
    void aListPast500IsCutThere() {
        Player p = new Player("viewer", 1, 18, 0);
        Packets.knownPlayers(p, known(600, 0, 1000));
        assertEquals(500, p.knownPlayersCount);
        assertTrue(p.knownPlayer(499));
        assertFalse(p.knownPlayer(500));
    }
}
