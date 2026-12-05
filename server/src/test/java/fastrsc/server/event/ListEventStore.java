package fastrsc.server.event;

import fastrsc.server.model.player.Player;
import java.util.ArrayList;
import java.util.HashMap;
import java.util.LinkedHashMap;
import java.util.LinkedHashSet;
import java.util.List;
import java.util.Map;

/** The event store as it counted every event down each pass: the reference {@link EventStore} is held to. */
final class ListEventStore implements GameEvent.Tracker {

    /** {@code GameTickKey}: name, whether a player owns it, and the owner's identity under the strategy. */
    private record Key(String name, boolean playerEvent, Object who) {}

    private final LinkedHashMap<Key, GameEvent> events = new LinkedHashMap<>();
    /**
     * By username hash, as upstream's {@code ArrayListMultimap}: a player's events outlive its session,
     * so a stale one runs (and stops) in the tick of the next login under that name.
     */
    private final Map<Long, List<GameEvent>> byPlayer = new HashMap<>();
    private final LinkedHashMap<Key, GameEvent> nonPlayer = new LinkedHashMap<>();
    /** {@code byType}: by the event's own class, each in insertion order ({@code LinkedHashMultimap}). */
    private final Map<Class<?>, LinkedHashSet<GameEvent>> byType = new HashMap<>();

    /** The events told stopped since the last cleanup, some perhaps running again or out of the store since. */
    private final List<GameEvent> stopped = new ArrayList<>();
    private boolean checkStops;

    private final java.util.function.Consumer<String> log;
    private final java.util.function.Supplier<fastrsc.server.NotBuilt> notBuilt;

    ListEventStore(java.util.function.Consumer<String> log) {
        this(log, () -> fastrsc.server.NotBuilt.STOPPING);
    }

    /** {@code notBuilt}: what an event's "not built" refusal does, read as each event runs. */
    ListEventStore(java.util.function.Consumer<String> log, java.util.function.Supplier<fastrsc.server.NotBuilt> notBuilt) {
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

    private static long hash(GameEvent e) {
        return ((Player) e.owner).usernameHash;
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

    /** {@code add}: false, and nothing added, when an event with the same key is still in the store. */
    public boolean add(GameEvent e) {
        Key k = key(e);
        if (events.containsKey(k)) {
            return false;
        }
        events.put(k, e);
        byType.computeIfAbsent(e.getClass(), c -> new LinkedHashSet<>()).add(e);
        if (e.owner instanceof Player) {
            byPlayer.computeIfAbsent(hash(e), h -> new ArrayList<>()).add(e);
        } else {
            nonPlayer.put(k, e);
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
            List<GameEvent> l = byPlayer.get(hash(e));
            l.remove(e);
            if (l.isEmpty()) {
                byPlayer.remove(hash(e));
            }
        } else {
            nonPlayer.remove(k);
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

    /** {@code processNonPlayerEvents}: a snapshot, in insertion order. */
    public void runNonPlayer() {
        for (GameEvent e : new ArrayList<>(nonPlayer.values())) {
            run(e);
        }
    }

    /** {@code processEvents(player)}: a snapshot of the events under the player's username hash. */
    public void runPlayer(Player p) {
        List<GameEvent> l = byPlayer.get(p.usernameHash);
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

    /** {@code logoutSaveSuccess}: every event under the player's username hash stops (reference PlayerSaveRequest.java:64). */
    public void stopPlayer(Player p) {
        List<GameEvent> l = byPlayer.get(p.usernameHash);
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

    /** {@code hasEvent(type)}: an event of exactly that class is in the store (GameTickEventStore.java:149-153). */
    public boolean hasType(Class<?> type) {
        return byType.containsKey(type);
    }

    /** The player's events in order, stale ones from an earlier session included. */
    public List<GameEvent> playerEvents(Player p) {
        List<GameEvent> l = byPlayer.get(p.usernameHash);
        return l == null ? List.of() : List.copyOf(l);
    }
}
