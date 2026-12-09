package fastrsc.server.feed;

import com.sun.net.httpserver.HttpExchange;
import com.sun.net.httpserver.HttpServer;
import fastrsc.server.model.GameWorld;
import java.io.IOException;
import java.io.OutputStream;
import java.nio.charset.StandardCharsets;
import java.security.MessageDigest;
import java.util.ArrayList;
import java.util.Iterator;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.Objects;
import java.util.Set;
import java.util.concurrent.ArrayBlockingQueue;
import java.util.concurrent.ConcurrentHashMap;
import java.util.concurrent.Executors;
import java.util.concurrent.TimeUnit;
import java.util.concurrent.atomic.AtomicBoolean;
import java.util.concurrent.atomic.AtomicLong;
import java.util.function.Consumer;

/**
 * One world's feed of its whole state, for the map service: every player, NPC and ground item, the scenery and
 * boundaries that differ from the world's boot, the chat and the teleport bubbles, as binary
 * frames ({@link FeedWire}) or, asked for, newline-delimited JSON frames, over a long-lived HTTP response, a full snapshot
 * first and a delta for each sample after (docs/deploy.md, The world feed). Each sample is encoded once in each of the
 * two a reader reads. Its own thread takes the samples the game thread hands it ({@link FeedRecorder}),
 * keeps the world as the last sample left it, diffs each sample against it and hands each reader the delta. It holds
 * nothing of the world's but what the samples copied, and the game thread never waits for it: it is reached only
 * through two bounded queues of samples (design §5).
 *
 * <p>A JSON frame is {@code {"e": event, "d": data}}, live-map's {@code Frame}. {@code hello} names the world and the
 * columns; each {@code tick} carries, per class ({@code players}, {@code npcs}, {@code ground}), live-map's
 * {@code WorldPool} delta: {@code u} the rows new to the class or replacing one, {@code p} {@code [key, column, value,
 * ...]} for the columns of a row that changed (null when cleared), {@code r} the keys gone; then {@code chat}, each line
 * {@code {k, f, i, t, m, h}}, {@code h} the keys of the players whose game clients were sent it when known; then
 * {@code bubbles}, each {@code [x, z, kind, flags, x, z]}, the last two the tile of the player it gives away
 * ({@link FeedRecorder#bubble}), present when there are any; then {@code projectiles}, each {@code [class, key,
 * class, key, type]}, the caster's and the victim's class and key and the client's projectile sprite, present when
 * there are any. A frame
 * with {@code "full": true} holds every row under {@code u}. A row's columns are {@code WorldPool}'s, in its order, then
 * the feed's own ({@link #COLUMNS}); trailing nulls are cut.
 *
 * <p>The scenery is two more classes, live-map's {@code WorldPool}'s {@code objects} and {@code walls}, which the bot
 * runner's and the session proxy's maps fill from what their bots see: a row a place whose scenery (or boundary, on
 * its side) is not the one the world booted with, keyed by {@link #objectKey} (its tile and direction), its id the
 * object there now, its name its definition's, and with id -1 the booted object at that key gone. A place holds one
 * row, or two when what stands there now faces another way than the booted one: the new object at its key and the
 * booted one gone from its own. A place back as it booted holds none, so the classes are the overlay on the bake and
 * no history: a fire burnt out leaves no row, a stump grown back into its tree none. A row's flags column carries
 * {@link #WILDERNESS}, which the map service's public view leaves out as it does an NPC's. A binary frame carries them
 * after its memory ({@link FeedWire}).
 *
 * <p>A full snapshot carries no chat and no teleport bubble, and a row's last hit, line over its head and bubble only
 * while the game's client still shows them ({@link #SPLAT_SHOWN_MS}, {@link #LINE_SHOWN_MS}, {@link #BUBBLE_SHOWN_MS});
 * an older one goes as null, as if never said. A row new in a delta is a new mob's, with only what its sample brought, and a patch carries each when it
 * comes, once.
 *
 * <p>A reader that falls more than {@link #READER_FRAMES} frames behind loses what it has not read and is sent a full
 * snapshot next, so no reader is queued for without bound.
 *
 * <p>A reader may watch up to {@link #WATCH_MAX} players ({@code PUT /v1/feed/watch}, naming the reader by the
 * {@code Feed-Reader} header of its stream): it is sent at once, as a frame of its own ({@link FeedWire#DETAILS}, or a
 * JSON {@code details} line), the inventory and bank the last sample left of each player it has just begun to watch;
 * then after each sample's tick frame those of the players it watches that changed in the sample, and a record without
 * a name for one that left the world; after a full snapshot, every watched player's. While any reader reads, the game
 * thread compares every player's inventory and bank at each sampled tick's cleanup with what it last copied and copies
 * only a change, and the feed's thread keeps every player's, so no watch waits for a tick. A watched player's skills,
 * quests, cache, fatigue and, on a world with the equipment tab, equipment are copied likewise, but only while some
 * reader watches it ({@link #probed}): they come with the first sample taken after the watch, unless another reader
 * watches the player already, and every record after a watch's or a full snapshot's carries them whole.
 *
 * <p>A watch may also name up to {@link #VIEW_MAX} players whose views the reader follows: what each one's game client
 * was told is around it, the server's own local lists of players, NPCs and ground items, and the cells within which its
 * client holds the scenery ({@link View}). The game thread copies a viewed player's lists only when they moved, and the
 * reader is sent, as a frame of its own after each sample's tick frame ({@link FeedWire#VIEWS}, or a JSON {@code views}
 * line), the views of the players it follows that the sample changed, a record without lists for one that left the
 * world, and after a full snapshot or a newly followed player's first sample, the view whole.
 */
public final class WorldFeed implements FeedRecorder.Handoff, AutoCloseable {

    /** Samples between the threads: one being filled, one being read, two waiting. */
    static final int SAMPLES = 4;
    /** Frames a reader may be behind before it is sent a full snapshot instead: about 2.7 minutes of 640 ms ticks. */
    static final int READER_FRAMES = 256;
    static final int MAX_READERS = 16;
    /** The most players one reader watches, the most whose views it follows, and the largest watch request's body in bytes. */
    static final int WATCH_MAX = 64;
    static final int VIEW_MAX = 256;
    static final int WATCH_BODY_MAX = 8_192;
    /** The response header naming the stream's reader, which a watch names. */
    static final String READER_HEADER = "Feed-Reader";
    /** The binary frames' media type; {@code ?format=ndjson} asks for the JSON lines instead. */
    static final String BINARY = "application/vnd.fastrsc.world-feed";

    // ---- columns: WorldPool's (live-map), then the feed's ----
    static final int KEY = 0;
    static final int ID = 1;
    static final int X = 2;
    static final int Z = 3;
    static final int NAME = 4;
    static final int DIR = 5;
    static final int IN_COMBAT = 6;
    static final int HP = 7;
    static final int MAX_HP = 8;
    static final int COMBAT = 9;
    static final int LOOK = 10;
    static final int SKULLED = 11;
    static final int DMG = 12;
    static final int DMG_TICK = 13;
    static final int MSG = 14;
    static final int MSG_TICK = 15;
    static final int BUBBLE = 16;
    static final int BUBBLE_TICK = 17;
    static final int FLAGS = 18;
    /** A player's group; a ground item's amount. */
    static final int GROUP = 19;
    static final int AMOUNT = 19;
    static final int NOTED = 20;
    /**
     * A player's worn items, null when none: {@code slot:id:amount} a slot, joined by commas in slot order. The slots are
     * the Coleslaw client's equipment tab's: 0 head, 1 cape, 2 amulet, 3 weapon, 4 body, 5 shield, 6 legs, 7 gloves,
     * 8 boots, 9 ring, 10 ammo ({@link FeedRecorder#TAB_SLOT}); the amount is the stack's for an item that stacks,
     * else 1.
     */
    static final int WORN = 21;
    static final int WIDTH = 22;

    /** The flags column. */
    static final int WILDERNESS = 1;
    static final int OPTED_OUT = 2;
    static final int HIDDEN_STAFF = 4;
    /**
     * The row's line over its head ({@code msg}) was said for it by the server or a plugin: an NPC's line, or a player's
     * side of a dialogue (Functions.java:308, the option chosen at Functions.java:359-361). Without it the line was typed
     * in public chat (ChatHandler.java:55-73), or came from a feed that does not mark its lines. It and {@link #NAMED}
     * describe the row's last line, which a full snapshot may leave out once it is no longer shown.
     */
    static final int DIALOGUE = 8;
    /**
     * A {@link #DIALOGUE} line that holds the name of a player in the world, or of one gone in the last minute, as a
     * word or words of it.
     */
    static final int NAMED = 16;
    private static final int LINE_FLAGS = DIALOGUE | NAMED;
    /**
     * A ground item every player sees: no one's, or one whose owner's time has run out (GroundItem.java:147-166,
     * {@code ViewUpdater.itemVisibleFrom} with no player). Without it the item shows to its owner alone, or to those
     * upstream lets see another's (a party sharing loot, the killer, an iron man at a death pile), or came from a feed
     * that does not mark its items. The bit comes on in the first sample at or after the tick it turns visible to all.
     */
    static final int PUBLIC_ITEM = 32;

    /**
     * How long the game's client shows a line over a head and a bubble, 150 of its 20 ms cycles (PacketHandler.java:1896,
     * 2614, 2644, 2666; mudclient.java:397, 11831-11841), and a hit splat, while its 200-cycle combat timer is above 150
     * (PacketHandler.java:1916, 2686; mudclient.java:6604, 6808).
     */
    static final int LINE_SHOWN_MS = 3_000;
    static final int BUBBLE_SHOWN_MS = 3_000;
    static final int SPLAT_SHOWN_MS = 1_000;
    /**
     * How long a player's name still counts as one after the player leaves the world: a line said as it leaves, or a
     * plugin's line naming it after, is still {@link #NAMED}.
     */
    static final int NAMES_KEPT_MS = 60_000;
    /** The tick of a world whose feed is not told its own: authentic's (game_tick 640). */
    static final int DEFAULT_TICK_MS = 640;

