package fastrsc.server.action;

import fastrsc.server.Settings;
import fastrsc.server.combat.Combat;
import fastrsc.server.login.WorldEntry;
import fastrsc.server.model.GameWorld;
import fastrsc.server.model.player.Player;
import fastrsc.server.player.Items;
import java.util.List;
import java.util.Map;
import java.util.Optional;
import java.util.ServiceLoader;
import java.util.Set;
import java.util.function.IntFunction;
import java.util.function.Supplier;

/**
 * The content module, found on the server's class path ({@link ServiceLoader}): the plugin registry
 * behind {@link Triggers} for one world. Without it the server runs {@link CoreTriggers}.
 */
public interface Content {

    /**
     * A plugin class upstream acts on at boot, in load order: its class's binary name, the simple names of
     * the triggers its type hierarchy implements, and the hash the boot drew for it, which decides its
     * place in each trigger's order (reference PluginHandler.java:76-133). A minigame, quest or registrar
     * with no trigger draws none: its hash is 0.
     */
    record Plugin(String name, Set<String> triggers, int hash) {

        /** The class with its hash, drawn from {@code order} (reference PluginHandler.java:125-126) where it has triggers. */
        public static Plugin drawn(fastrsc.server.PluginCensus.Instance i, fastrsc.server.rng.Stream order) {
            return new Plugin(i.name(), i.triggers(), i.triggers().isEmpty() ? 0 : 1 + order.nextInt(Integer.MAX_VALUE));
        }
    }

    /**
     * A plugin class the engine implements itself, which takes its place in the order like any other:
     * its block, on the game thread, and its action, run as its plugin event.
     */
    interface Native {
        boolean block(Triggers.Trigger trigger, Player player, Object... data);

        void run(Triggers.Trigger trigger, Player player, Object... data);
    }

    /**
     * What the engine hands content: the world, and the core handlers content's API delegates to. The
     * data root is upstream's working directory, whose {@code conf/server} content reads (the languages).
     * {@code players} is the world list by server index, as upstream's entity list iterates its slots
     * (EntityList.java:101-107).
     */
    record Engine(GameWorld world, Settings settings, Items items, Combat combat, Actions actions, WorldEntry entry,
            IntFunction<Player> byIndex, Supplier<List<Player>> players, List<Plugin> plugins, Map<String, Native> natives,
            java.nio.file.Path dataRoot, fastrsc.server.player.Shops shops, fastrsc.server.player.Spells spells,
            fastrsc.server.player.Clans clans, fastrsc.server.player.GlobalChat globalChat, fastrsc.server.player.Chat chat) {}

    Triggers triggers(Engine engine);

    /** The content on the class path of this class's loader, if any. */
    static Optional<Content> find() {
        return ServiceLoader.load(Content.class, Content.class.getClassLoader()).findFirst();
    }
}
