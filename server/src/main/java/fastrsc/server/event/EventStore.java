package fastrsc.server.event;

import fastrsc.server.model.player.Player;
import java.util.ArrayList;
import java.util.HashMap;
import java.util.LinkedHashMap;
import java.util.LinkedHashSet;
import java.util.List;
import java.util.Map;

/**
 * Upstream's {@code GameTickEventStore} (event/rsc/handler/GameTickEventStore.java): every event by its
 * de-duplication key in insertion order; a player's events by username hash, run in that player's
 * tick; the others run in the event phase. An event added while a pass runs is not in that pass's
 * snapshot. Stopped events leave at the cleanup phase. Game thread.
 *
 * <p>An event stops by {@link GameEvent#stop}, or by its own run clearing its flag, as content's do (SingleEvent.java:22-25),
 * and is stopped already when added stopped; each way the store is told, so the cleanup takes only those told of that are
 * still stopped and still in the store, not a walk of every event. With {@link #checkStops} on, the cleanup also walks
 * them all for one stopped some other way.
 *
 * <p>The event phase visits only the events due. Upstream's pass counts every event down by one in insertion order and
 * runs those reaching zero (GameTickEventStore.java:46-56, GameTickEvent.java:43-65); here each event's countdown is
 * reckoned from the passes that have visited it, and the running events wait in {@link #due} by the pass they reach
 * zero at and their insertion order. An event visited already in the pass under way is one before the pass's cursor in
 * that order; one added during it is not in its snapshot, and one removed during it before the pass reaches it still is.
 * So a pass runs the same events in the same order, and every countdown reads as upstream's.
 */
public final class EventStore implements GameEvent.Tracker {

    /** {@code GameTickKey}: name, whether a player owns it, and the owner's identity under the strategy. */
    private record Key(String name, boolean playerEvent, Object who) {}

    private final LinkedHashMap<Key, GameEvent> events = new LinkedHashMap<>();
    /**
     * A player's events by its membership, each session's its own (docs/item-integrity.md §15.4). Upstream files them by
     * username hash (GameTickEventStore.java:62-63, :125-128), so an event made for a player after it left runs in the
     * ticks of the next login under that name; here a gone membership takes no event ({@link #add}). A stopped one of an
     * earlier session, still in the store until the cleanup, keeps its key, so it holds off the same event of a login in
     * that tick as upstream's.
     */
    private final Map<fastrsc.server.model.player.Membership, List<GameEvent>> byPlayer = new java.util.IdentityHashMap<>();
    private final LinkedHashMap<Key, GameEvent> nonPlayer = new LinkedHashMap<>();
    /** {@code byType}: by the event's own class, each in insertion order ({@code LinkedHashMultimap}). */
    private final Map<Class<?>, LinkedHashSet<GameEvent>> byType = new HashMap<>();

    /** A scheduled event's run: at the pass its countdown reaches zero, in its place in the insertion order. */
    private record Due(long pass, long seq, int gen, GameEvent e) {}

    /**
     * Runs due at one pass, each with the event's place and schedule it was made at; in that order unless {@link #sorted}
     * is off.
     */
    private static final class Runs {
        GameEvent[] events = new GameEvent[64];
        long[] seqs = new long[64];
        int[] gens = new int[64];
        int size;
        boolean sorted = true;

        void add(GameEvent e) {
            if (size == events.length) {
                events = java.util.Arrays.copyOf(events, size * 2);
                seqs = java.util.Arrays.copyOf(seqs, size * 2);
                gens = java.util.Arrays.copyOf(gens, size * 2);
            }
            if (size > 0 && seqs[size - 1] > e.seq) {
                sorted = false;
            }
            events[size] = e;
            seqs[size] = e.seq;
            gens[size++] = e.gen;
        }

        void sort() {
            if (sorted) {
                return;
            }
            Integer[] order = new Integer[size];
            for (int i = 0; i < size; i++) {
                order[i] = i;
            }
            java.util.Arrays.sort(order, (a, b) -> Long.compare(seqs[a], seqs[b]));
            GameEvent[] e = new GameEvent[events.length];
            long[] q = new long[seqs.length];
            int[] g = new int[gens.length];
            for (int i = 0; i < size; i++) {
                e[i] = events[order[i]];
                q[i] = seqs[order[i]];
                g[i] = gens[order[i]];
            }
            events = e;
            seqs = q;
            gens = g;
            sorted = true;
        }

