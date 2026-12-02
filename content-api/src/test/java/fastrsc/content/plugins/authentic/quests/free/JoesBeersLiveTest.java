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
 * Joe, Lady Keli's door guard in Prince Ali Rescue, is made drunk with three beers, counted before the talk and taken in
 * parts: one after the first wait, two after the second (PrinceAliRescue.java:297-330). Upstream makes him drunk whatever
 * the removals took. Here beers gone by the end of the talk leave Joe sober, and the beer taken first comes back,
 * a deliberate deviation (design §2, U182).
 * With three beers the player says "it must be tough", as in both recorded scenes (R-bc27fbb6, R-ff7b5ec7), where
 * upstream's line says "might" (PrinceAliRescue.java:300), a deliberate deviation (design §2, U223).
 * A beer is taken from the pack on the game thread during the talk between the hand-overs, as a death or another plugin
 * would. On a live Uranium world over sockets; runs only with {@code -Dfastrsc.dataRoot}.
 */
class JoesBeersLiveTest {

    /** {@code NpcId.JOE}. */
    private static final int JOE = 121;
    private static final int BEER = 193;
    /** {@code Quests.PRINCE_ALI_RESCUE}; at stage 2 his menu offers a beer. */
    private static final int PRINCE_ALI_RESCUE = 9;

    private static int beers(ContentLiveWorld live) throws Exception {
        return live.of("rescuer", p -> (int) p.inventory.stream().filter(i -> i.id == BEER).count());
    }

    private static boolean drunk(ContentLiveWorld live) throws Exception {
        return live.of("rescuer", p -> p.cache.containsKey("joe_is_drunk"));
    }

    private static void offer(ContentLiveWorld live, ContentLiveWorld.Client client, String until) throws Exception {
        int[] npc = live.besideNpc("rescuer", JOE);
        assertNotNull(npc, "Joe with a free tile beside him");
        live.call(world -> {
            var p = world.onlinePlayer.apply(fastrsc.server.login.Logins.usernameToHash("rescuer"));
            p.setQuestStage(PRINCE_ALI_RESCUE, 2);
            p.inventory.clear();
            for (int i = 0; i < 3; i++) {
                p.inventory.add(new fastrsc.server.model.player.Item(BEER, 1, false, false));
            }
            return null;
        });
        live.ticks(3);
        client.send(153, ByteBuffer.allocate(2).putShort((short) npc[0]).array());
        ContentLiveWorld.waitFor(() -> client.text().contains("I have some beer here, fancy one?"), "Joe's menu");
        client.send(116, (byte) 0);
        ContentLiveWorld.waitFor(() -> client.text().contains(until), until);
    }

    @Test
    void aBeerGoneByTheSecondHandOverLeavesJoeSober(@TempDir Path dir) throws Exception {
        try (ContentLiveWorld live = ContentLiveWorld.boot(dir, "uranium.conf", Map.of(), new ContentLiveWorld.Character("rescuer", 10, 120, 648));
                ContentLiveWorld.Client client = live.logIn("rescuer")) {
            offer(live, client, "Would you care for another, my friend?");
            // Of the two left after the first, one goes.
            live.of("rescuer", p -> p.inventory.remove(p.inventory.size() - 1));
            ContentLiveWorld.waitFor(() -> !live.<Boolean>of("rescuer", p -> p.busy), "the talk's end");
            assertFalse(drunk(live), "Joe sober");
            assertEquals(2, beers(live), "the beer he drank first back, beside the one left");
        }
    }

    @Test
    void threeBeersMakeJoeDrunk(@TempDir Path dir) throws Exception {
        try (ContentLiveWorld live = ContentLiveWorld.boot(dir, "uranium.conf", Map.of(), new ContentLiveWorld.Character("rescuer", 10, 120, 648));
                ContentLiveWorld.Client client = live.logIn("rescuer")) {
            offer(live, client, "You hand two more beers to the guard");
            ContentLiveWorld.waitFor(() -> drunk(live), "Joe drunk");
            assertTrue(drunk(live), "Joe drunk");
            assertEquals(0, beers(live), "the three beers taken");
            assertTrue(client.text().contains("Of course, it must be tough being here without a drink"), "Jagex's line");
            assertFalse(client.text().contains("it might be tough"), "not upstream's");
        }
    }
}
