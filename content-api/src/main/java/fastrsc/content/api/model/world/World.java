package fastrsc.content.api.model.world;

import fastrsc.content.api.Server;
import fastrsc.server.action.Content;
import fastrsc.server.model.GameWorld;
import fastrsc.content.api.model.entity.player.Player;
import java.util.ArrayList;
import java.util.List;
import fastrsc.content.api.constants.NpcDrops;
import fastrsc.content.api.content.clan.ClanManager;
import fastrsc.content.api.content.minigame.combatodyssey.CombatOdysseyData;
import fastrsc.content.api.external.GameObjectLoc;
import fastrsc.world.spawn.SceneryLoc;
import fastrsc.content.api.io.WorldLoader;
import fastrsc.content.api.model.GlobalMessage;
import fastrsc.content.api.model.Point;
import fastrsc.content.api.model.container.Item;
import fastrsc.content.api.model.entity.GameObject;
import fastrsc.content.api.model.entity.GroundItem;
import fastrsc.content.api.model.entity.npc.Npc;
import fastrsc.content.api.model.snapshot.Snapshot;
import fastrsc.content.api.model.world.region.TileValue;
import fastrsc.content.api.plugins.QuestInterface;
import fastrsc.content.runtime.Script;
import java.time.LocalDate;
import fastrsc.content.api.content.market.Market;
import fastrsc.content.api.util.rsc.MessageType;
import fastrsc.content.api.content.minigame.fishingtrawler.FishingTrawler;
import fastrsc.content.api.model.world.region.RegionManager;

/**
 * Upstream's {@code World} (model/world/World.java), as content reaches it: a view over the engine's
 * world and its handlers. Time is two clocks, the game time for time elapsed within the world and the wall time for
 * what time it is (design §2, {@code GameClock}).
 */
public final class World {

    private final Server server;
    private final Content.Engine engine;

    public World(Server server, Content.Engine engine) {
        this.server = server;
        this.engine = engine;
        engine.world().audit.running = () -> {
            fastrsc.content.runtime.Script s = fastrsc.content.runtime.Script.running();
            return s == null ? null : s.name();
        };
    }

    public Server getServer() {
        return server;
    }

    /** The engine's world. */
    public GameWorld engine() {
        return engine.world();
    }

    private fastrsc.server.player.Experience experience;

    /** The engine's experience awards ({@code Player.incExp}), which hold nothing between calls. */
    public fastrsc.server.player.Experience experience() {
        if (experience == null) {
            experience = new fastrsc.server.player.Experience(engine.world());
        }
        return experience;
    }

    private fastrsc.content.api.util.rsc.CaptchaGenerator sleepwords;

    /** This world's prerendered sleep words, as content's {@code CaptchaGenerator} reads them. */
    public fastrsc.content.api.util.rsc.CaptchaGenerator sleepwords() {
        if (sleepwords == null) {
            sleepwords = new fastrsc.content.api.util.rsc.CaptchaGenerator(engine.world().sleep.captcha());
        }
        return sleepwords;
    }

    private final fastrsc.content.api.model.container.Item.Ids itemIds = new fastrsc.content.api.model.container.Item.Ids();

    /** This world's item ids ({@code Item.getItemId}). */
    public fastrsc.content.api.model.container.Item.Ids itemIds() {
        return itemIds;
    }

    private fastrsc.server.action.Triggers triggers;

    /** The plugin registry, through which content dispatches as {@code PluginHandler.handlePlugin} does. */
    public fastrsc.server.action.Triggers triggers() {
        return triggers;
    }

    public void triggers(fastrsc.server.action.Triggers triggers) {
        this.triggers = triggers;
    }

    /** The engine's handlers, which the views delegate to. */
    public Content.Engine handlers() {
        return engine;
    }

    public void log(String line) {
        engine.world().log(line);
    }

