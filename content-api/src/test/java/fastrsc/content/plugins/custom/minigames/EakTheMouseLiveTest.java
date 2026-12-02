package fastrsc.content.plugins.custom.minigames;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertNotNull;

import fastrsc.server.ContentLiveWorld;
import fastrsc.server.login.Logins;
import fastrsc.server.model.player.Item;
import fastrsc.server.model.player.Player;
import java.nio.ByteBuffer;
import java.nio.file.Path;
import java.util.Map;
import org.junit.jupiter.api.Tag;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

/**
 * Mice to Meet You's side quest keeps its stage as an Integer, a deliberate deviation (design §2, U155): Eak used on a
 * rat with his friends restored writes 3, and the next use reads it. Upstream writes it with {@code store(key, 3)}, a
 * Long (EakTheMouse.java:231, Cache.java:74-76), and every read of it is a getInt, which throws on a Long
 * (EakTheMouse.java:211, Cache.java:87-100). On a live Cabbage world with its content over sockets, in a JVM of its own
 * as Cabbage's skill table is not Uranium's ({@code :content-api:cabbageTest}); runs only with
 * {@code -Dfastrsc.dataRoot}.
 */
@Tag("cabbage")
class EakTheMouseLiveTest {

    private static final int USER = 10;
    /** {@code ItemId.EAK_THE_MOUSE}. */
    private static final int EAK_THE_MOUSE = 1495;
    /** {@code NpcId.RAT_LVL8}. */
    private static final int RAT = 19;
    private static final String SIDE_QUEST = "restore_friends_sidequest";

    @Test
    void theSideQuestsStageIsReadBack(@TempDir Path dir) throws Exception {
        try (ContentLiveWorld live = ContentLiveWorld.boot(dir, "rsccabbage.conf", Map.of(), new ContentLiveWorld.Character("keeper", USER, 120, 648));
                ContentLiveWorld.Client client = live.logIn("keeper")) {
            int slot = live.call(world -> {
                Player p = world.onlinePlayer.apply(Logins.usernameToHash("keeper"));
                p.inventory.add(new Item(EAK_THE_MOUSE, 1, false, false));
                // Death has put in the paperwork (Death.java:390-391).
                p.cache.put(SIDE_QUEST, 1);
                return p.inventory.size() - 1;
            });
            int[] rat = live.besideNpc("keeper", RAT);
            assertNotNull(rat, "a rat");
            live.ticks(2);

            client.send(135, ByteBuffer.allocate(4).putShort((short) rat[0]).putShort((short) slot).array());
            ContentLiveWorld.waitFor(() -> client.text().contains("Eak jumps out to embrace their lost friend"), "Eak finds a friend");
            ContentLiveWorld.waitFor(() -> live.of("keeper", p -> p.cache.get(SIDE_QUEST) != null && !p.cache.get(SIDE_QUEST).equals(1)),
                    "the side quest's stage written");
            Object stage = live.of("keeper", p -> p.cache.get(SIDE_QUEST));
            assertEquals(Integer.valueOf(3), stage, "the stage an Integer, as getInt reads it");

            // Any rat is a friend found before; the first has roamed since, so the keeper stands beside one again.
            rat = live.besideNpc("keeper", RAT);
            assertNotNull(rat, "a rat");
            live.ticks(2);
            client.send(135, ByteBuffer.allocate(4).putShort((short) rat[0]).putShort((short) slot).array());
            ContentLiveWorld.waitFor(() -> client.text().contains("Eak and their friend engage in an exchange of high pitched squeaks"),
                    "the friends found before");
        }
    }
}
