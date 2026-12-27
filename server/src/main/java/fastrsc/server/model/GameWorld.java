package fastrsc.server.model;

import fastrsc.server.rng.Streams;
import fastrsc.world.WorldImage;
import fastrsc.world.config.ServerConfig;
import fastrsc.world.map.Landscape;
import fastrsc.world.map.WorldArea;
import fastrsc.world.spawn.ItemLoc;
import fastrsc.world.spawn.NpcLoc;
import fastrsc.world.spawn.SceneryLoc;
import fastrsc.world.spawn.SpawnChanges;
import fastrsc.world.spawn.SpawnTiles;
import fastrsc.world.spawn.StillSpawns;
import fastrsc.world.spawn.Wander2001;
import java.util.List;

/**
 * One world's state, owned by its game thread: the NPCs by index, the regions, the ground items, the
 * scenery ledger, the PID order and the streams. Built from a shared, read-only {@link WorldImage}.
 */
public final class GameWorld {

    /** {@code World}'s NPC list capacity ({@code World.java:126}). */
    public static final int NPC_CAPACITY = 4000;

    public final ServerConfig config;
    /** The world's skills, which an NPC keeps too. */
    public final fastrsc.server.login.SkillTable skills;
    public final WorldImage image;
    public final Landscape landscape;
    public final Streams streams;
    public final Npc[] npcs = new Npc[NPC_CAPACITY];
    public int npcCount;
    public final Regions regions = new Regions();
    /**
     * Per defined item id, as {@code itemVisibleFrom} reads its definition: whether it shows only to its owner, being
     * members-only on a free world or untradable.
     */
    public final boolean[] itemOwnerOnly;
    /**
     * Bumped before view updates are sent and before game logic runs between two of them: what a view generator encoded
     * for one viewer stands for the next while it does not move.
     */
    public int viewEpoch;
    public final GroundItems ground = new GroundItems();
    public final SceneryLedger scenery = new SceneryLedger();
    /** The world's collision, over the image's landscape. */
    public final Collision collision;
    /** Scenery and boundaries registered and unregistered after boot. */
    public final SceneryChanges sceneryChanges = new SceneryChanges(this);
    /** {@code HolidayDropEvent.isOccurring} (HolidayDropEvent.java:91-97), set by the content that makes the event. */
    public java.util.function.BooleanSupplier holidayDropOccurring = () -> false;
    /** {@code Mob.resetCombatEvent}, set by the server once combat exists. */
    public java.util.function.Consumer<Mob> resetCombat = m -> {};
    /** {@code Mob.tryResyncStatEvent} for an NPC, after {@code Skills.setLevel} of a stat but prayer and hits (Skills.java:114-117). */
    public java.util.function.Consumer<Npc> npcStatSet = n -> {};
    /** What an NPC registered after boot also needs: its stat restoration (Npc.java:140). */
    public java.util.function.Consumer<Npc> npcRegistered = n -> {};
    /** {@code Npc.getBehavior().retreat()} (NpcBehavior.java:328-330), set by the server once NPC AI exists. */
    public java.util.function.Consumer<Npc> npcRetreat = n -> {};
    /** {@code Npc.moveToAdjacentTile} (Npc.java:920-942), set by the server once NPC AI exists. */
    public java.util.function.Consumer<Npc> npcMoveToAdjacentTile = n -> {};
    /**
     * {@code PlayerService.savePlayerMaxSkill} (PlayerService.java:460-462): one skill's maximum written to the
     * store at once, as {@code Skills.setLevelTo} and {@code setExperience} do (Skills.java:132-151, :368-381).
     */
    public MaxSkillWrite saveMaxSkill = (p, skill, level) -> {};
    /** {@code PlayerService.savePlayerCache}'s write of the cache alone (PlayerService.java:440), set by the server. */
    public java.util.function.Consumer<fastrsc.server.model.player.Player> saveCache = p -> {
        throw new fastrsc.server.Unreachable("the server sets the cache write at boot; only a world alone in a test has none");
    };
    /**
     * The logins of a name here, by the name's hash: the changes to its socials this world reads before it joins
     * ({@link fastrsc.server.social.Keeping}). A deliberate deviation (design §2, D-socials-every-realm).
     */
    public final java.util.Map<Long, fastrsc.server.social.Keeping> keeping = new java.util.HashMap<>();
    /** How many sessions this world has numbered for the changes they make to their socials. */
    public long socialSessions;
    /**
     * The save passes so far: what a player changes before a pass is in that pass's row of it, what it changes after
     * is not.
     */
    public long savePass;
    /**
     * An item passed between the two players: their next saves commit together, at the next pass, so a world's death
     * leaves the hand-over done for both or for neither. A deliberate deviation (design §2, D-handovers-saved-together).
     */
    public java.util.function.BiConsumer<fastrsc.server.model.player.Player, fastrsc.server.model.player.Player> link = (a, b) -> {};

    /**
     * The world's audit log: what passed between characters, the saves, and where the world asks for it every container
     * change. It records only, a deliberate deviation (design §2, D-audit-log); the server opens the world's own.
     */
    public fastrsc.server.audit.AuditLog audit = new fastrsc.server.audit.AuditLog(this);

    /**
     * {@code g} left {@code from}'s pack, for {@code cause} as the audit log names it: whoever else takes it before
     * {@code from} is saved without it is linked to it.
     */
    public GroundItem left(GroundItem g, fastrsc.server.model.player.Player from, String cause) {
        g.from = from.source;
        g.leftAt = savePass;
        audit.side(from, fastrsc.server.audit.AuditLog.INVENTORY, g.id, g.noted, -(long) g.amount, cause, audit.number(g));
        return g;
    }

