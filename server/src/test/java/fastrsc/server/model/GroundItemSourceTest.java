package fastrsc.server.model;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertNull;

import fastrsc.server.TestWorld;
import fastrsc.server.audit.AuditLog;
import fastrsc.server.model.player.Player;
import java.lang.ref.WeakReference;
import org.junit.jupiter.api.Test;

/**
 * An item a player dropped keeps the player while it is in the world and only its character's id once it has left: the
 * item, its removal event and the world's log of removals do not keep a logged-out player's state, and a take after the
 * logout is still the character's hand-over, unlinked to a save. Runs only with {@code -Dfastrsc.dataRoot}.
 */
class GroundItemSourceTest {

    @Test
    void a_logged_out_droppers_item_keeps_only_its_characters_id() throws Exception {
        GameWorld world = TestWorld.of("rsccoleslaw.conf");
        Player taker = TestWorld.player(world, "taker", 1, 693, 525);
        taker.databaseId = 7;
        Player dropper = TestWorld.player(world, "dropper", 2, 693, 525);
        dropper.databaseId = 42;
        GroundItem kept = world.left(world.dropItem(676, 1, false, dropper, 693, 525, false, 300), dropper, AuditLog.DROP);
        GroundItem gone = world.left(world.dropItem(676, 1, false, dropper, 693, 525, false, 300), dropper, AuditLog.DROP);
        world.unregisterItem(gone);
        java.util.List<Player[]> links = new java.util.ArrayList<>();
        world.link = (a, b) -> links.add(new Player[] {a, b});

        // GameServer.loggedOut.
        dropper.removed = true;
        dropper.source.gone();
        world.regions.remove(dropper);
        WeakReference<Player> ref = new WeakReference<>(dropper);
        dropper = null;
        for (int i = 0; i < 20 && ref.get() != null; i++) {
            System.gc();
        }
        assertNull(ref.get(), "the logged-out dropper is let go");

        world.took(taker, kept);
        assertEquals(0, links.size(), "a player gone is not linked");
        assertEquals(1, taker.handovers.size());
        assertEquals(42, taker.handovers.get(0).giver(), "the character's hand-over");
        assertEquals(7, taker.handovers.get(0).taker());
    }
}
