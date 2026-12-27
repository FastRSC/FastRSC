package fastrsc.server.feed;

import fastrsc.server.model.GameWorld;
import fastrsc.server.model.GroundItem;
import fastrsc.world.LongMap;
import fastrsc.server.model.Mob;
import fastrsc.server.model.Npc;
import fastrsc.server.model.WorldObject;
import fastrsc.server.model.player.Item;
import fastrsc.server.model.player.Player;
import fastrsc.server.persist.GameLogRow;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.Collections;
import java.util.Comparator;
import java.util.HashMap;
import java.util.IdentityHashMap;
import java.util.List;
import java.util.Map;
import java.util.Objects;
import java.util.PriorityQueue;
import java.util.Set;
import java.util.function.Consumer;

/**
 * The world feed's side on the game thread: at the cleanup phase of each sampled tick, after the update packets went
 * out and before the mobs' update flags are reset, it copies into a {@link FeedTick} what changed of each player and
 * NPC since the last sample, the ground items placed, taken, restacked or turned visible to every player, the places
 * whose scenery or boundary changed against the world's boot, the chat said and the teleport bubbles sent, and hands the
 * sample to the feed's thread. It reads the world and changes nothing of it, draws no random number
 * and never waits: with no sample free, because the feed's thread is behind, the tick is not sampled and the next sample
 * is a full one.
 *
 * <p>The cleanup walks every player and NPC already; the recorder adds a few int compares to each, against what it last
 * copied of the index, and copies only what differs. The look (the worn sprites and colours) is copied only when the
 * view's {@code appearanceChanged} says it changed, and the cache's flags read again only when the cache took a write.
 * What a player wears is read each sample and compared, a slot at a time, with what was last copied, since an arrow
 * spent changes no appearance; it is copied only when it differs. A player the readers watch ({@link Handoff#watched})
 * has its inventory and bank read and compared, an item at a time, with what was last copied of them, and copied only
 * when they differ; a player not watched has neither read, and with no watch the check is one array read a player. A
 * player a reader asks about ({@link Handoff#probed}) has its skills, fatigue and equipment compared too, and its quests
 * and cache read again only when they took a write; a player not probed has none of them read.
 *
 * <p>Scenery costs the game thread nothing until an object is registered or unregistered ({@code SceneryChanges}): each
 * appends the object to the journal, one list add. A sample sorts the journal's places, and for each place reads the
 * object standing there now (a scan of its region's objects, as {@code Region.getGameObject}) and compares it with the
 * one the world booted with; only the places that differ are kept between samples, so a fire burnt out or a tree grown
 * back is forgotten, and a full sample is those places, with no walk of the world. The boot's objects are read once,
 * when the recorder is made.
 *
 * <p>After each live tick the game server hands it the tick's time ({@link #timed}), which the next sample carries, and
 * every {@link #memoryEvery} ticks the recorder reads the JVM's memory with it: a few stores a tick, and a read of about
 * 0.3 to 0.6 µs every second or so ({@link JvmMemory}).
 */
public final class FeedRecorder {

    /** What the samples go through: {@link WorldFeed}'s queues. */
    interface Handoff {
        /** A sample to fill, or null when none is free. Never waits. */
        FeedTick take();

        /** The filled sample, for the feed's thread. Never waits. */
        void give(FeedTick t);

        /** A sample taken and not filled, unused. */
        void back(FeedTick t);

        /**
         * The players whose details the readers watch: pairs of an index and the generation it was last added to the
         * watch under, ascending by index; the same array until the watch changes. Never waits.
         */
        default int[] watched() {
            return NO_WATCH;
        }

        /**
         * The players whose skills, quests, cache, fatigue and equipment the readers watch: pairs of an index and the
         * generation it was last added under, ascending by index; the same array until it changes. Never waits.
         */
        default int[] probed() {
            return NO_WATCH;
        }
    }

    /** No player watched. */
    static final int[] NO_WATCH = new int[0];

    /** The JVM's memory: the heap used and committed, the collections and their pauses' ms so far, the last pause's ms. */
    interface Memory {
        /** Into {@code into}'s first five: used, committed, collections, paused ms, the last pause's ms (-1 none). */
        void read(long[] into);
    }

    /** Ticks timed and memory read that are kept for the next sample, at most; past it the oldest go. */
    static final int TIMED_HELD = 256;
    static final int MEMORY_HELD = 64;

    /** Upstream's hide-status setting (Player.java:582-588), which upstream's website map honours: hidden too. */
    private static final String HIDE_ONLINE = "setting_hide_online";
    private static final String INVISIBLE = "invisible";
    /** Lines kept between samples while none is free; past it they are dropped and counted. */
    static final int CHAT_HELD = 10_000;
    /** How long the client draws a teleport bubble: 51 of its 20 ms cycles (mudclient.java:12329-12341). */
    static final int BUBBLE_SHOWN_MS = 1_020;
    /**
     * The equipment tab's slot ({@link WorldFeed#WORN}) of each wield position, {@code Equipment.EquipmentSlot}
     * (Equipment.java:895-908): large and medium helmets the head, plate and chain bodies the body, plate legs and skirts
     * the legs, the off hand the shield, the main hand the weapon.
     */
    static final int[] TAB_SLOT = {0, 4, 6, 5, 3, 0, 4, 6, 7, 8, 2, 1, 10, 9};

    private final GameWorld world;
    /** Whether what a player wears is its equipment, else its wielded inventory items (Inventory.java:45-60). */
    private final boolean equipmentTab;
    private final Handoff handoff;
    private final int interval;
    private final Consumer<String> log;

    private FeedTick t;
    private boolean full = true;
    /** The tick of the last cleanup begun, sampled or not: a bubble shown since is of the tick after it. */
    private long lastBegun;
    /** Samples taken, which stamp what each was seen in. */
    private int sample;
    private long dropped;
    private long failures;
    private long chatDropped;

    // ---- by player index: who held it at the last sample, and what was copied of it ----
    private Player[] pWho = new Player[2048];
    /**
     * Per index: x, y, sprite, hits, max hits, group, bits, the sample it was last seen in, iron man mode, party,
     * opponent, appearance's bytes.
     */
    private static final int PL = 12;
    private int[] pLast = new int[2048 * PL];
    /** Per index: its {@code Mob.lastMove} at the last sample it was copied in. */
    private long[] pMove = new long[2048];
    private long[] pCacheWrites = new long[2048];
    private int[] pCacheBits = new int[2048];
    private boolean[] pLookPending = new boolean[2048];
    /** Per index: its {@code Player.appearanceId} at the last sample it was copied in. */
    private int[] pAppearance = new int[2048];
    /** Per index: what it wore at the last sample it was copied in, as {@link FeedTick#P_EQUIP} holds it. */
    private int[] pEquip = new int[2048 * 2 * FeedTick.EQUIP_SLOTS];
    private final int[] equip = new int[2 * FeedTick.EQUIP_SLOTS];
    private int pHigh;

    // ---- the watched players' details, by index: what was last copied, and under which generation of the watch ----
    /** The watch read at the last sampled tick's begin, the very array the handoff gave. */
    private int[] watch = NO_WATCH;
    /** Per index, the generation it is watched under; 0 for an index not watched. */
    private int[] watchGen = new int[2048];
    private Player[] dWho = new Player[2048];
    private int[] dGen = new int[2048];
    private int[][] dInv = new int[2048][];
    private int[][] dBank = new int[2048][];
    /** Per index, the inventory's and the bank's {@link fastrsc.server.model.player.ItemList#writes} at that copy. */
    private long[] dInvWrites = new long[2048];
    private long[] dBankWrites = new long[2048];
    private int[] inv = new int[3 * 32];
    private int[] bank = new int[3 * 256];
    /** The probe read at the last sampled tick's begin, the very array the handoff gave. */
    private int[] probe = NO_WATCH;
    /** Per index, the generation it is probed under; 0 for an index not probed. */
    private int[] probeGen = new int[2048];
    /** Per probed index, what was last copied of it; null for nothing yet. */
    private Probed[] probed = new Probed[2048];
    /** Whether a save writes the player's open PK points into its cache ({@code want_openpk_points}). */
    private final boolean openPkPoints;

