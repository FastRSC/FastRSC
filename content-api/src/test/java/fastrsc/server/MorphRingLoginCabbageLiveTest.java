package fastrsc.server;

import static org.junit.jupiter.api.Assertions.assertArrayEquals;
import static org.junit.jupiter.api.Assertions.assertTrue;

import fastrsc.server.model.player.Item;
import java.nio.file.Path;
import java.util.Map;
import org.junit.jupiter.api.Tag;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

/**
 * A morphing ring worn across a relog on a live Cabbage world, which has the equipment tab: the load shows no other worn
 * item and enters the morph (PlayerService.java:252-281, Player.java:4053-4059). Runs only with {@code -Dfastrsc.dataRoot}.
 */
@Tag("cabbage")
class MorphRingLoginCabbageLiveTest {

    private static final int USER = 10;
    /** {@code ItemId.RING_OF_BUNNY}: wear slot 13, appearance {@code BUNNY_MORPH} 475 (AppearanceId.java:242). */
    private static final int RING_OF_BUNNY = 1486;
    private static final int BUNNY_MORPH = 475;
    /** {@code ItemId.LARGE_IRON_HELMET}, wear slot 0, and {@code IRON_SHORT_SWORD}, wear slot 4. */
    private static final int LARGE_IRON_HELMET = 6;
    private static final int IRON_SHORT_SWORD = 1;

    @Test
    void aMorphingRingWornAtLoginShowsTheMorphAlone(@TempDir Path dir) throws Exception {
        try (ContentLiveWorld live = ContentLiveWorld.boot(dir, "rsccabbage.conf", Map.of(), new ContentLiveWorld.Character("bunny", USER, 120, 648))) {
            try (ContentLiveWorld.Client client = live.logIn("bunny")) {
                live.of("bunny", p -> {
                    p.equipment[0] = new Item(LARGE_IRON_HELMET, 1, false, true);
                    p.equipment[4] = new Item(IRON_SHORT_SWORD, 1, false, true);
                    p.equipment[13] = new Item(RING_OF_BUNNY, 1, false, true);
                    return true;
                });
                live.ticks(2);
                // A logout is refused for the first seconds after a login (Player.java:818): asked until it is taken.
                for (int i = 0; i < 20 && live.of("bunny", p -> p) != null; i++) {
                    client.send(102);
                    live.ticks(3);
                }
                assertTrue(live.of("bunny", p -> p) == null, "logged out:\n" + live.log());
            }
            live.ticks(3);
            try (ContentLiveWorld.Client again = live.logIn("bunny")) {
                live.ticks(2);
                assertTrue(!again.text().isEmpty(), "the login is answered");
                int[] shown = new int[12];
                shown[1] = BUNNY_MORPH;
                assertArrayEquals(shown, live.of("bunny", p -> p.wornItems.clone()), "the morph as the body, every other slot empty");
                boolean worn = live.of("bunny", p -> p.equipment[0] != null && p.equipment[4] != null && p.equipment[13] != null);
                assertTrue(worn, "what is worn stays worn");
            }
            String log = live.log();
            assertTrue(!log.contains("exception in server tick") && !log.contains("Exception during"), log);
            assertTrue(!log.contains("NOT BUILT, contained: "), log);
        }
    }
}