    /** The engine's game time, for time elapsed within this world (reference World.now, Server.java:1481-1485). */
    public long gameTime() {
        return engine.world().gameTime();
    }

    /** The engine's wall time, for what time it is and every time stored or read after a session. */
    public long wallTime() {
        return engine.world().wallTime();
    }

    /** The content view of an engine player, one per player object. */
    public Player player(fastrsc.server.model.player.Player p) {
        if (p == null) {
            return null;
        }
        if (p.content instanceof Player view) {
            return view;
        }
        Player view = new Player(this, p);
        p.content = view;
        return view;
    }

    private final java.util.SplittableRandom uuids = new java.util.SplittableRandom(0);

    /**
     * {@code UUID.randomUUID}'s distribution (version 4, 122 random bits), from a generator of the
     * world's own. Upstream draws a mob's from {@code SecureRandom}, outside the world's streams, so this
     * one draws on none of the engine's, which the digest lists; it is fixed so that a replay repeats it.
     */
    public java.util.UUID randomUUID() {
        long msb = uuids.nextLong();
        long lsb = uuids.nextLong();
        return new java.util.UUID((msb & ~0xf000L) | 0x4000L, (lsb & 0x3fffffffffffffffL) | 0x8000000000000000L);
    }

    /** The content view of an engine mob: its player's or its NPC's. */
    public fastrsc.content.api.model.entity.Mob mob(fastrsc.server.model.Mob m) {
        if (m instanceof fastrsc.server.model.player.Player p) {
            return player(p);
        }
        return m instanceof fastrsc.server.model.Npc n ? npc(n) : null;
    }

    /** The content view of an engine NPC, one per NPC object. */
    public Npc npc(fastrsc.server.model.Npc n) {
        if (n == null) {
            return null;
        }
        if (n.content instanceof Npc view) {
            return view;
        }
        Npc view = new Npc(this, n);
        n.content = view;
        return view;
    }

    /** The content view of an engine object, one per object: upstream's region holds one {@code GameObject} each. */
    public GameObject gameObject(fastrsc.server.model.WorldObject o) {
        if (o == null) {
            return null;
        }
        if (o.content instanceof GameObject view) {
            return view;
        }
        GameObject view = new GameObject(this, o);
        o.content = view;
        return view;
    }

    /** The content view of an engine ground item, one per item. */
    public GroundItem groundItem(fastrsc.server.model.GroundItem g) {
        if (g == null) {
            return null;
        }
        if (g.content instanceof GroundItem view) {
            return view;
        }
        return new GroundItem(this, g);
    }

    /**
     * {@code World.getPlayers}: the players in the world by index, as upstream's list iterates its slots
     * (EntityList.java:101-107).
     */
    public List<Player> getPlayers() {
        List<fastrsc.server.model.player.Player> players = byIndex();
        List<Player> out = new ArrayList<>(players.size());
        for (fastrsc.server.model.player.Player p : players) {
            out.add(player(p));
        }
        return out;
    }

    /** {@code World.getPlayer(usernameHash)}: the online player, or null (World.java:270-272). */
    public Player getPlayer(long usernameHash) {
        fastrsc.server.model.player.Player p = engine.world().firstOnlineByIndex.apply(usernameHash);
        return p == null ? null : player(p);
    }

    /** World.java:87-95: content's own state, which only its commands set. */
    public boolean EVENT = false;

    public int EVENT_X = -1;
    public int EVENT_Y = -1;

    public int EVENT_COMBAT_MIN = -1;
    public int EVENT_COMBAT_MAX = -1;

    public int membersWildStart = 48;

    public int membersWildMax = 56;

    public int godSpellsStart = 1;

    public int godSpellsMax = 5;

    public int eventChestRadius = 4;

    public GameObject eventChest;

    /** World.java:166-168: kept for the abuse report (ReportHandler.java:36-60), stamped as it is added. */
    public void addEntryToSnapshots(Snapshot snapshot) {
        engine.world().snapshots.add(snapshot.getOwner(),
                snapshot instanceof fastrsc.content.api.model.snapshot.Chatlog c ? c.getMessage() : null, engine.world().wallTime());
    }

