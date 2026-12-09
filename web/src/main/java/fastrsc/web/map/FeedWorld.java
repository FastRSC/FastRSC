package fastrsc.web.map;

import java.util.ArrayDeque;
import java.util.ArrayList;
import java.util.Collections;
import java.util.Deque;
import java.util.HashMap;
import java.util.HashSet;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.Set;
import java.util.function.Predicate;
import java.util.regex.Pattern;
import openrsc.bot.render.MobGait;
import openrsc.livemap.live.WorldWire;
import org.jspecify.annotations.Nullable;
import tools.jackson.databind.JsonNode;

/**
 * One world as its feed's frames left it: every row of each class by key, the last {@link #CHAT_KEPT} chat lines, the
 * live ticks timed and the memory read over the last {@link #TIMES_KEPT_MS}, and the world's name and tick from its
 * {@code hello}. The frames are fastrsc's world feed's, binary ({@link WorldWire}) or JSON: a
 * {@code hello}, then {@code tick} frames whose classes carry rows new, rows changed and keys gone, the first
 * {@code full}. Thread-safe: every method holds the world's monitor, which a caller may hold across several.
 */
public final class FeedWorld {

    /** The classes a feed carries, in the order it sends them. */
    public static final List<String> CLASSES = WorldWire.CLASSES;

    /**
     * The columns of a feed's row: live-map's {@code WorldPool} row, then the feed's own; a hello naming other columns
     * is refused. Flags: 1 in the wilderness, 2 opted out, 4 invisible staff, {@link #DIALOGUE}, {@link #NAMED},
     * {@link #PUBLIC_ITEM}.
     */
    public static final List<String> COLUMNS = WorldWire.COLUMNS;

    /**
     * The flags' bit saying the row's line over its head ({@code msg}) was said for it by the server or a plugin, an
     * NPC's line or a player's side of a dialogue, not typed in public chat. A feed that does not mark its lines never
     * sets it, so its lines count as typed.
     */
    public static final long DIALOGUE = 8;

    /** The flags' bits of a player who opted out of the public map, and of invisible staff. */
    public static final long OPTED_OUT = 2;

    public static final long HIDDEN_STAFF = 4;
    /** The flags' bit saying the row's {@link #DIALOGUE} line holds the name of a player in the world. */
    public static final long NAMED = 16;

    /**
     * The flags' bit saying a ground item shows to every player: nobody's, or one whose owner's time has run out. Without
     * it the item shows to its owner alone (or the few the game lets see another's), or came from a feed that does not
     * mark its items: either way a private one.
     *
     * @see <a href="https://gitlab.com/openrsc/openrsc/-/blob/273e630b6/server/src/com/openrsc/server/model/entity/GroundItem.java#L147-L166">GroundItem.isInvisibleTo</a>
     */
    public static final long PUBLIC_ITEM = 32;

    /**
     * The flags' bit staff are sent on a ground item without {@link #PUBLIC_ITEM}, which the page marks as private: the
     * service's, never the feed's.
     */
    public static final long PRIVATE_ITEM = 64;

    /**
     * How long the game's client shows a hit splat (1 s) and a line over a head or a bubble (3 s): its timers of 150
     * cycles of 20 ms, the splat drawn while the 200-cycle combat timer is above 150. A row sent whole carries each only
     * while it is shown ({@link ScopedPool}).
     *
     * @see <a href="https://gitlab.com/openrsc/openrsc/-/blob/273e630b6/Client_Base/src/orsc/PacketHandler.java#L2644">PacketHandler: messageTimeout = 150</a>
     * @see <a href="https://gitlab.com/openrsc/openrsc/-/blob/273e630b6/Client_Base/src/orsc/mudclient.java#L6808">mudclient: the splat while combatTimeout > 150</a>
     * @see <a href="https://gitlab.com/openrsc/openrsc/-/blob/273e630b6/Client_Base/src/orsc/mudclient.java#L397">mudclient: 20 ms a cycle</a>
     */
    static final long SPLAT_SHOWN_MS = 1_000;

    static final long LINE_SHOWN_MS = 3_000;
    static final long BUBBLE_SHOWN_MS = 3_000;

    /**
     * How long the game's client draws a mob's hits bar after a hit (4 s): only while its combat timer, set to 200
     * cycles of 20 ms by each hit, runs, whether or not the mob is fighting or hurt. A row sent whole carries a hit's
     * tick that long, its damage only while the splat shows.
     *
     * @see <a href="https://gitlab.com/openrsc/openrsc/-/blob/273e630b6/Client_Base/src/orsc/PacketHandler.java#L2686">PacketHandler: combatTimeout = 200 on a hit</a>
     * @see <a href="https://gitlab.com/openrsc/openrsc/-/blob/273e630b6/Client_Base/src/orsc/mudclient.java#L6795-L6806">mudclient: the bar while combatTimeout > 0</a>
     */
    static final long BAR_SHOWN_MS = 4_000;

    static final int CHAT_KEPT = 500;

    /** How far back the ticks timed and the memory read are kept, for a new viewer's graph. */
    static final long TIMES_KEPT_MS = 90_000;

    /** The tick the times are kept by for a feed whose hello does not say (a tick of 0 ms): authentic's. */
    static final int DEFAULT_TICK_MS = 640;

