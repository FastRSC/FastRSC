package fastrsc.server;

import fastrsc.server.digest.Digest;
import fastrsc.server.login.Logins;
import fastrsc.server.login.PreLogin;
import fastrsc.server.login.RsaKeys;
import fastrsc.server.login.Session;
import fastrsc.server.login.SkillTable;
import fastrsc.server.protocol.Out;
import fastrsc.server.model.GameWorld;
import fastrsc.server.model.Npc;
import fastrsc.server.model.player.Player;
import fastrsc.server.net.Connection;
import fastrsc.server.net.NetEvent;
import fastrsc.server.net.SocketTransport;
import fastrsc.server.net.Transport;
import fastrsc.server.persist.LoginHistory;
import fastrsc.server.npc.NpcAi;
import fastrsc.server.npc.NpcStatRestore;
import fastrsc.server.protocol.ServerConfigs;
import fastrsc.server.rng.Purpose;
import fastrsc.server.rng.Stream;
import fastrsc.server.rng.Streams;
import fastrsc.world.ImageKey;
import fastrsc.world.WorldImage;
import fastrsc.world.config.ConfSettings;
import fastrsc.world.config.ConfigParser;
import fastrsc.world.config.ServerConfig;
import java.io.IOException;
import java.nio.file.Path;
import java.time.Instant;
import java.time.Month;
import java.time.ZoneId;
import java.util.ArrayList;
import java.util.HashMap;
import java.util.List;
import java.util.Map;
import java.util.concurrent.Callable;
import java.util.concurrent.CompletableFuture;
import java.util.concurrent.ConcurrentHashMap;
import java.util.concurrent.ExecutionException;
import java.util.concurrent.TimeUnit;
import java.util.concurrent.TimeoutException;

/**
 * One world: its boot, its game thread and its tick. The game thread owns the world; every other
 * thread reaches it through {@link #inbox}, drained between ticks.
 */
public final class GameServer implements AutoCloseable {

    /** Images built in this class loader, by what they depend on: worlds of one realm share one. */
    private static final Map<String, WorldImage> IMAGES = new ConcurrentHashMap<>();
    /** How often the packet filter forgets the hosts whose attempts have aged out. */
    private static final int FILTER_SWEEP_TICKS = 100;
    /**
     * The custom client version a hosted seat logs in as on a world whose {@code client_version} is an authentic client's:
     * a hosted bot speaks the custom client's protocol on every realm (D-hosted-engine).
     */
    static final int HOSTED_CLIENT_VERSION = 10009;
    /** How long a stop waits for the auction house's operations still asked for, before its final saves. */
    private static final long STOP_AUCTION_WAIT_MS = 10_000;

    private final ServerConfig config;
    private final Settings settings;
    private final GameWorld world;
    private final NpcAi npcAi;
    private final NpcStatRestore statRestore;
    private final Digest digest = new Digest();
    private final PreLogin preLogin;
    private final Transport transport;
    /** What the world runs on: its connections, its reports of itself, its sleep words' pictures. */
    private final Platform platform;
    /** The bot transport this world is served by, with {@code fastrsc_websocket}; else null. */
    private fastrsc.server.net.BotTransport.World botTransport;
    /** The transport, when this world made it for itself alone and closes it: a world whose host shares none. */
    private fastrsc.server.net.BotTransport ownBotTransport;
    /** The world on the hosted engine's links (docs/hosted-engine.md): a deliberate deviation (design §2, D-hosted-engine). */
    private final fastrsc.server.net.EngineWorld engine;
    /** The world feed's encoding for the hosted engine's links, from the first link served on; else null. */
    private fastrsc.server.feed.EngineWire engineWire;
    /** Whether {@code world.feed} is the recorder {@link #engineFeed} made for the engine alone, the map having none. */
    private boolean engineOwnsFeed;
    private final fastrsc.server.net.EngineLinks engineLinks;
    private fastrsc.server.net.EngineLinks ownEngineLinks;
    /** A host's engine links ({@link #engineOpen}), by ordinal; with their fences ({@link #engineFences}). */
    private final Map<Integer, HostEngine> hostEngines = new java.util.TreeMap<>();
    private Map<Integer, long[]> engineFencing = new HashMap<>();
    private volatile Map<Integer, long[]> engineFenced = Map.of();
    /** A host's launcher links in memory ({@link #linkOpen}), by ordinal; with their fences ({@link #linkFences}). */
    private final Map<Integer, fastrsc.server.net.MemoryLink> hostLinks = new java.util.TreeMap<>();
    private Map<Integer, long[]> linkFencing = new HashMap<>();
    private volatile Map<Integer, long[]> linkFenced = Map.of();
    /** The WebSocket port; -1 when none listens. */
    private int webSocketPort = -1;
    private final Inbox inbox = new Inbox();
    /**
     * Whether the live driver ticks this world, which hands the game thread a tick every tick and a login pass every 50 ms,
     * and no pcap log is kept: a read for a player then waits in the inbox for them, not waking the game thread itself.
     */
    private volatile boolean quietReads;
    /** Each connection's frames with no player, as its IO thread reads them; until it closes. */
    private final java.util.concurrent.ConcurrentHashMap<Connection, fastrsc.server.net.PreLoginGate> gates =
            new java.util.concurrent.ConcurrentHashMap<>();
    private final Thread gameThread;
    /** The world list's tables, which only {@link #admit} and {@link #depart} change. */
    private final Roster roster = new Roster();
    private final List<Player> players = roster.players;
    private final Player[] playerSlots = roster.slots;
    private final fastrsc.server.model.PlayersByHash byHash = roster.byHash;
    private final List<fastrsc.server.social.Peer> peers = roster.peers;
    private final Map<Player, Session> sessionOf = roster.sessionOf;
    private final ServerLog log;
    private fastrsc.server.tick.LiveTicks liveTicks;
    /** The live ticks' durations on the game thread. */
    private final fastrsc.server.tick.TickTimes tickTimes = new fastrsc.server.tick.TickTimes(1 << 16);
    /** Bytes the update phase has handed to the connections' writers since boot; game thread. */
    private long flushed;
    private final fastrsc.server.persist.WorldStore store;
    private final WorldHost host;
    /** The world's socials across the deployment, or this world's own. */
    private final fastrsc.server.social.Backbone backbone;
    /** The auction house, on a world with {@code spawn_auction_npcs} (World.java:150); else null. */
    private final fastrsc.server.market.Market market;
    private final Logins logins;
    /** {@code RSCPacketFilter}: its rates on game time, its bans and mutes on wall time. */
    private final fastrsc.server.net.PacketFilter filter;
    /** How the store's and the hashing's work comes back: waited for in lockstep and test mode, queued live. */
    private final Handoff handoff;
    private final AccountPlay accountPlay;
    /** The store's and the hashing's workers off the game thread, live; null when the game thread waits for them. */
    private final java.util.concurrent.ExecutorService workers;
    /** Live: the login executor's 50 ms passes (LoginExecutor.java:84). */
    private java.util.concurrent.ScheduledExecutorService loginPasses;
    private final java.util.concurrent.atomic.AtomicBoolean loginPassQueued = new java.util.concurrent.atomic.AtomicBoolean();
    private final RsaKeys keys;
    private final byte[] configFrame;
    /** The limitations a session the map starts logs in with (docs/2026-11-24-world-map.md §7.8). */
    private final byte[] mapLimits;
    private final fastrsc.server.login.WorldEntry worldEntry;
    private final fastrsc.server.view.ViewUpdater viewUpdater;
    private final fastrsc.server.player.PlayerTick playerTick;
    /** The website's staff edits made to this world's players (docs/staff-edits.md §4). */
    private final fastrsc.server.staff.LiveEdits liveEdits;
    private final fastrsc.server.combat.Combat combat;
    private final fastrsc.server.npc.NpcDeath npcDeath;
    private final Countdown countdown;
    /**
     * {@code want_pcap_logging}: each session recorded (net.Pcap). Not under the test capability, whose replays compare bytes
     * and would only fill their disks with recordings.
     */
    private final boolean recordSessions;
    /** The players from each host {@code max_players_per_ip} counts: this world's, or its realm's. */
    private final WorldHost.PlayersPerIp playersPerIp;
    /** What the metrics endpoint shows of this world; registered while its live ticks run. */
    private final fastrsc.server.ops.WorldMetrics metrics;
    /** The world's feed for the map ({@link fastrsc.server.feed.FeedSettings}); else null. */
    private final fastrsc.server.feed.WorldFeed worldFeed;
    private fastrsc.server.feed.MapFeed mapFeed;
    /** The world's owner taps for the JVM's map links (docs/2026-11-24-world-map.md §7.5), beside its map feed; else null. */
    private fastrsc.server.feed.OwnTaps ownTaps;

    /** The digest of the last finished tick (INIT's until one has), and the RNG rows of its span. */
    private volatile byte[] lastDigest;
    private List<Streams.Row> lastRows = List.of();
    private volatile boolean stopping;
    private boolean fenced;

    /** Host gate: total bytes each client port has written, and the ports that closed. */
    private final Map<Integer, Long> wrote = new ConcurrentHashMap<>();
    private final Map<Integer, Boolean> closing = new ConcurrentHashMap<>();
    /** The tick being run's fences by client port, and the last finished tick's: {start, end, closing}. */
    private Map<Integer, long[]> fencing = new HashMap<>();
    private volatile Map<Integer, long[]> fences = Map.of();

    private record Command(Callable<?> work, CompletableFuture<Object> done) {}

    /** A logged-out player's connection, and the tick its close is forced at. */
    private record LogoutClose(long tick, Connection connection) {}

    /** The logouts' forced closes to come, in the order of their ticks; game thread. */
    private final java.util.ArrayDeque<LogoutClose> logoutCloses = new java.util.ArrayDeque<>();

    private GameServer(WorldHost host, ServerConfig config, Settings settings, WorldImage image, Path dataRoot, ServerLog log)
            throws IOException {
        this.host = host;
        this.platform = host.platform();
        this.config = config;
        this.settings = settings;
        this.log = log;
        Streams streams = settings.bootSeed().map(Streams::seeded).orElseGet(Streams::secret);
        long booted = System.currentTimeMillis();
        long origin = settings.clockOrigin().orElseGet(() -> alignedHour(booted));
        this.world = new GameWorld(config, image, streams, origin, settings.durationTick());
        world.respawnPopulation = settings.respawnPopulation();
        world.itemRespawnPercent = settings.itemRespawnPercent();
        world.playerCount = () -> byIndex().size();
        // Lockstep or a set origin steps the wall clock from the origin; a live world's is the host's.
        if (settings.clockOrigin().isEmpty() && !settings.lockstep()) {
            world.clock = fastrsc.server.tick.GameClock.live(world.gameTick, world::tick, System::currentTimeMillis);
        }
        this.metrics = new fastrsc.server.ops.WorldMetrics(host.worldNumber(config.game().worldNumber()), host.realm(),
                config.game().serverName());
        world.metrics = metrics;
        if (!settings.testCapability()) {
            platform.live(this);
        }
        if (settings.auditLog()) {
            world.audit = fastrsc.server.audit.AuditLog.open(world, log.path().resolveSibling("audit"), config.game().serverName(),
                    host.worldNumber(config.game().worldNumber()), settings.auditMovements(), log::line);
            if (world.audit.movements()) {
                world.events.audit = world.audit;
            }
            fastrsc.server.audit.AuditLog audit = world.audit;
            metrics.audit(() -> new long[] {audit.lines(), audit.bytes(), audit.failures()});
        }
        this.recordSessions = config.game().wantPcapLogging() && !settings.testCapability();
        world.notBuilt = new NotBuilt(settings.notBuilt(), line -> {
            metrics.notBuiltContained();
            log.line(line);
        }, line -> {
            metrics.unreachableContained();
            log.line(line);
        }, log::trace);
        // Server's constructor and start (Server.java:285, :437): the Discord service where the conf wants it, its sender started.
        if (fastrsc.server.ops.DiscordWebhooks.wanted(config.discord())) {
            world.opsEvents = new fastrsc.server.ops.DiscordWebhooks(config.discord(), config.game().serverName(), dataRoot, log::line);
        }
        if (!config.discord().monitorIp().equals("localhost")) {
            log.line("monitor_ip is unsupported: this server has no offline monitor (Server.java:799-860) and never probes "
                    + config.discord().monitorIp());
        }
        // Server's constructor (Server.java:314): the word lists from the working directory, the data root here; a
        // deployment's from its store, once its backbone follows the bus (below).
        world.wordFilter = new fastrsc.server.player.WordFilter(dataRoot, config, log::line, e -> world.opsEvents.accept(e));
        fastrsc.server.persist.WordListStore words = host.wordLists(dataRoot, log::line);
        if (words == null) {
            world.wordFilter.load();
        }
        log.line("not_built: " + settings.notBuilt().name().toLowerCase(java.util.Locale.ROOT));
        // The digest and what feeds it run only under the test capability (design §5), and there only where wanted.
        if (!settings.digest()) {
            streams.untracked();
            world.scenery.off();
        }
        world.populate();
        Stream pluginOrder = streams.stream(Purpose.PLUGIN_ORDER, 0);
        List<fastrsc.server.action.Content.Plugin> plugins = new ArrayList<>();
        for (PluginCensus.Instance i : platform.plugins(dataRoot)) {
            plugins.add(fastrsc.server.action.Content.Plugin.drawn(i, pluginOrder));
        }
        this.npcAi = new NpcAi(world);
        if (settings.npcSleep()) {
            npcAi.sleepFarFromPlayers();
        }
        this.statRestore = new NpcStatRestore(world);
        world.npcRegistered = statRestore::spawned;
        // Upstream decides the month once, as it loads the config (ServerConfiguration.java:756).
        boolean prideMonth = config.events().prideMonth()
                && Instant.ofEpochMilli(world.wallTime()).atZone(ZoneId.systemDefault()).getMonth() == Month.JUNE;
        this.keys = RsaKeys.load(dataRoot);
        this.configFrame = ServerConfigs.frame(config, prideMonth, keys.exponent(), keys.modulus());
        this.mapLimits = fastrsc.server.login.LoginRequest.worldLimits(world.image.definitions(), SkillTable.of(config).count());
        this.viewUpdater = new fastrsc.server.view.ViewUpdater(world);
        viewUpdater.checkPacked(settings.testCapability());
        world.events.checkStops(settings.testCapability());
        world.checkNpcLookups = settings.testCapability();
        this.worldEntry = new fastrsc.server.login.WorldEntry(world, viewUpdater);
        this.store = host.store(config, settings, dataRoot, world::wallTime);
        store.auditBarrier(world.audit);
        // Test mode completes saves and loads at tick boundaries (design §7); a live world never waits for them.
        if (settings.lockstep() || settings.testCapability()) {
            this.workers = null;
            this.handoff = Handoff.waiting(world.notBuilt);
        } else {
            this.workers = java.util.concurrent.Executors.newThreadPerTaskExecutor(
                    Thread.ofVirtual().name(config.game().serverName() + " : worker ", 0).factory());
            this.handoff = Handoff.queued(inbox::add, workers);
        }
        // setGroupID (Player.java:1985-1988, content-api Player.java:702-706).
        this.accountPlay = new AccountPlay(c -> store.changeAccount(c, null).thenApply(fastrsc.server.persist.CharacterStore.ChangeOutcome::made), handoff, log::line, p -> {
            p.appearanceChanged = true;
            world.socialsChanged.accept(p.usernameHash);
        });
        this.logins = new Logins(world, store, handoff, SkillTable.of(config), settings.autoCreate(), settings.autoCreateGroup(),
                settings.autoCreateX(), settings.autoCreateY(), new Logins.OnlineCheck() {
                    @Override
                    public boolean online(long usernameHash) {
                        return byHash.get(usernameHash) != null;
                    }

                    @Override
                    public int count() {
                        return players.size();
                    }

                    @Override
                    public boolean atIndex(int index) {
                        return playerSlots[index] != null;
                    }
                });
        logins.onDeparture(this::depart);
        logins.onSessionLost(this::sessionLost);
        logins.log = log::line;
        world.staffSwitches = settings.staffCommands();
        world.gameLogs = store.gameLogs() == null ? fastrsc.server.persist.GameLogWriter.none()
                : new fastrsc.server.persist.GameLogWriter(store.gameLogs(), settings.gameLogs(), log::line);
        world.loginHistory = store.loginHistory() == null ? LoginHistory.none()
                : new LoginHistory(store.loginHistory(), this::historySnapshot, log::line);
        // The feed reads the world at the tick's cleanup and hands it to its own thread (design §5); it changes nothing.
        if (settings.worldFeed().on() || settings.worldFeed().watch() > 0 || settings.botTransport().enabled()) {
            this.worldFeed = fastrsc.server.feed.WorldFeed.start(new fastrsc.server.feed.WorldFeed.Identity(
                    host.worldNumber(config.game().worldNumber()), host.realm(), config.game().serverName(),
                    settings.worldFeed().interval()), world.gameTick, log::line);
            if (settings.worldFeed().watch() > 0) {
                worldFeed.watchFirst(settings.worldFeed().watch());
            }
            world.feed = worldFeed.recorder(world);
            world.gameLogs.tap = world.feed::logged;
        } else {
            this.worldFeed = null;
        }
        world.sql = new SqlLane(handoff, store, world.events, log::line);
        world.sql.notBuilt = world.notBuilt;
        this.countdown = new Countdown(world, this::byIndex, inbox::add);
        world.countdown = countdown;
        world.unregisterPlayer = p -> {
            if (!p.removed && !p.logoutQueued && p.index >= 0 && playerSlots[p.index] == p) {
                // Content's World.unregisterPlayer follows a kick or a ban, whose request gave the end.
                p.requestTaken();
                if (p.logoutEnd == null) {
                    p.logoutEnd = LoginHistory.End.KICKED;
                }
                p.unregistering = true;
                processLogout(p);
            }
        };
        settings.sleepwords().check(dataRoot, settings.testCapability());
        world.sleep = new fastrsc.server.player.Sleep(world, players, settings.sleepwords(),
                platform.sleepWords(world, dataRoot, settings.sleepwords()));
        this.playerTick = new fastrsc.server.player.PlayerTick(world, settings, worldEntry, i -> playerSlots[i],
                p -> !p.removed && playerSlots[p.index] == p, this::autosave);
        this.combat = playerTick.combat();
        logins.poison = combat.poison;
        fastrsc.server.player.Packets packets = playerTick.packets();
        this.liveEdits = new fastrsc.server.staff.LiveEdits(world, packets, playerTick.actions());
        fastrsc.server.action.Content.find().ifPresent(c -> packets.triggers(c.triggers(new fastrsc.server.action.Content.Engine(world,
                settings, packets.items(), combat, playerTick.actions(), worldEntry, i -> playerSlots[i], this::byIndex, List.copyOf(plugins),
                packets.natives(), dataRoot, packets.shops(), packets.spells(), packets.clans(), packets.globalChat(), packets.chat()))));
        this.market = config.custom().spawnAuctionNpcs()
                ? new fastrsc.server.market.Market(world, packets.items(), store, this::byIndex, this::autosave, handoff, logins,
                        settings.lockstep() || settings.testCapability(), settings.staffCommands().auctionDelete(),
                        settings.auctionMaxListings(), settings.auctionMaxListingsPerItem()) : null;
        world.market = market;
        world.saveTogether = this::autosaveTogether;
        world.link = logins::link;
        packets.parties = new fastrsc.server.player.Parties(world, this::byIndex, i -> playerSlots[i]);
        world.removeFromParty = packets.parties::removePlayer;
        world.acceptPartyInvite = packets.parties::accept;
        world.onlinePlayer = byHash::get;
        world.firstOnlineByIndex = hash -> byHash.firstByIndex(hash, byIndex());
        packets.rsa = keys::decrypt;
        packets.jagWords = fastrsc.server.protocol.JagWords.load(dataRoot);
        world.resetCombat = combat::resetCombatEvent;
        fastrsc.server.player.Crowns crowns = new fastrsc.server.player.Crowns(world, packets.items());
        npcAi.wire(playerTick.actions().movement, combat, playerTick.actions()::resetAll, crowns);
        combat.shatter = crowns::shatter;
        world.npcRespawned = statRestore::respawned;
        world.npcStatSet = statRestore::resyncStat;
        world.npcRetreat = npcAi::retreat;
        world.npcMoveToAdjacentTile = npcAi::moveToAdjacentTile;
        world.saveMaxSkill = logins::saveMaxSkill;
        world.queueSave = p -> logins.queueSave(p, false);
        world.saveCache = logins::saveCache;
        world.bankPins = logins;
        world.security = logins;
        // The socials: this world's own, or the deployment's (design §8).
        if (host.clanTables() != null) {
            packets.clans().keepIn(host.clanTables(), log::line);
        }
        fastrsc.server.player.Friends friends = packets.friends();
        this.backbone = host.backbone(store.accounts().join(), hash -> {
            Player p = byHash.get(hash);
            return p == null ? null : friends.peer(p);
        }, () -> peers, friends);
        backbone.log(log::line);
        world.socialsChanged = backbone::socialsChanged;
        world.staffElsewhere = backbone::staffElsewhere;
        backbone.staffReceiver(this::staffOrder);
        if (market != null) {
            backbone.auctionReceiver(market::received);
        }
        friends.wire(backbone, this::byIndex, settings.testCapability());
        backbone.checkMarks(settings.testCapability());
        worldEntry.friends = friends;
        logins.accountWritten = backbone::put;
        world.staffIndex = staffIndex(store);
        world.staffRules = store.staffRules().join();
        logins.characterMade = (row, ip) -> {
            world.staffIndex.put(new fastrsc.server.persist.StaffIndex.Entry(row.id(), row.username(), row.groupId(), 0, row.lastIp(), ip,
                    row.lastLogin(), total(row.maxLevel()), null, null));
            backbone.staffElsewhere(new fastrsc.server.social.StaffOrder.CharacterMade(row.id(), row.username(), row.groupId(), row.lastIp(),
                    ip, row.lastLogin(), total(row.maxLevel()), host.realm()));
        };
        logins.characterSaved = this::indexed;
        logins.account = backbone::account;
        world.nameChanged = (formerName, newName, keptFormerName, released) -> {
            friends.renamed(formerName, newName, released);
            fastrsc.server.social.Backbone.Account was = backbone.account(formerName);
            backbone.renamed(formerName, new fastrsc.server.social.Backbone.Account(newName, keptFormerName, was == null ? 10 : was.groupId()));
        };
        world.account = backbone::account;
        world.onlineElsewhere = hash -> {
            fastrsc.server.social.Peer peer = backbone.online(hash);
            return peer != null && peer.world() != null;
        };
        logins.privateBlockLoaded = friends::privateBlockChanged;
        logins.joinable = this::validateJoin;
        logins.stopped = () -> fatal != null;
        logins.unbuildable = (p, e) -> failFast("the save row of " + p.username + " cannot be built", e, logins.goesWith(p));
        world.globalChatEligible = friends::becameEligibleForGlobalChat;
        // After the content's registry is in: the deaths hand their kills to it.
        fastrsc.server.npc.NpcDeath npcDeath = new fastrsc.server.npc.NpcDeath(world, packets.triggers(),
                new fastrsc.server.player.Experience(world), new fastrsc.server.npc.NpcDeath.Players() {
                    @Override
                    public Player online(long usernameHash) {
                        return byHash.get(usernameHash);
                    }

                    @Override
                    public boolean equipped(Player p, int id) {
                        return packets.equipped(p, id);
                    }

                    @Override
                    public Player offline(long usernameHash) {
                        return new Player(Logins.hashToUsername(usernameHash), usernameHash, SkillTable.of(config).count(), 0);
                    }

                    @Override
                    public boolean give(Player p, int id, int amount, boolean noted) {
                        return packets.items().inventoryAdd(p, id, amount, noted, true);
                    }
                });
        this.npcDeath = npcDeath;
        fastrsc.server.player.Death death = new fastrsc.server.player.Death(world, packets.items(), worldEntry, combat,
                playerTick.actions(), () -> players);
        death.duelDrop = packets::duelDropOnDeath;
        death.tutorialSkip = packets::skipTutorial;
        combat.deaths = (killed, killer) -> {
            if (killed instanceof Npc n) {
                npcDeath.killedBy(n, killer);
            } else {
                death.killedBy((Player) killed, killer);
            }
        };
        this.filter = new fastrsc.server.net.PacketFilter(config, world::gameTime, world::wallTime, log::line);
        filter.maxConnectionsPerIp = () -> world.maxConnectionsPerIp.getAsInt();
        filter.maxConnectionsPerSecond = () -> world.maxConnectionsPerSecond.getAsInt();
        filter.loginReadsPerSecond = settings.loginReadsPerSecond();
        fastrsc.server.persist.IpSanctionList listed = host.ipSanctions(dataRoot, log::line);
        if (listed == null) {
            filter.load(dataRoot);
        } else {
            // The store sends every world each change as it commits, this one too, with the kind's version: a world booting
            // meanwhile reads it or is told, and every world ends at the kind's latest change.
            filter.loadShared(listed.held(false, world.wallTime()), listed.held(true, world.wallTime()), new fastrsc.server.net.PacketFilter.Shared() {
                @Override
                public void changed(fastrsc.server.social.StaffOrder.IpSanctioned o) {
                    world.sql.write(listed.change(o), o.mute() ? "an IP mute" : "an IP ban");
                }

                @Override
                public void told(fastrsc.server.social.StaffOrder o) {
                    java.util.concurrent.CompletableFuture<Void> f = switch (o) {
                        case fastrsc.server.social.StaffOrder.IpSanctionsCleared c -> listed.cleared(c.mute());
                        case fastrsc.server.social.StaffOrder.IpSanctionsReloaded r -> listed.reloaded(r.mute());
                        default -> throw new IllegalArgumentException("not an IP sanctions order: " + o);
                    };
                    world.sql.write(f, "an IP sanction");
                }

                @Override
                public java.util.concurrent.CompletableFuture<Long> stored(boolean mute, String host) {
                    return listed.stored(mute, host);
                }
            });
        }
        if (words != null) {
            // The store sends every world each change as it commits, this one too, with the kind's version: a world booting
            // meanwhile reads it or is told.
            java.util.Map<fastrsc.server.player.WordFilter.Kind, fastrsc.server.player.WordFilter.Stored> lists =
                    new java.util.EnumMap<>(fastrsc.server.player.WordFilter.Kind.class);
            for (fastrsc.server.player.WordFilter.Kind k : fastrsc.server.player.WordFilter.Kind.values()) {
                lists.put(k, words.held(k));
            }
            world.wordFilter.loadShared(lists, host.worldNumber(config.game().worldNumber()), world::wallTime,
                    (kind, removed, added, issuer) -> world.sql.writeAnswered(words.change(kind, removed, added, issuer), e -> {
                        if (e != null) {
                            log.line("could not write a chat filter list's change: " + e);
                            world.wordFilter.unsynced(kind, removed, added);
                        }
                    }));
        }
        // World.getPlayers(hostAddress)'s channels (RSCPacketFilter.java:541-542): the players online from the host.
        filter.loggedInConnections = address -> {
            java.util.Set<Connection> out = new java.util.HashSet<>();
            for (Player p : players) {
                Session s = sessionOf.get(p);
                if (s != null && address.equals(p.loginIp)) {
                    out.add(s.connection);
                }
                // A session attached beside the first, from that address (D-attach).
                for (Player.Attached a : p.attached) {
                    if (address.equals(a.session.connection.hostAddress())) {
                        out.add(a.session.connection);
                    }
                }
            }
            return out;
        };
        logins.filter = filter;
        logins.addresses = settings.clientAddresses();
        logins.passwordLogins = settings.passwordLogins();
        logins.tokenJoinsPerTick = settings.tokenJoinsPerTick();
        logins.sessionsPerCharacter = settings.sessionsPerCharacter();
        logins.sessions = this::sessionCount;
        this.clientState = new fastrsc.server.player.ClientState(world, worldEntry, playerTick.packets().friends());
        logins.accountRecovery = settings.accountRecovery();
        filter.publicOnly = settings.clientAddresses().publicOnly();
        world.publicClientsOnly = settings.clientAddresses().publicOnly();
        this.playersPerIp = host.playersPerIp(config.game().maxPlayersPerIp(), filter::playersCount);
        filter.loggedInCounted = playersPerIp::changed;
        logins.playersOnIp = playersPerIp::count;
        world.packetFilter = filter;
        this.preLogin = new PreLogin(world, configFrame, s -> logins.submit(s, keys), s -> {
            // One of a character's sessions closing while another stays leaves the character in the world, played from the
            // rest: a deliberate deviation (design §2, D-attach).
            if (s.player != null && detached(s)) {
                return;
            }
            // channelUnregistered: the player is asked to leave once any fight ends (RSCConnectionHandler.java:137-151).
            if (s.player != null) {
                s.player.connectionClosed = true;
                s.player.unregister(Player.Force.WAIT_UNTIL_COMBAT_ENDS, LoginHistory.End.CONNECTION_LOST, null);
            }
        }, (s, f) -> {
            // Recorded as the decoder hands it on, before the handler's checks (RSCProtocolDecoder.java:344-352).
            if (s.player.pcap != null) {
                s.player.pcap.received(f.opcode(), f.payload());
            }
            // A player's packet past the packet filter's rate closes its connection, the packet dropped
            // (RSCConnectionHandler.java:110-115). A trusted seat's commands are held to the engine's own rates
            // (docs/hosted-engine.md §4), not counted here, and never ban its host; a hosted-family channel's are counted
            // as a client's packets: a deliberate deviation (design §2, D-hosted-engine).
            if (!s.connection.trusted() && !filter.shouldAllowPacket(s.connection, s.connection.hostAddress(), true)) {
                log.line("Packet " + f.opcode() + " with size " + f.length() + " not allowed for player " + s.player.username + " with IP "
                        + s.connection.hostAddress() + ", closing channel");
                s.connection.closingFor(fastrsc.server.net.EngineFrames.CLOSED_FLOOD);
                s.connection.close();
                return;
            }
            // addToPacketQueue: any packet refreshes the client activity time (reference Player.java:2412-2414), and one
            // that finds more than packet_limit waiting is dropped (Player.java:2401-2411).
            s.player.lastClientActivity = world.gameTime();
            if (s.player.incoming.size() <= config.game().packetLimit()) {
                s.player.incoming.add(f);
            }
        }, filter, !handoff.waits(), settings.lockstep() ? null : (c, id) -> {
            fastrsc.server.net.PreLoginGate g = gates.get(c);
            if (g != null) {
                g.id(id);
            }
        });
        playerTick.dropConnection = p -> {
            for (Session s : sessions(p)) {
                s.connection.close();
            }
        };
        playerTick.dropHosted = (p, code) -> {
            Session s = hostedSession(p);
            if (s != null) {
                s.connection.closingFor(code);
                s.connection.close();
            }
        };
        computeDigest();
        this.transport = platform.transport(settings, log::line);
        transport.start(config.game().serverPort(), this::received);
        fastrsc.server.net.EngineLinks.Shared engines = host.engineLinks();
        if (engines == null) {
            this.ownEngineLinks = new fastrsc.server.net.EngineLinks(log::line);
            this.engineLinks = ownEngineLinks;
        } else {
            this.engineLinks = engines.get(host.realm(), () -> new fastrsc.server.net.EngineLinks(log::line));
        }
        host.engineHub(engineLinks, log::line);
        this.engine = engineLinks.attach(host.worldNumber(config.game().worldNumber()), config.game().gameTick(), this::received,
                transport::takeOrdinal, new fastrsc.server.net.EngineWorld.Hooks() {
                    public int clientVersion() {
                        return hostedClientVersion();
                    }

                    public byte[] limits() {
                        return mapLimits;
                    }

                    public long idleMs() {
                        return config.game().idleTimer();
                    }

                    public String defName(int kind, int id) {
                        fastrsc.world.defs.Definitions d = world.image.definitions();
                        return switch (kind) {
                            case 0 -> d.item(id) == null ? null : d.item(id).name();
                            case 1 -> d.npc(id) == null ? null : d.npc(id).name();
                            case 2 -> d.scenery(id) == null ? null : d.scenery(id).name();
                            case 3 -> d.boundary(id) == null ? null : d.boundary(id).name();
                            case 4 -> id >= 0 && id < d.prayers().size() ? d.prayers().get(id).name() : null;
                            case 5 -> id >= 0 && id < d.spells().size() ? d.spells().get(id).name() : null;
                            default -> null;
                        };
                    }

                    public boolean self(Connection c, int[] out) {
                        return seatSelf(c, out);
                    }

                    public int hiddenNpcs(Connection c, int[][] out) {
                        Session s = preLogin.session(c);
                        Player p = s == null ? null : s.player;
                        if (p == null) {
                            return 0;
                        }
                        return GameServer.this.hiddenNpcs(p, out);
                    }

                    public void checkView(Connection c, fastrsc.server.net.EngineFrames.Out records) {
                        Session s = preLogin.session(c);
                        Player p = s == null ? null : s.player;
                        // Only a seat that is its player's first session has the player's view (D-attach).
                        if (p == null || p.viewNpcsOnly || sessionOf.get(p) != s) {
                            return;
                        }
                        if (p.viewChecked) {
                            p.view.check(records, fastrsc.server.protocol.HostedGenerator.VIEW_CHECK);
                        }
                        p.viewChecked = true;
                    }

                    public void interests(Connection c, int interests) {
                        seatInterests(c, interests);
                    }

                    public void reattach(Connection c, java.util.function.Consumer<Boolean> done) {
                        inbox.add((Runnable) () -> {
                            boolean ok = false;
                            try {
                                ok = GameServer.this.reattach(c);
                            } catch (RuntimeException e) {
                                log.line("the reattach of " + c + " failed: " + e);
                                log.trace(e);
                            }
                            done.accept(ok);
                        });
                    }

                    public int closedCode(Connection c) {
                        return seatClosedCode(c);
                    }

                    public void loadMemory(Connection c, java.util.function.Consumer<fastrsc.server.persist.HostedMemory.Loaded> done) {
                        Session s = preLogin.session(c);
                        Player p = s == null ? null : s.player;
                        if (p == null) {
                            done.accept(null);
                            return;
                        }
                        handoff.then(store.hostedMemory(p.databaseId, host.worldNumber(config.game().worldNumber())), (m, e) -> {
                            if (e != null) {
                                log.line("the hosted memory of " + p.username + " was not read: " + e);
                            }
                            done.accept(e == null ? m : null);
                        });
                    }

                    public void log(String line) {
                        log.line(line);
                    }
                });
        logins.yieldToLogin = p -> takeOverFromMap(p, false);
        logins.yieldElsewhere = (name, number) -> backbone.mapYield(number, name);
        logins.socials = backbone;
        platform.opened(this, transport);
        this.gameThread = Thread.ofPlatform().name(config.game().serverName() + " : GameThread").start(this::loop);
        countdown.register();
    }

