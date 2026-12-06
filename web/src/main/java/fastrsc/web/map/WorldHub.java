package fastrsc.web.map;

import java.util.ArrayList;
import java.util.HashMap;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.Set;
import java.util.concurrent.ConcurrentHashMap;
import openrsc.livemap.live.WorldWire;
import openrsc.livemap.stream.StreamClient;
import org.jspecify.annotations.Nullable;
import org.slf4j.Logger;
import org.slf4j.LoggerFactory;
import org.springframework.web.socket.BinaryMessage;
import org.springframework.web.socket.TextMessage;
import tools.jackson.databind.ObjectMapper;

/**
 * The realm's worlds and the viewers of each, every viewer watching one world in the scope of its audience: a staff
 * member's ({@link ViewScope#EVERYTHING}, or the {@link StaffScope} of a group kept from some of it) or the anonymous one, or one of those but for the chat its viewer hears
 * ({@link ViewScope#rows}), whose frames differ from the audience's in their chat alone. A viewer is sent its world as
 * binary {@code world} frames ({@link WorldWire}), a full seed first, each frame encoded once for the viewers of its
 * audience who hear the same lines, carrying those lines, numbered and each marked as its viewers' scope marks it
 * ({@link ViewScope#distant}), the teleport bubbles it sees ({@link ViewScope#bubble}) and the projectiles between mobs
 * it holds ({@link #shots}), which no seed carries, and the live ticks' times and the memory as its scope gives them ({@link ViewScope#ticks}), of which a seed
 * carries the last {@link FeedWorld#TIMES_KEPT_MS}; and as {@code {"e": event, "d": data}} text frames {@code chat-history}, the
 * lines it heard before its seed ({@link HeardLine}), {@code worlds}, the realm's worlds as its audience is listed them
 * ({@link ViewScope#listing}), and first of all {@code build}, the version of the page and bakes the service serves
 * ({@link PageBuild#version}), so a page of another reloads; and {@code details}, what the player it inspects holds
 * ({@link #inspect}), or its pointer rests on ({@link #peek}), each time the feed sends it. The rows of a class its scope gives ids of its own go under them ({@link PublicIds}),
 * shared by the audience's viewers, and so does a line's speaker.
 *
 * <p>A world's frames are applied and sent under its monitor, and each viewer is sent them under its own, taken
 * after the world's, so a viewer that changes world is sent nothing of the old one after the new one's seed.
 */
public final class WorldHub {

    private static final Logger LOG = LoggerFactory.getLogger(WorldHub.class);

    /** One viewer's socket and the world it watches. */
    public static final class Watcher {
        final StreamClient client;
        /**
         * What the viewer is sent: of its audience's frames ({@link #audience}), the chat it hears. An owner's session's
         * is set with its audience at each world it watches, under that world's monitor.
         */
        volatile ViewScope scope;
        /** The scope of the audience whose frames the viewer shares. */
        volatile ViewScope audience;

        final @Nullable String session;
        /** The characters its session owns, for a session that is not staff's; null for staff and the anonymous. */
        final @Nullable Set<String> owns;

        int world = -1;
        /** The feed's key of the player whose details it is sent, -1 for none; and the key it named the player by. */
        long inspected = -1;

        long inspectedAs = -1;
        /**
         * The feed's key of the player the viewer's pointer rests on, watched ahead of a click and sent as it changes,
         * -1 for none; and the key it named the player by.
         */
        long peeked = -1;

        long peekedAs = -1;

        Watcher(StreamClient client, ViewScope scope, @Nullable String session, @Nullable Set<String> owns) {
            this.client = client;
            this.scope = scope;
            this.session = session;
            this.owns = owns;
            ViewScope a = scope;
            while (a.rows() != a) {
                a = a.rows();
            }
            this.audience = a;
        }

        /** The session it was opened under; null for an anonymous viewer. */
        public @Nullable String session() {
            return session;
        }

        public StreamClient client() {
            return client;
        }
    }