    /** {@code DelayedEvent}'s delay in ticks: the ms rounded up to whole ticks (DelayedEvent.java:15-17). */
    private long delayedEventTicks(long delayMs) {
        return (long) Math.ceil((double) delayMs / (double) server.getConfig().GAME_TICK);
    }

    /** World.java:178-184: a {@code SingleEvent} that unregisters the object. */
    public void delayedRemoveObject(GameObject object, int delay) {
        engine.world().events.add(new fastrsc.server.event.WorldEvent("Delayed Remove Object", delayedEventTicks(delay),
                () -> unregisterGameObject(object)));
    }

    /**
     * World.java:189-198: a {@code SingleEvent} that registers a new object at the location; forcing a full block, the
     * tile's traversal mask then takes {@code FULL_BLOCK_C} (64) whatever the object's definition. A depletable fishing
     * spot forces it: its registration takes the depleted pebble off first, and the pebble's full block with it, the
     * water's too (World.java:493-495, :792-793).
     */
    public void delayedSpawnObject(GameObjectLoc loc, int respawnTime, boolean forceFullBlock) {
        // One pending respawn of a scenery to its tile, a deliberate deviation (design §2, U237): a later one of the same
        // scenery replaces it, so a rock emptied twice comes back once, the second emptying's time after it, never early,
        // and is not sent again while up. Upstream's events allow many (DelayedEvent.java:12), each registering it again
        // (World.java:189-198). A boundary's, or another scenery's for the tile, is upstream's.
        long tile = loc.type == 0 ? ((long) loc.getX() << 32) | (loc.getY() & 0xffffffffL) : -1;
        fastrsc.server.event.WorldEvent[] self = new fastrsc.server.event.WorldEvent[1];
        self[0] = new fastrsc.server.event.WorldEvent("Delayed Spawn Object", delayedEventTicks(respawnTime), () -> {
            if (tile != -1) {
                PendingRespawn mine = pendingSceneryRespawns.get(tile);
                if (mine != null && mine.event() == self[0]) {
                    pendingSceneryRespawns.remove(tile);
                }
            }
            registerGameObject(new GameObject(this, loc));
            if (forceFullBlock) {
                // getTile(x, y).traversalMask: a tile outside the world is null there, and dereferenced.
                if (!fastrsc.world.map.WorldArea.withinWorld(loc.getX(), loc.getY())) {
                    throw new fastrsc.server.model.GameWorld.OutsideWorld(loc.getX(), loc.getY());
                }
                engine.world().collision.set(loc.getX(), loc.getY(), 64);
            }
        });
        if (tile != -1) {
            PendingRespawn pending = pendingSceneryRespawns.get(tile);
            if (pending != null && pending.id() == loc.id) {
                pending.event().stop();
            }
            pendingSceneryRespawns.put(tile, new PendingRespawn(self[0], loc.id));
        }
        engine.world().events.add(self[0]);
    }

    /** A scenery tile's pending respawn and the id it puts back (U237). */
    private record PendingRespawn(fastrsc.server.event.WorldEvent event, int id) {}

    private final java.util.Map<Long, PendingRespawn> pendingSceneryRespawns = new java.util.HashMap<>();

    /** World.java:200-202. */
    public void delayedSpawnObject(GameObjectLoc loc, int respawnTime) {
        delayedSpawnObject(loc, respawnTime, false);
    }

    /** World.java:204-210: the NPC at that index, or null. */
    public Npc getNpc(int idx) {
        if (idx < 0 || idx >= GameWorld.NPC_CAPACITY) {
            return null;
        }
        return npc(engine.world().npcs[idx]);
    }

