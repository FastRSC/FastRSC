package fastrsc.content.runtime;

import fastrsc.content.api.Server;
import fastrsc.content.api.ServerConfiguration;
import fastrsc.content.api.constants.Skill;
import fastrsc.content.api.external.EntityHandler;
import fastrsc.content.api.model.world.World;
import fastrsc.content.api.util.SystemUtil;
import fastrsc.server.action.Content;
import fastrsc.server.action.CoreTriggers;
import fastrsc.server.action.Triggers;

/**
 * The content module's entry, which the engine finds at boot: for a world, the content API's view of
 * it and the plugin registry over the ported plugins.
 */
public final class ContentModule implements Content {

    @Override
    public Triggers triggers(Engine engine) {
        Skill.init(engine.world().skills.names());
        SystemUtil.setEmbedded(engine.settings().testCapability());
        ServerConfiguration config = new ServerConfiguration(engine.world().config, engine.settings());
        // ServerConfiguration.java:756: the key, and the month June as the config loads, which the engine's boot
        // decides on the same clock for the client's config frame.
        config.PRIDE_MONTH = config.PRIDE_MONTH && java.time.Instant.ofEpochMilli(engine.world().wallTime())
                .atZone(java.time.ZoneId.systemDefault()).getMonth() == java.time.Month.JUNE;
        EntityHandler entityHandler = new EntityHandler(engine.world().image.definitions());
        entityHandler.spells(engine.spells());
        Server server = new Server(config, entityHandler,
                new fastrsc.content.api.event.rsc.handler.GameEventHandler(engine.world().events),
                new fastrsc.content.api.util.languages.I18NService(engine.dataRoot()),
                new fastrsc.content.api.constants.Constants(new fastrsc.content.api.constants.Skills(engine.world().skills)));
        World world = new World(server, engine);
        server.getGameEventHandler().world(world);
        server.playerService(new fastrsc.content.api.service.PlayerService(world));
        server.packetFilter(new fastrsc.content.api.net.RSCPacketFilter(engine.world(), engine.players()));
        server.pidShuffler(new fastrsc.content.api.util.PidShuffler(engine.world()));
        server.sql(engine.world().sql);
        server.clock(engine.world());
        server.gameUpdater(new fastrsc.content.api.GameStateUpdater(engine.entry().view()));
        // Server.java:276-285: the Discord service where the config wants it; its webhooks are the engine's sink.
        if (fastrsc.server.ops.DiscordWebhooks.wanted(engine.world().config.discord())) {
            server.discordService(new fastrsc.content.api.net.DiscordService(server, () -> engine.world().opsEvents));
        }
        // Config fields content's commands set in play, which the engine's tick reads.
        engine.world().shufflePidOrder = () -> config.SHUFFLE_PID_ORDER;
        engine.world().shufflePidOrderInterval = () -> config.SHUFFLE_PID_ORDER_INTERVAL;
        engine.world().pidlessCatching = () -> config.PIDLESS_CATCHING;
        // And those its login gate, connection filter, chat and tutorial read (Admins.java:367-427, Moderator.java:162-222).
        engine.world().maxPlayersPerIp = () -> config.MAX_PLAYERS_PER_IP;
        engine.world().maxConnectionsPerIp = () -> config.MAX_CONNECTIONS_PER_IP;
        engine.world().maxConnectionsPerSecond = () -> config.MAX_CONNECTIONS_PER_SECOND;
        engine.world().globalMessageCooldown = () -> config.GLOBAL_MESSAGE_COOLDOWN;
        engine.world().globalMessageTotalLevelReq = () -> config.GLOBAL_MESSAGE_TOTAL_LEVEL_REQ;
        engine.world().babyModeLevelThreshold = () -> config.BABY_MODE_LEVEL_THRESHOLD;
        engine.world().wordFilter.spaceFiltering = () -> config.SERVER_SIDED_WORD_SPACE_FILTERING;
        engine.world().showTutorialSkipOption = () -> config.SHOW_TUTORIAL_SKIP_OPTION;
        // HolidayDropEvent.isOccurring (HolidayDropEvent.java:91-97) scans every event; the store's classes answer the same.
        engine.world().holidayDropOccurring = () -> server.getGameEventHandler().hasEventOf(fastrsc.content.api.event.custom.HolidayDropEvent.class);
        Triggers core = new CoreTriggers(engine.world(), engine.combat(), engine.items(), engine.natives());
        Registry registry = Registry.build(engine.plugins(), engine.natives(), world, core, engine.settings().testCapability(),
                engine.world().staffSwitches);
        engine.world().log("content: " + engine.world().config.configFile() + ": " + engine.settings().staffCommands().describe());
        world.triggers(registry);
        // The fixture's "done" (reference TestSetup.java:542-549) runs each quest's reward in the fixture's
        // own plugin task, which a reward's wait pauses.
        engine.world().questComplete = (p, questId) -> {
            Script script = Script.running();
            if (script == null) {
                throw new IllegalStateException("a quest completed outside the fixture's plugin task");
            }
            world.player(p).sendQuestComplete(script, questId);
        };
        engine.world().sceneryMorphWalk = (p, tile) -> world.player(p).doSceneryMorphWalk(
                fastrsc.content.api.model.Point.location(fastrsc.world.map.WorldArea.x(tile), fastrsc.world.map.WorldArea.y(tile)));
        engine.world().sceneryMorphReset = p -> world.player(p).resetSceneryMorph();
        engine.world().checkEquipment = p -> world.player(p).checkEquipment();
        engine.world().fishingTrawlerLogout = p -> {
            fastrsc.content.api.model.entity.player.Player player = world.player(p);
            fastrsc.content.api.content.minigame.fishingtrawler.FishingTrawler trawler = world.getFishingTrawler(player);
            if (trawler != null && trawler.getPlayers().contains(player)) {
                trawler.disconnectPlayer(player, true);
            }
        };
        engine.world().crossingAtLogin = registry::resumeCrossing;
        engine.actions().interruptPlugins = p -> {
            if (p.content instanceof fastrsc.content.api.model.entity.player.Player view) {
                view.interruptPlugins();
            }
        };
        engine.world().ownedScripts = p -> p.content instanceof fastrsc.content.api.model.entity.player.Player view
                ? view.getOwnedPlugins().size() : 0;
        engine.world().log("content: " + engine.world().config.configFile() + ": the registry runs " + registry.handled() + "; the core's stand-in the rest; waiting for "
                + registry.missing());
        return registry;
    }
}
