package fastrsc.map;

import java.util.ArrayList;
import java.util.LinkedHashMap;
import java.util.LinkedHashSet;
import java.util.List;
import java.util.Map;
import java.util.Objects;
import java.util.Set;
import fastrsc.world.LongMap;
import openrsc.livemap.live.WorldWire;
import org.jspecify.annotations.Nullable;

/**
 * One world as one audience was last sent it, its {@link ViewScope} applied to every row, and what each change
 * changed for it, per class: the keys gone, the rows new to the audience or another mob's at a key it holds, and the
 * rows changed with what they were. A class the scope gives ids of its own ({@link PublicIds}) goes under them, every
 * other under the feed's keys. Trailing nulls are cut from rows. Not thread-safe: its world's monitor guards it.
 *
 * <p>An id of the audience's own is a login's: given when its row is first sent and kept until the feed no longer
 * holds that login at the key, through every stretch the row is hidden, every floor's change and every teleport, so
 * a row back in sight comes back under the id it went under. Another login at the key is given a new one.
 *
 * <p>A row sent whole (a seed, a row new to the audience, another mob's at a key, a row back in sight) carries its
 * last hit, line and bubble only while the game's client would still show them, and only those that came while the
 * audience held the row: a player back from a hidden stretch shows nothing of what happened while it was hidden. The
 * pool keeps the feed's values, so a patch after carries each only when a new one comes.
 *
 * <p>A row the scope gives its hits as the bar's steps alone ({@link PublicScope#barOnly}) holds them only while the
 * game's client draws the bar ({@link FeedWorld#BAR_SHOWN_MS}) for a hit that came while the audience held the row: it
 * is patched to none as the bar goes, and a change of hits while there is no bar is not sent.
 */
final class ScopedPool {

    /**
     * A mob's id in a class with ids of the audience's own, and its name as the feed last gave it: kept while the feed
     * holds the mob's login at its key, whether the audience is sent the row or not. One pending ({@code pendingSince}
     * the epoch ms it became so, else -1) awaits a frame to find its login again: the feed's reader fell behind and was
     * sent a full snapshot.
     */
    private record Session(long id, @Nullable Object name, long pendingSince) {
        Session(long id, @Nullable Object name) {
            this(id, name, -1);
        }

        boolean pending() {
            return pendingSince >= 0;
        }
    }

    /** How long a pending id waits for its login: the feed's next frames, with room. */
    static final long PENDING_MS = 5 * 60_000;

    private final java.util.function.LongSupplier clock;

    private final ViewScope scope;
    private final PublicIds ids;

    private static final List<String> CLASSES = FeedWorld.CLASSES;
    /** No value at a key of the primitive maps, whose values are ticks. */
    private static final long NONE = Long.MIN_VALUE;

    /** Per class, by the feed's key, the row as the audience was last sent it. */
    private final List<LongMap<List<@Nullable Object>>> sent = new ArrayList<>();
    /** Per class with ids of the audience's own, by the feed's key, the login it holds; null for another class. */
    private final List<@Nullable LongMap<Session>> own = new ArrayList<>();
    /** Per class, the keys the audience holds under, which a frame's ranks count among. */
    private final WorldWire.Keys[] held = new WorldWire.Keys[CLASSES.size()];
    /** Per class, by the feed's key, the tick from which the audience has held the row as this mob's. */
    private final List<LongLongMap> since = new ArrayList<>();
    /** Per class, by the feed's key, the tick of the hit whose bar a row the audience holds shows. */
    private final List<LongLongMap> bars = new ArrayList<>();
    /**
     * Per class, by the feed's key, the tick from which a hit gives a held row a bar, where it is later than the tick
     * the row has been held from: a full snapshot's that brought a hit the audience was not sent.
     */
    private final List<LongLongMap> barsFrom = new ArrayList<>();

