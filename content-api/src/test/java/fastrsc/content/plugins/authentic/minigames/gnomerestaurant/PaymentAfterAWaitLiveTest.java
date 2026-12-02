package fastrsc.content.plugins.authentic.minigames.gnomerestaurant;

import static org.junit.jupiter.api.Assertions.assertEquals;

import fastrsc.server.ContentLiveWorld;
import java.nio.ByteBuffer;
import java.nio.file.Path;
import java.util.Map;
import java.util.TreeMap;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

/**
 * A plugin that waits between its start and the removal of what it takes leaves the player another plugin's turn
 * meanwhile: one dispatched in the same tick, before the first had made its owner busy (ScriptContext.java:397-409),
 * runs beside it. Pulling a swamp toad's legs waits three ticks, then takes the toad without looking and gives the legs
 * (SwampToads.java:25-31); a drop of the toad sent in the same tick drops it during the wait, and upstream gives the legs
 * for nothing. Here a removal after a wait that finds nothing ends the plugin, a deliberate deviation (design §2, U179).
 * On a live Uranium world over sockets; runs only with {@code -Dfastrsc.dataRoot}.
 */
class PaymentAfterAWaitLiveTest {

    private static final int SWAMP_TOAD = 895;
    private static final int TOAD_LEGS = 896;

    private static Map<Integer, Integer> held(ContentLiveWorld live, String name) throws Exception {
        return live.of(name, p -> {
            Map<Integer, Integer> out = new TreeMap<>();
            for (fastrsc.server.model.player.Item i : p.inventory) {
                out.merge(i.id, i.amount, Integer::sum);
            }
            return out;
        });
    }

    private static int onTheGround(ContentLiveWorld live, int id) throws Exception {
        return live.call(world -> {
            int[] n = new int[1];
            world.ground.forEachTile((tile, items) -> {
                for (var g : items) {
                    if (g.id == id) {
                        n[0]++;
                    }
                }
            });
            return n[0];
        });
    }

    @Test
    void aToadDroppedWhileItsLegsArePulledGivesNoLegs(@TempDir Path dir) throws Exception {
        try (ContentLiveWorld live = ContentLiveWorld.boot(dir, "uranium.conf", Map.of(), new ContentLiveWorld.Character("puller", 10, 120, 648));
                ContentLiveWorld.Client client = live.logIn("puller")) {
            live.of("puller", p -> {
                p.inventory.clear();
                p.inventory.add(new fastrsc.server.model.player.Item(SWAMP_TOAD, 1, false, false));
                return null;
            });
            live.ticks(3);
            // The swamp's own toads lie about the world too.
            int before = onTheGround(live, SWAMP_TOAD);
            // One tick: the toad's option (slot 0, its first command), then a drop of it.
            client.send(90, ByteBuffer.allocate(7).putShort((short) 0).putInt(1).put((byte) 0).array());
            client.send(246, ByteBuffer.allocate(4).putShort((short) 0).putShort((short) 0).array());
            ContentLiveWorld.waitFor(() -> client.text().contains("poor toad"), "the plugin past its wait");
            live.ticks(3);
            assertEquals(Map.of(), held(live, "puller"), "no legs: the toad was dropped");
            assertEquals(before + 1, onTheGround(live, SWAMP_TOAD), "the toad on the ground");
        }
    }
}
