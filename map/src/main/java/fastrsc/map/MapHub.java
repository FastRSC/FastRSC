package fastrsc.map;

import java.util.ArrayList;
import java.util.HashMap;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.Set;
import java.util.concurrent.ConcurrentHashMap;
import openrsc.livemap.live.WorldWire;
import org.jspecify.annotations.Nullable;
import tools.jackson.databind.ObjectMapper;

/**
 * One JVM's worlds and the viewers of each (docs/2026-11-24-world-map.md §7.3), every viewer watching one world in the
 * scope of its audience: a staff member's ({@link ViewScope#EVERYTHING}, or the {@link StaffScope} of a group kept from
 * some of it) or the anonymous one, or one of those but for the chat its viewer hears ({@link ViewScope#rows}), whose
 * frames differ from the audience's in their chat alone. A viewer is sent its world as binary world frames ({@link
 * WorldWire}), a full seed first, each frame encoded once for the viewers of its audience who hear the same lines,
 * carrying those lines, numbered and each marked as its viewers' scope marks it ({@link ViewScope#distant}), the
 * teleport bubbles it sees ({@link ViewScope#bubble}) and the projectiles between mobs it holds ({@link #shots}), which
 * no seed carries, and the live ticks' times and the memory as its scope gives them ({@link ViewScope#ticks}), of which
 * a seed carries the last {@link FeedWorld#TIMES_KEPT_MS}; and as events {@code chat-history}, the lines it heard before
 * its seed ({@link HeardLine}), {@code worlds}, the JVM's worlds as its audience is listed them ({@link
 * ViewScope#listing}), {@code details}, what the player it inspects holds ({@link #inspect}), or its pointer rests on
 * ({@link #peek}), each time the feed sends it, and for a staff viewer following a character {@code character} ({@link
 * #follow}). The rows of a class its scope gives ids of its own go under them ({@link PublicIds}), shared by the
 * audience's viewers, and so does a line's speaker.
 *
 * <p>A viewer that owns characters ({@link OwnerScope}) shares the anonymous audience's frames whole; the lines that
 * reach its characters and not the anonymous audience follow them in a frame of their own, carrying those lines alone,
 * and the event {@code own} names its characters in the world and where they stand, each time one comes, goes or
 * crosses into another {@link #OWN_CELL}-tile cell.
 *
 * <p>A world's frames are applied and sent under its monitor, and each viewer is sent them under its own, taken
 * after the world's, so a viewer that changes world is sent nothing of the old one after the new one's seed.
 */
public final class MapHub {

    /** Where a viewer's frames and events go: one map link's, or a test's. Its methods may be called on any thread. */
    public interface Sink {
        /** An event, {@code {"e": event, "d": data}}, its data written as JSON already. */
        void event(String event, String data);

        /** A world frame, the same array for every viewer it is sent to: never changed. */
        void frame(byte[] frame);

        /**
         * Ends the viewer: {@code 503} for one to be seeded afresh (its audience made again), any other code for one
         * that is over. Nothing is sent it after.
         */
        void end(int code, String msg);
    }

    /** One viewer and the world it watches. */
    public static final class Watcher {
        final Sink out;
        /** What the viewer is sent: of its audience's frames ({@link #audience}), the chat it hears. */
        volatile ViewScope scope;
        /** The scope of the audience whose frames the viewer shares. */
        volatile ViewScope audience;
        /** The characters it owns, for a viewer that is not staff's; null for staff and the anonymous. */
        final @Nullable OwnerScope own;

        int world = -1;
        /** The feed's key of the player whose details it is sent, -1 for none; and the key it named the player by. */
        long inspected = -1;

        long inspectedAs = -1;
        /** The name it inspects one of its own characters by, when it named it so; else null. */
        @Nullable String inspectedName;
        /**
         * The feed's key of the player the viewer's pointer rests on, watched ahead of a click and sent as it changes,
         * -1 for none; and the key it named the player by.
         */
        long peeked = -1;

        long peekedAs = -1;
        /** The character it follows live, a staff viewer's ({@link #follow}); null for none. */
        @Nullable Follow follow;
        /** Its characters in its world and the cell each stands in, as it was last sent them ({@code own}); null for never. */
        @Nullable Map<String, List<Long>> ownSent;

        Watcher(Sink out, ViewScope scope, @Nullable OwnerScope own) {
            this.out = out;
            this.scope = scope;
            this.own = own;
            ViewScope a = scope;
            while (a.rows() != a) {
                a = a.rows();
            }
            this.audience = a;
        }

        /** The world it watches, -1 for none yet. */
        public synchronized int world() {
            return world;
        }
    }

    /** One audience of a world: its rows as it is sent them, and its viewers. */
    record Audience(ScopedPool pool, List<Watcher> watchers) {}

    /** The tiles a side of the cells the event {@code own} places a character in. */
    public static final int OWN_CELL = 8;

    private final ObjectMapper mapper;
    private final Map<Integer, FeedWorld> worlds = new ConcurrentHashMap<>();
    /**
     * Per world, its audiences: staff's, the anonymous one, then one per staff scope while a viewer of it watches the
     * world, in the order they came, which is the order each change is applied in.
     */
    private final Map<FeedWorld, Map<ViewScope, Audience>> audiences = new ConcurrentHashMap<>();
    /** Per world, its viewers that own characters, by each character's name ({@link ChatLine#name}). */
    private final Map<FeedWorld, Map<String, List<Watcher>>> owners = new ConcurrentHashMap<>();