    private record Audience(ScopedPool pool, List<Watcher> watchers) {}

    private final ObjectMapper mapper;
    private final Map<Integer, FeedWorld> worlds = new LinkedHashMap<>();
    /**
     * Per world, its audiences: staff's, the anonymous one, then one per session owning characters and one per staff scope
     * while a viewer of it watches the world, in the order they came, which is the order each change is applied in: a
     * session's audience after the anonymous one, whose ids it shares.
     */
    private final Map<FeedWorld, Map<ViewScope, Audience>> audiences = new ConcurrentHashMap<>();
    /** Per world, by session, the scope of the session's audience there. */
    private final Map<FeedWorld, Map<String, OwnerScope>> owners = new ConcurrentHashMap<>();

    private final Set<Watcher> watchers = ConcurrentHashMap.newKeySet();
    /** Each world's last chat line published: a later one is a viewer's only through {@code chat}, never its history. */
    private final Map<FeedWorld, Long> published = new ConcurrentHashMap<>();

    private final ViewScope anonymous;
    private final PublicIds ids;
    private final boolean deflateTicks;
    private final @Nullable String pageBuild;
    /** The time spent writing frames and deflating them, for the benches. */
    final java.util.concurrent.atomic.LongAdder encodeNanos = new java.util.concurrent.atomic.LongAdder();

    final java.util.concurrent.atomic.LongAdder deflateNanos = new java.util.concurrent.atomic.LongAdder();

    /** @param anonymous the scope of a viewer who has not logged in */
    public WorldHub(List<FeedWorld> worlds, ViewScope anonymous, ObjectMapper mapper) {
        this(worlds, anonymous, mapper, null);
    }

    /** @param pageBuild the version of the page and bakes the service serves, sent each viewer first; null sends none */
    public WorldHub(List<FeedWorld> worlds, ViewScope anonymous, ObjectMapper mapper, @Nullable String pageBuild) {
        this(worlds, anonymous, mapper, new PublicIds(), DEFLATE_TICKS, pageBuild);
    }

    /**
     * Whether a world's tick frames are deflated, as its seeds always are. They are not: a public tick frame deflates
     * by about 4% and a staff one by about 11%, for as much CPU on the service and in the page as the frame's writing
     * and reading, where a seed deflates by more than half.
     */
    static final boolean DEFLATE_TICKS = false;

    /** A hub whose audiences take their own ids from {@code ids}, deflating their tick frames when {@code deflateTicks}. */
    WorldHub(List<FeedWorld> worlds, ViewScope anonymous, ObjectMapper mapper, PublicIds ids, boolean deflateTicks) {
        this(worlds, anonymous, mapper, ids, deflateTicks, null);
    }

    private WorldHub(
            List<FeedWorld> worlds,
            ViewScope anonymous,
            ObjectMapper mapper,
            PublicIds ids,
            boolean deflateTicks,
            @Nullable String pageBuild) {
        this.ids = ids;
        this.mapper = mapper;
        this.pageBuild = pageBuild;
        this.anonymous = anonymous;
        this.deflateTicks = deflateTicks;
        for (FeedWorld w : worlds) {
            this.worlds.put(w.number(), w);
            Map<ViewScope, Audience> a = new LinkedHashMap<>();
            a.put(ViewScope.EVERYTHING, new Audience(new ScopedPool(ViewScope.EVERYTHING, ids), new ArrayList<>()));
            a.put(anonymous, new Audience(new ScopedPool(anonymous, ids), new ArrayList<>()));
            audiences.put(w, a);
            owners.put(w, new HashMap<>());
        }
    }

    public List<FeedWorld> worlds() {
        return List.copyOf(worlds.values());
    }

    /** Names no world in {@link #join}: the viewer watches the realm's first. */
    public static final int FIRST = -1;

