package fastrsc.server.view;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertTrue;
import static org.junit.jupiter.api.Assumptions.assumeTrue;

import fastrsc.server.login.SkillTable;
import fastrsc.server.model.GameWorld;
import fastrsc.server.model.player.Player;
import fastrsc.server.rng.Streams;
import fastrsc.world.WorldImage;
import fastrsc.world.config.ConfSettings;
import fastrsc.world.config.ConfigParser;
import fastrsc.world.config.ServerConfig;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.HashSet;
import java.util.List;
import java.util.Set;
import org.junit.jupiter.api.Test;

/**
 * 300 players in one viewer's view, a deliberate deviation (design §2, U45): the view never passes the client's count,
 * 255 for the custom client and 251 for an authentic one, the count it sends never wraps, and the players past it wait,
 * unsent, until others leave. Runs only with {@code -Dfastrsc.dataRoot}.
 */
class CrowdedViewTest {

    @Test
    void a_custom_clients_view_of_300_shows_255_and_takes_the_rest_as_others_leave() throws Exception {
        crowd(null, 255, 6);
    }

    @Test
    void an_authentic_clients_view_of_300_shows_251_and_takes_the_rest_as_others_leave() throws Exception {
        crowd(fastrsc.server.protocol.ClientProfile.of(235, fastrsc.server.protocol.ClientProfile.LoginLimits.NONE, false), 251, 5);
    }

    /** The crowd of 300 about a viewer of {@code profile}, null for the default, whose view holds {@code cap}. */
    private static void crowd(fastrsc.server.protocol.ClientProfile profile, int cap, int offsetBits) throws Exception {
        String root = System.getProperty("fastrsc.dataRoot");
        assumeTrue(root != null && Files.isDirectory(Path.of(root)), "needs -Dfastrsc.dataRoot");
        Path dataRoot = Path.of(root);
        String conf = "uranium.conf";
        ServerConfig config = ConfigParser.parse(ConfSettings.empty().read(dataRoot.resolve("connections.conf"))
                .read(dataRoot.resolve(conf)), dataRoot, conf);
        GameWorld world = new GameWorld(config, WorldImage.build(dataRoot, config), Streams.seeded(1), 0, config.game().gameTick());
        SkillTable skills = SkillTable.of(config);
        List<Player> players = new ArrayList<>();
        for (int i = 0; i <= 300; i++) {
            Player p = new Player("crowd" + i, 1000 + i, skills.count(), 0);
            p.index = i;
            p.x = 120 + i % 5;
            p.y = 648 + i / 60;
            p.loggedIn = true;
            System.arraycopy(skills.minLevels(), 0, p.maxLevel, 0, p.maxLevel.length);
            world.regions.moved(p);
            players.add(p);
        }
        Player viewer = players.get(0);
        if (profile != null) {
            viewer.profile = profile;
        }
        ViewUpdater view = new ViewUpdater(world);

        int[] first = update(view, viewer, offsetBits);
        assertEquals(0, first[0], "known before");
        assertEquals(cap, first[1], "added");
        assertEquals(cap, viewer.view.players.size());
        Set<Player> shown = new HashSet<>();
        viewer.view.players.forEach(shown::add);

        int[] second = update(view, viewer, offsetBits);
        assertEquals(cap, second[0], "the count stays, not wrapped");
        assertEquals(0, second[1], "nobody waiting is added to a full view");
        assertEquals(cap, viewer.view.players.size());

        List<Player> leaving = new ArrayList<>();
        for (Player p : viewer.view.players) {
            if (leaving.size() < 10) {
                leaving.add(p);
            }
        }
        for (Player p : leaving) {
            p.loggedIn = false;
        }
        int[] third = update(view, viewer, offsetBits);
        assertEquals(cap, third[0]);
        assertEquals(10, third[1], "as many waiting added as left");
        assertEquals(cap, viewer.view.players.size());
        for (Player p : viewer.view.players) {
            assertTrue(p.loggedIn, p.username + " is online");
            if (!shown.contains(p)) {
                assertTrue(p.index > cap, p.username + " waited");
            }
        }
    }

    /**
     * One view update of {@code viewer}: its SEND_PLAYER_COORDS' known count and how many players it adds, each added
     * player's offsets {@code offsetBits} wide.
     */
    private static int[] update(ViewUpdater view, Player viewer, int offsetBits) {
        view.startUpdates();
        view.sendUpdatePackets(viewer);
        byte[] out = viewer.out.take();
        assertEquals(191, out[2] & 0xFF, "the first frame is the player coordinates");
        int length = (out[0] & 0xFF) << 8 | out[1] & 0xFF;
        Bits b = new Bits(out, 3, length);
        b.read(11);
        b.read(13);
        b.read(4);
        int known = b.read(8);
        for (int i = 0; i < known; i++) {
            if (b.read(1) == 1) {
                if (b.read(1) == 1) {
                    if (b.read(2) != 3) {
                        b.read(2);
                    }
                } else {
                    b.read(3);
                }
            }
        }
        int added = 0;
        while (b.left() >= 11 + 2 * offsetBits + 4) {
            b.read(11);
            b.read(offsetBits);
            b.read(offsetBits);
            b.read(4);
            added++;
        }
        return new int[] {known, added};
    }

    /** The custom client's bit reader over a frame's payload. */
    private static final class Bits {
        private final byte[] b;
        private int at;
        private final int end;

        Bits(byte[] b, int from, int frameLength) {
            this.b = b;
            this.at = from * 8;
            this.end = frameLength * 8;
        }

        int left() {
            return end - at;
        }

        int read(int n) {
            int v = 0;
            for (int i = 0; i < n; i++, at++) {
                v = v << 1 | (b[at >> 3] >> (7 - (at & 7))) & 1;
            }
            return v;
        }
    }
}