    private final Set<Watcher> watchers = ConcurrentHashMap.newKeySet();
    /** The viewers following a character ({@link #follow}). */
    private final Set<Watcher> following = ConcurrentHashMap.newKeySet();
    /** Each world's last chat line published: a later one is a viewer's only through its frames, never its history. */
    private final Map<FeedWorld, Long> published = new ConcurrentHashMap<>();

    private final ViewScope anonymous;
    private final PublicIds ids;
    /** The time spent writing frames and deflating them, for the benches. */
    final java.util.concurrent.atomic.LongAdder encodeNanos = new java.util.concurrent.atomic.LongAdder();

    final java.util.concurrent.atomic.LongAdder deflateNanos = new java.util.concurrent.atomic.LongAdder();

    private final java.util.function.Consumer<String> log;

    /** A hub of no world yet ({@link #attach}), whose anonymous viewers are the public's, its failures told {@code log}. */
    public MapHub(ObjectMapper mapper, java.util.function.Consumer<String> log) {
        this(List.of(), ViewScope.PUBLIC, mapper, new PublicIds(), log);
    }

    /** @param anonymous the scope of a viewer who has not logged in */
    public MapHub(List<FeedWorld> worlds, ViewScope anonymous, ObjectMapper mapper) {
        this(worlds, anonymous, mapper, new PublicIds());
    }

    /** A hub whose audiences take their own ids from {@code ids}, its failures on the standard error. */
    MapHub(List<FeedWorld> worlds, ViewScope anonymous, ObjectMapper mapper, PublicIds ids) {
        this(worlds, anonymous, mapper, ids, System.err::println);
    }

    MapHub(List<FeedWorld> worlds, ViewScope anonymous, ObjectMapper mapper, PublicIds ids,
            java.util.function.Consumer<String> log) {
        this.ids = ids;
        this.mapper = mapper;
        this.anonymous = anonymous;
        this.log = log;
        for (FeedWorld w : worlds) {
            attach(w);
        }
    }

    private static String trace(Throwable t) {
        java.io.StringWriter w = new java.io.StringWriter();
        t.printStackTrace(new java.io.PrintWriter(w));
        return w.toString();
    }

    /** Takes in {@code w}, a world that boots after the hub was made; its frames are {@link #publish}ed from now. */
    public void attach(FeedWorld w) {
        Map<ViewScope, Audience> a = new LinkedHashMap<>();
        a.put(ViewScope.EVERYTHING, new Audience(new ScopedPool(ViewScope.EVERYTHING, ids), new ArrayList<>()));
        a.put(anonymous, new Audience(new ScopedPool(anonymous, ids), new ArrayList<>()));
        audiences.put(w, a);
        owners.put(w, new HashMap<>());
        if (worlds.putIfAbsent(w.number(), w) != null) {
            throw new IllegalStateException("world " + w.number() + " is attached already");
        }
    }

    /** The worlds, by number. */
    public List<FeedWorld> worlds() {
        return worlds.values().stream().sorted(java.util.Comparator.comparingInt(FeedWorld::number)).toList();
    }

    /** World {@code number}; null for none. */
    public @Nullable FeedWorld world(int number) {
        return worlds.get(number);
    }

    /** Names no world in a join: the viewer watches the hub's first. */
    public static final int FIRST = -1;

    /** {@link #join} of a viewer who has not signed in. */
    public Watcher joinAnonymous(Sink out, int world) {
        return joined(new Watcher(out, anonymous, null), world);
    }

    /**
     * Seeds a new viewer in {@code scope}, whose audience ({@link ViewScope#rows}) must be {@link ViewScope#EVERYTHING}, a
     * {@link StaffScope} or the anonymous one, with world {@code world}, or the hub's first when it has no world of that
     * number. The viewer is sent its world's frames until {@link #leave}. A staff scope's audience at a world is made,
     * from the world as it stands, when its first viewer comes, and goes with its last. A viewer whose scope is {@link
     * ViewScope#NOTHING} watches no world.
     */
    public Watcher join(Sink out, ViewScope scope, int world) {
        Watcher w = new Watcher(out, scope, null);
        if (w.audience != ViewScope.EVERYTHING && w.audience != anonymous && !(w.audience instanceof StaffScope)
                && w.audience != ViewScope.NOTHING) {
            throw new IllegalArgumentException("no audience of " + scope);
        }
        return joined(w, world);
    }

    /**
     * {@link #join} of a viewer that is not staff's, which owns the characters {@code owns}, by name: it is sent the
     * anonymous audience's frames, the lines that reach its characters, and the event {@code own}. One that owns none is
     * an anonymous viewer.
     */
    public Watcher joinOwner(Sink out, java.util.Collection<String> owns, int world) {
        if (owns.isEmpty()) {
            return joinAnonymous(out, world);
        }
        OwnerScope own = new OwnerScope(owns);
        Watcher w = new Watcher(out, anonymous, own);
        w.scope = own;
        return joined(w, world);
    }

    private Watcher joined(Watcher w, int world) {
        Sink out = w.out;
        watchers.add(w);
        out.event("snapshot", "[]");
        out.event("serverTime", String.valueOf(System.currentTimeMillis()));
        out.event("worlds", mapper.writeValueAsString(worldList(w.audience)));
        if (w.scope != ViewScope.NOTHING) {
            List<FeedWorld> all = worlds();
            if (worlds.containsKey(world)) {
                watch(w, world);
            } else if (!all.isEmpty()) {
                watch(w, all.getFirst().number());
            }
        }
        return w;
    }

