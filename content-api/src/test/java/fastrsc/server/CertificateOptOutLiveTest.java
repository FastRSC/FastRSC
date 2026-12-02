package fastrsc.server;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertTrue;

import fastrsc.server.model.player.Item;
import java.nio.ByteBuffer;
import java.nio.file.Path;
import java.util.Map;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

/**
 * A player who opted out of certificates ({@code cert_optout}, Player.java:4044-4046) in a trade on a live Uranium world,
 * over sockets: a certificate offered by either side is refused with a line to its offerer, and anything else trades
 * (PlayerTradeHandler.java:284-293). Runs only with {@code -Dfastrsc.dataRoot}.
 */
class CertificateOptOutLiveTest {

    private static final int USER = 10;
    private static final int COINS = 10;
    private static final int COAL_CERTIFICATE = 518;
    private static final int TRADE_REQUEST = 142;
    private static final int TRADE_OFFER = 46;
    private static final int TRADE_ACCEPT = 55;
    private static final int TRADE_CONFIRM = 104;
    private static final String OWN = "You have opted out of trading certs with other players";
    private static final String THEIRS = "The other player has opted out of trading certs with players";

    @Test
    void aCertificateOfferedByOrToAnOptedOutPlayerIsRefused(@TempDir Path dir) throws Exception {
        try (ContentLiveWorld live = boot(dir);
                ContentLiveWorld.Client opter = live.logIn("opter");
                ContentLiveWorld.Client other = live.logIn("other")) {
            openTrade(live, opter, other);
            opter.send(TRADE_OFFER, offer(COAL_CERTIFICATE, 5));
            ContentLiveWorld.waitFor(() -> opter.text().contains(OWN), "the opted-out player's line");
            other.send(TRADE_OFFER, offer(COAL_CERTIFICATE, 5));
            ContentLiveWorld.waitFor(() -> other.text().contains(THEIRS), "the other player's line");
            live.ticks(2);
            assertEquals(0, (int) live.<Integer>of("opter", p -> p.trade.offer.size()), "the opted-out player's offer");
            assertEquals(0, (int) live.<Integer>of("other", p -> p.trade.offer.size()), "the other player's offer");
            assertTrue(live.<Boolean>of("opter", p -> p.trade.active && p.trade.recipient != null), "the trade stays open");
            assertFalse(opter.text().contains(THEIRS), "the offerer alone is told, of its own opt-out");
            assertFalse(other.text().contains(OWN), "the offerer alone is told, of the other's opt-out");
            assertFalse(live.log().contains("NOT BUILT"), live.log());
        }
    }

    @Test
    void anOptedOutPlayerTradesWhatIsNotACertificate(@TempDir Path dir) throws Exception {
        try (ContentLiveWorld live = boot(dir);
                ContentLiveWorld.Client opter = live.logIn("opter");
                ContentLiveWorld.Client other = live.logIn("other")) {
            openTrade(live, opter, other);
            opter.send(TRADE_OFFER, offer(COINS, 100));
            ContentLiveWorld.waitFor(() -> live.of("opter", p -> p.trade.offer.size() == 1), "the coins offered");
            opter.send(TRADE_ACCEPT);
            other.send(TRADE_ACCEPT);
            ContentLiveWorld.waitFor(() -> live.of("opter", p -> p.trade.accepted) && live.of("other", p -> p.trade.accepted), "both accepted");
            opter.send(TRADE_CONFIRM);
            other.send(TRADE_CONFIRM);
            ContentLiveWorld.waitFor(() -> live.of("other", p -> count(p.inventory, COINS)) == 100, "the coins received");
            assertEquals(0, (int) live.<Integer>of("opter", p -> count(p.inventory, COINS)), "the coins given");
            assertFalse(opter.text().contains(OWN) || other.text().contains(THEIRS), "no refusal");
            assertFalse(live.log().contains("NOT BUILT"), live.log());
        }
    }

    private static ContentLiveWorld boot(Path dir) throws Exception {
        return ContentLiveWorld.boot(dir, "uranium.conf", Map.of(), new ContentLiveWorld.Character("opter", USER, 120, 648),
                new ContentLiveWorld.Character("other", USER, 121, 648));
    }

    /** Both hold a certificate and the opted-out one coins; each requests the other, which opens the trade. */
    private static void openTrade(ContentLiveWorld live, ContentLiveWorld.Client opter, ContentLiveWorld.Client other) throws Exception {
        live.ticks(2);
        int opterIndex = live.of("opter", p -> {
            p.cache.put("cert_optout", true);
            p.inventory.add(new Item(COAL_CERTIFICATE, 5, false, false));
            p.inventory.add(new Item(COINS, 100, false, false));
            return p.index;
        });
        int otherIndex = live.of("other", p -> {
            p.inventory.add(new Item(COAL_CERTIFICATE, 5, false, false));
            return p.index;
        });
        opter.send(TRADE_REQUEST, ByteBuffer.allocate(2).putShort((short) otherIndex).array());
        ContentLiveWorld.waitFor(() -> live.of("opter", p -> p.trade.recipient != null), "the request");
        other.send(TRADE_REQUEST, ByteBuffer.allocate(2).putShort((short) opterIndex).array());
        ContentLiveWorld.waitFor(() -> live.of("opter", p -> p.trade.active) && live.of("other", p -> p.trade.active), "the trade open");
    }

    /** One offered item: the count, then the id, the amount and the noted flag. */
    private static byte[] offer(int id, int amount) {
        return ByteBuffer.allocate(9).put((byte) 1).putShort((short) id).putInt(amount).putShort((short) 0).array();
    }

    private static int count(java.util.List<Item> inventory, int id) {
        int n = 0;
        for (Item i : inventory) {
            if (i.id == id) {
                n += i.amount;
            }
        }
        return n;
    }
}
