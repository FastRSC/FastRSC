package fastrsc.content.plugins.authentic.npcs.shilo;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertNotNull;

import fastrsc.server.ContentLiveWorld;
import java.nio.ByteBuffer;
import java.nio.file.Path;
import java.util.Map;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

/**
 * Kaleb's fifth option, answered 4, sells the pack of five dorm tickets for 175 coins, as Jagex's did; upstream tests 5
 * (Kaleb.java:61), so the pack does nothing. Here it is tested as 4, a deliberate deviation (design §2, U183). The
 * tickets are given one by one, any the pack cannot hold dropped at the player's feet (Functions.java:544-553). On a live
 * Uranium world over sockets; runs only with {@code -Dfastrsc.dataRoot}.
 */
class KalebLiveTest {

    /** {@code NpcId.KALEB}. */
    private static final int KALEB = 621;
    private static final int COINS = 10;
    private static final int TICKET = 987;
    /** A stackless item to fill the pack with: a bronze axe. */
    private static final int FILLER = 87;

    private static int count(ContentLiveWorld live, int id) throws Exception {
        return live.of("guest", p -> {
            int n = 0;
            for (fastrsc.server.model.player.Item i : p.inventory) {
                if (i.id == id) {
                    n += i.amount;
                }
            }
            return n;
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

    /** The guest put near Kaleb, who stands behind his counter: his index. */
    private static int behindHisCounter(ContentLiveWorld live) throws Exception {
        int[] kaleb = live.call(world -> {
            for (var n : world.npcs) {
                if (n != null && n.id == KALEB) {
                    return new int[] {n.index, n.x, n.y};
                }
            }
            return null;
        });
        assertNotNull(kaleb, "Kaleb");
        assertNotNull(live.besideTile("guest", kaleb[1], kaleb[2]), "a free tile near Kaleb");
        return kaleb[0];
    }

    private static void buyThePack(ContentLiveWorld.Client client, int npc) throws Exception {
        client.send(153, ByteBuffer.allocate(2).putShort((short) npc).array());
        ContentLiveWorld.waitFor(() -> client.text().contains("Buy a pack of 5 Dorm tickets: 175 Gold"), "Kaleb's menu");
        client.send(116, (byte) 4);
    }

    @Test
    void theFifthOptionSellsFiveTickets(@TempDir Path dir) throws Exception {
        try (ContentLiveWorld live = ContentLiveWorld.boot(dir, "uranium.conf", Map.of(), new ContentLiveWorld.Character("guest", 10, 120, 648));
                ContentLiveWorld.Client client = live.logIn("guest")) {
            int npc = behindHisCounter(live);
            live.of("guest", p -> {
                p.inventory.clear();
                p.inventory.add(new fastrsc.server.model.player.Item(COINS, 200, false, false));
                return null;
            });
            live.ticks(3);
            buyThePack(client, npc);
            ContentLiveWorld.waitFor(() -> client.text().contains("You purchase 5 tickets to access the dormitory."), "the sale");
            live.ticks(2);
            assertEquals(5, count(live, TICKET), "five tickets");
            assertEquals(25, count(live, COINS), "175 coins paid");
        }
    }

    @Test
    void ticketsThePackCannotHoldAreDropped(@TempDir Path dir) throws Exception {
        try (ContentLiveWorld live = ContentLiveWorld.boot(dir, "uranium.conf", Map.of(), new ContentLiveWorld.Character("guest", 10, 120, 648));
                ContentLiveWorld.Client client = live.logIn("guest")) {
            int npc = behindHisCounter(live);
            live.of("guest", p -> {
                p.inventory.clear();
                p.inventory.add(new fastrsc.server.model.player.Item(COINS, 175, false, false));
                // 27 more of the 30 slots: three free once the coins are paid.
                for (int i = 0; i < 27; i++) {
                    p.inventory.add(new fastrsc.server.model.player.Item(FILLER, 1, false, false));
                }
                return null;
            });
            live.ticks(3);
            int before = onTheGround(live, TICKET);
            buyThePack(client, npc);
            ContentLiveWorld.waitFor(() -> client.text().contains("You purchase 5 tickets to access the dormitory."), "the sale");
            live.ticks(2);
            assertEquals(0, count(live, COINS), "175 coins paid");
            assertEquals(3, count(live, TICKET), "three tickets in the pack");
            assertEquals(2, onTheGround(live, TICKET) - before, "two at the player's feet");
        }
    }
}