    /**
     * The event columns: each value's column, its tick's, how long the client shows the value, and how long a row sent
     * whole carries the tick: a hit's while its bar shows, which the page draws by it.
     */
    static final int[][] EVENTS = {
        {WorldWire.DMG, WorldWire.DMG_TICK, (int) FeedWorld.SPLAT_SHOWN_MS, (int) FeedWorld.BAR_SHOWN_MS},
        {WorldWire.MSG, WorldWire.MSG_TICK, (int) FeedWorld.LINE_SHOWN_MS, (int) FeedWorld.LINE_SHOWN_MS},
        {WorldWire.BUBBLE, WorldWire.BUBBLE_TICK, (int) FeedWorld.BUBBLE_SHOWN_MS, (int) FeedWorld.BUBBLE_SHOWN_MS}
    };

    /** A class's touched keys' rows, the world's and as last sent, as {@link #delta} looked them up ahead. */
    private List<?>[] feeds = new List<?>[64];

    private List<?>[] befores = new List<?>[64];
    /** What reading the rows ahead read, kept so the reads stay. */
    private long readAhead;

    /** {@code ids} give the rows of each class {@code scope} gives ids of its own ({@link ViewScope#ownIds}). */
    ScopedPool(ViewScope scope, PublicIds ids) {
        this(scope, ids, System::currentTimeMillis);
    }

    /** As {@link #ScopedPool(ViewScope, PublicIds)}, the time read from {@code clock}, epoch ms. */
    ScopedPool(ViewScope scope, PublicIds ids, java.util.function.LongSupplier clock) {
        this.clock = clock;
        this.scope = scope;
        this.ids = ids;
        for (String cls : CLASSES) {
            sent.add(new LongMap<>());
            since.add(new LongLongMap());
            bars.add(new LongLongMap());
            barsFrom.add(new LongLongMap());
            own.add(scope.ownIds(cls) ? new LongMap<>() : null);
        }
        java.util.Arrays.fill(held, WorldWire.Keys.EMPTY);
    }

    ViewScope scope() {
        return scope;
    }

    /** The place of class {@code cls} in {@link FeedWorld#CLASSES}. */
    static int classOf(String cls) {
        return switch (cls) {
            case "players" -> 0;
            case "npcs" -> 1;
            case "ground" -> 2;
            case "objects" -> 3;
            case "walls" -> 4;
            default -> throw new IllegalArgumentException("no class " + cls);
        };
    }

