package fastrsc.content.plugins.custom.npcs;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertNotNull;
import static org.junit.jupiter.api.Assertions.assertTrue;

import fastrsc.server.ContentLiveWorld;
import java.nio.ByteBuffer;
import java.nio.file.Path;
import java.util.Map;
import org.junit.jupiter.api.Tag;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

/**
 * Scot Ruth opens his tunnel to the Chaos altar for good for 200,000 coins, checked before his line and taken after it;
 * upstream opens it whether the removal took the coins or not (ScotRuth.java:29-34). Here coins gone by the end of the
 * line open no tunnel, a deliberate deviation (design §2, U182).
 * The coins are taken from the pack on the game thread during his line, as a death or another plugin would. On a live
 * Cabbage world, whose custom content he is, over sockets; runs only with {@code -Dfastrsc.dataRoot}.
 */
@Tag("cabbage")
class ScotRuthCabbageLiveTest {

    /** {@code NpcId.SCOTRUTH}. */
    private static final int SCOT_RUTH = 804;
    private static final int COINS = 10;
    private static final String TUNNEL = "scotruth_to_chaos_altar";

    private static int coins(ContentLiveWorld live) throws Exception {
        return live.of("investor", p -> p.inventory.stream().filter(i -> i.id == COINS).mapToInt(i -> i.amount).sum());
    }

    private static boolean tunnel(ContentLiveWorld live) throws Exception {
        return live.of("investor", p -> p.cache.containsKey(TUNNEL));
    }

    private static void deal(ContentLiveWorld live, ContentLiveWorld.Client client) throws Exception {
        int[] npc = live.besideNpc("investor", SCOT_RUTH);
        assertNotNull(npc, "Scot Ruth with a free tile beside him");
        live.of("investor", p -> {
            p.inventory.clear();
            p.inventory.add(new fastrsc.server.model.player.Item(COINS, 200000, false, false));
            return null;
        });
        live.ticks(3);
        client.send(153, ByteBuffer.allocate(2).putShort((short) npc[0]).array());
        ContentLiveWorld.waitFor(() -> client.text().contains("No, 200,000gp is a rip-off"), "his menu");
        client.send(116, (byte) 0);
        ContentLiveWorld.waitFor(() -> client.text().contains("ye'll appear in the deep wilderness"), "his line");
    }

    @Test
    void coinsGoneByTheEndOfHisLineOpenNoTunnel(@TempDir Path dir) throws Exception {
        try (ContentLiveWorld live = ContentLiveWorld.boot(dir, "rsccabbage.conf", Map.of(), new ContentLiveWorld.Character("investor", 10, 120, 648));
                ContentLiveWorld.Client client = live.logIn("investor")) {
            deal(live, client);
            live.of("investor", p -> p.inventory.removeIf(i -> i.id == COINS));
            ContentLiveWorld.waitFor(() -> !live.<Boolean>of("investor", p -> p.busy), "the talk's end");
            assertFalse(tunnel(live), "no tunnel");
        }
    }

    /** A class of its own, so a test JVM runs it beside the rest of this file's. */
    @Tag("cabbage")
    static final class CoinsPaid {
        @Test
        void theCoinsPaidOpenTheTunnel(@TempDir Path dir) throws Exception {
            try (ContentLiveWorld live = ContentLiveWorld.boot(dir, "rsccabbage.conf", Map.of(), new ContentLiveWorld.Character("investor", 10, 120, 648));
                    ContentLiveWorld.Client client = live.logIn("investor")) {
                deal(live, client);
                ContentLiveWorld.waitFor(() -> tunnel(live), "the tunnel opened");
                assertTrue(tunnel(live), "the tunnel opened");
                assertEquals(0, coins(live), "200,000 coins paid");
            }
        }
    }
}