    /**
     * What a frame changed: each class's keys whose rows are new, changed or gone, the chat lines it brought and the
     * teleport bubbles it showed, which no one is sent again: a viewer seeded after the frame is sent none of them.
     * {@code renewed} holds the keys among them whose row may be another mob's than the one the key held: a {@code u}
     * on a held key, which the feed sends for a mob new at its index, and in a full snapshot every key held before it,
     * since the frames a feed skips for one (a reader that fell behind) may have held its mob's leaving and another's
     * coming, or a stretch out of sight.
     * {@code emptied} says the world holds no row now, whatever {@code keys} lists: a frame that failed partway may have
     * left keys out, so whoever was sent rows of the world drops them all. {@code full} says the frame was a full
     * snapshot, whose renewed keys may hold the same mobs as before. {@code ticks} and {@code memory} are the live ticks
     * timed and the memory read that the frame brought, {@code details} what watched players hold ({@link #details}),
     * and {@code views} says the frame moved a followed player's view ({@link FeedWorld#view(long)}).
     */
    public record Change(
            Map<String, Set<Long>> keys,
            Map<String, Set<Long>> renewed,
            List<ChatLine> chat,
            boolean emptied,
            boolean full,
            List<WorldWire.Bubble> bubbles,
            List<WorldWire.TickTime> ticks,
            List<WorldWire.Memory> memory,
            List<WorldWire.PlayerDetails> details,
            List<WorldWire.Projectile> projectiles,
            boolean views) {

        static final Change NONE = new Change(Map.of(), Map.of(), List.of(), false, false);

        /** A change that moved no followed player's view. */
        public Change(
                Map<String, Set<Long>> keys,
                Map<String, Set<Long>> renewed,
                List<ChatLine> chat,
                boolean emptied,
                boolean full,
                List<WorldWire.Bubble> bubbles,
                List<WorldWire.TickTime> ticks,
                List<WorldWire.Memory> memory,
                List<WorldWire.PlayerDetails> details,
                List<WorldWire.Projectile> projectiles) {
            this(keys, renewed, chat, emptied, full, bubbles, ticks, memory, details, projectiles, false);
        }

        /** What a views frame brought ({@link FeedWorld#views}): followed players' views, nothing else. */
        static Change viewsMoved() {
            return new Change(
                    Map.of(), Map.of(), List.of(), false, false, List.of(), List.of(), List.of(), List.of(), List.of(),
                    true);
        }

        /** A change that launched no projectile. */
        public Change(
                Map<String, Set<Long>> keys,
                Map<String, Set<Long>> renewed,
                List<ChatLine> chat,
                boolean emptied,
                boolean full,
                List<WorldWire.Bubble> bubbles,
                List<WorldWire.TickTime> ticks,
                List<WorldWire.Memory> memory,
                List<WorldWire.PlayerDetails> details) {
            this(keys, renewed, chat, emptied, full, bubbles, ticks, memory, details, List.of());
        }

        /** A change that brought no player's details. */
        public Change(
                Map<String, Set<Long>> keys,
                Map<String, Set<Long>> renewed,
                List<ChatLine> chat,
                boolean emptied,
                boolean full,
                List<WorldWire.Bubble> bubbles,
                List<WorldWire.TickTime> ticks,
                List<WorldWire.Memory> memory) {
            this(keys, renewed, chat, emptied, full, bubbles, ticks, memory, List.of());
        }

        /** What a {@link WorldWire.Details} frame brought: its players' details, nothing else. */
        static Change details(List<WorldWire.PlayerDetails> details) {
            return new Change(Map.of(), Map.of(), List.of(), false, false, List.of(), List.of(), List.of(), details);
        }

        /** A change that brought no tick timed and no memory read. */
        public Change(
                Map<String, Set<Long>> keys,
                Map<String, Set<Long>> renewed,
                List<ChatLine> chat,
                boolean emptied,
                boolean full,
                List<WorldWire.Bubble> bubbles) {
            this(keys, renewed, chat, emptied, full, bubbles, List.of(), List.of());
        }

        /** A change that shows no teleport bubble. */
        public Change(
                Map<String, Set<Long>> keys,
                Map<String, Set<Long>> renewed,
                List<ChatLine> chat,
                boolean emptied,
                boolean full) {
            this(keys, renewed, chat, emptied, full, List.of());
        }

        /** Whether it changed nothing: a full snapshot never is, since what it does not show is gone. */
        public boolean empty() {
            return keys.isEmpty()
                    && chat.isEmpty()
                    && bubbles.isEmpty()
                    && ticks.isEmpty()
                    && memory.isEmpty()
                    && details.isEmpty()
                    && projectiles.isEmpty()
                    && !views
                    && !emptied
                    && !full;
        }

        /** Whether {@code key}'s row of {@code cls} is another mob's than the one it held before this frame. */
        public boolean renewed(String cls, long key) {
            Set<Long> r = renewed.get(cls);
            return r != null && r.contains(key);
        }
    }

    /** A frame that does not read as the feed's format. */
    public static class BadFrame extends RuntimeException {
        BadFrame(String why) {
            super(why);
        }
    }

    /** A feed of a format this service does not read: the feed and the service are of different builds. */
    public static final class UnknownFormat extends BadFrame {
        UnknownFormat(long format) {
            super("the feed's frames are of format " + format + "; this map service reads format " + WorldWire.FORMAT
                    + " only, so it reads none of them: run the map service and the worlds of one build");
        }
    }

    private final int number;
    private final Map<String, Map<Long, List<@Nullable Object>>> rows = new LinkedHashMap<>();
    /** What watched players hold, by their keys: each one's last record, while its player is in the world. */
    private final Map<Long, WorldWire.PlayerDetails> details = new HashMap<>();
    /**
     * Every record the feed sent of a player whose row is there, watched or not, with what the ones after it left out
     * filled in: what a record that leaves a part out stands on. The feed sends a
     * player's records in order from the one with both lists it sends when its watch of the player begins, and a record
     * whose list is not held here is one sent before that, passed over.
     */
    private final Map<Long, WorldWire.PlayerDetails> held = new HashMap<>();

    private final Deque<ChatLine> chat = new ArrayDeque<>();
    private @Nullable String name;
    private @Nullable String realm;
    private int interval = 1;
    private int tickMs;
    private long tick = -1;
    private final Deque<WorldWire.TickTime> ticksKept = new ArrayDeque<>();
    private final Deque<WorldWire.Memory> memoryKept = new ArrayDeque<>();
    private long seq;
    private boolean live;
    /** Whether the feed has carried a full snapshot or been lost since the world was made: its state known either way. */
    private boolean heard;
    /** The last few seconds' tick frames: each one's tick and when it was read, oldest first. */
    private final Deque<long[]> arrivals = new ArrayDeque<>();
    private final Deque<Seen<WorldWire.Bubble>> recentBubbles = new ArrayDeque<>();
    private final Deque<Seen<WorldWire.Projectile>> recentShots = new ArrayDeque<>();
    /**
     * The players' and NPCs' walks as the public's game client steps them ({@link MobGait}), by key: each row the public
     * is sent, as its frames are read, a mob new to the public placed where it first shows.
     */
    private final Map<String, Map<Long, Walk>> gaits = Map.of("players", new HashMap<>(), "npcs", new HashMap<>());

    /**
     * A mob's walk ({@link MobGait}), the tick since which the public's client has held it, before which it was sent none
     * of the mob's hits, lines and bubbles, and its hits bar's steps of 30 as of its last hit, the only time the client
     * learns its hits (mudclient.java:6603, 6803; PacketHandler.java:1916, 2686), -1 for none.
     */
    private static final class Walk {
        final MobGait gait;
        long since;
        @Nullable Long hitTick;
        int hitBar = -1;
        int x;
        int z;
        /** When the frame that last sent it to another tile was read; {@link Long#MIN_VALUE} for none. */
        long movedMs = Long.MIN_VALUE;

        Walk(MobGait gait, long since, int x, int z) {
            this.gait = gait;
            this.since = since;
            this.x = x;
            this.z = z;
        }
    }

    /**
     * A player's or NPC's walk as the public's game client has it at a moment ({@link #gait}): {@code gait} stepped to
     * then, {@code since} the tick from which the client was sent the mob's hits, lines and bubbles, and {@code hitBar}
     * its hits bar's steps of 30 as of its last hit, -1 for none, and {@code movedMs} when the frame that last sent it
     * to another tile was read, {@link Long#MIN_VALUE} for none.
     */
    public record Walked(MobGait gait, long since, int hitBar, long movedMs) {}

    /** Who asks the feed for the details of the players {@link #watch} names; null asks nobody. */
    private volatile java.util.function.@Nullable Consumer<Set<Long>> asker;

    private Set<Long> watched = Set.of();

    /** Whether the feed read takes a watch: false for one that names no reader or refused the asking. */
    private volatile boolean takesWatch = true;

    /**
     * Asks the feed, through whoever reads it ({@link #askWith}), for the details of the players at {@code keys}, and
     * no others; a feed that does not take the asking sends none. The details kept of a player no longer watched go:
     * the feed sends no change of them, so a later watch waits for the feed's fresh record rather than showing an old one.
     */
    public void watch(Set<Long> keys) {
        java.util.function.Consumer<Set<Long>> a;
        synchronized (this) {
            if (keys.equals(watched)) {
                return;
            }
            watched = Set.copyOf(keys);
            details.keySet().retainAll(watched);
            a = asker;
        }
        if (a != null) {
            a.accept(watched);
        }
    }

