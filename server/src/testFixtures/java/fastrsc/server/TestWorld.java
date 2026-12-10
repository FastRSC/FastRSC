package fastrsc.server;


import fastrsc.server.login.SkillTable;
import fastrsc.server.model.GameWorld;
import fastrsc.server.model.player.Player;
import fastrsc.server.rng.Streams;
import fastrsc.testing.TestInputs;
import fastrsc.world.WorldImage;
import fastrsc.world.config.ConfSettings;
import fastrsc.world.config.ConfigParser;
import fastrsc.world.config.ServerConfig;
import java.io.IOException;
import java.nio.file.Path;

/** A world of the data root's conf with no server around it, for the tests that need one: {@code -Dfastrsc.dataRoot}. */
public final class TestWorld {

    private TestWorld() {}

    /** The data root, {@code -Dfastrsc.dataRoot}. */
    public static Path dataRoot() {
        return TestInputs.dataRoot();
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
        return player(world, name, index, x, y, 0);
    }

    /** {@link #player}, with {@code prayers} prayers to have on or off. */
    public static Player player(GameWorld world, String name, int index, int x, int y, int prayers) {
        SkillTable skills = SkillTable.of(world.config);
        Player p = new Player(name, fastrsc.server.login.Logins.usernameToHash(name), skills.count(), prayers);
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
