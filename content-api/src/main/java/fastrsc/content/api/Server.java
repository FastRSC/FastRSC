package fastrsc.content.api;

import fastrsc.content.api.util.languages.I18NService;
import fastrsc.server.CheckResult;

import fastrsc.content.api.external.EntityHandler;
import com.google.common.util.concurrent.ListenableFuture;
import fastrsc.content.api.constants.Constants;
import fastrsc.content.api.database.GameDatabase;
import fastrsc.content.api.database.impl.mysql.MySqlGameLogger;
import fastrsc.content.api.event.rsc.handler.GameEventHandler;
import fastrsc.content.api.model.entity.player.Player;
import fastrsc.content.api.net.DiscordService;
import fastrsc.content.api.net.RSCPacketFilter;
import fastrsc.content.api.service.IPlayerService;
import fastrsc.content.api.util.PidShuffler;
import fastrsc.content.api.content.achievement.AchievementSystem;

/** Upstream's {@code Server}, as content reaches it: the config and the definitions. */
public final class Server {

    private final ServerConfiguration config;
    private final EntityHandler entityHandler;
    private final GameEventHandler gameEventHandler;
    private final I18NService i18nService;
    private final Constants constants;

    public Server(ServerConfiguration config, EntityHandler entityHandler, GameEventHandler gameEventHandler, I18NService i18nService,
            Constants constants) {
        this.config = config;
        this.entityHandler = entityHandler;
        this.gameEventHandler = gameEventHandler;
        this.i18nService = i18nService;
        this.constants = constants;
    }

    public I18NService getI18nService() {
        return i18nService;
    }

    public ServerConfiguration getConfig() {
        return config;
    }

    public EntityHandler getEntityHandler() {
        return entityHandler;
    }

    /**
     * Server.java:169-194, the engine's countdown: every world of this JVM shown the message and its shutdown started,
     * unless one already counts down. An instance's here, as content calls it on its world's server.
     */
    @CheckResult
    public boolean closeProcess(int seconds, String message) {
        return clock.countdown.closeProcess(seconds, message);
    }

    private PidShuffler pidShuffler;

    /** The world's PID order, which the world hands over as it is made. */
    public void pidShuffler(PidShuffler shuffler) {
        this.pidShuffler = shuffler;
    }

    /** Reference Server.java:881-883. */
    public PidShuffler getPidShuffler() {
        return pidShuffler;
    }

    /** Server.java:981-1010, the engine's countdown; false while one runs. */
    @CheckResult
    public boolean shutdown(int seconds) {
        return clock.countdown.shutdown(seconds);
    }

    /** Server.java:1012-1042, the engine's countdown, after which the world's host boots it again. */
    @CheckResult
    public boolean restart(int seconds) {
        return clock.countdown.restart(seconds);
    }

    /** Server.java:1044-1049: -1 without a countdown, else the game ms left. */
    public long getTimeUntilShutdown() {
        return clock.countdown.timeUntilShutdown();
    }

    /** The engine's event store, as upstream's handler (event/rsc/handler/GameEventHandler.java). */
    public GameEventHandler getGameEventHandler() {
        return gameEventHandler;
    }

    private GameStateUpdater gameUpdater;

    /** The world's update packets, the engine's, which the world hands over as it is made. */
    public void gameUpdater(GameStateUpdater updater) {
        this.gameUpdater = updater;
    }

    /** Server.java:1063-1065. */
    public GameStateUpdater getGameUpdater() {
        return gameUpdater;
    }

    private DiscordService discordService;

    /** The Discord service the world makes as it boots ({@code ContentModule}), as upstream's constructor does. */
    public void discordService(DiscordService service) {
        this.discordService = service;
    }

    /** Server.java:276-285, :1067-1069: none unless the config wants one of its webhooks or its bot. */
    public DiscordService getDiscordService() {
        return discordService;
    }

    private fastrsc.server.SqlLane sql;

    /** The world's SQL pool, the engine's, which the world hands over as it is made. */
    public void sql(fastrsc.server.SqlLane lane) {
        this.sql = lane;
    }