    static final List<String> COLUMNS = List.of("key", "id", "x", "z", "name", "dir", "inCombat", "hp", "maxHp", "combatLvl",
            "appearance", "skulled", "dmg", "dmgTick", "msg", "msgTick", "bubble", "bubbleTick", "flags", "group|amount", "noted", "worn");

    /** What the hello frame names. */
    public record Identity(int world, String realm, String name, int interval) {}

    private final Identity identity;
    private final int tickMs;
    private final Consumer<String> log;
    private final ArrayBlockingQueue<FeedTick> free = new ArrayBlockingQueue<>(SAMPLES);
    private final ArrayBlockingQueue<FeedTick> ready = new ArrayBlockingQueue<>(SAMPLES);
    /** The feed's thread lost its state: the next sample the game thread takes is skipped, and the one after full. */
    private final AtomicBoolean resync = new AtomicBoolean();
    private final Set<Reader> readers = ConcurrentHashMap.newKeySet();
    private final Map<String, Reader> readersById = new ConcurrentHashMap<>();
    private final java.security.SecureRandom readerIds = new java.security.SecureRandom();
    /**
     * The players whose details the game thread copies, as {@link FeedRecorder.Handoff#watched} gives them: every index,
     * under one generation ({@link #EVERY_PLAYER}), while any reader reads, else none.
     */
    private volatile int[] watched = FeedRecorder.NO_WATCH;
    /** Every player index, each under generation 1. */
    private static final int[] EVERY_PLAYER = everyPlayer();
    /** Released for each sample handed over and each watch asked: the feed's thread waits on it. */
    private final java.util.concurrent.Semaphore wake = new java.util.concurrent.Semaphore(0);
    private final AtomicLong samples = new AtomicLong();
    private final AtomicLong resyncs = new AtomicLong();
    private final AtomicLong bytes = new AtomicLong();
    private volatile boolean closing;
    private Thread thread;
    private HttpServer http;
    private byte[] token;

    // ---- the feed thread's: the world as the last sample left it ----
    private final Object[][] players = new Object[2048][];
    private final Object[][] npcs = new Object[GameWorld.NPC_CAPACITY][];
    private final Map<Integer, Object[]> ground = new LinkedHashMap<>();
    /** The scenery and boundaries that differ from the world's boot, by {@link #objectKey}. */
    private final Map<Integer, Object[]> objects = new LinkedHashMap<>();
    private final Map<Integer, Object[]> walls = new LinkedHashMap<>();
    /** Each place that differs ({@link FeedRecorder#place}), and the keys of its rows. */
    private final Map<Long, int[]> placeRows = new java.util.HashMap<>();
    private long tick = -1;
    private byte[] fullFrame;
    private long fullFrameTick = -1;
    private byte[] fullBinary;
    private long fullBinaryTick = -1;
    private final byte[] hello;
    private final byte[] binaryHello;
    /** The keys every binary reader holds, which a binary frame's ranks count among. */
    private final FeedWire.Keys heldPlayers = new FeedWire.Keys();
    private final FeedWire.Keys heldNpcs = new FeedWire.Keys();
    private final FeedWire.Keys heldGround = new FeedWire.Keys();
    private final FeedWire.Keys heldObjects = new FeedWire.Keys();
    private final FeedWire.Keys heldWalls = new FeedWire.Keys();
    /** Per player key, whether the sample's chat carries its line over the head. */
    private final boolean[] overhead = new boolean[2048];
    /** The players' names as {@link #words} gives them, each with how many players bear it. */
    private final Map<String, Integer> names = new java.util.HashMap<>();
    /** The names of players gone from the world, each with the tick it went at, kept {@link #NAMES_KEPT_MS}. */
    private final Map<String, Long> departed = new java.util.HashMap<>();
    /** The most words any name of {@link #names} has had. */
    private int nameWords = 1;
    /** The sample's rows with a new {@link #DIALOGUE} line, checked for names once every row of the sample is in. */
    private final List<Object[]> said = new ArrayList<>();
    /** The last details of each watched player in the world, by index. */
    private final Map<Integer, Details> details = new java.util.HashMap<>();

    /**
     * The players some reader watches, whose details past the inventory and bank the game thread copies: pairs of an
     * index and the generation it was last added under, ascending by index ({@link FeedRecorder.Handoff#probed}).
     */
    private volatile int[] probed = FeedRecorder.NO_WATCH;
    /** The last generation {@link #probed} gave an index; under its own lock, which a new probe is made under. */
    private int probeGens;
    private final Object probing = new Object();
    /** The probe the kept details were last pruned for. */
    private int[] pruned = FeedRecorder.NO_WATCH;

    /**
     * The players some reader follows the view of: pairs of an index and the generation it was last added under,
     * ascending by index ({@link FeedRecorder.Handoff#viewed}).
     */
    private volatile int[] viewed = FeedRecorder.NO_WATCH;
    /** The last generation {@link #viewed} gave an index; under {@link #probing}. */
    private int viewGens;
    /** The last view of each viewed player in the world, by index: the feed thread's. */
    private final Map<Integer, View> views = new java.util.HashMap<>();

    /**
     * A viewed player's view as its game client was told it, or with null lists, the player gone from the world: the
     * cells of 8 by 8 tiles about its own within which its client holds the scenery, the indexes of the players and NPCs
     * in its view and the keys of its ground items, each ascending.
     */
    record View(int key, int cells, int[] players, int[] npcs, int[] ground) {
        static View gone(int key) {
            return new View(key, 0, null, null, null);
        }
    }

    /**
     * A watched player's details, or with a null name, the player gone from the world: its inventory and bank, three ints
     * an item (its id, amount and {@link FeedTick#DETAIL_NOTED} and {@link FeedTick#DETAIL_WIELDED} bits); while probed,
     * as copied under the probe's generation {@code gen}, its skills (current, max level and experience in quarter
     * points, three longs a skill), quests, cache and equipment as {@link FeedTick.More} lays them out, each null and the
     * fatigue -1 until copied; {@code lists} the {@link FeedWire#DETAIL_INV} to {@link FeedWire#DETAIL_EQUIPMENT} bits of
     * the parts its sample changed, which a binary reader is sent alone.
     */
    record Details(int key, String name, int[] inv, int[] bank, long[] skills, int[] quests, Object[] cache, int fatigue,
            int[] equipment, int gen, int lists) {
        static Details gone(int key) {
            return new Details(key, null, new int[0], new int[0], null, null, null, -1, null, 0, FeedWire.DETAIL_BOTH);
        }

        /** The bits of the parts it holds. */
        int held() {
            return FeedWire.DETAIL_BOTH | (skills != null ? FeedWire.DETAIL_SKILLS : 0) | (quests != null ? FeedWire.DETAIL_QUESTS : 0)
                    | (cache != null ? FeedWire.DETAIL_CACHE : 0) | (fatigue >= 0 ? FeedWire.DETAIL_FATIGUE : 0)
                    | (equipment != null ? FeedWire.DETAIL_EQUIPMENT : 0);
        }

        /** Every part it holds, for a reader that holds none. */
        Details whole() {
            return lists == held() ? this : new Details(key, name, inv, bank, skills, quests, cache, fatigue, equipment, gen, held());
        }

        /** Its inventory and bank alone. */
        Details listsOnly() {
            return new Details(key, name, inv, bank, null, null, null, -1, null, 0, lists & FeedWire.DETAIL_BOTH);
        }
    }

    /** A feed with nothing started, of a world of authentic's tick: {@link #step} applies each sample, {@link #subscribe} reads it. */
    WorldFeed(Identity identity, Consumer<String> log) {
        this(identity, DEFAULT_TICK_MS, log);
    }

    /** A feed with nothing started, of a world whose tick is {@code tickMs} long. */
    WorldFeed(Identity identity, int tickMs, Consumer<String> log) {
        this.identity = identity;
        this.tickMs = tickMs;
        this.log = log;
        for (int i = 0; i < SAMPLES; i++) {
            free.add(new FeedTick());
        }
        this.hello = hello(identity, tickMs);
        this.binaryHello = FeedWire.hello(identity, tickMs);
    }

    /** The feed of {@code settings} for a world whose tick is {@code tickMs} long, its thread and its listener started. */
    public static WorldFeed open(FeedSettings settings, Identity identity, int tickMs, Consumer<String> log) throws IOException {
        WorldFeed f = new WorldFeed(identity, tickMs, log);
        f.token = settings.token();
        HttpServer s = HttpServer.create(settings.listen(), 16);
        s.createContext("/v1/feed", f::serve);
        s.createContext("/v1/feed/watch", f::watchRequest);
        s.setExecutor(Executors.newThreadPerTaskExecutor(Thread.ofVirtual().name(identity.name() + " : world feed reader ", 0).factory()));
        f.http = s;
        f.thread = Thread.ofPlatform().name(identity.name() + " : world feed").daemon().start(f::run);
        s.start();
        log.accept("world feed: listening on " + s.getAddress() + ", a sample every " + identity.interval() + " tick(s)");
        return f;
    }

    /** The recorder of {@code world}'s game thread, which hands this feed its samples; {@link #close} closes it. */
    public FeedRecorder recorder(GameWorld world) {
        FeedRecorder r = new FeedRecorder(world, this, identity.interval(), log);
        recorders.add(r);
        return r;
    }

    private final List<FeedRecorder> recorders = new java.util.concurrent.CopyOnWriteArrayList<>();

    public int port() {
        return http.getAddress().getPort();
    }

    /** Samples applied so far. */
    public long samples() {
        return samples.get();
    }

    /** Full snapshots sent to readers that fell behind. */
    public long resyncs() {
        return resyncs.get();
    }