    /**
     * A followed player's view as its feed sent it: what the player's game client was told is around it, the server's own
     * local lists. {@code cells} are the cells of 8 by 8 tiles about the player's own within which its client holds the
     * scenery; {@code players} and {@code npcs} the keys of the players and NPCs in its view, {@code ground} its ground
     * items' keys, each ascending.
     */
    public record View(long cells, long[] players, long[] npcs, long[] ground) {
        /** Whether the view holds the row of {@code cls} at {@code key}; never a scenery row's, which go by their tile. */
        public boolean holds(String cls, long key) {
            long[] in = switch (cls) {
                case "players" -> players;
                case "npcs" -> npcs;
                case "ground" -> ground;
                default -> null;
            };
            return in != null && java.util.Arrays.binarySearch(in, key) >= 0;
        }
    }

    /** The views the feed sent of the players {@link #view(Set)} names, by key, while each is in the world. */
    private final Map<Long, View> views = new HashMap<>();

    private Set<Long> viewed = Set.of();

    /**
     * Asks the feed, through whoever reads it ({@link #askWith}), for the views of the players at {@code keys}, and no
     * others. A view kept of a player no longer followed goes.
     */
    public void view(Set<Long> keys) {
        java.util.function.Consumer<Set<Long>> a;
        synchronized (this) {
            if (keys.equals(viewed)) {
                return;
            }
            viewed = Set.copyOf(keys);
            views.keySet().retainAll(viewed);
            a = asker;
        }
        if (a != null) {
            a.accept(watched);
        }
    }

    /** The keys {@link #view(Set)} last named. */
    public synchronized Set<Long> viewed() {
        return viewed;
    }

    /** The view of the player at {@code key}, as the feed last sent it; null while none came. */
    public synchronized @Nullable View view(long key) {
        return views.get(key);
    }

    /**
     * One views frame: each record's player's view, or for a null view the player gone from the world. A view of a player
     * not followed is not kept.
     */
    public synchronized Change views(Map<Long, @Nullable View> records) {
        for (Map.Entry<Long, @Nullable View> e : records.entrySet()) {
            View v = e.getValue();
            if (v == null || !viewed.contains(e.getKey())) {
                views.remove(e.getKey());
            } else {
                views.put(e.getKey(), v);
            }
        }
        return Change.viewsMoved();
    }

    /** The kind of a feed's views frame, fastrsc's own, which {@link WorldWire} does not read. */
    static final int VIEWS = 64;

    /** A binary views frame, {@code len} bytes at {@code off} of {@code b}, its kind first, as {@link #views} takes it. */
    static Map<Long, @Nullable View> views(byte[] b, int off, int len) {
        int[] at = {off + 1};
        int end = off + len;
        Map<Long, @Nullable View> out = new LinkedHashMap<>();
        uvarint(b, at, end);
        for (long n = uvarint(b, at, end); n > 0; n--) {
            long key = uvarint(b, at, end);
            long cells = uvarint(b, at, end);
            if (cells == 0) {
                out.put(key, null);
                continue;
            }
            long[][] lists = new long[3][];
            for (int l = 0; l < 3; l++) {
                long count = uvarint(b, at, end);
                if (count > end - at[0]) {
                    throw new BadFrame("a view of " + count + " keys in " + (end - at[0]) + " bytes");
                }
                long[] keys = new long[(int) count];
                long last = -1;
                for (int i = 0; i < count; i++) {
                    last += uvarint(b, at, end) + 1;
                    keys[i] = last;
                }
                lists[l] = keys;
            }
            out.put(key, new View(cells - 1, lists[0], lists[1], lists[2]));
        }
        if (at[0] != end) {
            throw new BadFrame("bytes after a views frame: " + (end - at[0]));
        }
        return out;
    }

    private static long uvarint(byte[] b, int[] at, int end) {
        long v = 0;
        for (int shift = 0; shift < 64; shift += 7) {
            if (at[0] >= end) {
                throw new BadFrame("a views frame ends inside a number");
            }
            int c = b[at[0]++] & 0xFF;
            v |= (long) (c & 0x7F) << shift;
            if ((c & 0x80) == 0) {
                return v;
            }
        }
        throw new BadFrame("a number of more than 64 bits");
    }

    /** A JSON views line's {@code d}, as {@link #views} takes it. */
    static Map<Long, @Nullable View> views(JsonNode d) {
        Map<Long, @Nullable View> out = new LinkedHashMap<>();
        for (JsonNode p : list(d.path("players"), "a views frame's players")) {
            long key = p.path("key").asLong(-1);
            if (key < 0) {
                throw new BadFrame("a view without its key");
            }
            if (p.path("gone").asBoolean(false)) {
                out.put(key, null);
                continue;
            }
            out.put(key, new View(
                    p.path("cells").asLong(),
                    longs(p.path("players")),
                    longs(p.path("npcs")),
                    longs(p.path("ground"))));
        }
        return out;
    }

    private static long[] longs(JsonNode a) {
        JsonNode in = list(a, "a view's keys");
        long[] out = new long[in.size()];
        for (int i = 0; i < out.length; i++) {
            out[i] = in.get(i).asLong();
        }
        java.util.Arrays.sort(out);
        return out;
    }

    /** Whether the feed read takes a watch ({@link #takesWatch(boolean)}); true until told otherwise. */
    public boolean takesWatch() {
        return takesWatch;
    }

    /** Sets whether the feed read takes a watch: its reader's id named, or a watch refused. */
    void takesWatch(boolean takes) {
        takesWatch = takes;
    }

    /** The keys {@link #watch} last named. */
    public synchronized Set<Long> watched() {
        return watched;
    }

    /** Has {@code asker} told the feed each set of keys {@link #watch} names from now on. */
    void askWith(java.util.function.Consumer<Set<Long>> asker) {
        this.asker = asker;
    }

    public FeedWorld(int number) {
        this.number = number;
        for (String cls : CLASSES) {
            rows.put(cls, new LinkedHashMap<>());
        }
    }

    public int number() {
        return number;
    }

    /**
     * One frame of the binary feed; a {@code hello} naming another world or format, or a frame out of order, throws
     * {@link BadFrame}.
     */
    public synchronized Change apply(WorldWire.Frame frame, long nowMs) {
        byName = null;
        return switch (frame) {
            case WorldWire.Hello h -> hello(h);
            case WorldWire.Tick t -> tick(t, nowMs);
            case WorldWire.Details d -> details(d);
        };
    }

    /** One frame of the JSON feed, which {@link #apply(WorldWire.Frame, long)} applies. */
    public synchronized Change apply(JsonNode frame, long nowMs) {
        return apply(parse(frame), nowMs);
    }

