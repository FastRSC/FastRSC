package fastrsc.content.api.model.world;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertNotNull;
import static org.junit.jupiter.api.Assertions.assertSame;
import static org.junit.jupiter.api.Assumptions.assumeTrue;

import fastrsc.content.api.Server;
import fastrsc.content.api.ServerConfiguration;
import fastrsc.content.api.external.EntityHandler;
import fastrsc.content.api.model.Point;
import fastrsc.content.api.model.entity.GameObject;
import fastrsc.server.Settings;
import fastrsc.server.action.Content;
import fastrsc.server.model.GameWorld;
import fastrsc.server.rng.Streams;
import fastrsc.world.WorldImage;
import fastrsc.world.config.ConfSettings;
import fastrsc.world.config.ConfigParser;
import fastrsc.world.config.ServerConfig;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.List;
import java.util.Map;
import org.junit.jupiter.api.BeforeEach;
import org.junit.jupiter.api.Test;

/**
 * A scenery's tile has one pending respawn of it, a deliberate deviation (design §2, U237): a rock emptied again before
 * it is back comes back once, its second emptying's time after that emptying, where upstream's events allow many
 * (DelayedEvent.java:12), so it came back on the first's time and was registered again on the second's (World.java:189-198,
 * Functions.java:591-596). On a world image of the data root's Uranium, with no server around it. Runs only with
 * {@code -Dfastrsc.dataRoot}.
 */
class OnePendingRespawnTest {

    private static final int EMPTY_ROCK = 98;
    /** Rimmington's copper (100, ObjectMining.xml). */
    private static final Point COPPER = Point.location(309, 635);

    private GameWorld engine;
    private World world;

    @BeforeEach
    void boot() throws Exception {
        String root = System.getProperty("fastrsc.dataRoot");
        assumeTrue(root != null && Files.isDirectory(Path.of(root)), "needs -Dfastrsc.dataRoot");
        Path dataRoot = Path.of(root);
        String conf = "uranium.conf";
        ConfSettings raw = ConfSettings.empty().read(dataRoot.resolve("connections.conf")).read(dataRoot.resolve(conf));
        ServerConfig config = ConfigParser.parse(raw, dataRoot, conf);
        Settings settings = Settings.read(raw, config.game().gameTick(), true);
        engine = new GameWorld(config, WorldImage.build(dataRoot, config), Streams.seeded(1), 0, settings.durationTick());
        engine.populate();
        world = world(engine, settings, dataRoot);
    }

    private GameObject at() {
        return world.getRegionManager().getRegion(COPPER).getGameObject(COPPER, null);
    }

    /** One event phase, as a tick runs them. */
    private void phase() {
        engine.events.runNonPlayer();
        engine.events.cleanup();
    }

    /** The rock emptied as Mining's changeloc does: the empty rock in its place and its respawn in {@code ticks}. */
    private void empty(GameObject rock, int ticks) {
        world.replaceGameObject(at(), new GameObject(world, COPPER, EMPTY_ROCK, rock.getDirection(), rock.getType()));
        world.delayedSpawnObject(rock.getLoc(), ticks * engine.config.game().gameTick());
    }

    @Test
    void aRockEmptiedAgainComesBackOnceOnItsSecondTime() {
        GameObject rock = at();
        assertNotNull(rock, "the copper at " + COPPER);
        assertEquals(100, rock.getID());
        empty(rock, 10);
        for (int i = 0; i < 4; i++) {
            phase();
        }
        empty(rock, 10);
        for (int i = 0; i < 9; i++) {
            phase();
            assertEquals(EMPTY_ROCK, at().getID(), "empty at phase " + (i + 1) + " after the second emptying");
        }
        phase();
        GameObject back = at();
        assertEquals(100, back.getID(), "back at the second emptying's tenth phase");
        for (int i = 0; i < 20; i++) {
            phase();
        }
        assertSame(back, at(), "the rock not registered again");
    }

    /** Another scenery's respawn for the tile is its own: both run, as upstream's. */
    @Test
    void anotherScenerysRespawnForTheTileIsKept() {
        GameObject rock = at();
        empty(rock, 10);
        world.delayedSpawnObject(new fastrsc.content.api.external.GameObjectLoc(EMPTY_ROCK, COPPER.getX(), COPPER.getY(),
                rock.getDirection(), rock.getType()), 5 * engine.config.game().gameTick());
        for (int i = 0; i < 10; i++) {
            phase();
        }
        assertEquals(100, at().getID(), "the rock's respawn ran too");
    }

    /** The content API's world over {@code engine}, as {@code ContentModule} makes it, with only what this test reaches. */
    private static World world(GameWorld engine, Settings settings, Path dataRoot) {
        fastrsc.content.api.constants.Skill.init(engine.skills.names());
        ServerConfiguration config = new ServerConfiguration(engine.config, settings);
        Server server = new Server(config, new EntityHandler(engine.image.definitions()),
                new fastrsc.content.api.event.rsc.handler.GameEventHandler(engine.events),
                new fastrsc.content.api.util.languages.I18NService(dataRoot),
                new fastrsc.content.api.constants.Constants(new fastrsc.content.api.constants.Skills(engine.skills)));
        Content.Engine handlers = new Content.Engine(engine, settings, null, null, null, null, i -> null, List::of, List.of(), Map.of(),
                dataRoot, null, null, null, null, null);
        return new World(server, handlers);
    }
}