    /**
     * Moves the viewer to world {@code number}, seeding it; false for a world the hub has not, and for a viewer whose
     * scope is {@link ViewScope#NOTHING}.
     */
    public boolean watch(Watcher w, int number) {
        FeedWorld world = worlds.get(number);
        if (world == null || w.scope == ViewScope.NOTHING) {
            return false;
        }
        FeedWorld was;
        synchronized (w) {
            was = worlds.get(w.world);
        }
        if (was != null && was != world) {
            synchronized (was) {
                drop(was, w);
                synchronized (w) {
                    w.inspected = -1;
                    w.inspectedAs = -1;
                    w.inspectedName = null;
                    w.peeked = -1;
                    w.peekedAs = -1;
                    probed(w);
                }
                rewatch(was);
            }
        }
        synchronized (world) {
            Audience a;
            try {
                a = audienceOf(world, w);
            } catch (RuntimeException e) {
                log.accept("world " + number + ": a viewer's audience could not be made; ending it: " + trace(e));
                w.out.end(503, "the map is being made again");
                return true;
            }
            synchronized (w) {
                w.world = number;
                if (!a.watchers().contains(w)) {
                    a.watchers().add(w);
                }
                if (w.own != null) {
                    for (String name : w.own.names()) {
                        List<Watcher> of = owners.get(world).computeIfAbsent(name, k -> new ArrayList<>());
                        if (!of.contains(w)) {
                            of.add(w);
                        }
                    }
                    w.ownSent = null;
                }
                byte[] seed;
                try {
                    seed = frame(
                            world,
                            true,
                            a.pool().seed(world),
                            a.pool(),
                            List.of(),
                            List.of(),
                            List.of(),
                            a.pool().scope().ticks(world.ticksKept()),
                            a.pool().scope().memory(world.memoryKept()));
                } catch (RuntimeException e) {
                    restart(world, a, e);
                    return true;
                }
                w.out.frame(WorldWire.hello(number, world.realm(), world.name(), world.interval(), world.tickMs()));
                w.out.frame(seed);
                long last = published.getOrDefault(world, 0L);
                List<HeardLine> heard = new ArrayList<>();
                for (ChatLine line : world.chat()) {
                    if (line.seq() <= last && w.scope.hears(line, sender(world, line))) {
                        ChatLine l = asHeard(world, line, a.pool());
                        heard.add(new HeardLine(
                                l.seq(),
                                l.tick(),
                                l.at(),
                                l.kind(),
                                l.from(),
                                l.fromIndex(),
                                l.to(),
                                l.text(),
                                w.scope.distant(line)));
                    }
                }
                w.out.event("chat-history", mapper.writeValueAsString(Map.of("world", number, "lines", heard)));
                sendOwn(world, w);
            }
        }
        return true;
    }

    public void leave(Watcher w) {
        watchers.remove(w);
        probing.remove(w);
        following.remove(w);
        FeedWorld world;
        Follow f;
        synchronized (w) {
            world = worlds.get(w.world);
            f = w.follow;
            w.follow = null;
        }
        if (f != null) {
            f.live.close();
        }
        if (world != null) {
            synchronized (world) {
                drop(world, w);
                rewatch(world);
            }
        }
    }

    /**
     * The audience {@code w} is to be in at {@code world}: its scope's, made and seeded from the world as it stands for a
     * staff scope that has none. Under the world's monitor.
     */
    private Audience audienceOf(FeedWorld world, Watcher w) {
        Map<ViewScope, Audience> all = audiences.get(world);
        Audience a = all.get(w.audience);
        if (a == null && w.audience instanceof StaffScope staff) {
            ScopedPool pool = new ScopedPool(staff, ids);
            pool.rebuild(world);
            a = new Audience(pool, new ArrayList<>());
            all.put(staff, a);
        }
        if (a == null) {
            throw new IllegalStateException("no audience of " + w.audience);
        }
        return a;
    }

    /** Takes {@code w} out of its audience at {@code world}; a staff scope's audience goes with its last viewer. */
    private void drop(FeedWorld world, Watcher w) {
        if (w.own != null) {
            Map<String, List<Watcher>> byName = owners.get(world);
            for (String name : w.own.names()) {
                List<Watcher> of = byName.get(name);
                if (of != null) {
                    of.remove(w);
                    if (of.isEmpty()) {
                        byName.remove(name);
                    }
                }
            }
        }
        Audience a = audiences.get(world).get(w.audience);
        if (a == null) {
            return;
        }
        a.watchers().remove(w);
        if (a.pool().scope() instanceof StaffScope staff && a.watchers().isEmpty()) {
            audiences.get(world).remove(staff);
        }
    }

    /**
     * Sends the viewer, from now on, what the player it holds under {@code key} holds ({@link #details}), when its
     * scope lets it be sent that player's ({@link ViewScope#details}); -1, or a player its scope keeps from it, for
     * none. The world's feed is asked for the details of every player some viewer of the world is sent them of. A
     * viewer that is not the anonymous one is answered at once when they will not come ({@link #noDetails}).
     */
    public void inspect(Watcher w, long key) {
        inspect(w, key, null);
    }

    /** {@link #inspect} of one of the viewer's own characters, named {@code name}, whether the public is shown it or not. */
    public void inspectNamed(Watcher w, String name) {
        inspect(w, -1, name);
    }