    public int readers() {
        return readers.size();
    }

    // ---- the game thread's side ----

    @Override
    public FeedTick take() {
        if (resync.getAndSet(false)) {
            return null;
        }
        return free.poll();
    }

    @Override
    public void give(FeedTick t) {
        if (!ready.offer(t)) {
            throw new IllegalStateException("a sample more than the feed has");
        }
        wake.release();
    }

    @Override
    public void back(FeedTick t) {
        free.offer(t);
    }

    @Override
    public int[] watched() {
        return watched;
    }

    @Override
    public int[] probed() {
        return probed;
    }

    @Override
    public int[] viewed() {
        return viewed;
    }

    // ---- the feed's thread ----

    private void run() {
        while (!closing) {
            try {
                wake.tryAcquire(200, TimeUnit.MILLISECONDS);
                wake.drainPermits();
                answerWatches();
                for (FeedTick t; (t = ready.poll()) != null; ) {
                    apply(t);
                }
            } catch (InterruptedException e) {
                return;
            } catch (RuntimeException e) {
                log.accept("world feed: answering a watch failed: " + e);
            }
        }
    }

    /** Answers the watches asked, then applies one sample waiting, if any; for a feed with no thread of its own. */
    boolean step() {
        answerWatches();
        FeedTick t = ready.poll();
        if (t == null) {
            return false;
        }
        apply(t);
        return true;
    }

    /**
     * Takes each reader's new watch and sends it at once, as a details frame of its own, what the last sample left of
     * the players it has just begun to watch; one not yet copied (a login since) comes with the next sample. A reader
     * still owed its full snapshot takes its watch with that.
     */
    void answerWatches() {
        for (Reader r : readers) {
            if (r.needsFull) {
                continue;
            }
            int[] want = r.pending.getAndSet(null);
            if (want == null) {
                continue;
            }
            List<Details> out = new ArrayList<>();
            for (int k : want) {
                if (java.util.Arrays.binarySearch(r.watching, k) >= 0) {
                    continue;
                }
                Details d = current(details.get(k));
                if (d != null && d.name() != null) {
                    out.add(d.whole());
                } else {
                    r.fresh.add(k);
                }
            }
            r.watching = want;
            if (!out.isEmpty()) {
                offer(r, r.binary ? FeedWire.details(tick, out) : detailsJson(tick, out));
            }
        }
    }

    /** Queues {@code frame} for {@code r}; a reader too far behind loses what it has not read and is owed a full snapshot. */
    private void offer(Reader r, byte[] frame) {
        if (!r.frames.offer(frame)) {
            r.frames.clear();
            resyncs.incrementAndGet();
            r.needsFull = true;
        }
    }

    private void apply(FeedTick t) {
        // t goes back to the game thread only once every frame of it is made: a full snapshot reads its ticks timed.
        try {
            send(t);
        } finally {
            free.offer(t);
        }
    }

    private void send(FeedTick t) {
        byte[] json = null;
        byte[] binary = null;
        Map<Integer, Details> sampled;
        Map<Integer, View> sampledViews;
        try {
            Sample sample = delta(t);
            sampled = details(t, sample.players().r);
            sampledViews = views(t, sample.players().r);
            boolean wantJson = false;
            boolean wantBinary = false;
            for (Reader r : readers) {
                wantJson |= !r.binary;
                wantBinary |= r.binary;
            }
            json = wantJson ? json(sample, t) : null;
            if (wantBinary) {
                binary = binary(sample, t);
            } else {
                FeedWire.advance(sample.players(), heldPlayers);
                FeedWire.advance(sample.npcs(), heldNpcs);
                FeedWire.advance(sample.ground(), heldGround);
                FeedWire.advance(sample.objects(), heldObjects);
                FeedWire.advance(sample.walls(), heldWalls);
            }
        } catch (RuntimeException e) {
            log.accept("world feed: a sample failed to apply; starting over from a full one: " + e);
            java.util.Arrays.fill(players, null);
            java.util.Arrays.fill(npcs, null);
            ground.clear();
            objects.clear();
            walls.clear();
            placeRows.clear();
            names.clear();
            departed.clear();
            heldPlayers.clear();
            heldNpcs.clear();
            heldGround.clear();
            heldObjects.clear();
            heldWalls.clear();
            details.clear();
            views.clear();
            for (Reader r : readers) {
                r.needsFull = true;
            }
            resync.set(true);
            return;
        }
        samples.incrementAndGet();
        for (Reader r : readers) {
            byte[] delta = r.binary ? binary : json;
            boolean sentFull = false;
            if (r.needsFull || delta == null) {
                if (r.frames.offer(full(r.binary, t))) {
                    r.needsFull = false;
                    sentFull = true;
                }
            } else if (!r.frames.offer(delta)) {
                r.frames.clear();
                resyncs.incrementAndGet();
                r.needsFull = !r.frames.offer(full(r.binary, t));
                sentFull = !r.needsFull;
            }
            if (!r.needsFull) {
                sendDetails(r, sampled, sentFull);
            }
            if (!r.needsFull) {
                sendViews(r, sampledViews, sentFull);
            }
            r.fresh.clear();
            r.viewFresh.clear();
        }
    }

    /**
     * The readers' new views taken, and the views {@code t} brought kept, with a record without lists for each player
     * of {@code gone}, the sample's, that had a view kept. Returns them by index.
     */
    private Map<Integer, View> views(FeedTick t, List<Integer> gone) {
        for (Reader r : readers) {
            int[] want = r.viewPending.getAndSet(null);
            if (want != null) {
                for (int k : want) {
                    if (java.util.Arrays.binarySearch(r.viewing, k) < 0) {
                        r.viewFresh.add(k);
                    }
                }
                r.viewing = want;
            }
        }
        int[] now = viewed;
        Map<Integer, View> out = new java.util.HashMap<>();
        for (int n = 0; n < t.views; n++) {
            int key = t.viewIndex[n];
            if (probeGen(now, key) != t.viewGen[n]) {
                // Copied under a generation since dropped: the game thread copies the view afresh under the new one.
                continue;
            }
            View v = new View(key, t.viewCells[n], t.viewPlayers[n], t.viewNpcs[n], t.viewItems[n]);
            views.put(key, v);
            out.put(key, v);
        }
        views.keySet().removeIf(k -> probeGen(now, k) == 0);
        for (int key : gone) {
            if (!out.containsKey(key) && views.remove(key) != null) {
                out.put(key, View.gone(key));
            }
        }
        return out;
    }

    /**
     * Sends {@code r} the views of the players it follows: after a full snapshot ({@code full}) every one kept, else those
     * {@code sampled} brought and those kept of the players it has just begun to follow.
     */
    private void sendViews(Reader r, Map<Integer, View> sampled, boolean full) {
        if (r.viewing.length == 0) {
            return;
        }
        List<View> out = new ArrayList<>();
        for (int k : r.viewing) {
            View v = full ? views.get(k) : sampled.get(k);
            if (v == null && r.viewFresh.contains(k)) {
                v = views.get(k);
            }
            if (v != null && !(full && v.players() == null)) {
                out.add(v);
            }
        }
        if (out.isEmpty()) {
            return;
        }
        byte[] f = r.binary ? FeedWire.views(tick, out) : viewsJson(tick, out);
        if (!r.frames.offer(f)) {
            r.frames.clear();
            resyncs.incrementAndGet();
            r.needsFull = true;
        }
    }

    /**
     * The JSON {@code views} line of {@code records} at {@code tick}: {@code {"key", "cells", "players", "npcs",
     * "ground"}} each, or {@code {"key", "gone": true}} for a player gone from the world.
     */
    static byte[] viewsJson(long tick, List<View> records) {
        StringBuilder out = new StringBuilder();
        out.append("{\"e\":\"views\",\"d\":{\"tick\":").append(tick).append(",\"players\":[");
        for (int n = 0; n < records.size(); n++) {
            View v = records.get(n);
            out.append(n > 0 ? ",{\"key\":" : "{\"key\":").append(v.key());
            if (v.players() == null) {
                out.append(",\"gone\":true}");
                continue;
            }
            out.append(",\"cells\":").append(v.cells());
            ints(out.append(",\"players\":"), v.players());
            ints(out.append(",\"npcs\":"), v.npcs());
            ints(out.append(",\"ground\":"), v.ground());
            out.append('}');
        }
        out.append("]}}\n");
        return out.toString().getBytes(StandardCharsets.UTF_8);
    }

    private static void ints(StringBuilder out, int[] values) {
        out.append('[');
        for (int i = 0; i < values.length; i++) {
            if (i > 0) {
                out.append(',');
            }
            out.append(values[i]);
        }
        out.append(']');
    }