    /** What was last copied of a probed player's parts past its inventory and bank, the arrays as handed over. */
    private static final class Probed {
        final Player who;
        final int gen;
        int[] level;
        int[] max;
        long[] xp;
        long questWrites = -1;
        int[] quests;
        long cacheWrites = -1;
        long lastSpellCast;
        long openPkPoints;
        Object[] cache;
        int fatigue;
        int[] equipment;

        Probed(Player who, int gen) {
            this.who = who;
            this.gen = gen;
        }
    }

    // ---- by NPC index ----
    private final Npc[] nWho = new Npc[GameWorld.NPC_CAPACITY];
    /** Per index: x, y, sprite, hits, max hits, bits, opponent. */
    private static final int NL = 7;
    private final int[] nLast = new int[GameWorld.NPC_CAPACITY * NL];
    private final long[] nMove = new long[GameWorld.NPC_CAPACITY];

    // ---- ground items ----
    /** Each item's feed key. */
    private IdentityHashMap<GroundItem, Integer> itemKeys = new IdentityHashMap<>();
    /** The next ground item's key; package-private for a test that starts it near the end of its range. */
    int nextItemKey;
    private boolean itemKeysWrapped;
    /**
     * The items sampled that not every player sees yet, by the game time from which every player will, each once: what
     * samples one again, its {@link FeedTick#G_PUBLIC} on, in the first sample at or after that time, though nothing
     * in the journal says it changed.
     */
    private final PriorityQueue<Private> privates = new PriorityQueue<>(Comparator.comparingLong(Private::from));
    private final Set<GroundItem> privateItems = Collections.newSetFromMap(new IdentityHashMap<>());

    private record Private(long from, GroundItem item) {}

    // ---- scenery: places keyed by {@link #place}, objects packed by {@link #pack} ----
    /** The object each place held at the world's boot (its spawns), the first registered there. */
    private final LongMap<Integer> booted;
    /** The places whose object differs from the booted one now, with the object there ({@link FeedTick#SC_NONE} none). */
    private final Map<Long, Integer> changed = new HashMap<>();
    private long[] places = new long[64];

    /** Chat said since the last sample: kind, speaker, speaker's index (an Integer), to whom, the line. */
    private final List<Object> chat = new ArrayList<>();

    /** Whose game clients were sent each line said since the last sample, by its {@link #lineKey}: their indices. */
    private final Map<String, Heard> heard = new HashMap<>();
    /** Bubbles shown since the last sample, {@link FeedTick#BUBBLE} ints each, and the tick each was shown on. */
    private int[] bubbles = new int[4 * FeedTick.BUBBLE];
    private long[] bubbleTicks = new long[4];
    private int bubbleCount;
    private long bubblesDropped;
    private Thread owner;

    /** The ticks timed since the last sample, {@link FeedTick#TIMED} longs each, and the memory read since. */
    private final long[] timed = new long[TIMED_HELD * FeedTick.TIMED];
    private int timedCount;
    private final long[] memory = new long[MEMORY_HELD * FeedTick.MEMORY];
    private int memoryCount;
    /** The memory's last read: the collections and paused ms the next record's are counted from. */
    private final long[] memoryRead = new long[5];
    private long collectionsBefore = -1;
    private long pausedBefore;
    /** Read every this many ticks: about a second's. */
    final int memoryEvery;
    /** Package-private for a test's fixed memory. */
    Memory memorySource;
    /** The JVM's reader this recorder holds until {@link #close}; null once closed. */
    private JvmMemory jvm;

    FeedRecorder(GameWorld world, Handoff handoff, int interval, Consumer<String> log) {
        this.world = world;
        this.memoryEvery = Math.max(1, Math.round(1_000f / world.gameTick));
        // Made here, at the world's boot: its first making looks the collectors up and registers with them.
        this.jvm = JvmMemory.acquire();
        this.memorySource = jvm;
        this.equipmentTab = world.config.custom().wantEquipmentTab();
        this.openPkPoints = world.config.custom().wantOpenpkPoints();
        this.handoff = handoff;
        this.interval = interval;
        this.log = log;
        world.ground.journal = new ArrayList<>();
        this.booted = booted(world.sceneryChanges.booted());
        // What changed before the recorder was made, content's registrations as it starts among them, is noted now.
        Map<Long, Integer> now = standing(world);
        for (Map.Entry<Long, Integer> e : now.entrySet()) {
            if (e.getValue() != booted(e.getKey())) {
                changed.put(e.getKey(), e.getValue());
            }
        }
        for (fastrsc.world.spawn.SceneryLoc o : world.sceneryChanges.booted()) {
            long at = place(o.type(), o.x(), o.y(), o.direction());
            if (!now.containsKey(at)) {
                changed.put(at, FeedTick.SC_NONE);
            }
        }
        world.sceneryChanges.journal = new ArrayList<>();
    }

    /**
     * Each place's object as the world booted with it ({@code SceneryChanges.boot}): the spawns, as the map's bake holds
     * them. The first at a place is kept, as {@code Region.getGameObject} finds it.
     */
    private static LongMap<Integer> booted(List<fastrsc.world.spawn.SceneryLoc> spawns) {
        LongMap<Integer> out = new LongMap<>(spawns.size());
        for (fastrsc.world.spawn.SceneryLoc o : spawns) {
            long at = place(o.type(), o.x(), o.y(), o.direction());
            if (out.get(at) == null) {
                out.put(at, pack(o.id(), o.direction()));
            }
        }
        return out;
    }

    /** Each place's object as the world holds it now, the first standing there, as {@link #standing(long)} finds it. */
    private static Map<Long, Integer> standing(GameWorld world) {
        Map<Long, Integer> out = new HashMap<>();
        for (int r = 0; r < fastrsc.world.map.WorldArea.REGIONS; r++) {
            for (WorldObject o : world.regions.objects(r)) {
                long at = place(o);
                if (!o.removed()) {
                    out.putIfAbsent(at, pack(o.id(), o.direction()));
                }
            }
        }
        return out;
    }

    /** Whether place {@code at} differs from its boot, kept in {@link #changed}; true when that changed. */
    private boolean note(long at) {
        int now = standing(at);
        Integer was = changed.get(at);
        if (now == booted(at)) {
            return was != null && changed.remove(at) != null;
        }
        if (was != null && was == now) {
            return false;
        }
        changed.put(at, now);
        return true;
    }

    /** A place: its kind (0 scenery, by its tile; 1 a boundary, by its tile and side), its tile and a boundary's side. */
    static long place(int type, int x, int y, int direction) {
        return (long) type << 48 | (long) (type == 0 ? 0 : direction & 7) << 40 | (long) (x & 0xFFFFF) << 20 | (y & 0xFFFFF);
    }

    private static long place(WorldObject o) {
        return place(o.type(), o.x(), o.y(), o.direction());
    }

    /** An object as its id times 8 plus its direction. */
    private static int pack(int id, int direction) {
        return id << 3 | (direction & 7);
    }

    /** The object at place {@code at} now, as {@code Region.getGameObject} finds it; {@link FeedTick#SC_NONE} none. */
    private int standing(long at) {
        int x = (int) (at >>> 20 & 0xFFFFF);
        int y = (int) (at & 0xFFFFF);
        WorldObject o = (at >>> 48) == 0 ? world.sceneryChanges.sceneryAt(x, y)
                : world.sceneryChanges.boundaryAt(x, y, (int) (at >>> 40 & 7));
        return o == null ? FeedTick.SC_NONE : pack(o.id(), o.direction());
    }

    private int booted(long at) {
        Integer b = booted.get(at);
        return b == null ? FeedTick.SC_NONE : b;
    }

    /** The hosted engine's encoding of each sample ({@link EngineWire}), on the game thread as the sample is handed over. */
    private EngineWire engine;