    private void inspect(Watcher w, long key, @Nullable String name) {
        FeedWorld world;
        synchronized (w) {
            world = worlds.get(w.world);
        }
        if (world == null) {
            return;
        }
        synchronized (world) {
            Audience a = audiences.get(world).get(w.audience);
            long feedKey;
            if (a == null || !a.watchers().contains(w)) {
                feedKey = -1;
            } else if (name != null) {
                feedKey = w.own != null && w.own.owns(name) ? world.playerNamed(name) : -1;
            } else {
                feedKey = key < 0 ? -1 : a.pool().feedKey("players", key);
            }
            List<@Nullable Object> row = feedKey < 0 ? null : world.row("players", feedKey);
            boolean allowed = row != null && w.scope.details(row);
            synchronized (w) {
                w.inspected = allowed ? feedKey : -1;
                w.inspectedAs = allowed ? key : -1;
                w.inspectedName = allowed ? name : null;
                probed(w);
            }
            rewatch(world);
            boolean asked = key >= 0 || name != null;
            boolean signedIn = w.own != null || w.audience != anonymous;
            if (asked && signedIn && (!allowed || !world.takesWatch())) {
                // None will come: the page drops what it holds open for them. The anonymous are told nothing.
                w.out.event("details", mapper.writeValueAsString(noDetails(world, key, name)));
                return;
            }
            WorldWire.PlayerDetails d = allowed ? world.details(feedKey) : null;
            if (d != null) {
                synchronized (w) {
                    if (w.inspected == feedKey) {
                        w.out.event("details", mapper.writeValueAsString(details(world, key, name, d)));
                    }
                }
            }
        }
    }

    /**
     * A {@code details} event saying none will come of the player at {@code key}, or named {@code name}: {@code {"world",
     * "key", "none": true}}.
     */
    private static Map<String, Object> noDetails(FeedWorld world, long key, @Nullable String name) {
        Map<String, Object> o = new LinkedHashMap<>();
        o.put("world", world.number());
        o.put("key", key);
        if (name != null) {
            o.put("name", name);
        }
        o.put("none", true);
        return o;
    }

    /**
     * Watches, ahead of a click, the player the viewer holds under {@code key}, which its pointer rests on, when its
     * scope lets it be sent that player's details, and sends the viewer what it holds as an {@link #inspect} would, so
     * a card opened on it next is filled from its first frame; -1, or a player its scope keeps from it, for none.
     */
    public void peek(Watcher w, long key) {
        FeedWorld world;
        synchronized (w) {
            world = worlds.get(w.world);
        }
        if (world == null) {
            return;
        }
        synchronized (world) {
            Audience a = audiences.get(world).get(w.audience);
            long feedKey = key < 0 || a == null || !a.watchers().contains(w) ? -1 : a.pool().feedKey("players", key);
            List<@Nullable Object> row = feedKey < 0 ? null : world.row("players", feedKey);
            boolean allowed = row != null && w.scope.details(row);
            synchronized (w) {
                if (w.peeked == (allowed ? feedKey : -1)) {
                    return;
                }
                w.peeked = allowed ? feedKey : -1;
                w.peekedAs = allowed ? key : -1;
                probed(w);
            }
            rewatch(world);
            WorldWire.PlayerDetails d = allowed ? world.details(feedKey) : null;
            if (d != null) {
                synchronized (w) {
                    if (w.peeked == feedKey) {
                        w.out.event("details", mapper.writeValueAsString(details(world, key, null, d)));
                    }
                }
            }
        }
    }

    /** A staff viewer's character followed live: what it was last sent of it. */
    static final class Follow {
        final String name;
        final CharacterLive live;
        /** What was last sent; null before the first, and while none of the worlds shows the character. */
        @Nullable Map<String, Object> sent;

        boolean absentSent;

        Follow(String name, CharacterLive live) {
            this.name = name;
            this.live = live;
        }
    }

    /**
     * Sends a staff viewer of group {@code group}, from now on, the character named {@code name} as {@link CharacterLive}
     * shows it on whichever world of the hub holds it: the event {@code character}, {@code {"name", "f": {...}}} with
     * every record first, then {@code {"name", "u": {...}, "r": [...]}} with those that changed and those gone, and
     * {@code {"name", "absent": true}} while no world of the hub shows it; null for none. The caller has checked that the
     * viewer may.
     */
    public void follow(Watcher w, @Nullable String name, int group) {
        Follow was;
        Follow now = name == null ? null : new Follow(name, new CharacterLive(this, worlds.keySet(), name, group));
        synchronized (w) {
            was = w.follow;
            w.follow = now;
            if (now != null) {
                following.add(w);
            } else {
                following.remove(w);
            }
        }
        if (was != null) {
            was.live.close();
        }
        if (now != null) {
            sendFollow(w, now);
        }
    }

    private void sendFollow(Watcher w, Follow f) {
        Map<String, Object> now = f.live.now();
        synchronized (w) {
            if (w.follow != f) {
                return;
            }
            Map<String, Object> o = new LinkedHashMap<>();
            o.put("name", f.name);
            if (now == null) {
                f.sent = null;
                if (f.absentSent) {
                    return;
                }
                f.absentSent = true;
                o.put("absent", true);
            } else if (f.sent == null) {
                f.absentSent = false;
                f.sent = now;
                o.put("f", now);
            } else {
                Map<String, Object> changed = new LinkedHashMap<>();
                for (Map.Entry<String, Object> e : now.entrySet()) {
                    if (!java.util.Objects.equals(e.getValue(), f.sent.get(e.getKey()))) {
                        changed.put(e.getKey(), e.getValue());
                    }
                }
                List<String> gone = new ArrayList<>();
                for (String k : f.sent.keySet()) {
                    if (!now.containsKey(k)) {
                        gone.add(k);
                    }
                }
                f.sent = now;
                if (changed.isEmpty() && gone.isEmpty()) {
                    return;
                }
                o.put("u", changed);
                o.put("r", gone);
            }
            w.out.event("character", mapper.writeValueAsString(o));
        }
    }

    /**
     * A player of a world watched for a viewer's follow ({@link CharacterLive}), beside the viewers': its details asked
     * of the feed while it is open.
     */
    public final class Probe implements AutoCloseable {
        private final FeedWorld world;
        private final long key;