    /**
     * The readers' new watches taken, what the game thread is to copy set (every player while any reader reads), and the
     * details {@code t} brought kept, with a record without a name for each player of {@code gone}, the sample's, that
     * had details kept. Returns them by index.
     */
    private Map<Integer, Details> details(FeedTick t, List<Integer> gone) {
        for (Reader r : readers) {
            int[] want = r.pending.getAndSet(null);
            if (want != null) {
                for (int k : want) {
                    if (java.util.Arrays.binarySearch(r.watching, k) < 0) {
                        r.fresh.add(k);
                    }
                }
                r.watching = want;
            }
        }
        // The last reader gone, the game thread stops copying; the first back, it copies every player afresh.
        watched = readers.isEmpty() ? FeedRecorder.NO_WATCH : EVERY_PLAYER;
        if (readers.isEmpty()) {
            details.clear();
        }
        int[] probe = probed;
        if (probe != pruned) {
            details.replaceAll((k, d) -> current(d));
            pruned = probe;
        }
        Map<Integer, Details> out = new java.util.HashMap<>();
        for (int n = 0; n < t.details; n++) {
            int o = t.detailAt[n];
            int[] d = t.detail;
            int key = d[o + FeedTick.D_INDEX];
            int invN = d[o + FeedTick.D_INV];
            int b = o + FeedTick.D_INV + 1 + 3 * Math.max(0, invN);
            int bankN = d[b];
            Details was = details.get(key);
            if ((invN == FeedTick.UNCHANGED || bankN == FeedTick.UNCHANGED) && (was == null || was.name() == null)) {
                // The copy the record leaves a list as was let go (every reader gone, or a sample that failed to
                // apply): the next sample is full.
                resync.set(true);
                continue;
            }
            int[] inv = invN == FeedTick.UNCHANGED ? was.inv()
                    : java.util.Arrays.copyOfRange(d, o + FeedTick.D_INV + 1, o + FeedTick.D_INV + 1 + 3 * invN);
            int[] bank = bankN == FeedTick.UNCHANGED ? was.bank() : java.util.Arrays.copyOfRange(d, b + 1, b + 1 + 3 * bankN);
            int lists = (invN == FeedTick.UNCHANGED ? 0 : FeedWire.DETAIL_INV) | (bankN == FeedTick.UNCHANGED ? 0 : FeedWire.DETAIL_BANK);
            int gen = probeGen(probe, key);
            FeedTick.More m = t.detailMore[n];
            if (m != null && (gen == 0 || m.gen() != gen)) {
                // Copied under a probe since dropped: the game thread copies the player afresh under the new one.
                m = null;
            }
            int parts = m == null ? 0 : m.parts();
            boolean kept = gen != 0 && was != null && was.name() != null && was.gen() == gen;
            long[] skills = (parts & FeedWire.DETAIL_SKILLS) != 0 ? skills(m) : kept ? was.skills() : null;
            int[] quests = (parts & FeedWire.DETAIL_QUESTS) != 0 ? m.quests() : kept ? was.quests() : null;
            Object[] cache = (parts & FeedWire.DETAIL_CACHE) != 0 ? m.cache() : kept ? was.cache() : null;
            int fatigue = (parts & FeedWire.DETAIL_FATIGUE) != 0 ? m.fatigue() : kept ? was.fatigue() : -1;
            int[] equipment = (parts & FeedWire.DETAIL_EQUIPMENT) != 0 ? m.equipment() : kept ? was.equipment() : null;
            if ((lists | parts) == 0) {
                continue;
            }
            Details rec = new Details(key, t.detailName[n], inv, bank, skills, quests, cache, fatigue, equipment, gen, lists | parts);
            details.put(key, rec);
            out.put(key, rec);
        }
        for (int key : gone) {
            if (!out.containsKey(key) && details.remove(key) != null) {
                out.put(key, Details.gone(key));
            }
        }
        return out;
    }

    /** Each skill's current level, max level and experience in quarter points as stored, three longs a skill. */
    private static long[] skills(FeedTick.More m) {
        long[] out = new long[3 * m.level().length];
        for (int k = 0; k < m.level().length; k++) {
            out[3 * k] = m.level()[k];
            out[3 * k + 1] = m.max()[k];
            out[3 * k + 2] = fastrsc.server.player.Xp.stored(m.xp()[k]);
        }
        return out;
    }

    /** The generation {@code probe} gives player {@code key}; 0 for one it does not probe. */
    private static int probeGen(int[] probe, int key) {
        int lo = 0;
        int hi = probe.length / 2 - 1;
        while (lo <= hi) {
            int mid = (lo + hi) >>> 1;
            int at = probe[2 * mid];
            if (at < key) {
                lo = mid + 1;
            } else if (at > key) {
                hi = mid - 1;
            } else {
                return probe[2 * mid + 1];
            }
        }
        return 0;
    }

    /** {@code d} without the parts copied under a probe of its player since dropped; null for null. */
    private Details current(Details d) {
        if (d == null || d.name() == null || d.gen() == 0 || d.gen() == probeGen(probed, d.key())) {
            return d;
        }
        return d.listsOnly();
    }

    /**
     * Makes {@link #probed} anew from every reader's watch: an index still watched keeps its generation, one newly
     * watched takes the next.
     */
    private void reprobe() {
        synchronized (probing) {
            java.util.BitSet on = new java.util.BitSet();
            for (Reader r : readers) {
                for (int k : r.asked) {
                    on.set(k);
                }
            }
            int[] was = probed;
            int[] next = new int[2 * on.cardinality()];
            int n = 0;
            int w = 0;
            for (int i = on.nextSetBit(0); i >= 0; i = on.nextSetBit(i + 1)) {
                while (w < was.length && was[w] < i) {
                    w += 2;
                }
                next[n++] = i;
                next[n++] = w < was.length && was[w] == i ? was[w + 1] : ++probeGens;
            }
            if (!java.util.Arrays.equals(next, was)) {
                probed = next;
            }
        }
    }

    /**
     * Makes {@link #viewed} anew from every reader's views: an index still followed keeps its generation, one newly
     * followed takes the next.
     */
    private void review() {
        synchronized (probing) {
            java.util.BitSet on = new java.util.BitSet();
            for (Reader r : readers) {
                for (int k : r.viewAsked) {
                    on.set(k);
                }
            }
            int[] was = viewed;
            int[] next = new int[2 * on.cardinality()];
            int n = 0;
            int w = 0;
            for (int i = on.nextSetBit(0); i >= 0; i = on.nextSetBit(i + 1)) {
                while (w < was.length && was[w] < i) {
                    w += 2;
                }
                next[n++] = i;
                next[n++] = w < was.length && was[w] == i ? was[w + 1] : ++viewGens;
            }
            if (!java.util.Arrays.equals(next, was)) {
                viewed = next;
            }
        }
    }

    private static int[] everyPlayer() {
        int[] w = new int[2 * 2048];
        for (int i = 0; i < 2048; i++) {
            w[2 * i] = i;
            w[2 * i + 1] = 1;
        }
        return w;
    }

    /**
     * Sends {@code r} the details of the players it watches: after a full snapshot ({@code full}) every one kept, else
     * those {@code sampled} brought and those kept of the players it has just begun to watch.
     */
    private void sendDetails(Reader r, Map<Integer, Details> sampled, boolean full) {
        if (r.watching.length == 0) {
            return;
        }
        List<Details> out = new ArrayList<>();
        for (int k : r.watching) {
            Details d = full ? current(details.get(k)) : sampled.get(k);
            if (d == null && r.fresh.contains(k)) {
                d = current(details.get(k));
            }
            if (d != null && !(full && d.name() == null)) {
                out.add(full || r.fresh.contains(k) ? d.whole() : d);
            }
        }
        if (out.isEmpty()) {
            return;
        }
        byte[] f = r.binary ? FeedWire.details(tick, out) : detailsJson(tick, out);
        if (!r.frames.offer(f)) {
            r.frames.clear();
            resyncs.incrementAndGet();
            r.needsFull = true;
        }
    }

    /**
     * The JSON {@code details} line of {@code records} at {@code tick}: each record carries the lists the binary one
     * does, a list left out being as the reader's last record of the player left it.
     */
    static byte[] detailsJson(long tick, List<Details> records) {
        Json j = new Json();
        j.out.append("{\"e\":\"details\",\"d\":{\"tick\":").append(tick).append(",\"players\":[");
        for (int n = 0; n < records.size(); n++) {
            Details d = records.get(n);
            j.out.append(n > 0 ? ",{\"key\":" : "{\"key\":").append(d.key()).append(",\"name\":");
            j.value(d.name());
            if (d.name() != null && (d.lists() & FeedWire.DETAIL_INV) != 0) {
                j.out.append(",\"inv\":");
                items(j, d.inv());
            }
            if (d.name() != null && (d.lists() & FeedWire.DETAIL_BANK) != 0) {
                j.out.append(",\"bank\":");
                items(j, d.bank());
            }
            if (d.name() != null && (d.lists() & FeedWire.DETAIL_SKILLS) != 0) {
                j.out.append(",\"skills\":[");
                long[] k = d.skills();
                for (int i = 0; i < k.length; i += 3) {
                    j.out.append(i > 0 ? ",[" : "[").append(k[i]).append(',').append(k[i + 1]).append(',').append(k[i + 2]).append(']');
                }
                j.out.append(']');
            }
            if (d.name() != null && (d.lists() & FeedWire.DETAIL_QUESTS) != 0) {
                j.out.append(",\"quests\":[");
                int[] q = d.quests();
                for (int i = 0; i < q.length; i += 2) {
                    j.out.append(i > 0 ? ",[" : "[").append(q[i]).append(',').append(q[i + 1]).append(']');
                }
                j.out.append(']');
            }
            if (d.name() != null && (d.lists() & FeedWire.DETAIL_CACHE) != 0) {
                j.out.append(",\"cache\":[");
                Object[] c = d.cache();
                for (int i = 0; i < c.length; i += 2) {
                    j.out.append(i > 0 ? ",[" : "[");
                    j.string((String) c[i]);
                    Object v = c[i + 1];
                    j.out.append(',').append(v instanceof Integer ? 0 : v instanceof Boolean ? 2 : v instanceof Long ? 3 : 1).append(',');
                    j.value(v);
                    j.out.append(']');
                }
                j.out.append(']');
            }
            if (d.name() != null && (d.lists() & FeedWire.DETAIL_FATIGUE) != 0) {
                j.out.append(",\"fatigue\":").append(d.fatigue());
            }
            if (d.name() != null && (d.lists() & FeedWire.DETAIL_EQUIPMENT) != 0) {
                j.out.append(",\"equipment\":[");
                int[] e = d.equipment();
                for (int i = 0; i < e.length; i += 4) {
                    j.out.append(i > 0 ? ",[" : "[").append(e[i]).append(',').append(e[i + 1]).append(',').append(e[i + 2]).append(',')
                            .append(e[i + 3]).append(']');
                }
                j.out.append(']');
            }
            j.out.append('}');
        }
        j.out.append("]}}\n");
        return j.bytes();
    }