    /**
     * World.java:212-221: the first NPC in index order (EntityList.java:100-106) of that id in the box,
     * not removed and not respawning.
     */
    public Npc getNpc(int id, int minX, int maxX, int minY, int maxY) {
        fastrsc.server.model.Npc n = engine.world().firstNpc(id, minX, maxX, minY, maxY);
        return n == null ? null : npc(n);
    }

    /**
     * World.java:320-327, the reference's draw on its world's {@code random-player} stream (reference World.java:326-336):
     * one of the occupied indices, which the entity list hands out in ascending order (a {@code ConcurrentHashMap} of
     * indices that are always the lowest free, so every one is below its table's size); null with nobody online.
     */
    public Player getRandomPlayer(Script script) {
        List<fastrsc.server.model.player.Player> byIndex = byIndex();
        if (byIndex.isEmpty()) {
            return null;
        }
        int randomIndex = (int) (engine.world().streams.stream("random-player", 0).nextDouble() * byIndex.size());
        return player(byIndex.get(randomIndex));
    }

    /**
     * World.java:332-343: the first player at or past {@code pid}, wrapping at {@code max_players}, that is not at
     * {@code excludePid}; null with nobody online.
     */
    public Player getNextPlayer(int pid, int excludePid) {
        List<fastrsc.server.model.player.Player> byIndex = byIndex();
        if (byIndex.isEmpty()) {
            return null;
        }
        int max = engine.world().config.game().maxPlayers();
        for (int pidSearch = pid; pidSearch < pid + max; pidSearch++) {
            int pidSearchMod = pidSearch % max;
            if (pidSearchMod == excludePid) {
                continue;
            }
            for (fastrsc.server.model.player.Player p : byIndex) {
                if (p.index == pidSearchMod) {
                    return player(p);
                }
            }
        }
        return null;
    }

    /** The world list by index, as the entity list's indices go: the engine's, made again only as a player joins or leaves. */
    /** {@code World.countPlayers}: the players in the world's list (World.java:174-176). */
    public int countPlayers() {
        return byIndex().size();
    }

    private List<fastrsc.server.model.player.Player> byIndex() {
        return engine.players().get();
    }

    private final List<QuestInterface> quests = new ArrayList<>();
    private final List<fastrsc.content.api.plugins.MiniGameInterface> minigames = new ArrayList<>();

    /** World.java:377-379: in the order the plugins loaded. */
    public List<QuestInterface> getQuests() {
        return quests;
    }

    /** World.java:352-359. */
    public QuestInterface getQuest(int q) {
        for (QuestInterface quest : getQuests()) {
            if (quest.getQuestId() == q) {
                return quest;
            }
        }
        throw new IllegalArgumentException("No quest found");
    }

    /** World.java:701-718: custom quests only on a world that wants them. */
    public void registerQuest(QuestInterface quest) {
        if (quest.getQuestName() == null) {
            throw new IllegalArgumentException("Quest name cannot be null");
        } else if (quest.getQuestName().length() > 40) {
            throw new IllegalArgumentException("Quest name cannot be longer then 40 characters");
        }
        for (QuestInterface q : getQuests()) {
            if (q.getQuestId() == quest.getQuestId()) {
                throw new IllegalArgumentException("Quest ID must be unique");
            }
        }
        if (!getServer().getConfig().WANT_CUSTOM_QUESTS && quest.getQuestId() > fastrsc.content.api.constants.Quests.LEGENDS_QUEST) {
            return;
        }
        getQuests().add(quest);
    }

    private final List<fastrsc.content.api.model.Shop> shops = new ArrayList<>();

    /** World.java:385-387: in the order the plugins loaded (PluginHandler.java:107-114). */
    public List<fastrsc.content.api.model.Shop> getShops() {
        return shops;
    }

    /** World.java:381-383. */
    public List<fastrsc.content.api.plugins.MiniGameInterface> getMiniGames() {
        return minigames;
    }