    /**
     * {@code taker} took {@code g}: linked to the player it left, unless that player is saved without it since or gone
     * with its final save answered. One out of the world whose final save is not yet answered ({@code departing}) is
     * linked too, so the take is stored no sooner than its final row. A player gone from the world is never the taker.
     */
    public void took(fastrsc.server.model.player.Player taker, GroundItem g) {
        GroundItem.Source source = g.from;
        fastrsc.server.model.player.Player from = source == null ? null : source.player();
        if (from != null && from != taker && (!from.removed || from.departing) && from.committedPass < g.leftAt) {
            link.accept(taker, from);
        }
        if (source != null) {
            long pair = audit.number(g);
            audit.side(taker, fastrsc.server.audit.AuditLog.INVENTORY, g.id, g.noted, g.amount, fastrsc.server.audit.AuditLog.TAKE, pair);
            if (from != taker) {
                handedOver(source.databaseId(), taker, g.id, g.noted, g.amount, fastrsc.server.audit.AuditLog.TAKE, pair);
            }
        }
    }

    /**
     * {@code taker} holds what the character {@code giver} gave: the store keeps a row of it with {@code taker}'s next
     * save, in that save's transaction, so the row is stored exactly when the gain is.
     * A deliberate deviation (design §2, D-handover-rows).
     */
    public void handedOver(long giver, fastrsc.server.model.player.Player taker, int item, boolean noted, long amount, String cause,
            long pair) {
        if (taker.handovers == null) {
            taker.handovers = new java.util.ArrayList<>(2);
        }
        taker.handovers.add(new fastrsc.server.persist.Handover(savePass, pair, giver, taker.databaseId, item, noted, amount, cause,
                System.currentTimeMillis()));
    }

    /** {@code giver} handed {@code taker} the item: both sides' lines in the audit log under {@code pair}, and the store's row. */
    public void passed(fastrsc.server.model.player.Player giver, fastrsc.server.model.player.Player taker, int item, boolean noted,
            long amount, String cause, long pair) {
        audit.side(giver, fastrsc.server.audit.AuditLog.INVENTORY, item, noted, -amount, cause, pair);
        audit.side(taker, fastrsc.server.audit.AuditLog.INVENTORY, item, noted, amount, cause, pair);
        handedOver(giver.databaseId, taker, item, noted, amount, cause, pair);
    }

    /** {@code Player.save()} of both players of a trade or a duel at its end, their saves committing together. */
    public java.util.function.BiConsumer<fastrsc.server.model.player.Player, fastrsc.server.model.player.Player> saveTogether = (a, b) -> {
        this.queueSave.accept(a);
        this.queueSave.accept(b);
    };
    /** {@code LoginExecutor.add(new PlayerSaveRequest(server, player, false))} (Player.java:2715), set by the server. */
    public java.util.function.Consumer<fastrsc.server.model.player.Player> queueSave = p -> {
        throw new fastrsc.server.Unreachable("the server sets the save at boot; only a world alone in a test has none");
    };
    /** {@code Server.getPacketFilter}, set by the server: the IP bans and mutes content's commands read. */
    public fastrsc.server.net.PacketFilter packetFilter;
    /** The login executor's bank PIN check and change (LoginExecutor.java:49-63), set by the server. */
    public fastrsc.server.login.BankPins bankPins;
    /** The security settings' requests: the login executor's, and the store's rows between ticks. */
    public fastrsc.server.login.Security security;

    /** A player's one skill maximum, written to the store off the game thread. */
    public interface MaxSkillWrite {
        void write(fastrsc.server.model.player.Player p, int skill, int level);
    }
    /** {@code Player.getClan().getClanTag()}, null for a player in no clan: the appearance update's tag (GameStateUpdater.java:1010-1016). */
    public java.util.function.Function<fastrsc.server.model.player.Player, String> clanTag = p -> null;
    /** {@code Social.messagePlayerTheyJustBecameEligibleForGlobalChat}, set by the server once its socials exist. */
    public java.util.function.Consumer<fastrsc.server.model.player.Player> globalChatEligible = p -> {};
    /**
     * {@code Player.logout}'s fishing trawler (Player.java:2726, :2741-2743): a player in a boat's game disconnected from
     * it. The game is content's, which sets this.
     */
    public java.util.function.Consumer<fastrsc.server.model.player.Player> fishingTrawlerLogout = p -> {};
    /**
     * Content's start, at a login, of the crossing the player's cache records it was saved part-way through, from the step
     * it reached; nothing in a world without content. A deliberate deviation (design §2, D-resumable-crossings).
     */
    public java.util.function.Consumer<fastrsc.server.model.player.Player> crossingAtLogin = p -> {};
    /** {@code tryResyncHitEvent} on a respawn (Npc.java:854). */
    public java.util.function.Consumer<Npc> npcRespawned = n -> {};

    /** Jagex's tick, 640 ms: a world whose durations are on it takes Jagex's NPC (U242) and ground-item (U239) respawn ticks. */
    public static final int JAGEX_TICK = 640;
    /** The enchanted crowns' rolls and charges, set by the packet handlers, which hold the carried items they shatter in. */
    public fastrsc.server.player.Crowns crowns;
    /** {@code Mob.runDropEvent(true)}: a player's drop that waited on its walk, run as the walk is reset (WalkingQueue.java:129-135). */
    public java.util.function.Consumer<fastrsc.server.model.player.Player> runDropEvent = p -> {};
    /** A rename's part beyond the store, set by the server: the socials of the players online here, and the account index. */
    public interface NameChange {
        void renamed(String formerName, String newName, String keptFormerName, boolean released);
    }

    public NameChange nameChanged = (formerName, newName, keptFormerName, released) -> {
        throw new fastrsc.server.Unreachable("the server sets the rename at boot; only a world alone in a test has none");
    };
    /** {@code Player.checkEquipment} (Player.java:1117-1171), content's: what the max levels no longer allow, taken off. */
    public java.util.function.Consumer<fastrsc.server.model.player.Player> checkEquipment = p -> {
        throw new fastrsc.server.Unreachable("content sets Player.checkEquipment at boot; only a world without content, in a test, has none");
    };
    /** How many scripts the player owns ({@code Player.getOwnedPlugins}, content's); none in a world without content. */
    public java.util.function.ToIntFunction<fastrsc.server.model.player.Player> ownedScripts = p -> 0;

    /**
     * The player freed, unless it owns more scripts than {@code callers}, the scripts the freeing belongs to: two scripts
     * can start in one tick, both past the busy test before either sets it, and the player stays busy until the other
     * ends, which frees it. A deliberate deviation (design §2, D-menu-cancel-keeps-busy).
     */
    public void free(fastrsc.server.model.player.Player p, int callers) {
        if (ownedScripts.applyAsInt(p) <= callers) {
            p.busy = false;
        }
    }