    /** A JSON feed frame as the binary one it stands for; a {@code hello} naming other columns throws. */
    static WorldWire.Frame parse(JsonNode frame) {
        String event = frame.path("e").asString("");
        JsonNode d = frame.path("d");
        return switch (event) {
            case "hello" -> {
                List<String> columns = new ArrayList<>();
                d.path("columns").forEach(c -> columns.add(c.asString()));
                if (!columns.equals(COLUMNS)) {
                    throw new BadFrame("the feed's columns are " + columns + ", not " + COLUMNS);
                }
                yield new WorldWire.Hello(
                        d.path("world").asInt(-1),
                        d.path("realm").asString(""),
                        d.path("name").isMissingNode() ? null : d.path("name").asString(),
                        d.path("interval").asInt(1),
                        d.path("tickMs").asInt(0));
            }
            case "tick" -> {
                Map<String, WorldWire.ClassDelta> classes = new LinkedHashMap<>();
                for (String cls : CLASSES) {
                    JsonNode c = d.path(cls);
                    List<List<@Nullable Object>> u = new ArrayList<>();
                    for (JsonNode row : c.path("u")) {
                        u.add(row(row));
                    }
                    List<List<@Nullable Object>> p = new ArrayList<>();
                    for (JsonNode patch : c.path("p")) {
                        if (!patch.isArray() || patch.size() == 0) {
                            throw new BadFrame(cls + " patch " + patch);
                        }
                        List<@Nullable Object> out = new ArrayList<>();
                        for (JsonNode v : patch) {
                            out.add(value(v));
                        }
                        p.add(out);
                    }
                    List<Long> r = new ArrayList<>();
                    for (JsonNode gone : c.path("r")) {
                        r.add(gone.asLong());
                    }
                    classes.put(cls, new WorldWire.ClassDelta(u, p, r));
                }
                List<WorldWire.Chat> chat = new ArrayList<>();
                for (JsonNode c : d.path("chat")) {
                    List<Long> heard = new ArrayList<>();
                    for (JsonNode h : c.path("h")) {
                        heard.add(h.asLong());
                    }
                    heard = heard.stream().distinct().sorted().toList();
                    chat.add(new WorldWire.Chat(
                            c.path("k").asString(""),
                            c.path("f").asString(""),
                            c.has("i") ? c.get("i").asInt() : -1,
                            c.hasNonNull("t") ? c.get("t").asString() : null,
                            c.path("m").asString(""),
                            0,
                            0,
                            false,
                            heard));
                }
                List<WorldWire.Bubble> bubbles = new ArrayList<>();
                for (JsonNode b : d.path("bubbles")) {
                    if (!b.isArray() || b.size() != 6) {
                        throw new BadFrame("a bubble " + b);
                    }
                    for (JsonNode v : b) {
                        if (!v.isIntegralNumber() || v.asLong() < 0) {
                            throw new BadFrame("a bubble " + b);
                        }
                    }
                    bubbles.add(new WorldWire.Bubble(
                            b.get(0).asLong(),
                            b.get(1).asLong(),
                            b.get(2).asLong(),
                            b.get(3).asLong(),
                            b.get(4).asLong(),
                            b.get(5).asLong()));
                }
                List<WorldWire.Projectile> projectiles = new ArrayList<>();
                for (JsonNode r : d.path("projectiles")) {
                    if (!r.isArray() || r.size() != 5 || !mobClass(r.get(0)) || !mobClass(r.get(2))
                            || !r.get(1).isIntegralNumber() || r.get(1).asLong() < 0
                            || !r.get(3).isIntegralNumber() || r.get(3).asLong() < 0
                            || !r.get(4).isIntegralNumber() || r.get(4).asLong() < 0) {
                        throw new BadFrame("a projectile " + r);
                    }
                    projectiles.add(new WorldWire.Projectile(r.get(0).asString().equals("npcs"), r.get(1).asLong(),
                            r.get(2).asString().equals("npcs"), r.get(3).asLong(), r.get(4).asLong()));
                }
                List<WorldWire.TickTime> ticks = new ArrayList<>();
                for (JsonNode r : d.path("ticks")) {
                    long[] v = numbers(r, 5, 3, "a tick timed ");
                    ticks.add(new WorldWire.TickTime(v[0], v[1], v[2], v[3], v[4]));
                }
                List<WorldWire.Memory> memory = new ArrayList<>();
                for (JsonNode m : d.path("memory")) {
                    long[] v = numbers(m, 6, 5, "memory read ");
                    memory.add(new WorldWire.Memory(v[0], v[1], v[2], v[3], v[4], v[5]));
                }
                yield new WorldWire.Tick(
                        d.path("tick").asLong(),
                        d.path("full").asBoolean(false),
                        classes,
                        chat,
                        bubbles,
                        ticks,
                        memory,
                        projectiles);
            }
            case "details" -> {
                List<WorldWire.PlayerDetails> players = new ArrayList<>();
                for (JsonNode p : d.path("players")) {
                    if (!p.path("key").isIntegralNumber() || p.path("key").asLong() < 0) {
                        throw new BadFrame("details without a key: " + p);
                    }
                    long key = p.get("key").asLong();
                    JsonNode name = p.path("name");
                    if (name.isNull() || name.isMissingNode()) {
                        players.add(new WorldWire.PlayerDetails(key, null, List.of(), List.of()));
                    } else if (!name.isString()) {
                        throw new BadFrame("details whose name is not a string: " + p);
                    } else {
                        JsonNode fatigue = p.path("fatigue");
                        if (!fatigue.isMissingNode() && !(fatigue.isIntegralNumber() && fatigue.asLong() >= 0)) {
                            throw new BadFrame("details whose fatigue is not a count: " + p);
                        }
                        players.add(new WorldWire.PlayerDetails(key, name.asString(), held(p.path("inv")), held(p.path("bank")),
                                skills(p.path("skills")), quests(p.path("quests")), cache(p.path("cache")),
                                fatigue.isMissingNode() ? null : fatigue.asLong(), worn(p.path("equipment"))));
                    }
                }
                yield new WorldWire.Details(d.path("tick").asLong(), List.copyOf(players));
            }
            default -> throw new BadFrame("no such event: " + event);
        };
    }

    /** A JSON details record's stacks, each {@code [id, amount, bits]}; null for a list the record leaves out. */
    private static @Nullable List<WorldWire.Held> held(JsonNode stacks) {
        if (stacks.isMissingNode()) {
            return null;
        }
        if (!stacks.isArray()) {
            throw new BadFrame("stacks held " + stacks);
        }
        if (stacks.size() > WorldWire.MAX_HELD) {
            throw new BadFrame(stacks.size() + " stacks held");
        }
        List<WorldWire.Held> out = new ArrayList<>();
        for (JsonNode h : stacks) {
            long[] v = numbers(h, 3, 3, "a stack held ");
            out.add(new WorldWire.Held(v[0], v[1], v[2]));
        }
        return List.copyOf(out);
    }

    /** A JSON details record's skills, each {@code [current, max, xp]}; null for none sent. */
    private static @Nullable List<WorldWire.Skill> skills(JsonNode skills) {
        if (skills.isMissingNode()) {
            return null;
        }
        List<WorldWire.Skill> out = new ArrayList<>();
        for (JsonNode k : list(skills, "skills")) {
            long[] v = numbers(k, 3, 3, "a skill ");
            out.add(new WorldWire.Skill(v[0], v[1], v[2]));
        }
        return List.copyOf(out);
    }

    /** A JSON details record's quests, each {@code [id, stage]}, the stage -1 for complete; null for none sent. */
    private static @Nullable List<WorldWire.QuestStage> quests(JsonNode quests) {
        if (quests.isMissingNode()) {
            return null;
        }
        List<WorldWire.QuestStage> out = new ArrayList<>();
        for (JsonNode q : list(quests, "quests")) {
            if (!q.isArray() || q.size() != 2 || !q.get(0).isIntegralNumber() || q.get(0).asLong() < 0
                    || !q.get(1).isIntegralNumber()) {
                throw new BadFrame("a quest " + q);
            }
            out.add(new WorldWire.QuestStage(q.get(0).asLong(), q.get(1).asLong()));
        }
        return List.copyOf(out);
    }

