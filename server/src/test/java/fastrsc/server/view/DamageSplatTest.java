package fastrsc.server.view;

import static org.junit.jupiter.api.Assertions.assertArrayEquals;
import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertNull;
import static org.junit.jupiter.api.Assumptions.assumeTrue;

import fastrsc.server.login.SkillTable;
import fastrsc.server.model.GameWorld;
import fastrsc.server.model.Mob;
import fastrsc.server.model.player.Player;
import fastrsc.server.rng.Streams;
import fastrsc.world.WorldImage;
import fastrsc.world.config.ConfSettings;
import fastrsc.world.config.ConfigParser;
import fastrsc.world.config.ServerConfig;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.Arrays;
import org.junit.jupiter.api.Test;

/**
 * A damage splat below 0, as {@code ::hp} raising the hits sets one (Admins.java:1370): the update carries it as a byte,
 * as upstream writes the {@code Damage} it holds (GameStateUpdater.java:804-811). Runs only with {@code -Dfastrsc.dataRoot}.
 */
class DamageSplatTest {

    @Test
    void a_damage_below_zero_is_sent_and_none_is_not() throws Exception {
        String root = System.getProperty("fastrsc.dataRoot");
        assumeTrue(root != null && Files.isDirectory(Path.of(root)), "needs -Dfastrsc.dataRoot");
        Path dataRoot = Path.of(root);
        String conf = "uranium.conf";
        ServerConfig config = ConfigParser.parse(ConfSettings.empty().read(dataRoot.resolve("connections.conf"))
                .read(dataRoot.resolve(conf)), dataRoot, conf);
        GameWorld world = new GameWorld(config, WorldImage.build(dataRoot, config), Streams.seeded(1), 0, config.game().gameTick());
        SkillTable skills = SkillTable.of(config);
        Player p = new Player("splat", 1000, skills.count(), 0);
        p.index = 3;
        p.x = 120;
        p.y = 648;
        p.loggedIn = true;
        System.arraycopy(skills.minLevels(), 0, p.maxLevel, 0, p.maxLevel.length);
        p.level[SkillTable.HITS] = 15;
        p.maxLevel[SkillTable.HITS] = 20;
        world.regions.moved(p);
        ViewUpdater view = new ViewUpdater(world);

        // The first updates carry the player's own appearance; once they stop, an update carries the damage alone.
        for (int settle = 0; settle < 3; settle++) {
            p.appearanceChanged = false;
            view.startUpdates();
            view.sendUpdatePackets(p);
            p.out.take();
        }
        view.startUpdates();
        view.sendUpdatePackets(p);
        assertNull(frame(p.out.take(), 234), "a settled view");

        p.damageUpdate = -5;
        view.startUpdates();
        view.sendUpdatePackets(p);
        byte[] update = frame(p.out.take(), 234);
        assertEquals(1, (update[0] & 0xFF) << 8 | update[1] & 0xFF, "one update");
        assertArrayEquals(new byte[] {0, 3, 2, -5, 15, 20}, Arrays.copyOfRange(update, 2, 8), "the index, type 2, -5, the hits");

        p.damageUpdate = Mob.NO_DAMAGE;
        view.startUpdates();
        view.sendUpdatePackets(p);
        assertNull(frame(p.out.take(), 234), "no damage, no update");
    }

    /** The payload of the first frame of {@code opcode}, each frame a u16 length counting itself and the opcode. */
    private static byte[] frame(byte[] out, int opcode) {
        for (int at = 0; at < out.length;) {
            int length = (out[at] & 0xFF) << 8 | out[at + 1] & 0xFF;
            if ((out[at + 2] & 0xFF) == opcode) {
                return Arrays.copyOfRange(out, at + 3, at + length);
            }
            at += length;
        }
        return null;
    }
}