    /**
     * The JVM's sockets once the game port listens ({@link Platform#jvm}): the world's certificate, its bot transport, its
     * own WebSocket port, the JVM's WebSocket endpoint, its map feed on the JVM's map links and the bot transport's port.
     */
    void openSockets(SocketTransport sockets) throws IOException {
        metrics.connections(sockets::openByWire);
        world.tls = certificate(config);
        this.botTransport = settings.botTransport().enabled() ? botTransport(sockets) : null;
        // upstream_websocket: false opens no world's own WebSocket port: the JVM's links have their endpoint.
        // A deliberate deviation (design §2, D-ws-bot-links-only).
        this.webSocketPort = config.game().wantFeatureWebsockets() && settings.botTransport().upstreamWebSocket()
                ? listenWebSocket(sockets, config) : -1;
        if (botTransport != null) {
            listenEndpoint(botTransport.transport());
            backbone.mapSessionReceiver(botTransport.transport().maps()::session);
            backbone.mapYieldReceiver(this::mapYield);
        }
        // The world on the JVM's map links (docs/2026-11-24-world-map.md §7.3): its feed read on a thread of the map's.
        if (botTransport != null && worldFeed != null) {
            int number = host.worldNumber(config.game().worldNumber());
            this.mapFeed = new fastrsc.server.feed.MapFeed(worldFeed, number, botTransport.transport().maps().hub(), log::line);
            this.ownTaps = new fastrsc.server.feed.OwnTaps(world, number, this::byIndex,
                    new fastrsc.server.player.ClientState(world, worldEntry, playerTick.packets().friends()), log::line);
            botTransport.transport().maps().tap(ownTaps);
            botTransport.transport().maps().bots(engineLinks.watch());
            botTransport.transport().maps().memory(engineLinks.memory(store));
            botTransport.transport().maps().owners(() -> host.hostedOwners(log::line));
        }
        if (botTransport != null && settings.botTransport().port() != 0) {
            fastrsc.server.net.BotTransport t = botTransport.transport();
            int was = t.port();
            int bots = t.listen(settings.bindAddress().orElse(null), settings.botTransport().port());
            if (was < 0) {
                log.line("the bot transport listens on port " + bots + (world.tls == null ? ", in the clear from loopback alone" : ""));
            } else if (bots != settings.botTransport().port()) {
                log.line("WARNING the JVM's bot transport listens on port " + bots + ", for every world of its realm: this world's"
                        + " bot_transport_port " + settings.botTransport().port() + " is not opened");
            }
        }
        if (botTransport != null && !settings.botTransport().compression()) {
            log.line("bot_transport_compression: off: no bot link is compressed, and links from every host are taken uncompressed");
        }
        if (!settings.botTransport().upstreamWebSocket()) {
            log.line("upstream_websocket: false: no WebSocket port of the world's own; the game's WebSocket is not served");
        }
        if (settings.hostedEngineSocket().isPresent()) {
            String path = settings.hostedEngineSocket().get();
            try {
                if (engineLinks.listen(path, () -> fastrsc.server.net.EngineSocket.listen(engineLinks, java.nio.file.Path.of(path), log::line))) {
                    log.line("the hosted engine's links are taken at " + path);
                } else {
                    log.line("WARNING the JVM's hosted engine links are taken elsewhere: this world's hosted_engine_socket " + path
                            + " is not opened");
                }
            } catch (IOException e) {
                throw e;
            } catch (Exception e) {
                throw new IOException("the hosted engine's socket at " + path + ": " + e, e);
            }
        }
    }

    /**
     * Boots a world from {@code dataRoot}, upstream's working directory: {@code connections.conf}, then
     * {@code conf} (relative to the data root, or absolute), then {@code overrides} on top; its store and its socials'
     * reach are {@code host}'s.
     */
    public static GameServer boot(WorldHost host, Path dataRoot, String conf, Map<String, String> overrides, Path logDir)
            throws IOException {
        ConfSettings raw = confs(dataRoot, conf, overrides);
        ServerConfig config = ConfigParser.parse(raw, dataRoot, conf + " + " + overrides.size() + " override(s)");
        Settings settings = Settings.read(raw, config.game().gameTick(), host.hostsStore());
        fastrsc.server.net.BotSettings.checkOverrides(overrides, settings.botTransport());
        String imageId = dataRoot.toAbsolutePath().normalize() + "|" + ImageKey.of(config);
        WorldImage image = IMAGES.get(imageId);
        if (image == null) {
            image = WorldImage.build(dataRoot, config);
            IMAGES.put(imageId, image);
        }
        ServerLog log = new ServerLog(logDir, config.game().serverName());
        return new GameServer(host, config, settings, image, dataRoot, log);
    }

    /** What a world boots from: {@code connections.conf}, then {@code conf} (relative to the data root, or absolute), then {@code overrides}. */
    public static ConfSettings confs(Path dataRoot, String conf, Map<String, String> overrides) throws IOException {
        Path confPath = Path.of(conf).isAbsolute() ? Path.of(conf) : dataRoot.resolve(conf);
        return ConfSettings.empty().read(dataRoot.resolve("connections.conf")).read(confPath).override(overrides);
    }

    /** The hour the server boots in, a lockstep world's clock origin when none is given (reference Server.java:160-165). */
    static long alignedHour(long wallMs) {
        return wallMs - Math.floorMod(wallMs, 3_600_000L);
    }

    public ServerConfig config() {
        return config;
    }

    public Settings settings() {
        return settings;
    }

    /**
     * What a custom client built on the world's own definitions sends after its login, its limitations
     * ({@link fastrsc.server.login.LoginRequest#worldLimits}): what a host's own client logs in with.
     */
    public byte[] loginLimits() {
        return mapLimits.clone();
    }

    /** The view's self-checks, on with the test capability; a host turns them off to run the view as a live world does. */
    public void viewChecks(boolean on) {
        viewUpdater.checkPacked(on);
        log.line("the view's self-checks " + (on ? "on" : "off"));
    }

    public int port() {
        return transport.port();
    }

    /** The WebSocket port; -1 when none listens. */
    public int webSocketPort() {
        return webSocketPort;
    }

    /** The world feed ({@link fastrsc.server.feed.FeedSettings}); else null. */
    public fastrsc.server.feed.WorldFeed worldFeed() {
        return worldFeed;
    }

    /**
     * {@code want_feature_websockets}' listener on {@code ws_server_port} (Server.java:477-493, :544-561), whose every
     * connection is a WebSocket one: here it does not start, and says why, a deliberate deviation (design §2, U57).
     */
    private int listenWebSocket(SocketTransport sockets, ServerConfig config) {
        int port = config.game().wsServerPort();
        String cert = config.database().sslServerCertPath().trim();
        String key = config.database().sslServerKeyPath().trim();
        if (cert.isEmpty() || key.isEmpty()) {
            log.line("ERROR: the WebSocket listener on port " + port + " is not started: want_feature_websockets needs "
                    + (cert.isEmpty() ? key.isEmpty() ? "ssl_server_cert_path and ssl_server_key_path" : "ssl_server_cert_path"
                            : "ssl_server_key_path"));
            return -1;
        }
        if (world.tls == null) {
            log.line("ERROR: the WebSocket listener on port " + port + " is not started: its certificate cannot be read");
            return -1;
        }
        try {
            return sockets.listen(port, new fastrsc.server.net.WebSocketWire(world.tls, new fastrsc.server.net.WebSocketWire.Options(
                    settings.wsServerPath(), java.util.Set.copyOf(settings.clientAddresses().headers()),
                    java.util.Set.copyOf(settings.wsOrigins()))));
        } catch (IOException e) {
            log.line("ERROR: the WebSocket listener on port " + port + " is not started: " + e);
            return -1;
        }
    }

    /**
     * The world's certificate ({@code ssl_server_cert_path}, {@code ssl_server_key_path}), for its WebSocket port, the
     * JVM's WebSocket endpoint and the bot transport's TCP port; null without both files, or when they cannot be read,
     * which is logged.
     */
    private fastrsc.server.net.Tls certificate(ServerConfig config) {
        String cert = config.database().sslServerCertPath().trim();
        String key = config.database().sslServerKeyPath().trim();
        if (cert.isEmpty() || key.isEmpty()) {
            return null;
        }
        try {
            return fastrsc.server.net.Tls.load(Path.of(cert), Path.of(key));
        } catch (IOException | java.security.GeneralSecurityException e) {
            log.line("ERROR: the certificate " + cert + " cannot be read: " + e);
            return null;
        }
    }

    /**
     * {@code fastrsc_websocket_port}: the JVM's one WebSocket endpoint for links, which the first world to boot with it
     * opens and every world of the transport is served on; the world then publishes the endpoint's name for the website's
     * world list ({@link WorldHost#linkEndpoint}). A world naming another port or name is warned of: it is served on the
     * JVM's all the same.
     */
    private void listenEndpoint(fastrsc.server.net.BotTransport t) {
        fastrsc.server.net.BotSettings s = settings.botTransport();
        if (s.endpointPort() != 0) {
            int was = t.webSocketPort();
            try {
                int port = t.listenWebSocket(settings.bindAddress().orElse(null), s.endpointPort(), s.endpointName(),
                        settings.clientAddresses(), settings.clientAddresses().headers(), settings.wsOrigins());
                if (was < 0) {
                    log.line("the JVM's WebSocket endpoint " + fastrsc.server.net.BotSettings.endpointPath(s.endpointName())
                            + " listens on port " + port + (world.tls == null ? ", in the clear alone" : ""));
                }
            } catch (IOException e) {
                throw new java.io.UncheckedIOException("the JVM's WebSocket endpoint on port " + s.endpointPort() + " cannot be opened", e);
            }
        }
        String name = t.endpointName();
        if (name == null) {
            return;
        }
        if (s.endpointPort() != t.webSocketPort() || !name.equals(s.endpointName())) {
            log.line("WARNING the JVM's WebSocket endpoint is " + fastrsc.server.net.BotSettings.endpointPath(name) + " on port "
                    + t.webSocketPort() + ", for every world of the JVM: this world's fastrsc_websocket_port " + s.endpointPort()
                    + " and fastrsc_websocket_name " + s.endpointName() + " are not opened");
        }
        host.linkEndpoint(name);
    }