    /** What {@code change} of {@code world} changed for this audience, by class; null when nothing. */
    @Nullable
    Map<String, WorldWire.Changes> delta(FeedWorld world, FeedWorld.Change change) {
        long tick = world.tick();
        Map<String, WorldWire.Changes> out = new LinkedHashMap<>();
        boolean any = false;
        for (int ci = 0; ci < CLASSES.size(); ci++) {
            String cls = CLASSES.get(ci);
            LongMap<List<@Nullable Object>> was = sent.get(ci);
            LongLongMap from = since.get(ci);
            LongLongMap bar = bars.get(ci);
            LongLongMap barFrom = barsFrom.get(ci);
            LongMap<Session> mine = own.get(ci);
            Set<Long> changed = change.keys().getOrDefault(cls, Set.of());
            Set<Long> renewed = change.renewed().getOrDefault(cls, Set.of());
            long[] touched = touched(world, change, changed, was, bar);
            if (change.emptied() && mine != null) {
                // A lost feed may come back with the same logins: each waits for its next full snapshot.
                long now = clock.getAsLong();
                for (int i = 0; i < mine.slots(); i++) {
                    Session x = mine.at(i);
                    if (x != null && !x.pending()) {
                        mine.put(mine.keyAt(i), new Session(x.id(), x.name(), now));
                    }
                }
            }
            WorldWire.Changes c = new WorldWire.Changes(held[ci]);
            int n = touched.length;
            if (feeds.length < n) {
                feeds = new List<?>[n * 2];
                befores = new List<?>[n * 2];
            }
            // Every row this class's keys want, looked up before any is worked on, so the memory they want is asked
            // for many at once.
            long t = 0;
            for (int i = 0; i < n; i++) {
                feeds[i] = world.row(cls, touched[i]);
                befores[i] = was.get(touched[i]);
            }
            for (int i = 0; i < n; i++) {
                if (feeds[i] instanceof Row r) {
                    t += r.touch();
                }
                if (befores[i] instanceof Row r) {
                    t += r.touch();
                }
            }
            readAhead = t;
            for (int i = 0; i < n; i++) {
                long key = touched[i];
                @SuppressWarnings("unchecked")
                List<@Nullable Object> feed = (List<@Nullable Object>) feeds[i];
                feeds[i] = null;
                @Nullable Object name = feed == null ? null : feed.get(WorldWire.NAME);
                boolean isRenewed = !renewed.isEmpty() && renewed.contains(key);
                @Nullable Session ended = mine == null ? null : endedLogin(mine, key, feed, name, change, isRenewed);
                List<@Nullable Object> now = feed == null ? null : cut(scope.row(cls, feed));
                @SuppressWarnings("unchecked")
                List<@Nullable Object> before = (List<@Nullable Object>) befores[i];
                befores[i] = null;
                long heldAs = mine == null
                        ? key
                        : ended != null
                                ? ended.id()
                                : before == null ? -1 : mine.get(key).id();
                boolean whole = now != null
                        && (before == null
                                || (mine == null ? isRenewed : ended != null)
                                || !sameAt(before, now, 1));
                if (now == null || whole) {
                    barFrom.remove(key, NONE);
                }
                if (now != null) {
                    long barSince = whole ? tick : Math.max(from.get(key, tick), barFrom.get(key, Long.MIN_VALUE));
                    now = barShown(world, now, barSince);
                }
                if (now == null) {
                    if (before != null) {
                        was.remove(key);
                        from.remove(key, NONE);
                        c.gone(heldAs);
                    }
                } else if (whole) {
                    from.put(key, tick);
                    long id = key;
                    if (mine != null) {
                        if (before != null && ended != null) {
                            c.gone(heldAs);
                        }
                        Session s = mine.get(key);
                        if (s == null) {
                            s = new Session(ids.next(), name);
                            mine.put(key, s);
                        }
                        id = s.id();
                        now.set(0, id);
                    }
                    c.full(id, shown(world, now, tick));
                    was.put(key, now);
                } else if (!sameColumns(before, now)) {
                    if (mine != null) {
                        now.set(0, heldAs);
                    }
                    // A login through a full snapshot: a hit, line or bubble from the frames it stands for may have
                    // come while the row was hidden, so it is not sent; the pool keeps it, so it is not sent later
                    // either.
                    List<@Nullable Object> sending = isRenewed ? withoutNewEvents(before, now, tick) : now;
                    if (at(sending, WorldWire.DMG_TICK) == null && at(now, WorldWire.DMG_TICK) != null) {
                        // Its hit was not sent, so neither is a bar for it, now or later.
                        barFrom.put(key, tick);
                        now = barShown(world, now, tick);
                    }
                    if (!sameColumns(before, sending)) {
                        c.patch(heldAs, before, sending);
                    }
                    was.put(key, now);
                }
                if (now != null && PublicScope.barOnly(now) && now.get(WorldWire.DMG_TICK) instanceof Long at) {
                    bar.put(key, at);
                } else {
                    bar.remove(key, NONE);
                }
            }
            if (mine != null && change.full()) {
                List<Long> gone = new ArrayList<>();
                for (int i = 0; i < mine.slots(); i++) {
                    Session x = mine.at(i);
                    if (x != null && (x.pending() || world.row(cls, mine.keyAt(i)) == null)) {
                        gone.add(mine.keyAt(i));
                    }
                }
                for (long k : gone) {
                    mine.remove(k);
                }
            }
            any |= !c.empty();
            held[ci] = c.after();
            out.put(cls, c);
        }
        return any ? out : null;
    }