    /** A JSON details record's cache, each {@code [key, kind, value]} ({@link WorldWire#CACHE_KINDS}); null for none sent. */
    private static @Nullable Map<String, Object> cache(JsonNode cache) {
        if (cache.isMissingNode()) {
            return null;
        }
        Map<String, Object> out = new LinkedHashMap<>();
        for (JsonNode e : list(cache, "cache entries")) {
            if (!e.isArray() || e.size() != 3 || !e.get(0).isString() || !e.get(1).isIntegralNumber()) {
                throw new BadFrame("a cache entry " + e);
            }
            JsonNode v = e.get(2);
            Object value = switch (Math.clamp(e.get(1).asLong(), -1, 4)) {
                case 0 -> v.isInt() ? (Object) v.asInt() : null;
                case 1 -> v.isString() ? v.asString() : null;
                case 2 -> v.isBoolean() ? v.asBoolean() : null;
                case 3 -> v.isInt() || v.isLong() ? v.asLong() : null;
                default -> null;
            };
            if (value == null || out.put(e.get(0).asString(), value) != null) {
                throw new BadFrame("a cache entry " + e);
            }
        }
        return Collections.unmodifiableMap(out);
    }

    /** A JSON details record's equipment, each {@code [slot, id, amount, bits]}; null for none sent. */
    private static @Nullable List<WorldWire.Worn> worn(JsonNode worn) {
        if (worn.isMissingNode()) {
            return null;
        }
        List<WorldWire.Worn> out = new ArrayList<>();
        for (JsonNode w : list(worn, "items worn")) {
            long[] v = numbers(w, 4, 4, "an item worn ");
            out.add(new WorldWire.Worn(v[0], v[1], v[2], v[3]));
        }
        return List.copyOf(out);
    }

    private static JsonNode list(JsonNode n, String what) {
        if (!n.isArray()) {
            throw new BadFrame(what + " " + n);
        }
        if (n.size() > WorldWire.MAX_HELD) {
            throw new BadFrame(n.size() + " " + what);
        }
        return n;
    }

    /**
     * A details frame: each record kept for its key while its player's row is there, and a gone one dropping it and
     * passed on; a record of a key with no player row, which the frame's tick frame took out, is passed over. A record
     * passed on holds the lists the key's records left, or neither where this one carries neither.
     */
    private Change details(WorldWire.Details d) {
        if (!live) {
            throw new BadFrame("details before the full snapshot");
        }
        List<WorldWire.PlayerDetails> kept = new ArrayList<>();
        for (WorldWire.PlayerDetails r : d.players()) {
            WorldWire.PlayerDetails p = r;
            if (p.gone()) {
                details.remove(p.key());
                held.remove(p.key());
                kept.add(p);
            } else if (rows.get("players").containsKey(p.key())) {
                WorldWire.PlayerDetails was = held.get(p.key());
                if (was == null && (p.inventory() == null || p.bank() == null)) {
                    continue;
                }
                if (was != null && p.parts() != WorldWire.DETAILS_ALL) {
                    p = new WorldWire.PlayerDetails(p.key(), p.name(), p.inventory() != null ? p.inventory() : was.inventory(),
                            p.bank() != null ? p.bank() : was.bank(), p.skills() != null ? p.skills() : was.skills(),
                            p.quests() != null ? p.quests() : was.quests(), p.cache() != null ? p.cache() : was.cache(),
                            p.fatigue() != null ? p.fatigue() : was.fatigue(), p.equipment() != null ? p.equipment() : was.equipment());
                }
                held.put(p.key(), p);
                if (watched.contains(p.key())) {
                    details.put(p.key(), p);
                }
                kept.add(r.inventory() != null || r.bank() != null ? p
                        : new WorldWire.PlayerDetails(p.key(), p.name(), null, null, p.skills(), p.quests(), p.cache(), p.fatigue(),
                                p.equipment()));
            }
        }
        return kept.isEmpty() ? Change.NONE : Change.details(List.copyOf(kept));
    }

    /** The last details the feed sent of the player at {@code key}; null for none, or a player since gone or renewed. */
    public synchronized WorldWire.@Nullable PlayerDetails details(long key) {
        return details.get(key);
    }

    /**
     * A JSON record of {@code n} whole numbers, each 0 or more, but that those from {@code nullableFrom} on may be
     * null, which reads as -1.
     */
    private static long[] numbers(JsonNode r, int n, int nullableFrom, String what) {
        if (!r.isArray() || r.size() != n) {
            throw new BadFrame(what + r);
        }
        long[] out = new long[n];
        for (int i = 0; i < n; i++) {
            JsonNode v = r.get(i);
            if (v.isNull() && i >= nullableFrom) {
                out[i] = -1;
            } else if (v.isIntegralNumber() && v.asLong() >= 0) {
                out[i] = v.asLong();
            } else {
                throw new BadFrame(what + r);
            }
        }
        return out;
    }

    private Change hello(WorldWire.Hello h) {
        if (h.world() != number) {
            throw new BadFrame("the feed is world " + h.world() + "'s, not " + number + "'s");
        }
        name = h.name() != null ? h.name() : String.valueOf(number);
        realm = h.realm() != null ? h.realm() : "";
        interval = h.interval();
        tickMs = h.tickMs() > 0 ? h.tickMs() : 0;
        return Change.NONE;
    }

    private Change tick(WorldWire.Tick t, long nowMs) {
        if (name == null) {
            throw new BadFrame("a tick before the hello");
        }
        boolean full = t.full();
        if (!full && !live) {
            throw new BadFrame("a delta before the full snapshot");
        }
        validate(t);
        live = true;
        heard = true;
        tick = t.tick();
        keepTimes(t);
        // Never before the last frame's, should the clock step back.
        long read = arrivals.isEmpty() ? nowMs : Math.max(nowMs, arrivals.getLast()[1]);
        arrivals.addLast(new long[] {tick, read});
        while (arrivals.size() > 1 && read - arrivals.getFirst()[1] > BAR_SHOWN_MS + 1_000) {
            arrivals.removeFirst();
        }
        Map<String, Set<Long>> keys = new LinkedHashMap<>();
        Map<String, Set<Long>> renewed = new LinkedHashMap<>();
        Map<String, Map<Long, List<@Nullable Object>>> befores = new HashMap<>();
        for (String cls : CLASSES) {
            Map<Long, List<@Nullable Object>> pool = rows.get(cls);
            Set<Long> touched = new HashSet<>();
            Set<Long> others = new HashSet<>();
            Map<Long, List<@Nullable Object>> before = Map.of();
            if (full) {
                touched.addAll(pool.keySet());
                before = new HashMap<>(pool);
                befores.put(cls, before);
                pool.clear();
            }
            WorldWire.ClassDelta c = t.classes().get(cls);
            if (c == null) {
                continue;
            }
            for (List<@Nullable Object> row : c.u()) {
                List<@Nullable Object> r = checked(row);
                long key = key(r);
                List<@Nullable Object> was = pool.put(key, r);
                if (full) {
                    if (before.containsKey(key)) {
                        others.add(key);
                    }
                } else if (was != null) {
                    others.add(key);
                }
                touched.add(key);
            }
            for (List<@Nullable Object> patch : c.p()) {
                if (!(patch.getFirst() instanceof Long key)) {
                    throw new BadFrame(cls + " patch without a key: " + patch);
                }
                List<@Nullable Object> was = pool.get(key);
                if (was == null) {
                    throw new BadFrame(cls + " patch of " + key + ", which the world has not");
                }
                List<@Nullable Object> now = new ArrayList<>(was);
                for (int i = 1; i + 1 < patch.size(); i += 2) {
                    if (!(patch.get(i) instanceof Long col) || col < 1 || col >= COLUMNS.size()) {
                        throw new BadFrame(cls + " patch of column " + patch.get(i));
                    }
                    while (now.size() <= col) {
                        now.add(null);
                    }
                    now.set(col.intValue(), checkedValue(patch.get(i + 1)));
                }
                pool.put(key, now);
                touched.add(key);
            }
            for (long key : c.r()) {
                pool.remove(key);
                touched.add(key);
            }

            if (!touched.isEmpty()) {
                keys.put(cls, touched);
            }
            if (!others.isEmpty()) {
                renewed.put(cls, others);
            }
        }
        walk("players", keys, renewed, befores.getOrDefault("players", Map.of()), full, read);
        walk("npcs", keys, renewed, befores.getOrDefault("npcs", Map.of()), full, read);
        // A record is its login's: another mob at the key, or none, holds nothing the record says.
        details.keySet()
                .removeIf(k -> !rows.get("players").containsKey(k)
                        || renewed.getOrDefault("players", Set.of()).contains(k));
        held.keySet()
                .removeIf(k -> !rows.get("players").containsKey(k)
                        || renewed.getOrDefault("players", Set.of()).contains(k));
        List<ChatLine> lines = new ArrayList<>();
        for (WorldWire.Chat c : t.chat()) {
            ChatLine line = new ChatLine(
                    ++seq, tick, nowMs, c.kind(), c.from(), c.index(), c.to(), c.text(), hearers(c), invisibleGroup(c));
            lines.add(line);
            chat.addLast(line);
            while (chat.size() > CHAT_KEPT) {
                chat.removeFirst();
            }
        }
        for (WorldWire.Bubble b : t.bubbles()) {
            recentBubbles.addLast(new Seen<>(b, t.tick(), read));
        }
        for (WorldWire.Projectile p : t.projectiles()) {
            recentShots.addLast(new Seen<>(p, t.tick(), read));
        }
        while (!recentBubbles.isEmpty() && read - recentBubbles.getFirst().readMs() > EVENTS_KEPT_MS) {
            recentBubbles.removeFirst();
        }
        while (!recentShots.isEmpty() && read - recentShots.getFirst().readMs() > EVENTS_KEPT_MS) {
            recentShots.removeFirst();
        }
        return new Change(
                keys,
                renewed,
                lines,
                false,
                full,
                List.copyOf(t.bubbles()),
                List.copyOf(t.ticks()),
                List.copyOf(t.memory()),
                List.of(),
                List.copyOf(t.projectiles()));
    }

