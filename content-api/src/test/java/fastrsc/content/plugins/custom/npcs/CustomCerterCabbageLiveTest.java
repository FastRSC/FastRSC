package fastrsc.content.plugins.custom.npcs;

import static org.junit.jupiter.api.Assertions.assertEquals;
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
 * Mortimer's exchange of certificates into a full bank that holds none of the item keeps the certificates in the pack,
 * with the authentic certer's line for a full bank (Certer.java:244), a deliberate deviation (design §2, U173):
 * upstream takes the certificates, then its bank's add refuses a new stack (CustomCerter.java:226-229, Bank.java:76-78),
 * and the items are gone. On a live Cabbage world, whose certers exchange into the bank (want_certer_bank_exchange), over
 * sockets; runs only with {@code -Dfastrsc.dataRoot}.
 */
@Tag("cabbage")
class CustomCerterCabbageLiveTest {

    /** {@code NpcId.MORTIMER}. */
    private static final int MORTIMER = 823;
    /** {@code ItemId.RUNE_STONE_CERTIFICATE}, a stack. */
    private static final int RUNE_STONE_CERTIFICATE = 1543;
    /** {@code ItemId.RUNE_STONE}. */
    private static final int RUNE_STONE = 1299;
    /** Cabbage's bank, a members' world with custom banks (Items.MAX_CUSTOM). */
    private static final int BANK_SIZE = 1592;

    private static int count(java.util.List<fastrsc.server.model.player.Item> items, int id) {
        int n = 0;
        for (fastrsc.server.model.player.Item i : items) {
            if (i.id == id) {
                n += i.amount;
            }
        }
        return n;
    }

    private static void answer(ContentLiveWorld.Client client, String option, int index) throws Exception {
        ContentLiveWorld.waitFor(() -> client.text().contains(option), "the menu with \"" + option + "\"");
        client.send(116, (byte) index);
    }

    @Test
    void anExchangeIntoAFullBankKeepsTheCertificates(@TempDir Path dir) throws Exception {
        try (ContentLiveWorld live = ContentLiveWorld.boot(dir, "rsccabbage.conf", Map.of(),
                new ContentLiveWorld.Character("trader", 10, 128, 510));
                ContentLiveWorld.Client client = live.logIn("trader")) {
            int[] npc = live.besideNpc("trader", MORTIMER);
            assertNotNull(npc, "Mortimer with a free tile beside him");
            live.of("trader", p -> {
                while (p.bank.size() < BANK_SIZE) {
                    p.bank.add(new fastrsc.server.model.player.Item(0, 1, false, false));
                }
                p.inventory.add(new fastrsc.server.model.player.Item(RUNE_STONE_CERTIFICATE, 2, false, false));
                return null;
            });
            live.ticks(3);
            client.send(153, ByteBuffer.allocate(2).putShort((short) npc[0]).array());
            answer(client, "I'd like to change some certificates for items please", 1);
            answer(client, "Rune stone", 0);
            answer(client, "All to bank", 5);
            String full = "Your bank seems to be too full to exchange certificates into it at this time.";
            ContentLiveWorld.waitFor(() -> client.text().contains(full) || client.text().contains("in your bank"), "the exchange's end");
            live.ticks(2);
            assertEquals(2, (int) live.of("trader", p -> count(p.inventory, RUNE_STONE_CERTIFICATE)), "the certificates kept");
            assertEquals(0, (int) live.of("trader", p -> count(p.bank, RUNE_STONE)));
            assertTrue(client.text().contains(full), "the certer's line for a full bank");
        }
    }
}