    /** World.java:368-375. */
    public fastrsc.content.api.plugins.MiniGameInterface getMiniGame(int m) {
        for (fastrsc.content.api.plugins.MiniGameInterface minigame : getMiniGames()) {
            if (minigame.getMiniGameId() == m) {
                return minigame;
            }
        }
        throw new IllegalArgumentException("No mini-game found");
    }

    /** World.java:720-732. */
    public void registerMiniGame(fastrsc.content.api.plugins.MiniGameInterface minigame) {
        if (minigame.getMiniGameName() == null) {
            throw new IllegalArgumentException("Minigame name cannot be null");
        } else if (minigame.getMiniGameName().length() > 40) {
            throw new IllegalArgumentException("Minigame name cannot be longer then 40 characters");
        }
        for (fastrsc.content.api.plugins.MiniGameInterface m : getMiniGames()) {
            if (m.getMiniGameId() == minigame.getMiniGameId()) {
                throw new IllegalArgumentException("MiniGame ID must be unique");
            }
        }
        getMiniGames().add(minigame);
    }

    /** World.java:498-582: the engine's {@code SceneryChanges.register}. */
    public void registerGameObject(GameObject o) {
        GameObjectLoc l = o.getLoc();
        fastrsc.server.model.WorldObject w = engine.world().sceneryChanges.register(new SceneryLoc(l.getId(), l.getX(), l.getY(),
                l.getDirection(), l.getType()));
        w.permId = l.perm_id;
        o.registered(w);
    }

    /** World.java:641-643: 200 ticks. */
    public void registerItem(GroundItem i) {
        registerItem(i, i.getConfig().GAME_TICK * 200);
    }

    /**
     * World.java:645-658: a world spawn stays, any other item is taken away by a {@code SingleEvent} of
     * {@code delayTime} ms, whole ticks rounded up (DelayedEvent.java:15-17).
     */
    public void registerItem(GroundItem i, int delayTime) {
        if (i.getLoc() == null) {
            engine.world().registerItem(i.engine(), (long) Math.ceil((double) delayTime / getServer().getConfig().GAME_TICK));
        }
    }

    /**
     * World.java:660-670: into the world's list, the engine's lowest free index ({@code GameWorld.addNpc}); a
     * start outside its box is only logged upstream.
     */
    public Npc registerNpc(Npc n) {
        engine.world().addNpc(n.engine());
        return n;
    }

    /** World.java:735-738. */
    public void replaceGameObject(GameObject old, GameObject _new) {
        unregisterGameObject(old);
        registerGameObject(_new);
    }

    /** World.java:783-847: the engine's {@code SceneryChanges.unregister}. */
    public void unregisterGameObject(GameObject o) {
        if (o.engine() == null) {
            throw new fastrsc.server.Unreachable("content unregisters only objects of the world or ones it registered first (World.java:783-847)");
        }
        engine.world().sceneryChanges.unregister(o.engine());
    }

    /** World.java:839-841: the engine's queue for this world's global-message phase, and every other world's. */
    public void addGlobalMessage(GlobalMessage privateMessage) {
        engine.globalChat().add(privateMessage.getPlayer().engine(), privateMessage.getMessage());
    }

    /** World.java:846-848. */
    public void unregisterItem(GroundItem i) {
        i.remove();
    }

    /**
     * World.java:853-858: out of the world's list, if in it, and removed, never to respawn (the engine's); one never
     * registered leaves the region its construction put it in ({@code superRemove}, Entity.java:171-177).
     */
    public void unregisterNpc(Npc n) {
        fastrsc.server.model.Npc e = n.engine();
        if (e.index >= 0 && engine.world().npcs[e.index] == e) {
            engine.world().unregisterNpc(e);
        } else {
            engine.world().regions.remove(e);
            e.removed = true;
        }
    }

    /**
     * World.java:863-880, the engine's logout of a player still in the world (the online flag, the logout and its save).
     * Upstream logs out a player already logging out a second time, its confirm and save again; here that player is left
     * to the logout under way.
     */
    public void unregisterPlayer(Player player) {
        engine.world().unregisterPlayer.accept(player.engine());
    }

