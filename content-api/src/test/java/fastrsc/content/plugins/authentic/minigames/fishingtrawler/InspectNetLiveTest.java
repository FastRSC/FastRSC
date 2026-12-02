package fastrsc.content.plugins.authentic.minigames.fishingtrawler;

import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertNotNull;
import static org.junit.jupiter.api.Assertions.assertTrue;

import fastrsc.content.api.content.minigame.fishingtrawler.FishingTrawler;
import fastrsc.server.ContentLiveWorld;
import fastrsc.server.login.Logins;
import fastrsc.world.spawn.SceneryLoc;
import java.nio.ByteBuffer;
import java.nio.file.Path;
import java.util.Map;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

/**
 * The trawler's torn net is mended with a rope, checked before the attempt's wait and taken after it; upstream mends the
 * net whether the removal took the rope or not (InspectNet.java:28-40), and a mended net lets the catch grow
 * (FishingTrawler.java:276-277). Here a rope gone by the end of the attempt mends nothing,
 * a deliberate deviation (design §2, U182).
 * The rope is taken from the pack on the game thread during the attempt's wait, as a death or another plugin would. On a
 * live Uranium world over sockets, on the east boat; runs only with {@code -Dfastrsc.dataRoot}.
 */
class InspectNetLiveTest {

    private static final int ROPE = 237;
    private static final int[] NETS = {1101, 1102};
    /** Attempts until the even roll of the mend (InspectNet.java:36), each one in two. */
    private static final int ATTEMPTS = 10;

    private static int count(String text, String line) {
        int n = 0;
        for (int at = text.indexOf(line); at >= 0; at = text.indexOf(line, at + 1)) {
            n++;
        }
        return n;
    }

    private static boolean ropeHeld(ContentLiveWorld live) throws Exception {
        return live.of("fisher", p -> p.inventory.stream().anyMatch(i -> i.id == ROPE));
    }

    private static boolean netBroken(ContentLiveWorld live) throws Exception {
        return live.content(w -> w.getFishingTrawler(FishingTrawler.TrawlerBoat.EAST).isNetBroken());
    }

    /** The fisher aboard the east boat with a rope, its net torn, beside the net: the net's tile. */
    private static int[] aboard(ContentLiveWorld live) throws Exception {
        live.of("fisher", p -> {
            p.inventory.clear();
            p.inventory.add(new fastrsc.server.model.player.Item(ROPE, 1, false, false));
            return null;
        });
        live.content(w -> {
            FishingTrawler t = w.getFishingTrawler(FishingTrawler.TrawlerBoat.EAST);
            t.addPlayer(w.getPlayer(Logins.usernameToHash("fisher")));
            t.setNetBroken(true);
            return null;
        });
        live.ticks(3);
        int[] net = live.call(world -> {
            for (SceneryLoc o : world.image.spawns().scenery()) {
                boolean aNet = o.id() == NETS[0] || o.id() == NETS[1];
                if (aNet && o.x() >= 269 && o.x() <= 279 && o.y() >= 739 && o.y() <= 745) {
                    return new int[] {o.x(), o.y()};
                }
            }
            return null;
        });
        assertNotNull(net, "the east boat's net");
        assertNotNull(live.besideTile("fisher", net[0], net[1]), "a free tile beside the net");
        live.ticks(2);
        return net;
    }

    /** The net inspected, the boat bailed first so that it stays afloat however many attempts it takes. */
    private static void inspect(ContentLiveWorld live, ContentLiveWorld.Client client, int[] net) throws Exception {
        live.content(w -> {
            w.getFishingTrawler(FishingTrawler.TrawlerBoat.EAST).setWaterLevel(0);
            return null;
        });
        int before = count(client.text(), "you attempt to fix it with your rope");
        client.send(136, ByteBuffer.allocate(4).putShort((short) net[0]).putShort((short) net[1]).array());
        ContentLiveWorld.waitFor(() -> count(client.text(), "you attempt to fix it with your rope") > before, "the attempt");
    }

    @Test
    void aRopeGoneByTheEndOfTheAttemptMendsNothing(@TempDir Path dir) throws Exception {
        try (ContentLiveWorld live = ContentLiveWorld.boot(dir, "uranium.conf", Map.of(), new ContentLiveWorld.Character("fisher", 10, 120, 648));
                ContentLiveWorld.Client client = live.logIn("fisher")) {
            int[] net = aboard(live);
            boolean evenRoll = false;
            for (int i = 0; i < ATTEMPTS && !evenRoll; i++) {
                int failed = count(client.text(), "but you fail in the harsh conditions");
                inspect(live, client, net);
                live.of("fisher", p -> p.inventory.removeIf(it -> it.id == ROPE));
                ContentLiveWorld.waitFor(() -> !live.<Boolean>of("fisher", p -> p.busy), "the attempt's end");
                evenRoll = count(client.text(), "but you fail in the harsh conditions") == failed;
                if (!evenRoll) {
                    live.of("fisher", p -> p.inventory.add(new fastrsc.server.model.player.Item(ROPE, 1, false, false)));
                    live.ticks(2);
                }
            }
            assertTrue(evenRoll, "an even roll in " + ATTEMPTS + " attempts");
            assertFalse(client.text().contains("you manage to fix the net"), "not mended");
            assertTrue(netBroken(live), "the net still torn");
        }
    }

    @Test
    void aRopeHeldMendsTheNet(@TempDir Path dir) throws Exception {
        try (ContentLiveWorld live = ContentLiveWorld.boot(dir, "uranium.conf", Map.of(), new ContentLiveWorld.Character("fisher", 10, 120, 648));
                ContentLiveWorld.Client client = live.logIn("fisher")) {
            int[] net = aboard(live);
            boolean mended = false;
            for (int i = 0; i < ATTEMPTS && !mended; i++) {
                int failed = count(client.text(), "but you fail in the harsh conditions");
                inspect(live, client, net);
                ContentLiveWorld.waitFor(() -> client.text().contains("you manage to fix the net")
                        || count(client.text(), "but you fail in the harsh conditions") > failed, "the attempt's end");
                // Read at once: the boat's own breaks may tear the net again later (FishingTrawler.java:281-283).
                mended = !netBroken(live);
            }
            assertTrue(mended, "mended in " + ATTEMPTS + " attempts");
            assertTrue(client.text().contains("you manage to fix the net"), "the mend's line");
            assertFalse(ropeHeld(live), "the rope taken");
        }
    }
}