    /** Sleep and its word, set by the server: the sleep screen content's sleeping bag and beds open. */
    public fastrsc.server.player.Sleep sleep;
    /**
     * {@code Player.sendQuestComplete} (Player.java:2770-2782), which runs the quest's own reward: the
     * content's, set when it is on the class path.
     */
    public java.util.function.ObjIntConsumer<fastrsc.server.model.player.Player> questComplete = (p, quest) -> {
        throw new fastrsc.server.Unreachable("content sets the quest reward ::testreset \"done\" runs; only a world without content, in a test, has none");
    };
    /** {@code World.getMarket}: the auction house on a world with {@code spawn_auction_npcs}, else null (World.java:150). */
    public fastrsc.server.market.Market market;
    /** {@code Party.removePlayer} (Party.java:55-86), set by the server once its parties exist. */
    public java.util.function.BiConsumer<fastrsc.server.model.player.Party, String> removeFromParty = (party, username) -> {};
    /** {@code PartyInvite.accept} (PartyInvite.java:159-168), set by the server once its parties exist. */
    public java.util.function.Consumer<fastrsc.server.model.player.Party.Invite> acceptPartyInvite = invite -> {};
    /** {@code World.getPlayer(usernameHash)}: the player online by the hash, or null (World.java:270-272); set by the server. */
    public java.util.function.LongFunction<fastrsc.server.model.player.Player> onlinePlayer = hash -> null;
    /** The first player by server index with the hash, or null, as content's {@code World.getPlayer(usernameHash)} answers; set by the server. */
    public java.util.function.LongFunction<fastrsc.server.model.player.Player> firstOnlineByIndex = hash -> null;
    /**
     * Content's {@code Player.doSceneryMorphWalk} (Player.java:2970-2977), for a player morphed into scenery moving to the
     * packed tile: the scenery left behind put back, the morph's scenery on the tile.
     */
    public java.util.function.ObjIntConsumer<fastrsc.server.model.player.Player> sceneryMorphWalk = (p, tile) -> {};
    /** Content's {@code Player.resetSceneryMorph} (Player.java:4402-4405): the morph's scenery under the player taken back. */
    public java.util.function.Consumer<fastrsc.server.model.player.Player> sceneryMorphReset = p -> {};
    /** {@code Player.changeZone}'s plugin (Player.java:1974-1979): the trigger seam's {@code WINE_FERMENT}. */
    public java.util.function.Consumer<fastrsc.server.model.player.Player> changeZone = p -> {};
    /**
     * The player with that hash changed its friends, ignores, a privacy setting, its group or its chosen icon
     * ({@code Backbone.socialsChanged}).
     */
    public java.util.function.LongConsumer socialsChanged = hash -> {};
    /** A staff change for a player who is not on this world, for the world that holds it ({@code Backbone.staffElsewhere}). */
    public java.util.function.Consumer<fastrsc.server.social.StaffOrder> staffElsewhere = o -> {};
    /** The deployment's account by name ({@code Backbone.account}): its spelling, former name and group; null for none. */
    public java.util.function.Function<String, fastrsc.server.social.Backbone.Account> account = name -> null;
    /**
     * Whether the player of that hash is online on another world of the deployment, in any realm, as this world sees it:
     * the presence the backbone replicates, a tick boundary behind at most. False on a world on its own.
     */
    public java.util.function.LongPredicate onlineElsewhere = hash -> false;
    /** {@code PartyManager.getParties} (PartyManager.java:14-16, :33). */
    public final List<fastrsc.server.model.player.Party> parties = new java.util.ArrayList<>();
    /** {@code World.getShops}: the shop plugins' shops in their load order. */
    public final List<Shop> shops = new java.util.ArrayList<>();
    /** Who has said something lately, for the abuse report. */
    public final Snapshots snapshots = new Snapshots();
    public final PidOrder pid = new PidOrder();
    /**
     * {@code SHUFFLE_PID_ORDER}, {@code SHUFFLE_PID_ORDER_INTERVAL} and {@code PIDLESS_CATCHING} as they stand: fields of
     * upstream's config that its commands set in play (Event.java:222-232, :1416-1437; Admins.java:368-376), so content
     * hands over its own; the config's until then.
     */
    public java.util.function.BooleanSupplier shufflePidOrder;
    public java.util.function.IntSupplier shufflePidOrderInterval;
    public java.util.function.BooleanSupplier pidlessCatching;
    /**
     * More fields of upstream's config that staff commands set in play, each read where it is used, so a change holds
     * from the next read: {@code MAX_PLAYERS_PER_IP}, {@code GLOBAL_MESSAGE_COOLDOWN} and
     * {@code GLOBAL_MESSAGE_TOTAL_LEVEL_REQ} (Admins.java:367-403), {@code BABY_MODE_LEVEL_THRESHOLD} and
     * {@code SHOW_TUTORIAL_SKIP_OPTION} (Moderator.java:162-222). Content hands over its own; the config's until then.
     * {@code MAX_CONNECTIONS_PER_IP} and {@code MAX_CONNECTIONS_PER_SECOND} (Admins.java:405-427) are here for the packet
     * filter, which the server makes after content; the space filter is the word filter's.
     */
    public java.util.function.IntSupplier maxPlayersPerIp;
    /**
     * {@code public_clients_only}: an address not public, the 0.0.0.0 an operator-local session is recorded with, links
     * no characters (D-public-clients).
     */
    public boolean publicClientsOnly;
    public java.util.function.IntSupplier maxConnectionsPerIp;
    public java.util.function.IntSupplier maxConnectionsPerSecond;
    public java.util.function.IntSupplier globalMessageCooldown;
    public java.util.function.IntSupplier globalMessageTotalLevelReq;
    public java.util.function.IntSupplier babyModeLevelThreshold;
    public java.util.function.BooleanSupplier showTutorialSkipOption;
    /** {@code Server.submitSql}'s pool, set by the server once its store exists. */
    public fastrsc.server.SqlLane sql;
    /**
     * {@code World.unregisterPlayer} as content calls it (World.java:863-880): the logout at once of a player still in the
     * world and not yet logging out, set by the server.
     */
    public java.util.function.Consumer<fastrsc.server.model.player.Player> unregisterPlayer = p -> {
        throw new fastrsc.server.Unreachable("the server sets World.unregisterPlayer at boot; only a world alone in a test has none");
    };
    /** The characters as staff commands read them, offline ones included (design §7); the server's, else none. */
    public fastrsc.server.persist.StaffIndex staffIndex = new fastrsc.server.persist.StaffIndex(List.of());
    /** The staff rules ({@code staff_rules}), read from the store at boot; upstream's split until then. */
    public fastrsc.server.staff.StaffRules staffRules = fastrsc.server.staff.StaffRules.DEFAULT;
    /** The deployment's staff switches ({@code staff_command_*}, {@code staff_item_*}); every one on until the server sets them. */
    public fastrsc.server.staff.StaffCommands staffSwitches = fastrsc.server.staff.StaffCommands.ALL_ON;
    /** The game log rows' writer (upstream's {@code MySqlGameLogger}); the server's, else one that keeps nothing. */
    public fastrsc.server.persist.GameLogWriter gameLogs = fastrsc.server.persist.GameLogWriter.none();
    /** The login history (sessions and refused logins), for staff alone; set by the server. */
    public fastrsc.server.persist.LoginHistory loginHistory = fastrsc.server.persist.LoginHistory.none();
    /** How long the last live tick took on the game thread, for {@code ::serverstats}. */
    public long lastTickNanos;
    /** The world's certificate's TLS context, set by the server when its conf names both files; null when it does not. */
    public fastrsc.server.net.Tls tls;
    /** The system update's countdown and the daily shutdown; the server's, else one over no players. */
    public fastrsc.server.Countdown countdown = new fastrsc.server.Countdown(this, List::of, Runnable::run);
    /** What a refusal of the port ({@link fastrsc.server.NotBuilt}) does here, set by the server from {@code not_built}; a world on its own in a test stops. */
    public fastrsc.server.NotBuilt notBuilt = fastrsc.server.NotBuilt.STOPPING;
    /** A live world's inbound log ({@link fastrsc.server.ops.InboundLog}); null for none. */
    public fastrsc.server.ops.InboundLog inbound;
    /** Tick events, upstream's {@code GameEventHandler}: the world's in the event phase, a player's in its tick. */
    public final fastrsc.server.event.EventStore events = new fastrsc.server.event.EventStore(line -> {
        this.metrics.engineException();
        log(line);
    }, () -> notBuilt);
    /** Where the world's operator events go: {@link fastrsc.server.ops.DiscordWebhooks} where the conf wants them. */
    public fastrsc.server.ops.EventSink opsEvents = fastrsc.server.ops.EventSink.NONE;
    /** The world feed's recorder, on the game thread; null for a world without a feed (Settings#worldFeed). */
    public fastrsc.server.feed.FeedRecorder feed;
    /** What the metrics endpoint shows of the world; its server's once booted. */
    public fastrsc.server.ops.WorldMetrics metrics = new fastrsc.server.ops.WorldMetrics(0, "world", "");
    /** The wall clock at tick 0 in lockstep or with a set clock origin (reference Server.java:1575-1577). */
    public final long clockOrigin;
    /**
     * The world's game clock and wall clock ({@link #gameTime}, {@link #wallTime}): both stepped until the server puts a
     * live world's wall clock on the host's at its boot.
     */
    public fastrsc.server.tick.GameClock clock;
    /** {@code Server.serverStartedTime} (Server.java:574): the boot's {@code System.nanoTime}, for a live world's uptime. */
    public final long startedNanos = System.nanoTime();