    /** Each sample from now on is also written as the hosted engine's WORLD section, into {@code w}. */
    public void engine(EngineWire w) {
        this.engine = w;
    }

    /** The next sample is a full one: a hosted engine's link wants a snapshot. */
    public void wantFull() {
        full = true;
    }

    /**
     * A recorder for the hosted engine alone, where no map reads the world: every tick sampled, each sample written by
     * {@code w} and taken back at once.
     */
    public static FeedRecorder forEngine(GameWorld world, EngineWire w, Consumer<String> log) {
        FeedTick[] one = {new FeedTick()};
        FeedRecorder r = new FeedRecorder(world, new Handoff() {
            public FeedTick take() {
                FeedTick t = one[0];
                one[0] = null;
                return t;
            }

            public void give(FeedTick t) {
                one[0] = t;
            }

            public void back(FeedTick t) {
                one[0] = t;
            }
        }, 1, log);
        r.engine(w);
        return r;
    }

    /** Done: the JVM's memory reader given back, its listeners off the collectors once no recorder holds it. */
    public void close() {
        if (jvm != null) {
            JvmMemory.release(jvm);
            jvm = null;
        }
    }

    /** Ticks not sampled because none was free: the feed's thread was behind. */
    public long dropped() {
        return dropped;
    }

    /**
     * The cleanup phase of tick {@code tick} begins: true when the tick is sampled, and then {@link #player} for each
     * player, {@link #npc} for each NPC slot and {@link #end} follow; else {@link #skipped} for each player.
     */
    public boolean begin(long tick) {
        if (owner == null) {
            owner = Thread.currentThread();
        }
        lastBegun = tick;
        if (tick % interval != 0) {
            return false;
        }
        FeedTick next = handoff.take();
        if (next == null) {
            dropped++;
            full = true;
            // The next sample is full: what the journal holds is noted now, so it never outgrows one sample's changes.
            try {
                settle(false);
            } catch (RuntimeException e) {
                failed(e);
            }
            return false;
        }
        t = next;
        sample++;
        t.reset(tick, full);
        t.gameTime = world.gameTime();
        int[] w = handoff.watched();
        if (w != watch) {
            watching(w);
        }
        int[] pr = handoff.probed();
        if (pr != probe) {
            probing(pr);
        }
        return true;
    }

    /** Takes the readers' new watch: an index no longer in it, or back under a new generation, forgets its copy. */
    private void watching(int[] w) {
        int top = 0;
        for (int k = 0; k < w.length; k += 2) {
            top = Math.max(top, w[k] + 1);
        }
        if (top > watchGen.length) {
            growDetails(top);
        }
        int[] gen = new int[watchGen.length];
        for (int k = 0; k < w.length; k += 2) {
            gen[w[k]] = w[k + 1];
        }
        for (int i = 0; i < watchGen.length; i++) {
            if (watchGen[i] != gen[i]) {
                dWho[i] = null;
                dInv[i] = null;
                dBank[i] = null;
            }
        }
        watchGen = gen;
        watch = w;
    }

    /** Takes the readers' new probe: an index no longer in it, or back under a new generation, forgets its copies. */
    private void probing(int[] pr) {
        int top = probeGen.length;
        for (int k = 0; k < pr.length; k += 2) {
            top = Math.max(top, pr[k] + 1);
        }
        int[] gen = new int[top];
        for (int k = 0; k < pr.length; k += 2) {
            gen[pr[k]] = pr[k + 1];
        }
        if (top > probed.length) {
            probed = Arrays.copyOf(probed, top);
        }
        for (int i = 0; i < top; i++) {
            if (probed[i] != null && probed[i].gen != gen[i]) {
                probed[i] = null;
            }
        }
        probeGen = gen;
        probe = pr;
    }

    private void growDetails(int n) {
        int to = Math.max(n, watchGen.length * 2);
        watchGen = Arrays.copyOf(watchGen, to);
        dWho = Arrays.copyOf(dWho, to);
        dGen = Arrays.copyOf(dGen, to);
        dInv = Arrays.copyOf(dInv, to);
        dBank = Arrays.copyOf(dBank, to);
        dInvWrites = Arrays.copyOf(dInvWrites, to);
        dBankWrites = Arrays.copyOf(dBankWrites, to);
    }

    /** A tick not sampled: what only its flags say, the look's change, kept for the next sample. */
    public void skipped(Player p) {
        if (p.appearanceChanged && p.index >= 0 && p.index < pLookPending.length) {
            pLookPending[p.index] = true;
        }
    }

    /** {@code p} at a sampled tick's cleanup, its update flags still set. */
    public void player(Player p) {
        if (t == null) {
            return;
        }
        try {
            recordPlayer(p);
        } catch (RuntimeException e) {
            failed(e);
        }
    }

    private void recordPlayer(Player p) {
        int i = p.index;
        if (i < 0) {
            return;
        }
        if (i >= pWho.length) {
            grow(i + 1);
        }
        pHigh = Math.max(pHigh, i + 1);
        if (i < watchGen.length && watchGen[i] != 0) {
            details(p, i);
        }
        boolean fresh = pWho[i] != p;
        long writes = p.cache.writes();
        if (fresh || writes != pCacheWrites[i]) {
            pCacheWrites[i] = writes;
            pCacheBits[i] = (hidesStatus(p) ? FeedTick.OPTED_OUT : 0) | (p.cacheBool(INVISIBLE, false) ? FeedTick.HIDDEN : 0);
        }
        int bits = pCacheBits[i] | (p.flags.mapHidden() ? FeedTick.OPTED_OUT : 0) | (p.inCombat() ? FeedTick.IN_COMBAT : 0)
                | (p.skulled() ? FeedTick.SKULLED : 0) | (p.possessing != null ? FeedTick.NO_SPRITES : 0)
                | (p.teleporting ? FeedTick.TELEPORTING : 0) | (p.hasMoved ? FeedTick.MOVED : 0)
                | (fastrsc.server.model.GroundItem.sharesLoot(p) ? FeedTick.SHARES_LOOT : 0) | (p.loggedIn ? 0 : FeedTick.LOGGED_OUT);
        int party = partyKey(p.party);
        int hits = p.level[fastrsc.server.login.SkillTable.HITS];
        int maxHits = p.maxLevel[fastrsc.server.login.SkillTable.HITS];
        int b = i * PL;
        int[] last = pLast;
        boolean look = full || fresh || p.appearanceChanged || pLookPending[i];
        equipped(world, equipmentTab, p, equip);
        int e = i * 2 * FeedTick.EQUIP_SLOTS;
        boolean gear = full || fresh || !Arrays.equals(equip, 0, equip.length, pEquip, e, e + equip.length);
        String line = overhead(p);
        int opponent = mobRef(p.opponent);
        int lookBytes = fastrsc.server.protocol.custom.ViewGenerator.appearanceBytes(world, p);
        boolean changed = look || gear || last[b] != p.x || last[b + 1] != p.y || last[b + 2] != p.sprite || last[b + 3] != hits
                || last[b + 4] != maxHits || last[b + 5] != p.groupId || last[b + 6] != bits || p.damageUpdate != Mob.NO_DAMAGE
                || p.actionBubble >= 0 || p.chat != null || pMove[i] != p.lastMove || last[b + 8] != p.ironMan || last[b + 9] != party
                || p.hpUpdate >= 0 || p.projectile != null || last[b + 10] != opponent || last[b + 11] != lookBytes;
        last[b + 7] = sample;
        projectile(p, false);
        if (!changed) {
            return;
        }
        pWho[i] = p;
        pLookPending[i] = false;
        int events = (p.hpUpdate >= 0 ? FeedTick.HITS_SHOWN : 0) | (!fresh && pAppearance[i] != p.appearanceId ? FeedTick.LOOK_SENT : 0)
                | (p.actionBubble >= 0 ? FeedTick.BUBBLED : 0) | (p.projectile != null ? FeedTick.SHOT : 0);
        pAppearance[i] = p.appearanceId;
        last[b] = p.x;
        last[b + 1] = p.y;
        last[b + 2] = p.sprite;
        last[b + 3] = hits;
        last[b + 4] = maxHits;
        last[b + 5] = p.groupId;
        last[b + 6] = bits;
        last[b + 8] = p.ironMan;
        last[b + 9] = party;
        last[b + 10] = opponent;
        last[b + 11] = lookBytes;
        pMove[i] = p.lastMove;
        int o = t.addPlayer();
        int[] r = t.player;
        int lo = (o / FeedTick.PLAYER) * FeedTick.PLAYER_LONGS;
        t.playerLong[lo + FeedTick.PL_HASH] = p.usernameHash;
        t.playerLong[lo + FeedTick.PL_MOVE] = p.lastMove;
        r[o + FeedTick.P_INDEX] = i;
        r[o + FeedTick.P_X] = p.x;
        r[o + FeedTick.P_Y] = p.y;
        r[o + FeedTick.P_SPRITE] = p.sprite;
        r[o + FeedTick.P_HITS] = hits;
        r[o + FeedTick.P_MAX_HITS] = maxHits;
        r[o + FeedTick.P_COMBAT] = combatLevel(p);
        r[o + FeedTick.P_BITS] = bits | (fresh ? FeedTick.NEW : 0) | typed(p) | events;
        r[o + FeedTick.P_GROUP] = p.groupId;
        r[o + FeedTick.P_DAMAGE] = p.damageUpdate;
        r[o + FeedTick.P_BUBBLE] = p.actionBubble;
        r[o + FeedTick.P_IRON_MAN] = p.ironMan;
        r[o + FeedTick.P_PARTY] = party;
        r[o + FeedTick.P_LINE] = lineBits(p, true);
        r[o + FeedTick.P_LINE_TO] = lineTo(p);
        r[o + FeedTick.P_OPPONENT] = opponent;
        r[o + FeedTick.P_LOOK_BYTES] = lookBytes;
        r[o + FeedTick.P_LOOK] = look ? 1 : 0;
        if (look) {
            fastrsc.server.player.Look.of(p, r, o + FeedTick.P_WORN);
        }
        r[o + FeedTick.P_EQUIP_SET] = gear ? 1 : 0;
        if (gear) {
            System.arraycopy(equip, 0, pEquip, e, equip.length);
            System.arraycopy(equip, 0, r, o + FeedTick.P_EQUIP, equip.length);
        }
        int refs = (o / FeedTick.PLAYER) * FeedTick.PLAYER_REFS;
        t.playerRefs[refs] = p.username;
        t.playerRefs[refs + 1] = line;
        t.playerRefs[refs + 2] = p.chat == null ? null : p.chat.message();
    }