    /**
     * The bot transport (docs/bot-transport.md, docs/launcher-tunnel.md §6): the JVM's for the realm when the host shares
     * one, every world of the realm on the JVM served by one link, else this world's own; its links on the JVM's WebSocket
     * endpoint ({@link #listenEndpoint}) and on {@code bot_transport_port}, each channel a connection of its world's own. The first world
     * of the realm to boot sets the transport's switches; the first by number attached, its certificate, trusted proxies,
     * session checks and log.
     * A deliberate deviation (design §2, D-bot-transport).
     */
    private fastrsc.server.net.BotTransport.World botTransport(SocketTransport sockets) {
        java.util.function.Supplier<fastrsc.server.net.BotTransport> make = () -> new fastrsc.server.net.BotTransport(
                settings.botTransport(), host.realm());
        fastrsc.server.net.BotTransport.Shared shared = host.botTransports();
        fastrsc.server.net.BotTransport t;
        if (shared == null) {
            t = make.get();
            ownBotTransport = t;
        } else {
            t = shared.get(host.realm(), make);
        }
        fastrsc.server.net.BotTransport.World w = t.attach(new fastrsc.server.net.BotTransport.Hooks() {
            public int world() {
                return host.worldNumber(config.game().worldNumber());
            }

            public byte[] configFrame() {
                return configFrame;
            }

            public void reattach(Connection c, java.util.function.Consumer<Boolean> done) {
                inbox.add((Runnable) () -> {
                    boolean ok = false;
                    try {
                        ok = GameServer.this.reattach(c);
                    } catch (RuntimeException e) {
                        log.line("the reattach of " + c + " failed: " + e);
                        log.trace(e);
                    }
                    done.accept(ok);
                });
            }

            public java.util.concurrent.CompletableFuture<fastrsc.server.login.SessionTokens.Opens> tokenKind(byte[] hash) {
                return store.tokenKind(hash);
            }

            public java.util.concurrent.CompletableFuture<byte[]> mapKey(long id) {
                return store.mapTokenKey(id);
            }

            public void logOut(Connection c) {
                inbox.add((Runnable) () -> {
                    Session s = preLogin.session(c);
                    if (s != null && s.player != null) {
                        logOutThenClose(s.player);
                    } else {
                        c.close();
                    }
                });
            }

            public void log(String line) {
                log.line(line);
            }

            public int clientVersion() {
                return config.game().clientVersion();
            }

            public byte[] mapLimits() {
                return mapLimits;
            }

            public int idleMs() {
                return config.game().idleTimer();
            }

            public int hostedClientVersion() {
                return GameServer.this.hostedClientVersion();
            }

            public boolean self(Connection c, int[] out) {
                return seatSelf(c, out);
            }

            public void interests(Connection c, int interests) {
                seatInterests(c, interests);
            }

            public int tick() {
                return (int) world.tick();
            }

            public long freeSlots() {
                return logins.freeSlots();
            }

            public int closedCode(Connection c) {
                return seatClosedCode(c);
            }

            public void onGameThread(Runnable r) {
                inbox.add(r);
            }

            public Connection online(long hash) {
                Player p = byHash.get(hash);
                if (p == null || !p.loggedIn || p.unregistering) {
                    return null;
                }
                Session s = sessionOf.get(p);
                return s == null || s.closed ? null : s.connection;
            }

            public void queue(Connection c, fastrsc.server.net.Frame f) {
                preLogin.on(new NetEvent.Read(c, f));
            }

            public javax.net.ssl.SSLContext tls() {
                return world.tls == null ? null : world.tls.get();
            }

            public boolean trustedPeer(java.net.InetAddress peer) {
                return settings.clientAddresses().trusts(peer);
            }
        }, this::received, sockets::takeOrdinal);
        w.publicClientsOnly(settings.clientAddresses().publicOnly());
        metrics.botLinks(t::linkTotals);
        return w;
    }

    /**
     * A bot channel's player, held after its link was lost or stalled on a link the server has not seen die, taken up by
     * an open on another link (docs/bot-transport.md §3.10): the windows a fresh login cannot show ended as the game ends
     * them for a player who walks away, what was waiting for the old client dropped, then the full login state as a join
     * sends it, the views emptied so the next update sends everything in range as new, and a sleeping player its sleep
     * screen again. Combat, prayers, poison, the walk queue and every event run on. False for a player leaving or gone.
     * A deliberate deviation (design §2, D-bot-reattach).
     */
    private boolean reattach(Connection c) {
        Session s = preLogin.session(c);
        Player p = s == null ? null : s.player;
        if (p == null || s.closed || !p.loggedIn || p.unregistering || p.logoutQueued || p.saving) {
            return false;
        }
        if (!p.attached.isEmpty()) {
            // Beside another session, the windows the others show stay open: this session alone is sent the state
            // anew (D-attach).
            refresh(p, s);
            log.line("reattach name=" + p.username + " ip=" + c.hostAddress() + " index=" + p.index + " sessions=" + (p.attached.size() + 1));
            return true;
        }
        fastrsc.server.action.Actions actions = playerTick.actions();
        if (p.trade.recipient != null || p.trade.active) {
            p.trade.resetAll();
        }
        if (!p.duel.dueling() && (p.duel.recipient != null || p.duel.active)) {
            p.duel.resetAll();
        }
        if (p.menuHandler != null) {
            actions.resetMenuHandler(p);
        }
        if (p.accessingBank) {
            actions.resetBank(p);
        }
        if (p.shop != null) {
            actions.resetShop(p);
        }
        p.out.dropFrame();
        p.out.discard();
        p.view.reset();
        // A hosted seat is sent no server configs (D-hosted-engine).
        if (p.profile.family() == fastrsc.server.protocol.ClientProfile.Family.CUSTOM && !c.hosted()) {
            p.out.raw(configFrame);
        }
        worldEntry.sendReattached(p);
        if (p.sleeping) {
            world.sleep.resend(p);
        }
        p.lastClientActivity = world.gameTime();
        log.line("reattach name=" + p.username + " ip=" + c.hostAddress() + " index=" + p.index);
        return true;
    }

    // ---- a character's sessions (docs/hosted-engine.md §11): a deliberate deviation (design §2, D-attach) ----

    /** What a client holds of its panels and screens, which an attaching session is sent. */
    private fastrsc.server.player.ClientState clientState;

    /** {@code p}'s sessions: its first, then those attached beside it. */
    private List<Session> sessions(Player p) {
        List<Session> out = new java.util.ArrayList<>(1 + p.attached.size());
        Session s = sessionOf.get(p);
        if (s != null) {
            out.add(s);
        }
        for (Player.Attached a : p.attached) {
            out.add(a.session);
        }
        return out;
    }

    /** The custom client's version a hosted seat logs in at: the world's own, where that is a custom client's. */
    private int hostedClientVersion() {
        int v = config.game().clientVersion();
        return fastrsc.server.protocol.ClientProfile.Family.of(v) == fastrsc.server.protocol.ClientProfile.Family.CUSTOM ? v
                : HOSTED_CLIENT_VERSION;
    }

    /** The player of hosted connection {@code c} as a seat's tick names it ({@code EngineWorld.Hooks.self}). */
    private boolean seatSelf(Connection c, int[] out) {
        Session s = preLogin.session(c);
        Player p = s == null ? null : s.player;
        if (p == null || !p.loggedIn) {
            return false;
        }
        out[0] = p.index;
        out[1] = p.x;
        out[2] = p.y;
        out[3] = p.walkQueue.isEmpty() ? 0 : fastrsc.server.net.EngineFrames.WALKING;
        return true;
    }

    /** The CLOSED code of hosted connection {@code c}'s close, as its player's logout gave it ({@code EngineWorld.Hooks.closedCode}). */
    private int seatClosedCode(Connection c) {
        Session s = preLogin.session(c);
        Player p = s == null ? null : s.player;
        return p == null ? 0 : fastrsc.server.net.EngineFrames.closedCode(p.logoutEnd);
    }

    /** Hosted connection {@code c}'s records those of {@code interests} from now on ({@code EngineWorld.Hooks.interests}). */
    private void seatInterests(Connection c, int interests) {
        Session s = preLogin.session(c);
        Player p = s == null ? null : s.player;
        fastrsc.server.protocol.Outbox o = p == null ? null : outboxOf(p, s);
        if (o != null && c.hosted()) {
            o.plain(fastrsc.server.protocol.Codecs.Framing.CUSTOM, fastrsc.server.protocol.HostedGenerator.of(interests));
        }
    }

    /** {@code p}'s hosted seat: its first session where that is one, else the first attached; null for none. */
    private Session hostedSession(Player p) {
        for (Session s : sessions(p)) {
            if (s.connection.hosted()) {
                return s;
            }
        }
        return null;
    }

    /** The outbox of {@code s}, one of {@code p}'s sessions; null for a session not {@code p}'s. */
    private fastrsc.server.protocol.Outbox outboxOf(Player p, Session s) {
        if (sessionOf.get(p) == s) {
            return p.out;
        }
        for (Player.Attached a : p.attached) {
            if (a.session == s) {
                return a.out;
            }
        }
        return null;
    }

    /**
     * How many sessions {@code p} has, its first counted while its connection stands (a silent one too, a lost link's),
     * or -1 where none may attach: not in the world, leaving, played from the map (whose direct login takes it over), or
     * its session another world's.
     */
    private int sessionCount(Player p) {
        if (!p.membership.inWorld() || !p.loggedIn || p.removed || p.unregistering || p.logoutQueued || p.sessionLost
                || p.mapControlled) {
            return -1;
        }
        Session s = sessionOf.get(p);
        return (s == null || s.closed || p.connectionClosed ? 0 : 1) + p.attached.size();
    }

    /**
     * A login answered as attaching ({@link Logins#takeAttaches}), at the tick's start: its connection framed for its
     * family, as a join's is, and sent, alone, what a client holds of the character (the world info, then
     * {@link fastrsc.server.player.ClientState}'s panels and open screens); its view begins empty, so the update phase
     * sends it everything in range. Beside a session that stands, it is attached, with a view of its own but for a seat;
     * where every session had closed, it is the player's first again, the player's view emptied and its wait to leave
     * ended. A connection closed meanwhile is nothing; a player gone meanwhile closes it.
     */
    private void attach(Logins.Attach a) {
        Session s = a.session();
        Player p = a.player();
        Connection c = s.connection;
        if (s.closed) {
            return;
        }
        int before = sessionCount(p);
        if (before < 0) {
            log.line("attach name=" + p.username + " not made: its player left first");
            c.close();
            return;
        }
        fastrsc.server.protocol.ClientProfile.Family family = p.profile.family();
        fastrsc.server.protocol.Outbox out = new fastrsc.server.protocol.Outbox();
        fastrsc.server.protocol.Codecs.Framing framing = c.botChannel() ? fastrsc.server.protocol.Codecs.channelFraming(family)
                : fastrsc.server.protocol.Codecs.framing(family);
        boolean hosted = c.hosted();
        if (hosted) {
            out.plain(fastrsc.server.protocol.Codecs.Framing.CUSTOM, fastrsc.server.protocol.HostedGenerator.of(c.interests()));
        } else if (framing == fastrsc.server.protocol.Codecs.Framing.ISAAC) {
            int[] keys = a.request().isaacKeys();
            c.authentic(new fastrsc.server.protocol.Isaac(keys), fastrsc.server.protocol.Codecs.opcodeCheck(family));
            out.authentic(new fastrsc.server.protocol.Isaac(keys), family);
        } else if (framing != fastrsc.server.protocol.Codecs.Framing.CUSTOM) {
            c.plain(fastrsc.server.net.FrameReader.Framing.valueOf(framing.name()));
            out.plain(framing, fastrsc.server.protocol.Codecs.generator(family, world));
        }
        if (!hosted) {
            out.bound(p.profile.maxPacketLength(), oversized(p));
        }
        c.joined(true);
        c.named(p.username);
        s.player = p;
        if (framing == fastrsc.server.protocol.Codecs.Framing.CUSTOM && !hosted) {
            out.raw(configFrame);
        }
        out.toldOnTutorial = p.out.toldOnTutorial;
        out.toldOnBlackHole = p.out.toldOnBlackHole;
        if (before == 0) {
            out.recorder = p.out.recorder;
            sessionOf.put(p, s);
            p.out = out;
            p.view.reset();
            p.connectionRestored();
            firstSession(p, c);
        } else {
            fastrsc.server.view.PlayerView view = null;
            if (!hosted) {
                view = new fastrsc.server.view.PlayerView();
                view.reset();
            }
            p.attached.add(new Player.Attached(s, out, view));
            p.hostedMemory = hostedMemory(p);
        }
        sendState(p, out);
        p.lastClientActivity = world.gameTime();
        if (world.inbound != null) {
            world.inbound.session(world.tick(), world.wallTime(), p.index, p.databaseId, true, s.ordinal());
        }
        log.line("attach name=" + p.username + " ip=" + c.hostAddress() + " index=" + p.index + " sessions=" + (before + 1)
                + (hosted ? " hosted" : c.botChannel() ? " linked" : ""));
    }

    /**
     * What a client holds of {@code p}, to {@code out} alone: the world info, then its panels and open screens, the sleep
     * screen with the picture of the word the character sleeps on, none drawn anew.
     */
    private void sendState(Player p, fastrsc.server.protocol.Outbox out) {
        out.send(worldEntry.worldInfo(p));
        for (fastrsc.server.protocol.Outbound o : clientState.apply(p)) {
            if (o instanceof fastrsc.server.protocol.Outbound.Built b && b.opcode() == fastrsc.server.player.ClientState.SLEEP_SCREEN
                    && p.sleepPicture != null) {
                out.sendLater(b.opcode(), p.sleepPicture);
            } else {
                out.send(o);
            }
        }
    }

    /**
     * {@code s}, one of {@code p}'s sessions beside another, taken up again by its link (a bot channel's or a seat's
     * reattach): what waited for it dropped, its view emptied, and the state sent to it alone, as an attach sends it.
     */
    private void refresh(Player p, Session s) {
        fastrsc.server.protocol.Outbox out = outboxOf(p, s);
        out.dropFrame();
        out.discard();
        if (sessionOf.get(p) == s) {
            p.view.reset();
        } else {
            for (Player.Attached a : p.attached) {
                if (a.session == s && a.view != null) {
                    a.view.reset();
                }
            }
        }
        if (p.profile.family() == fastrsc.server.protocol.ClientProfile.Family.CUSTOM && !s.connection.hosted()) {
            out.raw(configFrame);
        }
        sendState(p, out);
        p.lastClientActivity = world.gameTime();
    }

    /**
     * {@code p}'s session {@code c} is its first now: the player is a seat's, its view kept of its NPCs and its zone
     * alone, or a client's, its view whole.
     */
    private void firstSession(Player p, Connection c) {
        p.hosted = c.hosted();
        // A trusted seat's engine makes its views; a hosted-family channel's player has the whole view kept, as a socket's.
        p.viewNpcsOnly = c.trusted() && !c.viewsChecked();
        p.linked = c.botChannel();
        p.hostedMemory = hostedMemory(p);
        p.viewOut = viewOut(p, c);
    }

    /**
     * Where the view updates of {@code c}'s player are made, a hosted-family channel's, as its custom client's within that
     * client's buffer, for the update to write as VIEW records (docs/self-hosted-bots.md §3.3, D-hosted-family); null for
     * any other connection.
     */
    private fastrsc.server.protocol.Outbox viewOut(Player p, Connection c) {
        if (!c.hosted() || c.trusted()) {
            return null;
        }
        fastrsc.server.protocol.Outbox o = new fastrsc.server.protocol.Outbox();
        o.plain(fastrsc.server.protocol.Codecs.Framing.CUSTOM,
                fastrsc.server.protocol.Codecs.generator(fastrsc.server.protocol.ClientProfile.Family.CUSTOM, world));
        o.bound(p.profile.maxPacketLength(), oversized(p));
        return o;
    }

    /** The memory of {@code p}'s first seat, which its saves write; null for none. */
    private fastrsc.server.persist.HostedMemory.Source hostedMemory(Player p) {
        for (Session s : sessions(p)) {
            if (s.connection.trusted() && s.connection instanceof fastrsc.server.persist.HostedMemory.Source m) {
                return m;
            }
        }
        return null;
    }

    /**
     * {@code s}, one of its player's sessions, closed: one attached beside the first is let go of; the first, with others
     * standing, is followed by the one attached first, which brings its outbox and its view (a seat keeps the player's,
     * which moves as a seat's from now on). False where the close is the character's last session's, which leaves as a
     * lost connection does, or the player is leaving already.
     */
    private boolean detached(Session s) {
        Player p = s.player;
        for (int i = 0; i < p.attached.size(); i++) {
            if (p.attached.get(i).session == s) {
                p.attached.remove(i);
                if (!p.logoutQueued) {
                    p.hostedMemory = hostedMemory(p);
                    left(p, s);
                }
                return true;
            }
        }
        if (sessionOf.get(p) != s || p.attached.isEmpty() || p.logoutQueued || p.unregistering || p.connectionClosed) {
            return false;
        }
        Player.Attached next = p.attached.remove(0);
        next.out.recorder = p.out.recorder;
        sessionOf.put(p, next.session);
        p.out = next.out;
        if (next.view != null) {
            p.view = next.view;
        } else if (next.session.connection.trusted()) {
            p.view.keepNpcsOnly();
        } else {
            // A hosted-family channel was written no view while attached: its VIEW begins empty, as a join's.
            p.view.reset();
        }
        firstSession(p, next.session.connection);
        left(p, s);
        return true;
    }

    private void left(Player p, Session s) {
        filter.removePlayerConnection(s.connection);
        if (world.inbound != null) {
            world.inbound.session(world.tick(), world.wallTime(), p.index, p.databaseId, false, s.ordinal());
        }
        log.line("detach name=" + p.username + " ip=" + s.connection.hostAddress() + " index=" + p.index + " sessions="
                + (p.attached.size() + 1));
    }

    /**
     * A world without the test capability, as it boots ({@link Platform#live}): its crash reports, the carrier watch off
     * lockstep, and its inbound log, on disk when {@code inbound_log_dir} names a directory.
     */
    void keepReports() {
        Settings.Crash c = settings.crash();
        fastrsc.server.ops.CrashReports reports = new fastrsc.server.ops.CrashReports(c.dir().orElse(log.path().resolveSibling("crashes")),
                c.capMb() * 1024L * 1024L, config.game().serverName(), host.realm(), log::line, System::currentTimeMillis);
        crashReporter = (kind, why, e, involved) -> writeCrashReport(reports, kind, why, e, involved);
        if (!settings.lockstep()) {
            unwatch = fastrsc.server.ops.CarrierWatch.watch(log::line, reports.dir(), c.capMb() * 1024L * 1024L, host.realm());
        }
        Settings.Inbound in = settings.inbound();
        fastrsc.server.ops.InboundLogWriter writer = null;
        if (in.logDir().isPresent()) {
            try {
                writer = new fastrsc.server.ops.InboundLogWriter(in.logDir().get(), in.logMb() * 1024L * 1024L,
                        config.game().serverName(), INBOUND_CHUNKS, fastrsc.server.ops.InboundRecords.segment(
                                host.worldNumber(config.game().worldNumber()), inboundConfig(), config.game().serverName(), host.realm()),
                        log::line);
            } catch (java.io.IOException e) {
                throw new java.io.UncheckedIOException("the inbound log's directory " + in.logDir().get(), e);
            }
        }
        world.inbound = new fastrsc.server.ops.InboundLog(in.ringMb() * 1024 * 1024, writer);
    }

    /** The world's log file, once every line logged so far is in it; off the game thread, which never waits on the disk. */
    public String logFile() {
        log.drain();
        return log.path().toString();
    }

    /**
     * What the transport reads, on its IO threads: to the inbox, but a frame with no player that changes nothing. Off
     * lockstep a connection's session id is sent by a timer of its own from its accept, as upstream's thread sends it
     * (RSCConnectionHandler.java:37-46, RSCSessionIdSender.java:26-44), and whether it is sent, and how, follows the frames
     * read before it; the reference's lockstep sends it at a tick start ({@code PreLogin.tickStart}).
     */
    private void received(NetEvent e) {
        int timer = config.game().sessionIdSenderTimer();
        if (e instanceof NetEvent.Accepted a && !settings.lockstep() && timer > 0 && !a.connection().botChannel()) {
            Connection c = a.connection();
            gates.put(c, fastrsc.server.net.PreLoginGate.sendingSessionId(c, c.acceptedNanos(), timer,
                    id -> inbox.add(new NetEvent.SessionIdDecided(c))));
        }
        if (e instanceof NetEvent.Read r && !r.frame().joined()) {
            fastrsc.server.net.PreLoginGate g = gates.computeIfAbsent(r.connection(), c -> new fastrsc.server.net.PreLoginGate());
            // Under the gate's lock, so its timer's decision lands in the inbox in order with the frames read around it.
            synchronized (g) {
                if (g.passes(r.frame())) {
                    inbox.add(e);
                }
            }
            return;
        }
        if (e instanceof NetEvent.Closed c) {
            fastrsc.server.net.PreLoginGate g = gates.remove(c.connection());
            if (g != null) {
                g.cancel();
            }
        }
        // A read for a player only queues its packet for the player's tick (PreLogin.on), so it is handled at the next
        // item the game thread is woken for, which it comes before: the tick it lands on is the same.
        if (quietReads && e instanceof NetEvent.Read r && r.frame().joined()) {
            inbox.addQuietly(e);
        } else {
            inbox.add(e);
        }
    }

    // ---- the game thread ----

    private void loop() {
        try {
            while (!stopping) {
                Object item = inbox.take();
                do {
                    handle(item);
                } while (!stopping && (item = inbox.poll()) != null);
                if (preLogin.pending()) {
                    preLogin.run(false);
                }
            }
        } catch (InterruptedException e) {
            Thread.currentThread().interrupt();
        } catch (Throwable t) {
            log.line("game thread died: " + t);
            log.trace(t);
            crashReport("game-thread-died", "the game thread died", t, null);
        }
    }

    private void handle(Object item) {
        switch (item) {
            case NetEvent e -> preLogin.on(e);
            case Runnable completion -> {
                // Work done off the game thread, applied between ticks; a failure is logged, as upstream's login
                // executor logs whatever its pass throws, an Error too, and runs the next (LoginExecutor.java:56-73).
                try {
                    completion.run();
                } catch (Throwable e) {
                    log.line("Error executing login executor run(): " + e);
                    log.trace(e);
                }
            }
            case Command c -> {
                try {
                    c.done().complete(c.work().call());
                } catch (Throwable t) {
                    log.trace(t);
                    c.done().completeExceptionally(t);
                }
            }
            default -> throw new IllegalStateException("unknown inbox item " + item);
        }
    }

    /** Runs {@code work} on the game thread between ticks and waits for it. */
    public <T> T call(Callable<T> work, long timeoutMs) throws TimeoutException {
        CompletableFuture<Object> done = new CompletableFuture<>();
        inbox.add(new Command(work, done));
        try {
            @SuppressWarnings("unchecked")
            T t = (T) done.get(timeoutMs, TimeUnit.MILLISECONDS);
            return t;
        } catch (InterruptedException e) {
            Thread.currentThread().interrupt();
            throw new IllegalStateException("interrupted", e);
        } catch (ExecutionException e) {
            throw new IllegalStateException("failed on the game thread: " + e.getCause(), e.getCause());
        }
    }

    // ---- the tick ----