        private Probe(FeedWorld world, long key) {
            this.world = world;
            this.key = key;
        }

        public FeedWorld world() {
            return world;
        }

        /** The feed's key of the player watched. */
        public long key() {
            return key;
        }

        @Override
        public void close() {
            synchronized (world) {
                List<Probe> of = probes.get(world);
                if (of != null && of.remove(this)) {
                    rewatch(world);
                }
            }
        }
    }

    /** The probes open, by world. */
    private final Map<FeedWorld, List<Probe>> probes = new ConcurrentHashMap<>();

    /** Watches the player at feed key {@code key} of {@code world} until the probe is closed: the feed is asked for its details. */
    public Probe probe(FeedWorld world, long key) {
        Probe p = new Probe(world, key);
        synchronized (world) {
            probes.computeIfAbsent(world, k -> new java.util.concurrent.CopyOnWriteArrayList<>()).add(p);
            if (audiences.containsKey(world)) {
                rewatch(world);
            }
        }
        return p;
    }

    /** The most players a feed takes in one watch (fastrsc's {@code WorldFeed.WATCH_MAX}). */
    static final int WATCH_MAX = 64;

    /**
     * Asks {@code world}'s feed for the players its viewers are sent the details of, then those their pointers rest
     * on, at most {@link #WATCH_MAX}. Under the world's monitor.
     */
    private void rewatch(FeedWorld world) {
        java.util.Set<Long> keys = new java.util.TreeSet<>();
        java.util.Set<Long> peeks = new java.util.TreeSet<>();
        for (Probe p : probes.getOrDefault(world, List.of())) {
            if (keys.size() < WATCH_MAX) {
                keys.add(p.key);
            }
        }
        for (Audience a : audiences.get(world).values()) {
            for (Watcher w : a.watchers()) {
                synchronized (w) {
                    if (w.inspected >= 0 && keys.size() < WATCH_MAX) {
                        keys.add(w.inspected);
                    }
                    if (w.peeked >= 0) {
                        peeks.add(w.peeked);
                    }
                }
            }
        }
        for (long k : peeks) {
            if (keys.size() >= WATCH_MAX) {
                break;
            }
            keys.add(k);
        }
        world.watch(keys);
    }

    /**
     * {@code d} as a {@code details} event: {@code {"world", "key", "inv", "bank"}}, each stack {@code [id, amount,
     * bits]}, or {@code {"world", "key", "gone": true}} for a player gone; {@code key} the viewer's, and {@code name}
     * when the viewer named one of its own characters so.
     */
    private static Map<String, Object> details(
            FeedWorld world, long key, @Nullable String name, WorldWire.PlayerDetails d) {
        Map<String, Object> o = new LinkedHashMap<>();
        o.put("world", world.number());
        o.put("key", key);
        if (name != null) {
            o.put("name", name);
        }
        if (d.gone()) {
            o.put("gone", true);
        } else {
            o.put("inv", stacks(d.inventory()));
            o.put("bank", stacks(d.bank()));
        }
        return o;
    }

    private static List<long[]> stacks(List<WorldWire.Held> held) {
        List<long[]> out = new ArrayList<>(held.size());
        for (WorldWire.Held h : held) {
            out.add(new long[] {h.id(), h.amount(), h.bits()});
        }
        return out;
    }

    /**
     * Sends each viewer inspecting a player of {@code details}, or with its pointer on one, its record, while its scope
     * still lets it; a record without the lists, none.
     */
    private void sendDetails(FeedWorld world, List<WorldWire.PlayerDetails> details) {
        for (Audience a : audiences.get(world).values()) {
            for (Watcher w : a.watchers()) {
                for (WorldWire.PlayerDetails d : details) {
                    if (!d.gone() && d.inventory() == null) {
                        continue;
                    }
                    synchronized (w) {
                        if ((w.inspected != d.key() && w.peeked != d.key()) || w.world != world.number()) {
                            continue;
                        }
                        boolean inspected = w.inspected == d.key();
                        String name = inspected ? w.inspectedName : null;
                        if (d.gone()) {
                            w.out.event("details", mapper.writeValueAsString(
                                    details(world, inspected ? w.inspectedAs : w.peekedAs, name, d)));
                            continue;
                        }
                        List<@Nullable Object> row = world.row("players", d.key());
                        long key = name != null ? -1 : a.pool().key("players", d.key());
                        if (row != null && (key >= 0 || name != null) && w.scope.details(row)) {
                            w.out.event("details", mapper.writeValueAsString(details(world, key, name, d)));
                        }
                    }
                }
            }
        }
    }

    /**
     * Stops sending each viewer what a player it inspects or points at holds once its scope keeps that from it (the
     * player turned invisible staff of a senior group): neither the player's records nor its logout. Under the world's
     * monitor, after a change was applied to the world.
     */
    private void forgetWithheld(FeedWorld world) {
        boolean changed = false;
        for (Watcher w : probing) {
            synchronized (w) {
                if (w.world != world.number()) {
                    continue;
                }
                if (w.inspected >= 0 && withheld(world, w, w.inspected)) {
                    w.inspected = -1;
                    w.inspectedAs = -1;
                    w.inspectedName = null;
                    changed = true;
                }
                if (w.peeked >= 0 && withheld(world, w, w.peeked)) {
                    w.peeked = -1;
                    w.peekedAs = -1;
                    changed = true;
                }
                probed(w);
            }
        }
        if (changed) {
            rewatch(world);
        }
    }

    /** The viewers inspecting a player or with a pointer on one: those a change may have to stop sending details. */
    private final Set<Watcher> probing = ConcurrentHashMap.newKeySet();

