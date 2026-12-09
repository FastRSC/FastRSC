package fastrsc.web.map;

import java.util.ArrayList;
import java.util.LinkedHashMap;
import java.util.LinkedHashSet;
import java.util.List;
import java.util.Map;
import java.util.Objects;
import java.util.Set;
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
     * the epoch ms it became so, else -1) awaits a frame to find its login again: the feed was lost, or the id was taken
     * back from a service before this one, which knew the name only as {@code nameHash}.
     */
    private record Session(
            long id, @Nullable Object name, @Nullable String nameHash, long pendingSince) {
        Session(long id, @Nullable Object name) {
            this(id, name, null, -1);
        }

        boolean pending() {
            return pendingSince >= 0;
        }
    }

    /** How long a pending id waits for its login: a restart's or a feed's reconnection's few seconds, with room. */
    static final long PENDING_MS = 5 * 60_000;

    private final java.util.function.LongSupplier clock;

    /**
     * A login's id as a service that stops keeps it for the one started after it ({@link #kept}): the feed's key and
     * the login's name hashed with a salt of the keeper's.
     */
    record Kept(long key, long id, String nameHash) {}

    /** The salt the ids taken back ({@link #restore}) hash their names with; null before any. */
    private byte @Nullable [] keptSalt;

    private final ViewScope scope;
    private final PublicIds ids;
    /** The pool whose ids of its own this one's are, so both audiences know a login by one id; null for its own. */
    private final @Nullable ScopedPool idsOf;

    private final Map<String, Map<Long, List<@Nullable Object>>> sent = new LinkedHashMap<>();
    /** Per class with ids of the audience's own, by the feed's key, the login it holds. */
    private final Map<String, Map<Long, Session>> own = new LinkedHashMap<>();
    /** Per class, the keys the audience holds under, which a frame's ranks count among. */
    private final Map<String, WorldWire.Keys> held = new LinkedHashMap<>();
    /** Per class, by the feed's key, the tick from which the audience has held the row as this mob's. */
    private final Map<String, Map<Long, Long>> since = new LinkedHashMap<>();
    /** Per class, by the feed's key, the tick of the hit whose bar a row the audience holds shows. */
    private final Map<String, Map<Long, Long>> bars = new LinkedHashMap<>();
    /**
     * Per class, by the feed's key, the tick from which a hit gives a held row a bar, where it is later than the tick
     * the row has been held from: a full snapshot's that brought a hit the audience was not sent.
     */
    private final Map<String, Map<Long, Long>> barsFrom = new LinkedHashMap<>();

    /**
     * The event columns: each value's column, its tick's, how long the client shows the value, and how long a row sent
     * whole carries the tick: a hit's while its bar shows, which the page draws by it.
     */
    private static final int[][] EVENTS = {
        {WorldWire.DMG, WorldWire.DMG_TICK, (int) FeedWorld.SPLAT_SHOWN_MS, (int) FeedWorld.BAR_SHOWN_MS},
        {WorldWire.MSG, WorldWire.MSG_TICK, (int) FeedWorld.LINE_SHOWN_MS, (int) FeedWorld.LINE_SHOWN_MS},
        {WorldWire.BUBBLE, WorldWire.BUBBLE_TICK, (int) FeedWorld.BUBBLE_SHOWN_MS, (int) FeedWorld.BUBBLE_SHOWN_MS}
    };

    /** {@code ids} give the rows of each class {@code scope} gives ids of its own ({@link ViewScope#ownIds}). */
    ScopedPool(ViewScope scope, PublicIds ids) {
        this(scope, ids, System::currentTimeMillis);
    }

    /** As {@link #ScopedPool(ViewScope, PublicIds)}, the time read from {@code clock}, epoch ms. */
    ScopedPool(ViewScope scope, PublicIds ids, java.util.function.LongSupplier clock) {
        this(scope, ids, clock, null);
    }

    /**
     * A pool whose rows of a class with ids of its own go under {@code idsOf}'s ids for the same logins: a login it is
     * sent first is given one there. {@code idsOf} takes each change before this pool does, under the same monitor.
     */
    ScopedPool(ViewScope scope, ScopedPool idsOf) {
        this(scope, idsOf.ids, idsOf.clock, idsOf);
    }

    private ScopedPool(
            ViewScope scope, PublicIds ids, java.util.function.LongSupplier clock, @Nullable ScopedPool idsOf) {
        this.clock = clock;
        this.scope = scope;
        this.ids = ids;
        this.idsOf = idsOf;
        for (String cls : FeedWorld.CLASSES) {
            sent.put(cls, new LinkedHashMap<>());
            since.put(cls, new LinkedHashMap<>());
            bars.put(cls, new LinkedHashMap<>());
            barsFrom.put(cls, new LinkedHashMap<>());
            held.put(cls, WorldWire.Keys.EMPTY);
            if (scope.ownIds(cls)) {
                own.put(cls, new LinkedHashMap<>());
            }
        }
    }

    ViewScope scope() {
        return scope;
    }

    /**
     * What {@code change} of {@code world} changed for this audience, by class; null when nothing. Of a class its scope
     * names the keys it may send of ({@link ViewScope#interest}), only those keys and the rows it holds are looked at.
     */
    @Nullable
    Map<String, WorldWire.Changes> delta(FeedWorld world, FeedWorld.Change change) {
        long tick = world.tick();
        Map<String, WorldWire.Changes> out = new LinkedHashMap<>();
        boolean any = false;
        Map<String, Set<Long>> again = scope.resight(world);
        for (String cls : FeedWorld.CLASSES) {
            Map<Long, List<@Nullable Object>> was = sent.get(cls);
            Map<Long, Long> from = since.get(cls);
            Map<Long, Long> bar = bars.get(cls);
            Map<Long, Long> barFrom = barsFrom.get(cls);
            Map<Long, Session> mine = own.get(cls);
            Set<Long> changed = change.keys().getOrDefault(cls, Set.of());
            @Nullable Set<Long> only = scope.interest(cls);
            Set<Long> touched;
            if (only == null || change.emptied()) {
                touched = new LinkedHashSet<>(changed);
            } else {
                // Only the keys the scope may send and those it holds: a change elsewhere sends it nothing.
                touched = new LinkedHashSet<>();
                if (changed.size() <= only.size() + was.size()) {
                    for (long key : changed) {
                        if (only.contains(key) || was.containsKey(key)) {
                            touched.add(key);
                        }
                    }
                } else {
                    for (long key : only) {
                        if (changed.contains(key)) {
                            touched.add(key);
                        }
                    }
                    for (long key : was.keySet()) {
                        if (changed.contains(key)) {
                            touched.add(key);
                        }
                    }
                }
            }
            touched.addAll(again.getOrDefault(cls, Set.of()));
            bar.forEach((key, at) -> {
                if (!world.showing(at, FeedWorld.BAR_SHOWN_MS)) {
                    touched.add(key);
                }
            });
            if (change.emptied()) {
                touched.addAll(was.keySet());
                if (mine != null) {
                    // A lost feed may come back with the same logins: each waits for its next full snapshot.
                    long now = clock.getAsLong();
                    mine.replaceAll((k, x) -> x.pending() ? x : new Session(x.id(), x.name(), null, now));
                }
            }
            WorldWire.Changes c = new WorldWire.Changes(held.get(cls));
            for (long key : touched) {
                List<@Nullable Object> feed = world.row(cls, key);
                @Nullable Object name = feed == null ? null : feed.get(WorldWire.NAME);
                @Nullable Session ended = mine == null ? null : endedLogin(mine, cls, key, feed, name, change);
                List<@Nullable Object> now = feed == null ? null : cut(scope.row(cls, feed));
                List<@Nullable Object> before = was.get(key);
                long heldAs = mine == null
                        ? key
                        : ended != null
                                ? ended.id()
                                : before == null ? -1 : mine.get(key).id();
                boolean whole = now != null
                        && (before == null
                                || (mine == null ? change.renewed(cls, key) : ended != null)
                                || !Objects.equals(before.get(1), now.get(1)));
                if (now == null || whole) {
                    barFrom.remove(key);
                }
                if (now != null) {
                    long barSince = whole
                            ? tick
                            : Math.max(from.getOrDefault(key, tick), barFrom.getOrDefault(key, Long.MIN_VALUE));
                    now = barShown(world, now, barSince);
                }
                if (now == null) {
                    if (before != null) {
                        was.remove(key);
                        from.remove(key);
                        c.gone(heldAs);
                    }
                } else if (whole) {
                    from.put(key, tick);
                    long id = key;
                    if (mine != null) {
                        if (before != null && ended != null) {
                            c.gone(heldAs);
                        }
                        id = mine.computeIfAbsent(
                                        key,
                                        k -> new Session(idsOf == null ? ids.next() : idsOf.idFor(cls, k, name), name))
                                .id();
                        now.set(0, id);
                    }
                    c.full(id, shown(world, now, from.get(key)));
                    was.put(key, now);
                } else if (!before.subList(1, before.size()).equals(now.subList(1, now.size()))) {
                    now.set(0, heldAs);
                    // A login through a full snapshot: a hit, line or bubble from the frames it stands for may have
                    // come while the row was hidden, so it is not sent; the pool keeps it, so it is not sent later
                    // either.
                    List<@Nullable Object> sending =
                            change.renewed(cls, key) ? withoutNewEvents(before, now, tick) : now;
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
                    bar.remove(key);
                }
            }
            if (mine != null && change.full()) {
                mine.values().removeIf(Session::pending);
                mine.keySet().removeIf(k -> world.row(cls, k) == null);
            }
            if (mine != null && only != null && idsOf != null) {
                // It looks only at the rows it may send, so it keeps the logins of those it holds alone: a row sent
                // again takes its id from the pool whose ids these are, which follows every login.
                mine.keySet().retainAll(was.keySet());
            }
            any |= !c.empty();
            held.put(cls, c.after());
            out.put(cls, c);
        }
        return any ? out : null;
    }

    private static @Nullable Object at(List<@Nullable Object> row, int col) {
        return col < row.size() ? row.get(col) : null;
    }

    /** Whether two rows hold the same values in every column but the key, a missing column holding null. */
    private static boolean sameColumns(List<@Nullable Object> a, List<@Nullable Object> b) {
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
        List<@Nullable Object> out = new ArrayList<>(now);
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
        row.set(WorldWire.HP, null);
        return Objects.requireNonNull(cut(row));
    }

    /**
     * The login at {@code key} that {@code change} ended, taken out of {@code mine}; null when none did. A login ends
     * when the feed holds no row at its key, or another mob's: a new row at a held key in a delta, which the feed sends
     * for a new login, or a full snapshot's row under another name than {@code name}, the feed row's now. One that goes
     * on takes that name.
     */
    private @Nullable Session endedLogin(
            Map<Long, Session> mine,
            String cls,
            long key,
            @Nullable List<@Nullable Object> feed,
            @Nullable Object name,
            FeedWorld.Change change) {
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
        if (feed == null || (change.renewed(cls, key) && (!change.full() || !Objects.equals(s.name(), name)))) {
            mine.remove(key);
            return s;
        }
        if (!Objects.equals(s.name(), name)) {
            mine.put(key, new Session(s.id(), name));
        }
        return null;
    }

    /**
     * The id of the login the feed holds at {@code key} of {@code cls}, named {@code name}: the one it goes under here,
     * given now when it has none, whether this audience is sent the row or not. For a pool whose ids another's are
     * ({@link #ScopedPool(ViewScope, ScopedPool)}), after this one took the change.
     */
    long idFor(String cls, long key, @Nullable Object name) {
        Map<Long, Session> mine = own.get(cls);
        if (mine == null) {
            throw new IllegalStateException(cls + " goes under the feed's keys");
        }
        Session s = mine.get(key);
        if (s != null && s.pending()) {
            s = sameName(s, name) ? new Session(s.id(), name) : null;
        }
        if (s == null) {
            s = new Session(ids.next(), name);
        }
        mine.put(key, s);
        return s.id();
    }

    /** Whether a pending login's name is {@code name}: its own, or the hash of it it was taken back with. */
    private boolean sameName(Session s, @Nullable Object name) {
        String h = s.nameHash();
        if (h == null) {
            return Objects.equals(s.name(), name);
        }
        byte[] salt = keptSalt;
        return salt != null && h.equals(hash(salt, name));
    }

    /**
     * Each login's id in {@code cls}, its name hashed with {@code salt}, for the service started after this one; an id
     * that waits for its login is left out.
     */
    List<Kept> kept(String cls, byte[] salt) {
        Map<Long, Session> mine = own.get(cls);
        List<Kept> out = new ArrayList<>();
        if (mine != null) {
            for (Map.Entry<Long, Session> e : mine.entrySet()) {
                if (!e.getValue().pending()) {
                    out.add(new Kept(
                            e.getKey(),
                            e.getValue().id(),
                            hash(salt, e.getValue().name())));
                }
            }
        }
        return out;
    }

    /**
     * Takes back the ids a service before this one kept ({@link #kept}) at {@code savedMs}, epoch ms, each pending for
     * its key until a frame shows the key under the same name; a full snapshot drops those it does not show. Before any
     * frame.
     */
    void restore(String cls, List<Kept> kept, byte[] salt, long savedMs) {
        Map<Long, Session> mine = own.get(cls);
        if (mine == null) {
            return;
        }
        keptSalt = salt.clone();
        for (Kept k : kept) {
            mine.put(k.key(), new Session(k.id(), null, k.nameHash(), savedMs));
        }
    }

    /** {@code name} hashed with {@code salt}: SHA-256, in hex. */
    static String hash(byte[] salt, @Nullable Object name) {
        try {
            java.security.MessageDigest d = java.security.MessageDigest.getInstance("SHA-256");
            d.update(salt);
            d.update(String.valueOf(name).getBytes(java.nio.charset.StandardCharsets.UTF_8));
            return java.util.HexFormat.of().formatHex(d.digest());
        } catch (java.security.NoSuchAlgorithmException e) {
            throw new IllegalStateException(e);
        }
    }

    /** Forgets every row the audience was sent and every login's id, as a new audience holds none. */
    void forget() {
        forgetRows();
        own.values().forEach(Map::clear);
    }

    private void forgetRows() {
        sent.values().forEach(Map::clear);
        since.values().forEach(Map::clear);
        bars.values().forEach(Map::clear);
        barsFrom.values().forEach(Map::clear);
        held.replaceAll((cls, k) -> WorldWire.Keys.EMPTY);
    }

    /**
     * Forgets every row the audience was sent and takes {@code world}'s afresh, as a full snapshot: each login still at
     * its key under the same name keeps its id, which a frame that failed partway may not have ended.
     */
    void rebuild(FeedWorld world) {
        forgetRows();
        Map<String, Set<Long>> keys = new LinkedHashMap<>();
        for (String cls : FeedWorld.CLASSES) {
            Set<Long> now = new LinkedHashSet<>(world.keys(cls));
            Map<Long, Session> mine = own.get(cls);
            if (mine != null) {
                now.addAll(mine.keySet());
            }
            keys.put(cls, now);
        }
        delta(world, new FeedWorld.Change(keys, keys, List.of(), false, true));
    }

    /** The key the audience holds the feed's {@code key} of {@code cls} under; -1 when it holds no such row. */
    long key(String cls, long key) {
        if (!sent.get(cls).containsKey(key)) {
            return -1;
        }
        Map<Long, Session> mine = own.get(cls);
        return mine == null ? key : mine.get(key).id();
    }

    /**
     * The feed's key of the login the audience knows by {@code id} of {@code cls}, whether it is sent the row now or
     * not; -1 for an id it gives no login it holds. A class with no ids of the audience's own goes under the feed's keys.
     */
    long feedKey(String cls, long id) {
        Map<Long, Session> mine = own.get(cls);
        if (mine == null) {
            return id;
        }
        for (Map.Entry<Long, Session> e : mine.entrySet()) {
            if (e.getValue().id() == id && !e.getValue().pending()) {
                return e.getKey();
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
        if (own.containsKey(cls)) {
            throw new IllegalStateException(cls + " goes under the audience's own ids");
        }
        return sent.get(cls).get(key);
    }

    /** Everything this audience holds of {@code world}, each row a full record. */
    Map<String, WorldWire.Changes> seed(FeedWorld world) {
        Map<String, WorldWire.Changes> out = new LinkedHashMap<>();
        for (String cls : FeedWorld.CLASSES) {
            WorldWire.Changes c = new WorldWire.Changes();
            Map<Long, Session> mine = own.get(cls);
            Map<Long, Long> from = since.get(cls);
            for (Map.Entry<Long, List<@Nullable Object>> e : sent.get(cls).entrySet()) {
                c.full(
                        mine == null ? e.getKey() : mine.get(e.getKey()).id(),
                        shown(world, e.getValue(), from.get(e.getKey())));
            }
            out.put(cls, c);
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

    /** A copy of {@code row} without its trailing nulls; null for none. */
    private static @Nullable List<@Nullable Object> cut(@Nullable List<@Nullable Object> row) {
        if (row == null) {
            return null;
        }
        int last = row.size() - 1;
        while (last > 0 && row.get(last) == null) {
            last--;
        }
        if (last < 1) {
            throw new IllegalStateException("a scoped row needs its key and id: " + row);
        }
        return new ArrayList<>(row.subList(0, last + 1));
    }
}