    /**
     * Seeds a new viewer with world {@code world}, or with the realm's first when it has no world of that number: a
     * staff member's ({@link ViewScope#EVERYTHING}) when {@code session} is given, else an anonymous one. The viewer is
     * sent its world's frames until {@link #leave}. A viewer whose scope is {@link ViewScope#NOTHING} watches no world.
     */
    public Watcher join(StreamClient client, @Nullable String session, int world) {
        return join(client, session, session != null ? ViewScope.EVERYTHING : anonymous, world);
    }

    /**
     * {@link #join} in {@code scope}, whose audience ({@link ViewScope#rows}) must be {@link ViewScope#EVERYTHING}, a
     * {@link StaffScope} or the anonymous one. A staff scope's audience at a world is made, from the world as it stands,
     * when its first viewer comes, and goes with its last.
     */
    public Watcher join(StreamClient client, @Nullable String session, ViewScope scope, int world) {
        Watcher w = new Watcher(client, scope, session, null);
        if (w.audience != ViewScope.EVERYTHING && w.audience != anonymous && !(w.audience instanceof StaffScope)) {
            throw new IllegalArgumentException("no audience of " + scope);
        }
        return joined(w, world);
    }

    /**
     * {@link #join} for a session that is not staff's, which owns the characters {@code owns}, by name: its viewers are
     * sent each world as an {@link OwnerScope} of the session's sees it, one audience of its own per world whose
     * players go under the public's ids, and of the chat the lines that reach those characters
     * ({@link ViewScope#owner}).
     */
    public Watcher joinOwner(StreamClient client, String session, Set<String> owns, int world) {
        return joined(new Watcher(client, anonymous, session, Set.copyOf(owns)), world);
    }

    private Watcher joined(Watcher w, int world) {
        StreamClient client = w.client;
        watchers.add(w);
        if (pageBuild != null) {
            client.offer(envelope("build", pageBuild));
        }
        client.offer(envelope("snapshot", List.of()));
        client.offer(envelope("serverTime", System.currentTimeMillis()));
        client.offer(envelope("worlds", worldList(w.scope)));
        if (w.scope != ViewScope.NOTHING) {
            int first = worlds.keySet().iterator().next();
            watch(w, worlds.containsKey(world) ? world : first);
        }
        return w;
    }

    /**
     * Moves the viewer to world {@code number}, seeding it; false for a world the realm has not, and for a viewer whose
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
                    w.peeked = -1;
                    w.peekedAs = -1;
                }
                rewatch(was);
            }
        }
        synchronized (world) {
            Audience a;
            try {
                a = audienceOf(world, w);
            } catch (RuntimeException e) {
                LOG.error("world {}: a session's audience could not be made; closing its viewer", number, e);
                Thread.ofVirtual().name("map-hub-restart").start(w.client::close);
                return true;
            }
            synchronized (w) {
                w.world = number;
                if (!a.watchers().contains(w)) {
                    a.watchers().add(w);
                }
                BinaryMessage seed;
                try {
                    seed = frame(
                            world,
                            true,
                            a.pool().seed(world),
                            a.pool(),
                            List.of(),
                            List.of(),
                            List.of(),
                            w.scope.ticks(world.ticksKept()),
                            w.scope.memory(world.memoryKept()));
                } catch (RuntimeException e) {
                    restart(world, a, e);
                    return true;
                }
                w.client.offer(new BinaryMessage(
                        WorldWire.hello(number, world.realm(), world.name(), world.interval(), world.tickMs())));
                w.client.offer(seed);
                long last = published.getOrDefault(world, 0L);
                List<HeardLine> heard = new ArrayList<>();
                for (ChatLine line : world.chat()) {
                    if (line.seq() <= last && w.scope.hears(line, sender(world, line))) {
                        ChatLine l = asHeard(line, a.pool());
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
                w.client.offer(envelope("chat-history", Map.of("world", number, "lines", heard)));
            }
        }
        return true;
    }

    public void leave(Watcher w) {
        watchers.remove(w);
        FeedWorld world;
        synchronized (w) {
            world = worlds.get(w.world);
        }
        if (world != null) {
            synchronized (world) {
                drop(world, w);
                rewatch(world);
            }
        }
    }

    /**
     * The audience {@code w} is to be in at {@code world}: its scope's, or for a session owning characters the session's
     * own, made and seeded from the world as it stands when it has none. Under the world's monitor.
     */
    private Audience audienceOf(FeedWorld world, Watcher w) {
        Map<ViewScope, Audience> all = audiences.get(world);
        if (w.owns == null || w.session == null) {
            Audience a = all.get(w.audience);
            if (a == null && w.audience instanceof StaffScope staff) {
                ScopedPool pool = new ScopedPool(staff, ids);
                pool.rebuild(world);
                a = new Audience(pool, new ArrayList<>());
                all.put(staff, a);
            }
            return a;
        }
        Map<String, OwnerScope> mine = owners.get(world);
        OwnerScope scope = mine.get(w.session);
        if (scope == null) {
            scope = new OwnerScope(w.owns);
            ScopedPool pool = new ScopedPool(scope, all.get(anonymous).pool());
            pool.rebuild(world);
            all.put(scope, new Audience(pool, new ArrayList<>()));
            mine.put(w.session, scope);
        }
        w.audience = scope;
        w.scope = ViewScope.owner(scope, w.owns);
        return all.get(scope);
    }

