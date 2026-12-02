package fastrsc.content.plugins.authentic.npcs;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertNotNull;
import static org.junit.jupiter.api.Assertions.assertTrue;

import fastrsc.server.ContentLiveWorld;
import java.nio.ByteBuffer;
import java.nio.file.Path;
import java.util.Map;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

/**
 * A banker's coin deposit into a full bank that holds no coins keeps the coins in the pack, with the bank interface's
 * line (Bank.java:569-571), a deliberate deviation (design §2, U173): upstream takes them from the pack, then its bank's
 * add refuses a new stack (Bankers.java:376-387, Bank.java:76-78), and the coins are gone. On a live Uranium world with
 * the coin bank on, over sockets; runs only with {@code -Dfastrsc.dataRoot}.
 */
class CoinBankLiveTest {

    /** {@code NpcId.BANKER}. */
    private static final int BANKER = 95;
    private static final int COINS = 10;
    /** Uranium's bank, a members' world without custom banks (World.getMaxBankSize). */
    private static final int BANK_SIZE = 192;

    private static int coins(java.util.List<fastrsc.server.model.player.Item> items) {
        int n = 0;
        for (fastrsc.server.model.player.Item i : items) {
            if (i.id == COINS) {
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
    void aDepositIntoAFullBankKeepsTheCoins(@TempDir Path dir) throws Exception {
        try (ContentLiveWorld live = ContentLiveWorld.boot(dir, "uranium.conf", Map.of("coin_bank", "true"),
                new ContentLiveWorld.Character("saver", 10, 120, 648));
                ContentLiveWorld.Client client = live.logIn("saver")) {
            int[] npc = live.besideNpc("saver", BANKER);
            assertNotNull(npc, "a banker with a free tile beside it");
            live.of("saver", p -> {
                for (int id = 0; p.bank.size() < BANK_SIZE; id++) {
                    if (id != COINS) {
                        p.bank.add(new fastrsc.server.model.player.Item(id, 1, false, false));
                    }
                }
                p.inventory.add(new fastrsc.server.model.player.Item(COINS, 5, false, false));
                return null;
            });
            live.ticks(3);
            client.send(153, ByteBuffer.allocate(2).putShort((short) npc[0]).array());
            answer(client, "I'd like to access my bank account please", 0);
            answer(client, "I'd like to deposit some gold", 1);
            answer(client, "1 gp", 0);
            ContentLiveWorld.waitFor(() -> client.text().contains("Do you want to perform another transaction?"), "the deposit made");
            assertEquals(5, (int) live.of("saver", p -> coins(p.inventory)), "the coins kept in the pack");
            assertEquals(0, (int) live.of("saver", p -> coins(p.bank)), "none in the bank");
            assertEquals(BANK_SIZE, (int) live.of("saver", p -> p.bank.size()));
            assertTrue(client.text().contains("You don't have room for that in your bank"), "the bank interface's line");
        }
    }

    /**
     * A withdrawal from a bank that holds a full stack of coins and a short one beside it takes all it gives, from both
     * stacks, a deliberate deviation (design §2, U181): upstream's bank removal takes at most the last stack and says it
     * took all (Bank.java:148-182), and the banker, who counted both, gives the whole amount (Bankers.java:366-368).
     */
    @Test
    void aWithdrawalFromTwoStacksTakesAllItGives(@TempDir Path dir) throws Exception {
        try (ContentLiveWorld live = ContentLiveWorld.boot(dir, "uranium.conf", Map.of("coin_bank", "true"),
                new ContentLiveWorld.Character("saver", 10, 120, 648));
                ContentLiveWorld.Client client = live.logIn("saver")) {
            int[] npc = live.besideNpc("saver", BANKER);
            assertNotNull(npc, "a banker with a free tile beside it");
            live.of("saver", p -> {
                p.bank.clear();
                p.bank.add(new fastrsc.server.model.player.Item(COINS, Integer.MAX_VALUE, false, false));
                p.bank.add(new fastrsc.server.model.player.Item(COINS, 1, false, false));
                p.inventory.clear();
                return null;
            });
            live.ticks(3);
            client.send(153, ByteBuffer.allocate(2).putShort((short) npc[0]).array());
            answer(client, "I'd like to access my bank account please", 0);
            answer(client, "I'd like to withdraw some gold", 0);
            answer(client, "250 gp", 3);
            ContentLiveWorld.waitFor(() -> live.of("saver", p -> coins(p.inventory)) == 250, "the withdrawal");
            long banked = live.of("saver", p -> {
                long n = 0;
                for (fastrsc.server.model.player.Item i : p.bank) {
                    if (i.id == COINS) {
                        n += i.amount;
                    }
                }
                return n;
            });
            assertEquals((long) Integer.MAX_VALUE + 1 - 250, banked, "the bank less what was given");
        }
    }
}
