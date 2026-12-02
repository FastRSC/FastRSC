package fastrsc.content.api.event.custom;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assumptions.assumeTrue;

import fastrsc.content.api.Server;
import fastrsc.content.api.ServerConfiguration;
import fastrsc.content.api.external.EntityHandler;
import fastrsc.content.api.model.Point;
import fastrsc.content.api.model.world.World;
import fastrsc.server.Settings;
import fastrsc.server.action.Content;
import fastrsc.server.model.GameWorld;
import fastrsc.server.model.Npc;
import fastrsc.server.rng.Streams;
import fastrsc.world.WorldImage;
import fastrsc.world.config.ConfSettings;
import fastrsc.world.config.ConfigParser;
import fastrsc.world.config.ServerConfig;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.List;
import java.util.Map;
import org.junit.jupiter.api.Test;

/**
 * The hourly NPC loot event's NPCs live their lifetime in minutes, a deliberate deviation (design §2, U44): upstream hands the
 * loot event milliseconds (HourlyNpcLootEvent.java:46), which it multiplies again as minutes in {@code int}
 * (NpcLootEvent.java:156, :170), so a lifetime of two minutes wraps negative and its NPCs go at once. On a world image of
 * the data root's Uranium, with no server around it. Runs only with {@code -Dfastrsc.dataRoot}.
 */
class NpcLootLifetimeTest {

    /** {@code NpcId.CHICKEN}. */
    private static final int CHICKEN = 3;

    @Test
    void twoMinutesLastTwoMinutes() throws Exception {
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

        new HourlyNpcLootEvent(world, 1, null, Point.location(120, 648), CHICKEN, 1, 10, 1, 2).action();
        long ticks = (long) Math.ceil(2 * 60000.0 / engine.gameTick);
        for (long phase = 0; phase < ticks - 1; phase++) {
            engine.events.runNonPlayer();
            engine.events.cleanup();
        }
        assertEquals(1, lootChickens(engine), "in the world until its two minutes are up");
        for (int phase = 0; phase < 3; phase++) {
            engine.events.runNonPlayer();
            engine.events.cleanup();
        }
        assertEquals(0, lootChickens(engine), "gone after them");
    }

    /** The chickens near the event's point that will not respawn and are not going: the loot event's. */
    private static int lootChickens(GameWorld engine) {
        int n = 0;
        for (Npc npc : engine.npcs) {
            if (npc != null && npc.id == CHICKEN && !npc.removed && !npc.killed && !npc.unregistering && Math.abs(npc.x - 120) <= 2
                    && Math.abs(npc.y - 648) <= 2
                    && !npc.shouldRespawn) {
                n++;
            }
        }
        return n;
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