        void clear() {
            java.util.Arrays.fill(events, 0, size, null);
            size = 0;
            sorted = true;
        }
    }

    /** The runs due at the next pass, which most runs are; the others wait in {@link #due}. */
    private Runs next = new Runs();
    private Runs current = new Runs();

    private final java.util.PriorityQueue<Due> due = new java.util.PriorityQueue<>(
            java.util.Comparator.comparingLong(Due::pass).thenComparingLong(Due::seq));
    /** The event passes begun. */
    private long pass;
    private boolean inPass;
    /** The first insertion not in the snapshot of the pass under way. */
    private long passStart;
    /** The insertion the pass under way has reached; -1 before its first. */
    private long cursor = -1;
    private long nextSeq;
    /** Out of the store during the pass under way, before it reached them. */
    private final List<GameEvent> leaving = new ArrayList<>();
    /** Put back during the pass under way before it reached them. */
    private final List<GameEvent> requeued = new ArrayList<>();
    /** How many scheduled runs the passes have taken; for the tests. */
    long visited;

    /** The passes that have visited {@code e}: each begun, but the one under way until it reaches {@code e}. */
    long visits(GameEvent e) {
        return inPass && e.seq < passStart && e.seq > cursor ? pass - 1 : pass;
    }

    /** {@code e}'s run at the first pass not yet at it at which its countdown has reached zero, while it runs. */
    void schedule(GameEvent e) {
        e.gen++;
        if (e.running()) {
            long at = Math.max(e.zeroAt, visits(e) + 1);
            if (at == pass + 1) {
                next.add(e);
                return;
            }
            due.add(new Due(at, e.seq, e.gen, e));
            if (due.size() > 2 * (nonPlayer.size() + leaving.size()) + 1024) {
                due.removeIf(d -> d.gen != d.e.gen || d.e.wheel != this);
            }
        }
    }

    /** The events told stopped since the last cleanup, some perhaps running again or out of the store since. */
    private final List<GameEvent> stopped = new ArrayList<>();
    private boolean checkStops;

    private final java.util.function.Consumer<String> log;
    private final java.util.function.Supplier<fastrsc.server.NotBuilt> notBuilt;

    public EventStore(java.util.function.Consumer<String> log) {
        this(log, () -> fastrsc.server.NotBuilt.STOPPING);
    }

    /** {@code notBuilt}: what an event's "not built" refusal does, read as each event runs. */
    public EventStore(java.util.function.Consumer<String> log, java.util.function.Supplier<fastrsc.server.NotBuilt> notBuilt) {
        this.log = log;
        this.notBuilt = notBuilt;
    }

    /** A player is the same mob across logins ({@code new UUID(0, usernameHash)}, Player.java:452); an NPC is its object. */
    private static Key key(GameEvent e) {
        boolean playerEvent = e.owner instanceof Player;
        Object who = switch (e.dedup) {
            case ALLOW_MULTIPLE -> e;
            case ONE_PER_SERVER -> "server";
            case ONE_PER_MOB -> e.owner == null ? e : e.owner instanceof Player p ? (Object) p.usernameHash : e.owner;
        };
        return new Key(e.name, playerEvent, who);
    }

    private static fastrsc.server.model.player.Membership member(GameEvent e) {
        return ((Player) e.owner).membership;
    }

    /** Whether each cleanup also walks every event for one stopped without the store being told (the test capability). */
    public void checkStops(boolean on) {
        checkStops = on;
    }

    /** {@code e}, in this store, has stopped. */
    @Override
    public void stopped(GameEvent e) {
        stopped.add(e);
    }