    private static void items(Json j, int[] items) {
        j.out.append('[');
        for (int i = 0; i < items.length; i += 3) {
            j.out.append(i > 0 ? ",[" : "[").append(items[i]).append(',').append(items[i + 1]).append(',').append(items[i + 2])
                    .append(']');
        }
        j.out.append(']');
    }

    /**
     * The world as it stands now, every row a new one, as a binary frame or the JSON line, with the ticks timed and the
     * memory read of {@code t}, the sample that brought it there; made once a sample, for the readers that need it.
     */
    private byte[] full(boolean binary, FeedTick t) {
        if (binary ? fullBinaryTick != tick : fullFrameTick != tick) {
            List<Object[]> p = shown(rows(players));
            List<Object[]> n = shown(rows(npcs));
            List<Object[]> g = new ArrayList<>(ground.values());
            if (binary) {
                FeedWire.Buf b = new FeedWire.Buf();
                FeedWire.head(b, tick, true);
                FeedWire.fullSection(b, p, tick);
                FeedWire.fullSection(b, n, tick);
                FeedWire.fullSection(b, g, tick);
                b.newSection();
                // No chat, no teleport bubble and no projectile: a full snapshot carries none.
                b.uvarint(0);
                b.uvarint(0);
                b.uvarint(0);
                FeedWire.ticks(b, t);
                FeedWire.fullSection(b, new ArrayList<>(objects.values()), tick, true);
                FeedWire.fullSection(b, new ArrayList<>(walls.values()), tick, true);
                fullBinary = b.framed();
                fullBinaryTick = tick;
            } else {
                Json j = new Json();
                j.out.append("{\"e\":\"tick\",\"d\":{\"tick\":").append(tick).append(",\"full\":true");
                j.rows("players", p);
                j.rows("npcs", n);
                j.rows("ground", g);
                j.rows("objects", new ArrayList<>(objects.values()));
                j.rows("walls", new ArrayList<>(walls.values()));
                ticks(j, t);
                j.out.append("}}\n");
                fullFrame = j.bytes();
                fullFrameTick = tick;
            }
        }
        return binary ? fullBinary : fullFrame;
    }

    private static List<Object[]> rows(Object[][] byIndex) {
        List<Object[]> rows = new ArrayList<>();
        for (Object[] r : byIndex) {
            if (r != null) {
                rows.add(r);
            }
        }
        return rows;
    }

    /** {@code rows}, each without the hit, line or bubble the game's client no longer shows at this tick. */
    private List<Object[]> shown(List<Object[]> rows) {
        for (int i = 0; i < rows.size(); i++) {
            Object[] r = rows.get(i);
            boolean dmg = stale(r, DMG_TICK, SPLAT_SHOWN_MS);
            boolean msg = stale(r, MSG_TICK, LINE_SHOWN_MS);
            boolean bubble = stale(r, BUBBLE_TICK, BUBBLE_SHOWN_MS);
            if (dmg || msg || bubble) {
                Object[] c = r.clone();
                if (dmg) {
                    c[DMG] = c[DMG_TICK] = null;
                }
                if (msg) {
                    c[MSG] = c[MSG_TICK] = null;
                }
                if (bubble) {
                    c[BUBBLE] = c[BUBBLE_TICK] = null;
                }
                rows.set(i, c);
            }
        }
        return rows;
    }

    /** Whether the event whose tick is in column {@code col} is no longer shown at this tick: {@code shownMs} past. */
    private boolean stale(Object[] row, int col, int shownMs) {
        return row[col] instanceof Long at && (tick - at) * tickMs >= shownMs;
    }

    /** One sample's changes, by class. */
    record Sample(long tick, Delta players, Delta npcs, Delta ground, Delta objects, Delta walls) {}

    /** The sample applied to the state: what it changed. */
    private Sample delta(FeedTick t) {
        tick = t.tick;
        said.clear();
        Delta dp = new Delta();
        Delta dn = new Delta();
        Delta dg = new Delta();
        boolean[] seenPlayers = t.full ? new boolean[players.length] : null;
        boolean[] seenNpcs = t.full ? new boolean[npcs.length] : null;
        for (int i = 0; i < t.players; i++) {
            int o = i * FeedTick.PLAYER;
            int k = t.player[o + FeedTick.P_INDEX];
            Object[] was = players[k];
            Object[] now = player(t, o, i * FeedTick.PLAYER_REFS, was);
            players[k] = now;
            if (was == null || !Objects.equals(was[NAME], now[NAME])) {
                if (was != null) {
                    named(was, -1);
                }
                named(now, 1);
            }
            dp.changed(k, (t.player[o + FeedTick.P_BITS] & FeedTick.NEW) != 0 ? null : was, now);
            if (seenPlayers != null) {
                seenPlayers[k] = true;
            }
        }
        for (int i = 0; i < t.playersGone; i++) {
            int k = t.playerGone[i];
            if (players[k] != null) {
                named(players[k], -1);
                players[k] = null;
                dp.gone(k);
            }
        }
        for (int i = 0; i < t.npcs; i++) {
            int o = i * FeedTick.NPC;
            int k = t.npc[o + FeedTick.N_INDEX];
            Object[] was = npcs[k];
            Object[] now = npc(t, o, i * FeedTick.NPC_REFS, was);
            npcs[k] = now;
            dn.changed(k, (t.npc[o + FeedTick.N_BITS] & FeedTick.NEW) != 0 ? null : was, now);
            if (seenNpcs != null) {
                seenNpcs[k] = true;
            }
        }
        for (int i = 0; i < t.npcsGone; i++) {
            int k = t.npcGone[i];
            if (npcs[k] != null) {
                npcs[k] = null;
                dn.gone(k);
            }
        }
        java.util.Set<Integer> seenItems = t.full ? new java.util.HashSet<>() : null;
        for (int i = 0; i < t.items; i++) {
            int o = i * FeedTick.ITEM;
            int k = t.item[o + FeedTick.G_KEY];
            Object[] now = item(t, o);
            dg.changed(k, ground.put(k, now), now);
            if (seenItems != null) {
                seenItems.add(k);
            }
        }
        for (int i = 0; i < t.itemsGone; i++) {
            int k = t.itemGone[i];
            if (ground.remove(k) != null) {
                dg.gone(k);
            }
        }
        Delta dob = new Delta();
        Delta dw = new Delta();
        java.util.Set<Long> seenPlaces = t.full ? new java.util.HashSet<>() : null;
        for (int i = 0; i < t.sceneries; i++) {
            int o = i * FeedTick.SCENERY;
            int[] r = t.scenery;
            long at = FeedRecorder.place(r[o + FeedTick.S_KIND], r[o + FeedTick.S_X], r[o + FeedTick.S_Y], r[o + FeedTick.S_SIDE]);
            placed(at, r[o + FeedTick.S_KIND], sceneryRows(r, o, t.sceneryName[i]), dob, dw);
            if (seenPlaces != null) {
                seenPlaces.add(at);
            }
        }
        if (t.full) {
            for (Long at : new ArrayList<>(placeRows.keySet())) {
                if (!seenPlaces.contains(at)) {
                    placed(at, (int) (at >>> 48), List.of(), dob, dw);
                }
            }
            for (int k = 0; k < players.length; k++) {
                if (players[k] != null && !seenPlayers[k]) {
                    named(players[k], -1);
                    players[k] = null;
                    dp.gone(k);
                }
            }
            for (int k = 0; k < npcs.length; k++) {
                if (npcs[k] != null && !seenNpcs[k]) {
                    npcs[k] = null;
                    dn.gone(k);
                }
            }
            for (Iterator<Map.Entry<Integer, Object[]>> it = ground.entrySet().iterator(); it.hasNext(); ) {
                Map.Entry<Integer, Object[]> e = it.next();
                if (!seenItems.contains(e.getKey())) {
                    it.remove();
                    dg.gone(e.getKey());
                }
            }
        }
        for (Object[] row : said) {
            if (namesAPlayer((String) row[MSG])) {
                row[FLAGS] = (int) row[FLAGS] | NAMED;
            }
        }
        said.clear();
        if (!departed.isEmpty()) {
            departed.values().removeIf(at -> (tick - at) * tickMs >= NAMES_KEPT_MS);
        }
        return new Sample(t.tick, dp, dn, dg, dob, dw);
    }

    /** {@code row}'s name counted {@code by} more players. */
    private void named(Object[] row, int by) {
        if (!(row[NAME] instanceof String name)) {
            return;
        }
        String w = String.join(" ", words(name));
        if (w.isEmpty()) {
            return;
        }
        if (by > 0) {
            names.merge(w, by, Integer::sum);
            nameWords = Math.max(nameWords, w.split(" ").length);
        } else if (names.computeIfPresent(w, (k, n) -> n + by > 0 ? n + by : null) == null) {
            departed.put(w, tick);
        }
    }

    /**
     * Whether {@code line} holds the name of a player in the world, or one gone within {@link #NAMES_KEPT_MS}, as its
     * words, in any case, whatever stands between them.
     */
    boolean namesAPlayer(String line) {
        String[] w = words(line);
        StringBuilder sb = new StringBuilder();
        for (int i = 0; i < w.length; i++) {
            sb.setLength(0);
            for (int j = i; j < w.length && j - i < nameWords; j++) {
                if (j > i) {
                    sb.append(' ');
                }
                sb.append(w[j]);
                String gram = sb.toString();
                if (names.containsKey(gram) || departed.containsKey(gram)) {
                    return true;
                }
            }
        }
        return false;
    }

    /** {@code s}'s runs of letters and digits, lower case: a name's or a line's words. */
    static String[] words(String s) {
        List<String> out = new ArrayList<>();
        StringBuilder w = new StringBuilder();
        for (int i = 0; i <= s.length(); i++) {
            char c = i < s.length() ? Character.toLowerCase(s.charAt(i)) : ' ';
            if (Character.isLetterOrDigit(c)) {
                w.append(c);
            } else if (!w.isEmpty()) {
                out.add(w.toString());
                w.setLength(0);
            }
        }
        return out.toArray(String[]::new);
    }