    /** World.java:937-939. */
    public boolean withinWorld(int x, int y) {
        return fastrsc.world.map.WorldArea.withinWorld(x, y);
    }

    /**
     * World.java:941-943, {@code RegionManager.getTile} (RegionManager.java:215-221): none outside the world.
     * The tile is read as it stands: its traversal mask and projectile flag, which content reads, and its
     * overlay; a write to it reaches no collision.
     */
    public TileValue getTile(int x, int y) {
        if (!fastrsc.world.map.WorldArea.withinWorld(x, y)) {
            return null;
        }
        fastrsc.server.model.GameWorld w = engine.world();
        TileValue t = new TileValue();
        t.traversalMask = (byte) w.collision.traversalMask(x, y);
        t.projectileAllowed = w.collision.projectileAllowed(x, y);
        t.overlay = w.landscape.overlay(x, y);
        return t;
    }

    /** World.java:945-947. */
    public TileValue getTile(Point point) {
        return getTile(point.getX(), point.getY());
    }

    /** World.java:949-952: not past {@code restrict_item_id} where it is set. */
    public boolean canYield(Item item) {
        boolean notYieldable = getServer().getConfig().RESTRICT_ITEM_ID >= 0 && getServer().getConfig().RESTRICT_ITEM_ID < item.getCatalogId();
        return !notYieldable;
    }

    private WorldLoader worldLoader;

    /** {@code World.getWorldLoader}: the world's landscape loader, for {@code ::reloadworld}. */
    public WorldLoader getWorldLoader() {
        if (worldLoader == null) {
            worldLoader = new WorldLoader(engine);
        }
        return worldLoader;
    }

    /**
     * The calendar day of the world's clock in the system's time zone, the reference's stand-in (reference
     * World.java, {@code today}) for the {@code LocalDate.now()} upstream's plugins read live.
     */
    public LocalDate today() {
        return java.time.Instant.ofEpochMilli(wallTime()).atZone(java.time.ZoneId.systemDefault()).toLocalDate();
    }

    private CombatOdysseyData combatOdysseyData;

    /** World.java:1037-1039: the tiers, loaded with the world where the odyssey is on (World.java:424-426). */
    public synchronized CombatOdysseyData getCombatOdyssey() {
        if (combatOdysseyData == null) {
            combatOdysseyData = new CombatOdysseyData();
            if (getServer().getConfig().WANT_COMBAT_ODYSSEY) {
                combatOdysseyData.load(engine.dataRoot().resolve("conf/server/defs/extras/CombatOdyssey.json"));
            }
        }
        return combatOdysseyData;
    }

    private ClanManager clanManager;

    public ClanManager getClanManager() {
        if (clanManager == null) {
            clanManager = new ClanManager(this);
        }
        return clanManager;
    }

    public NpcDrops getNpcDrops() {
        throw new fastrsc.server.Unreachable("::droptest, the only caller, is refused before its plugin runs (UnsupportedCommands)");
    }

    /** World.java:235-242: the first registered NPC of the id in index order, respawning ones included. */
    public Npc getNpcById(int id) {
        for (fastrsc.server.model.Npc n : engine.world().npcs) {
            if (n != null && n.id == id) {
                return npc(n);
            }
        }
        return null;
    }

    /**
     * World.java:389-391: in the world's NPC list ({@code EntityList.contains}, EntityList.java:62-97). Its match is by the
     * mob's UUID (Mob.java:1266-1271), one per mob, so here by the engine's NPC itself.
     */
    public boolean hasNpc(Npc n) {
        fastrsc.server.model.Npc e = n.engine();
        fastrsc.server.model.GameWorld w = engine.world();
        if (e.index >= 0 && e.index < w.npcs.length && w.npcs[e.index] == e) {
            return true;
        }
        for (int i = 0; i < w.npcCount; i++) {
            if (w.npcs[i] == e) {
                return true;
            }
        }
        return false;
    }

