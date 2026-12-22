package fastrsc.content.plugins.authentic.misc;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertTrue;

import fastrsc.server.ContentLiveWorld;
import java.nio.ByteBuffer;
import java.nio.file.Path;
import java.util.Map;
import java.util.TreeMap;
import org.junit.jupiter.api.Tag;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

/**
 * A Halloween cracker is taken before the pull's two waits, and each player's share goes to them after. When the
 * partner has left the world by then, the cracker goes back to the puller, a deliberate deviation (design §2, U180).
 * On a live Cabbage world over sockets; needs {@code -Dfastrsc.dataRoot}.
 */
@Tag("cabbage")
class CrackerPartnerLeavesLiveTest {

    private static final int HALLOWEEN_CRACKER = 1330;

    private static Map<Integer, Integer> held(ContentLiveWorld live, String name) throws Exception {
        return live.of(name, p -> {
            Map<Integer, Integer> out = new TreeMap<>();
            for (fastrsc.server.model.player.Item i : p.inventory) {
                out.merge(i.id, i.amount, Integer::sum);
            }
            return out;
        });
    }

    /** The world's ground items of {@code id}: the test client cannot receive a custom item, which drops at the player's feet. */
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
    void aPartnerWhoLeavesInThePullLeavesThePullerTheCracker(@TempDir Path dir) throws Exception {
        try (ContentLiveWorld live = ContentLiveWorld.boot(dir, "rsccabbage.conf", ContentLiveWorld.QUICK_CABBAGE,
                    new ContentLiveWorld.Character("puller", 10, 120, 648), new ContentLiveWorld.Character("partner", 10, 121, 648));
                ContentLiveWorld.Client puller = live.logIn("puller");
                ContentLiveWorld.Client partner = live.logInFrom("partner", "127.0.0.2")) {
            live.of("puller", p -> {
                p.inventory.clear();
                p.inventory.add(new fastrsc.server.model.player.Item(HALLOWEEN_CRACKER, 1, false, false));
                return null;
            });
            int index = live.of("partner", p -> p.index);
            // A logout waits ten seconds from the last fight (Player.java:832-833), which the world's start counts as.
            live.ticks(20);
            // The use and the logout sent while the game thread waits, so both are handled at the same tick, the puller's
            // first by PID order: the cracker is taken, and the partner leaves before the pull's second wait ends,
            // whatever the test thread's latency.
            live.call(w -> {
                try {
                    puller.send(113, ByteBuffer.allocate(4).putShort((short) index).putShort((short) 0).array());
                    partner.send(102);
                } catch (java.io.IOException e) {
                    throw new java.io.UncheckedIOException(e);
                }
                return null;
            });
            ContentLiveWorld.waitFor(() -> !held(live, "puller").containsKey(HALLOWEEN_CRACKER), "the cracker taken");
            ContentLiveWorld.waitFor(() -> puller.text().contains("You pull the cracker with"), "the pull");
            live.ticks(4);
            boolean gone = live.call(w -> w.onlinePlayer.apply(fastrsc.server.login.Logins.usernameToHash("partner")) == null);
            assertTrue(gone, "the partner gone");
            int cracker = held(live, "puller").getOrDefault(HALLOWEEN_CRACKER, 0) + onTheGround(live, HALLOWEEN_CRACKER);
            assertEquals(1, cracker, "the cracker back " + held(live, "puller"));
        }
    }
}