    /** The world feed's key for {@code party}, given at first sight: 0 for none. */
    private int partyKey(fastrsc.server.model.player.Party party) {
        if (party == null) {
            return 0;
        }
        if (party.feedKey == 0) {
            party.feedKey = ++parties;
        }
        return party.feedKey;
    }

    private int parties;

    /** {@code m}'s chat line this tick as {@link FeedTick#LINE} and the rest, 0 for none; a player's on Tutorial Island too. */
    private static int lineBits(Mob m, boolean player) {
        Mob.ChatLine c = m.chat;
        if (c == null) {
            return 0;
        }
        Mob to = c.recipient();
        return FeedTick.LINE | (c.muted() ? FeedTick.LINE_MUTED : 0) | (m.pluginChat ? FeedTick.LINE_PLUGIN : 0)
                | (to == null ? 0 : to.isPlayer() ? FeedTick.LINE_TO_PLAYER : FeedTick.LINE_TO_NPC)
                | (player && fastrsc.server.protocol.custom.ViewGenerator.tutorialPlayer((Player) m) ? FeedTick.LINE_TUTORIAL : 0);
    }

    /** A mob as the engine's feed names it: 0 for none or one out of the world, else its index plus one, doubled, plus one for an NPC. */
    static int mobRef(Mob m) {
        return m == null || m.index() < 0 ? 0 : (m.index() + 1) << 1 | (m.isNpc() ? 1 : 0);
    }

    /** The index of whom {@code m}'s chat line this tick is said to, -1 for none. */
    private static int lineTo(Mob m) {
        Mob.ChatLine c = m.chat;
        return c == null || c.recipient() == null ? -1 : c.recipient().index();
    }

    /**
     * The details of {@code p}, watched at index {@code i}, into the sample: in a full sample, for a player new at the
     * index or newly watched, both lists; else each list whose writes moved since its last copy and that differs from it,
     * an item at a time, the other {@link FeedTick#UNCHANGED}. A list whose writes have not moved is not read. A probed
     * player's other parts come too, as {@link #more} finds them.
     */
    private void details(Player p, int i) {
        long invWrites = p.inventory.writes();
        long bankWrites = p.bank.writes();
        boolean fresh = full || dWho[i] != p || dGen[i] != watchGen[i] || dInv[i] == null;
        int invN = FeedTick.UNCHANGED;
        if (fresh || invWrites != dInvWrites[i]) {
            dInvWrites[i] = invWrites;
            int n = items(p.inventory, true);
            if (fresh || !Arrays.equals(inv, 0, 3 * n, dInv[i], 0, dInv[i].length)) {
                dInv[i] = Arrays.copyOf(inv, 3 * n);
                invN = n;
            }
        }
        int bankN = FeedTick.UNCHANGED;
        if (fresh || bankWrites != dBankWrites[i]) {
            dBankWrites[i] = bankWrites;
            int n = items(p.bank, false);
            if (fresh || !Arrays.equals(bank, 0, 3 * n, dBank[i], 0, dBank[i].length)) {
                dBank[i] = Arrays.copyOf(bank, 3 * n);
                bankN = n;
            }
        }
        FeedTick.More more = i < probeGen.length && probeGen[i] != 0 ? more(p, i, fresh) : null;
        if (invN == FeedTick.UNCHANGED && bankN == FeedTick.UNCHANGED && more == null) {
            return;
        }
        dWho[i] = p;
        dGen[i] = watchGen[i];
        t.detail(i, watchGen[i], p.username, inv, invN, bank, bankN, more);
    }

    /**
     * The parts of {@code p}, probed at index {@code i}, past its inventory and bank that differ from their last copy, or
     * every one when {@code fresh} or not yet copied under the probe's generation; null for none. The skills, fatigue
     * and equipment are compared each sample; the quests and cache are read only when they took a write.
     */
    private FeedTick.More more(Player p, int i, boolean fresh) {
        Probed c = probed[i];
        if (fresh || c == null || c.who != p) {
            c = probed[i] = new Probed(p, probeGen[i]);
            fresh = true;
        }
        int parts = 0;
        if (fresh || !Arrays.equals(p.level, c.level) || !Arrays.equals(p.maxLevel, c.max) || !Arrays.equals(p.xp, c.xp)) {
            c.level = p.level.clone();
            c.max = p.maxLevel.clone();
            c.xp = p.xp.clone();
            parts |= FeedWire.DETAIL_SKILLS;
        }
        long questWrites = p.questWrites();
        if (questWrites != c.questWrites) {
            c.questWrites = questWrites;
            int[] quests = quests(p);
            if (fresh || !Arrays.equals(quests, c.quests)) {
                c.quests = quests;
                parts |= FeedWire.DETAIL_QUESTS;
            }
        }
        long cacheWrites = p.cache.writes();
        if (cacheWrites != c.cacheWrites || p.lastSpellCast != c.lastSpellCast || p.openPkPoints != c.openPkPoints) {
            c.cacheWrites = cacheWrites;
            c.lastSpellCast = p.lastSpellCast;
            c.openPkPoints = p.openPkPoints;
            Object[] cache = cache(p);
            if (fresh || !Arrays.equals(cache, c.cache)) {
                c.cache = cache;
                parts |= FeedWire.DETAIL_CACHE;
            }
        }
        if (fresh || p.fatigue != c.fatigue) {
            c.fatigue = p.fatigue;
            parts |= FeedWire.DETAIL_FATIGUE;
        }
        if (equipmentTab && (fresh || !wears(p.equipment, c.equipment))) {
            c.equipment = equipment(p.equipment);
            parts |= FeedWire.DETAIL_EQUIPMENT;
        }
        if (parts == 0) {
            return null;
        }
        boolean skills = (parts & FeedWire.DETAIL_SKILLS) != 0;
        return new FeedTick.More(c.gen, parts, skills ? c.level : null, skills ? c.max : null, skills ? c.xp : null,
                (parts & FeedWire.DETAIL_QUESTS) != 0 ? c.quests : null, (parts & FeedWire.DETAIL_CACHE) != 0 ? c.cache : null,
                c.fatigue, (parts & FeedWire.DETAIL_EQUIPMENT) != 0 ? c.equipment : null);
    }