    /** A sample's JSON frame, its chat from {@code t}. */
    private static byte[] json(Sample s, FeedTick t) {
        Json j = new Json();
        j.out.append("{\"e\":\"tick\",\"d\":{\"tick\":").append(s.tick());
        j.delta("players", s.players());
        j.delta("npcs", s.npcs());
        j.delta("ground", s.ground());
        j.delta("objects", s.objects());
        j.delta("walls", s.walls());
        if (t.chats > 0) {
            j.out.append(",\"chat\":[");
            for (int c = 0; c < t.chats; c++) {
                int b = c * FeedTick.CHAT_REFS;
                if (c > 0) {
                    j.out.append(',');
                }
                j.out.append("{\"k\":");
                j.string((String) t.chat[b]);
                j.out.append(",\"f\":");
                j.string((String) t.chat[b + 1]);
                if (t.chatFrom[c] >= 0) {
                    j.out.append(",\"i\":").append(t.chatFrom[c]);
                }
                if (t.chat[b + 2] != null) {
                    j.out.append(",\"t\":");
                    j.string((String) t.chat[b + 2]);
                }
                j.out.append(",\"m\":");
                j.string((String) t.chat[b + 3]);
                int[] heard = t.chatHeard[c];
                if (heard != null && heard.length > 0) {
                    j.out.append(",\"h\":[");
                    for (int h = 0; h < heard.length; h++) {
                        j.out.append(h > 0 ? "," : "").append(heard[h]);
                    }
                    j.out.append(']');
                }
                j.out.append('}');
            }
            j.out.append(']');
        }
        if (t.bubbles > 0) {
            j.out.append(",\"bubbles\":[");
            for (int i = 0; i < t.bubbles; i++) {
                int b = i * FeedTick.BUBBLE;
                j.out.append(i > 0 ? ",[" : "[");
                for (int c = 0; c < FeedTick.BUBBLE; c++) {
                    j.out.append(c > 0 ? "," : "").append(t.bubble[b + c]);
                }
                j.out.append(']');
            }
            j.out.append(']');
        }
        if (t.projectiles > 0) {
            j.out.append(",\"projectiles\":[");
            for (int i = 0; i < t.projectiles; i++) {
                int o = i * FeedTick.PROJECTILE;
                int kinds = t.projectile[o + FeedTick.R_KINDS];
                j.out.append(i > 0 ? ",[" : "[")
                        .append((kinds & 1) != 0 ? "\"npcs\"," : "\"players\",")
                        .append(t.projectile[o + FeedTick.R_FROM])
                        .append((kinds & 2) != 0 ? ",\"npcs\"," : ",\"players\",")
                        .append(t.projectile[o + FeedTick.R_TO])
                        .append(',')
                        .append(t.projectile[o + FeedTick.R_TYPE])
                        .append(']');
            }
            j.out.append(']');
        }
        ticks(j, t);
        j.out.append("}}\n");
        return j.bytes();
    }

    /**
     * The sample's live ticks timed, {@code "ticks": [[tick, µs, µs late, KiB allocated or null, players or null], ...]},
     * and its memory read, {@code "memory": [[tick, KiB used, KiB committed, collections, ms paused, last pause's ms or
     * null], ...]}, each when there are any: {@link FeedWire#ticks}'s, with each tick whole.
     */
    private static void ticks(Json j, FeedTick t) {
        if (t.timed > 0) {
            j.out.append(",\"ticks\":[");
            for (int i = 0; i < t.timed; i++) {
                int b = i * FeedTick.TIMED;
                long[] r = t.time;
                j.out.append(i > 0 ? ",[" : "[").append(r[b + FeedTick.T_TICK]).append(',').append(r[b + FeedTick.T_NANOS] / 1_000).append(',')
                        .append(r[b + FeedTick.T_LATE] / 1_000).append(',')
                        .append(r[b + FeedTick.T_ALLOCATED] < 0 ? "null" : Long.toString(r[b + FeedTick.T_ALLOCATED] / 1_024)).append(',')
                        .append(r[b + FeedTick.T_PLAYERS] < 0 ? "null" : Long.toString(r[b + FeedTick.T_PLAYERS])).append(']');
            }
            j.out.append(']');
        }
        if (t.memories > 0) {
            j.out.append(",\"memory\":[");
            for (int i = 0; i < t.memories; i++) {
                int b = i * FeedTick.MEMORY;
                long[] m = t.memory;
                j.out.append(i > 0 ? ",[" : "[").append(m[b + FeedTick.M_TICK]).append(',').append(m[b + FeedTick.M_USED] / 1_024).append(',')
                        .append(m[b + FeedTick.M_COMMITTED] / 1_024).append(',').append(m[b + FeedTick.M_COLLECTIONS]).append(',')
                        .append(m[b + FeedTick.M_PAUSED_MS]).append(',')
                        .append(m[b + FeedTick.M_LAST_PAUSE_MS] < 0 ? "null" : Long.toString(m[b + FeedTick.M_LAST_PAUSE_MS])).append(']');
            }
            j.out.append(']');
        }
    }

    /** A sample's binary frame, its chat from {@code t}, ranked against the keys the readers held before it. */
    private byte[] binary(Sample s, FeedTick t) {
        FeedWire.Buf b = new FeedWire.Buf();
        FeedWire.head(b, s.tick(), false);
        java.util.Arrays.fill(overhead, false);
        int[] heads = FeedWire.chatHeads(t, players, s.tick(), overhead);
        FeedWire.section(b, s.players(), s.tick(), heldPlayers, overhead);
        FeedWire.section(b, s.npcs(), s.tick(), heldNpcs, null);
        FeedWire.section(b, s.ground(), s.tick(), heldGround, null);
        FeedWire.chat(b, t, heads);
        FeedWire.bubbles(b, t);
        FeedWire.projectiles(b, t);
        FeedWire.ticks(b, t);
        FeedWire.section(b, s.objects(), s.tick(), heldObjects, null, true);
        FeedWire.section(b, s.walls(), s.tick(), heldWalls, null, true);
        return b.framed();
    }

    /** The keys the binary readers hold, per class, after the last sample; for tests. */
    List<int[]> heldForTest() {
        return List.of(heldPlayers.toArray(), heldNpcs.toArray(), heldGround.toArray(), heldObjects.toArray(), heldWalls.toArray());
    }

    private Object[] player(FeedTick t, int o, int refs, Object[] was) {
        int[] r = t.player;
        boolean fresh = was == null || (r[o + FeedTick.P_BITS] & FeedTick.NEW) != 0;
        Object[] row = new Object[WIDTH];
        int x = r[o + FeedTick.P_X];
        int y = r[o + FeedTick.P_Y];
        int bits = r[o + FeedTick.P_BITS];
        row[KEY] = r[o + FeedTick.P_INDEX];
        row[ID] = 0;
        row[X] = x;
        row[Z] = y;
        row[NAME] = t.playerRefs[refs];
        row[DIR] = r[o + FeedTick.P_SPRITE];
        row[IN_COMBAT] = (bits & FeedTick.IN_COMBAT) != 0 ? 1 : null;
        row[HP] = r[o + FeedTick.P_HITS];
        row[MAX_HP] = r[o + FeedTick.P_MAX_HITS];
        row[COMBAT] = r[o + FeedTick.P_COMBAT] >= 0 ? r[o + FeedTick.P_COMBAT] : null;
        row[LOOK] = r[o + FeedTick.P_LOOK] != 0 ? fastrsc.server.player.Look.token(r, o + FeedTick.P_WORN, (bits & FeedTick.NO_SPRITES) == 0)
                : fresh ? null : was[LOOK];
        row[SKULLED] = (bits & FeedTick.SKULLED) != 0 ? 1 : null;
        int line = events(row, fresh ? null : was, t.tick, r[o + FeedTick.P_DAMAGE], (String) t.playerRefs[refs + 1], r[o + FeedTick.P_BUBBLE],
                bits);
        int flags = (fastrsc.server.npc.NpcAi.inWilderness(x, y) ? WILDERNESS : 0) | ((bits & FeedTick.OPTED_OUT) != 0 ? OPTED_OUT : 0)
                | ((bits & FeedTick.HIDDEN) != 0 ? HIDDEN_STAFF : 0) | line;
        row[FLAGS] = flags != 0 ? flags : null;
        row[GROUP] = r[o + FeedTick.P_GROUP];
        row[WORN] = r[o + FeedTick.P_EQUIP_SET] != 0 ? worn(r, o + FeedTick.P_EQUIP) : fresh ? null : was[WORN];
        return row;
    }

    /** The {@link #WORN} token of the {@link FeedTick#P_EQUIP} ints at {@code at}; null when nothing is worn. */
    static String worn(int[] r, int at) {
        StringBuilder sb = null;
        for (int s = 0; s < FeedTick.EQUIP_SLOTS; s++) {
            int id = r[at + 2 * s];
            if (id < 0) {
                continue;
            }
            if (sb == null) {
                sb = new StringBuilder(32);
            } else {
                sb.append(',');
            }
            sb.append(s).append(':').append(id).append(':').append(r[at + 2 * s + 1]);
        }
        return sb == null ? null : sb.toString();
    }

