package fastrsc.server;

import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertNotNull;
import static org.junit.jupiter.api.Assertions.assertTrue;

import fastrsc.server.model.GroundItem;
import fastrsc.server.model.player.Item;
import fastrsc.server.model.player.Player;
import java.nio.ByteBuffer;
import java.nio.file.Path;
import java.util.Map;
import org.junit.jupiter.api.Tag;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

/**
 * The Ring of Avarice worn while ranging on a live Cabbage world, over a socket: an arrow that would drop at the
 * target goes onto the stack the archer carries instead (RangeUtils.java:185-205, DropTable.java:241-264). Runs only with
 * {@code -Dfastrsc.dataRoot}.
 */
@Tag("cabbage")
class RingOfAvariceLiveTest {

    private static final int USER = 10;
    private static final int MAN = 3;
    private static final int SHORTBOW = 189;
    private static final int BRONZE_ARROWS = 11;
    private static final int RING_OF_AVARICE = 1319;
    private static final int AMMO_SLOT = 12;
    private static final int NPC_ATTACK = 190;

    @Test
    void anArrowThatWouldDropGoesOntoTheCarriedStack(@TempDir Path dir) throws Exception {
        try (ContentLiveWorld live = ContentLiveWorld.boot(dir, "rsccabbage.conf", Map.of(), new ContentLiveWorld.Character("archer", USER, 120, 648));
                ContentLiveWorld.Client client = live.logIn("archer")) {
            live.ticks(2);
            live.call(world -> {
                Player p = world.onlinePlayer.apply(fastrsc.server.login.Logins.usernameToHash("archer"));
                var defs = world.image.definitions();
                p.equipment[defs.item(SHORTBOW).wornItemIndex()] = new Item(SHORTBOW, 1, false, true);
                p.equipment[defs.item(RING_OF_AVARICE).wornItemIndex()] = new Item(RING_OF_AVARICE, 1, false, true);
                p.equipment[AMMO_SLOT] = new Item(BRONZE_ARROWS, 100, false, true);
                p.inventory.add(new Item(BRONZE_ARROWS, 50, false, false));
                return true;
            });
            int[] man = live.besideNpc("archer", MAN);
            assertNotNull(man, "a man to shoot at");
            live.ticks(2);
            client.send(NPC_ATTACK, ByteBuffer.allocate(2).putShort((short) man[0]).array());
            ContentLiveWorld.waitFor(() -> live.of("archer", p -> carried(p)) > 50, "an arrow returned to the carried stack:\n" + live.log());
            int quiver = live.of("archer", p -> p.equipment[AMMO_SLOT] == null ? 0 : p.equipment[AMMO_SLOT].amount);
            int carried = live.of("archer", RingOfAvariceLiveTest::carried);
            assertTrue(quiver < 100, "shots were taken from the quiver: " + quiver);
            assertTrue(quiver + carried <= 150, "no arrow made: " + quiver + " + " + carried);
            long hash = fastrsc.server.login.Logins.usernameToHash("archer");
            boolean dropped = live.call(world -> {
                boolean[] any = {false};
                world.ground.forEachTile((tile, list) -> {
                    for (GroundItem g : list) {
                        any[0] |= g.id == BRONZE_ARROWS && g.owner == hash;
                    }
                });
                return any[0];
            });
            // One shot in seven loses its arrow outright (Formulae.loseArrow); none lies on the ground.
            assertFalse(dropped, "no arrow of the archer's on the ground");
            assertFalse(live.log().contains("NOT BUILT"), live.log());
        }
    }

    private static int carried(Player p) {
        int n = 0;
        for (Item i : p.inventory) {
            if (i.id == BRONZE_ARROWS) {
                n += i.amount;
            }
        }
        return n;
    }
}
