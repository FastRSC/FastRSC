package fastrsc.content.plugins.authentic.quests.free;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertNotNull;

import fastrsc.server.ContentLiveWorld;
import java.nio.ByteBuffer;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.List;
import java.util.Map;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

/**
 * The cook takes the milk, the flour and then the egg, as in all 6 recorded hand-ins (R-2fa9cdaa at 0:12:17.48, server
 * packets 2803 to 2805), where upstream takes the egg, the flour and then the milk (CooksAssistant.java:88-90),
 * a deliberate deviation (design §2, U222).
 * The removals are read off the custom client's frames: 123 SEND_INVENTORY_REMOVE_ITEM, a frame of 4 bytes, its slot
 * last. On a live Uranium world over sockets; runs only with {@code -Dfastrsc.dataRoot}.
 */
class CooksAssistantLiveTest {

    /** {@code NpcId.COOK}, {@code ItemId.EGG}, {@code ItemId.POT_OF_FLOUR} and {@code ItemId.MILK}. */
    private static final int COOK = 7;
    private static final int EGG = 19;
    private static final int POT_OF_FLOUR = 136;
    private static final int MILK = 22;
    /** {@code Quests.COOKS_ASSISTANT}. */
    private static final int COOKS_ASSISTANT = 1;
    private static final String GIVEN = "You give some milk, an egg and some flour to the cook";

    /** The slots of the removals the client was sent from {@code from} on. */
    private static List<Integer> removedSlots(String text, int from) {
        List<Integer> out = new ArrayList<>();
        for (int i = text.indexOf("\u0000\u0004{", from); i >= 0 && i + 3 < text.length(); i = text.indexOf("\u0000\u0004{", i + 4)) {
            out.add((int) text.charAt(i + 3));
        }
        return out;
    }

    @Test
    void theCookTakesTheMilkTheFlourThenTheEgg(@TempDir Path dir) throws Exception {
        String name = "helper";
        try (ContentLiveWorld live = ContentLiveWorld.boot(dir, "uranium.conf", Map.of(), new ContentLiveWorld.Character(name, 10, 120, 648));
                ContentLiveWorld.Client client = live.logIn(name)) {
            int[] npc = live.besideNpc(name, COOK);
            assertNotNull(npc, "the cook with a free tile beside him");
            live.of(name, p -> {
                p.setQuestStage(COOKS_ASSISTANT, 1);
                p.inventory.clear();
                for (int id : new int[] {EGG, POT_OF_FLOUR, MILK}) {
                    p.inventory.add(new fastrsc.server.model.player.Item(id, 1, false, false));
                }
                return null;
            });
            live.ticks(3);
            client.send(153, ByteBuffer.allocate(2).putShort((short) npc[0]).array());
            ContentLiveWorld.waitFor(() -> client.text().contains(GIVEN), "the hand-over");
            int from = client.text().indexOf(GIVEN);
            ContentLiveWorld.waitFor(() -> live.<Integer>of(name, p -> p.quests.getOrDefault(COOKS_ASSISTANT, 0)) == -1, "the quest's end");
            live.ticks(1);
            assertEquals(List.of(2, 1, 0), removedSlots(client.text(), from), "the milk at 2, the flour at 1, the egg at 0");
        }
    }
}