    /** Files {@code w} among the {@link #probing} or not, as it stands; under its monitor. */
    private void probed(Watcher w) {
        if (w.inspected >= 0 || w.peeked >= 0) {
            probing.add(w);
        } else {
            probing.remove(w);
        }
    }

    private static boolean withheld(FeedWorld world, Watcher w, long key) {
        List<@Nullable Object> row = world.row("players", key);
        return row != null && !w.scope.details(row);
    }

    /** Applies {@code change}, which {@code world} has just made under its monitor, to each audience, and sends it. */
    public void publish(FeedWorld world, FeedWorld.Change change) {
        if (change.empty()) {
            return;
        }
        try {
            published(world, change);
        } finally {
            for (Watcher w : following) {
                Follow f;
                synchronized (w) {
                    f = w.follow;
                }
                if (f != null && f.live.watches(world)) {
                    try {
                        sendFollow(w, f);
                    } catch (RuntimeException e) {
                        log.accept("world " + world.number() + ": a followed character's records failed: " + trace(e));
                    }
                }
            }
            for (java.util.function.Consumer<FeedWorld> l : listeners) {
                try {
                    l.accept(world);
                } catch (RuntimeException e) {
                    log.accept("world " + world.number() + ": a listener failed: " + trace(e));
                }
            }
        }
    }

    private final List<java.util.function.Consumer<FeedWorld>> listeners =
            new java.util.concurrent.CopyOnWriteArrayList<>();

    /**
     * Runs {@code changed} with each world after a frame of it was applied and sent, on the thread that published it,
     * until the returned stop is run.
     */
    public Runnable listen(java.util.function.Consumer<FeedWorld> changed) {
        listeners.add(changed);
        return () -> listeners.remove(changed);
    }

    private void published(FeedWorld world, FeedWorld.Change change) {
        synchronized (world) {
            // Only a player's row moving can withhold its details.
            if (change.emptied() || !change.keys().getOrDefault("players", Set.of()).isEmpty()) {
                forgetWithheld(world);
            }
            if (!change.details().isEmpty()) {
                sendDetails(world, change.details());
            }
            if (!change.chat().isEmpty()) {
                published.put(world, change.chat().getLast().seq());
            }
            // A bubble's records, by its tile and kind: the server sends some a player at a time.
            Map<List<Long>, List<WorldWire.Bubble>> bubbles = new LinkedHashMap<>();
            for (WorldWire.Bubble b : change.bubbles()) {
                bubbles.computeIfAbsent(List.of(b.x(), b.z(), b.kind()), k -> new ArrayList<>())
                        .add(b);
            }
            // A copy: a failed frame's restart ends its viewers' maps, whose leaving may drop their audience.
            for (Audience a : List.copyOf(audiences.get(world).values())) {
                Watcher[] viewers;
                byte[][] frames;
                try {
                    Map<String, WorldWire.Changes> delta = a.pool().delta(world, change);
                    if (a.watchers().isEmpty()) {
                        continue;
                    }
                    viewers = a.watchers().toArray(new Watcher[0]);
                    frames = frames(world, change, a, delta, bubbles, viewers);
                } catch (RuntimeException ex) {
                    restart(world, a, ex);
                    continue;
                }
                for (int i = 0; i < viewers.length; i++) {
                    if (frames[i] != null) {
                        Watcher w = viewers[i];
                        synchronized (w) {
                            if (w.world == world.number()) {
                                w.out.frame(frames[i]);
                            }
                        }
                    }
                }
            }
            Audience open = audiences.get(world).get(anonymous);
            if (open != null) {
                ownChat(world, change, open.pool());
            }
            ownMoves(world, change);
        }
    }

    /**
     * Sends each viewer that owns characters the lines of {@code change} that reach one of them and that the anonymous
     * audience does not hear, in a frame of their own after the audience's: its tick, no rows, those lines.
     */
    private void ownChat(FeedWorld world, FeedWorld.Change change, ScopedPool open) {
        Map<String, List<Watcher>> byName = owners.get(world);
        if (change.chat().isEmpty() || byName.isEmpty()) {
            return;
        }
        Map<Watcher, List<WorldWire.Chat>> lines = new LinkedHashMap<>();
        for (ChatLine line : change.chat()) {
            if (anonymous.hears(line, sender(world, line))) {
                continue;
            }
            Set<Watcher> reached = new java.util.LinkedHashSet<>();
            List<Watcher> of = byName.get(ChatLine.name(line.from()));
            if (of != null) {
                reached.addAll(of);
            }
            for (String h : line.hearers()) {
                of = byName.get(h);
                if (of != null) {
                    reached.addAll(of);
                }
            }
            if (reached.isEmpty()) {
                continue;
            }
            WorldWire.Chat c = chat(asHeard(world, line, open), false);
            for (Watcher w : reached) {
                lines.computeIfAbsent(w, k -> new ArrayList<>()).add(c);
            }
        }
        for (Map.Entry<Watcher, List<WorldWire.Chat>> e : lines.entrySet()) {
            byte[] frame = WorldWire.tick(Math.max(0, world.tick()), false, Map.of(), e.getValue(), null, List.of(),
                    List.of(), List.of(), List.of());
            Watcher w = e.getKey();
            synchronized (w) {
                if (w.world == world.number()) {
                    w.out.frame(frame);
                }
            }
        }
    }