    /**
     * The keys of a class a change touches for this audience, each once: those it changed, then each whose bar the
     * game's client no longer draws, then for a change that emptied the world, every key the audience holds.
     */
    private static long[] touched(
            FeedWorld world,
            FeedWorld.Change change,
            Set<Long> changed,
            LongMap<List<@Nullable Object>> was,
            LongLongMap bar) {
        long[] out = new long[changed.size() + bar.size()];
        int n = 0;
        for (long key : changed) {
            out[n++] = key;
        }
        for (int i = 0; i < bar.slots(); i++) {
            if (bar.used(i) && !world.showing(bar.valueAt(i), FeedWorld.BAR_SHOWN_MS) && !changed.contains(bar.keyAt(i))) {
                out[n++] = bar.keyAt(i);
            }
        }
        if (change.emptied()) {
            LongLongMap seen = new LongLongMap();
            for (int i = 0; i < n; i++) {
                seen.put(out[i], 1);
            }
            for (int i = 0; i < was.slots(); i++) {
                if (was.at(i) != null && !seen.containsKey(was.keyAt(i))) {
                    if (n == out.length) {
                        out = java.util.Arrays.copyOf(out, n * 2 + 1);
                    }
                    out[n++] = was.keyAt(i);
                }
            }
        }
        return n == out.length ? out : java.util.Arrays.copyOf(out, n);
    }

    private static @Nullable Object at(List<@Nullable Object> row, int col) {
        return col < row.size() ? row.get(col) : null;
    }

    /** Whether column {@code col} of {@code a} and {@code b}, each long enough to hold it, is the same. */
    private static boolean sameAt(List<@Nullable Object> a, List<@Nullable Object> b, int col) {
        if (a instanceof Row x && b instanceof Row y) {
            return x.sameAt(y, col);
        }
        return Objects.equals(a.get(col), b.get(col));
    }

    /** Whether two rows hold the same values in every column but the key, a missing column holding null. */
    private static boolean sameColumns(List<@Nullable Object> a, List<@Nullable Object> b) {
        if (a instanceof Row x && b instanceof Row y) {
            for (int col = 1, n = Math.max(x.size(), y.size()); col < n; col++) {
                if (!x.sameAt(y, col)) {
                    return false;
                }
            }
            return true;
        }
        for (int col = 1; col < Math.max(a.size(), b.size()); col++) {
            if (!Objects.equals(col < a.size() ? a.get(col) : null, col < b.size() ? b.get(col) : null)) {
                return false;
            }
        }
        return true;
    }

    /**
     * {@code now} without each hit, line and bubble from before {@code tick} that {@code before} has not: one that came
     * in the frames a full snapshot stands for, perhaps while the row was hidden; without such a hit's bar too.
     */
    private static List<@Nullable Object> withoutNewEvents(
            List<@Nullable Object> before, List<@Nullable Object> now, long tick) {
        List<@Nullable Object> out = Row.of(now);
        boolean bar = PublicScope.barOnly(out);
        for (int[] e : EVENTS) {
            Object was = e[1] < before.size() ? before.get(e[1]) : null;
            if (e[1] < out.size() && out.get(e[1]) instanceof Long at && at < tick && !Objects.equals(was, at)) {
                out.set(e[0], null);
                out.set(e[1], null);
                if (bar && e[0] == WorldWire.DMG) {
                    out.set(WorldWire.HP, null);
                }
            }
        }
        return out;
    }

