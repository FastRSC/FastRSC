package fastrsc.content.api.io;

import static org.junit.jupiter.api.Assertions.assertArrayEquals;
import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertNotNull;
import static org.junit.jupiter.api.Assertions.assertTrue;
import static org.junit.jupiter.api.Assumptions.assumeTrue;

import fastrsc.content.api.Server;
import fastrsc.content.api.ServerConfiguration;
import fastrsc.content.api.external.EntityHandler;
import fastrsc.content.api.model.world.World;
import fastrsc.server.Settings;
import fastrsc.server.action.Content;
import fastrsc.server.model.GameWorld;
import fastrsc.server.model.WorldObject;
import fastrsc.server.rng.Streams;
import fastrsc.world.WorldImage;
import fastrsc.world.config.ConfSettings;
import fastrsc.world.config.ConfigParser;
import fastrsc.world.config.ServerConfig;
import fastrsc.world.map.Landscape;
import fastrsc.world.map.WorldArea;
import fastrsc.world.map.WorldMap;
import fastrsc.world.spawn.SceneryLoc;
import java.io.IOException;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.List;
import java.util.Map;
import org.junit.jupiter.api.Test;

/**
 * {@code ::reloadworld} built with its collision kept a deliberate deviation (design §2, U120): upstream's reload sets every
 * tile's mask from the map files alone (WorldLoader.java:378, :452-555), so walls, doors and trees stop blocking; this
 * one writes every scenery and boundary in the world onto them again. On a world image of the data root's Uranium, with
 * no server around it. Runs only with {@code -Pfastrsc.dataRoot}.
 */
class ReloadWorldTest {

    private static final int FULL_BLOCK_C = 64;
    private static final int TREE = 0;

    @Test
    void walls_doors_and_trees_still_block_after_a_reload() throws IOException {
        String root = System.getProperty("fastrsc.dataRoot");
        assumeTrue(root != null && Files.isDirectory(Path.of(root)), "needs -Dfastrsc.dataRoot");
        Path dataRoot = Path.of(root);
        String conf = "uranium.conf";
        ConfSettings raw = ConfSettings.empty().read(dataRoot.resolve("connections.conf")).read(dataRoot.resolve(conf));
        ServerConfig config = ConfigParser.parse(raw, dataRoot, conf);
        Settings settings = Settings.read(raw, config.game().gameTick(), true);
        GameWorld engine = new GameWorld(config, WorldImage.build(dataRoot, config), Streams.seeded(1), 0, settings.durationTick());
        engine.populate();
        World world = world(engine, settings, dataRoot);

        int[] boot = masks(engine);
        boolean[] bootProjectiles = projectiles(engine);
        // The map's alone, what upstream's reload leaves: the scenery and boundaries' blocks gone from many tiles.
        Landscape mapOnly = WorldMap.landscape(dataRoot, config, engine.image.definitions());
        int wiped = 0;
        for (int x = 0; x < WorldArea.WIDTH; x++) {
            for (int y = 0; y < WorldArea.HEIGHT; y++) {
                if (mapOnly.traversalMask(x, y) != boot[x * WorldArea.HEIGHT + y]) {
                    wiped++;
                }
            }
        }
        assertTrue(wiped > 10_000, "tiles upstream's reload would change: " + wiped);

        world.getWorldLoader().loadWorld();
        assertArrayEquals(boot, masks(engine), "every tile's mask as the world booted");
        assertArrayEquals(bootProjectiles, projectiles(engine), "every tile's projectile allowance as the world booted");

        // A door taken out and a tree put in since boot: after a reload the tree still blocks, the door's side is open.
        WorldObject door = null;
        for (int r = 0; r < WorldArea.REGIONS && door == null; r++) {
            for (WorldObject o : engine.regions.objects(r)) {
                if (o.type() == 1 && o.direction() == 0 && engine.image.definitions().boundary(o.id()).doorType() == 1
                        && (engine.traversalMask(o.x(), o.y()) & 1) != 0 && (mapOnly.traversalMask(o.x(), o.y()) & 1) == 0) {
                    door = o;
                    break;
                }
            }
        }
        assertNotNull(door, "a door blocking its tile's north side, which the map leaves open");
        engine.sceneryChanges.unregister(door);
        int tx = -1;
        int ty = -1;
        for (int x = 120; x < 140 && tx < 0; x++) {
            for (int y = 640; y < 660; y++) {
                if (engine.traversalMask(x, y) == 0 && engine.sceneryChanges.at(x, y) == null) {
                    tx = x;
                    ty = y;
                    break;
                }
            }
        }
        assertTrue(tx >= 0, "an open tile by Lumbridge");
        engine.sceneryChanges.register(new SceneryLoc(TREE, tx, ty, 0, 0));
        int[] changed = masks(engine);

        world.getWorldLoader().loadWorld();
        assertEquals(FULL_BLOCK_C, engine.traversalMask(tx, ty) & FULL_BLOCK_C, "the tree put in");
        assertEquals(0, engine.traversalMask(door.x(), door.y()) & 1, "the door taken out");
        assertArrayEquals(changed, masks(engine), "every tile's mask as it was before the reload");
    }

    private static int[] masks(GameWorld engine) {
        int[] out = new int[WorldArea.WIDTH * WorldArea.HEIGHT];
        for (int x = 0; x < WorldArea.WIDTH; x++) {
            for (int y = 0; y < WorldArea.HEIGHT; y++) {
                out[x * WorldArea.HEIGHT + y] = engine.traversalMask(x, y);
            }
        }
        return out;
    }

    private static boolean[] projectiles(GameWorld engine) {
        boolean[] out = new boolean[WorldArea.WIDTH * WorldArea.HEIGHT];
        for (int x = 0; x < WorldArea.WIDTH; x++) {
            for (int y = 0; y < WorldArea.HEIGHT; y++) {
                out[x * WorldArea.HEIGHT + y] = engine.collision.projectileAllowed(x, y);
            }
        }
        return out;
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