    /**
     * {@code add}: false, and nothing added, when an event with the same key is still in the store, or when its owner is a
     * player gone from the world, against whom nothing may fire.
     */
    public boolean add(GameEvent e) {
        // Upstream takes it, under the username hash (GameTickEventStore.java:50-67), a deliberate deviation (design §2, D-events-end-with-membership).
        if (e.owner instanceof Player p && !p.membership.live()) {
            return false;
        }
        Key k = key(e);
        if (events.containsKey(k)) {
            return false;
        }
        events.put(k, e);
        byType.computeIfAbsent(e.getClass(), c -> new LinkedHashSet<>()).add(e);
        if (e.owner instanceof Player) {
            byPlayer.computeIfAbsent(member(e), h -> new ArrayList<>()).add(e);
        } else {
            nonPlayer.put(k, e);
            if (e.wheel == this && e.leaving) {
                // Still in the snapshot of the pass under way, which visits it where it stood.
                e.leaving = false;
                e.requeue = nextSeq++;
                requeued.add(e);
            } else {
                e.enter(this, nextSeq++);
            }
        }
        e.tracker = this;
        if (!e.running()) {
            stopped.add(e);
        }
        return true;
    }

    private void untype(GameEvent e) {
        LinkedHashSet<GameEvent> s = byType.get(e.getClass());
        s.remove(e);
        if (s.isEmpty()) {
            byType.remove(e.getClass());
        }
    }

    /**
     * {@code addOrUpdate} (GameTickEventStore.java:71-97): false, and nothing added, while an event with
     * the same key still runs; a stopped one under the key is taken out first.
     */
    public boolean addOrUpdate(GameEvent e) {
        GameEvent existing = events.get(key(e));
        if (existing != null) {
            if (existing.running()) {
                return false;
            }
            remove(existing);
        }
        return add(e);
    }

    /** {@code remove}: out of the store at once, the pass already under way unchanged (GameTickEventStore.java:105-123). */
    public void remove(GameEvent e) {
        Key k = key(e);
        if (events.get(k) != e) {
            return;
        }
        events.remove(k);
        untype(e);
        unlist(e, k);
    }

    /** {@code e}, under {@code k}, out of its player's list or the others. */
    private void unlist(GameEvent e, Key k) {
        if (e.owner instanceof Player) {
            List<GameEvent> l = byPlayer.get(member(e));
            l.remove(e);
            if (l.isEmpty()) {
                byPlayer.remove(member(e));
            }
        } else {
            nonPlayer.remove(k);
            if (e.wheel == this) {
                if (inPass && e.seq < passStart && e.seq > cursor) {
                    e.leaving = true;
                    leaving.add(e);
                } else {
                    e.leave();
                }
            }
        }
    }

    public boolean contains(GameEvent e) {
        return events.containsKey(key(e));
    }

    /** The world's audit log where it logs container changes, each named after the event that made it; else null. */
    public fastrsc.server.audit.AuditLog audit;

    private void run(GameEvent e) {
        boolean running = e.running();
        if (audit != null) {
            audit.scope = e.name();
        }
        try {
            e.doRun(log, notBuilt.get());
        } finally {
            if (audit != null) {
                audit.scope = null;
            }
            // Its run cleared its flag; a stop() in it has told the store already, and the cleanup takes it once.
            if (running && !e.running()) {
                stopped.add(e);
            }
        }
    }

    /** {@code processNonPlayerEvents}: a snapshot, in insertion order; of it, the events due run. */
    public void runNonPlayer() {
        pass++;
        inPass = true;
        passStart = nextSeq;
        cursor = -1;
        Runs runs = next;
        next = current;
        current = runs;
        runs.sort();
        int i = 0;
        boolean done = false;
        try {
            while (true) {
                Due d;
                // A pass that threw leaves its runs not reached, each scheduled again since.
                while ((d = due.peek()) != null && (d.gen != d.e.gen || d.e.wheel != this)) {
                    due.poll();
                }
                boolean queued = d != null && d.pass <= pass;
                GameEvent e;
                int gen;
                if (i < runs.size && (!queued || runs.seqs[i] < d.seq)) {
                    e = runs.events[i];
                    gen = runs.gens[i++];
                } else if (queued) {
                    due.poll();
                    e = d.e;
                    gen = d.gen;
                } else {
                    break;
                }
                if (gen != e.gen || e.wheel != this) {
                    continue;
                }
                cursor = e.seq;
                visited++;
                try {
                    run(e);
                } finally {
                    // A run that set its countdown again was scheduled by it.
                    if (e.wheel == this && e.gen == gen) {
                        schedule(e);
                    }
                }
            }
            done = true;
        } finally {
            runs.clear();
            inPass = false;
            if (!done) {
                unvisit();
            }
            cursor = -1;
            for (GameEvent e : leaving) {
                if (e.leaving) {
                    e.leave();
                }
            }
            leaving.clear();
            for (GameEvent e : requeued) {
                if (e.wheel == this && e.requeue >= 0) {
                    e.seq = e.requeue;
                    e.requeue = -1;
                    schedule(e);
                }
            }
            requeued.clear();
        }
    }