    /**
     * {@code row}, which may be changed, without its hits when they are the bar's steps alone and the client draws no
     * bar: for no hit since {@code from}, the tick from which the audience holds the row, nor within
     * {@link FeedWorld#BAR_SHOWN_MS} of the last frame read.
     */
    private static List<@Nullable Object> barShown(FeedWorld world, List<@Nullable Object> row, long from) {
        if (!PublicScope.barOnly(row)
                || (WorldWire.DMG_TICK < row.size()
                        && row.get(WorldWire.DMG_TICK) instanceof Long at
                        && at >= from
                        && world.showing(at, FeedWorld.BAR_SHOWN_MS))) {
            return row;
        }
        List<@Nullable Object> out = row instanceof Row r && r.frozen() ? r.copy() : row;
        out.set(WorldWire.HP, null);
        return Objects.requireNonNull(cut(out));
    }

    /**
     * The login at {@code key} that {@code change} ended, taken out of {@code mine}; null when none did. A login ends
     * when the feed holds no row at its key, or another mob's: a new row at a held key in a delta, which the feed sends
     * for a new login, or a full snapshot's row under another name than {@code name}, the feed row's now. One that goes
     * on takes that name.
     */
    private @Nullable Session endedLogin(
            LongMap<Session> mine,
            long key,
            @Nullable List<@Nullable Object> feed,
            @Nullable Object name,
            FeedWorld.Change change,
            boolean renewed) {
        Session s = mine.get(key);
        if (s == null) {
            return null;
        }
        if (s.pending()) {
            if (change.emptied()) {
                return null;
            }
            // The same login only under the same name, and only soon after.
            if (feed == null || clock.getAsLong() - s.pendingSince() > PENDING_MS || !sameName(s, name)) {
                mine.remove(key);
                return s;
            }
            mine.put(key, new Session(s.id(), name));
            return null;
        }
        if (feed == null || (renewed && (!change.full() || !Objects.equals(s.name(), name)))) {
            mine.remove(key);
            return s;
        }
        if (!Objects.equals(s.name(), name)) {
            mine.put(key, new Session(s.id(), name));
        }
        return null;
    }

    /** Whether a pending login's name is {@code name}. */
    private static boolean sameName(Session s, @Nullable Object name) {
        return Objects.equals(s.name(), name);
    }

    /** Forgets every row the audience was sent and every login's id, as a new audience holds none. */
    void forget() {
        forgetRows();
        for (LongMap<Session> mine : own) {
            if (mine != null) {
                mine.clear();
            }
        }
    }

    private void forgetRows() {
        sent.forEach(LongMap::clear);
        since.forEach(LongLongMap::clear);
        bars.forEach(LongLongMap::clear);
        barsFrom.forEach(LongLongMap::clear);
        java.util.Arrays.fill(held, WorldWire.Keys.EMPTY);
    }

    /**
     * Forgets every row the audience was sent and takes {@code world}'s afresh, as a full snapshot: each login still at
     * its key under the same name keeps its id, which a frame that failed partway may not have ended.
     */
    void rebuild(FeedWorld world) {
        forgetRows();
        Map<String, Set<Long>> keys = new LinkedHashMap<>();
        for (int ci = 0; ci < CLASSES.size(); ci++) {
            Set<Long> now = new LinkedHashSet<>(world.keys(CLASSES.get(ci)));
            LongMap<Session> mine = own.get(ci);
            if (mine != null) {
                for (int i = 0; i < mine.slots(); i++) {
                    if (mine.at(i) != null) {
                        now.add(mine.keyAt(i));
                    }
                }
            }
            keys.put(CLASSES.get(ci), now);
        }
        delta(world, new FeedWorld.Change(keys, keys, List.of(), false, true));
    }

    /** The key the audience holds the feed's {@code key} of {@code cls} under; -1 when it holds no such row. */
    long key(String cls, long key) {
        int ci = classOf(cls);
        if (sent.get(ci).get(key) == null) {
            return -1;
        }
        LongMap<Session> mine = own.get(ci);
        return mine == null ? key : mine.get(key).id();
    }

