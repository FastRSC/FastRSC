package fastrsc.content.plugins.authentic.quests.free;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertNotNull;
import static org.junit.jupiter.api.Assertions.assertTrue;

import fastrsc.server.ContentLiveWorld;
import fastrsc.server.model.GameWorld;
import fastrsc.server.model.player.Item;
import java.nio.ByteBuffer;
import java.nio.file.Path;
import java.util.Map;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

/**
 * Leela, handing over the key her father sent to a player holding the whole escape kit, goes on in the key's tick to
 * "Good, you have all the basic equipment" and its menu, as Jagex's did in 2 of 2 recorded (R-bc27fbb6, R-ff7b5ec7),
 * a deliberate deviation (design §2, U217); upstream ends the talk at the key (PrinceAliRescue.java:756). Without the kit
 * the talk still ends there. On a live Uranium world over sockets; runs only with {@code -Dfastrsc.dataRoot}.
 */
class LeelaKitLiveTest {

    /** {@code NpcId.LEELA}. */
    private static final int LEELA = 122;
    private static final int ROPE = 237;
    private static final int PINK_SKIRT = 194;
    private static final int PASTE = 240;
    private static final int BLONDE_WIG = 244;
    private static final int BRONZE_KEY = 242;
    /** {@code Quests.PRINCE_ALI_RESCUE}. */
    private static final int PRINCE_ALI_RESCUE = 9;
    private static final String KEY = "Leela gives you a copy of the key to the princes door";

    private static long tickOf(ContentLiveWorld live, ContentLiveWorld.Client client, String text) throws Exception {
        long deadline = System.nanoTime() + 30_000_000_000L;
        while (!client.text().contains(text)) {
            assertTrue(System.nanoTime() < deadline, "timed out waiting: " + text);
            Thread.sleep(5);
        }
        return live.call(GameWorld::tick);
    }

    private static void talk(ContentLiveWorld live, ContentLiveWorld.Client client, int... items) throws Exception {
        live.of("escaper", p -> {
            p.setQuestStage(PRINCE_ALI_RESCUE, 2);
            p.cache.put("key_sent", Boolean.TRUE);
            p.inventory.clear();
            for (int id : items) {
                p.inventory.add(new Item(id, 1, false, false));
            }
            return null;
        });
        int[] npc = live.besideNpc("escaper", LEELA);
        assertNotNull(npc, "Leela with a free tile beside her");
        live.ticks(3);
        client.send(153, ByteBuffer.allocate(2).putShort((short) npc[0]).array());
    }

    @Test
    void withTheKitTheKitsTalkFollowsTheKeyInItsTick(@TempDir Path dir) throws Exception {
        try (ContentLiveWorld live = ContentLiveWorld.boot(dir, "uranium.conf", Map.of(), new ContentLiveWorld.Character("escaper", 10, 120, 648));
                ContentLiveWorld.Client client = live.logIn("escaper")) {
            talk(live, client, ROPE, PINK_SKIRT, PASTE, BLONDE_WIG);
            long key = tickOf(live, client, KEY);
            long kit = tickOf(live, client, "Good, you have all the basic equipment");
            assertEquals(0, kit - key, "the kit's line in the key's tick");
            ContentLiveWorld.waitFor(() -> client.text().contains("I hoped to get him drunk"), "the kit's menu");
            assertTrue(live.<Boolean>of("escaper", p -> p.inventory.stream().anyMatch(i -> i.id == BRONZE_KEY)), "the key given");
        }
    }

    @Test
    void withoutTheKitTheTalkEndsAtTheKey(@TempDir Path dir) throws Exception {
        try (ContentLiveWorld live = ContentLiveWorld.boot(dir, "uranium.conf", Map.of(), new ContentLiveWorld.Character("escaper", 10, 120, 648));
                ContentLiveWorld.Client client = live.logIn("escaper")) {
            talk(live, client, ROPE);
            tickOf(live, client, KEY);
            ContentLiveWorld.waitFor(() -> !live.<Boolean>of("escaper", p -> p.busy), "the talk's end");
            live.ticks(6);
            assertFalse(client.text().contains("Good, you have all the basic equipment"), "no kit's line");
            assertFalse(client.text().contains("I am here to help you free the Prince"), "no other line");
        }
    }
}
