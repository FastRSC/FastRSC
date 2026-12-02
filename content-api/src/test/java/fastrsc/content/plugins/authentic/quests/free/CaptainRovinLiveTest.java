package fastrsc.content.plugins.authentic.quests.free;

import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertNotNull;

import fastrsc.server.ContentLiveWorld;
import java.nio.ByteBuffer;
import java.nio.file.Path;
import java.util.Map;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

/**
 * Captain Rovin's menu left unanswered ends the dialogue, a deliberate deviation (design §2, U12): upstream looks the answer -1
 * up in its choices and throws (DemonSlayer.java:211). On a live Uranium world with its content and the test capability
 * over sockets, the throw logged; runs only with {@code -Dfastrsc.dataRoot}.
 */
class CaptainRovinLiveTest {

    /** {@code NpcId.CAPTAIN_ROVIN}. */
    private static final int CAPTAIN_ROVIN = 18;

    @Test
    void walkingAwayFromHisMenuEndsTheDialogue(@TempDir Path dir) throws Exception {
        try (ContentLiveWorld live = ContentLiveWorld.boot(dir, "uranium.conf", Map.of(),
                new ContentLiveWorld.Character("visitor", 10, 120, 648));
                ContentLiveWorld.Client client = live.logIn("visitor")) {
            int[] npc = live.besideNpc("visitor", CAPTAIN_ROVIN);
            assertNotNull(npc, "the captain with a free tile beside him");
            live.ticks(3);
            client.send(153, ByteBuffer.allocate(2).putShort((short) npc[0]).array());
            ContentLiveWorld.waitFor(() -> client.text().contains("What about the king?"), "his menu");
            live.ticks(3);
            // A walk away cancels the open menu, which answers -1.
            client.send(187, ByteBuffer.allocate(4).putShort((short) (npc[1] + 1)).putShort((short) npc[2]).array());
            live.ticks(6);
            assertFalse(live.log().contains("content: plugin threw"), live.log());
        }
    }
}