    private Object[] npc(FeedTick t, int o, int refs, Object[] was) {
        int[] r = t.npc;
        boolean fresh = was == null || (r[o + FeedTick.N_BITS] & FeedTick.NEW) != 0;
        Object[] row = new Object[WIDTH];
        int x = r[o + FeedTick.N_X];
        int y = r[o + FeedTick.N_Y];
        row[KEY] = r[o + FeedTick.N_INDEX];
        row[ID] = r[o + FeedTick.N_ID];
        row[X] = x;
        row[Z] = y;
        row[NAME] = t.npcRefs[refs];
        row[DIR] = r[o + FeedTick.N_SPRITE];
        row[IN_COMBAT] = (r[o + FeedTick.N_BITS] & FeedTick.IN_COMBAT) != 0 ? 1 : null;
        row[HP] = r[o + FeedTick.N_HITS];
        row[MAX_HP] = r[o + FeedTick.N_MAX_HITS];
        row[COMBAT] = r[o + FeedTick.N_COMBAT];
        int line = events(row, fresh ? null : was, t.tick, r[o + FeedTick.N_DAMAGE], (String) t.npcRefs[refs + 1], -1,
                r[o + FeedTick.N_BITS]);
        int flags = (fastrsc.server.npc.NpcAi.inWilderness(x, y) ? WILDERNESS : 0) | line;
        row[FLAGS] = flags != 0 ? flags : null;
        return row;
    }

    private static Object[] item(FeedTick t, int o) {
        int[] r = t.item;
        Object[] row = new Object[WIDTH];
        int x = r[o + FeedTick.G_X];
        int y = r[o + FeedTick.G_Y];
        row[KEY] = r[o + FeedTick.G_KEY];
        row[ID] = r[o + FeedTick.G_ID];
        row[X] = x;
        row[Z] = y;
        int flags = (fastrsc.server.npc.NpcAi.inWilderness(x, y) ? WILDERNESS : 0) | (r[o + FeedTick.G_PUBLIC] != 0 ? PUBLIC_ITEM : 0);
        row[FLAGS] = flags != 0 ? flags : null;
        row[AMOUNT] = r[o + FeedTick.G_AMOUNT];
        row[NOTED] = r[o + FeedTick.G_NOTED] != 0 ? 1 : null;
        return row;
    }

    /**
     * A key of the {@code objects} and {@code walls} classes, live-map's {@code BotLiveEncoder.objectKey}: the tile and
     * the direction, so the map's keys are the same whatever reports the place.
     */
    static int objectKey(int x, int z, int dir) {
        return ((x & 0x1FFF) << 16) | ((z & 0x1FFF) << 3) | (dir & 0x7);
    }

    /**
     * The rows of a place's record at {@code o}: the object there now, at its tile and direction; and with id -1, the
     * booted one gone from its tile and direction, when nothing stands there now or what does faces another way. None for
     * a place back as it booted.
     */
    private static List<Object[]> sceneryRows(int[] r, int o, String name) {
        int now = r[o + FeedTick.S_NOW];
        int baked = r[o + FeedTick.S_BAKED];
        if (now == baked) {
            return List.of();
        }
        int x = r[o + FeedTick.S_X];
        int y = r[o + FeedTick.S_Y];
        List<Object[]> out = new ArrayList<>(2);
        if (now != FeedTick.SC_NONE) {
            out.add(sceneryRow(x, y, now >>> 3, now & 7, name));
        }
        if (baked != FeedTick.SC_NONE && (now == FeedTick.SC_NONE || (now & 7) != (baked & 7))) {
            out.add(sceneryRow(x, y, -1, baked & 7, null));
        }
        return out;
    }

    private static Object[] sceneryRow(int x, int y, int id, int dir, String name) {
        Object[] row = new Object[WIDTH];
        row[KEY] = objectKey(x, y, dir);
        row[ID] = id;
        row[X] = x;
        row[Z] = y;
        row[NAME] = name;
        row[DIR] = dir;
        row[FLAGS] = fastrsc.server.npc.NpcAi.inWilderness(x, y) ? WILDERNESS : null;
        return row;
    }

    /** Place {@code at}, of {@code kind}, now holds {@code rows}: the rows it held and holds no more gone, the rest put. */
    private void placed(long at, int kind, List<Object[]> rows, Delta objectsDelta, Delta wallsDelta) {
        Map<Integer, Object[]> cls = kind == 0 ? objects : walls;
        Delta d = kind == 0 ? objectsDelta : wallsDelta;
        int[] keys = new int[rows.size()];
        for (int i = 0; i < keys.length; i++) {
            keys[i] = (int) rows.get(i)[KEY];
        }
        int[] held = placeRows.get(at);
        if (held != null) {
            for (int k : held) {
                if (java.util.Arrays.stream(keys).noneMatch(n -> n == k) && cls.remove(k) != null) {
                    d.gone(k);
                }
            }
        }
        for (Object[] row : rows) {
            int k = (int) row[KEY];
            Object[] was = cls.put(k, row);
            // Another object at the key is a row new to it, as live-map's WorldPool has it.
            d.changed(k, was != null && Objects.equals(was[ID], row[ID]) ? was : null, row);
        }
        if (keys.length == 0) {
            placeRows.remove(at);
        } else {
            placeRows.put(at, keys);
        }
    }

    /**
     * The last damage, line and bubble and the ticks they came at: this sample's, else the row's before. Returns the
     * line's flags: {@link #DIALOGUE} for a new line not typed (its names checked when the sample is in), else the row's
     * before.
     */
    private int events(Object[] row, Object[] was, long tick, int damage, String line, int bubble, int bits) {
        if (damage != fastrsc.server.model.Mob.NO_DAMAGE) {
            row[DMG] = damage;
            row[DMG_TICK] = tick;
        } else if (was != null) {
            row[DMG] = was[DMG];
            row[DMG_TICK] = was[DMG_TICK];
        }
        int lineFlags = 0;
        if (line != null) {
            row[MSG] = line;
            row[MSG_TICK] = tick;
            if ((bits & FeedTick.TYPED_LINE) == 0) {
                lineFlags = DIALOGUE;
                said.add(row);
            }
        } else if (was != null) {
            row[MSG] = was[MSG];
            row[MSG_TICK] = was[MSG_TICK];
            lineFlags = was[FLAGS] instanceof Integer f ? f & LINE_FLAGS : 0;
        }
        if (bubble >= 0) {
            row[BUBBLE] = bubble;
            row[BUBBLE_TICK] = tick;
        } else if (was != null) {
            row[BUBBLE] = was[BUBBLE];
            row[BUBBLE_TICK] = was[BUBBLE_TICK];
        }
        return lineFlags;
    }

    /** One class's changes in a sample: rows new or replacing another mob's, rows changed with what they were, keys gone. */
    static final class Delta {
        final List<Object[]> u = new ArrayList<>();
        final List<Integer> pk = new ArrayList<>();
        final List<Object[]> pWas = new ArrayList<>();
        final List<Object[]> pNow = new ArrayList<>();
        final List<Integer> r = new ArrayList<>();

        void changed(int key, Object[] was, Object[] now) {
            if (was == null) {
                u.add(now);
            } else if (FeedWire.differ(was, now)) {
                pk.add(key);
                pWas.add(was);
                pNow.add(now);
            }
        }

        void gone(int key) {
            r.add(key);
        }

        boolean empty() {
            return u.isEmpty() && pk.isEmpty() && r.isEmpty();
        }
    }

    // ---- readers ----

    /** A reader's frames waiting, at most {@link #READER_FRAMES}. */
    static final class Reader {
        final ArrayBlockingQueue<byte[]> frames;
        /** Whether it reads the binary frames, each after its length; else the JSON lines. */
        final boolean binary;
        /** What a watch names it by: 32 hex digits. */
        final String id;
        volatile boolean needsFull = true;
        /** A watch asked for and not yet taken by the feed's thread: player indexes, ascending and distinct. */
        final java.util.concurrent.atomic.AtomicReference<int[]> pending = new java.util.concurrent.atomic.AtomicReference<>();
        /** The feed thread's: the players it watches, ascending, and those of them it has just begun to watch. */
        int[] watching = FeedRecorder.NO_WATCH;
        /** The players its last watch named, ascending, from the watch on: what {@link #probed} is made of. */
        volatile int[] asked = FeedRecorder.NO_WATCH;
        final Set<Integer> fresh = new java.util.HashSet<>();
        /** The players whose views its last watch named, ascending: what {@link #viewed} is made of. */
        volatile int[] viewAsked = FeedRecorder.NO_WATCH;
        /** Views asked for and not yet taken by the feed's thread. */
        final java.util.concurrent.atomic.AtomicReference<int[]> viewPending =
                new java.util.concurrent.atomic.AtomicReference<>();
        /** The feed thread's: the players whose views it follows, ascending, and those it has just begun to follow. */
        int[] viewing = FeedRecorder.NO_WATCH;

        final Set<Integer> viewFresh = new java.util.HashSet<>();

        Reader(int capacity, boolean binary, String id) {
            this.frames = new ArrayBlockingQueue<>(capacity);
            this.binary = binary;
            this.id = id;
        }
    }

    /** A reader of the feed's JSON frames from the next sample on, a full snapshot first; {@link #unsubscribe} when done. */
    Reader subscribe(int capacity) {
        return subscribe(capacity, false);
    }

    /** A reader of the feed's binary frames or JSON lines, from the next sample on, a full snapshot first. */
    Reader subscribe(int capacity, boolean binary) {
        byte[] id = new byte[16];
        readerIds.nextBytes(id);
        Reader r = new Reader(capacity, binary, java.util.HexFormat.of().formatHex(id));
        readersById.put(r.id, r);
        readers.add(r);
        watched = EVERY_PLAYER;
        return r;
    }

    void unsubscribe(Reader r) {
        readers.remove(r);
        readersById.remove(r.id, r);
        reprobe();
        review();
    }

    /**
     * Sets the players {@code r} watches: indexes from 0 to 2047, at most {@link #WATCH_MAX} of them, any order, repeats
     * counted once. The feed's thread answers it at once with what it keeps of the players newly watched
     * ({@link #answerWatches}).
     */
    void watch(Reader r, int[] players) {
        watch(r, players, r.viewAsked);
    }