    /**
     * A game log row stamped now, as upstream's query stamps itself as it is made (Query.java:10-13), by and about the
     * players given (null for none), whose characters' ids it carries.
     */
    public void gameLog(fastrsc.server.persist.GameLogRow.Table table, fastrsc.server.model.player.Player actor,
            fastrsc.server.model.player.Player target, Object... values) {
        gameLogs.add(fastrsc.server.persist.GameLogRow.of(table, wallTime() / 1000, actor == null ? 0 : actor.databaseId,
                target == null ? 0 : target.databaseId, values));
    }

    /** The player online here by the name, or null: a typed name's character, for a game log row. */
    public fastrsc.server.model.player.Player onlineByName(String name) {
        return name == null || name.isEmpty() ? null : onlinePlayer.apply(fastrsc.server.login.Logins.usernameToHash(name));
    }
    public final int gameTick;
    /** The tick length game-time durations keep their tick count at (reference {@code ServerConfiguration.java:41-60}). */
    public final int durationTick;
    private long tick;
    /** The ticks the live driver skipped, which never ran. */
    private long skipped;
    /** The good, bad and alert words, set by the server from its data root; none until then. */
    public fastrsc.server.player.WordFilter wordFilter;

    private static boolean[] itemOwnerOnly(java.util.List<fastrsc.world.defs.ItemDef> items, boolean memberWorld) {
        boolean[] out = new boolean[items.size()];
        for (int id = 0; id < out.length; id++) {
            fastrsc.world.defs.ItemDef def = items.get(id);
            out[id] = def.isMembersOnly() && !memberWorld || def.isUntradable();
        }
        return out;
    }

