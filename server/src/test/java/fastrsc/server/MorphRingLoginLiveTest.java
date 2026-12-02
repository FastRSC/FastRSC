package fastrsc.server;

import static org.junit.jupiter.api.Assertions.assertArrayEquals;
import static org.junit.jupiter.api.Assertions.assertNull;
import static org.junit.jupiter.api.Assertions.assertTrue;

import fastrsc.server.model.player.Item;
import java.nio.file.Path;
import java.util.Map;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

/**
 * A morphing ring wielded in the inventory across a relog on a world without the equipment tab: the inventory's load puts
 * each wielded item on in slot order (Inventory.java:45-60), the ring enters the morph (Player.java:3028-3036,
 * :4053-4059), and with no ring in the empty tab (PlayerService.java:282, Player.java:3046-3056) what is wielded behind
 * it shows over the morph. Runs only with {@code -Dfastrsc.dataRoot}.
 */
class MorphRingLoginLiveTest {

    private static final int USER = 10;
    /** {@code ItemId.RING_OF_BUNNY}: wear slot 13, appearance {@code BUNNY_MORPH} 475 (AppearanceId.java:242). */
    private static final int RING_OF_BUNNY = 1486;
    private static final int BUNNY_MORPH = 475;
    /** {@code ItemId.LARGE_IRON_HELMET}, wear slot 0, and {@code IRON_SHORT_SWORD}, wear slot 4 and appearance 49. */
    private static final int LARGE_IRON_HELMET = 6;
    private static final int IRON_SHORT_SWORD = 1;
    private static final int IRON_SHORT_SWORD_APPEARANCE = 49;
    private static final int LARGE_IRON_HELMET_APPEARANCE = 14;
    /** {@code ItemId.RING_OF_RECOIL}: wear slot 13, no appearance. */
    private static final int RING_OF_RECOIL = 1314;

    @Test
    void aMorphingRingWieldedInTheInventoryAtLoginEntersTheMorph(@TempDir Path dir) throws Exception {
        try (LiveWorld live = LiveWorld.boot(dir, "uranium.conf", Map.of(), new LiveWorld.Character("bunny", USER, 120, 648))) {
            try (LiveWorld.Client client = live.logIn("bunny")) {
                live.of("bunny", p -> {
                    p.inventory.add(new Item(LARGE_IRON_HELMET, 1, false, true));
                    p.inventory.add(new Item(RING_OF_BUNNY, 1, false, true));
                    p.inventory.add(new Item(IRON_SHORT_SWORD, 1, false, true));
                    return true;
                });
                live.ticks(2);
                // A logout is refused for the first seconds after a login (Player.java:818): asked until it is taken.
                for (int i = 0; i < 20 && live.online("bunny") != null; i++) {
                    client.send(102);
                    live.ticks(3);
                }
                assertNull(live.online("bunny"), "logged out:\n" + live.log());
            }
            live.ticks(3);
            try (LiveWorld.Client again = live.logIn("bunny")) {
                live.ticks(2);
                assertTrue(!again.closed(), "the login stands");
                int[] shown = new int[12];
                shown[1] = BUNNY_MORPH;
                shown[4] = IRON_SHORT_SWORD_APPEARANCE;
                assertArrayEquals(shown, live.of("bunny", p -> p.wornItems.clone()),
                        "the morph as the body, the helmet before it hidden, the sword behind it shown");
                long wielded = live.of("bunny", p -> p.inventory.stream().filter(i -> i.wielded).count());
                assertTrue(wielded == 3L, "all three stay wielded");
            }
            String log = live.log();
            assertTrue(!log.contains("exception in server tick") && !log.contains("Exception during"), log);
            assertTrue(!log.contains("NOT BUILT, contained: "), log);
        }
    }

    /**
     * A ring with no appearance wielded in the inventory loads as wielded and changes nothing shown,
     * a deliberate deviation (design §2, U162):
     * upstream's load throws in {@code exitMorph} (Player.java:3037-3039, :4078) and the login fails.
     */
    @Test
    void aPlainRingWieldedInTheInventoryAtLoginLoadsAsWielded(@TempDir Path dir) throws Exception {
        try (LiveWorld live = LiveWorld.boot(dir, "uranium.conf", Map.of(), new LiveWorld.Character("ringed", USER, 120, 648))) {
            try (LiveWorld.Client client = live.logIn("ringed")) {
                live.of("ringed", p -> {
                    p.inventory.add(new Item(LARGE_IRON_HELMET, 1, false, true));
                    p.inventory.add(new Item(RING_OF_RECOIL, 1, false, true));
                    p.inventory.add(new Item(IRON_SHORT_SWORD, 1, false, true));
                    return true;
                });
                live.ticks(2);
                // A logout is refused for the first seconds after a login (Player.java:818): asked until it is taken.
                for (int i = 0; i < 20 && live.online("ringed") != null; i++) {
                    client.send(102);
                    live.ticks(3);
                }
                assertNull(live.online("ringed"), "logged out:\n" + live.log());
            }
            live.ticks(3);
            try (LiveWorld.Client again = live.logIn("ringed")) {
                live.ticks(2);
                assertTrue(!again.closed(), "the login stands");
                int[] shown = live.of("ringed", p -> p.wornItems.clone());
                int[] base = live.of("ringed", p -> new int[] {p.headSprite, p.bodySprite, 3});
                int[] expected = new int[12];
                expected[0] = LARGE_IRON_HELMET_APPEARANCE;
                expected[1] = base[1];
                expected[2] = base[2];
                expected[4] = IRON_SHORT_SWORD_APPEARANCE;
                assertArrayEquals(expected, shown, "the helmet and the sword shown over the player's own body and legs");
                long wielded = live.of("ringed", p -> p.inventory.stream().filter(i -> i.wielded).count());
                assertTrue(wielded == 3L, "all three stay wielded");
            }
            String log = live.log();
            assertTrue(!log.contains("exception in server tick") && !log.contains("Exception during"), log);
            assertTrue(!log.contains("NOT BUILT, contained: "), log);
        }
    }
}