    /**
     * One tick, in the reference's phase order (Server.java:939-1036 at the reference; upstream
     * Server.java:704-758).
     */
    private Void tick() {
        if (fatal != null) {
            return null;
        }
        fastrsc.server.tick.TickEvent timing = new fastrsc.server.tick.TickEvent();
        boolean timed = timing.isEnabled();
        if (timed) {
            timing.start();
        }
        // A fenced world may write nothing more (design §8): it stops, saving nobody.
        if (host.fenced()) {
            if (!fenced) {
                fenced = true;
                log.line("fenced: another boot holds this world, or it was declared down; stopping without saving anyone");
                // Then the process exits, its other worlds stopping with their saves, for its supervisor to boot the realm
                // again: only a new instance can take the world's number back, and a JVM that lost it may have lost the
                // others' too.
                Thread.ofPlatform().name(config.game().serverName() + " : fenced").start(() -> {
                    try {
                        halt();
                    } finally {
                        exit.accept(FENCED_STATUS);
                    }
                });
            }
            return null;
        }
        // With want_custom_walking_speed, Server.run moves everyone on each poll that runs no tick (Server.java:782-791):
        // it polls every 10 ms (:344) and a tick takes one poll in every game tick, so (game tick - 1) / 10 polls fall
        // between two ticks, all run here as the tick comes due (reference Server.customWalkPolls). Game time stands
        // still between ticks, so the first steps whoever is due and the rest run the behaviours and walk-to actions.
        if (config.game().wantCustomWalkSpeed()) {
            for (int poll = (config.game().gameTick() - 1) / 10; poll > 0; poll--) {
                try {
                    for (Player p : byIndex()) {
                        playerTick.customWalk(p);
                    }
                    npcAi.customWalk();
                } catch (UnsupportedOperationException e) {
                    world.notBuilt.contain(e, "the world", "a walking poll");
                } catch (RuntimeException e) {
                    // The poll sits inside run()'s catch: what throws ends the poll, logged (Server.java:793-795).
                    log.line("Exception in Server run(): " + e);
                }
            }
        }
        // The SQL pool's work asked for in the tick, done before the next (SqlLane).
        world.sql.runBetweenTicks();
        // What other worlds sent, applied first between ticks (design §8); nothing for a world on its own.
        backbone.tickBoundary();
        world.wordFilter.boundary();
        // Between ticks: the auction house first, so a save at this boundary sees what it did (reference Server.java:940-944).
        if (market != null) {
            market.process();
        }
        preLogin.run(true);
        if (world.tick() % FILTER_SWEEP_TICKS == 0) {
            filter.sweep();
        }
        accountChanges();
        logins.runBetweenTicks();
        List<Logins.Join> joins = logins.takeJoins();
        List<Logins.Attach> attaches = logins.takeAttaches();
        preLogin.tickStart();
        fence(false);
        if (timed) {
            timing.between = timing.split();
        }

        // Phase 1, the events with no player: the NPCs' stat restoration (boot's events), then what
        // was queued since in insertion order, then the held joins, "Login Player" events queued
        // between ticks (LoginRequest.java:154-170, reference LockstepGate.ticked).
        if (settings.npcSleep()) {
            sleepPass();
        }
        statRestore.process(npcAi::asleep);
        while (!logoutCloses.isEmpty() && logoutCloses.peek().tick() <= world.tick()) {
            logoutCloses.poll().connection().close();
        }
        world.events.runNonPlayer();
        for (Logins.Join j : joins) {
            join(j);
        }
        // The sessions attaching to characters in the world, after the joins, in the order their logins were answered
        // (D-attach).
        for (Logins.Attach a : attaches) {
            attach(a);
        }
        if (timed) {
            timing.events = timing.split();
        }
        npcAi.process();
        if (timed) {
            timing.npcAi = timing.split();
        }
        // Phase 4: players in PID order, then the reshuffle (reference Server.java:962-971).
        if (world.shufflePidOrder.getAsBoolean()) {
            for (int pid : world.pid.order()) {
                Player p = playerSlots[pid];
                if (p != null) {
                    playerTick.process(p);
                }
            }
            if (world.tick() % world.shufflePidOrderInterval.getAsInt() == 0) {
                world.pid.shuffle(world.streams);
            }
        } else {
            for (Player p : byIndex()) {
                playerTick.process(p);
            }
        }
        if (timed) {
            timing.playerTicks = timing.split();
        }
        // Phase 5, pidless catching (GameStateUpdater.java:1400-1412): once every player has moved, a PvP
        // attack's walk-to tried again, so the later player in PID order can still catch the earlier one.
        if (world.pidlessCatching.getAsBoolean()) {
            for (Player p : byIndex()) {
                fastrsc.server.action.WalkToAction a = p.walkToAction;
                if (a != null && a.isPvPAttack() && a.shouldExecute()) {
                    playerTick.guard(p, "pidless catching", a::execute, false);
                }
            }
        }
        // Phase 5b, Jagex's shop cycle after every player's actions, a deliberate deviation (design §2, U243).
        try {
            world.shopCycle();
        } catch (RuntimeException e) {
            log.line("Exception in the shop cycle: " + e);
            log.trace(e);
        }
        playerTick.processGlobalMessages(byIndex());
        if (timed) {
            timing.global = timing.split();
        }
        // Phase 7, logouts, each player's guarded as upstream's are (Server.java:731-733).
        for (Player p : byIndex()) {
            playerTick.guard(p, "logout processing", () -> processLogout(p), false);
        }
        if (timed) {
            timing.logouts = timing.split();
        }
        if (settings.npcSleep()) {
            int standing = playerPositions();
            npcAi.wakeNear(playerXs, playerYs, standing);
        }
        long flushedBefore = flushed;
        viewUpdater.startUpdates();
        if (botTransport != null) {
            botTransport.tickStarted();
        }
        platform.holdWakes();
        try {
            updates();
        } finally {
            platform.wakeHeld();
            if (botTransport != null) {
                botTransport.flushPoint();
            }
        }
        int[] scenery = viewUpdater.sceneryCounts();
        if (timed) {
            timing.updates = timing.split();
            timing.flushed = flushed - flushedBefore;
            timing.scenerySettled = scenery[0];
            timing.sceneryCell = scenery[1];
            timing.sceneryRegions = scenery[2];
            timing.sceneryObjects = scenery[3];
        }
        // Phase 9, cleanup: Mob.resetAfterUpdate for players and NPCs (GameStateUpdater.java:1285-1291, Mob.java:950-955). The
        // world feed copies what changed first, its update flags still set.
        engineFeed();
        fastrsc.server.feed.FeedRecorder feed = world.feed;
        boolean sampled = feed != null && feed.begin(world.tick());
        for (Player p : players) {
            if (sampled) {
                feed.player(p);
            } else if (feed != null) {
                feed.skipped(p);
            }
            p.hasMoved = false;
            p.spriteChanged = false;
            p.appearanceChanged = false;
            p.teleporting = false;
            p.chat = null;
            p.pluginChat = false;
            p.projectile = null;
            p.damageUpdate = fastrsc.server.model.Mob.NO_DAMAGE;
            p.actionBubble = -1;
            p.hpUpdate = -1;
        }
        for (int i = 0; i < world.npcCount; i++) {
            Npc n = world.npcs[i];
            if (sampled) {
                feed.npc(i, n);
            }
            if (n != null) {
                n.hasMoved = false;
                n.spriteChanged = false;
                n.teleporting = false;
                n.damageUpdate = fastrsc.server.model.Mob.NO_DAMAGE;
                n.chat = null;
                n.pluginChat = false;
                n.projectile = null;
            }
        }
        if (sampled) {
            feed.end();
        }
        // The owner taps' seeds read the views every player's update left; their copies change no byte sent.
        if (ownTaps != null) {
            ownTaps.tick();
        }
        world.events.cleanup();
        // Phase 10, the combat "vacuum" (Server.java:741-756): an NPC whose combat event stopped while it kept an opponent.
        for (int i = 0; i < world.npcCount; i++) {
            Npc n = world.npcs[i];
            if (n != null && n.combatEvent != null && !n.combatEvent.running() && n.opponent != null) {
                // Possibly not who killed it: a ranged or magic kill, say (Server.java:749-751).
                if (n.level[Npc.HITS] <= 0) {
                    npcDeath.killedBy(n, n.opponent);
                }
                combat.resetCombatEvent(n);
            }
        }
        // The hosted engine's frames, the tick's last writes: a deliberate deviation (design §2, D-hosted-engine).
        if (engineDump != null) {
            dumpEngineFeed();
        }
        engine.tickEnd((int) world.tick(), engineWire);
        fence(true);
        inboundTickEnd();
        checkMembership();
        computeDigest();
        if (timed) {
            timing.cleanup = timing.split();
            timing.tick = world.tick();
            timing.players = players.size();
            timing.npcs = world.npcCount;
            timing.finish();
        }
        backbone.tickEnd();
        // After the tick, before it advances (Server.java:765-770).
        countdown.afterTick();
        world.advanceTick();
        logins.tickDone();
        return null;
    }

    /** Phase 8, the update packets, in world-list order (reference Server.java:986-993). */
    private void updates() {
        for (Player p : byIndex()) {
            // A closed channel takes no more packets (Player.java:2547-2549).
            if (p.logoutQueued) {
                continue;
            }
            try {
                viewUpdater.sendUpdatePackets(p);
                // The time-outs run for every player, a deliberate deviation (design §2, U122), so one changing its
                // appearance is saved and timed out as any other.
                fastrsc.server.player.PlayerEvents.updateTimeouts(world, p, this::periodicSave, playerTick.packets().triggers());
            } catch (RuntimeException e) {
                if (e instanceof UnsupportedOperationException u) {
                    world.notBuilt.contain(u, NotBuilt.who(p), "the view update");
                }
                // One player's failure is its own: logged, the player forced out, the packet being built lost, the
                // rest of the tick run (GameStateUpdater.java:88-91).
                metrics.engineException();
                log.line("Exception during GameStateUpdater sendUpdatePackets: " + e);
                log.trace(e);
                p.out.dropFrame();
                for (Player.Attached a : p.attached) {
                    a.out.dropFrame();
                }
                p.unregister(Player.Force.FORCED, LoginHistory.End.ERROR, "the view update failed");
            }
            flush(p.out, sessionOf.get(p).connection);
            for (Player.Attached a : p.attached) {
                flush(a.out, a.session.connection);
            }
        }
    }

    /**
     * With a hosted engine's link served, the world feed's samples are written for it too ({@link
     * fastrsc.server.feed.EngineWire}): by the map's recorder where the world has one, else by a recorder of its own, made
     * at the first link; a link waiting for a snapshot makes the next sample a full one. The recorder only reads the
     * world. A deliberate deviation (design §2, D-hosted-engine).
     */
    private void engineFeed() {
        if (!engine.served() && engineDump == null) {
            return;
        }
        if (engineWire == null) {
            engineWire = new fastrsc.server.feed.EngineWire();
            if (world.feed == null) {
                world.feed = fastrsc.server.feed.FeedRecorder.forEngine(world, engineWire, log::line);
                world.gameLogs.tap = world.feed::logged;
                engineOwnsFeed = true;
            } else {
                world.feed.engine(engineWire);
            }
        }
        engineWire.chat(engineDump != null || engine.wantsChat());
        if (engine.wantsSnapshot() || engineDump != null && (engineWire.samples() == 0 || world.tick() % DUMP_SNAPSHOTS == 0)) {
            world.feed.wantFull();
        }
    }

    /** The hosted engine's feed as {@link #engineFeedDump} keeps it, since the last {@link #engineFeedRead}; else null. */
    private volatile fastrsc.server.net.EngineFrames.Out engineDump;
    /** The ticks between the snapshots a dump takes: its deltas are checked against them. */
    private static final int DUMP_SNAPSHOTS = 200;

    /**
     * From the next tick on, each tick's WORLD section is kept with what the server shows each player of the world, for
     * {@link #engineFeedRead}, as no link has it: the checks of the hosted engine's mirror and tables against the server's
     * views, over a replay. A snapshot every {@value #DUMP_SNAPSHOTS} ticks.
     * A deliberate deviation (design §2, D-hosted-engine).
     */
    public void engineFeedDump() {
        requireTestCapability();
        engineDump = new fastrsc.server.net.EngineFrames.Out(1 << 16);
        viewUpdater.keepHeard = true;
    }

    /**
     * What {@link #engineFeedDump} kept since the last call: each tick's {@code u32 tick, u32 ns} (the sample's encoding),
     * its delta and its snapshot (each a {@code u32 length}, 0 for none, and the section), then {@code u16} players, each
     * {@code u16 index}, what the server reads of it to make its view ({@code u8} the most players it holds, {@code i32}
     * the client's highest item id, {@code u8} 1 when its client echoes its own chat, {@code u8} its chat privacy, its
     * friends' and its ignored names' hashes, each {@code u16} counted {@code u64}s), what its view holds
     * ({@code PlayerView.seen}), and the NPCs hidden from it as a seat's record has them.
     */
    public byte[] engineFeedRead() {
        requireTestCapability();
        fastrsc.server.net.EngineFrames.Out o = engineDump;
        if (o == null) {
            throw new IllegalStateException("no engineFeedDump");
        }
        synchronized (o) {
            byte[] b = o.toByteArray();
            o.reset();
            return b;
        }
    }

    private void dumpEngineFeed() {
        fastrsc.server.net.EngineFrames.Out o = engineDump;
        fastrsc.server.feed.EngineWire w = engineWire;
        fastrsc.server.net.EngineFrames.Out delta = new fastrsc.server.net.EngineFrames.Out(256);
        fastrsc.server.net.EngineFrames.Out snapshot = new fastrsc.server.net.EngineFrames.Out(256);
        boolean sampled = w != null && (w.hasDelta() || w.hasSnapshot());
        if (w != null && w.hasDelta()) {
            w.appendDelta(delta);
        }
        if (w != null && w.hasSnapshot()) {
            w.appendSnapshot(snapshot);
        }
        synchronized (o) {
            o.u32(world.tick() & 0xFFFFFFFFL).u32(sampled ? Math.min(w.lastNanos(), 0xFFFFFFFFL) : 0);
            o.u32(delta.size());
            delta.appendTo(o);
            o.u32(snapshot.size());
            snapshot.appendTo(o);
            int countAt = o.size();
            o.u16(0);
            int n = 0;
            int[][] hidden = {new int[8]};
            for (Player p : players) {
                // A hosted seat's player has no view: its engine makes its own. One whose logout is queued got no update.
                if (!p.loggedIn || p.index < 0 || p.hosted || p.logoutQueued) {
                    p.view.heardRead();
                    continue;
                }
                o.u16(p.index);
                o.u8(p.profile.maxPlayersInView()).u32(p.profile.maxItemId() & 0xFFFFFFFFL).u8(p.profile.echoesOwnChat() ? 1 : 0);
                o.u8(p.privacySetting(0));
                o.u16(p.friends.size());
                for (long f : p.friends.keySet()) {
                    o.u64(f);
                }
                o.u16(p.ignores.size());
                for (long f : p.ignores) {
                    o.u64(f);
                }
                p.view.seen(o);
                int h = hiddenNpcs(p, hidden);
                o.u16(h);
                for (int i = 0; i < h; i++) {
                    o.u16(hidden[0][i]);
                }
                n++;
            }
            o.putU16(countAt, n);
        }
    }

    /**
     * The NPCs the world keeps from {@code p}'s view though in range, into {@code out[0]}, by index, ascending; their
     * count. One it does not add, but keeps where the view holds it, has the top bit ({@code ViewUpdater.npcHidden}).
     */
    private int hiddenNpcs(Player p, int[][] out) {
        int n = 0;
        for (fastrsc.server.model.Npc npc : hideable()) {
            int h = fastrsc.server.view.ViewUpdater.npcHidden(world, npc, p);
            if (h != fastrsc.server.view.ViewUpdater.SHOWN) {
                if (n == out[0].length) {
                    out[0] = java.util.Arrays.copyOf(out[0], n * 2);
                }
                out[0][n++] = npc.index | (h == fastrsc.server.view.ViewUpdater.NOT_ADDED ? 0x8000 : 0);
            }
        }
        return n;
    }

    private final java.util.ArrayList<fastrsc.server.model.Npc> hideable = new java.util.ArrayList<>();
    private long hideableTick = -1;

    /** The world's NPCs it may hide from a player ({@link fastrsc.server.view.ViewUpdater#mayHide}), by index, this tick. */
    private java.util.List<fastrsc.server.model.Npc> hideable() {
        if (hideableTick != world.tick()) {
            hideableTick = world.tick();
            hideable.clear();
            for (int i = 0; i < world.npcCount; i++) {
                fastrsc.server.model.Npc n = world.npcs[i];
                if (n != null && !n.removed && fastrsc.server.view.ViewUpdater.mayHide(n.id)) {
                    hideable.add(n);
                }
            }
            hideable.sort(java.util.Comparator.comparingInt(n -> n.index));
        }
        return hideable;
    }


    /**
     * A host's fences (record/replay §10.3), under the test capability: each connection's bytes handed to its writer as
     * the tick starts, after the between-ticks pass, and as it ends, with whether the server has asked to close it.
     */
    private void fence(boolean end) {
        if (!settings.testCapability()) {
            return;
        }
        if (!end) {
            fencing = new HashMap<>();
        }
        for (Connection c : transport.hostConnections()) {
            long[] f = fencing.computeIfAbsent(c.clientPort(), port -> new long[3]);
            f[end ? 1 : 0] = c.bytesWritten();
            f[2] = c.closing() ? 1 : 0;
        }
        if (!end) {
            engineFencing = new HashMap<>();
        }
        synchronized (hostEngines) {
            for (Map.Entry<Integer, HostEngine> e : hostEngines.entrySet()) {
                HostEngine h = e.getValue();
                long[] f = engineFencing.computeIfAbsent(e.getKey(), o -> new long[3]);
                f[end ? 1 : 0] = h.link.bytesWritten();
                f[2] = h.link.closing() ? 1 : 0;
            }
        }
        if (!end) {
            linkFencing = new HashMap<>();
        }
        synchronized (hostLinks) {
            for (Map.Entry<Integer, fastrsc.server.net.MemoryLink> e : hostLinks.entrySet()) {
                long[] f = linkFencing.computeIfAbsent(e.getKey(), o -> new long[3]);
                f[end ? 1 : 0] = e.getValue().bytesWritten();
                f[2] = e.getValue().closing() ? 1 : 0;
            }
        }
        if (end) {
            fences = fencing;
            engineFenced = engineFencing;
            linkFenced = linkFencing;
        }
    }

    /** {@code Player.processLogout}, then {@code World.unregisterPlayer} for a player that logs out this tick. */
    private void processLogout(Player p) {
        if (!playerTick.processLogout(p)) {
            return;
        }
        p.logoutMs = world.wallTime();
        endRecording(p);
        Session s = sessionOf.get(p);
        // World.unregisterPlayer: the IP's count of players down, and the connection's packet times dropped
        // (World.java:893, :907).
        filter.removeLoggedInPlayer(p.loginIp, p.usernameHash);
        filter.removePlayerConnection(s.connection);
        s.connection.write(p.out.take());
        s.connection.closeAfterWrites();
        // The "Free channel memory" event, a DelayedEvent of 2500 ms (World.java:895-916, DelayedEvent.java:16), closes the
        // channel then (Player.java:811-816), dropping what a client further behind has still to take.
        long freed = world.tick() + (long) Math.ceil(2500.0 / config.game().gameTick());
        logoutCloses.add(new LogoutClose(freed, s.connection));
        // Every other session of the character is sent its confirm and closed as the first,
        // a deliberate deviation (design §2, D-attach).
        for (Player.Attached a : p.attached) {
            filter.removePlayerConnection(a.session.connection);
            a.session.connection.write(a.out.take());
            a.session.connection.closeAfterWrites();
            logoutCloses.add(new LogoutClose(freed, a.session.connection));
        }
        if (p.sessionLost) {
            // Another world holds the session: the player leaves unsaved, its account free here.
            logins.historyClosed(p, null);
            depart(p);
            logins.leftUnsaved(p);
        } else {
            p.saving = true;
            logins.queueSave(p, true);
        }
    }

    /**
     * What the login history keeps of a character as a row holds it, on the history's thread: the tile, the combat level
     * and the total of the max levels, the coins carried and banked, the wealth at the items' default prices (worn,
     * carried and banked, a noted item at its item's), and {@code total_played} (game ms).
     */
    private LoginHistory.Snapshot historySnapshot(fastrsc.server.persist.CharacterRow row) {
        Integer combat;
        try {
            combat = fastrsc.server.view.ViewUpdater.combatLevel(world, row.maxLevel());
        } catch (UnsupportedOperationException e) {
            combat = null;
        }
        long coins = 0;
        long wealth = 0;
        for (List<fastrsc.server.persist.CharacterRow.Slot> slots : List.of(row.inventory(), row.equipment(), row.bank())) {
            for (fastrsc.server.persist.CharacterRow.Slot slot : slots) {
                if (slot.id() == COINS) {
                    coins += slot.amount();
                }
                fastrsc.world.defs.ItemDef d = world.image.definitions().item(slot.id());
                if (d != null) {
                    wealth += (long) d.defaultPrice() * slot.amount();
                }
            }
        }
        Long played = row.cache().get("total_played") instanceof Long l ? l : null;
        return new LoginHistory.Snapshot(row.x(), row.y(), combat,
                LoginHistory.total(row.maxLevel()), coins, wealth, played);
    }

    /** {@code ItemId.COINS}. */
    private static final int COINS = 10;

    /** The store's staff index, or none from a store that keeps none. */
    private static fastrsc.server.persist.StaffIndex staffIndex(fastrsc.server.persist.CharacterStore store) {
        try {
            return new fastrsc.server.persist.StaffIndex(store.staffIndex().join());
        } catch (java.util.concurrent.CompletionException e) {
            if (e.getCause() instanceof UnsupportedOperationException) {
                return new fastrsc.server.persist.StaffIndex(List.of());
            }
            throw e;
        }
    }

    private static int total(int[] maxLevels) {
        int t = 0;
        for (int m : maxLevels) {
            t += m;
        }
        return t;
    }

    /**
     * The player as its row stands once its login is stamped or a save of it commits: the staff index then reads what
     * upstream's players table and its two mute keys would hold (World.java:678, GameDatabase.java:805). A character the
     * index does not hold yet, made with its account after this world's boot and its CharacterMade not applied here yet,
     * is put in, and the other worlds are told of it.
     */
    private void indexed(Player p) {
        fastrsc.server.persist.StaffIndex.Entry e = world.staffIndex.byId(p.databaseId);
        long loginDate = p.loginIp != null ? p.loginStamp : p.lastLogin;
        String loginIp = p.recordedIp();
        if (e == null) {
            e = new fastrsc.server.persist.StaffIndex.Entry(p.databaseId, p.username, p.groupId, 0, loginIp, "0.0.0.0", loginDate,
                    p.totalLevel(), null, null);
            world.staffIndex.put(e);
            backbone.staffElsewhere(new fastrsc.server.social.StaffOrder.CharacterMade(p.databaseId, p.username, p.groupId, loginIp,
                    "0.0.0.0", loginDate, p.totalLevel(), host.realm()));
        } else if (!e.username.equals(p.username)) {
            world.staffIndex.renamed(p.databaseId, p.username);
        }
        e.groupId = p.groupId;
        e.loginDate = loginDate;
        e.loginIp = loginIp;
        e.totalLevel = p.totalLevel();
        e.muteExpires = p.flags.muteExpires();
        e.globalMute = p.flags.globalMute();
    }

    /** {@code World.unregisterPlayer}'s export (World.java:884-890): the session's recording written out and closed. */
    private void endRecording(Player p) {
        if (p.pcap == null) {
            return;
        }
        p.out.recorder = null;
        p.pcap.close();
        log.line("Wrote out pcap for " + p.username + " at " + p.pcap.file());
        p.pcap = null;
    }

    /**
     * {@code Player.save()}: none while one is already queued (reference Player.java:2759-2769). Asked for by a trade, a
     * duel, the bank or the auction house, so the save that takes it, this one or the one already queued, is durable.
     */
    private void autosave(Player p) {
        p.durableSave = true;
        if (p.saving) {
            p.saveAgain = true;
            return;
        }
        p.saving = true;
        logins.queueSave(p, false);
    }

    /** {@code Player.save()} of both at a trade's or a duel's end, which commit together ({@code Logins.together}). */
    private void autosaveTogether(Player a, Player b) {
        logins.together(a, b);
        autosave(a);
        autosave(b);
    }

    /** The autosave interval's {@code Player.save()} (GameStateUpdater.java:101-139): a save the store may commit lazily. */
    private void periodicSave(Player p) {
        if (p.saving) {
            return;
        }
        p.saving = true;
        logins.queuePeriodicSave(p);
    }

    /**
     * {@code World.getPlayers()}: the players in the world list, by server index, as a list that stays as it was made
     * when the world list changes; made again only after a player joined or left.
     */
    private List<Player> byIndex() {
        return roster.byIndex();
    }

