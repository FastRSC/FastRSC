package fastrsc.content.api.model.world;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertNotNull;
import static org.junit.jupiter.api.Assertions.assertTrue;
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
import fastrsc.world.spawn.SceneryLoc;
import java.io.IOException;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.List;
import java.util.Map;
import org.junit.jupiter.api.Test;

/**
 * {@code World.delayedSpawnObject} (World.java:189-198) as a depletable fishing spot calls it (Fishing.java:376-393): the
 * spot replaced by the depleted rock, then put back after its respawn time, its tile fully blocked again when the call
 * forces it and left open when not. On a world image of the data root's Uranium, with no server around it.
 * Runs only with {@code -Dfastrsc.dataRoot}.
 */
class DelayedSpawnObjectTest {

    private static final int FULL_BLOCK_C = 64;
    /** Fishing.java:33: what a depleted spot becomes, a stone pebble, which blocks fully (GameObjectDef.xml). */
    private static final int DEPLETED_FISH_ROCK_ID = 668;

    @Test
    void a_respawn_forcing_a_full_block_blocks_the_tile_and_one_not_forcing_it_does_not() throws IOException {
        String root = System.getProperty("fastrsc.dataRoot");
        assumeTrue(root != null && Files.isDirectory(Path.of(root)), "needs -Dfastrsc.dataRoot");
        Path dataRoot = Path.of(root);
        String conf = "uranium.conf";
        ConfSettings raw = ConfSettings.empty().read(dataRoot.resolve("connections.conf")).read(dataRoot.resolve(conf));
        ServerConfig config = ConfigParser.parse(raw, dataRoot, conf);
        // No store: the world image and the events are all this test boots.
        Settings settings = Settings.read(raw, config.game().gameTick(), true);
        GameWorld engine = new GameWorld(config, WorldImage.build(dataRoot, config), Streams.seeded(1), 0, settings.durationTick());
        engine.populate();
        World world = world(engine, settings, dataRoot);

        // Fishing spots ("fish", GameObjectDef.xml), whose definition blocks nothing, on water, which blocks fully.
        List<SceneryLoc> spots = engine.image.spawns().scenery().stream()
                .filter(o -> o.type() == 0 && engine.image.definitions().scenery(o.id()).name().equals("fish")
                        && engine.image.definitions().scenery(o.id()).type() != 1)
                .limit(2).toList();
        assertEquals(2, spots.size(), "two fishing spots");
        int respawnMs = 3 * config.game().gameTick();
        for (int i = 0; i < 2; i++) {
            SceneryLoc spot = spots.get(i);
            boolean force = i == 0;
            assertEquals(FULL_BLOCK_C, engine.traversalMask(spot.x(), spot.y()) & FULL_BLOCK_C, "spot " + spot + " on a blocked tile");
            Point at = Point.location(spot.x(), spot.y());
            GameObject object = world.getRegionManager().getRegion(at).getGameObject(at, null);
            assertNotNull(object, "the spot at " + at);
            world.replaceGameObject(object, new GameObject(world, at, DEPLETED_FISH_ROCK_ID, object.getDirection(), object.getType()));
            world.delayedSpawnObject(object.getLoc(), respawnMs, force);
            assertEquals(DEPLETED_FISH_ROCK_ID, world.getRegionManager().getRegion(at).getGameObject(at, null).getID());
            // DelayedEvent's delay in whole ticks, rounded up: the third event phase puts the spot back.
            for (int phase = 0; phase < 3; phase++) {
                assertEquals(DEPLETED_FISH_ROCK_ID, world.getRegionManager().getRegion(at).getGameObject(at, null).getID(), "phase " + phase);
                engine.events.runNonPlayer();
                engine.events.cleanup();
            }
            assertEquals(spot.id(), world.getRegionManager().getRegion(at).getGameObject(at, null).getID(), "the spot back");
            // The spot's registration takes the pebble off first, and the pebble's full block with it, the water's too
            // (World.java:493-495, :792-793): only the forced block puts it back.
            assertEquals(force ? FULL_BLOCK_C : 0, engine.traversalMask(spot.x(), spot.y()) & FULL_BLOCK_C, "spot " + spot + ", forced " + force);
            assertTrue(object.isRemoved());
        }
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
