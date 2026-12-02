package fastrsc.content.plugins.authentic.npcs.khazard;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertNotNull;

import fastrsc.server.ContentLiveWorld;
import java.nio.ByteBuffer;
import java.nio.file.Path;
import java.util.Map;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

/**
 * The Khazard bartender's beer costs a coin, which upstream takes after giving the beer and without looking
 * (KhazardBartender.java:26-28): a player with no coins drinks for nothing, as often as asked. Here no beer comes
 * without the coin, a deliberate deviation (design §2, U179). On a live Uranium world over sockets; runs only with
 * {@code -Dfastrsc.dataRoot}.
 */
class KhazardBartenderLiveTest {

    /** {@code NpcId.KHAZARD_BARTENDER}. */
    private static final int BARTENDER = 382;
    private static final int BEER = 193;
    private static final int COINS = 10;

    private static int count(ContentLiveWorld live, int id) throws Exception {
        return live.of("drinker", p -> {
            int n = 0;
            for (fastrsc.server.model.player.Item i : p.inventory) {
                if (i.id == id) {
                    n += i.amount;
                }
            }
            return n;
        });
    }

    private static void beer(ContentLiveWorld live, ContentLiveWorld.Client client, int npc) throws Exception {
        client.send(153, ByteBuffer.allocate(2).putShort((short) npc).array());
        ContentLiveWorld.waitFor(() -> client.text().contains("I'll have a beer please"), "the bartender's menu");
        client.send(116, (byte) 0);
    }

    @Test
    void noBeerWithoutTheCoin(@TempDir Path dir) throws Exception {
        try (ContentLiveWorld live = ContentLiveWorld.boot(dir, "uranium.conf", Map.of(), new ContentLiveWorld.Character("drinker", 10, 120, 648));
                ContentLiveWorld.Client client = live.logIn("drinker")) {
            int[] npc = live.besideNpc("drinker", BARTENDER);
            assertNotNull(npc, "the bartender with a free tile beside him");
            live.of("drinker", p -> {
                p.inventory.clear();
                return null;
            });
            live.ticks(3);
            beer(live, client, npc[0]);
            ContentLiveWorld.waitFor(() -> client.text().contains("that's one gold coin"), "his line");
            live.ticks(4);
            assertEquals(0, count(live, BEER), "no beer without a coin");
        }
    }

    @Test
    void aCoinBuysABeer(@TempDir Path dir) throws Exception {
        try (ContentLiveWorld live = ContentLiveWorld.boot(dir, "uranium.conf", Map.of(), new ContentLiveWorld.Character("drinker", 10, 120, 648));
                ContentLiveWorld.Client client = live.logIn("drinker")) {
            int[] npc = live.besideNpc("drinker", BARTENDER);
            assertNotNull(npc, "the bartender with a free tile beside him");
            live.of("drinker", p -> {
                p.inventory.clear();
                p.inventory.add(new fastrsc.server.model.player.Item(COINS, 3, false, false));
                return null;
            });
            live.ticks(3);
            beer(live, client, npc[0]);
            ContentLiveWorld.waitFor(() -> count(live, BEER) == 1, "the beer");
            assertEquals(2, count(live, COINS), "one coin paid");
        }
    }
}