    /**
     * Sends each viewer that owns characters the event {@code own} when one of them came, went or crossed into another
     * cell in {@code change}.
     */
    private void ownMoves(FeedWorld world, FeedWorld.Change change) {
        Map<String, List<Watcher>> byName = owners.get(world);
        if (byName.isEmpty()) {
            return;
        }
        Set<Long> players = change.keys().getOrDefault("players", Set.of());
        if (players.isEmpty() && !change.emptied() && !change.full()) {
            return;
        }
        Set<Watcher> due = new java.util.LinkedHashSet<>();
        boolean anyGone = change.emptied() || change.full();
        for (long k : players) {
            List<@Nullable Object> row = world.row("players", k);
            if (row == null) {
                anyGone = true;
            } else if (WorldWire.NAME < row.size() && row.get(WorldWire.NAME) instanceof String n) {
                List<Watcher> of = byName.get(ChatLine.name(n));
                if (of != null) {
                    due.addAll(of);
                }
            }
        }
        if (anyGone) {
            for (List<Watcher> of : byName.values()) {
                due.addAll(of);
            }
        }
        for (Watcher w : due) {
            synchronized (w) {
                if (w.world == world.number()) {
                    sendOwn(world, w);
                }
            }
        }
    }

    /**
     * Sends {@code w}, a viewer that owns characters, the event {@code own} when what it shows changed since it was last
     * sent: {@code {"world", "characters": [{"name", "x", "z", "cell"}]}}, each of its characters in the world, {@code z}
     * the feed's (the floor's rows added), {@code cell} the {@link #OWN_CELL}-tile cell. Under the world's monitor and
     * the viewer's.
     */
    private void sendOwn(FeedWorld world, Watcher w) {
        if (w.own == null) {
            return;
        }
        Map<String, Long> byName = world.playersByName();
        Map<String, List<Long>> now = new java.util.TreeMap<>();
        List<Map<String, Object>> shown = new ArrayList<>();
        for (String name : new java.util.TreeSet<>(w.own.names())) {
            Long key = byName.get(name);
            List<@Nullable Object> row = key == null ? null : world.row("players", key);
            if (row == null || !(row.get(WorldWire.X) instanceof Long x) || !(row.get(WorldWire.Z) instanceof Long z)) {
                continue;
            }
            List<Long> cell = List.of(Math.floorDiv(x, OWN_CELL), Math.floorDiv(z, OWN_CELL));
            now.put(name, cell);
            Map<String, Object> o = new LinkedHashMap<>();
            o.put("name", row.get(WorldWire.NAME));
            o.put("x", x);
            o.put("z", z);
            shown.add(o);
        }
        if (now.equals(w.ownSent)) {
            return;
        }
        w.ownSent = now;
        w.out.event("own", mapper.writeValueAsString(Map.of("world", world.number(), "characters", shown)));
    }

    /**
     * The frame of {@code change} each of {@code viewers}, audience {@code a}'s, is sent, null for none, by the chat it
     * hears: viewers who hear the same lines, marked alike, share one. {@code delta} is what the change changed for the
     * audience's rows, {@code bubbles} the change's teleport bubbles by tile and kind.
     */
    private byte[][] frames(
            FeedWorld world,
            FeedWorld.Change change,
            Audience a,
            @Nullable Map<String, WorldWire.Changes> delta,
            Map<List<Long>, List<WorldWire.Bubble>> bubbles,
            Watcher[] viewers) {
        byte[][] out = new byte[viewers.length][];
        List<WorldWire.Bubble> seen = new ArrayList<>();
        for (List<WorldWire.Bubble> records : bubbles.values()) {
            WorldWire.Bubble sent = a.pool().scope().bubble(records);
            if (sent != null) {
                seen.add(sent);
            }
        }
        List<WorldWire.TickTime> ticks = a.pool().scope().ticks(change.ticks());
        List<WorldWire.Memory> memory = a.pool().scope().memory(change.memory());
        List<WorldWire.Projectile> shots = shots(a.pool(), change.projectiles());
        boolean rows = delta != null || !seen.isEmpty() || !shots.isEmpty() || !ticks.isEmpty() || !memory.isEmpty();
        if (!rows && change.chat().isEmpty()) {
            return out;
        }
        Map<List<Long>, byte[]> byMarks = new HashMap<>();
        ViewScope last = null;
        byte[] lastFrame = null;
        for (int v = 0; v < viewers.length; v++) {
            Watcher w = viewers[v];
            // A viewer that owns characters hears its own lines in frames of their own, so it shares its audience's
            // frames whole.
            ViewScope hearing = w.own != null ? a.pool().scope() : w.scope;
            if (hearing != last) {
                last = hearing;
                List<ChatLine> lines = new ArrayList<>();
                List<Long> marks = new ArrayList<>();
                for (ChatLine line : change.chat()) {
                    if (hearing.hears(line, sender(world, line))) {
                        lines.add(asHeard(world, line, a.pool()));
                        marks.add(line.seq() * 2 + (hearing.distant(line) ? 1 : 0));
                    }
                }
                if (!rows && lines.isEmpty()) {
                    lastFrame = null;
                } else {
                    lastFrame = byMarks.get(marks);
                    if (lastFrame == null) {
                        List<WorldWire.Chat> chat = new ArrayList<>(lines.size());
                        for (int i = 0; i < lines.size(); i++) {
                            chat.add(chat(lines.get(i), (marks.get(i) & 1) != 0));
                        }
                        lastFrame = frame(
                                world,
                                false,
                                delta == null ? Map.of() : delta,
                                a.pool(),
                                chat,
                                seen,
                                shots,
                                ticks,
                                memory);
                        byMarks.put(marks, lastFrame);
                    }
                }
            }
            out[v] = lastFrame;
        }
        return out;
    }