    /**
     * The feed's key of the login the audience knows by {@code id} of {@code cls}, whether it is sent the row now or
     * not; -1 for an id it gives no login it holds. A class with no ids of the audience's own goes under the feed's keys.
     */
    long feedKey(String cls, long id) {
        LongMap<Session> mine = own.get(classOf(cls));
        if (mine == null) {
            return id;
        }
        for (int i = 0; i < mine.slots(); i++) {
            Session x = mine.at(i);
            if (x != null && x.id() == id && !x.pending()) {
                return mine.keyAt(i);
            }
        }
        return -1;
    }

    /**
     * A row of {@code cls} as the audience holds it, by the key it holds it under; null when it holds none. Only for
     * a class with no ids of the audience's own: a public id is not looked up.
     */
    @Nullable
    List<@Nullable Object> held(String cls, long key) {
        int ci = classOf(cls);
        if (own.get(ci) != null) {
            throw new IllegalStateException(cls + " goes under the audience's own ids");
        }
        return sent.get(ci).get(key);
    }

    /** Everything this audience holds of {@code world}, each row a full record. */
    Map<String, WorldWire.Changes> seed(FeedWorld world) {
        Map<String, WorldWire.Changes> out = new LinkedHashMap<>();
        for (int ci = 0; ci < CLASSES.size(); ci++) {
            WorldWire.Changes c = new WorldWire.Changes();
            LongMap<Session> mine = own.get(ci);
            LongLongMap from = since.get(ci);
            LongMap<List<@Nullable Object>> rows = sent.get(ci);
            for (int i = 0; i < rows.slots(); i++) {
                List<@Nullable Object> row = rows.at(i);
                if (row != null) {
                    long key = rows.keyAt(i);
                    c.full(mine == null ? key : mine.get(key).id(), shown(world, row, from.get(key, NONE)));
                }
            }
            out.put(CLASSES.get(ci), c);
        }
        return out;
    }

    /**
     * {@code row} as a full record of it is sent: without a hit, line or bubble from before {@code from}, the tick since
     * which the audience has held the row, or that the game's client would no longer show, a hit's tick kept while its
     * bar shows; and without hits that are the bar's steps alone while there is no bar. {@code row} itself is left as it
     * is; a copy is made only when something is left out.
     */
    static List<@Nullable Object> shown(FeedWorld world, List<@Nullable Object> row, @Nullable Long from) {
        List<@Nullable Object> out = row;
        for (int[] e : EVENTS) {
            if (e[1] < row.size() && row.get(e[1]) instanceof Long at) {
                boolean before = from != null && at < from;
                boolean value = !before && world.showing(at, e[2]);
                boolean tick = !before && world.showing(at, e[3]);
                if (!value || !tick) {
                    if (out == row) {
                        out = new ArrayList<>(row);
                    }
                    out.set(e[0], value ? out.get(e[0]) : null);
                    out.set(e[1], tick ? out.get(e[1]) : null);
                }
            }
        }
        if (PublicScope.barOnly(row) && !(WorldWire.DMG_TICK < out.size() && out.get(WorldWire.DMG_TICK) != null)) {
            if (out == row) {
                out = new ArrayList<>(row);
            }
            out.set(WorldWire.HP, null);
        }
        if (out == row) {
            return row;
        }
        int last = out.size() - 1;
        while (last > 0 && out.get(last) == null) {
            last--;
        }
        return out.subList(0, last + 1);
    }

    /**
     * {@code row} without its trailing nulls, null for none: a scope's own new row cut in place, the world's own
     * (frozen, which the pool then keeps as it is) when it has none, else a copy.
     */
    private static @Nullable List<@Nullable Object> cut(@Nullable List<@Nullable Object> row) {
        if (row == null) {
            return null;
        }
        if (row instanceof Row x && x.frozen() && x.size() >= 2 && x.has(x.size() - 1)) {
            return x;
        }
        Row r = row instanceof Row x && !x.frozen() ? x : Row.of(row);
        if (r.cut().size() < 2) {
            throw new IllegalStateException("a scoped row needs its key and id: " + row);
        }
        return r;
    }
}