    /** {@code p}'s quests' ids and stages in pairs, ascending by id. */
    private static int[] quests(Player p) {
        int[] out = new int[2 * p.quests.size()];
        int k = 0;
        for (Map.Entry<Integer, Integer> q : p.quests.entrySet()) {
            out[k++] = q.getKey();
            out[k++] = q.getValue();
        }
        return out;
    }

    /**
     * {@code p}'s cache as a save writes it ({@code Logins.rowOf}): without the user's flags, with its open PK points where
     * the world keeps them and its last spell's time; keys and values in pairs, ascending by key, a value of a type no
     * save keeps as its string as the store writes it.
     */
    private Object[] cache(Player p) {
        java.util.TreeMap<String, Object> m = new java.util.TreeMap<>(p.cache);
        m.keySet().removeAll(fastrsc.server.persist.CharacterStore.Flag.NAMES);
        if (openPkPoints) {
            m.put("openpk_points", p.openPkPoints);
        }
        m.put("last_spell_cast", p.lastSpellCast);
        Object[] out = new Object[2 * m.size()];
        int k = 0;
        for (Map.Entry<String, Object> e : m.entrySet()) {
            out[k++] = e.getKey();
            Object v = e.getValue();
            out[k++] = v instanceof Integer || v instanceof Long || v instanceof Boolean || v instanceof String ? v : String.valueOf(v);
        }
        return out;
    }

    /** Whether {@code worn}'s items are those of {@code copy}, as {@link #equipment} lays them out. */
    private static boolean wears(Item[] worn, int[] copy) {
        int k = 0;
        for (int s = 0; s < worn.length; s++) {
            Item it = worn[s];
            if (it == null) {
                continue;
            }
            if (k + 4 > copy.length || copy[k] != s || copy[k + 1] != it.id || copy[k + 2] != Math.max(0, it.amount)
                    || copy[k + 3] != (it.noted ? FeedTick.DETAIL_NOTED : 0)) {
                return false;
            }
            k += 4;
        }
        return k == copy.length;
    }

    /** The items of {@code worn}, by slot: its slot, id, amount and {@link FeedTick#DETAIL_NOTED} bit, four ints each. */
    private static int[] equipment(Item[] worn) {
        int n = 0;
        for (Item it : worn) {
            n += it != null ? 1 : 0;
        }
        int[] out = new int[4 * n];
        int k = 0;
        for (int s = 0; s < worn.length; s++) {
            Item it = worn[s];
            if (it != null) {
                out[k++] = s;
                out[k++] = it.id;
                out[k++] = Math.max(0, it.amount);
                out[k++] = it.noted ? FeedTick.DETAIL_NOTED : 0;
            }
        }
        return out;
    }

    /** {@code items} into {@link #inv} (the inventory's, {@code carried}) or {@link #bank}, three ints each; their count. */
    private int items(List<Item> items, boolean carried) {
        int n = items.size();
        int[] into = carried ? inv : bank;
        if (3 * n > into.length) {
            into = Arrays.copyOf(into, Math.max(into.length * 2, 3 * n));
            if (carried) {
                inv = into;
            } else {
                bank = into;
            }
        }
        for (int k = 0; k < n; k++) {
            Item it = items.get(k);
            into[3 * k] = it.id;
            into[3 * k + 1] = Math.max(0, it.amount);
            into[3 * k + 2] = (it.noted ? FeedTick.DETAIL_NOTED : 0) | (it.wielded ? FeedTick.DETAIL_WIELDED : 0);
        }
        return n;
    }

    /** {@code p}'s appearance token and worn-items token (null for nothing worn) as the world feed shows them now. */
    public static String[] shown(GameWorld world, Player p) {
        int[] look = new int[fastrsc.server.player.Look.LENGTH];
        fastrsc.server.player.Look.of(p, look, 0);
        int[] gear = new int[2 * FeedTick.EQUIP_SLOTS];
        equipped(world, world.config.custom().wantEquipmentTab(), p, gear);
        return new String[] {fastrsc.server.player.Look.token(look, 0, p.possessing == null), WorldFeed.worn(gear, 0)};
    }

    /**
     * What {@code p} wears into {@code into}, by the equipment tab's slots: on a world with the tab its equipment, each at
     * its slot, which is its definition's wield position (Equipment.java:88); else each wielded inventory item at its
     * definition's wield position (EntityHandler.java:387, {@code wearSlot}).
     */
    private static void equipped(GameWorld world, boolean equipmentTab, Player p, int[] into) {
        for (int s = 0; s < into.length; s += 2) {
            into[s] = -1;
            into[s + 1] = 0;
        }
        if (equipmentTab) {
            Item[] worn = p.equipment;
            for (int s = 0; s < worn.length; s++) {
                if (worn[s] != null) {
                    wear(world, into, s, worn[s]);
                }
            }
            return;
        }
        List<Item> carried = p.inventory;
        for (int k = 0, n = carried.size(); k < n; k++) {
            Item it = carried.get(k);
            if (it.wielded) {
                wear(world, into, world.image.definitions().item(it.id).wornItemIndex(), it);
            }
        }
    }

    /**
     * {@code it} at the tab slot of wield position {@code at}; its amount the stack's when it stacks (ammo, darts), else 1.
     * Items whose positions share a slot conflict (ItemAffectedTypes.xml, Equipment.java:529-543: a large helm unequips a
     * medium one, a plate body a chain one, plate legs a skirt), so a slot holds one; the first is kept.
     */
    private static void wear(GameWorld world, int[] into, int at, Item it) {
        if (at < 0 || at >= TAB_SLOT.length) {
            return;
        }
        int s = 2 * TAB_SLOT[at];
        if (into[s] >= 0) {
            return;
        }
        into[s] = it.id;
        into[s + 1] = it.amount == 1 || world.image.definitions().item(it.id).isStackable() ? it.amount : 1;
    }

    /** Opted out of the public map: the user's {@code map_hidden}, or upstream's hide status. */
    private static boolean hidden(Player p) {
        return p.flags.mapHidden() || hidesStatus(p);
    }

    /** Upstream's hide status set (Player.java:586-588). */
    private static boolean hidesStatus(Player p) {
        Object hide = p.cache.get(HIDE_ONLINE);
        return hide instanceof Integer n && n != 0 || hide instanceof String s && !s.equals("0");
    }

    /** {@code Formulae.getCombatlevel}, as the appearance block shows it; -1 on a world whose formula is not modelled. */
    private int combatLevel(Player p) {
        try {
            return fastrsc.server.view.ViewUpdater.combatLevel(world, p);
        } catch (UnsupportedOperationException e) {
            return -1;
        }
    }

    /** The mob's line over its head this tick, as others see it; null for none, or a muted one. */
    private static String overhead(Mob m) {
        Mob.ChatLine c = m.chat;
        return c == null || c.muted() ? null : c.message();
    }

    /** {@link FeedTick#TYPED_LINE} when the mob's line this tick was typed in public chat, else 0. */
    private static int typed(Mob m) {
        Mob.ChatLine c = m.chat;
        return c != null && c.typed() ? FeedTick.TYPED_LINE : 0;
    }

