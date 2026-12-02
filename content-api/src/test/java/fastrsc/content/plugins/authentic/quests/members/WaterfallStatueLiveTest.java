package fastrsc.content.plugins.authentic.quests.members;

import static org.junit.jupiter.api.Assertions.assertArrayEquals;
import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertNotNull;

import fastrsc.server.ContentLiveWorld;
import fastrsc.world.spawn.SceneryLoc;
import java.nio.ByteBuffer;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.List;
import java.util.Map;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

/**
 * Glarial's amulet opens the Waterfall's statue only with an air, a water and an earth rune placed on each of the six
 * stands, 473 to 478, as Jagex's did; anything less is "nothing happens", with upstream's lines and timing. The quest's
 * reward clears all 18 placements, as Jagex's did. Upstream's check and its clearing loop over {@code y} test {@code i},
 * so neither runs (Waterfall_Quest.java:58-64, :798-805), and the statue opens with no runes placed.
 * A deliberate deviation (design §2, U184).
 * On a live Uranium world over sockets; runs only with {@code -Dfastrsc.dataRoot}.
 */
class WaterfallStatueLiveTest {

    private static final int STATUE = 483;
    private static final int CHALICE = 485;
    private static final int GLARIALS_AMULET = 782;
    private static final int GLARIALS_URN = 805;
    /** {@code Quests.WATERFALL_QUEST}. */
    private static final int WATERFALL = 36;
    /** Where the statue's opening puts the player (Waterfall_Quest.java:819). */
    private static final int OPEN_X = 647;
    private static final int OPEN_Y = 3267;
    private static final int[] RUNES = {32, 33, 34};

    private static List<String> placements(boolean earthOn475) {
        List<String> keys = new ArrayList<>();
        for (int stand = 473; stand <= 478; stand++) {
            for (int rune : RUNES) {
                if (earthOn475 || stand != 475 || rune != 34) {
                    keys.add("waterfall_" + stand + "_" + rune);
                }
            }
        }
        return keys;
    }

    /** The first spawn of the scenery {@code id}, the player put beside it holding {@code item}. */
    private static int[] beside(ContentLiveWorld live, int id, int item, int stage, List<String> placed) throws Exception {
        int[] at = live.call(world -> {
            for (SceneryLoc o : world.image.spawns().scenery()) {
                if (o.id() == id) {
                    var p = world.onlinePlayer.apply(fastrsc.server.login.Logins.usernameToHash("diver"));
                    p.setQuestStage(WATERFALL, stage);
                    p.inventory.clear();
                    p.inventory.add(new fastrsc.server.model.player.Item(item, 1, false, false));
                    placed.forEach(k -> p.cache.put(k, Boolean.TRUE));
                    return new int[] {o.x(), o.y()};
                }
            }
            return null;
        });
        assertNotNull(at, "scenery " + id);
        assertNotNull(live.besideTile("diver", at[0], at[1]), "a free tile beside scenery " + id);
        live.ticks(3);
        return at;
    }

    private static void use(ContentLiveWorld.Client client, int[] at) throws Exception {
        client.send(115, ByteBuffer.allocate(6).putShort((short) at[0]).putShort((short) at[1]).putShort((short) 0).array());
    }

    private static int[] tile(ContentLiveWorld live) throws Exception {
        return live.of("diver", p -> new int[] {p.x, p.y});
    }

    private static void statue(Path dir, List<String> placed, boolean opens) throws Exception {
        try (ContentLiveWorld live = ContentLiveWorld.boot(dir, "uranium.conf", Map.of(), new ContentLiveWorld.Character("diver", 10, 120, 648));
                ContentLiveWorld.Client client = live.logIn("diver")) {
            int[] statue = beside(live, STATUE, GLARIALS_AMULET, 4, placed);
            use(client, statue);
            ContentLiveWorld.waitFor(() -> client.text().contains("you place the amulet around the statue"), "the amulet placed");
            if (opens) {
                ContentLiveWorld.waitFor(() -> client.text().contains("the ground raises up before you"), "the ground raised");
                live.ticks(4);
                assertArrayEquals(new int[] {OPEN_X, OPEN_Y}, tile(live), "let through");
            } else {
                ContentLiveWorld.waitFor(() -> client.text().contains("nothing happens"), "nothing happens");
                live.ticks(6);
                assertFalse(client.text().contains("you hear a loud rumble beneath you"), "no rumble");
            }
        }
    }

    @Test
    void noRunesPlacedOpensNothing(@TempDir Path dir) throws Exception {
        statue(dir, List.of(), false);
    }

    @Test
    void seventeenOfTheEighteenOpenNothing(@TempDir Path dir) throws Exception {
        statue(dir, placements(false), false);
    }

    @Test
    void allEighteenOpenTheWay(@TempDir Path dir) throws Exception {
        statue(dir, placements(true), true);
    }

    @Test
    void theRewardClearsAllEighteen(@TempDir Path dir) throws Exception {
        try (ContentLiveWorld live = ContentLiveWorld.boot(dir, "uranium.conf", Map.of(), new ContentLiveWorld.Character("diver", 10, 120, 648));
                ContentLiveWorld.Client client = live.logIn("diver")) {
            int[] chalice = beside(live, CHALICE, GLARIALS_URN, 4, placements(true));
            use(client, chalice);
            ContentLiveWorld.waitFor(() -> client.text().contains("you have completed the Baxtorian waterfall quest"), "the quest's completion");
            live.ticks(2);
            List<String> left = live.of("diver", p -> placements(true).stream().filter(p.cache::containsKey).toList());
            assertEquals(List.of(), left, "no placement left");
        }
    }
}