    public GameWorld(ServerConfig config, WorldImage image, Streams streams, long clockOrigin, int durationTick) {
        this.config = config;
        this.uncappedExperience = fastrsc.server.player.Xp.uncapped(config);
        this.wordFilter = new fastrsc.server.player.WordFilter(java.nio.file.Path.of(""), config, line -> {}, e -> opsEvents.accept(e));
        this.skills = fastrsc.server.login.SkillTable.of(config);
        this.image = image;
        this.itemOwnerOnly = itemOwnerOnly(image.definitions().items(), config.game().memberWorld());
        this.landscape = image.landscape();
        this.collision = new Collision(landscape);
        this.streams = streams;
        this.clockOrigin = clockOrigin;
        this.gameTick = config.game().gameTick();
        this.clock = fastrsc.server.tick.GameClock.stepped(clockOrigin, gameTick, this::tick);
        this.durationTick = durationTick;
        boolean shuffle = config.game().shufflePidOrder();
        int interval = config.game().shufflePidOrderInterval();
        boolean pidless = config.game().pidlessCatching();
        this.shufflePidOrder = () -> shuffle;
        this.shufflePidOrderInterval = () -> interval;
        this.pidlessCatching = () -> pidless;
        this.maxPlayersPerIp = config.game()::maxPlayersPerIp;
        this.maxConnectionsPerIp = config.game()::maxConnectionsPerIp;
        this.maxConnectionsPerSecond = config.game()::maxConnectionsPerSecond;
        this.globalMessageCooldown = config.game()::globalMessageCooldown;
        this.globalMessageTotalLevelReq = config.game()::globalMessageTotalLevelReq;
        this.babyModeLevelThreshold = config.game()::babyModeLevelThreshold;
        this.showTutorialSkipOption = config.custom()::showTutorialSkipOption;
    }

    /**
     * The world as {@code Server.start} leaves it, in its order (reference {@code Server.java:479-514}):
     * the first PID order, then the spawns. The scenery and ground items stand as the population left
     * them; each NPC is placed at its start tile, in index order.
     */
    public void populate() {
        pid.init(streams);
        sceneryChanges.boot(image.spawns().scenery());
        List<NpcLoc> spawns = image.spawns().npcs();
        for (int i = 0; i < spawns.size(); i++) {
            NpcLoc spawn = spawns.get(i);
            // A spawn whose type is not Jagex's keeps its index as Jagex's type on Jagex's tile; one Jagex's lacked keeps
            // its index and never enters the world, as a dead NPC whose respawn never comes,
            // a deliberate deviation (design §2, U249).
            NpcLoc typed = SpawnChanges.retype(spawn);
            // A spawn whose start is not Jagex's spawn tile starts, and respawns, on Jagex's, its box moved with it,
            // a deliberate deviation (design §2, U248).
            NpcLoc moved = SpawnTiles.move(typed);
            NpcLoc loc;
            if (StillSpawns.still(spawn)) {
                // A spawn whose NPC Jagex's recordings show never stepping stands on its start, its box that tile alone,
                // a deliberate deviation (design §2, U245).
                loc = StillSpawns.pin(moved);
            } else {
                // A spawn on the tile of a 2001 spawn of its type roams Jagex's square of its type's radius, as does a
                // spawn of a 2001 type off such a tile, around its own start, as the recordings show,
                // a deliberate deviation (design §2, U241, U247); a spawn of a
                // type 2001 lacked whose NPCs keep a hard-edged range in the recordings roams its start plus or minus
                // the radius that range fits, a deliberate deviation (design §2, U250).
                loc = Wander2001.box(moved);
            }
            Npc n = new Npc(i, loc, image.definitions().npc(loc.id()), skills.minLevels());
            n.wander2001 = !StillSpawns.still(spawn) && loc != moved;
            npcs[i] = n;
            if (SpawnChanges.none(spawn)) {
                n.killed = true;
                n.removed = true;
                n.respawning = true;
                continue;
            }
            regions.moved(n);
        }
        // Jagex's spawns the data lacks, after every one of the data's so that no index moves,
        // a deliberate deviation (design §2, U249).
        List<NpcLoc> added = SpawnChanges.added();
        for (int k = 0; k < added.size(); k++) {
            NpcLoc loc = Wander2001.box(added.get(k));
            Npc n = new Npc(spawns.size() + k, loc, image.definitions().npc(loc.id()), skills.minLevels());
            n.wander2001 = loc != added.get(k);
            npcs[spawns.size() + k] = n;
            regions.moved(n);
        }
        npcCount = spawns.size() + added.size();
        for (ItemLoc item : image.spawns().groundItems()) {
            spawnItem(item);
        }
    }

    /** {@code new GroundItem(world, loc)} (GroundItem.java:76-82): no owner, no removal event (World.java:645-650). */
    private void spawnItem(ItemLoc loc) {
        GroundItem g = new GroundItem(loc.id(), loc.amount(), false, 0, gameTime(), loc.x(), loc.y(), loc);
        ground.add(g);
        regions.add(g);
    }

    /**
     * {@code World.getNpc(id, minX, maxX, minY, maxY)} (World.java:212-221): the first NPC by index (EntityList.java:101-107)
     * of that id within the box, not removed and not respawning, or null. A box within the world and over at most four
     * regions is answered from their lists: a registered NPC that is not removed stands in its tile's region, every move
     * going through {@link Regions#moved}, and the regions may also hold an NPC made and never registered, which the
     * index's slot tells apart.
     */
    public Npc firstNpc(int id, int minX, int maxX, int minY, int maxY) {
        if (minX >= 0 && minY >= 0 && maxX < fastrsc.world.map.WorldArea.WIDTH && maxY < fastrsc.world.map.WorldArea.HEIGHT
                && minX <= maxX && minY <= maxY) {
            int size = fastrsc.world.map.WorldArea.REGION_SIZE;
            int rx0 = minX / size;
            int rx1 = maxX / size;
            int ry0 = minY / size;
            int ry1 = maxY / size;
            if ((rx1 - rx0 + 1) * (ry1 - ry0 + 1) <= 4) {
                Npc first = null;
                for (int rx = rx0; rx <= rx1; rx++) {
                    for (int ry = ry0; ry <= ry1; ry++) {
                        for (Npc n = regions.firstNpc(Regions.regionAt(rx, ry)); n != null; n = n.regionNext) {
                            if (n.id == id && n.x >= minX && n.x <= maxX && n.y >= minY && n.y <= maxY && !n.removed && !n.respawning
                                    && n.index >= 0 && n.index < npcCount && npcs[n.index] == n && (first == null || n.index < first.index)) {
                                first = n;
                            }
                        }
                    }
                }
                if (checkNpcLookups && first != scanNpc(id, minX, maxX, minY, maxY)) {
                    throw new IllegalStateException("the regions' first NPC " + id + " in " + minX + ".." + maxX + ", " + minY + ".." + maxY
                            + " is " + first + ", the scan's " + scanNpc(id, minX, maxX, minY, maxY));
                }
                return first;
            }
        }
        return scanNpc(id, minX, maxX, minY, maxY);
    }

