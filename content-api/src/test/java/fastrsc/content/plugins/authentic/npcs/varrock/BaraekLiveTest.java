package fastrsc.content.plugins.authentic.npcs.varrock;

import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertNotNull;
import static org.junit.jupiter.api.Assertions.assertTrue;

import fastrsc.server.ContentLiveWorld;
import java.nio.ByteBuffer;
import java.nio.file.Path;
import java.util.Map;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

/**
 * Baraek's options are counted as shown, so each reaches the dialogue its text names, as every state the recordings
 * show does. Upstream counts the options skipped from the first shown (Baraek.java:38-41), so with the Phoenix Gang
 * question shown and only a grey wolf fur held, the quest option and the wolf fur option both reach the fur purchase.
 * The quest option has no full stop whenever a fur option is shown, as Jagex's; upstream drops it only for the grey
 * wolf fur (Baraek.java:43-44). A deliberate deviation (design §2, U185). On a live Uranium world, a members world,
 * over sockets; runs only with {@code -Dfastrsc.dataRoot}.
 */
class BaraekLiveTest {

    /** {@code NpcId.BARAEK}. */
    private static final int BARAEK = 26;
    private static final int COINS = 10;
    private static final int FUR = 146;
    private static final int GREY_WOLF_FUR = 541;
    /** {@code Quests.SHIELD_OF_ARRAV}; stage 2 shows the gang question (Baraek.java:201-204). */
    private static final int SHIELD_OF_ARRAV = 12;

    private static int talk(ContentLiveWorld live, int stage, int fur) throws Exception {
        int[] npc = live.besideNpc("trader", BARAEK);
        assertNotNull(npc, "Baraek with a free tile beside him");
        live.call(world -> {
            var p = world.onlinePlayer.apply(fastrsc.server.login.Logins.usernameToHash("trader"));
            p.setQuestStage(SHIELD_OF_ARRAV, stage);
            p.inventory.clear();
            p.inventory.add(new fastrsc.server.model.player.Item(COINS, 100, false, false));
            p.inventory.add(new fastrsc.server.model.player.Item(fur, 1, false, false));
            return null;
        });
        live.ticks(3);
        return npc[0];
    }

    private static void answer(ContentLiveWorld.Client client, int npc, int option) throws Exception {
        client.send(153, ByteBuffer.allocate(2).putShort((short) npc).array());
        ContentLiveWorld.waitFor(() -> client.text().contains("Can you sell me some furs?"), "Baraek's menu");
        client.send(116, (byte) option);
    }

    @Test
    void theGangsQuestOptionWithAWolfFurAsksForAQuest(@TempDir Path dir) throws Exception {
        try (ContentLiveWorld live = ContentLiveWorld.boot(dir, "uranium.conf", Map.of(), new ContentLiveWorld.Character("trader", 10, 120, 648));
                ContentLiveWorld.Client client = live.logIn("trader")) {
            int npc = talk(live, 2, GREY_WOLF_FUR);
            answer(client, npc, 2);
            ContentLiveWorld.waitFor(() -> client.text().contains("I'm a fur trader not a damsel in distress"), "the quest's answer");
            live.ticks(3);
            assertFalse(client.text().contains("Lets have a look at it"), "no fur purchase");
        }
    }

    @Test
    void theGangsWolfFurOptionBuysTheWolfFur(@TempDir Path dir) throws Exception {
        try (ContentLiveWorld live = ContentLiveWorld.boot(dir, "uranium.conf", Map.of(), new ContentLiveWorld.Character("trader", 10, 120, 648));
                ContentLiveWorld.Client client = live.logIn("trader")) {
            int npc = talk(live, 2, GREY_WOLF_FUR);
            answer(client, npc, 3);
            ContentLiveWorld.waitFor(() -> client.text().contains("Grey wolf fur, now you're talking"), "the wolf fur's answer");
            live.ticks(3);
            assertFalse(client.text().contains("Lets have a look at it"), "no fur purchase");
        }
    }

    @Test
    void aFurHeldDropsTheQuestOptionsFullStop(@TempDir Path dir) throws Exception {
        try (ContentLiveWorld live = ContentLiveWorld.boot(dir, "uranium.conf", Map.of(), new ContentLiveWorld.Character("trader", 10, 120, 648));
                ContentLiveWorld.Client client = live.logIn("trader")) {
            int npc = talk(live, 0, FUR);
            client.send(153, ByteBuffer.allocate(2).putShort((short) npc).array());
            ContentLiveWorld.waitFor(() -> client.text().contains("Would you like to buy my fur?"), "Baraek's menu");
            assertTrue(client.text().contains("Hello I am in search of a quest"), "the quest option, no full stop");
            assertFalse(client.text().contains("Hello. I am in search of a quest"), "not upstream's text");
        }
    }
}