    /** The NPC slot {@code i} at a sampled tick's cleanup: its NPC, or null. */
    public void npc(int i, Npc n) {
        if (t == null) {
            return;
        }
        try {
            recordNpc(i, n);
        } catch (RuntimeException e) {
            failed(e);
        }
    }

    private void recordNpc(int i, Npc n) {
        if (n == null || n.removed || n.index != i) {
            if (nWho[i] != null) {
                nWho[i] = null;
                t.npcGone(i);
            }
            return;
        }
        projectile(n, true);
        boolean fresh = nWho[i] != n;
        int hits = n.level[Npc.HITS];
        int maxHits = n.maxLevel[Npc.HITS];
        int bits = (n.inCombat() ? FeedTick.IN_COMBAT : 0) | (n.teleporting ? FeedTick.TELEPORTING : 0)
                | (n.respawning ? FeedTick.RESPAWNING : 0);
        int b = i * NL;
        int[] last = nLast;
        String line = overhead(n);
        int opponent = mobRef(n.opponent);
        if (!full && !fresh && last[b] == n.x && last[b + 1] == n.y && last[b + 2] == n.sprite && last[b + 3] == hits
                && last[b + 4] == maxHits && last[b + 5] == bits && n.damageUpdate == Mob.NO_DAMAGE && n.chat == null
                && nMove[i] == n.lastMove && last[b + 6] == opponent) {
            return;
        }
        nMove[i] = n.lastMove;
        nWho[i] = n;
        last[b] = n.x;
        last[b + 1] = n.y;
        last[b + 2] = n.sprite;
        last[b + 3] = hits;
        last[b + 4] = maxHits;
        last[b + 5] = bits;
        last[b + 6] = opponent;
        int o = t.addNpc();
        int[] r = t.npc;
        t.npcLong[(o / FeedTick.NPC) * FeedTick.NPC_LONGS] = n.lastMove;
        r[o + FeedTick.N_INDEX] = i;
        r[o + FeedTick.N_ID] = n.id;
        r[o + FeedTick.N_X] = n.x;
        r[o + FeedTick.N_Y] = n.y;
        r[o + FeedTick.N_SPRITE] = n.sprite;
        r[o + FeedTick.N_HITS] = hits;
        r[o + FeedTick.N_MAX_HITS] = maxHits;
        r[o + FeedTick.N_COMBAT] = n.def.combatLevel();
        r[o + FeedTick.N_BITS] = bits | (fresh ? FeedTick.NEW : 0) | typed(n);
        r[o + FeedTick.N_DAMAGE] = n.damageUpdate;
        r[o + FeedTick.N_LINE] = lineBits(n, false);
        r[o + FeedTick.N_LINE_TO] = lineTo(n);
        r[o + FeedTick.N_OPPONENT] = opponent;
        int refs = (o / FeedTick.NPC) * FeedTick.NPC_REFS;
        t.npcRefs[refs] = n.def.name();
        t.npcRefs[refs + 1] = line;
    }

    /**
     * The projectile {@code m} launched this tick, as the game's clients are sent it: only when its caster and its
     * victim are both in the world (ViewUpdater's test).
     */
    private void projectile(Mob m, boolean npc) {
        Mob.Projectile shot = m.projectile;
        if (shot == null || m.index() < 0 || shot.victim().index() < 0) {
            return;
        }
        t.projectile((npc ? 1 : 0) | (shot.victim() instanceof Npc ? 2 : 0), m.index(), shot.victim().index(), shot.type());
    }

    /** The sampled tick's cleanup has walked every player and NPC: the players gone, the ground items, the chat, handed over. */
    public void end() {
        if (t == null) {
            return;
        }
        try {
            for (int i = 0; i < pHigh; i++) {
                if (pWho[i] != null && pLast[i * PL + 7] != sample) {
                    pWho[i] = null;
                    t.playerGone(i);
                }
                if (i < dWho.length && dWho[i] != null && pLast[i * PL + 7] != sample) {
                    dWho[i] = null;
                    dInv[i] = null;
                    dBank[i] = null;
                }
            }
            items();
            scenery();
            for (int c = 0; c < chat.size(); c += 5) {
                String kind = (String) chat.get(c);
                String from = (String) chat.get(c + 1);
                String to = (String) chat.get(c + 3);
                String text = (String) chat.get(c + 4);
                Heard sent = heard.get(lineKey(kind, from, to, text));
                t.chat(kind, from, (Integer) chat.get(c + 2), to, text, sent == null ? NO_ONE : sent.distinctSorted());
            }
            chat.clear();
            forgetHeard();
            // A bubble the client has stopped drawing by now (the feed's thread fell behind) is not sent; one of a tick
            // between two samples always is.
            long shownTicks = Math.max(interval, (BUBBLE_SHOWN_MS + world.gameTick - 1) / world.gameTick);
            for (int i = 0; i < bubbleCount; i++) {
                if (t.tick - bubbleTicks[i] <= shownTicks) {
                    t.bubble(bubbles, i * FeedTick.BUBBLE);
                }
            }
            bubbleCount = 0;
            t.timed(timed, timedCount);
            t.memory(memory, memoryCount);
            timedCount = 0;
            memoryCount = 0;
            if (engine != null) {
                engine.sample(t);
            }
        } catch (RuntimeException e) {
            failed(e);
            return;
        }
        FeedTick done = t;
        t = null;
        full = false;
        handoff.give(done);
    }

    private void items() {
        List<GroundItem> journal = world.ground.journal;
        if (full) {
            journal.clear();
            privates.clear();
            privateItems.clear();
            IdentityHashMap<GroundItem, Integer> keys = new IdentityHashMap<>();
            // In the world's tile order, not the map's: the hosted engine's sections are recorded and replayed.
            List<GroundItem> order = new ArrayList<>();
            world.ground.forEachTile((tile, items) -> {
                for (GroundItem g : items) {
                    Integer k = itemKeys.get(g);
                    keys.put(g, k != null ? k : itemKey(itemKeys));
                    order.add(g);
                }
            });
            itemKeys = keys;
            for (GroundItem g : order) {
                item(g, keys.get(g));
            }
            return;
        }
        for (int j = 0, n = journal.size(); j < n; j++) {
            GroundItem g = journal.get(j);
            Integer k = itemKeys.get(g);
            if (g.removed) {
                if (k != null) {
                    itemKeys.remove(g);
                    t.itemGone(k);
                }
            } else {
                if (k == null) {
                    k = itemKey(itemKeys);
                    itemKeys.put(g, k);
                }
                item(g, k);
            }
        }
        journal.clear();
        long now = world.gameTime();
        while (!privates.isEmpty() && privates.peek().from() <= now) {
            GroundItem g = privates.poll().item();
            privateItems.remove(g);
            Integer k = itemKeys.get(g);
            if (k != null && !g.removed) {
                item(g, k);
            }
        }
    }

    /**
     * The places the journal names since the last sample, each once, that changed against the boot or back to it; in a
     * full sample every place that differs. A place is read only when an object there was registered or unregistered.
     */
    private void scenery() {
        settle(!full);
        if (full) {
            for (Map.Entry<Long, Integer> e : changed.entrySet()) {
                scenery(e.getKey(), e.getValue());
            }
        }
    }

    /**
     * Each place the journal names, once, noted against the boot, then the journal emptied, so a place a failure left
     * unnoted is noted at the next sample; with {@code emit}, a record for each that changed. A record that fails leaves
     * the sample failed and the next one full ({@link #failed}), which holds every place that differs.
     */
    private void settle(boolean emit) {
        List<WorldObject> journal = world.sceneryChanges.journal;
        int n = journal.size();
        if (places.length < n) {
            places = new long[Math.max(n, places.length * 2)];
        }
        for (int j = 0; j < n; j++) {
            places[j] = place(journal.get(j));
        }
        Arrays.sort(places, 0, n);
        int moved = 0;
        for (int j = 0; j < n; j++) {
            long at = places[j];
            if ((j == 0 || places[j - 1] != at) && note(at)) {
                places[moved++] = at;
            }
        }
        journal.clear();
        if (emit) {
            for (int j = 0; j < moved; j++) {
                Integer now = changed.get(places[j]);
                scenery(places[j], now == null ? booted(places[j]) : now);
            }
        }
    }