    /**
     * The projectiles of {@code all} an audience is sent: each whose caster and victim it holds the rows of after the
     * frame, named by the keys it holds them under. A mob the audience is not sent (hidden, flagged, gone) casts and
     * takes none it sees, as rows and hits go.
     */
    static List<WorldWire.Projectile> shots(ScopedPool pool, List<WorldWire.Projectile> all) {
        List<WorldWire.Projectile> out = new ArrayList<>();
        for (WorldWire.Projectile p : all) {
            long from = pool.key(p.fromNpc() ? "npcs" : "players", p.from());
            long to = pool.key(p.toNpc() ? "npcs" : "players", p.to());
            if (from >= 0 && to >= 0) {
                out.add(new WorldWire.Projectile(p.fromNpc(), from, p.toNpc(), to, p.type()));
            }
        }
        return out;
    }

    /**
     * A binary world frame of {@code changes}, {@code lines}, the lines its viewers hear (as {@link #asHeard} gives
     * them), {@code bubbles}, the teleport bubbles it sees, {@code shots}, the projectiles it sees, and {@code ticks}
     * and {@code memory} as it is sent them, its tick the feed's last (0 before any); a seed ({@code full}) deflated,
     * once for every viewer. A tick frame goes as it is: a public one deflates by about 4% and a staff one by about 11%,
     * for as much CPU as its writing and reading, where a seed deflates by more than half. Where the audience holds
     * players under the feed's keys, a line names its speaker by the speaker's row, which also carries the line over its
     * head.
     */
    private byte[] frame(
            FeedWorld world,
            boolean full,
            Map<String, WorldWire.Changes> changes,
            ScopedPool pool,
            List<WorldWire.Chat> lines,
            List<WorldWire.Bubble> bubbles,
            List<WorldWire.Projectile> shots,
            List<WorldWire.TickTime> ticks,
            List<WorldWire.Memory> memory) {
        java.util.function.@Nullable LongFunction<@Nullable List<@Nullable Object>> speakers =
                pool.scope().ownIds("players") ? null : key -> pool.held("players", key);
        long t0 = System.nanoTime();
        byte[] frame =
                WorldWire.tick(Math.max(0, world.tick()), full, changes, lines, speakers, bubbles, shots, ticks, memory);
        long t1 = System.nanoTime();
        encodeNanos.add(t1 - t0);
        if (!full) {
            return frame;
        }
        byte[] out = WorldWire.deflated(frame);
        deflateNanos.add(System.nanoTime() - t1);
        return out;
    }

    /** {@code l} as a frame carries it, marked {@code distant}. */
    private static WorldWire.Chat chat(ChatLine l, boolean distant) {
        return new WorldWire.Chat(l.kind(), l.from(), l.fromIndex(), l.to(), l.text(), l.seq(), l.at(), distant);
    }

    /**
     * A line of a viewer's {@code chat-history}: {@code line} as {@link #asHeard} gives it, and whether the viewer's
     * scope marks it {@link ViewScope#distant}.
     */
    public record HeardLine(
            long seq,
            long tick,
            long at,
            String kind,
            String from,
            long fromIndex,
            @Nullable String to,
            String text,
            boolean distant) {}

    /**
     * {@code line} as a viewer of {@code pool}'s audience is sent it, in its frames and its history alike: its speaker
     * under the key the audience holds the speaker's row by, -1 when it holds none (the speaker gone, hidden, or never
     * named).
     */
    private static ChatLine asHeard(FeedWorld world, ChatLine line, ScopedPool pool) {
        long key = line.fromIndex() < 0 ? -1 : pool.key("players", line.fromIndex());
        return new ChatLine(line.seq(), line.tick(), line.at(), line.kind(), line.from(), key, line.to(), line.text());
    }

    /**
     * After a frame of audience {@code a} failed partway: its pool may have taken a change its viewers were never
     * sent, so the ranks of its next frame would name other rows than they hold. Its viewers are ended ({@code 503}),
     * which a page answers by watching again and being seeded afresh, and the pool takes the world anew.
     */
    private void restart(FeedWorld world, Audience a, RuntimeException e) {
        log.accept("world " + world.number() + ": a frame for its " + a.watchers().size()
                + " viewer(s) of one audience failed; ending them to be seeded afresh: " + trace(e));
        for (Watcher w : List.copyOf(a.watchers())) {
            a.watchers().remove(w);
            w.out.end(503, "the map is being made again");
        }
        try {
            a.pool().rebuild(world);
        } catch (RuntimeException again) {
            log.accept("world " + world.number() + ": the audience's rows could not be taken anew; it starts from none: "
                    + trace(again));
            a.pool().forget();
        }
    }

    /** The row of the player who sent {@code line}, as the world holds it now; null when it holds none. */
    private static @Nullable List<@Nullable Object> sender(FeedWorld world, ChatLine line) {
        return line.fromIndex() < 0 ? null : world.row("players", line.fromIndex());
    }

    /** Sends every viewer the worlds as its audience sees them: a staff scope's as it lists them, else the public's. */
    public void broadcastWorlds() {
        Map<ViewScope, String> lists = new HashMap<>();
        String other = mapper.writeValueAsString(worldList(anonymous));
        for (Watcher w : watchers) {
            ViewScope a = w.audience;
            w.out.event(
                    "worlds",
                    a == ViewScope.EVERYTHING || a instanceof StaffScope
                            ? lists.computeIfAbsent(a, s -> mapper.writeValueAsString(worldList(s)))
                            : other);
        }
    }

    /** Each world {@code scope} lists, as it lists it. */
    List<Map<String, Object>> worldList(ViewScope scope) {
        List<Map<String, Object>> out = new ArrayList<>();
        for (FeedWorld w : worlds()) {
            Map<String, Object> o = scope.listing(w);
            if (o != null) {
                out.add(o);
            }
        }
        return out;
    }

    /** How many viewers watch, for the metrics. */
    public int viewers() {
        return watchers.size();
    }
}