    /**
     * {@code processOutgoingPackets}: the player's frames for this tick, and in lockstep an empty 248 once
     * they held a view update (reference Player.java:2585-2620).
     */
    private void flush(fastrsc.server.protocol.Outbox out, Connection c) {
        if (out.isEmpty()) {
            return;
        }
        boolean bundle = out.sentViewUpdate();
        if (bundle && settings.lockstep()) {
            out.send(new fastrsc.server.protocol.Outbound.TickEnd());
        }
        byte[] bytes = out.lend();
        int length = out.lent();
        flushed += length;
        c.write(bytes, length, out.giveBack);
    }

    /**
     * One held join: the player admitted to the world in one step, or not at all (docs/item-integrity.md §15.4).
     * Every read of the join that can throw on what the character holds is made first, on the plain data: one that throws
     * publishes nothing, the claim let go unsaved and the connection closed; any other throw takes the player out at once
     * with a final save of what it is then. Both are a deliberate deviation (design §2, U161).
     * A refusal of the port ({@link NotBuilt}) is contained the same way, and stops the tick where refusals stop.
     * A login whose connection closed before its join is an admission not made ({@link #notAdmitted}).
     */
    private void join(Logins.Join j) {
        Player p = j.player();
        if (j.session().closed) {
            notAdmitted(j, "its connection closed first");
            return;
        }
        try {
            lifecycleFault.accept("admit:validate");
            validateJoin(p, j.session().connection.hostAddress());
        } catch (RuntimeException e) {
            notAdmitted(j, "its join could not be made: " + e);
            j.session().connection.close();
            joinFailed(p, e);
            return;
        }
        admitting = p;
        lostWhileAdmitting = false;
        try {
            publish(j);
        } catch (RuntimeException e) {
            // Every read that throws on what the row holds was made in the validation. Whatever else throws, the player
            // leaves at once through the departure, which takes it out of whatever it was put in, with a final save of
            // what it is now: its join may have changed it (a worn item it no longer meets the levels for taken off).
            p.out.dropFrame();
            p.out.discard();
            p.logoutMs = world.wallTime();
            p.logoutEnd = LoginHistory.End.ERROR;
            p.logoutDetail = "the join failed";
            endRecording(p);
            Session s = j.session();
            filter.removeLoggedInPlayer(s.connection.hostAddress(), p.usernameHash);
            filter.removePlayerConnection(s.connection);
            s.connection.close();
            logins.departAtOnce(p);
            joinFailed(p, e);
            return;
        } finally {
            admitting = null;
        }
        playerTick.packets().friends().joined(p);
        if (lostWhileAdmitting) {
            sessionLost(p, false);
        }
    }

    /** The player whose admission is being published, and whether its session was lost meanwhile. */
    private Player admitting;
    private boolean lostWhileAdmitting;

    private void joinFailed(Player p, RuntimeException e) {
        if (e instanceof UnsupportedOperationException u) {
            world.notBuilt.contain(u, NotBuilt.who(p), "its login");
        }
        metrics.engineException();
        log.line("Exception during the login of player " + p.username + ", closing its session: " + e);
        log.trace(e);
    }

    /**
     * Every read of the join that throws on what the character holds, made on the plain data before anything is
     * published: the typed cache values the registration and the login packets read (World.java:686-694,
     * ActionSender.java:2066-2161) and the paths the port refuses.
     */
    private void validateJoin(Player p, String ip) {
        fastrsc.server.player.PlayerEvents.validate(p);
        worldEntry.validate(p);
    }

    /**
     * For a test, a step of admission or departure reached, which may throw as a fault there would: {@code admit:validate},
     * {@code admit:tables}, {@code admit:connection}, {@code admit:region}, {@code admit:presence}, {@code admit:events},
     * {@code admit:entry}, {@code admit:after}, {@code depart:unpublish}.
     */
    java.util.function.Consumer<String> lifecycleFault = step -> {};

    /**
     * A login answered as a success whose admission is not made: its membership gone and its events with it, its host's
     * count of players down, its claim let go unsaved. Upstream's channel closed before {@code loadingComplete} attached
     * the player (LoginPacketHandler.java:552-554), so {@code channelUnregistered} never unregisters it
     * (RSCConnectionHandler.java:144-150), and the join registers a player with no connection, in the world and seen
     * until the client activity time-out logs it out 30 s on (GameStateUpdater.java:116-118); here it never joins,
     * a deliberate deviation (design §2, D-closed-before-join).
     */
    private void notAdmitted(Logins.Join j, String why) {
        Player p = j.player();
        p.membership.ended();
        world.events.stopPlayer(p);
        filter.removeLoggedInPlayer(j.session().connection.hostAddress(), p.usernameHash);
        kicksBeforeJoin.remove(p.usernameHash);
        fastrsc.server.player.Friends.notJoining(world, p.usernameHash);
        log.line("login name=" + p.username + " not joined: " + why);
        logins.notAdmitted(p);
    }

    /**
     * {@code loadingComplete} (LoginPacketHandler.java:546-566 for a custom client, :208-231 for a 235 one, :290-313 for
     * 196 to 203) and {@code World.registerPlayer} (World.java:672-699), in their order: the player in the world list and
     * its region, then a custom client's server configs open world entry. An authentic client's ciphers are set first,
     * both from its login block's keys, and it gets no configs.
     */
    private void publish(Logins.Join j) {
        Player p = j.player();
        Session s = j.session();
        int index = roster.freeSlot();
        lifecycleFault.accept("admit:tables");
        roster.put(p, index, s, playerTick.packets().friends().peer(p));
        p.membership.admitted();
        logins.fence().admitted(p);
        playerTick.packets().friends().entered(p);
        // A change of the account committed after its claim read it, which this world took while the player was not yet
        // here: the join takes the later of the two (docs/account-changes.md §4.6).
        fastrsc.server.persist.CharacterStore.AccountState later = accountsSeen.get(p.username.toLowerCase(java.util.Locale.ROOT));
        if (later != null) {
            accountPlay.taken(p, later);
        }
        Long kicked = kicksBeforeJoin.remove(p.usernameHash);
        if (kicked != null && kicked == store.epochOf(p.usernameHash)) {
            p.unregister(Player.Force.FORCED, kickEnd(later), null);
        }
        metrics.joined(p.profile.family());
        if (world.inbound != null) {
            world.inbound.player(world.tick(), world.wallTime(), index, p.databaseId, p.username, p.profile.family().ordinal());
        }
        log.line("login name=" + p.username + " ip=" + s.connection.hostAddress() + (settings.clientAddresses().publicOnly()
                && !fastrsc.server.net.ClientAddresses.isPublic(s.connection.hostAddress()) ? " operator-local" : "") + " client="
                + p.profile.family().name().toLowerCase(java.util.Locale.ROOT) + " version=" + p.clientVersion + " index=" + index
                + " online=" + players.size());
        if (world.loginHistory.keeps()) {
            p.history = world.loginHistory.next(world.wallTime());
            world.loginHistory.add(new LoginHistory.Opened(p.history, p.databaseId, p.username, j.client(),
                    j.reconnect(), p.loginResponse, j.row()));
        }
        lifecycleFault.accept("admit:connection");
        // The login path that ran decides (LoginPacketHandler.java:145, :557): an ISAAC family's keys seed both ciphers, a
        // family below 178 frames by its version (:377-395, :445-462), and the custom one's player is sent the server configs.
        fastrsc.server.protocol.ClientProfile.Family family = p.profile.family();
        // A bot channel carries no ISAAC: an ISAAC family's opcodes go in the clear (D-bot-transport).
        fastrsc.server.protocol.Codecs.Framing framing = s.connection.botChannel() ? fastrsc.server.protocol.Codecs.channelFraming(family)
                : fastrsc.server.protocol.Codecs.framing(family);
        if (framing == fastrsc.server.protocol.Codecs.Framing.ISAAC) {
            s.connection.authentic(new fastrsc.server.protocol.Isaac(p.isaacKeys), fastrsc.server.protocol.Codecs.opcodeCheck(family));
            p.out.authentic(new fastrsc.server.protocol.Isaac(p.isaacKeys), family);
        } else if (framing != fastrsc.server.protocol.Codecs.Framing.CUSTOM) {
            s.connection.plain(fastrsc.server.net.FrameReader.Framing.valueOf(framing.name()));
            p.out.plain(framing, fastrsc.server.protocol.Codecs.generator(family, world));
        }
        // A hosted bot's outbox writes typed records for its engine, those of what its bot cares about, and it is sent
        // neither the server configs nor a view: a deliberate deviation (design §2, D-hosted-engine).
        boolean hosted = s.connection.hosted();
        if (!hosted) {
            p.out.bound(p.profile.maxPacketLength(), oversized(p));
        }
        if (hosted) {
            p.out.plain(fastrsc.server.protocol.Codecs.Framing.CUSTOM, fastrsc.server.protocol.HostedGenerator.of(s.connection.interests()));
            p.hosted = true;
            p.viewNpcsOnly = s.connection.trusted() && !s.connection.viewsChecked();
            p.viewOut = viewOut(p, s.connection);
            if (s.connection instanceof fastrsc.server.persist.HostedMemory.Source memory) {
                p.hostedMemory = memory;
            }
        }
        s.connection.joined(true);
        s.connection.named(p.username);
        if (recordSessions && !hosted) {
            // initializePcapLogger as the login completes (LoginPacketHandler.java:52-71).
            p.pcap = fastrsc.server.net.Pcap.start(log.path().getParent(), config.game().serverName(), p.username, p.loginResponse,
                    p.clientVersion, family == fastrsc.server.protocol.ClientProfile.Family.CUSTOM, config.game().worldNumber(),
                    s.connection.hostAddress(), log::line);
            p.out.recorder = p.pcap;
        }
        if (framing == fastrsc.server.protocol.Codecs.Framing.CUSTOM && !hosted) {
            p.out.raw(configFrame);
            if (p.pcap != null) {
                p.pcap.sent(configFrame[2] & 0xFF, configFrame, 3, configFrame.length - 3);
            }
        }
        firstLogin(p);
        p.busy = false;
        // registerPlayer writes the login on the account: the clock's seconds (Query.java:15), the wall time,
        // and the client's IP (World.java:678, PlayerOnlineFlagQuery.java:16-21).
        p.loginStamp = world.wallTime() / 1000;
        p.loginIp = s.connection.hostAddress();
        // Past the logins' test an address not public under public_clients_only is an operator-local account's: its address
        // is written on the account nowhere, so no match, sanction or webclient-only test sees it, a
        // deliberate deviation (design §2, D-public-clients).
        p.operatorLocal = settings.clientAddresses().publicOnly() && !fastrsc.server.net.ClientAddresses.isPublic(p.loginIp);
        p.linked = s.connection.botChannel();
        if (botTransport != null) {
            // A takeover's map controls control the session that follows: a deliberate deviation (design §2, D-map-control).
            botTransport.controls().joined(p.usernameHash);
        }
        logins.stampLogin(p);
        indexed(p);
        lifecycleFault.accept("admit:region");
        world.regions.moved(p);
        lifecycleFault.accept("admit:presence");
        p.announced = true;
        playerTick.packets().friends().loggedIn(p);
        lifecycleFault.accept("admit:events");
        fastrsc.server.player.PlayerEvents.registered(world, p);
        lifecycleFault.accept("admit:entry");
        worldEntry.send(p);
        lifecycleFault.accept("admit:after");
        fastrsc.server.player.PlayerEvents.joined(world, p, combat, playerTick.packets().items());
        // A login only, never a bot channel's reattach: the crossing the save caught the player part-way through, run on.
        world.crossingAtLogin.accept(p);
        releasedNameExplanation(p);
        ipMute(p, p.recordedIp());
    }

    /**
     * The players online whose address a lifted IP mute of {@code hold}, its key, held: an IPv6 one's whole /56, each player
     * counted by its /64, a deliberate deviation (design §2, D-ipv6-sanction-prefix).
     */
    static List<Player> heldOnline(String hold, Iterable<Player> players) {
        List<Player> out = new java.util.ArrayList<>();
        for (Player p : players) {
            if (fastrsc.server.net.ClientAddresses.sameHold(hold, p.loginIp)) {
                out.add(p);
            }
        }
        return out;
    }

    /**
     * A staff order from another world or an account tool, at this world's tick boundary: a ban's kick as the banning
     * world gives its own player (GameDatabase.java:467-469), a mute's cache value as {@code setMuteExpires} stores it
     * (Player.java:1358-1366), for the staff index a character made elsewhere and a name changed elsewhere, and an IP
     * ban or mute as the filter of the world it was made on has it (RSCPacketFilter.java:198-323).
     */
    private void staffOrder(fastrsc.server.social.StaffOrder o) {
        switch (o) {
            case fastrsc.server.social.StaffOrder.AccountChanged a -> accountChangedElsewhere(a);
            case fastrsc.server.social.StaffOrder.RenameParked r -> renameParked(r);
            case fastrsc.server.social.StaffOrder.Told t -> {
                Player p = byHash.get(Logins.usernameToHash(t.username()));
                if (p != null && !p.removed) {
                    for (String line : t.lines()) {
                        p.send(new fastrsc.server.protocol.Outbound.ServerMessage(0, 0, line));
                    }
                }
            }
            case fastrsc.server.social.StaffOrder.CharacterMade m -> {
                // This realm's character is the one its name finds; another realm's only stands for an identity the index
                // has no character of yet (docs/account-changes.md §4.8).
                if (world.staffIndex.byId(m.id()) == null
                        && (m.realm().equals(host.realm()) || world.staffIndex.lowerEquals(m.username()) == null)) {
                    world.staffIndex.put(new fastrsc.server.persist.StaffIndex.Entry(m.id(), m.username(), m.groupId(), 0, m.loginIp(),
                            m.creationIp(), m.loginDate(), m.totalLevel(), null, null));
                }
            }
            case fastrsc.server.social.StaffOrder.IpSanctioned i -> {
                if (filter.sanctionedElsewhere(i) && i.mute() && i.until() == 0 && i.world() != host.worldNumber(config.game().worldNumber())) {
                    // ::ipmute's lift of the mutes of the IP's players online (SuperModerator.java:666-668, narrowed to the
                    // IP by U109), which the world that lifted it made at the command.
                    for (Player p : heldOnline(i.host(), players)) {
                        accountPlay.lift(p);
                    }
                }
            }
            case fastrsc.server.social.StaffOrder.IpSanctionsCleared c -> filter.clearedElsewhere(c);
            case fastrsc.server.social.StaffOrder.IpSanctionsReloaded r -> filter.reloadedElsewhere(r);
            case fastrsc.server.social.StaffOrder.FilterWordsChanged f -> world.wordFilter.changedElsewhere(f);
            case fastrsc.server.social.StaffOrder.CharacterEdit e -> characterEdit(e);
            case fastrsc.server.social.StaffOrder.AuctionDelete d -> {
                if (market != null) {
                    market.staffDelete(d.requestId(), d.issuerGroup(), d.issuerName(), d.auction(), d.version());
                } else {
                    var _ = store.staffRefused(d.requestId(), "This world has no auction house");
                }
            }
        }
    }

    /**
     * The website's staff edit of a character this world was posted as holding (docs/staff-edits.md §4), made to its
     * player while that player holds the session at the edit's epoch: once, whatever the deliveries, its mark riding every
     * save of the player until one commits, and a durable save asked at once. A claim here at that epoch whose player has
     * not joined, or a player whose auction house operation is in flight, keeps it for a later boundary. With no player of
     * that session here, or one leaving, whose final row is taken or about to be, the edit is answered missed, and the
     * website picks again where the character is.
     */
    private void characterEdit(fastrsc.server.social.StaffOrder.CharacterEdit e) {
        long hash = Logins.usernameToHash(e.username());
        Player p = byHash.get(hash);
        long epoch = store.epochOf(hash);
        if (epoch == e.epoch() && (p == null || p.auction != null)) {
            editsWaiting.putIfAbsent(e, world.gameTime());
            return;
        }
        editsWaiting.remove(e);
        if (epoch != e.epoch() || p.removed || p.unregistering || p.departing || !p.membership.inWorld() || p.databaseId != e.characterId()) {
            var _ = store.staffEditNotMade(e.requestId(), e.attempt(), null);
            return;
        }
        if (p.staffEditsMade == null) {
            p.staffEditsMade = new java.util.HashMap<>();
        }
        // Delivered again, or posted again at a later attempt: made once. A refusal is answered again at this attempt; an
        // edit made is marked by the save that stores it, whatever the attempt.
        if (p.staffEditsMade.containsKey(e.requestId())) {
            String refused = p.staffEditsMade.get(e.requestId());
            if (!refused.isEmpty()) {
                var _ = store.staffEditNotMade(e.requestId(), e.attempt(), refused);
            }
            return;
        }
        fastrsc.server.staff.LiveEdits.Made m;
        try {
            m = liveEdits.apply(p, e);
        } catch (IllegalStateException bug) {
            // The engine refused what the edit's rules let through: the rules and the engine disagree, a programming bug.
            failFast("staff edit " + e.requestId() + " broke an engine invariant", bug, List.of(p));
            return;
        }
        p.staffEditsMade.put(e.requestId(), m.refused() == null ? "" : m.refused());
        if (m.refused() != null) {
            var _ = store.staffEditNotMade(e.requestId(), e.attempt(), m.refused());
            return;
        }
        if (p.staffEdits == null) {
            p.staffEdits = new ArrayList<>();
        }
        p.staffEdits.add(new fastrsc.server.persist.StaffEditDone(e.requestId(), e.attempt(), m.before(), m.after(), m.line()));
        autosave(p);
    }

    /** The staff edits kept for a later boundary, each looked at again at every one; missed once kept past {@link #EDIT_WAIT_MS}. */
    private void editsAfterJoins() {
        if (editsWaiting.isEmpty()) {
            return;
        }
        for (Map.Entry<fastrsc.server.social.StaffOrder.CharacterEdit, Long> w : List.copyOf(editsWaiting.entrySet())) {
            if (world.gameTime() - w.getValue() > EDIT_WAIT_MS) {
                editsWaiting.remove(w.getKey());
                var _ = store.staffEditNotMade(w.getKey().requestId(), w.getKey().attempt(), null);
            } else {
                characterEdit(w.getKey());
            }
        }
    }

    /**
     * The play's account state compared with what this world last knew stored, at each tick boundary: what a command,
     * the engine or a setting changed in play (a group, a mute key) is an account change, written at once and told to
     * every other world, where upstream writes it at the player's next save (PlayerService.java:82-108,
     * docs/account-changes.md §4.2): a deliberate deviation (design §2, D-account-state-at-once). The play already holds
     * it, as upstream's does; the store's answer changes nothing it sees.
     */
    private void accountChanges() {
        for (Player p : List.copyOf(players)) {
            accountPlay.change(p);
        }
        renamesAfterJoins();
        editsAfterJoins();
    }

    /**
     * An account change another world or a tool made, at this world's boundary: its player here takes the state into its
     * play, as upstream's world sets its own player's group and mute keys (Player.java:1985-1988, :1358-1366), unless a
     * change of its own play is still being written, after which the latest state applies; a kick of the session this
     * world holds unregisters it; and for an account not online here, the staff index takes the account's fields.
     */
    private void accountChangedElsewhere(fastrsc.server.social.StaffOrder.AccountChanged a) {
        fastrsc.server.persist.CharacterStore.AccountState s = a.state();
        if (a.previousName() != null) {
            accountsSeen.remove(a.previousName().toLowerCase(java.util.Locale.ROOT));
        }
        accountsSeen.put(s.username().toLowerCase(java.util.Locale.ROOT), s);
        if (a.previousName() != null && a.world() != host.worldNumber(config.game().worldNumber())) {
            // UsernameChange.doChangeUsername's socials (UsernameChange.java:46-73), for this world's players, on every world
            // but the one that renamed, which has made them.
            playerTick.packets().friends().renamed(a.previousName(), s.username(), s.formerName().equals("$" + a.previousName()));
        }
        long hash = Logins.usernameToHash(s.username());
        Player p = byHash.get(hash);
        if (p != null) {
            if (a.kick() && a.logOut()) {
                logOutThenClose(p);
            } else if (a.kick()) {
                p.unregister(Player.Force.FORCED, a.unregisterLater() ? LoginHistory.End.KICKED : kickEnd(s), null);
                if (a.unregisterLater()) {
                    manualUnregister(hash);
                }
            }
            accountPlay.taken(p, s);
            for (String line : a.lines()) {
                p.send(new fastrsc.server.protocol.Outbound.ServerMessage(0, 0, line));
            }
            return;
        }
        if (a.kick()) {
            // A kick of the session this world's claim holds, its player not yet joined: the join meets it.
            kicksBeforeJoin.put(hash, a.heldEpoch());
        }
        fastrsc.server.persist.StaffIndex.Entry e = world.staffIndex.lowerEquals(a.previousName() != null ? a.previousName() : s.username());
        if (e == null) {
            return;
        }
        if (a.previousName() != null) {
            world.staffIndex.renamed(e.id, s.username());
        }
        e.groupId = s.rank();
        e.banned = s.banned();
        e.muteExpires = s.flags().muteExpires();
        e.globalMute = s.flags().globalMute();
    }

    /**
     * A rename another world parked with this one, which held the session (docs/account-changes.md §4.9): its player here
     * at that epoch is told the lines and renamed after its final save, as upstream renames its own player
     * (Moderator.java:605-617, PlayerService.java:102-105). A claim here at that epoch whose player has not joined yet
     * keeps it until the join. A session that moved on since, the player gone, relogged or hopped, has the rename asked
     * again, which parks it where the session is now, or makes it if no world holds it; the world making it moves its
     * own players' lists, as the issuer's world does for a rename it makes. One the store parks straight back at the
     * epoch this world asked about, which nothing here holds (a session whose claim's answer was lost, until the store
     * releases it, or a player's logout still being written), is asked again after {@link #RENAME_BOUNCE_PAUSE_MS}, not
     * at every delivery.
     */
    private void renameParked(fastrsc.server.social.StaffOrder.RenameParked r) {
        long hash = Logins.usernameToHash(r.rename().oldName());
        Player p = byHash.get(hash);
        long epoch = store.epochOf(hash);
        if (epoch == r.heldEpoch() && p == null) {
            renamesAsked.remove(r.rename());
            renamesBeforeJoin.add(r);
            return;
        }
        if (epoch != r.heldEpoch() || p.removed) {
            Long asked = renamesAsked.get(r.rename());
            if (asked != null && asked == r.heldEpoch()) {
                if (renamesBounced.isEmpty()) {
                    renamesBouncedAt = world.gameTime() + RENAME_BOUNCE_PAUSE_MS;
                }
                renamesBounced.add(r);
                return;
            }
            askAgain(r);
            return;
        }
        renamesAsked.remove(r.rename());
        for (String line : r.lines()) {
            p.send(new fastrsc.server.protocol.Outbound.ServerMessage(0, 0, line));
        }
        // Made against the character this world holds, whatever the issuer named.
        fastrsc.server.persist.CharacterStore.Rename n = r.rename();
        fastrsc.server.persist.CharacterStore.Rename mine = new fastrsc.server.persist.CharacterStore.Rename(p.databaseId, n.oldName(),
                n.newName(), n.formerName(), n.formerHash(), n.changeType(), n.timeSec(), n.whoChanged(), n.reason());
        p.usernameChangePending = () -> renamedAtLogout(p, mine, r.issuer());
    }

