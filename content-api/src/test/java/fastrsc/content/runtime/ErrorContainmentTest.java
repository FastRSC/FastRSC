package fastrsc.content.runtime;

import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertTrue;

import fastrsc.content.api.Server;
import fastrsc.content.api.ServerConfiguration;
import fastrsc.content.api.external.EntityHandler;
import fastrsc.content.api.model.world.World;
import fastrsc.server.Settings;
import fastrsc.server.action.Content;
import fastrsc.server.action.Triggers.Trigger;
import fastrsc.server.login.Logins;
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
import java.util.List;
import java.util.Map;
import java.util.Set;
import org.junit.jupiter.api.Test;

/**
 * An {@code Error} that a plugin's block or body throws: {@code Method.invoke} hands it over as an
 * {@code InvocationTargetException}, which {@code PluginHandler} catches as any exception. A block's is logged and does
 * not block (PluginHandler.java:203-216); a body's is logged and the plugin is over (:254-272, PluginTask.java:52-63).
 * The registry over a test plugin ({@link fastrsc.content.plugins.runtimetest.ThrowingCommands}) and the default handler,
 * on a world image of the data root's Uranium with no server around it. Needs {@code -Dfastrsc.dataRoot}.
 */
class ErrorContainmentTest {

    private static final String THROWING = "com.openrsc.server.plugins.runtimetest.ThrowingCommands";

    @Test
    void aBlockThatThrowsAnErrorDoesNotBlock() throws IOException {
        Fixture f = new Fixture();
        assertFalse(f.registry.handle(Trigger.COMMAND, f.player, "blockerror", new String[0]), "not blocked");
    }

    @Test
    void aPluginThatThrowsAnErrorIsOverAndItsPlayerFree() throws IOException {
        Fixture f = new Fixture();
        assertTrue(f.registry.handle(Trigger.COMMAND, f.player, "pluginerror", new String[0]), "blocked");
        f.engine.events.runPlayer(f.player);
        assertTrue(f.world.player(f.player).getOwnedPlugins().isEmpty(), "the plugin over");
        assertFalse(f.player.busy, "its player free");
    }

    /** The world, its registry and a player, as {@code ContentModule} makes them, with only what these tests reach. */
    private static final class Fixture {
        final GameWorld engine;
        final World world;
        final Registry registry;
        final Player player;

        Fixture() throws IOException {
            Path dataRoot = TestInputs.dataRoot();
            String conf = "uranium.conf";
            ConfSettings raw = ConfSettings.empty().read(dataRoot.resolve("connections.conf")).read(dataRoot.resolve(conf));
            ServerConfig config = ConfigParser.parse(raw, dataRoot, conf);
            Settings settings = Settings.read(raw, config.game().gameTick(), true);
            engine = new GameWorld(config, WorldImage.build(dataRoot, config), Streams.seeded(1), 0, settings.durationTick());
            fastrsc.content.api.constants.Skill.init(engine.skills.names());
            Server server = new Server(new ServerConfiguration(engine.config, settings), new EntityHandler(engine.image.definitions()),
                    new fastrsc.content.api.event.rsc.handler.GameEventHandler(engine.events),
                    new fastrsc.content.api.util.languages.I18NService(dataRoot),
                    new fastrsc.content.api.constants.Constants(new fastrsc.content.api.constants.Skills(engine.skills)));
            Content.Engine handlers = new Content.Engine(engine, settings, null, null, null, null, i -> null, List::of, List.of(), Map.of(),
                    dataRoot, null, null, null, null, null);
            world = new World(server, handlers);
            registry = Registry.ordered(List.of(new Content.Plugin(THROWING, Set.of("CommandTrigger"), 1)), Map.of(), world, null, true,
                    name -> name.equals(fastrsc.content.plugins.runtimetest.ThrowingCommands.class.getName())
                            ? new fastrsc.content.plugins.runtimetest.ThrowingCommands() : Registry.MAKER.get().make(name));
            player = new Player("thrower", Logins.usernameToHash("thrower"), engine.skills.count(), 0);
            player.index = 1;
            player.x = 120;
            player.y = 648;
            player.loggedIn = true;
            engine.regions.moved(player);
        }
    }
}