    /** Under the test capability, each {@link #firstNpc} from the regions is checked against the scan of every NPC. */
    public boolean checkNpcLookups;

    private Npc scanNpc(int id, int minX, int maxX, int minY, int maxY) {
        for (int i = 0; i < npcCount; i++) {
            Npc n = npcs[i];
            if (n != null && n.id == id && n.x >= minX && n.x <= maxX && n.y >= minY && n.y <= maxY && !n.removed && !n.respawning) {
                return n;
            }
        }
        return null;
    }

    /**
     * Upstream's {@code World.unregisterNpc}: out of the list and its region, removed (World.java:853-858). The
     * list's {@code remove} sets its index to -1 (EntityList.java:116-120), which whatever still holds it reads:
     * the player it was fighting, as its opponent, until the "Remove Combat Event" clears that.
     */
    public void unregisterNpc(Npc n) {
        regions.remove(n);
        n.removed = true;
        npcs[n.index] = null;
        n.index = -1;
    }

    /** Each NPC waiting to respawn, by its "Respawn NPC" event. */
    private final java.util.IdentityHashMap<Npc, fastrsc.server.event.GameEvent> respawns = new java.util.IdentityHashMap<>();

    /** The ticks before {@code n}'s "Respawn NPC" event runs; -1 for an NPC not waiting to respawn. */
    public long respawnTicks(Npc n) {
        fastrsc.server.event.GameEvent e = respawns.get(n);
        return e == null ? -1 : e.ticksBeforeRun();
    }

    /** {@code n}'s "Respawn NPC" event run now, out of its turn, and stopped; false for an NPC not waiting to respawn. */
    public boolean respawnNow(Npc n) {
        fastrsc.server.event.GameEvent e = respawns.get(n);
        if (e == null) {
            return false;
        }
        e.stop();
        respawn(n);
        return true;
    }

    /**
     * {@code Npc.remove} (Npc.java:817-863): killed, its combat ended on an event, then either out of its
     * region until the "Respawn NPC" event puts it back at its start, or unregistered at its next turn in
     * the NPC phase. A second call on a respawning NPC finds it removed and schedules nothing more.
     */
    public void removeNpc(Npc n) {
        n.killed = true;
        if (config.game().basedConfigData() > 18) {
            // "Remove Combat Event": the combat reset on the next event pass (Npc.java:825-833).
            events.add(new fastrsc.server.event.WorldEvent("Remove Combat Event", 0, () -> resetCombat.accept(n)));
        } else {
            resetCombat.accept(n);
        }
        n.lastOpponent = null;
        if (!n.removed && n.shouldRespawn && n.def.respawnTime() > 0) {
            regions.remove(n);
            n.removed = true;
            n.respawning = true;
            long ms = scaledGameMs((long) (n.def.respawnTime() * config.game().npcRespawnMultiplier() * 1000));
            // A DelayedEvent's milliseconds, as ticks rounded up (DelayedEvent.java:15-17).
            long ticks = (int) Math.ceil((double) ms / (double) gameTick);
            // On a world at Jagex's tick a type the recordings give Jagex's ticks stays away that many, cut by the world's
            // players at the kill, then npc_respawn_multiplier of that rounded down, at least a tick,
            // a deliberate deviation (design §2, U242). The event's ticks are the ticks from the removal's update to the
            // return's.
            int jagex = durationTick == JAGEX_TICK ? fastrsc.server.npc.JagexRespawns.base(n.id, n.def.respawnTime()) : -1;
            if (jagex > 0) {
                int cut = fastrsc.server.npc.JagexRespawns.byPopulation(jagex, playerCount.getAsInt(), respawnPopulation);
                ticks = Math.max(1, (long) (cut * config.game().npcRespawnMultiplier()));
            }
            fastrsc.server.event.WorldEvent back = new fastrsc.server.event.WorldEvent("Respawn NPC", ticks, () -> respawn(n));
            respawns.put(n, back);
            events.add(back);
        } else if (!n.shouldRespawn) {
            n.unregistering = true;
        }
    }

    /**
     * The "Respawn NPC" event (Npc.java:840-860): back in the world at its start tile as a teleport,
     * facing north, its combat timer four ticks back so an aggressive NPC waits a tick, its stats full and
     * its damagers forgotten. It goes back into the region it died in first, which the teleport leaves, so
     * it ends last in its start region.
     */
    private void respawn(Npc n) {
        respawns.remove(n);
        n.killed = false;
        n.removed = false;
        n.x = n.loc.startX();
        n.y = n.loc.startY();
        n.teleporting = true;
        regions.moved(n);
        n.face(n.loc.startX(), n.loc.startY() - 1);
        n.combatTimer = gameTime() - gameTick * 4L;
        n.respawning = false;
        // Skills.normalize over every skill (Npc.java:852, Skills.java:356-366): one the definition does not set falls to 0.
        System.arraycopy(n.maxLevel, 0, n.level, 0, n.level.length);
        npcRespawned.accept(n);
        n.mageDamagers.clear();
        n.rangeDamagers.clear();
        n.combatDamagers.clear();
    }

    /**
     * {@code new GroundItem(...)} then {@code World.registerItem} (GroundItem.java:56-74, :96-101;
     * World.java:641-658): the item lies in its region from its making, unless {@code restrict_item_id}
     * keeps it out, and is taken away after {@code removalTicks}: a {@code SingleEvent} of that many
     * GAME_TICKs, 200 by default, 300 for a player's drop (DropObject.java:86). A Transfer Ironman's item
     * is marked so.
     */
    public GroundItem dropItem(int id, int amount, boolean noted, fastrsc.server.model.player.Player owner, int x, int y,
            boolean npcDrop, long removalTicks) {
        GroundItem g = placeItem(id, amount, noted, owner, x, y);
        g.npcDrop = npcDrop;
        registerItem(g, removalTicks);
        return g;
    }