    /** The renames parked with a claim here whose player had not joined, each looked at again at every boundary. */
    private void renamesAfterJoins() {
        if (!renamesBeforeJoin.isEmpty()) {
            List<fastrsc.server.social.StaffOrder.RenameParked> waiting = List.copyOf(renamesBeforeJoin);
            renamesBeforeJoin.clear();
            waiting.forEach(this::renameParked);
        }
        if (!renamesBounced.isEmpty() && world.gameTime() >= renamesBouncedAt) {
            List<fastrsc.server.social.StaffOrder.RenameParked> due = List.copyOf(renamesBounced);
            renamesBounced.clear();
            due.forEach(this::askAgain);
        }
    }

    /** {@code r} asked of the store again, which parks it where the session is now or makes it; the epoch it was at kept. */
    private void askAgain(fastrsc.server.social.StaffOrder.RenameParked r) {
        renamesAsked.put(r.rename(), r.heldEpoch());
        // The rename logs its own failure; its future is for a caller that waits on it.
        var _ = world.sql.rename(r.rename(), fastrsc.server.persist.CharacterStore.Renaming.park(r.lines(), r.issuer()), () -> {}, o -> {
            if (o != fastrsc.server.persist.CharacterStore.Renamed.PARKED) {
                renamesAsked.remove(r.rename());
            }
            renamedHere(r.rename(), o, r.issuer());
        });
    }

    /**
     * {@code UsernameChange.doChangeUsername} (UsernameChange.java:34-82) for a rename parked here: nothing until the
     * player's save is its logout's; then the store, the change made at this world's time, and once it is made the
     * socials of this world's players and its indexes. A player that hopped meanwhile has it parked where it plays now.
     */
    private void renamedAtLogout(Player p, fastrsc.server.persist.CharacterStore.Rename r, String issuer) {
        if (!p.unregistering) {
            world.log(r.oldName() + " name change attempted to process while still online, aborted.");
            return;
        }
        world.log("Processing name change for " + r.oldName() + " to " + r.newName());
        fastrsc.server.persist.CharacterStore.Rename now = new fastrsc.server.persist.CharacterStore.Rename(r.characterId(), r.oldName(),
                r.newName(), r.formerName(), r.formerHash(), r.changeType(), world.wallTime() / 1000, r.whoChanged(), r.reason());
        var _ = world.sql.rename(now, fastrsc.server.persist.CharacterStore.Renaming.atLogout(store.epochOf(p.usernameHash)), () -> {},
                o -> renamedHere(now, o, issuer));
    }

    /**
     * What this world does once a rename parked with it is made: {@code UsernameChange.doChangeUsername}'s socials of its
     * players and its staff index (UsernameChange.java:46-73), which no notification does on the world that made it, and
     * its line to the staff member who asked (:79-81), on whichever world holds them now, upstream's world telling its own
     * command user: a deliberate deviation (design §2, D-account-target-elsewhere). A rename not made is logged; one
     * parked again is the new holder's to make.
     */
    private void renamedHere(fastrsc.server.persist.CharacterStore.Rename r, fastrsc.server.persist.CharacterStore.Renamed o,
            String issuer) {
        switch (o) {
            case MADE -> {
                world.nameChanged.renamed(r.oldName(), r.newName(), r.formerName(), r.changeType() == 3);
                fastrsc.server.persist.StaffIndex.Entry e = world.staffIndex.lowerEquals(r.oldName());
                if (e != null) {
                    world.staffIndex.renamed(e.id, r.newName());
                }
                if (!issuer.isEmpty()) {
                    backbone.staffEverywhere(new fastrsc.server.social.StaffOrder.Told(issuer,
                            List.of("@red@" + r.oldName() + "@whi@ was successfully renamed to @cya@" + r.newName())));
                }
            }
            case PARKED -> {}
            default -> world.log(r.oldName() + " was not renamed to " + r.newName() + ": " + o);
        }
    }

    /**
     * A logout the player's own user asked for elsewhere (the website's logout, a session revoked, "log out everywhere",
     * a launcher's sign-out, a revoked token's link ended): never a kick, so no way out of a fight. An ordinary logout
     * request, as the client's logout sends (LogoutRequest.java:12-23), which logs the player out at the next logout phase
     * if it may log out (Player.java:818-835); then, once that phase has passed, its connection closed, as a client going
     * away closes it, whose unregister waits out any fight or duel (RSCConnectionHandler.java:137-151,
     * UnregisterRequest.java:50-69). Between ticks.
     * A deliberate deviation (design §2, D-self-service-logout).
     */
    private void logOutThenClose(Player p) {
        if (!p.loggedIn || p.unregistering) {
            return;
        }
        playerTick.packets().logoutRequest(p);
        world.events.add(new fastrsc.server.event.GameEvent(null, "Close after a logout request", fastrsc.server.event.GameEvent.Dedup.ALLOW_MULTIPLE,
                2) {
            @Override
            protected void run() {
                // Every session of the character (D-attach).
                for (Session s : sessions(p)) {
                    if (!s.closed) {
                        s.connection.close();
                    }
                }
                stop();
            }
        });
    }

    /**
     * {@code p}, a session the map started, logged out for a direct login of its character, here or with {@code elsewhere}
     * on another world: its controls told, then its logout as its own and a lost connection would make it.
     * A deliberate deviation (design §2, D-map-control).
     */
    private void takeOverFromMap(Player p, boolean elsewhere) {
        if (botTransport != null) {
            botTransport.controls().takenOver(p.usernameHash, elsewhere);
        }
        logOutThenClose(p);
    }

    /** Another world's direct login of {@code name}: its player here logged out, should the map have started its session. */
    private void mapYield(String name) {
        Player p = byHash.get(Logins.usernameToHash(name));
        if (p != null && p.mapControlled) {
            log.line("a login of " + p.username + " on another world takes it over from the map");
            takeOverFromMap(p, true);
        }
    }

    /**
     * Upstream's "Manual Unregister Player" event after a {@code ::kick} (Moderator.java:1057-1068): a second on, the
     * player of {@code hash}, should it still be here, unregistered at once.
     */
    private void manualUnregister(long hash) {
        world.events.add(new fastrsc.server.event.GameEvent(null, "Manual Unregister Player", fastrsc.server.event.GameEvent.Dedup.ALLOW_MULTIPLE,
                (long) Math.ceil(1000.0 / world.gameTick)) {
            @Override
            protected void run() {
                Player forced = byHash.get(hash);
                if (forced != null) {
                    world.unregisterPlayer.accept(forced);
                }
                stop();
            }
        });
    }

    /** The staff edits kept for a later boundary, each with the game time it first came. */
    private final Map<fastrsc.server.social.StaffOrder.CharacterEdit, Long> editsWaiting = new java.util.LinkedHashMap<>();
    /** How long a staff edit waits for its player to join or its auction house operation to end, in game time. */
    static final long EDIT_WAIT_MS = 30_000;

    /** The renames parked with this world's claims whose players had not joined at their arrival. */
    private final List<fastrsc.server.social.StaffOrder.RenameParked> renamesBeforeJoin = new ArrayList<>();
    /** How long a rename the store parked straight back here waits before it is asked again, in game time. */
    static final long RENAME_BOUNCE_PAUSE_MS = 5_000;
    /** Each rename this world asked the store again, with the epoch it had been parked here at. */
    private final Map<fastrsc.server.persist.CharacterStore.Rename, Long> renamesAsked = new HashMap<>();
    /** The renames the store parked straight back here, asked again once {@link #renamesBouncedAt} has passed. */
    private final List<fastrsc.server.social.StaffOrder.RenameParked> renamesBounced = new ArrayList<>();
    private long renamesBouncedAt;

    /** The latest account change this world took of each account another world or a tool changed, by name lowered. */
    private final java.util.Map<String, fastrsc.server.persist.CharacterStore.AccountState> accountsSeen = new java.util.HashMap<>();

    /** The login history's end of an account change's kick: a ban while the account's state holds one, else a kick. */
    private LoginHistory.End kickEnd(fastrsc.server.persist.CharacterStore.AccountState s) {
        return s != null && (s.banned() == -1 || s.banned() > world.wallTime()) ? LoginHistory.End.BANNED
                : LoginHistory.End.KICKED;
    }

    /** A kick for each session a claim here took before its player joined, by username hash: the session's epoch. */
    private final java.util.Map<Long, Long> kicksBeforeJoin = new java.util.HashMap<>();

    /**
     * {@code sendReleasedNameExplanation} (ActionSender.java:2171-2182), after the login's own lines (LoginRequest.java:149):
     * a login by a name taken from the account, released or inappropriate, is told the name it has now.
     */
    private void releasedNameExplanation(Player p) {
        String why = switch (p.usernameChangeType) {
            case 3 -> "@cya@Your account was deemed inactive and the name claimed by someone else.";
            case 1 -> "@cya@Your account name was deemed inappropriate and has been changed.";
            default -> null;
        };
        if (why == null) {
            return;
        }
        p.send(new fastrsc.server.protocol.Outbound.ServerMessage(0, 3, why));
        p.send(new fastrsc.server.protocol.Outbound.ServerMessage(0, 3, "@cya@Your username is now @ora@" + p.username
                + "@cya@ but can be changed with @mag@::rename"));
        p.send(new fastrsc.server.protocol.Outbound.ServerMessage(0, 3, "@cya@Log in with your new username to stop receiving this message."));
    }

    /**
     * The "Login Player" event's last step (LoginRequest.java:150-156): a player unmuted whose current or last IP is
     * muted takes that mute's end, the current IP's first, as {@code setMuteExpires} stores it in both
     * (Player.java:1358-1361).
     */
    private void ipMute(Player p, String currentIp) {
        boolean current = filter.isHostIpMuted(currentIp);
        boolean last = filter.isHostIpMuted(p.lastIp);
        if ((current || last) && fastrsc.server.player.Mutes.muteExpires(p) == 0) {
            Long until = filter.ipMuteOf(current ? currentIp : p.lastIp);
            p.flags = p.flags.with(fastrsc.server.persist.CharacterStore.Flag.MUTE_EXPIRES, until)
                    .with(fastrsc.server.persist.CharacterStore.Flag.GLOBAL_MUTE, until);
        }
    }

    /**
     * A first login lands on tutorial island, or where players respawn with arrive_lumbridge, and opens the appearance
     * screen (LoginPacketHandler.java:95-100, :565-568).
     */
    private void firstLogin(Player p) {
        if (p.lastLogin != 0L) {
            return;
        }
        if (config.retro().arriveLumbridge()) {
            p.x = config.custom().respawnLocationX();
            p.y = config.custom().respawnLocationY();
        } else {
            p.x = 216;
            p.y = 744;
        }
        p.changingAppearance = true;
    }

    /**
     * A save refused because another world holds the session (design §8): the player is let go with no further write.
     * Refused at its logout, the player left the world as its row was taken, and its session ends as lost; refused
     * before, it is logged out at once, between ticks, its logout's resets and confirm as any forced logout's, and leaves
     * without the logout's save: it runs no more ticks here, where whatever it did would be lost or held twice.
     */
    private void sessionLost(Player p, boolean logout) {
        if (logout) {
            // The close went with the save just refused: the session ended as lost, its figures never stored.
            if (p.closedHistory != null) {
                world.loginHistory.add(new LoginHistory.Closed(p.closedHistory, p.logoutMs, LoginHistory.End.SESSION_LOST,
                        "the logout's save was refused: another world holds the session", null, p.x, p.y, p.maxLevel.clone()));
            }
            return;
        }
        if (p == admitting) {
            // Lost while its admission publishes it (a store answer within the join, where the game thread waits): it
            // leaves once it is wholly in the world, so nothing of the admission runs after its departure.
            lostWhileAdmitting = true;
            return;
        }
        if (!p.membership.inWorld() || p.sessionLost) {
            return;
        }
        p.sessionLost = true;
        p.unregisterForced(LoginHistory.End.SESSION_LOST);
        if (!p.logoutQueued) {
            playerTick.guard(p, "logout processing", () -> processLogout(p), false);
        }
    }

    /**
     * The departure (docs/item-integrity.md §15.4): the player out of every structure of the world at once, its membership
     * gone, so its events are stopped and no new one is taken. {@code PlayerSaveRequest.logoutSaveSuccess} (reference
     * PlayerSaveRequest.java:63-79) in its order, at the pass that takes the logout's row rather than at the commit: the
     * player leaves its region and the world list, which sets its index to -1 (EntityList.java:117-121), as a duel or
     * trade partner still pointing at it reads it, then its friends are told. Each step takes the player out of what it
     * is in and does nothing for what it is not, and every step runs whatever one before it threw, so an admission
     * stopped part way leaves through it too. A departing player's items on the ground keep it as their source until its
     * final save is answered.
     */
    private void depart(Player p) {
        boolean listed = roster.has(p);
        boolean announced = p.announced;
        p.membership.ended();
        p.loggedIn = false;
        p.announced = false;
        RuntimeException first = null;
        for (Runnable step : new Runnable[] {
            () -> lifecycleFault.accept("depart:unpublish"),
            () -> {
                if (listed && !p.removed) {
                    metrics.left(p.profile.family());
                    log.line("logout name=" + p.username + (p.sessionLost ? " unsaved" : "") + " online=" + (players.size() - 1));
                }
            },
            () -> world.events.stopPlayer(p),
            () -> {
                // Its map controls end with it: a deliberate deviation (design §2, D-map-control).
                if (botTransport != null) {
                    botTransport.controls().left(p.usernameHash);
                }
            },
            () -> filter.removeLoggedInPlayer(p.loginIp, p.usernameHash),
            () -> {
                p.removed = true;
                if (!p.departing) {
                    p.source.gone();
                }
            },
            () -> world.regions.remove(p),
            () -> {
                // The friend index holds the player by its index, so it lets it go before the index does.
                if (listed) {
                    playerTick.packets().friends().left(p);
                }
            },
            () -> roster.take(p, playerTick.packets().friends().peer(p)),
            () -> {
                if (announced) {
                    playerTick.packets().friends().loggedOut(p);
                }
            },
        }) {
            try {
                step.run();
            } catch (RuntimeException e) {
                if (first == null) {
                    first = e;
                }
            }
        }
        if (first != null) {
            log.line("ALERT the departure of " + p.username + " threw, its every step run all the same: " + first);
            log.trace(first);
        }
    }

    /**
     * At each tick's end: every structure of the world agrees on who is in it (docs/item-integrity.md §15.4). A
     * disagreement is a bug of the lifecycle, and fails fast ({@link #failFast}). A departing player's containers changed
     * since its final row stop the tick under the test capability; live, where only a write through a reference held
     * from before the player left can do it, and the write is lost as upstream's is, they are an alert, once a player.
     */
    private void checkMembership() {
        if (!checkMembership) {
            return;
        }
        List<String> changed = new ArrayList<>();
        List<String> wrong = membershipDisagreements(changed);
        if (!changed.isEmpty()) {
            if (settings.testCapability()) {
                wrong.addAll(changed);
            } else {
                for (String c : changed) {
                    if (alertedChanged.add(c)) {
                        log.line("ALERT " + c + ": the write is lost");
                        membershipFailures.add(c);
                    }
                }
            }
        }
        if (wrong.isEmpty()) {
            return;
        }
        membershipFailures.addAll(wrong);
        List<Player> named = new ArrayList<>();
        for (fastrsc.server.login.Fence.Entry e : logins.fence().entries()) {
            if (e.hold() != fastrsc.server.login.Fence.Hold.IN_WORLD) {
                named.add(e.player);
            }
        }
        failFast("the world's structures disagree on who is in it: " + wrong, null, named);
    }

    /** The changed containers already alerted, live. */
    private final java.util.Set<String> alertedChanged = new java.util.HashSet<>();

    /** Whether each tick's end checks the membership: on every world but one a test turns it off for. */
    boolean checkMembership = true;
    /** What the checks of a live test found, for it to look at. */
    final List<String> membershipFailures = new ArrayList<>();

    /** What every structure of the world says of who is in it, where they disagree: empty when they agree. */
    List<String> membershipDisagreements() {
        List<String> changed = new ArrayList<>();
        List<String> wrong = membershipDisagreements(changed);
        wrong.addAll(changed);
        return wrong;
    }

    /** {@link #membershipDisagreements()}, a departing player's containers changed since its final row in {@code changed}. */
    private List<String> membershipDisagreements(List<String> changed) {
        List<String> wrong = new ArrayList<>(roster.disagreements());
        wrong.addAll(logins.orphanedFinals());
        fastrsc.server.player.Friends friends = playerTick.packets().friends();
        if (friends.indexedCount() != players.size()) {
            wrong.add(friends.indexedCount() + " in the friend index, " + players.size() + " in the world list");
        }
        for (Player p : players) {
            if (!friends.indexed(p)) {
                wrong.add(p.username + " not in the friend index at its index");
            }
        }
        for (fastrsc.server.login.Fence.Entry e : logins.fence().entries()) {
            Player p = e.player;
            boolean in = roster.has(p);
            switch (e.hold()) {
                case LOADED -> {
                    if (in || p.membership.state() != fastrsc.server.model.player.Membership.State.LOADED) {
                        wrong.add(p.username + " fenced as loaded, " + p.membership.state() + (in ? ", in the world list" : ""));
                    }
                }
                case IN_WORLD -> {
                    if (!in || !p.membership.inWorld()) {
                        wrong.add(p.username + " fenced in the world, " + p.membership.state() + (in ? "" : ", not in the world list"));
                    }
                }
                case DEPARTING -> {
                    if (in || p.membership.live() || !p.removed || p.region >= 0) {
                        wrong.add(p.username + " departing, " + p.membership.state() + (in ? ", in the world list" : "")
                                + (p.region >= 0 ? ", in a region" : ""));
                    }
                    if (e.row() != null && !logins.holdsAsRow(p, e.row())) {
                        changed.add(p.username + " departing, its containers changed since its final row");
                    }
                    if (world.events.playerEvents(p).stream().anyMatch(fastrsc.server.event.GameEvent::running)) {
                        wrong.add(p.username + " departing, with an event running");
                    }
                    if (p.trade.active || p.duel.active) {
                        wrong.add(p.username + " departing, in a trade or a duel");
                    }
                }
            }
        }
        for (Player p : players) {
            if (logins.fence().of(p) == null) {
                wrong.add(p.username + " in the world, its account not fenced");
            }
        }
        return wrong;
    }

    private int[] playerXs = new int[0];
    private int[] playerYs = new int[0];

    /** {@code npc_sleep}'s pass, on where every player stands as the tick starts. */
    private void sleepPass() {
        int count = playerPositions();
        npcAi.sleepPass(playerXs, playerYs, count, statRestore);
    }

    /** Where every player stands now, into {@link #playerXs} and {@link #playerYs}: how many. */
    private int playerPositions() {
        int count = players.size();
        if (playerXs.length < count) {
            playerXs = new int[count * 2];
            playerYs = new int[count * 2];
        }
        for (int k = 0; k < count; k++) {
            Player p = players.get(k);
            playerXs[k] = p.x;
            playerYs[k] = p.y;
        }
        return count;
    }

    private void computeDigest() {
        if (!settings.digest()) {
            return;
        }
        List<Streams.Row> rows = world.streams.drawn(true);
        long[] hashes = digest.compute(world, players, rows, market);
        lastRows = rows;
        lastDigest = Digest.encode(world.tick(), world.wallTime(), hashes, rows);
    }

    // ---- the host's calls ----

    /** Waits for the reported input (wroteOn, closedOn), then runs one tick; false if it did not finish in time. */
    public boolean tickOnce(long timeoutMs) throws InterruptedException {
        requireTestCapability();
        long deadline = System.nanoTime() + TimeUnit.MILLISECONDS.toNanos(timeoutMs);
        if (!awaitInput(deadline)) {
            return false;
        }
        try {
            call(this::tick, Math.max(1, TimeUnit.NANOSECONDS.toMillis(deadline - System.nanoTime())));
            return true;
        } catch (TimeoutException e) {
            return false;
        }
    }

    private boolean awaitInput(long deadline) throws InterruptedException {
        while (true) {
            boolean ready = true;
            for (Map.Entry<Integer, Long> e : wrote.entrySet()) {
                Connection c = transport.connectionFrom(transport.port(), e.getKey());
                if (c == null || (c.bytesHandled() < e.getValue() && !c.closed())) {
                    ready = false;
                    break;
                }
            }
            if (ready) {
                for (Integer port : new ArrayList<>(closing.keySet())) {
                    Connection c = transport.connectionFrom(transport.port(), port);
                    if (c == null || !c.closed()) {
                        ready = false;
                        break;
                    }
                    closing.remove(port);
                    wrote.remove(port);
                    // The host is done with it: the system may hand its client port to a later connection.
                    transport.forget(transport.port(), port);
                }
            }
            if (ready) {
                return true;
            }
            if (System.nanoTime() >= deadline) {
                return false;
            }
            Thread.sleep(0, 200_000);
        }
    }

    /** The accept ordinal of the connection from {@code clientPort} to the game port, which every host's client reaches. */
    public int awaitAccepted(int clientPort, long timeoutMs) throws InterruptedException {
        requireTestCapability();
        Connection c = transport.awaitAccepted(transport.port(), clientPort, timeoutMs);
        return c == null ? -1 : c.ordinal();
    }

    public void wroteOn(int clientPort, long totalBytes) {
        requireTestCapability();
        wrote.put(clientPort, totalBytes);
    }

    public void closedOn(int clientPort) {
        requireTestCapability();
        closing.put(clientPort, true);
    }

    public byte[] digest() {
        requireDigest();
        return lastDigest;
    }

    /** A host's link to the world as the hosted engine's (docs/hosted-engine.md): what the world wrote it, waiting. */
    private static final class HostEngine {
        final fastrsc.server.net.EngineLink link;
        final java.io.ByteArrayOutputStream written = new java.io.ByteArrayOutputStream();
        /** The engine's end of the link's wire, for a host that plays the engine ({@link #engineEncode}). */
        final fastrsc.server.net.HostedWire.EngineEnd engine = new fastrsc.server.net.HostedWire.EngineEnd();
        boolean closed;

        HostEngine(fastrsc.server.net.EngineLinks hub, int only, int ordinal) {
            this.link = hub.open(fastrsc.server.net.HostedWire.Trusted.grant(), new fastrsc.server.net.EngineLink.Peer() {
                public void write(byte[] bytes) {
                    synchronized (HostEngine.this) {
                        written.writeBytes(bytes);
                    }
                }

                public void close() {
                    synchronized (HostEngine.this) {
                        closed = true;
                    }
                }
            }, only, ordinal);
        }
    }

    /**
     * Opens a link to this world alone as the hosted engine's, in memory, its number the next accept ordinal: the host
     * writes the engine's bytes ({@link #engineWrite}) and reads the world's ({@link #engineRead}).
     * A deliberate deviation (design §2, D-hosted-engine).
     */
    public int engineOpen() {
        requireTestCapability();
        int ordinal = transport.takeOrdinal();
        synchronized (hostEngines) {
            hostEngines.put(ordinal, new HostEngine(engineLinks, engine.number(), ordinal));
        }
        return ordinal;
    }

    /**
     * The bytes the realm's hosted engine links have read from their engines so far, together: those on
     * {@code hosted_engine_socket} as they come off it, which a host that steps the world waits for before its tick.
     */
    public long engineLinksRead() {
        requireTestCapability();
        return engineLinks.bytesRead();
    }

