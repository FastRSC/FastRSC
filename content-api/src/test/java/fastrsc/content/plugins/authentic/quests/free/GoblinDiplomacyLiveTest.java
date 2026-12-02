package fastrsc.content.plugins.authentic.quests.free;

import static org.junit.jupiter.api.Assertions.assertEquals;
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
 * At Goblin Diplomacy's stage 2 the generals take the orange armour, checked before the hand-over's wait and taken after
 * it, for stage 3; upstream sets the stage whether the removal took the armour or not (GoblinDiplomacy.java:113-124).
 * Here armour gone by the end of the wait gives no stage 3, a deliberate deviation (design §2, U182).
 * General Bentnoze clicked, Wartface still speaks first, as in all 23 recorded talks to Bentnoze that start a scene
 * (R-2a2a13f0, R-d7fde405, R-7f4d0048), where upstream lets the clicked general lead (GoblinDiplomacy.java:61-80),
 * a deliberate deviation (design §2, U221).
 * The armour is taken from the pack on the game thread during the wait, as a death or another plugin would. On a live
 * Uranium world over sockets; runs only with {@code -Dfastrsc.dataRoot}.
 */
class GoblinDiplomacyLiveTest {

    /** {@code NpcId.GENERAL_WARTFACE} and {@code NpcId.GENERAL_BENTNOZE}. */
    private static final int WARTFACE = 151;
    private static final int BENTNOZE = 152;
    private static final int ORANGE_GOBLIN_ARMOUR = 274;
    /** {@code Quests.GOBLIN_DIPLOMACY}. */
    private static final int GOBLIN_DIPLOMACY = 5;

    private static int stage(ContentLiveWorld live) throws Exception {
        return live.call(world -> world.onlinePlayer.apply(fastrsc.server.login.Logins.usernameToHash("diplomat"))
                .quests.getOrDefault(GOBLIN_DIPLOMACY, 0));
    }

    private static void handOver(ContentLiveWorld live, ContentLiveWorld.Client client) throws Exception {
        int[] npc = live.besideNpc("diplomat", WARTFACE);
        assertNotNull(npc, "General Wartface with a free tile beside him");
        live.call(world -> {
            var p = world.onlinePlayer.apply(fastrsc.server.login.Logins.usernameToHash("diplomat"));
            p.setQuestStage(GOBLIN_DIPLOMACY, 2);
            p.inventory.clear();
            p.inventory.add(new fastrsc.server.model.player.Item(ORANGE_GOBLIN_ARMOUR, 1, false, false));
            return null;
        });
        live.ticks(3);
        client.send(153, ByteBuffer.allocate(2).putShort((short) npc[0]).array());
        ContentLiveWorld.waitFor(() -> client.text().contains("You give some goblin armour to the goblins"), "the hand-over");
    }

    @Test
    void armourGoneByTheEndOfTheWaitGivesNoStage(@TempDir Path dir) throws Exception {
        try (ContentLiveWorld live = ContentLiveWorld.boot(dir, "uranium.conf", Map.of(), new ContentLiveWorld.Character("diplomat", 10, 120, 648));
                ContentLiveWorld.Client client = live.logIn("diplomat")) {
            handOver(live, client);
            live.of("diplomat", p -> p.inventory.removeIf(i -> i.id == ORANGE_GOBLIN_ARMOUR));
            ContentLiveWorld.waitFor(() -> !live.<Boolean>of("diplomat", p -> p.busy), "the talk's end");
            assertEquals(2, stage(live), "still stage 2");
            assertFalse(client.text().contains("It clashes with my skin colour"), "no answer to armour not given");
        }
    }

    @Test
    void theArmourHandedOverGivesStage3(@TempDir Path dir) throws Exception {
        try (ContentLiveWorld live = ContentLiveWorld.boot(dir, "uranium.conf", Map.of(), new ContentLiveWorld.Character("diplomat", 10, 120, 648));
                ContentLiveWorld.Client client = live.logIn("diplomat")) {
            handOver(live, client);
            ContentLiveWorld.waitFor(() -> stage(live) == 3, "stage 3");
            assertFalse(live.<Boolean>of("diplomat", p -> p.inventory.stream().anyMatch(i -> i.id == ORANGE_GOBLIN_ARMOUR)), "the armour taken");
        }
    }

    @Test
    void wartfaceLeadsWhenBentnozeIsClicked(@TempDir Path dir) throws Exception {
        try (ContentLiveWorld live = ContentLiveWorld.boot(dir, "uranium.conf", Map.of(), new ContentLiveWorld.Character("diplomat", 10, 120, 648));
                ContentLiveWorld.Client client = live.logIn("diplomat")) {
            int[] npc = live.besideNpc("diplomat", BENTNOZE);
            assertNotNull(npc, "General Bentnoze with a free tile beside him");
            live.ticks(3);
            client.send(153, ByteBuffer.allocate(2).putShort((short) npc[0]).array());
            ContentLiveWorld.waitFor(() -> client.text().contains("go away human, we busy"), "the argument's end");
            assertTrue(client.text().contains("green armour best"), "Wartface's opening");
            assertTrue(client.text().contains("No no Red every time"), "Bentnoze's answer");
            assertFalse(client.text().contains("Red armour best"), "no opening by Bentnoze");
        }
    }
}