    /** A pass that threw: the events of its snapshot it had not reached were not counted down. */
    private void unvisit() {
        // One taken out, put back and taken out again is listed as leaving twice.
        java.util.Set<GameEvent> missed = java.util.Collections.newSetFromMap(new java.util.IdentityHashMap<>());
        for (GameEvent e : leaving) {
            if (e.leaving && e.seq > cursor) {
                missed.add(e);
            }
        }
        for (GameEvent e : nonPlayer.values()) {
            if (e.seq < passStart && e.seq > cursor) {
                missed.add(e);
            }
        }
        for (GameEvent e : missed) {
            if (e.wheel == this) {
                e.zeroAt++;
                schedule(e);
            }
        }
    }

    /** {@code processEvents(player)}: a snapshot of the player's events. */
    public void runPlayer(Player p) {
        List<GameEvent> l = byPlayer.get(p.membership);
        if (l == null || l.isEmpty()) {
            return;
        }
        for (GameEvent e : new ArrayList<>(l)) {
            run(e);
        }
    }

    /** {@code cleanupEvents}: every stopped event leaves the store. */
    public void cleanup() {
        for (int i = 0; i < stopped.size(); i++) {
            GameEvent e = stopped.get(i);
            if (e.running()) {
                continue;
            }
            Key k = key(e);
            if (events.get(k) != e) {
                continue;
            }
            events.remove(k);
            untype(e);
            unlist(e, k);
        }
        stopped.clear();
        if (checkStops) {
            for (GameEvent e : events.values()) {
                if (!e.running()) {
                    throw new IllegalStateException("the event " + e.name + " stopped without the store being told: its flag"
                            + " was cleared outside stop() and its own run");
                }
            }
        }
    }

    /**
     * {@code logoutSaveSuccess}: every event of the player stops (reference PlayerSaveRequest.java:64), its membership
     * gone already, so no other is taken.
     */
    public void stopPlayer(Player p) {
        List<GameEvent> l = byPlayer.get(p.membership);
        if (l != null) {
            for (GameEvent e : l) {
                e.stop();
            }
        }
    }

    /** {@code getTrackedEvents}: every event in the store, in insertion order (GameTickEventStore.java:155-159). */
    public List<GameEvent> tracked() {
        return new ArrayList<>(events.values());
    }

    /** {@code getEvents(type)}: the events of exactly that class, in insertion order (GameTickEventStore.java:143-147). */
    public List<GameEvent> ofType(Class<?> type) {
        LinkedHashSet<GameEvent> s = byType.get(type);
        return s == null ? List.of() : new ArrayList<>(s);
    }

    /** Whether an event that is an instance of {@code type} is in the store, as a scan of {@link #tracked} would find. */
    public boolean hasInstanceOf(Class<?> type) {
        for (Class<?> c : byType.keySet()) {
            if (type.isAssignableFrom(c)) {
                return true;
            }
        }
        return false;
    }

    /** {@code hasEvent(type)}: an event of exactly that class is in the store (GameTickEventStore.java:149-153). */
    public boolean hasType(Class<?> type) {
        return byType.containsKey(type);
    }

    /** The player's events in order, stopped ones not yet cleaned up included. */
    public List<GameEvent> playerEvents(Player p) {
        List<GameEvent> l = byPlayer.get(p.membership);
        return l == null ? List.of() : List.copyOf(l);
    }
}
