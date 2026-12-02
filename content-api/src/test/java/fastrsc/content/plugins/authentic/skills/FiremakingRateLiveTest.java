package fastrsc.content.plugins.authentic.skills;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertTrue;

import fastrsc.content.api.model.Point;
import fastrsc.server.ContentLiveWorld;
import fastrsc.server.login.Logins;
import fastrsc.server.model.GroundItem;
import fastrsc.server.model.player.Item;
import fastrsc.server.model.player.Player;
import java.nio.ByteBuffer;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.List;
import java.util.Map;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

/**
 * Lighting logs stops failing at level 35, where upstream's stops at 60 (Formulae.java:602-604, :349-360): Jagex's
 * lights from level 40 on never failed in the recordings, a deliberate deviation (design §2, U211). Each light is a
 * tinderbox used on logs on the player's tile (custom opcode 53), each on a tile of its own. On a live Uranium world
 * over sockets, its tick at 40 ms, under ContentLiveWorld's boot seed; runs only with {@code -Dfastrsc.dataRoot}.
 */
class FiremakingRateLiveTest {

    private static final int TINDERBOX = 166;
    private static final int LOGS = 14;
    private static final String CATCHES = "The fire catches and the logs begin to burn";
    private static final String FAILS = "You fail to light a fire";
    private static final Map<String, String> FAST = Map.of("game_tick", "40");

    private static int count(String text, String what) {
        int n = 0;
        for (int i = text.indexOf(what); i >= 0; i = text.indexOf(what, i + what.length())) {
            n++;
        }
        return n;
    }

    /** Open tiles near the start, with no scenery on them. */
    private static List<int[]> tiles(ContentLiveWorld live, int n) throws Exception {
        List<int[]> open = new ArrayList<>();
        for (int dy = -12; dy <= 12 && open.size() < n; dy++) {
            for (int dx = -12; dx <= 12 && open.size() < n; dx++) {
                int x = 120 + dx;
                int y = 648 + dy;
                boolean free = live.call(world -> world.traversalMask(x, y) == 0)
                        && live.content(w -> w.getRegionManager().getRegion(x, y).getGameObject(new Point(x, y)) == null);
                if (free) {
                    open.add(new int[] {x, y});
                }
            }
        }
        assertEquals(n, open.size(), "open tiles near the start");
        return open;
    }

    /** {@code lights} lights at {@code level}: the fires that caught. */
    private static int light(ContentLiveWorld live, ContentLiveWorld.Client client, String name, int level, int lights) throws Exception {
        int caught = 0;
        for (int[] t : tiles(live, lights)) {
            live.call(world -> {
                Player p = world.onlinePlayer.apply(Logins.usernameToHash(name));
                int firemaking = world.skills.index("Firemaking");
                p.level[firemaking] = level;
                p.maxLevel[firemaking] = level;
                p.inventory.clear();
                p.inventory.add(new Item(TINDERBOX, 1, false, false));
                p.x = t[0];
                p.y = t[1];
                world.regions.moved(p);
                GroundItem g = new GroundItem(LOGS, 1, false, p.usernameHash, world.gameTime(), t[0], t[1], null);
                world.ground.add(g);
                world.regions.add(g);
                return null;
            });
            live.ticks(1);
            String before = client.text();
            int ok = count(before, CATCHES);
            int failed = count(before, FAILS);
            client.send(53, ByteBuffer.allocate(8).putShort((short) t[0]).putShort((short) t[1]).putShort((short) 0)
                    .putShort((short) LOGS).array());
            ContentLiveWorld.waitFor(() -> count(client.text(), CATCHES) + count(client.text(), FAILS) > ok + failed,
                    "the light at " + t[0] + "," + t[1]);
            ContentLiveWorld.waitFor(() -> live.of(name, p -> !p.busy), "the light's end");
            caught += count(client.text(), CATCHES) - ok;
        }
        assertFalse(live.log().contains("plugin threw"), live.log());
        return caught;
    }

    private static ContentLiveWorld boot(Path dir, String name) throws Exception {
        return ContentLiveWorld.boot(dir, "uranium.conf", FAST, new ContentLiveWorld.Character(name, 10, 120, 648));
    }

    /** At level 40 upstream's threshold is 191 of 256, so it would fail about 10 of 40; failing stopped at 35, none. */
    @Test
    void everyLightAtLevel40Catches(@TempDir Path dir) throws Exception {
        String name = "firestarter";
        try (ContentLiveWorld live = boot(dir, name); ContentLiveWorld.Client client = live.logIn(name)) {
            assertEquals(40, light(live, client, name, 40, 40));
        }
    }

    /**
     * At level 25 the threshold is 198 of 256, 0.773, where upstream's is 142, 0.555; over 100 lights the bound is
     * about three standard errors of the new rate either side.
     */
    @Test
    void aLightAtLevel25CatchesAboutThreeTimesInFour(@TempDir Path dir) throws Exception {
        String name = "kindler";
        try (ContentLiveWorld live = boot(dir, name); ContentLiveWorld.Client client = live.logIn(name)) {
            int caught = light(live, client, name, 25, 100);
            assertTrue(caught >= 64 && caught <= 90, caught + " of 100 caught");
        }
    }
}