    /**
     * Opens a link to this world alone as the hosted engine's, in memory, as {@link #engineOpen} does, but taking no accept
     * ordinal: the relabel replay's (docs/hosted-engine.md §4), whose connections keep the ordinals they were recorded
     * with. Its number is negative. A deliberate deviation (design §2, D-hosted-engine).
     */
    public int engineRelabelOpen() {
        requireTestCapability();
        synchronized (hostEngines) {
            int key = -1 - (int) hostEngines.keySet().stream().filter(k -> k < 0).count();
            hostEngines.put(key, new HostEngine(engineLinks, engine.number(), -1));
            return key;
        }
    }

    /**
     * Takes the next accept ordinal for seat {@code seat} of link {@code link}, where the relabel replay meets the recorded
     * connection the seat plays: its OPEN gets it, or, where {@code socketLogin}, the seat is accepted now and logs in with
     * the connection's recorded login packet. A deliberate deviation (design §2, D-hosted-engine).
     */
    public int engineRelabelSeat(int link, int seat, boolean socketLogin) {
        requireTestCapability();
        return engine.pin(hostEngine(link).link, seat, socketLogin);
    }

    /** The login packet a seat's OPEN of {@code username} with {@code token} makes on this world, framed. */
    public byte[] engineSeatLogin(String username, String token) {
        requireTestCapability();
        return engine.seatLogin(username, token);
    }

    /**
     * A recorded custom client's packet, {@code opcode} and {@code payload}, for seat {@code seat} of link {@code link}:
     * read when it is handled into the command that reads as the same record ({@code Packets.relabelled}). False where the
     * seat has no player in the world to take it, which drops it. A deliberate deviation (design §2, D-hosted-engine).
     */
    public boolean engineRelabel(int link, int seat, int opcode, byte[] payload) {
        requireTestCapability();
        return engine.relabelled(hostEngine(link).link, seat, opcode, payload);
    }

    /** The relabelled packets no command read into since the last call ({@code Packets.relabelMisses}). */
    public String[] engineRelabelMisses() throws TimeoutException {
        requireTestCapability();
        return call(() -> {
            java.util.List<String> m = playerTick.packets().relabelMisses;
            String[] out = m.toArray(new String[0]);
            m.clear();
            return out;
        }, 60_000);
    }

    /**
     * The facts a seat's player is told (docs/hosted-engine.md §3), one line each, of {@code frames} framed as the custom
     * client's packets are: read as the custom client reads them where {@code custom}, else as a seat's records
     * ({@code protocol.HostedFacts}), with this world's items and bank notes.
     * A deliberate deviation (design §2, D-hosted-engine).
     */
    public String[] engineFacts(byte[] frames, boolean custom) {
        requireTestCapability();
        var defs = world.image.definitions();
        fastrsc.server.protocol.HostedFacts.Reading reading = new fastrsc.server.protocol.HostedFacts.Reading(id -> {
            fastrsc.world.defs.ItemDef d = defs.item(id);
            return d != null && d.isStackable();
        }, config.bank().wantBankNotes());
        java.util.List<String> out = new java.util.ArrayList<>();
        for (fastrsc.server.protocol.HostedFacts.Frame f : fastrsc.server.protocol.HostedFacts.frames(frames)) {
            if (custom) {
                out.addAll(fastrsc.server.protocol.HostedFacts.custom(f, reading));
            } else {
                out.add(fastrsc.server.protocol.HostedFacts.hosted(f));
            }
        }
        return out.toArray(new String[0]);
    }

    private HostEngine hostEngine(int ordinal) {
        synchronized (hostEngines) {
            HostEngine h = hostEngines.get(ordinal);
            if (h == null) {
                throw new IllegalArgumentException("no engine link " + ordinal);
            }
            return h;
        }
    }

    /** The engine's {@code bytes} on link {@code ordinal}, handed to the world before this returns. */
    public void engineWrite(int ordinal, byte[] bytes) {
        requireTestCapability();
        hostEngine(ordinal).link.feed(bytes, 0, bytes.length);
    }

    /** What the world wrote on link {@code ordinal} since the last call; null once the world closed it and it was all read. */
    public byte[] engineRead(int ordinal) {
        requireTestCapability();
        HostEngine h = hostEngine(ordinal);
        synchronized (h) {
            if (h.written.size() == 0 && h.closed) {
                return null;
            }
            byte[] out = h.written.toByteArray();
            h.written.reset();
            return out;
        }
    }

    /** The engine closes link {@code ordinal}: its seats stay as silent connections. */
    public void engineClose(int ordinal) {
        requireTestCapability();
        hostEngine(ordinal).link.lost();
    }

    /** The engine's {@code frame} on link {@code ordinal}'s wire, as the link's engine end writes it. */
    public byte[] engineEncode(int ordinal, byte[] frame) {
        requireTestCapability();
        HostEngine h = hostEngine(ordinal);
        synchronized (h.engine) {
            return h.engine.write(frame);
        }
    }

    /** The world's {@code bytes} of link {@code ordinal}'s wire as the frames they carry, read by the link's engine end. */
    public byte[] engineDecode(int ordinal, byte[] bytes) {
        requireTestCapability();
        HostEngine h = hostEngine(ordinal);
        java.io.ByteArrayOutputStream out = new java.io.ByteArrayOutputStream();
        synchronized (h.engine) {
            h.engine.feed(bytes, 0, bytes.length, f -> out.writeBytes(fastrsc.server.net.EngineFrames.frame(f.type(), f.body())));
        }
        return out.toByteArray();
    }

    /** The last finished tick's fences of link {@code ordinal}, as {@link #fences} gives a connection's. */
    public long[] engineFences(int ordinal) {
        requireTestCapability();
        long[] f = engineFenced.get(ordinal);
        return f == null ? new long[] {-1, -1, 0} : f.clone();
    }

    /**
     * Opens a launcher link in memory (bot-transport §6.5), its number the next accept ordinal: the host writes the
     * client's bytes ({@link #linkWrite}), preamble and HELLO first, and reads the server's ({@link #linkRead}).
     */
    public int linkOpen() {
        requireTestCapability();
        if (botTransport == null) {
            throw new IllegalStateException("no bot transport: bot_transport_enabled is off");
        }
        int ordinal = transport.takeOrdinal();
        synchronized (hostLinks) {
            hostLinks.put(ordinal, botTransport.transport().memoryLink(ordinal));
        }
        return ordinal;
    }

    private fastrsc.server.net.MemoryLink hostLink(int ordinal) {
        synchronized (hostLinks) {
            fastrsc.server.net.MemoryLink l = hostLinks.get(ordinal);
            if (l == null) {
                throw new IllegalArgumentException("no memory link " + ordinal);
            }
            return l;
        }
    }

    /** The client's {@code bytes} on link {@code ordinal}, handed to the world before this returns. */
    public void linkWrite(int ordinal, byte[] bytes) {
        requireTestCapability();
        hostLink(ordinal).feed(bytes);
    }

    /** What the server wrote on link {@code ordinal} since the last call; null once it ended and all of it was read. */
    public byte[] linkRead(int ordinal) {
        requireTestCapability();
        return hostLink(ordinal).read();
    }

    /** The client closes link {@code ordinal}: its channels lost, in id order. */
    public void linkClose(int ordinal) {
        requireTestCapability();
        hostLink(ordinal).lost();
    }

    /** The last finished tick's fences of link {@code ordinal}, as {@link #fences} gives a connection's. */
    public long[] linkFences(int ordinal) {
        requireTestCapability();
        long[] f = linkFenced.get(ordinal);
        return f == null ? new long[] {-1, -1, 0} : f.clone();
    }

    /**
     * Keeps {@code token} as a launcher's session token of {@code username}'s user, as the launcher's sign-in mints one,
     * for every realm and open for a day: false for no such account.
     */
    public boolean linkToken(String username, String token) throws TimeoutException {
        requireTestCapability();
        try {
            return store.keepLinkToken(username, token, 86_400_000L, 86_400_000L).get(60, TimeUnit.SECONDS);
        } catch (InterruptedException e) {
            Thread.currentThread().interrupt();
            throw new IllegalStateException(e);
        } catch (java.util.concurrent.ExecutionException e) {
            throw new IllegalStateException("keeping a link token for " + username, e.getCause());
        }
    }

    /**
     * Keeps {@code token} as a hosted bot's token for {@code username}'s character here, as the website mints one, open for
     * a day: false for no such account. A deliberate deviation (design §2, D-hosted-engine).
     */
    public boolean hostedToken(String username, String token) throws TimeoutException {
        requireTestCapability();
        try {
            return store.keepHostedToken(username, token, 86_400_000L, 86_400_000L).get(60, TimeUnit.SECONDS);
        } catch (InterruptedException e) {
            Thread.currentThread().interrupt();
            throw new IllegalStateException(e);
        } catch (java.util.concurrent.ExecutionException e) {
            throw new IllegalStateException("keeping a hosted token for " + username, e.getCause());
        }
    }

    /**
     * The last finished tick's fences for the connection from {@code clientPort}: the bytes handed to its writer when the
     * tick started (after the between-ticks pass) and when it ended, and 1 when the server had asked to close it by the
     * end, else 0; {@code {-1, -1, 0}} for a port no tick has seen.
     */
    public long[] fences(int clientPort) {
        requireTestCapability();
        long[] f = fences.get(clientPort);
        return f == null ? new long[] {-1, -1, 0} : f.clone();
    }

    public String dump() throws TimeoutException {
        requireDigest();
        return call(() -> digest.dump(world, players, lastRows, market), 60_000);
    }

    /** The character {@code username} plays here as the lab's panel reads it ({@link fastrsc.server.player.LabCharacter#state}); null for none. */
    public String labCharacter(String username) throws TimeoutException {
        requireTestCapability();
        return call(() -> {
            Player p = byHash.get(Logins.usernameToHash(username));
            return p == null ? null : fastrsc.server.player.LabCharacter.state(world, p);
        }, 60_000);
    }

    /** The quest points {@code stages}, by quest id, give in this world, as a save stores them ({@link GameWorld#questPoints}). */
    public int questPoints(Map<Integer, Integer> stages) {
        return world.questPoints(stages);
    }

    /**
     * The lab's edit of the character {@code username} plays here, {@code edit} a staff edit's JSON object, made at this
     * tick boundary as the world makes a staff edit from the website (LiveEdits), by the world's owner: {@code {"line"}},
     * or {@code {"refused"}} with why.
     */
    public String labEdit(String username, String edit) throws TimeoutException {
        requireTestCapability();
        return call(() -> {
            Player p = byHash.get(Logins.usernameToHash(username));
            if (p == null) {
                return refusal("no " + username + " in the world");
            }
            fastrsc.server.staff.StaffEdit e;
            try {
                e = fastrsc.server.player.LabCharacter.edit(edit);
            } catch (IllegalArgumentException bad) {
                return refusal(bad.getMessage());
            }
            fastrsc.server.staff.LiveEdits.Made m = liveEdits.apply(p, new fastrsc.server.social.StaffOrder.CharacterEdit("lab", 0,
                    host.worldNumber(config.game().worldNumber()), 0, p.databaseId, p.username, "Lab", fastrsc.server.staff.StaffRules.OWNER,
                    false, e));
            return m.refused() != null ? refusal(m.refused()) : "{\"line\":" + jsonText(m.line() == null ? "" : m.line()) + "}";
        }, 60_000);
    }

    /**
     * What the lab's calls made at this tick boundary shown to every player's client now, as the next tick's update phase
     * would show it: each player's view update as it stands, then everything its outbox holds written to its connection.
     * A player whose logout is queued takes nothing, as in the phase. The write ends no tick, so no lockstep 248 closes it.
     * A hosted player's writes go to its engine's link at once ({@code engine.tickEnd} of the tick just ended), with the
     * world section of a sample taken now where the engine's recorder is the world's only one, so that what the calls
     * made of the world (an NPC spawned) is in its mirror too. The tick after updates each view again from what this
     * left, and samples the world against this one.
     */
    public void labShow() throws TimeoutException {
        requireTestCapability();
        call(() -> {
            viewUpdater.startUpdates();
            for (Player p : byIndex()) {
                if (p.logoutQueued) {
                    continue;
                }
                viewUpdater.sendUpdatePackets(p);
                sessionOf.get(p).connection.write(p.out.take());
            }
            // A hosted player's writes go to its engine at once, in a TICK of the tick just ended, which its engine keeps
            // as a tick's records and world section and runs no bot on:
            // a deliberate deviation (design §2, D-hosted-engine).
            if (world.tick() > 0) {
                fastrsc.server.feed.FeedRecorder feed = world.feed;
                boolean sampled = engineOwnsFeed && feed != null && feed.begin(world.tick() - 1);
                if (sampled) {
                    for (Player p : players) {
                        feed.player(p);
                    }
                    for (int i = 0; i < world.npcCount; i++) {
                        feed.npc(i, world.npcs[i]);
                    }
                    feed.end();
                }
                engine.tickEnd((int) world.tick() - 1, sampled ? engineWire : null);
            }
            return null;
        }, 60_000);
    }

    /**
     * The lab's kill of the character {@code username} plays here, made at this tick boundary as {@code ::kill} kills
     * (Admins.java:1440-1442): the damage of the hits left shown, hits to 0, then the engine's death with no opponent, as
     * poison's. With no killer, the bones and the tradable drops are the world's at once, as after a death to an NPC
     * (Death.dropOnDeath), and no one is told of a defeat; the command's lines to its issuer and to the player are not
     * sent. {@code {}}, or {@code {"refused"}} with why.
     */
    public String labKill(String username) throws TimeoutException {
        requireTestCapability();
        return call(() -> {
            Player p = byHash.get(Logins.usernameToHash(username));
            if (p == null) {
                return refusal("no " + username + " in the world");
            }
            p.damageUpdate = p.level[SkillTable.HITS];
            fastrsc.server.player.Experience.setLevel(world, p, SkillTable.HITS, 0);
            combat.deaths.killed(p, null);
            return "{}";
        }, 60_000);
    }

    /**
     * The lab's NPC {@code id} spawned at a tile, made at this tick boundary as {@code ::spawnnpc} spawns one at its
     * issuer's (Admins.java:2920-2930): wandering within {@code radius} of it, never respawning, removed after
     * {@code minutes}. {@code {}}, or {@code {"refused"}} with why.
     */
    public String labSpawnNpc(int id, int x, int y, int radius, int minutes) throws TimeoutException {
        requireTestCapability();
        return call(() -> {
            if (world.image.definitions().npc(id) == null) {
                return refusal("no NPC " + id);
            }
            if (radius < 0 || minutes < 0) {
                return refusal("a spawn's radius and minutes are 0 or more");
            }
            Npc n = world.newNpc(new fastrsc.world.spawn.NpcLoc(id, x, y, x - radius, x + radius, y - radius, y + radius));
            n.shouldRespawn = false;
            world.addNpc(n);
            // A DelayedEvent's milliseconds, as ticks rounded up (DelayedEvent.java:15-17).
            long ticks = (long) Math.ceil(minutes * 60_000.0 / world.gameTick);
            world.events.add(new fastrsc.server.event.WorldEvent("Spawn NPC Command", ticks, () -> world.removeNpc(n)));
            return "{}";
        }, 60_000);
    }

    /**
     * The lab's kill of the NPC at {@code index}, made at this tick boundary as a death to a killer that is no player's
     * (Npc.java:309-315): cured, its death listeners dropped, and removed, its respawn's countdown started where it
     * respawns; nothing dropped and no one's kill. {@code {}}, or {@code {"refused"}} with why.
     */
    public String labKillNpc(int index) throws TimeoutException {
        requireTestCapability();
        return call(() -> {
            Npc n = labNpc(index);
            if (n == null || n.killed || n.removed || n.unregistering) {
                return refusal("no NPC " + index + " alive");
            }
            fastrsc.server.combat.Poison.cure(n);
            n.deathListeners.clear();
            world.removeNpc(n);
            return "{}";
        }, 60_000);
    }

    /**
     * The lab's respawn of the NPC at {@code index} now: its "Respawn NPC" event (Npc.java:840-860) run at this tick
     * boundary instead of at its turn. {@code {}}, or {@code {"refused"}} with why.
     */
    public String labRespawnNpc(int index) throws TimeoutException {
        requireTestCapability();
        return call(() -> {
            Npc n = labNpc(index);
            return n != null && world.respawnNow(n) ? "{}" : refusal("no NPC " + index + " waiting to respawn");
        }, 60_000);
    }

    /** The NPCs waiting to respawn, as JSON: {@code [{"index","id","x","y","ticks"}]}, at their spawns' tiles. */
    public String labRespawns() throws TimeoutException {
        requireTestCapability();
        return call(() -> {
            StringBuilder o = new StringBuilder("[");
            for (int i = 0; i < world.npcCount; i++) {
                Npc n = world.npcs[i];
                long ticks = n == null ? -1 : world.respawnTicks(n);
                if (ticks < 0) {
                    continue;
                }
                if (o.length() > 1) {
                    o.append(',');
                }
                o.append("{\"index\":").append(n.index).append(",\"id\":").append(n.id).append(",\"x\":").append(n.loc.startX())
                        .append(",\"y\":").append(n.loc.startY()).append(",\"ticks\":").append(ticks).append('}');
            }
            return o.append(']').toString();
        }, 60_000);
    }

    /**
     * Each player's look as the world feed shows it now, as JSON: {@code [{"index","look","worn"}]}, {@code look} the
     * appearance token and {@code worn} the worn-items token or null.
     */
    public String labLooks() throws TimeoutException {
        requireTestCapability();
        return call(() -> {
            StringBuilder o = new StringBuilder("[");
            for (Player p : byIndex()) {
                String[] shown = fastrsc.server.feed.FeedRecorder.shown(world, p);
                if (o.length() > 1) {
                    o.append(',');
                }
                o.append("{\"index\":").append(p.index).append(",\"look\":").append(jsonText(shown[0])).append(",\"worn\":")
                        .append(shown[1] == null ? "null" : jsonText(shown[1])).append('}');
            }
            return o.append(']').toString();
        }, 60_000);
    }

    /** A lab's read of the world as it stands, its content's triggers and a player of it (null for none). */
    public interface LabRead<T> {
        T read(GameWorld world, fastrsc.server.action.Triggers triggers, Player player);
    }

    /**
     * {@code read} made at this tick boundary on the game thread, with the player {@code username} plays: the lab's look
     * at what its world's content holds (Sandbox.labOpeners). It reads; it changes nothing.
     */
    public <T> T labRead(String username, LabRead<T> read) throws TimeoutException {
        requireTestCapability();
        return call(() -> {
            Player p = byHash.get(Logins.usernameToHash(username));
            return read.read(world, playerTick.packets().triggers(), p);
        }, 60_000);
    }

    private Npc labNpc(int index) {
        Npc n = index >= 0 && index < world.npcCount ? world.npcs[index] : null;
        return n != null && n.index == index ? n : null;
    }

    private static String refusal(String why) {
        return "{\"refused\":" + jsonText(why) + "}";
    }

    private static String jsonText(String s) {
        StringBuilder o = new StringBuilder("\"");
        for (char c : s.toCharArray()) {
            if (c == '"' || c == '\\') {
                o.append('\\').append(c);
            } else if (c < 0x20) {
                o.append(String.format("\\u%04x", (int) c));
            } else {
                o.append(c);
            }
        }
        return o.append('"').toString();
    }

    /**
     * The saved characters' digests, as the reference's {@code recordTo(null)} writes its SAVED records
     * (record/replay §10.4, §10.6): every player online saved first, then every stored character loaded
     * and digested. JSON, by username: the mask of the categories present and their hashes in order.
     * Bank presets are digested as the reference's SQLite store reads them back, none: its load runs the
     * query through {@code JDBCDatabase.executeQuery}, which closes the statement before the consumer
     * reads (JDBCDatabase.java:33-62), and a closed sqlite-jdbc result set answers {@code next()} false
     * (SqliteGameDatabase.java:168-187). Upstream on MySQL reads them (MySqlGameDatabase.java:746-788), as
     * this store does.
     */
    public String saved() throws TimeoutException {
        requireTestCapability();
        return call(() -> {
            logins.saveNow(byIndex(), (p, e) -> {
                throw e;
            });
            // The game log rows asked for so far written too, which the writer would drain within its second, so the
            // deployment's rows a harness digests after SAVED are the same on every run.
            world.gameLogs.flush();
            StringBuilder out = new StringBuilder("{");
            for (Player p : logins.offlinePlayers()) {
                for (int k = 0; k < Player.BANK_PRESETS; k++) {
                    java.util.Arrays.fill(p.presetInventory[k], null);
                    java.util.Arrays.fill(p.presetEquipment[k], null);
                }
                long[] h = digest.saved(world, p);
                int mask = 0;
                StringBuilder hashes = new StringBuilder();
                for (int c = 0; c < h.length; c++) {
                    if (h[c] != 0) {
                        mask |= 1 << c;
                        hashes.append(hashes.length() == 0 ? "" : ",").append('"').append(String.format("%016x", h[c])).append('"');
                    }
                }
                out.append(out.length() == 1 ? "" : ",").append('"').append(p.username).append("\":{\"mask\":").append(mask)
                        .append(",\"hashes\":[").append(hashes).append("]}");
            }
            return out.append('}').toString();
        }, 60_000);
    }

    /** Keys the streams from {@code seed}, every stream from counter 0, then redraws the PID order. */
    public void seed(long seed) throws TimeoutException {
        requireTestCapability();
        call(() -> {
            world.streams.seed(seed);
            world.pid.init(world.streams);
            return null;
        }, 60_000);
    }

    /** The host's calls, the digest and the dump exist only under the test capability (design §5). */
    private void requireTestCapability() {
        if (!settings.testCapability()) {
            throw new IllegalStateException("needs test_capability");
        }
    }

    private void requireDigest() {
        requireTestCapability();
        if (!settings.digest()) {
            throw new IllegalStateException("this world keeps no digest: digest=false");
        }
    }

    /**
     * Ticks on the live driver from now on, for a world without lockstep. A tick that throws is logged and the
     * next one follows, as upstream's tick catches what it throws and advances regardless (Server.java:757-770).
     */
    public void startLiveTicks() {
        startLiveTicks(-1, 0);
    }

    /**
     * {@link #startLiveTicks()} with this world's ticks at {@code slot} of {@code slots} evenly spaced instants within a
     * tick ({@code LiveTicks}), {@code slots} 0 for the instant it starts.
     */
    public void startLiveTicks(int slot, int slots) {
        if (settings.lockstep()) {
            throw new IllegalStateException("a lockstep world ticks only when its host asks");
        }
        fastrsc.server.tick.LiveTicks.Ticks driven = new fastrsc.server.tick.LiveTicks.Ticks() {
            @Override
            public void tick(long dueNanos) {
                onGameThread(() -> liveTick(dueNanos));
            }

            @Override
            public void skip(long ticks) {
                metrics.skipped(ticks);
                onGameThread(() -> {
                    world.skipTicks(ticks);
                    return null;
                });
            }

            @Override
            public long currentTick() {
                return world.tick();
            }

            @Override
            public void late(long tick, long slipNanos, long durationNanos) {
                metrics.late();
            }
        };
        java.util.function.Consumer<String> behind = line -> {
            log.line(line);
            // sendMonitoringWarning (Server.java:964-980): each warning to the monitoring webhook too.
            world.opsEvents.accept(new fastrsc.server.ops.OpsEvent.ServerBehind(java.time.Instant.now(), config.game().serverName(), line));
        };
        liveTicks = slots == 0
                ? new fastrsc.server.tick.LiveTicks(driven, System::nanoTime, config.game().gameTick(), behind)
                : new fastrsc.server.tick.LiveTicks(driven, System::nanoTime, config.game().gameTick(), slot, slots, behind);
        // A pcap log stamps each packet with the wall clock as the game thread takes it (Pcap.record).
        quietReads = !recordSessions;
        liveTicks.start();
        metrics.register();
        loginPasses = java.util.concurrent.Executors.newSingleThreadScheduledExecutor(
                r -> Thread.ofPlatform().name(config.game().serverName() + " : LoginThread").daemon().unstarted(r));
        loginPasses.scheduleAtFixedRate(() -> {
            if (loginPassQueued.compareAndSet(false, true)) {
                inbox.add((Runnable) () -> {
                    loginPassQueued.set(false);
                    if (fatal == null) {
                        logins.runBetweenTicks();
                    }
                });
            }
        }, 0, 50, TimeUnit.MILLISECONDS);
    }