    /** Whether {@code n} names a mob class: {@code "players"} or {@code "npcs"}. */
    private static boolean mobClass(JsonNode n) {
        return n.isString() && (n.asString().equals("players") || n.asString().equals("npcs"));
    }

    /**
     * How long the teleport bubbles and projectiles of the frames read are kept, past the 1,020 ms the game's client
     * draws a bubble and the 800 ms it flies a projectile (mudclient.java:12329-12341, 11971-11983).
     */
    static final long EVENTS_KEPT_MS = 1_100;

    /** A one-off event of a frame, {@code event}, the frame's tick and when it was read. */
    public record Seen<T>(T event, long tick, long readMs) {}

    /** The teleport bubbles of the frames read in the last {@link #EVENTS_KEPT_MS}, oldest first. */
    public synchronized List<Seen<WorldWire.Bubble>> recentBubbles() {
        return List.copyOf(recentBubbles);
    }

    /** The projectiles of the frames read in the last {@link #EVENTS_KEPT_MS}, oldest first. */
    public synchronized List<Seen<WorldWire.Projectile>> recentProjectiles() {
        return List.copyOf(recentShots);
    }

    /**
     * The frame's word of each player or NPC of {@code cls} it touched, read at {@code read}: a mob the public is not
     * sent (gone, flagged or on a hidden tile) dropped, as the public's client drops it, and a mob new at its key
     * ({@code renewed}) placed afresh; the rest sent on to where they stand now, as the client walks a mob it holds to
     * wherever it is sent next, however far (mudclient.java:2321-2328), a full snapshot's too. A full snapshot's hit,
     * line or bubble that the row before it had not may have come while the mob was hidden: the walk holds none from
     * before the snapshot ({@code since}), as {@link ScopedPool} sends the public none.
     */
    private void walk(
            String cls,
            Map<String, Set<Long>> keys,
            Map<String, Set<Long>> renewed,
            Map<Long, List<@Nullable Object>> before,
            boolean full,
            long read) {
        Map<Long, Walk> walks = gaits.get(cls);
        Map<Long, List<@Nullable Object>> pool = rows.get(cls);
        Set<Long> others = full ? Set.of() : renewed.getOrDefault(cls, Set.of());
        for (long key : keys.getOrDefault(cls, Set.of())) {
            List<@Nullable Object> row = pool.get(key);
            if (others.contains(key)) {
                walks.remove(key);
            }
            if (row == null || PublicScope.hidden(row)) {
                walks.remove(key);
                continue;
            }
            int x = (int) (long) (Long) row.get(WorldWire.X) * TILE_UNITS + TILE_UNITS / 2;
            int z = (int) (long) (Long) row.get(WorldWire.Z) * TILE_UNITS + TILE_UNITS / 2;
            int dir = at(row, WorldWire.DIR) instanceof Long d && d >= 0 && d <= 9 ? d.intValue() : 0;
            int npc = cls.equals("npcs") && at(row, WorldWire.ID) instanceof Long id ? id.intValue() : -1;
            Walk w = walks.get(key);
            if (w == null) {
                w = new Walk(MobGait.placed(x, z, dir, npc, read), tick, x, z);
                walks.put(key, w);
            } else {
                w.gait.sent(x, z, dir, npc, read);
                if (x != w.x || z != w.z) {
                    w.x = x;
                    w.z = z;
                    w.movedMs = read;
                }
                List<@Nullable Object> was = before.get(key);
                if (full && was != null && newEvents(was, row)) {
                    w.since = tick;
                }
            }
            Object hit = at(row, WorldWire.DMG_TICK);
            if (hit instanceof Long h && !h.equals(w.hitTick)) {
                w.hitTick = h;
                Long bar = PublicScope.barStep(at(row, WorldWire.HP), at(row, WorldWire.MAX_HP));
                w.hitBar = bar == null ? -1 : bar.intValue();
            }
        }
    }

    /** Whether {@code now} holds a hit, line or bubble that {@code before} has not. */
    private static boolean newEvents(List<@Nullable Object> before, List<@Nullable Object> now) {
        for (int col : new int[] {WorldWire.DMG_TICK, WorldWire.MSG_TICK, WorldWire.BUBBLE_TICK}) {
            if (at(now, col) != null && !java.util.Objects.equals(at(before, col), at(now, col))) {
                return true;
            }
        }
        return false;
    }

    /** A tile's world units, as the game client counts them. */
    public static final int TILE_UNITS = 128;

    /**
     * Where the public's game client has the player or NPC {@code key} of {@code cls} at wall-clock {@code nowMs}, its
     * walk stepped on from the last frame read; null for one the public is not sent.
     */
    public synchronized @Nullable Walked gait(String cls, long key, long nowMs) {
        Map<Long, Walk> walks = gaits.get(cls);
        Walk w = walks == null ? null : walks.get(key);
        if (w == null) {
            return null;
        }
        MobGait now = w.gait.copy();
        now.stepTo(nowMs);
        return new Walked(now, w.since, w.hitBar, w.movedMs);
    }