    /**
     * Server.java:1087-1089: the work on the SQL pool, which the engine's {@code SqlLane} runs between this tick and the
     * next. No caller reads the future, so none is made.
     */
    public ListenableFuture<?> submitSql(Runnable runnable) {
        sql.submit(runnable);
        return null;
    }

    private RSCPacketFilter packetFilter;

    /** The world's packet filter, the engine's, which the world hands over as it is made. */
    public void packetFilter(RSCPacketFilter filter) {
        this.packetFilter = filter;
    }

    public RSCPacketFilter getPacketFilter() {
        return packetFilter;
    }

    /** Server.java:1103-1105, the packet filter's. */
    public int clearAllIpBans() {
        return packetFilter.clearAllIpBans();
    }

    /** Server.java:1107-1109, the packet filter's. */
    public int clearAllIpMutes() {
        return packetFilter.clearAllIpMutes();
    }

    /** Server.java:1111-1113. */
    public int recalculateLoggedInCounts() {
        return packetFilter.recalculateLoggedInCounts();
    }

    /** Server.java:1115-1117. */
    public int getPlayersCount(String hostAddress) {
        return packetFilter.getPlayersCount(hostAddress);
    }

    private fastrsc.server.model.GameWorld clock;

    /** The world whose clock this is, which the world hands over as it is made. */
    public void clock(fastrsc.server.model.GameWorld world) {
        this.clock = world;
    }

    /** The engine's world, for the server-wide utilities content reaches through the server (its streams, its log). */
    public fastrsc.server.model.GameWorld engineWorld() {
        return clock;
    }

    /** Server.java:1159-1161: the boot's {@code System.nanoTime}, which only a live world's uptime reads. */
    public long getServerStartedTime() {
        return clock.startedNanos;
    }

    /** Reference Server.java:1481-1485: the engine's game time, for time elapsed within this world. */
    public long gameTime() {
        return clock.gameTime();
    }

    /** Reference Server.java:1481-1485: the engine's wall time, for what time it is and every time stored. */
    public long wallTime() {
        return clock.wallTime();
    }

    /**
     * The game time at tick 0, which a lockstep world's uptime counts from, as the reference's from its clock origin
     * (reference Server.java:1575-1577).
     */
    public long getGameEpoch() {
        return fastrsc.server.tick.GameClock.GAME_EPOCH;
    }

    public Constants getConstants() {
        return constants;
    }

    /** Server.java:256, :1187-1189: {@code server_name}. */
    public String getName() {
        return config.SERVER_NAME;
    }

    private final MySqlGameLogger gameLogger = new MySqlGameLogger(this);

    public MySqlGameLogger getGameLogger() {
        return gameLogger;
    }

    private final GameDatabase database = new fastrsc.content.api.database.WorldDatabase(this);

    public GameDatabase getDatabase() {
        return database;
    }

    private IPlayerService playerService;

    /** The world's player service, made over the world as it is made. */
    public void playerService(IPlayerService service) {
        this.playerService = service;
    }

    /** Server.java:1215. */
    public IPlayerService getPlayerService() {
        return playerService;
    }

    /**
     * Server.java:1342-1398 for a player's {@code ::reloadsslcert}: the WebSocket port's certificate and key loaded again
     * and the player told until when the certificate holds; the failures upstream's command names thrown as upstream's
     * are. Without a WebSocket port listening (fastrsc starts none whose files do not load) there is no context to
     * replace, and the command's generic failure answers.
     */
    public void refreshWebsocketSSLContext(Player player) throws Exception {
        fastrsc.server.net.Tls tls = clock.tls;
        if (tls == null) {
            throw new IllegalStateException("no WebSocket port listens");
        }
        java.util.Date notAfter = tls.reloadNow();
        player.message("Successfully reloaded websocket certificate files!");
        player.message("Valid until " + notAfter);
        clock.log("Websockets Certificate reloaded by " + player.getUsername());
    }

    private final AchievementSystem achievementSystem = new AchievementSystem();

    /** Server.java:1217-1219. */
    public AchievementSystem getAchievementSystem() {
        return achievementSystem;
    }
}