    /**
     * Takes {@code w} out of its audience at {@code world}, and a session's own audience, or a staff scope's, with its
     * last viewer.
     */
    private void drop(FeedWorld world, Watcher w) {
        Audience a = audiences.get(world).get(w.audience);
        if (a == null) {
            return;
        }
        a.watchers().remove(w);
        if (a.pool().scope() instanceof OwnerScope o && a.watchers().isEmpty()) {
            audiences.get(world).remove(o);
            owners.get(world).values().remove(o);
        }
        if (a.pool().scope() instanceof StaffScope staff && a.watchers().isEmpty()) {
            audiences.get(world).remove(staff);
        }
    }

    /**
     * Sends the viewer, from now on, what the player it holds under {@code key} holds ({@link #details}), when its
     * scope lets it be sent that player's ({@link ViewScope#details}); -1, or a player its scope keeps from it, for
     * none. The world's feed is asked for the details of every player some viewer of the world is sent them of. A
     * session's viewer is answered at once when they will not come, its scope's or a feed that takes no watch
     * ({@link #noDetails}).
     */
    public void inspect(Watcher w, long key) {
        FeedWorld world;
        synchronized (w) {
            world = worlds.get(w.world);
        }
        if (world == null) {
            return;
        }
        synchronized (world) {
            Audience a = audiences.get(world).get(w.audience);
            long feedKey = key < 0 || a == null || !a.watchers().contains(w)
                    ? -1
                    : a.pool().feedKey("players", key);
            List<@Nullable Object> row = feedKey < 0 ? null : world.row("players", feedKey);
            boolean allowed = row != null && w.scope.details(row);
            synchronized (w) {
                w.inspected = allowed ? feedKey : -1;
                w.inspectedAs = allowed ? key : -1;
            }
            rewatch(world);
            if (key >= 0 && w.session != null && (!allowed || !world.takesWatch())) {
                // None will come: a session's page drops what it holds open for them. The anonymous are told nothing.
                w.client.offer(noDetails(world, key));
                return;
            }
            WorldWire.PlayerDetails d = allowed ? world.details(feedKey) : null;
            if (d != null) {
                synchronized (w) {
                    if (w.inspected == feedKey) {
                        w.client.offer(details(world, key, d));
                    }
                }
            }
        }
    }