    /**
     * {@link #watch(Reader, int[])}, and the players whose views {@code r} follows from the next sample on: at most
     * {@link #VIEW_MAX} of them, any order, repeats counted once.
     */
    void watch(Reader r, int[] players, int[] views) {
        int[] want = java.util.Arrays.stream(players).sorted().distinct().toArray();
        int[] view = java.util.Arrays.stream(views).sorted().distinct().toArray();
        r.asked = want;
        r.viewAsked = view;
        reprobe();
        review();
        r.viewPending.set(view);
        r.pending.set(want);
        wake.release();
    }

    List<Reader> readersForTest() {
        return List.copyOf(readers);
    }

    /** The next sample handed over, taken off the queue; for a test, which then applies it. */
    FeedTick readyForTest() {
        return ready.poll();
    }

    void applyForTest(FeedTick t) {
        apply(t);
    }

    /** The JSON hello frame. */
    byte[] hello() {
        return hello.clone();
    }

    /** The binary hello frame, after its length. */
    byte[] binaryHello() {
        return binaryHello.clone();
    }

    /**
     * {@code GET /v1/feed} with the token: the hello frame, then every frame until the reader goes or the feed stops;
     * binary ({@link FeedWire}, whose hello names its one format) unless {@code ?format=ndjson} asks for the JSON lines.
     */
    private void serve(HttpExchange x) throws IOException {
        try (x) {
            if (!x.getRequestMethod().equals("GET")) {
                x.sendResponseHeaders(405, -1);
                return;
            }
            if (!authorized(x)) {
                x.sendResponseHeaders(401, -1);
                return;
            }
            if (readers.size() >= MAX_READERS) {
                x.sendResponseHeaders(503, -1);
                return;
            }
            String query = x.getRequestURI().getRawQuery();
            List<String> params = query == null ? List.of() : List.of(query.split("&"));
            boolean json = params.contains("format=ndjson");
            // Subscribed before its header goes, so a watch naming it right away finds it.
            Reader r = subscribe(READER_FRAMES, !json);
            try {
                x.getResponseHeaders().set("Content-Type", json ? "application/x-ndjson; charset=utf-8" : BINARY);
                x.getResponseHeaders().set("Cache-Control", "no-store");
                x.getResponseHeaders().set(READER_HEADER, r.id);
                x.sendResponseHeaders(200, 0);
                try (OutputStream out = x.getResponseBody()) {
                    out.write(json ? hello : binaryHello);
                    out.flush();
                    while (!closing) {
                        byte[] f = r.frames.poll(1, TimeUnit.SECONDS);
                        if (f == CLOSED) {
                            break;
                        }
                        if (f != null) {
                            out.write(f);
                            out.flush();
                            bytes.addAndGet(f.length);
                        }
                    }
                } catch (InterruptedException e) {
                    Thread.currentThread().interrupt();
                } catch (IOException e) {
                    // The reader went.
                }
            } finally {
                unsubscribe(r);
            }
        }
    }

    /** Whether the request carries the token, compared in constant time. */
    private boolean authorized(HttpExchange x) {
        String auth = x.getRequestHeaders().getFirst("Authorization");
        byte[] given = auth == null || !auth.startsWith("Bearer ") ? new byte[0]
                : auth.substring("Bearer ".length()).trim().getBytes(StandardCharsets.UTF_8);
        return MessageDigest.isEqual(given, token);
    }

    /**
     * {@code PUT /v1/feed/watch} with the token and {@code {"reader": id, "players": [index, ...], "views": [index,
     * ...]}}, {@code views} left out for none: the players the reader of that {@link #READER_HEADER} watches, and those
     * whose views it follows, from the next sampled tick on, replacing what it watched and followed. 204; 401 without
     * the token; 405 another method; 413 a body over {@link #WATCH_BODY_MAX} bytes, over {@link #WATCH_MAX} players or
     * over {@link #VIEW_MAX} views;
     * 400 a body that does not read or an index out of 0 to 2047; 404 no such reader.
     */
    private void watchRequest(HttpExchange x) throws IOException {
        try (x) {
            if (!authorized(x)) {
                x.sendResponseHeaders(401, -1);
                return;
            }
            if (!x.getRequestMethod().equals("PUT")) {
                x.sendResponseHeaders(405, -1);
                return;
            }
            byte[] body = x.getRequestBody().readNBytes(WATCH_BODY_MAX + 1);
            if (body.length > WATCH_BODY_MAX) {
                x.sendResponseHeaders(413, -1);
                return;
            }
            FeedWatch w;
            try {
                w = FeedWatch.parse(new String(body, StandardCharsets.UTF_8), players.length - 1);
            } catch (IllegalArgumentException e) {
                x.sendResponseHeaders(400, -1);
                return;
            }
            if (w.players().length > WATCH_MAX || w.views().length > VIEW_MAX) {
                x.sendResponseHeaders(413, -1);
                return;
            }
            Reader r = readersById.get(w.reader());
            if (r == null) {
                x.sendResponseHeaders(404, -1);
                return;
            }
            watch(r, w.players(), w.views());
            x.sendResponseHeaders(204, -1);
        }
    }

    private static byte[] hello(Identity id, int tickMs) {
        Json j = new Json();
        j.out.append("{\"e\":\"hello\",\"d\":{\"world\":").append(id.world()).append(",\"realm\":");
        j.string(id.realm());
        j.out.append(",\"name\":");
        j.string(id.name());
        j.out.append(",\"interval\":").append(id.interval()).append(",\"tickMs\":").append(tickMs).append(",\"columns\":[");
        for (int i = 0; i < COLUMNS.size(); i++) {
            if (i > 0) {
                j.out.append(',');
            }
            j.string(COLUMNS.get(i));
        }
        j.out.append("],\"flags\":{\"wilderness\":").append(WILDERNESS).append(",\"optedOut\":").append(OPTED_OUT)
                .append(",\"hiddenStaff\":").append(HIDDEN_STAFF).append(",\"dialogue\":").append(DIALOGUE).append(",\"named\":")
                .append(NAMED).append(",\"publicItem\":").append(PUBLIC_ITEM).append("}}}\n");
        return j.bytes();
    }

    /** What {@link #close} hands each reader's stream to end it now rather than at its next second's wait. */
    private static final byte[] CLOSED = new byte[0];

    @Override
    public void close() {
        closing = true;
        for (Reader r : readers) {
            r.frames.offer(CLOSED);
        }
        if (http != null) {
            http.stop(0);
            // The streams' handlers, their sockets closed, end on their own threads: waited for, so none outlives the feed.
            long until = System.nanoTime() + 2_000_000_000L;
            try {
                while (!readers.isEmpty() && System.nanoTime() < until) {
                    Thread.sleep(5);
                }
            } catch (InterruptedException e) {
                Thread.currentThread().interrupt();
            }
        }
        if (thread != null) {
            thread.interrupt();
            try {
                thread.join(5_000);
            } catch (InterruptedException e) {
                Thread.currentThread().interrupt();
            }
        }
        for (FeedRecorder r : recorders) {
            r.close();
        }
        recorders.clear();
    }

    /** The frames' JSON: numbers, strings, null, and rows with their trailing nulls cut. */
    static final class Json {
        final StringBuilder out = new StringBuilder(256);

        void rows(String cls, List<Object[]> rows) {
            out.append(",\"").append(cls).append("\":{\"u\":[");
            for (int i = 0; i < rows.size(); i++) {
                if (i > 0) {
                    out.append(',');
                }
                row(rows.get(i));
            }
            out.append("]}");
        }

        void delta(String cls, Delta d) {
            if (d.empty()) {
                return;
            }
            out.append(",\"").append(cls).append("\":{");
            boolean first = true;
            if (!d.u.isEmpty()) {
                out.append("\"u\":[");
                for (int i = 0; i < d.u.size(); i++) {
                    if (i > 0) {
                        out.append(',');
                    }
                    row(d.u.get(i));
                }
                out.append(']');
                first = false;
            }
            if (!d.pk.isEmpty()) {
                out.append(first ? "" : ",").append("\"p\":[");
                for (int i = 0; i < d.pk.size(); i++) {
                    if (i > 0) {
                        out.append(',');
                    }
                    Object[] was = d.pWas.get(i);
                    Object[] now = d.pNow.get(i);
                    out.append('[').append(d.pk.get(i));
                    for (int c = 1; c < WIDTH; c++) {
                        if (!Objects.equals(was[c], now[c])) {
                            out.append(',').append(c).append(',');
                            value(now[c]);
                        }
                    }
                    out.append(']');
                }
                out.append(']');
                first = false;
            }
            if (!d.r.isEmpty()) {
                out.append(first ? "" : ",").append("\"r\":[");
                for (int i = 0; i < d.r.size(); i++) {
                    if (i > 0) {
                        out.append(',');
                    }
                    out.append(d.r.get(i));
                }
                out.append(']');
            }
            out.append('}');
        }

        void row(Object[] row) {
            int last = row.length - 1;
            while (last >= 0 && row[last] == null) {
                last--;
            }
            out.append('[');
            for (int c = 0; c <= last; c++) {
                if (c > 0) {
                    out.append(',');
                }
                value(row[c]);
            }
            out.append(']');
        }

        void value(Object v) {
            if (v == null) {
                out.append("null");
            } else if (v instanceof String s) {
                string(s);
            } else {
                out.append(v);
            }
        }

        void string(String s) {
            out.append('"');
            for (int i = 0; i < s.length(); i++) {
                char c = s.charAt(i);
                switch (c) {
                    case '"' -> out.append("\\\"");
                    case '\\' -> out.append("\\\\");
                    case '\n' -> out.append("\\n");
                    case '\r' -> out.append("\\r");
                    case '\t' -> out.append("\\t");
                    default -> {
                        if (c < 0x20) {
                            out.append(String.format("\\u%04x", (int) c));
                        } else {
                            out.append(c);
                        }
                    }
                }
            }
            out.append('"');
        }

        byte[] bytes() {
            return out.toString().getBytes(StandardCharsets.UTF_8);
        }
    }
}