    /** Place {@code at}'s record: the object there now, {@code now}, and the one booted there. */
    private void scenery(long at, int now) {
        int kind = (int) (at >>> 48);
        String name = null;
        if (now != FeedTick.SC_NONE) {
            int id = now >>> 3;
            name = kind == 0 ? world.image.definitions().scenery(id).name() : world.image.definitions().boundary(id).name();
        }
        t.scenery(kind, (int) (at >>> 20 & 0xFFFFF), (int) (at & 0xFFFFF), (int) (at >>> 40 & 7), now, booted(at), name);
    }

    /**
     * A key no item of {@code held} has: the next of a count that wraps to 0 past {@code Integer.MAX_VALUE}, the feed's
     * keys being whole numbers from 0, and skips a key an item still holds once it has wrapped.
     */
    private int itemKey(IdentityHashMap<GroundItem, Integer> held) {
        while (true) {
            int k = nextItemKey;
            nextItemKey = (nextItemKey + 1) & Integer.MAX_VALUE;
            if (nextItemKey == 0) {
                itemKeysWrapped = true;
            }
            if (!itemKeysWrapped || !holds(held, k)) {
                return k;
            }
        }
    }

    /** Whether an item of {@code held} has key {@code k}; the map's own lookup compares values by identity. */
    private static boolean holds(IdentityHashMap<GroundItem, Integer> held, int k) {
        for (int v : held.values()) {
            if (v == k) {
                return true;
            }
        }
        return false;
    }

    private void item(GroundItem g, int key) {
        int o = t.addItem();
        int[] r = t.item;
        r[o + FeedTick.G_KEY] = key;
        r[o + FeedTick.G_ID] = g.id;
        r[o + FeedTick.G_X] = g.x;
        r[o + FeedTick.G_Y] = g.y;
        r[o + FeedTick.G_AMOUNT] = g.amount;
        r[o + FeedTick.G_NOTED] = g.noted ? 1 : 0;
        // The game time the update pass reads (ViewUpdater.itemInvisibleTo), the same all tick: the bit is on from the
        // tick another player's view adds it.
        long from = fastrsc.server.view.ViewUpdater.itemVisibleFrom(world, g, null);
        boolean seenByAll = world.gameTime() >= from;
        r[o + FeedTick.G_PUBLIC] = seenByAll ? 1 : 0;
        r[o + FeedTick.G_OWNER_ONLY] = fastrsc.server.view.ViewUpdater.itemOwnerOnly(world, g.id) ? 1 : 0;
        long[] l = t.itemLong;
        int lo = (o / FeedTick.ITEM) * FeedTick.ITEM_LONGS;
        l[lo + FeedTick.GL_OWNER] = g.owner;
        l[lo + FeedTick.GL_KILLER] = g.killerHash;
        l[lo + FeedTick.GL_KILLED_BY] = g.killedByMob;
        l[lo + FeedTick.GL_SPAWNED] = g.spawnedTime;
        l[lo + FeedTick.GL_PUBLIC_FROM] = from;
        if (!seenByAll && from != Long.MAX_VALUE && privateItems.add(g)) {
            privates.add(new Private(from, g));
        }
    }

    /**
     * A game log row as it is added: its public, private and global chat for the next sample. Upstream's paths log public
     * chat to {@code chat_logs} (ChatHandler.java:76-84), content's {@code ::g} and {@code ::pk} there too with their
     * prefixes (RegularPlayer.java), and private messages and global chat to {@code private_message_logs}, global chat's
     * receiver {@code Global$} (World.java:1089-1104).
     */
    public void logged(GameLogRow row) {
        switch (row.table()) {
            case CHAT_LOGS -> {
                String text = String.valueOf(row.values().get(1));
                boolean global = text.startsWith("(Global) ") || text.startsWith("(PKing) ");
                said(global ? FeedTick.GLOBAL : FeedTick.PUBLIC, String.valueOf(row.values().get(0)), null, text);
            }
            case PRIVATE_MESSAGE_LOGS -> {
                String to = String.valueOf(row.values().get(2));
                boolean global = to.equals("Global$");
                said(global ? FeedTick.GLOBAL : FeedTick.PRIVATE, String.valueOf(row.values().get(0)), global ? null : to,
                        String.valueOf(row.values().get(1)));
            }
            default -> {}
        }
    }

    /** A line {@code from} said in the clan {@code clan}, for the next sample. */
    public void clanChat(Player from, String clan, String text) {
        said(FeedTick.CLAN, from.username, clan, text);
    }

    /**
     * A teleport or telegrab bubble sent at tile {@code x}, {@code y} this tick, for the next sample (ActionSender.java:1659-1664):
     * a telegrab's or Iban's magic's when {@code grab}, else a teleport's. {@code about} is the player it gives away: the
     * one teleporting, casting or acted on, or for a bubble sent a player at a time, the one sent it. The bubble takes the
     * hiding bits of the flags column from it, {@link WorldFeed#OPTED_OUT} and {@link WorldFeed#HIDDEN_STAFF}, and
     * {@link WorldFeed#WILDERNESS} when either it or the bubble is in the wilderness; and its tile, which the map service
     * hides more than the wilderness around. A bubble sent a player at a time is a bubble for each.
     */
    public void bubble(Player about, int x, int y, boolean grab) {
        if (owner != null && Thread.currentThread() != owner) {
            return;
        }
        if (x < 0 || y < 0) {
            return;
        }
        if (bubbleCount >= CHAT_HELD) {
            if (bubblesDropped++ % 10_000 == 0) {
                log.accept("world feed: " + bubblesDropped + " bubbles dropped, the feed's thread behind");
            }
            return;
        }
        int flags = (hidden(about) ? WorldFeed.OPTED_OUT : 0) | (about.cacheBool(INVISIBLE, false) ? WorldFeed.HIDDEN_STAFF : 0)
                | (fastrsc.server.npc.NpcAi.inWilderness(x, y) || fastrsc.server.npc.NpcAi.inWilderness(about.x, about.y)
                        ? WorldFeed.WILDERNESS : 0);
        if ((bubbleCount + 1) * FeedTick.BUBBLE > bubbles.length) {
            bubbles = Arrays.copyOf(bubbles, bubbles.length * 2);
            bubbleTicks = Arrays.copyOf(bubbleTicks, bubbleTicks.length * 2);
        }
        bubbleTicks[bubbleCount] = lastBegun;
        int b = bubbleCount++ * FeedTick.BUBBLE;
        bubbles[b + FeedTick.B_X] = x;
        bubbles[b + FeedTick.B_Y] = y;
        bubbles[b + FeedTick.B_KIND] = grab ? 1 : 0;
        bubbles[b + FeedTick.B_FLAGS] = flags;
        bubbles[b + FeedTick.B_ABOUT_X] = Math.max(0, about.x);
        bubbles[b + FeedTick.B_ABOUT_Y] = Math.max(0, about.y);
    }

    /**
     * Live tick {@code tick} took {@code nanos} on the game thread, started {@code lateNanos} after it was due and
     * allocated {@code allocated} bytes there (-1 unknown), {@code players} online after it: for the next sample, with
     * the JVM's memory every {@link #memoryEvery} ticks. Game thread, after the tick.
     */
    public void timed(long tick, long nanos, long lateNanos, long allocated, int players) {
        if (timedCount == TIMED_HELD) {
            System.arraycopy(timed, FeedTick.TIMED, timed, 0, (TIMED_HELD - 1) * FeedTick.TIMED);
            timedCount--;
        }
        int b = timedCount++ * FeedTick.TIMED;
        timed[b + FeedTick.T_TICK] = tick;
        timed[b + FeedTick.T_NANOS] = Math.max(0, nanos);
        timed[b + FeedTick.T_LATE] = Math.max(0, lateNanos);
        timed[b + FeedTick.T_ALLOCATED] = allocated < 0 ? -1 : allocated;
        timed[b + FeedTick.T_PLAYERS] = players;
        if (tick % memoryEvery == 0) {
            memory(tick);
        }
    }