    /**
     * A {@code details} text frame saying none will come of the player at {@code key}: {@code {"world", "key", "none":
     * true}}.
     */
    private TextMessage noDetails(FeedWorld world, long key) {
        Map<String, Object> o = new LinkedHashMap<>();
        o.put("world", world.number());
        o.put("key", key);
        o.put("none", true);
        return envelope("details", o);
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
            long feedKey = key < 0 || a == null || !a.watchers().contains(w)
                    ? -1
                    : a.pool().feedKey("players", key);
            List<@Nullable Object> row = feedKey < 0 ? null : world.row("players", feedKey);
            boolean allowed = row != null && w.scope.details(row);
            synchronized (w) {
                if (w.peeked == (allowed ? feedKey : -1)) {
                    return;
                }
                w.peeked = allowed ? feedKey : -1;
                w.peekedAs = allowed ? key : -1;
            }
            rewatch(world);
            WorldWire.PlayerDetails d = allowed ? world.details(feedKey) : null;
            if (d != null) {
                synchronized (w) {
                    if (w.peeked == feedKey) {
                        w.client.offer(details(world, key, d));
                    }
                }
            }
        }
    }

    /**
     * A player of a world watched for a page of the website's own (the staff character page), beside the viewers': its
     * details asked of the feed while it is open, and {@code changed} run after each frame of its world is applied.
     */
    public final class Probe implements AutoCloseable {
        private final FeedWorld world;
        private final long key;
        private final Runnable changed;

        private Probe(FeedWorld world, long key, Runnable changed) {
            this.world = world;
            this.key = key;
            this.changed = changed;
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

    /**
     * Watches the player at feed key {@code key} of {@code world} until the probe is closed: the feed is asked for its
     * details, and {@code changed} is run, on the feed's thread, after each frame of the world is applied.
     */
    public Probe probe(FeedWorld world, long key, Runnable changed) {
        Probe p = new Probe(world, key, changed);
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
     * {@code d} as a {@code details} text frame: {@code {"world", "key", "inv", "bank"}}, each stack {@code [id,
     * amount, bits]}, or {@code {"world", "key", "gone": true}} for a player gone; {@code key} the viewer's.
     */
    private TextMessage details(FeedWorld world, long key, WorldWire.PlayerDetails d) {
        Map<String, Object> o = new LinkedHashMap<>();
        o.put("world", world.number());
        o.put("key", key);
        if (d.gone()) {
            o.put("gone", true);
        } else {
            o.put("inv", stacks(d.inventory()));
            o.put("bank", stacks(d.bank()));
        }
        return envelope("details", o);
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
                        if (d.gone()) {
                            w.client.offer(details(world, w.inspected == d.key() ? w.inspectedAs : w.peekedAs, d));
                            continue;
                        }
                        List<@Nullable Object> row = world.row("players", d.key());
                        long key = a.pool().key("players", d.key());
                        if (row != null && key >= 0 && w.scope.details(row)) {
                            w.client.offer(details(world, key, d));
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
        for (Audience a : audiences.get(world).values()) {
            for (Watcher w : a.watchers()) {
                synchronized (w) {
                    if (w.inspected >= 0 && withheld(world, w, w.inspected)) {
                        w.inspected = -1;
                        w.inspectedAs = -1;
                        changed = true;
                    }
                    if (w.peeked >= 0 && withheld(world, w, w.peeked)) {
                        w.peeked = -1;
                        w.peekedAs = -1;
                        changed = true;
                    }
                }
            }
        }
        if (changed) {
            rewatch(world);
        }
    }

    private static boolean withheld(FeedWorld world, Watcher w, long key) {
        List<@Nullable Object> row = world.row("players", key);
        return row != null && !w.scope.details(row);
    }

    /** The viewers opened under {@code session}. */
    public List<Watcher> watchersOf(String session) {
        List<Watcher> out = new ArrayList<>();
        for (Watcher w : watchers) {
            if (session.equals(w.session)) {
                out.add(w);
            }
        }
        return out;
    }

    /**
     * The anonymous audience's ids of each world's logins, for a service started after this one to take back
     * ({@link #restoreIds}), so a login keeps its id across the restart; saved at {@code savedMs}, epoch ms.
     */
    KeptIds keptIds(long savedMs) {
        byte[] salt = new byte[16];
        new java.security.SecureRandom().nextBytes(salt);
        Map<Integer, List<ScopedPool.Kept>> byWorld = new LinkedHashMap<>();
        for (FeedWorld world : worlds.values()) {
            synchronized (world) {
                byWorld.put(
                        world.number(),
                        audiences.get(world).get(anonymous).pool().kept("players", salt));
            }
        }
        return new KeptIds(savedMs, ids.state(), java.util.HexFormat.of().formatHex(salt), byWorld);
    }

    /** The ids given so far, for a service started after this one to go on from. */
    PublicIds.State idsState() {
        return ids.state();
    }

    /** Takes back the ids a service before this one kept ({@link #keptIds}); before any frame of its worlds. */
    void restoreIds(KeptIds kept) {
        ids.restore(kept.ids());
        byte[] salt = java.util.HexFormat.of().parseHex(kept.salt());
        for (FeedWorld world : worlds.values()) {
            List<ScopedPool.Kept> k = kept.worlds().get(world.number());
            if (k != null) {
                synchronized (world) {
                    audiences.get(world).get(anonymous).pool().restore("players", k, salt, kept.savedMs());
                }
            }
        }
    }

    /** Applies {@code change}, which {@code world} has just made under its monitor, to each audience, and sends it. */
    void publish(FeedWorld world, FeedWorld.Change change) {
        if (change.empty()) {
            return;
        }
        try {
            published(world, change);
        } finally {
            for (Probe p : probes.getOrDefault(world, List.of())) {
                try {
                    p.changed.run();
                } catch (RuntimeException e) {
                    LOG.warn("world {}: a probe's listener failed", world.number(), e);
                }
            }
        }
    }

    private void published(FeedWorld world, FeedWorld.Change change) {
        synchronized (world) {
            forgetWithheld(world);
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
            for (Audience a : audiences.get(world).values()) {
                List<WorldWire.Bubble> seen = new ArrayList<>();
                for (List<WorldWire.Bubble> records : bubbles.values()) {
                    WorldWire.Bubble sent = a.pool().scope().bubble(records);
                    if (sent != null) {
                        seen.add(sent);
                    }
                }
                List<WorldWire.TickTime> ticks = a.pool().scope().ticks(change.ticks());
                List<WorldWire.Memory> memory = a.pool().scope().memory(change.memory());
                // The frame each of the audience's viewers is sent, by the chat it hears: viewers who hear the same
                // lines, marked alike, share one.
                Map<List<Long>, BinaryMessage> frames = new HashMap<>();
                Map<Watcher, BinaryMessage> sends = new LinkedHashMap<>();
                try {
                    Map<String, WorldWire.Changes> delta = a.pool().delta(world, change);
                    if (a.watchers().isEmpty()) {
                        continue;
                    }
                    List<WorldWire.Projectile> shots = shots(a.pool(), change.projectiles());
                    for (Watcher w : a.watchers()) {
                        List<ChatLine> lines = new ArrayList<>();
                        List<Long> marks = new ArrayList<>();
                        for (ChatLine line : change.chat()) {
                            if (w.scope.hears(line, sender(world, line))) {
                                ChatLine heard = asHeard(line, a.pool());
                                boolean distant = w.scope.distant(line);
                                lines.add(heard);
                                marks.add(line.seq() * 2 + (distant ? 1 : 0));
                            }
                        }
                        if (delta == null
                                && lines.isEmpty()
                                && seen.isEmpty()
                                && shots.isEmpty()
                                && ticks.isEmpty()
                                && memory.isEmpty()) {
                            continue;
                        }
                        BinaryMessage frame = frames.get(marks);
                        if (frame == null) {
                            List<WorldWire.Chat> chat = new ArrayList<>(lines.size());
                            for (int i = 0; i < lines.size(); i++) {
                                chat.add(chat(lines.get(i), (marks.get(i) & 1) != 0));
                            }
                            frame = frame(
                                    world,
                                    false,
                                    delta == null ? Map.of() : delta,
                                    a.pool(),
                                    chat,
                                    seen,
                                    shots,
                                    ticks,
                                    memory);
                            frames.put(marks, frame);
                        }
                        sends.put(w, frame);
                    }
                } catch (RuntimeException ex) {
                    restart(world, a, ex);
                    continue;
                }
                for (Map.Entry<Watcher, BinaryMessage> send : sends.entrySet()) {
                    Watcher w = send.getKey();
                    synchronized (w) {
                        if (w.world == world.number()) {
                            w.client.offer(send.getValue());
                        }
                    }
                }
            }
        }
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
     * and {@code memory}
     * as it is sent them, its tick the feed's last (0 before any); a seed ({@code full}) deflated, once for
     * every viewer: the socket's own compression is off ({@link MapWeb}), which would deflate it again for each. Where
     * the audience holds players under the feed's keys, a line names its speaker by the speaker's row, which also
     * carries the line over its head.
     */
    private BinaryMessage frame(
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
        if (!full && !deflateTicks) {
            return new BinaryMessage(frame);
        }
        byte[] out = WorldWire.deflated(frame);
        deflateNanos.add(System.nanoTime() - t1);
        return new BinaryMessage(out);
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
     * {@code line} as {@code pool}'s audience is sent it, in its frames and its history alike: its speaker under the
     * key the audience holds the speaker's row by, -1 when it holds none (the speaker gone, hidden, or never named).
     */
    private static ChatLine asHeard(ChatLine line, ScopedPool pool) {
        long key = line.fromIndex() < 0 ? -1 : pool.key("players", line.fromIndex());
        return new ChatLine(line.seq(), line.tick(), line.at(), line.kind(), line.from(), key, line.to(), line.text());
    }

    /**
     * After a frame of audience {@code a} failed partway: its pool may have taken a change its viewers were never
     * sent, so the ranks of its next frame would name other rows than they hold. Its viewers' sockets are closed, which
     * a page answers by opening another and being seeded afresh, and the pool takes the world anew.
     */
    private void restart(FeedWorld world, Audience a, RuntimeException e) {
        LOG.error(
                "world {}: a frame for its {} viewer(s) of one audience failed; closing them to be seeded afresh",
                world.number(),
                a.watchers().size(),
                e);
        for (Watcher w : List.copyOf(a.watchers())) {
            a.watchers().remove(w);
            Thread.ofVirtual().name("map-hub-restart").start(w.client::close);
        }
        try {
            a.pool().rebuild(world);
        } catch (RuntimeException again) {
            LOG.error(
                    "world {}: the audience's rows could not be taken anew; it starts from none",
                    world.number(),
                    again);
            a.pool().forget();
        }
    }

    /** The row of the player who sent {@code line}, as the world holds it now; null when it holds none. */
    private static @Nullable List<@Nullable Object> sender(FeedWorld world, ChatLine line) {
        return line.fromIndex() < 0 ? null : world.row("players", line.fromIndex());
    }

    /** Sends every viewer the realm's worlds as its audience sees them: a staff scope's as it lists them, else the public's. */
    public void broadcastWorlds() {
        Map<ViewScope, TextMessage> lists = new HashMap<>();
        TextMessage other = envelope("worlds", worldList(anonymous));
        for (Watcher w : watchers) {
            ViewScope a = w.audience;
            w.client.offer(a == ViewScope.EVERYTHING || a instanceof StaffScope
                    ? lists.computeIfAbsent(a, s -> envelope("worlds", worldList(s)))
                    : other);
        }
    }

    /** Each world {@code scope} lists, as it lists it. */
    List<Map<String, Object>> worldList(ViewScope scope) {
        List<Map<String, Object>> out = new ArrayList<>();
        for (FeedWorld w : worlds.values()) {
            Map<String, Object> o = scope.listing(w);
            if (o != null) {
                out.add(o);
            }
        }
        return out;
    }

    private TextMessage envelope(String event, Object data) {
        return new TextMessage(mapper.writeValueAsString(Map.of("e", event, "d", data)));
    }
}
