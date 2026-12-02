package fastrsc.server;

import static org.junit.jupiter.api.Assumptions.assumeTrue;

import fastrsc.server.login.SkillTable;
import fastrsc.server.model.GameWorld;
import fastrsc.server.model.player.Player;
import fastrsc.server.rng.Streams;
import fastrsc.world.WorldImage;
import fastrsc.world.config.ConfSettings;
import fastrsc.world.config.ConfigParser;
import fastrsc.world.config.ServerConfig;
import java.io.IOException;
import java.nio.file.Files;
import java.nio.file.Path;

/** A world of the data root's conf with no server around it, for the tests that need one: {@code -Dfastrsc.dataRoot}. */
public final class TestWorld {

    private TestWorld() {}

    /** The data root, or the test skipped without one. */
    public static Path dataRoot() {
        String root = System.getProperty("fastrsc.dataRoot");
        assumeTrue(root != null && Files.isDirectory(Path.of(root)), "needs -Dfastrsc.dataRoot");
        return Path.of(root);
    }

    public static GameWorld of(String conf) throws IOException {
        return of(conf, java.util.Map.of());
    }

    public static GameWorld of(String conf, java.util.Map<String, String> overrides) throws IOException {
        Path dataRoot = dataRoot();
        ServerConfig config = ConfigParser.parse(ConfSettings.empty().read(dataRoot.resolve("connections.conf"))
                .read(dataRoot.resolve(conf)).override(overrides), dataRoot, conf);
        return new GameWorld(config, WorldImage.build(dataRoot, config), Streams.seeded(1), 0, config.game().gameTick());
    }

    /** A logged-in player at ({@code x}, {@code y}) in its region, its levels the minima. */
    public static Player player(GameWorld world, String name, int index, int x, int y) {
        SkillTable skills = SkillTable.of(world.config);
        Player p = new Player(name, fastrsc.server.login.Logins.usernameToHash(name), skills.count(), 0);
        p.index = index;
        p.x = x;
        p.y = y;
        p.loggedIn = true;
        System.arraycopy(skills.minLevels(), 0, p.level, 0, p.level.length);
        System.arraycopy(skills.minLevels(), 0, p.maxLevel, 0, p.maxLevel.length);
        world.regions.moved(p);
        return p;
    }
}