    private void memory(long tick) {
        long[] m = memoryRead;
        memorySource.read(m);
        if (collectionsBefore < 0) {
            collectionsBefore = m[2];
            pausedBefore = m[3];
        }
        if (memoryCount == MEMORY_HELD) {
            System.arraycopy(memory, FeedTick.MEMORY, memory, 0, (MEMORY_HELD - 1) * FeedTick.MEMORY);
            memoryCount--;
        }
        int b = memoryCount++ * FeedTick.MEMORY;
        memory[b + FeedTick.M_TICK] = tick;
        memory[b + FeedTick.M_USED] = Math.max(0, m[0]);
        memory[b + FeedTick.M_COMMITTED] = Math.max(0, m[1]);
        memory[b + FeedTick.M_COLLECTIONS] = Math.max(0, m[2] - collectionsBefore);
        memory[b + FeedTick.M_PAUSED_MS] = Math.max(0, m[3] - pausedBefore);
        memory[b + FeedTick.M_LAST_PAUSE_MS] = m[4] < 0 ? -1 : m[4];
        collectionsBefore = m[2];
        pausedBefore = m[3];
    }

    private static final int[] NO_ONE = new int[0];

    /**
     * Player {@code to}'s game client was sent a line of chat: of {@code kind}, from {@code from}, to {@code toName} (a
     * private line's recipient, a clan line's clan, else null) and of {@code text}, each as {@link #logged} and
     * {@link #clanChat} take the line, so the line's sample names the player among those it reached. Game thread; it
     * only observes, and a line it never matches is let go at the sample.
     */
    private void heard(Player to, String kind, String from, String toName, String text) {
        if ((owner != null && Thread.currentThread() != owner) || to.index < 0) {
            return;
        }
        if (heard.size() >= CHAT_HELD) {
            return;
        }
        // A line goes to its readers one after another: its key is made once, not once a reader.
        if (!(kind.equals(lastKind) && Objects.equals(from, lastFrom) && Objects.equals(toName, lastTo)
                && Objects.equals(text, lastText))) {
            lastKind = kind;
            lastFrom = from;
            lastTo = toName;
            lastText = text;
            lastHeard = heardOf(lineKey(kind, from, toName, text));
        }
        lastHeard.add(to.index);
    }

    /** The readers of the line of {@code key}, made empty for a line not heard yet. */
    private Heard heardOf(String key) {
        keysMade++;
        return heard.computeIfAbsent(key, k -> new Heard());
    }

    /** Lines' keys made for {@link #heard}, for the tests. */
    int keysMade;

    private String lastKind = "";
    private String lastFrom;
    private String lastTo;
    private String lastText;
    private Heard lastHeard;

    /**
     * By speaker index, the public line whose readers {@link #publicHeard} holds, and the speaker's name it was keyed
     * by: each viewer's update meets the speakers in its own order, so the lines go to their readers interleaved.
     */
    private Mob.ChatLine[] publicLine = new Mob.ChatLine[2048];
    private String[] publicFrom = new String[2048];
    private Heard[] publicHeard = new Heard[2048];
    private int publicHigh;

    /** {@code to} was sent {@code speaker}'s public chat line this tick, typed and logged as said. */
    public void heardPublic(Player to, Player speaker) {
        Mob.ChatLine line = speaker.chat;
        if (line == null || !line.typed()) {
            return;
        }
        int s = speaker.index;
        if (s < 0 || s >= publicLine.length) {
            heard(to, FeedTick.PUBLIC, speaker.username, null, line.message());
            return;
        }
        if ((owner != null && Thread.currentThread() != owner) || to.index < 0 || heard.size() >= CHAT_HELD) {
            return;
        }
        if (publicLine[s] != line || publicFrom[s] != speaker.username) {
            publicLine[s] = line;
            publicFrom[s] = speaker.username;
            publicHeard[s] = heardOf(lineKey(FeedTick.PUBLIC, speaker.username, null, line.message()));
            publicHigh = Math.max(publicHigh, s + 1);
        }
        publicHeard[s].add(to.index);
    }

    /** The player indices a line was sent to, as a set: a line's readers are handed over each once, ascending. */
    static final class Heard {
        private long[] bits = NONE;

        private static final long[] NONE = {};

        void add(int index) {
            int w = index >>> 6;
            if (w >= bits.length) {
                bits = Arrays.copyOf(bits, Math.max(w + 1, bits.length * 2));
            }
            bits[w] |= 1L << index;
        }

        /** Each index once, ascending. */
        int[] distinctSorted() {
            int n = 0;
            for (long b : bits) {
                n += Long.bitCount(b);
            }
            int[] a = new int[n];
            int m = 0;
            for (int w = 0; w < bits.length; w++) {
                for (long b = bits[w]; b != 0; b &= b - 1) {
                    a[m++] = (w << 6) + Long.numberOfTrailingZeros(b);
                }
            }
            return a;
        }
    }

    /** Forgets every line heard, once the sample has handed them over. */
    private void forgetHeard() {
        heard.clear();
        lastKind = "";
        lastHeard = null;
        Arrays.fill(publicLine, 0, publicHigh, null);
        Arrays.fill(publicFrom, 0, publicHigh, null);
        Arrays.fill(publicHeard, 0, publicHigh, null);
        publicHigh = 0;
    }

    /** {@code to} was sent the private message {@code from} logged to {@code toName}. */
    public void heardPrivate(Player to, String from, String toName, String text) {
        heard(to, FeedTick.PRIVATE, from, toName, text);
    }

    /** {@code to} was sent {@code from}'s global chat line. */
    public void heardGlobal(Player to, String from, String text) {
        heard(to, FeedTick.GLOBAL, from, null, text);
    }

    /** {@code to} was sent {@code from}'s line in the clan {@code clan}. */
    public void heardClan(Player to, String from, String clan, String text) {
        heard(to, FeedTick.CLAN, from, clan, text);
    }

    private static String lineKey(String kind, String from, String to, String text) {
        return kind + '\0' + from + '\0' + (to == null ? "" : to) + '\0' + text;
    }

    private void said(String kind, String from, String to, String text) {
        if (owner != null && Thread.currentThread() != owner) {
            return;
        }
        if (chat.size() >= CHAT_HELD * 5) {
            if (chatDropped++ % 10_000 == 0) {
                log.accept("world feed: " + chatDropped + " chat lines dropped, the feed's thread behind");
            }
            return;
        }
        Player p = world.onlineByName(from);
        chat.add(kind);
        chat.add(from);
        chat.add(p == null ? -1 : p.index);
        chat.add(to);
        chat.add(text);
    }

    private void failed(RuntimeException e) {
        if (engine != null) {
            engine.failed();
        }
        if (failures++ % 1_000 == 0) {
            log.accept("world feed: a sample failed and is dropped, the next one full (" + failures + " so far): " + e);
        }
        if (t != null) {
            handoff.back(t);
            t = null;
        }
        full = true;
    }

    private void grow(int n) {
        int to = Math.max(n, pWho.length * 2);
        pWho = java.util.Arrays.copyOf(pWho, to);
        pLast = java.util.Arrays.copyOf(pLast, to * PL);
        pMove = java.util.Arrays.copyOf(pMove, to);
        pCacheWrites = java.util.Arrays.copyOf(pCacheWrites, to);
        pCacheBits = java.util.Arrays.copyOf(pCacheBits, to);
        pLookPending = java.util.Arrays.copyOf(pLookPending, to);
        pAppearance = java.util.Arrays.copyOf(pAppearance, to);
        pEquip = java.util.Arrays.copyOf(pEquip, to * 2 * FeedTick.EQUIP_SLOTS);
    }
}