    /** World.java:754-760: to every player, with global chat on. */
    public void sendWorldAnnouncement(String msg) {
        if (getServer().getConfig().WANT_GLOBAL_CHAT) {
            for (Player player : getPlayers()) {
                player.playerServerMessage(MessageType.QUEST, "@gre@[Global] @whi@" + msg);
            }
        }
    }

    /** World.java:112: each tile's scenery as the world booted, by x and y. */
    private java.util.Map<Long, Integer> sceneryLocs;

    /**
     * World.java:1069-1071: the scenery the boot put on the tile, -1 for none. The boot keeps every scenery it registers,
     * a boundary never, a later one on a tile over an earlier (WorldPopulator.java:85-90), as the image's spawns list them.
     */
    public Integer getSceneryLoc(Point point) {
        if (sceneryLocs == null) {
            sceneryLocs = new java.util.HashMap<>();
            for (SceneryLoc o : engine.world().image.spawns().scenery()) {
                if (o.type() == 0) {
                    sceneryLocs.put(((long) o.x() << 32) | (o.y() & 0xffffffffL), o.id());
                }
            }
        }
        return sceneryLocs.getOrDefault(((long) point.getX() << 32) | (point.getY() & 0xffffffffL), -1);
    }

    /** World.java:113, :136: each boat's game while it runs. */
    private final java.util.Map<FishingTrawler.TrawlerBoat, FishingTrawler> fishingTrawler = new java.util.EnumMap<>(FishingTrawler.TrawlerBoat.class);

    /** World.java:954-965: the boat's game, or a new one in the event handler when it has none or its game is over. */
    public FishingTrawler getFishingTrawler(FishingTrawler.TrawlerBoat boat) {
        FishingTrawler trawlerInstance = fishingTrawler.get(boat);
        if (trawlerInstance != null && !trawlerInstance.shouldRemove()) {
            return trawlerInstance;
        } else {
            trawlerInstance = new FishingTrawler(this, boat);
            trawlerInstance.register(this);
            fishingTrawler.put(boat, trawlerInstance);
            getServer().getGameEventHandler().add(trawlerInstance);
            return trawlerInstance;
        }
    }

    /** World.java:967-975: the east boat's game first. */
    public FishingTrawler getFishingTrawler(Player player) {
        if (fishingTrawler.get(FishingTrawler.TrawlerBoat.EAST) != null
                && fishingTrawler.get(FishingTrawler.TrawlerBoat.EAST).getPlayers().contains(player)) {
            return fishingTrawler.get(FishingTrawler.TrawlerBoat.EAST);
        }
        if (fishingTrawler.get(FishingTrawler.TrawlerBoat.WEST) != null
                && fishingTrawler.get(FishingTrawler.TrawlerBoat.WEST).getPlayers().contains(player)) {
            return fishingTrawler.get(FishingTrawler.TrawlerBoat.WEST);
        }
        return null;
    }

    /** World.java:977-983: told by a game that has ended; a boat with no players left forgets it. */
    public void update(FishingTrawler ctx) {
        if (ctx != null && ctx.getPlayers().size() == 0) {
            fishingTrawler.remove(ctx.getBoat());
        }
    }

    private RegionManager regionManager;

    /** World.java:1033-1035: one per world (World.java:139). */
    public RegionManager getRegionManager() {
        if (regionManager == null) {
            regionManager = new RegionManager(this);
        }
        return regionManager;
    }

    private Market market;

    /** World.java:150: the auction house on a world with {@code spawn_auction_npcs}, else null; the engine's. */
    public Market getMarket() {
        fastrsc.server.market.Market m = engine.world().market;
        if (m == null) {
            return null;
        }
        if (market == null) {
            market = new Market(m);
        }
        return market;
    }
}
