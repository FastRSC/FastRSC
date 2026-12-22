package fastrsc.content.plugins.authentic.quests.members.digsite;

import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertNotNull;
import static org.junit.jupiter.api.Assertions.assertTrue;

import fastrsc.server.ContentLiveWorld;
import fastrsc.server.model.player.Item;
import fastrsc.world.spawn.SceneryLoc;
import java.nio.ByteBuffer;
import java.nio.file.Path;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

/**
 * A trowel on the Digsite's training soil gives nothing on its "nothing" rolls, a deliberate deviation (design §2, U11).
 * On a live Uranium world with its content and the test capability over sockets; needs {@code -Dfastrsc.dataRoot}.
 */
class DigsiteTrowelLiveTest {

    /** {@code ItemId.TROWEL}. */
    private static final int TROWEL = 1145;
    /** Digs at most: a nothing roll is two in seven (DigsiteDigAreas.java:26). */
    private static final int DIGS = 25;

    @Test
    void theTrainingAreasNothingRollsGiveNothing(@TempDir Path dir) throws Exception {
        try (ContentLiveWorld live = ContentLiveWorld.boot(dir, "uranium.conf", ContentLiveWorld.FAST,
                new ContentLiveWorld.Character("digger", 10, 120, 648));
                ContentLiveWorld.Client client = live.logIn("digger")) {
            // A soil (1065 to 1067) in the training areas (DigsiteDigAreas.java:113), the digger on a free tile beside it.
            int[] soil = live.call(world -> {
                for (SceneryLoc o : world.image.spawns().scenery()) {
                    boolean training = o.x() >= 13 && o.x() <= 17 && o.y() >= 526 && o.y() <= 529
                            || o.x() >= 24 && o.x() <= 27 && o.y() >= 526 && o.y() <= 529;
                    if (o.id() >= 1065 && o.id() <= 1067 && training) {
                        for (int[] d : new int[][] {{0, 1}, {0, -1}, {1, 0}, {-1, 0}}) {
                            int x = o.x() + d[0];
                            int y = o.y() + d[1];
                            boolean free = world.traversalMask(x, y) == 0;
                            boolean inArea = x >= 13 && x <= 17 && y >= 526 && y <= 529 || x >= 24 && x <= 27 && y >= 526 && y <= 529;
                            if (free && inArea) {
                                var p = world.onlinePlayer.apply(fastrsc.server.login.Logins.usernameToHash("digger"));
                                p.x = x;
                                p.y = y;
                                world.regions.moved(p);
                                p.inventory.add(new Item(TROWEL, 1, false, false));
                                return new int[] {o.x(), o.y()};
                            }
                        }
                    }
                }
                return null;
            });
            assertNotNull(soil, "training soil with a free tile beside it");
            live.ticks(2);
            // "You find nothing" begins both nothing rolls' lines (DigsiteDigAreas.java:41, :43).
            for (int i = 0; i < DIGS && !client.text().contains("You find nothing"); i++) {
                int before = count(client.text(), "You dig with the trowel...");
                client.send(115, ByteBuffer.allocate(6).putShort((short) soil[0]).putShort((short) soil[1]).putShort((short) 0).array());
                ContentLiveWorld.waitFor(() -> count(client.text(), "You dig with the trowel...") > before, "dig " + i);
                // A dig sent while the last one's script still runs is refused (ItemUseOnObject.java:90-93); ticks
                // skipped on a loaded machine count toward live.ticks but not toward the script's delay.
                ContentLiveWorld.waitFor(() -> !live.<Boolean>of("digger", p -> p.busy), "dig " + i + "'s end");
            }
            assertTrue(client.text().contains("You find nothing"), "a nothing roll in " + DIGS + " digs");
            live.ticks(3);
            assertFalse(live.log().contains("content: plugin threw"), live.log());
        }
    }

    private static int count(String text, String line) {
        int n = 0;
        for (int at = text.indexOf(line); at >= 0; at = text.indexOf(line, at + 1)) {
            n++;
        }
        return n;
    }
}