    /**
     * When the first frame read of the last few seconds' that was at tick {@code at} or after it was read: when the
     * public's game client was sent what happened at {@code at}; null for a tick before them or after the last.
     */
    public synchronized @Nullable Long readAt(long at) {
        if (arrivals.isEmpty() || at < arrivals.getFirst()[0] - interval) {
            return null;
        }
        for (long[] a : arrivals) {
            if (a[0] >= at) {
                return a[1];
            }
        }
        return null;
    }

    /**
     * The group of the speaker of {@code c} when its row marks it invisible staff ({@link #HIDDEN_STAFF}); else -1. A
     * speaker whose row the frame took away (a line and a logout in one tick) cannot be told: it is taken for invisible
     * staff of the most senior group.
     */
    private long invisibleGroup(WorldWire.Chat c) {
        if (c.index() < 0) {
            return -1;
        }
        List<@Nullable Object> speaker = rows.get("players").get(c.index());
        if (speaker == null) {
            return StaffScope.OWNER;
        }
        if (!(at(speaker, WorldWire.FLAGS) instanceof Long f) || (f & HIDDEN_STAFF) == 0) {
            return -1;
        }
        return at(speaker, COLUMNS.indexOf("group|amount")) instanceof Long g ? g : StaffScope.OWNER;
    }

    /**
     * The names ({@link ChatLine#name}) of the players whose game clients were sent the line, as the frame left the
     * rows: those the feed names ({@link WorldWire.Chat#heard}), whom the server's own rules picked: public chat to the
     * players in view whose privacy settings, friends and ignore lists let it through, a private message to its
     * recipient when delivered, global chat to those who read it, a clan line to the clan's members. A line that names
     * none was sent to none.
     *
     * @see <a href="https://gitlab.com/openrsc/openrsc/-/blob/273e630b6/server/src/com/openrsc/server/GameStateUpdater.java#L629-L654">GameStateUpdater.updatePlayerAppearances: public chat</a>
     * @see <a href="https://gitlab.com/openrsc/openrsc/-/blob/273e630b6/server/src/com/openrsc/server/GameStateUpdater.java#L1331-L1366">GameStateUpdater.processMessageQueue: private messages</a>
     * @see <a href="https://gitlab.com/openrsc/openrsc/-/blob/273e630b6/server/src/com/openrsc/server/model/world/World.java#L1085-L1106">World.processGlobalMessageQueue: global chat</a>
     * @see <a href="https://gitlab.com/openrsc/openrsc/-/blob/273e630b6/server/src/com/openrsc/server/content/clan/Clan.java#L151-L158">Clan.messageChat: clan chat</a>
     */
    private Set<String> hearers(WorldWire.Chat c) {
        Map<Long, List<@Nullable Object>> players = rows.get("players");
        Set<String> out = new HashSet<>();
        for (long key : c.heard()) {
            List<@Nullable Object> p = players.get(key);
            if (p != null && at(p, WorldWire.NAME) instanceof String n) {
                out.add(ChatLine.name(n));
            }
        }
        return out;
    }

    private static @Nullable Object at(List<@Nullable Object> row, int col) {
        return col < row.size() ? row.get(col) : null;
    }

    /** The frame's ticks timed and memory read kept, and those older than {@link #TIMES_KEPT_MS} let go. */
    private void keepTimes(WorldWire.Tick t) {
        ticksKept.addAll(t.ticks());
        memoryKept.addAll(t.memory());
        long oldest = tick - TIMES_KEPT_MS / (tickMs > 0 ? tickMs : DEFAULT_TICK_MS);
        while (!ticksKept.isEmpty() && ticksKept.getFirst().tick() < oldest) {
            ticksKept.removeFirst();
        }
        while (!memoryKept.isEmpty() && memoryKept.getFirst().tick() < oldest) {
            memoryKept.removeFirst();
        }
    }

    /**
     * The feed went away, or a frame failed partway: every row is gone, the chat kept. What changed is every key the
     * world had, and the change is {@code emptied}.
     */
    public synchronized Change lost() {
        live = false;
        heard = true;
        name = null;
        byName = null;
        details.clear();
        views.clear();
        held.clear();
        arrivals.clear();
        gaits.values().forEach(Map::clear);
        recentBubbles.clear();
        recentShots.clear();
        ticksKept.clear();
        memoryKept.clear();
        Map<String, Set<Long>> keys = new LinkedHashMap<>();
        for (String cls : CLASSES) {
            Map<Long, List<@Nullable Object>> pool = rows.get(cls);
            if (!pool.isEmpty()) {
                keys.put(cls, new HashSet<>(pool.keySet()));
                pool.clear();
            }
        }
        return new Change(keys, Map.of(), List.of(), true, false);
    }

    /**
     * Whether something that happened at tick {@code at} is still shown, {@code shownMs} long from when its frame was
     * read, as of the last frame read: false for a tick before the last few seconds' frames, or one no frame named.
     */
    public synchronized boolean showing(long at, long shownMs) {
        if (arrivals.isEmpty()) {
            return false;
        }
        long last = arrivals.getLast()[1];
        long read = -1;
        for (long[] a : arrivals) {
            if (a[0] > at) {
                break;
            }
            read = a[1];
        }
        return read >= 0 && last - read < shownMs;
    }

    /** The row of {@code key}, unchangeable; null when the class has none. */
    public synchronized @Nullable List<@Nullable Object> row(String cls, long key) {
        List<@Nullable Object> r = rows.get(cls).get(key);
        return r == null ? null : Collections.unmodifiableList(r);
    }

    /** The key of the player row named {@code name}, ignoring case; -1 for none. */
    public synchronized long playerNamed(String name) {
        for (Map.Entry<Long, List<@Nullable Object>> e : rows.get("players").entrySet()) {
            List<@Nullable Object> r = e.getValue();
            if (WorldWire.NAME < r.size() && r.get(WorldWire.NAME) instanceof String n && n.equalsIgnoreCase(name)) {
                return e.getKey();
            }
        }
        return -1;
    }

    /** The players' keys by their names as {@link ChatLine#name} folds them, made once a frame: null until asked for since the last. */
    private @Nullable Map<String, Long> byName;

    /** The key of each player row by its name as {@link ChatLine#name} folds it, as of the last frame; not to be changed. */
    public synchronized Map<String, Long> playersByName() {
        Map<String, Long> m = byName;
        if (m == null) {
            m = new HashMap<>();
            for (Map.Entry<Long, List<@Nullable Object>> e : rows.get("players").entrySet()) {
                List<@Nullable Object> r = e.getValue();
                if (WorldWire.NAME < r.size() && r.get(WorldWire.NAME) instanceof String n) {
                    m.putIfAbsent(ChatLine.name(n), e.getKey());
                }
            }
            byName = m;
        }
        return m;
    }

    /** Every key of the class, in the order the rows came. */
    public synchronized List<Long> keys(String cls) {
        return new ArrayList<>(rows.get(cls).keySet());
    }

    public synchronized int count(String cls) {
        return rows.get(cls).size();
    }

    /** How many rows of the class {@code which} accepts; it is handed each row unchangeable. */
    public synchronized int count(String cls, Predicate<List<@Nullable Object>> which) {
        int n = 0;
        for (List<@Nullable Object> r : rows.get(cls).values()) {
            if (which.test(Collections.unmodifiableList(r))) {
                n++;
            }
        }
        return n;
    }

    public synchronized List<ChatLine> chat() {
        return new ArrayList<>(chat);
    }

    /** The world's name from its hello; null while no feed is read. */
    public synchronized @Nullable String name() {
        return name;
    }

    public synchronized @Nullable String realm() {
        return realm;
    }

    /** The game tick's length from the feed's hello, ms; 0 when it does not say. */
    public synchronized int tickMs() {
        return tickMs;
    }