    private void onGameThread(Callable<Void> work) {
        try {
            call(work, 60_000);
        } catch (TimeoutException | RuntimeException e) {
            log.line("live tick: " + e);
        }
    }

    private Void liveTick(long dueNanos) {
        long before = world.tick();
        fastrsc.server.feed.FeedRecorder feed = world.feed;
        long allocatedAtStart = feed != null ? THREADS.getCurrentThreadAllocatedBytes() : 0;
        long start = System.nanoTime();
        try {
            tick();
        } catch (Throwable t) {
            metrics.engineException();
            log.line("exception in server tick: " + t);
            log.trace(t);
            crashReport("tick-exception", "an exception in the server tick", t, null);
        }
        if (world.tick() == before) {
            world.advanceTick();
            logins.tickDone();
        }
        world.lastTickNanos = System.nanoTime() - start;
        tickTimes.add(world.lastTickNanos);
        metrics.tick(world.lastTickNanos, players.size());
        if (feed != null && feed == world.feed) {
            long allocated = THREADS.getCurrentThreadAllocatedBytes();
            feed.timed(before, world.lastTickNanos, start - dueNanos,
                    allocatedAtStart < 0 || allocated < 0 ? -1 : allocated - allocatedAtStart, players.size());
        }
        summary(world.lastTickNanos);
        return null;
    }

    /** The game thread's allocation counter, about 20 ns a read; -1 where the JVM keeps none. */
    private static final com.sun.management.ThreadMXBean THREADS =
            (com.sun.management.ThreadMXBean) java.lang.management.ManagementFactory.getThreadMXBean();

    /** The summary's minute so far: ticks, their total and longest durations, and the counts at its start. Game thread. */
    private long summaryTicks;
    private long summaryNanos;
    private long summaryMax;
    private long[] summaryFrom = new long[7];

    /** Once a minute of ticks, one line of what the minute held, for an operator grepping the log. */
    private void summary(long nanos) {
        summaryTicks++;
        summaryNanos += nanos;
        summaryMax = Math.max(summaryMax, nanos);
        if (summaryTicks < 60_000 / config.game().gameTick()) {
            return;
        }
        long[] now = {metrics.loginsAccepted(), metrics.savedCount(fastrsc.server.ops.WorldMetrics.Saved.WRITTEN),
                metrics.savedCount(fastrsc.server.ops.WorldMetrics.Saved.UNREACHABLE) + metrics.savedCount(fastrsc.server.ops.WorldMetrics.Saved.FAILED),
                metrics.notBuiltCount(), metrics.pluginExceptions() + metrics.engineExceptions(), metrics.lateCount(),
                metrics.skippedCount()};
        log.line(String.format(java.util.Locale.ROOT, "summary players=%d ticks=%d mean_ms=%.1f max_ms=%.1f late=%d skipped=%d logins=%d"
                + " saves=%d save_failures=%d not_built=%d exceptions=%d", players.size(), summaryTicks, summaryNanos / 1e6 / summaryTicks,
                summaryMax / 1e6, now[5] - summaryFrom[5], now[6] - summaryFrom[6], now[0] - summaryFrom[0], now[1] - summaryFrom[1],
                now[2] - summaryFrom[2], now[3] - summaryFrom[3], now[4] - summaryFrom[4]));
        summaryFrom = now;
        summaryTicks = 0;
        summaryNanos = 0;
        summaryMax = 0;
    }

    /** The sessions the pre-login pass holds, for a test; game thread. */
    int sessionsHeld() {
        return preLogin.sessionsHeld();
    }

    /** How many of the items waiting for the game thread are {@code which}, for a test that holds it; any thread. */
    long waiting(java.util.function.Predicate<Object> which) {
        return inbox.count(which);
    }

    /** The world, for a test on the game thread ({@link #call}). */
    GameWorld world() {
        return world;
    }

    /** The player in the world list with this name, ignoring case, or null; for a test on the game thread. */
    Player online(String username) {
        for (Player p : players) {
            if (p.username.equalsIgnoreCase(username)) {
                return p;
            }
        }
        return null;
    }

    /** The world's store, for a test reading what a request wrote. */
    fastrsc.server.persist.CharacterStore storeForTest() {
        return store;
    }

    /**
     * What a frame past {@code p}'s client buffer is told to: a programming bug, as every writer keeps within it, a
     * deliberate deviation (design §2, U258).
     */
    private java.util.function.Consumer<String> oversized(Player p) {
        return why -> failFast(why + ", for " + p.username, null, List.of(p));
    }

    /**
     * A programming bug found in memory (a save row that cannot be built, the world's structures disagreeing on who is in
     * it): under the test capability the tick stops at once; live, the world fails fast with a controlled stop. It ticks
     * no more and takes no more packets or logins; every player is written but the ones {@code Logins} holds unwritable
     * and those whose saves go with theirs, so nothing passed between them is written on one side alone; an alert names
     * the bug; and the process exits with {@link #FATAL_STATUS} for its supervisor to start the realm again,
     * a deliberate deviation (design §2, D-fail-fast).
     */
    void failFast(String why, Throwable e, List<Player> involved) {
        if (settings.testCapability()) {
            throw new IllegalStateException(why, e);
        }
        if (fatal != null) {
            return;
        }
        fatal = why;
        log.line("ALERT stopping the world for a programming bug: " + why + (e == null ? "" : ": " + e));
        if (e != null) {
            log.trace(e);
        }
        crashReport("fail-fast", why, e, involved);
        Thread.ofPlatform().name("fail-fast").start(() -> {
            try {
                stop(true);
            } finally {
                exit.accept(FATAL_STATUS);
            }
        });
    }

    /**
     * A crash report of {@code why} ({@link fastrsc.server.ops.CrashReports}), on the game thread as the failure leaves
     * the world: the state of {@code involved} (every player for null) and of their regions, and their last packets; an
     * alert names its path. Nothing on a world without reports (the test capability's).
     */
    private void crashReport(String kind, String why, Throwable e, List<Player> involved) {
        if (crashReporter != null) {
            crashReporter.report(kind, why, e, involved);
        }
    }

    private void writeCrashReport(fastrsc.server.ops.CrashReports reports, String kind, String why, Throwable e, List<Player> involved) {
        if (world.inbound != null) {
            world.inbound.flush();
        }
        String state;
        String inbound;
        try {
            state = crashState(why, involved);
        } catch (RuntimeException x) {
            state = "the state could not be read: " + x + "\n";
        }
        try {
            inbound = crashInbound(involved);
        } catch (RuntimeException x) {
            inbound = "the packets could not be read: " + x + "\n";
        }
        java.nio.file.Path at = reports.write(kind, why, e, world.tick(), state, inbound);
        if (at != null) {
            log.line("ALERT crash report written: " + at);
        }
    }

    private String crashState(String why, List<Player> involved) {
        StringBuilder b = new StringBuilder();
        b.append("world ").append(config.game().serverName()).append(" at tick ").append(world.tick()).append(": ").append(players.size())
                .append(" in the world\n");
        java.util.Map<fastrsc.server.login.Fence.Hold, Integer> holds = new java.util.EnumMap<>(fastrsc.server.login.Fence.Hold.class);
        for (fastrsc.server.login.Fence.Entry e : logins.fence().entries()) {
            holds.merge(e.hold(), 1, Integer::sum);
        }
        b.append("fenced: ").append(holds).append("\n");
        if (involved == null) {
            return b.toString();
        }
        java.util.Set<Integer> regions = new java.util.TreeSet<>();
        for (Player p : involved) {
            b.append('\n').append(playerState(p));
            if (p.region >= 0) {
                regions.add(p.region);
            }
        }
        for (int r : regions) {
            b.append("\nregion ").append(r).append(":");
            for (Player q = world.regions.firstPlayer(r); q != null; q = q.regionNext) {
                b.append(' ').append(q.username).append('@').append(q.x).append(',').append(q.y);
            }
            b.append('\n');
        }
        return b.toString();
    }

    private String playerState(Player p) {
        StringBuilder b = new StringBuilder();
        fastrsc.server.login.Fence.Entry e = logins.fence().of(p);
        b.append("player ").append(p.username).append(" (character ").append(p.databaseId).append(")\n");
        b.append("  membership ").append(p.membership.state()).append(", fence ").append(e == null ? "none" : e.hold())
                .append(e == null ? "" : e.asked() ? ", final save with the store" : "")
                .append(e != null && e.row() != null ? ", final row taken" : "").append('\n');
        b.append("  index ").append(p.index).append(", at ").append(p.x).append(',').append(p.y).append(", region ").append(p.region)
                .append(", loggedIn ").append(p.loggedIn).append(", removed ").append(p.removed).append(", departing ").append(p.departing)
                .append(", logoutQueued ").append(p.logoutQueued).append(", sessionLost ").append(p.sessionLost).append(", saving ")
                .append(p.saving).append('\n');
        b.append("  inventory ").append(items(p.inventory)).append('\n');
        b.append("  equipment ").append(items(java.util.Arrays.asList(p.equipment))).append('\n');
        b.append("  bank ").append(items(p.bank)).append('\n');
        b.append("  trade with ").append(p.trade.recipient == null ? "none" : p.trade.recipient.username).append(p.trade.active ? " (open)" : "")
                .append(", duel with ").append(p.duel.recipient == null ? "none" : p.duel.recipient.username).append(p.duel.active ? " (open)" : "")
                .append('\n');
        b.append("  saves go with ");
        for (Player q : logins.goesWith(p)) {
            if (q != p) {
                b.append(q.username).append(' ');
            }
        }
        b.append("\n  events");
        for (fastrsc.server.event.GameEvent ev : world.events.playerEvents(p)) {
            b.append(' ').append(ev.name()).append(ev.running() ? "" : " (stopped)").append(';');
        }
        b.append("\n  cache ").append(new java.util.TreeMap<>(p.cache)).append('\n');
        return b.toString();
    }

    private static String items(List<fastrsc.server.model.player.Item> items) {
        StringBuilder b = new StringBuilder("[");
        for (fastrsc.server.model.player.Item it : items) {
            if (it != null) {
                b.append(b.length() == 1 ? "" : ", ").append(it.id).append('x').append(it.amount).append(it.noted ? " noted" : "")
                        .append(it.wielded ? " worn" : "");
            }
        }
        return b.append(']').toString();
    }

    private String crashInbound(List<Player> involved) {
        if (world.inbound == null) {
            return "no packets kept\n";
        }
        java.util.Map<Long, Player> by = new java.util.HashMap<>();
        for (Player p : involved != null ? involved : players) {
            by.put(p.databaseId, p);
        }
        java.util.Map<Long, Integer> families = new java.util.HashMap<>();
        java.util.Map<Long, String> names = new java.util.HashMap<>();
        java.util.ArrayDeque<fastrsc.server.ops.InboundRecords.Packet> kept = new java.util.ArrayDeque<>();
        try {
            fastrsc.server.ops.InboundRecords.read(new java.io.ByteArrayInputStream(world.inbound.ringBytes()), r -> {
                if (r instanceof fastrsc.server.ops.InboundRecords.Player q) {
                    families.put(q.databaseId(), q.family());
                    names.put(q.databaseId(), q.name());
                } else if (r instanceof fastrsc.server.ops.InboundRecords.Packet k && (involved == null || by.containsKey(k.databaseId()))) {
                    kept.add(k);
                    // Every player's packets are the last ones only, so the report stays small and quick to write.
                    if (involved == null && kept.size() > EVERYONES_PACKETS) {
                        kept.removeFirst();
                    }
                }
            });
        } catch (java.io.IOException e) {
            return "the ring could not be read: " + e + "\n";
        }
        StringBuilder b = new StringBuilder();
        fastrsc.server.ops.InboundLogWriter writer = world.inbound.writer();
        b.append(kept.size()).append(" packets from the ring of ").append(world.inbound.capacity() / (1024 * 1024)).append(" MB")
                .append(involved == null ? ", every player's, the last " + EVERYONES_PACKETS + " at most" : ", of the players involved")
                .append(writer == null ? "; no log on disk" : "; on disk, " + writer.segment() + " and the segments before it in "
                        + writer.dir()).append('\n');
        for (fastrsc.server.ops.InboundRecords.Packet k : kept) {
            Player p = by.get(k.databaseId());
            int family = p != null ? p.profile.family().ordinal() : families.getOrDefault(k.databaseId(), -1);
            String name = p != null ? p.username : names.getOrDefault(k.databaseId(), "#" + k.databaseId());
            b.append(k.tick()).append(' ').append(name).append(' ').append(fastrsc.server.ops.InboundRecords.show(k, family, inboundConfig()))
                    .append('\n');
        }
        return b.toString();
    }

    /** The world's flags a reader of its inbound log parses some opcodes by ({@link fastrsc.server.ops.InboundRecords}). */
    private int inboundConfig() {
        return (config.bank().wantBankNotes() ? fastrsc.server.ops.InboundRecords.BANK_NOTES : 0)
                | (config.custom().wantDropX() ? fastrsc.server.ops.InboundRecords.DROP_X : 0)
                | (config.custom().wantEquipmentTab() ? fastrsc.server.ops.InboundRecords.EQUIPMENT_TAB : 0);
    }

    /** The inbound log at a tick's end: a new segment's players named in it, and its writer handed what has waited. */
    private void inboundTickEnd() {
        if (world.inbound == null) {
            return;
        }
        fastrsc.server.ops.InboundLogWriter w = world.inbound.writer();
        if (w != null && w.rosterWanted()) {
            for (Player p : byIndex()) {
                world.inbound.player(world.tick(), world.wallTime(), p.index, p.databaseId, p.username, p.profile.family().ordinal());
            }
        }
        world.inbound.tickEnd(world.wallTime());
    }

    /** The chunks the inbound log's game thread and writer share: 64 of 256 KB, 16 MB, about two minutes at Kimchi's rate. */
    private static final int INBOUND_CHUNKS = 64;

    /** The most of every player's packets a report holds. */
    private static final int EVERYONES_PACKETS = 20_000;

    /** Writes a crash report of a failure. */
    private interface CrashReporter {
        void report(String kind, String why, Throwable e, List<Player> involved);
    }

    /**
     * The world's crash reports, made only where a world keeps them ({@link #keepReports}), so a world that keeps none
     * holds no code of theirs; null under the test capability, whose failures stop the tick instead.
     */
    private CrashReporter crashReporter;
    /** Takes the world's log off the carrier watch's, so a world stopped is told nothing more. */
    private Runnable unwatch;

    /** {@code EX_SOFTWARE}: the exit status of a world that failed fast. */
    public static final int FATAL_STATUS = 70;
    /** {@code EX_TEMPFAIL}: the exit status of a process whose world was fenced. */
    public static final int FENCED_STATUS = 75;
    /** What the world failed fast for; null while it has not. */
    private volatile String fatal;
    /** Where a world that failed fast exits: the process's exit for a world of its own, nothing for an embedded one. */
    public volatile java.util.function.IntConsumer exit = status -> {};

    /** Whether the world failed fast. */
    public boolean failedFast() {
        return fatal != null;
    }

    /** The player whose admission is being published, for a test's fault hook. */
    Player admittingForTest() {
        return admitting;
    }

    /** {@code p}'s session refused by the store as another world's, as a store answer would, for a test on the game thread. */
    void loseSessionForTest(Player p) {
        sessionLost(p, false);
    }

    /** The players in the world list, for a test on the game thread ({@link #call}). */
    int onlineCountForTest() {
        return players.size();
    }

    /** The world's logins and saves, for a test on the game thread ({@link #call}). */
    Logins loginsForTest() {
        return logins;
    }

    /** The world's packet filter, for a test on the game thread ({@link #call}). */
    fastrsc.server.net.PacketFilter filterForTest() {
        return filter;
    }

    /** The hosted engine's hub this world is attached to, for a test. */
    fastrsc.server.net.EngineLinks engineLinksForTest() {
        return engineLinks;
    }

    /** The world's combat, for a test on the game thread ({@link #call}). */
    fastrsc.server.combat.Combat combatForTest() {
        return combat;
    }

    /** The world's friends and ignores, for a test on the game thread ({@link #call}). */
    fastrsc.server.player.Friends friendsForTest() {
        return playerTick.packets().friends();
    }

    /** The triggers the world's packets dispatch to, for a test on the game thread ({@link #call}). */
    fastrsc.server.action.Triggers triggersForTest() {
        return playerTick.packets().triggers();
    }

    /** How long the live ticks took on the game thread. */
    public fastrsc.server.tick.TickTimes tickTimes() {
        return tickTimes;
    }

    @Override
    public void close() {
        stop(true);
    }

    /** Stops without saving anyone, as a fenced world must (design §8): what it holds is no longer its to write. */
    public void halt() {
        stop(false);
    }

    /** {@code isShuttingDown}: the world's countdown has run out, so its host is to stop it (Server.java:320-329). */
    public boolean shuttingDown() {
        return countdown.shuttingDown();
    }

    /** {@code isRestarting}: the countdown that ran out was a restart's, so its host is to boot the world again. */
    public boolean restarting() {
        return countdown.restarting();
    }

    /**
     * {@code ::update}'s countdown on this world, called from outside a command (a stop of the JVM, an operator's tool):
     * its players shown "The server will be shutting down for updates in …" with {@code reason} after ": % %" when one is
     * given (Admins.java:891-920, Server.java:169-194), then the shutdown, after which the world's host stops it. Runs on
     * the game thread between ticks; false, and nothing started, while a countdown runs already or the world is stopping.
     */
    @CheckResult
    public boolean update(int seconds, String reason) throws TimeoutException {
        if (stopping) {
            return false;
        }
        String message = Countdown.updateMessage(seconds, reason);
        return call(() -> {
            if (countdown.timeUntilShutdown() >= 0) {
                return false;
            }
            log.line("Server update requested from outside the game: " + seconds + " s");
            countdown.shutdownWithMessage(seconds, message);
            return true;
        }, 60_000);
    }

    /**
     * {@code ::restart}'s countdown on this world (Server.java:1012-1042), called from outside a command: no message, the
     * system update shown, then the host boots the world again. False while a countdown runs already.
     */
    public boolean restart(int seconds) throws TimeoutException {
        if (stopping) {
            return false;
        }
        return call(() -> countdown.restart(seconds), 60_000);
    }

    /**
     * A stop of the JVM with {@code stop_countdown_seconds}: {@link #update} with no reason, unless a countdown runs
     * already, then a wait until it runs out. False, and no wait, without the setting or without live ticks to run the
     * countdown.
     */
    @CheckResult
    public boolean countDownToStop() {
        int seconds = settings.stopCountdownSeconds();
        if (seconds == 0 || liveTicks == null || stopping) {
            return false;
        }
        try {
            // False: a countdown runs already, which stops the world as this one would.
            var _ = update(seconds, "");
        } catch (TimeoutException | RuntimeException e) {
            log.line("could not start the stop's countdown: " + e);
            return false;
        }
        long deadline = System.nanoTime() + TimeUnit.SECONDS.toNanos(seconds + 60L);
        while (!countdown.shuttingDown() && !stopping && System.nanoTime() < deadline) {
            try {
                Thread.sleep(100);
            } catch (InterruptedException e) {
                Thread.currentThread().interrupt();
                break;
            }
        }
        return true;
    }

    private synchronized void stop(boolean save) {
        countdown.deregister();
        metrics.deregister();
        if (liveTicks != null) {
            liveTicks.stop();
        }
        if (loginPasses != null) {
            loginPasses.shutdownNow();
        }
        if (stopping) {
            return;
        }
        try {
            call(() -> {
                // Server.stop's unloadPlayers first (Server.java:590, World.java:432-437): everyone still in the world logs
                // out, its confirm written and its connection closed behind it.
                for (Player p : save ? byIndex() : List.<Player>of()) {
                    if (!p.logoutQueued) {
                        p.logoutEnd = countdown.restarting() ? LoginHistory.End.SERVER_RESTART
                                : LoginHistory.End.SERVER_STOP;
                        p.logoutDetail = null;
                        p.logoutMs = world.wallTime();
                        playerTick.logoutNow(p);
                        Session s = sessionOf.get(p);
                        if (s != null) {
                            s.connection.write(p.out.take());
                            s.connection.closeAfterWrites();
                        }
                        for (Player.Attached a : p.attached) {
                            a.session.connection.write(a.out.take());
                            a.session.connection.closeAfterWrites();
                        }
                    }
                }
                // The clans, the auction house's last pass, then the final save of everyone still online, as the
                // shutdown's forced unregisters save each (World.java:439-462).
                if (save) {
                    playerTick.packets().clans().shutdown();
                }
                if (save && market != null) {
                    // A world failing fast starts no auction house operation: one could write a player held unwritable.
                    if (fatal == null) {
                        market.process();
                    }
                    market.settleForStop(STOP_AUCTION_WAIT_MS);
                }
                List<Player> last = new ArrayList<>();
                if (save) {
                    last.addAll(byIndex());
                    // Those that left the world with their final save not yet answered: their rows as they left.
                    last.addAll(logins.departingPlayers());
                }
                logins.saveAtStop(last);
                for (Player p : byIndex()) {
                    endRecording(p);
                }
                stopping = true;
                return null;
            }, 60_000);
        } catch (TimeoutException | RuntimeException e) {
            stopping = true;
            gameThread.interrupt();
        }
        if (botTransport != null) {
            botTransport.close();
        }
        if (ownBotTransport != null) {
            ownBotTransport.close();
        }
        engine.close();
        if (ownEngineLinks != null) {
            ownEngineLinks.close();
        }
        transport.close();
        if (recordSessions) {
            fastrsc.server.net.Pcap.drain(10_000);
        }
        // Server.stop (Server.java:609-611): what the Discord service still holds sent once more.
        world.opsEvents.close();
        if (workers != null) {
            workers.shutdownNow();
        }
        if (world.inbound != null) {
            world.inbound.close();
        }
        world.gameLogs.close();
        world.loginHistory.close();
        if (mapFeed != null) {
            mapFeed.close();
        }
        if (ownTaps != null) {
            botTransport.transport().maps().untap(ownTaps);
            ownTaps.close();
        }
        if (worldFeed != null) {
            worldFeed.close();
        } else if (world.feed != null) {
            world.feed.close();
        }
        store.close();
        try {
            gameThread.join(10_000);
        } catch (InterruptedException e) {
            Thread.currentThread().interrupt();
        }
        if (save) {
            world.audit.close();
        } else {
            world.audit.halt();
        }
        playersPerIp.close();
        host.close();
        if (unwatch != null) {
            unwatch.run();
        }
        log.close();
    }
}