    /**
     * {@code new GroundItem(world, id, x, y, amount, owner, noted)} alone (GroundItem.java:56-74, :96-101):
     * in its region from its making unless {@code restrict_item_id} keeps it out, a Transfer Ironman's marked.
     */
    public GroundItem placeItem(int id, int amount, boolean noted, fastrsc.server.model.player.Player owner, int x, int y) {
        GroundItem g = new GroundItem(id, amount, noted, owner == null ? 0 : owner.usernameHash, gameTime(), x, y, null);
        g.transferIronman = owner != null && owner.ironMan == 4;
        if (restrictAllows(id)) {
            ground.add(g);
            regions.add(g);
        }
        return g;
    }

    /**
     * {@code new GroundItem(world, loc)} made after boot (GroundItem.java:76-82): nobody's, in its region from its making
     * unless {@code restrict_item_id} keeps it out (:96-101). Taken, it respawns as the boot's spawns do.
     */
    public GroundItem placeSpawn(ItemLoc loc) {
        GroundItem g = new GroundItem(loc.id(), loc.amount(), false, 0, gameTime(), loc.x(), loc.y(), loc);
        if (restrictAllows(loc.id())) {
            ground.add(g);
            regions.add(g);
        }
        return g;
    }

    /** {@code World.registerItem(i, delay)} for a drop (World.java:645-658): a {@code SingleEvent} takes it away. */
    public void registerItem(GroundItem g, long removalTicks) {
        events.add(new fastrsc.server.event.WorldEvent("Register Item", removalTicks, () -> unregisterItem(g)));
    }

    /**
     * {@code World.unregisterItem}, {@code GroundItem.remove} (GroundItem.java:132-145): a world spawn taken
     * the first time comes back as a new item after its respawn time, in seconds of wall time, which no
     * tick length scales.
     */
    public void unregisterItem(GroundItem g) {
        if (!restrictAllows(g.id)) {
            return;
        }
        if (!g.removed) {
            ItemLoc loc = g.loc;
            if (loc != null && loc.respawnTime() > 0) {
                events.add(new fastrsc.server.event.WorldEvent("Respawn Ground Item", itemRespawnTicks(loc), () -> spawnItem(loc)));
            }
            ground.remove(g);
            regions.remove(g);
        }
        g.removed = true;
    }

    /** {@code respawn_population} (Settings), the server's, ground items' (U239) and NPCs' (U242); the default with no server. */
    public int respawnPopulation = fastrsc.server.Settings.JAGEX_RESPAWN_POPULATION;
    /** {@code item_respawn_percent} (Settings), set by the server. */
    public int itemRespawnPercent = 100;
    /** No {@code want_experience_cap}: how its players' experience is held ({@code Xp.uncapped}). */
    public final boolean uncappedExperience;
    /** The players in the world's list ({@code World.getPlayers}), set by the server; none until then. */
    public java.util.function.IntSupplier playerCount = () -> 0;

    /**
     * The ticks a taken world spawn stays gone, from the tick it is gone to the tick it shows again. On a world whose
     * durations are on Jagex's 640 ms tick, a spawn of Jagex's 2001 map stays gone its class in fifths of a tick, cut by
     * the world's players at the take, class × (N − players) / (5 × N) rounded down once, the players counted up to N / 2,
     * N the world's respawn_population, a deliberate deviation (design §2, U239). Every other spawn and world keeps the
     * GroundItems.json seconds as a DelayedEvent's ms, rounded up to whole ticks (GroundItem.java:135-136,
     * DelayedEvent.java:15-17). Either is then item_respawn_percent of itself, rounded down, the 2001 class's at least a tick.
     */
    long itemRespawnTicks(ItemLoc loc) {
        Integer raw = durationTick == JAGEX_TICK ? JAGEX_ITEM_RESPAWNS.get(spawnKey(loc.x(), loc.y(), loc.id())) : null;
        if (raw != null) {
            int n = respawnPopulation;
            long ticks = n == 0 ? raw / 5 : (long) raw * (n - Math.min(playerCount.getAsInt(), n / 2)) / (5L * n);
            return Math.max(1, ticks * itemRespawnPercent / 100);
        }
        return (long) Math.ceil(loc.respawnTime() * 1000.0 * itemRespawnPercent / 100 / gameTick);
    }

    private static long spawnKey(int x, int y, int id) {
        return ((long) x << 40) | ((long) y << 20) | id;
    }

    /** Each 2001 spawn's class by its tile and item (jagex-ground-item-respawns.tsv beside this class). */
    private static final java.util.Map<Long, Integer> JAGEX_ITEM_RESPAWNS = jagexItemRespawns();

    private static java.util.Map<Long, Integer> jagexItemRespawns() {
        java.util.Map<Long, Integer> m = new java.util.HashMap<>();
        try (var in = GameWorld.class.getResourceAsStream("jagex-ground-item-respawns.tsv")) {
            for (String line : new String(in.readAllBytes(), java.nio.charset.StandardCharsets.UTF_8).split("\n")) {
                if (line.isBlank() || line.startsWith("#")) {
                    continue;
                }
                String[] c = line.split("\t");
                m.put(spawnKey(Integer.parseInt(c[0]), Integer.parseInt(c[1]), Integer.parseInt(c[2])), Integer.parseInt(c[3]));
            }
        } catch (java.io.IOException e) {
            throw new java.io.UncheckedIOException(e);
        }
        return java.util.Map.copyOf(m);
    }

    /** {@code restrict_item_id}: a non-negative value keeps items above it out of the world (GroundItem.java:96-101). */
    private boolean restrictAllows(int id) {
        int restrict = config.game().restrictItemId();
        return restrict <= -1 || id <= restrict;
    }

    /**
     * {@code new Npc(world, loc)} (Npc.java:108-141): placed as a teleport, its stats from the definition, out
     * of the world's list until {@link #addNpc}. Its index is {@code Entity.index}'s default, 0 (Entity.java:20),
     * and it is already in its region ({@code setLocation} through {@code updateRegion}, Npc.java:129,
     * Entity.java:127-130, :42-52): one never registered stays there, and every view in range shows it, teleporting
     * (no tick's cleanup reaches it, GameStateUpdater.java:1285-1291), so it is sent as removed and added again each
     * tick (:210-224, :236-270).
     */
    public Npc newNpc(NpcLoc loc) {
        Npc n = new Npc(0, loc, image.definitions().npc(loc.id()), skills.minLevels());
        regions.moved(n);
        return n;
    }