    /** The live ticks timed over the last {@link #TIMES_KEPT_MS}, oldest first. */
    public synchronized List<WorldWire.TickTime> ticksKept() {
        return new ArrayList<>(ticksKept);
    }

    /** The memory read over the last {@link #TIMES_KEPT_MS}, oldest first. */
    public synchronized List<WorldWire.Memory> memoryKept() {
        return new ArrayList<>(memoryKept);
    }

    /** The ticks between the feed's samples, from its hello. */
    public synchronized int interval() {
        return interval;
    }

    /** Whether a full snapshot has come since the feed was last lost. */
    public synchronized boolean live() {
        return live;
    }

    /**
     * Whether the feed has been heard from since the world was made: a full snapshot read, or the feed lost (unreachable,
     * ended). Until then the world's players are unknown, live or not.
     */
    public synchronized boolean heard() {
        return heard;
    }

    /** The last tick a frame named; -1 before any. */
    public synchronized long tick() {
        return tick;
    }

    private static long key(List<@Nullable Object> row) {
        if (row.isEmpty() || !(row.getFirst() instanceof Long k) || k < 0) {
            throw new BadFrame("a row without a key: " + row);
        }
        return k;
    }

    /** The columns that hold a string; every other but the key holds a whole number. */
    private static final Set<Integer> STRING_COLUMNS =
            Set.of(WorldWire.NAME, WorldWire.LOOK, WorldWire.MSG, WorldWire.WORN);

    /** The columns written as unsigned numbers, which a negative one cannot be. */
    private static final Set<Integer> UNSIGNED_COLUMNS =
            Set.of(WorldWire.ID, WorldWire.X, WorldWire.Z, WorldWire.FLAGS);

    /** The classes whose id may be -1: live scenery, where it is the baked object at the row's key gone. */
    private static final Set<String> SIGNED_IDS = Set.of("objects", "walls");

    /**
     * Refuses a frame that is not what the world's audiences can be sent, before any of it is applied: a row without a
     * key or a place, a value of the wrong kind for its column or out of its range, a patch of a key or a place to
     * nothing, a chat line of no known kind, a bubble out of range.
     */
    private static void validate(WorldWire.Tick t) {
        for (String cls : CLASSES) {
            WorldWire.ClassDelta c = t.classes().get(cls);
            if (c == null) {
                continue;
            }
            for (List<@Nullable Object> row : c.u()) {
                if (row.size() > COLUMNS.size()) {
                    throw new BadFrame("a row of " + row.size() + " columns");
                }
                key(row);
                for (int col = 1; col < row.size(); col++) {
                    checkedColumn(cls, col, row.get(col));
                }
                if (row.size() <= WorldWire.Z || row.get(WorldWire.X) == null || row.get(WorldWire.Z) == null) {
                    throw new BadFrame(cls + " row without a place: " + row);
                }
            }
            for (List<@Nullable Object> patch : c.p()) {
                if (patch.isEmpty() || !(patch.getFirst() instanceof Long)) {
                    throw new BadFrame(cls + " patch without a key: " + patch);
                }
                for (int i = 1; i + 1 < patch.size(); i += 2) {
                    if (!(patch.get(i) instanceof Long col) || col < 1 || col >= COLUMNS.size()) {
                        throw new BadFrame(cls + " patch of column " + patch.get(i));
                    }
                    Object v = patch.get(i + 1);
                    if (v == null && (col == WorldWire.X || col == WorldWire.Z)) {
                        throw new BadFrame(cls + " patch of a place to nothing: " + patch);
                    }
                    checkedColumn(cls, col.intValue(), v);
                }
            }
        }
        for (WorldWire.Chat line : t.chat()) {
            if (!WorldWire.CHAT_KINDS.contains(line.kind())) {
                throw new BadFrame("a chat line of no known kind: " + line.kind());
            }
        }
        for (WorldWire.Bubble b : t.bubbles()) {
            if (b.x() < 0 || b.z() < 0 || b.kind() < 0 || b.flags() < 0 || b.aboutX() < 0 || b.aboutZ() < 0) {
                throw new BadFrame("a bubble out of range: " + b);
            }
        }
        for (WorldWire.TickTime r : t.ticks()) {
            if (r.tick() < 0
                    || r.tick() > t.tick()
                    || r.micros() < 0
                    || r.lateMicros() < 0
                    || r.allocatedKib() < -1
                    || r.players() < -1) {
                throw new BadFrame("a tick timed out of range: " + r);
            }
        }
        for (WorldWire.Memory m : t.memory()) {
            if (m.tick() < 0
                    || m.tick() > t.tick()
                    || m.usedKib() < 0
                    || m.committedKib() < 0
                    || m.collections() < 0
                    || m.pausedMs() < 0
                    || m.lastPauseMs() < -1) {
                throw new BadFrame("memory read out of range: " + m);
            }
        }
    }

    private static void checkedColumn(String cls, int col, @Nullable Object v) {
        if (v == null) {
            return;
        }
        if (STRING_COLUMNS.contains(col) ? !(v instanceof String) : !(v instanceof Long)) {
            throw new BadFrame(COLUMNS.get(col) + " of " + v);
        }
        if (UNSIGNED_COLUMNS.contains(col) && (Long) v < (col == WorldWire.ID && SIGNED_IDS.contains(cls) ? -1 : 0)) {
            throw new BadFrame(COLUMNS.get(col) + " below 0: " + v);
        }
        if (col == WorldWire.WORN && !wornToken((String) v)) {
            throw new BadFrame("worn items of " + v);
        }
    }

    /** Whether {@code token} is worn items as the wire writes them: "slot:id:amount" entries, comma separated. */
    static boolean wornToken(String token) {
        if (!WORN_TOKEN.matcher(token).matches()) {
            return false;
        }
        String[] entries = token.split(",");
        if (entries.length > WorldWire.MAX_WORN) {
            return false;
        }
        for (String e : entries) {
            for (String n : e.split(":")) {
                // Digits only, so at most too long a number to read.
                if (n.length() > 18) {
                    return false;
                }
            }
        }
        return true;
    }

    private static final Pattern WORN_TOKEN = Pattern.compile("\\d+:\\d+:\\d+(,\\d+:\\d+:\\d+)*");

    private static List<@Nullable Object> row(JsonNode row) {
        if (!row.isArray() || row.size() > COLUMNS.size()) {
            throw new BadFrame("a row of " + row.size() + " columns");
        }
        List<@Nullable Object> out = new ArrayList<>(row.size());
        for (JsonNode v : row) {
            out.add(value(v));
        }
        return out;
    }

    private static List<@Nullable Object> checked(List<@Nullable Object> row) {
        if (row.size() > COLUMNS.size()) {
            throw new BadFrame("a row of " + row.size() + " columns");
        }
        List<@Nullable Object> out = new ArrayList<>(row.size());
        for (Object v : row) {
            out.add(checkedValue(v));
        }
        return out;
    }

    private static @Nullable Object checkedValue(@Nullable Object v) {
        if (v == null || v instanceof Long || v instanceof String) {
            return v;
        }
        throw new BadFrame("a value that is not a whole number, a string or null: " + v);
    }

    private static @Nullable Object value(JsonNode v) {
        if (v.isNull()) {
            return null;
        }
        if (v.isIntegralNumber()) {
            return v.asLong();
        }
        if (v.isString()) {
            return v.asString();
        }
        throw new BadFrame("a value that is not a whole number, a string or null: " + v);
    }
}