    /** {@code new Npc(world, loc)} then {@code World.registerNpc}. */
    public Npc registerNpc(NpcLoc loc) {
        return addNpc(newNpc(loc));
    }

    /**
     * {@code World.registerNpc} (World.java:660-670): the lowest free index ({@code EntityList.add}). Its region is
     * the one its construction put it in.
     */
    public Npc addNpc(Npc n) {
        int index = 0;
        while (index < NPC_CAPACITY && npcs[index] != null) {
            index++;
        }
        if (index == NPC_CAPACITY) {
            throw new IllegalStateException("Attempt to add entity would exceed capacity of " + NPC_CAPACITY);
        }
        n.index = index;
        npcs[index] = n;
        npcCount = Math.max(npcCount, index + 1);
        if (n.region() < 0 && !n.removed) {
            regions.moved(n);
        }
        npcRegistered.accept(n);
        return n;
    }

    /**
     * A shop plugin's shop as {@code PluginHandler.initPlugins} loads it (PluginHandler.java:108-113): into the
     * world's list, and its {@code ShopRestockEvent}, a {@code DelayedEvent} of the shop's respawn rate in
     * milliseconds, rounded up to ticks, that restocks it every time it runs.
     */
    public void registerShop(Shop shop) {
        shops.add(shop);
        if (shop.onCycle()) {
            // A deliberate deviation (design §2, U243): no event; the world's shop cycle restocks it.
            cycledShops.add(shop);
            return;
        }
        long ticks = (int) Math.ceil((double) shop.respawnRate / (double) gameTick);
        events.add(new fastrsc.server.event.GameEvent(null, "Shop Restock Event", fastrsc.server.event.GameEvent.Dedup.ALLOW_MULTIPLE,
                ticks) {
            @Override
            protected void run() {
                shop.restock();
            }
        });
    }

    /** The shops on Jagex's cycle, in their registration order. */
    private final List<Shop> cycledShops = new java.util.ArrayList<>();

    /**
     * Jagex's world-wide shop cycle, a deliberate deviation (design §2, U243): on every {@link Shop#CYCLE_TICKS}th tick
     * that runs, each shop on it takes that cycle, after the players' own actions, so a purchase in the tick is seen by
     * the cycle that follows it in the same tick, as the recordings show. A tick the live driver skips is not counted, so
     * no cycle is lost: each later one comes as many ticks later. A world that never skips, as in lockstep, takes cycle
     * tick / {@link Shop#CYCLE_TICKS} on every tick a whole number of them.
     */
    public void shopCycle() {
        long ran = ticksRun();
        if (ran % Shop.CYCLE_TICKS != 0) {
            return;
        }
        long n = ran / Shop.CYCLE_TICKS;
        for (Shop s : cycledShops) {
            s.cycle(n);
        }
    }

    /** Whether a player stands on the tile, as an NPC's path sees it ({@code Region.getPlayer}). */
    public boolean playerAt(int x, int y) {
        return regions.playerAt(x, y) != null;
    }

    public void log(String line) {
        System.err.println((fastrsc.server.ops.Journal.ON ? fastrsc.server.ops.Journal.level(line).prefix() : "") + "["
                + config.game().serverName() + "] tick " + tick + ": " + line);
    }

    public long tick() {
        return tick;
    }

    public void advanceTick() {
        tick++;
    }

    /** The live driver's skip: the tick count past ticks that never run, and the game time with it. */
    public void skipTicks(long ticks) {
        tick += ticks;
        skipped += ticks;
    }

    /** The ticks that have run: the tick count less the ticks skipped. */
    public long ticksRun() {
        return tick - skipped;
    }

    /**
     * {@code Player.calculateQuestPoints} (Player.java:1401-1410): the points of the world's quests the player has
     * completed, set as its quest points as they are returned.
     */
    public int calculateQuestPoints(fastrsc.server.model.player.Player p) {
        int qps = questPoints(p.quests);
        p.questPoints = qps;
        return qps;
    }

    /** The points of the world's quests that {@code stages}, by quest id, has completed: a stage below 0. */
    public int questPoints(java.util.Map<Integer, Integer> stages) {
        int qps = 0;
        for (fastrsc.world.quests.Quest q : image.quests().quests()) {
            if (stages.getOrDefault(q.id(), 0) < 0) {
                qps += q.questPoints();
            }
        }
        return qps;
    }

    /**
     * The game time, for time elapsed within this world: a tick's length a tick from {@code GameClock.GAME_EPOCH}
     * (reference Server.java:1481-1485 under lockstep).
     */
    public long gameTime() {
        return clock.game();
    }

    /** The wall time, epoch ms, for what time it is and for every time stored, sent, or read after a session ends. */
    public long wallTime() {
        return clock.wall();
    }

    /** A duration in game ms, as many ticks long as at {@link #durationTick} (reference {@code ServerConfiguration.java:58-60}). */
    public long scaledGameMs(long ms) {
        return ms * gameTick / durationTick;
    }

    /**
     * {@code ::reloadworld}'s {@code WorldLoader.loadWorld} (Admins.java:263-265), built with its collision kept, a
     * deliberate deviation (design §2, U120): every tile back to {@code mapOnly}, the map's, then every scenery and boundary in the world
     * writing its collision as its registration does (World.java:498-582). No player or NPC is moved.
     */
    public void reloadLandscape(fastrsc.world.map.Landscape mapOnly) {
        collision.rebase(mapOnly);
        sceneryChanges.collideAll();
    }

    /** {@code TileValue.traversalMask}; a tile outside the world is upstream's null tile. */
    public int traversalMask(int x, int y) {
        if (!WorldArea.withinWorld(x, y)) {
            throw new OutsideWorld(x, y);
        }
        return collision.traversalMask(x, y);
    }

    /** {@code RegionManager.getTile} returned null, and upstream dereferenced it. */
    public static final class OutsideWorld extends RuntimeException {
        private static final long serialVersionUID = 1L;

        public OutsideWorld(int x, int y) {
            super("no tile at " + x + "," + y, null, false, false);
        }
    }
}
