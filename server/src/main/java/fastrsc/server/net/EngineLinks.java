package fastrsc.server.net;

import java.util.ArrayList;
import java.util.HashMap;
import java.util.LinkedHashSet;
import java.util.List;
import java.util.Map;
import java.util.Set;
import java.util.TreeMap;
import java.util.function.Consumer;
import java.util.function.IntSupplier;
import java.util.function.Supplier;

/**
 * A JVM's worlds of one realm as the hosted engine's links reach them (docs/hosted-engine.md §2): the worlds attached, the
 * links open, and the listener that takes them, if one listens. It holds the bots each world wants run (§11, {@link
 * #want}), which every link serving the world is told as they change and whole when it comes, and hands on what became
 * of them ({@link #statuses}). A deliberate deviation (design §2, D-hosted-engine).
 */
public final class EngineLinks implements AutoCloseable {

    /**
     * A bot a world wants run: the world's number for it (its character's id), its user as the engine groups its bots, its
     * character's name, the character's hosted token, and its program: the SHA-256 of its IR, in hex, and the IR. A change
     * of any is a new RUN.
     */
    public record Wanted(long id, String user, String character, String token, String program, String ir) {
        @Override
        public boolean equals(Object o) {
            return o instanceof Wanted w && w.id == id && w.user.equals(user) && w.character.equals(character)
                    && w.token.equals(token) && w.program.equals(program);
        }

        @Override
        public int hashCode() {
            return Long.hashCode(id) * 31 + program.hashCode();
        }
    }

    /** What became of bot {@code id} of world {@code world} ({@link EngineFrames#STATUS}). */
    public record Status(int world, long id, int state, int end, int code, String why) {}

    /** The hubs a host's worlds share, one a realm, so one link reaches every world of the JVM's realm. */
    public static final class Shared implements AutoCloseable {
        private final Map<String, EngineLinks> byRealm = new HashMap<>();

        /** The realm's hub, made by {@code make} for the first world asking. */
        public synchronized EngineLinks get(String realm, Supplier<EngineLinks> make) {
            return byRealm.computeIfAbsent(realm, r -> make.get());
        }

        @Override
        public synchronized void close() {
            for (EngineLinks l : byRealm.values()) {
                l.close();
            }
            byRealm.clear();
        }
    }

    private final Consumer<String> log;
    private final TreeMap<Integer, EngineWorld> worlds = new TreeMap<>();
    private final Set<EngineLink> links = new LinkedHashSet<>();
    private int nextOrdinal;
    private AutoCloseable listener;
    private String listening;
    /** Each world's bots wanted, by their numbers. */
    private final Map<Integer, Map<Long, Wanted>> wanted = new TreeMap<>();
    /** Each world's bots parked: logged out by the world, their scripts kept by the engine until a RUN or a STOP. */
    private final Map<Integer, Set<Long>> parked = new TreeMap<>();
    private volatile Consumer<Status> statuses = s -> {};
    /** The worlds' hosted bots as their owners watch them. */
    private final BotWatch watch;
    /** The users' {@code bot.userMemory}, one across the worlds. */
    private final HostedUsers users = new HostedUsers();
    /** What keeps {@link #wanted}, started at the first HELLO; null for none. */
    private Supplier<AutoCloseable> wantedBy;
    private AutoCloseable keeper;

    public EngineLinks(Consumer<String> log) {
        this.log = log;
        this.watch = new BotWatch(log);
    }

    /** The worlds' hosted bots as their owners watch them. */
    public BotWatch watch() {
        return watch;
    }

    HostedUsers users() {
        return users;
    }

    /**
     * World {@code number}, its tick {@code tickMs}, attached: its events go to {@code sink}, its seats' ordinals from
     * {@code ordinals}. Each link welcomed already that may serve it is told (JOINED) and serves it from now on.
     */
    public EngineWorld attach(int number, int tickMs, Consumer<NetEvent> sink, IntSupplier ordinals, EngineWorld.Hooks hooks) {
        EngineWorld w;
        List<EngineLink> to;
        synchronized (this) {
            if (worlds.containsKey(number)) {
                throw new IllegalStateException("world " + number + " is attached to the hosted engine's links already");
            }
            w = new EngineWorld(this, number, tickMs, sink, ordinals, hooks);
            worlds.put(number, w);
            to = new ArrayList<>(links);
        }
        // Outside the hub's lock: a link takes its own first, then the hub's, as its HELLO does.
        for (EngineLink l : to) {
            l.join(w);
        }
        return w;
    }

    /** World {@code w} closed: each link serving it is told (LEFT). */
    void detach(EngineWorld w) {
        List<EngineLink> to;
        synchronized (this) {
            if (!worlds.remove(w.number, w)) {
                return;
            }
            to = new ArrayList<>(links);
        }
        for (EngineLink l : to) {
            l.leave(w);
        }
    }

    /**
     * A link whose frames go to {@code peer}, served every world attached when its HELLO comes, or world {@code only}
     * alone where it is not -1; {@code ordinal} its number, or -1 for the hub's next.
     */
    public synchronized EngineLink open(EngineLink.Peer peer, int only, int ordinal) {
        EngineLink l = new EngineLink(this, peer, only, ordinal >= 0 ? ordinal : nextOrdinal++);
        links.add(l);
        return l;
    }

    synchronized List<EngineWorld> serve(EngineLink l, int only) {
        List<EngineWorld> out = new ArrayList<>();
        for (EngineWorld w : worlds.values()) {
            if (only < 0 || w.number == only) {
                out.add(w);
            }
        }
        return out;
    }

    synchronized void forget(EngineLink l) {
        links.remove(l);
    }

    void log(String line) {
        log.accept(line);
    }

    /**
     * What keeps the worlds' wanted bots ({@link #want}), made by {@code by} when the first link's HELLO comes, so that no
     * engine costs nothing; the first given stands. Closed with the hub.
     */
    public synchronized void wantedBy(Supplier<AutoCloseable> by) {
        if (wantedBy == null) {
            wantedBy = by;
        }
    }

    /** Where what became of each wanted bot goes, on a link's reader thread: never blocking. */
    public void statuses(Consumer<Status> to) {
        statuses = to;
    }

    void status(Status s) {
        statuses.accept(s);
    }

    /** The numbers of the worlds attached. */
    public synchronized List<Integer> worldNumbers() {
        return new ArrayList<>(worlds.keySet());
    }

    /** {@link #want(int, java.util.Collection, Set)} with none parked. */
    public void want(int world, java.util.Collection<Wanted> bots) {
        want(world, bots, Set.of());
    }

    /**
     * World {@code world} wants {@code bots} run, and no others but those of {@code parked} it had wanted or had parked,
     * which its world logged out and whose scripts their engine keeps until they are run again: each link serving it is
     * sent a RUN for each bot new or changed, a parked one's logging it in again, after the PROGRAM of each program the
     * link has not had, and a STOP for each gone, in BOTS frames. A link that comes later is told of no bot parked: its
     * engine holds none. Entries are the engine's to take more than once: a RUN of a bot running its program, or a STOP
     * of one not running, is nothing.
     */
    public void want(int world, java.util.Collection<Wanted> bots, Set<Long> parked) {
        List<Wanted> runs = new ArrayList<>();
        List<Long> stops = new ArrayList<>();
        List<EngineLink> to = new ArrayList<>();
        Set<String> live = new java.util.HashSet<>();
        EngineWorld w;
        synchronized (this) {
            w = worlds.get(world);
            Map<Long, Wanted> was = wanted.getOrDefault(world, Map.of());
            Set<Long> wasParked = this.parked.getOrDefault(world, Set.of());
            Map<Long, Wanted> now = new java.util.LinkedHashMap<>();
            for (Wanted b : bots) {
                now.put(b.id(), b);
                live.add(b.program());
            }
            Set<Long> nowParked = new java.util.TreeSet<>();
            for (Long id : parked) {
                if (!now.containsKey(id) && (was.containsKey(id) || wasParked.contains(id))) {
                    nowParked.add(id);
                }
            }
            Set<Long> had = new java.util.TreeSet<>(was.keySet());
            had.addAll(wasParked);
            for (Long id : had) {
                if (!now.containsKey(id) && !nowParked.contains(id)) {
                    stops.add(id);
                }
            }
            if (nowParked.isEmpty()) {
                this.parked.remove(world);
            } else {
                this.parked.put(world, nowParked);
            }
            for (Wanted b : now.values()) {
                if (!b.equals(was.get(b.id()))) {
                    runs.add(b);
                }
            }
            if (now.isEmpty()) {
                wanted.remove(world);
            } else {
                wanted.put(world, now);
            }
            for (EngineLink l : links) {
                if (l.serves(world)) {
                    to.add(l);
                }
            }
        }
        if (runs.isEmpty() && stops.isEmpty() || w == null) {
            return;
        }
        for (EngineLink l : to) {
            l.sendBots(w, runs, stops, live);
        }
    }

    /** What {@code l}, just welcomed, is told of the bots wanted of each world it serves. */
    void welcomed(EngineLink l, List<EngineWorld> served) {
        Map<EngineWorld, List<Wanted>> each = new java.util.LinkedHashMap<>();
        Supplier<AutoCloseable> start = null;
        synchronized (this) {
            if (keeper == null && wantedBy != null) {
                start = wantedBy;
                keeper = () -> {};
            }
            for (EngineWorld w : served) {
                Map<Long, Wanted> bots = wanted.get(w.number);
                if (bots != null && !bots.isEmpty()) {
                    each.put(w, new ArrayList<>(bots.values()));
                }
            }
        }
        for (Map.Entry<EngineWorld, List<Wanted>> e : each.entrySet()) {
            Set<String> live = new java.util.HashSet<>();
            for (Wanted b : e.getValue()) {
                live.add(b.program());
            }
            l.sendBots(e.getKey(), e.getValue(), List.of(), live);
        }
        if (start != null) {
            AutoCloseable k = start.get();
            synchronized (this) {
                keeper = k == null ? () -> {} : k;
            }
        }
    }

    /**
     * Whether the hub listens at {@code path}: true when this call is the first, whose {@code open} it ran to listen, or one
     * listened there already; false, with nothing opened, when it listens somewhere else.
     */
    public synchronized boolean listen(String path, java.util.concurrent.Callable<AutoCloseable> open) throws Exception {
        if (listening != null) {
            return listening.equals(path);
        }
        listener = open.call();
        listening = path;
        return true;
    }

    /** The BOTS frame of world {@code world}'s {@code n} entries. */
    static byte[] bots(int world, int n, EngineFrames.Out entries) {
        EngineFrames.Out body = new EngineFrames.Out(4 + entries.size());
        body.u16(world).u16(n);
        entries.appendTo(body);
        return EngineFrames.frame(EngineFrames.BOTS, body.toByteArray());
    }

    @Override
    public void close() {
        AutoCloseable l;
        AutoCloseable k;
        List<EngineLink> open;
        synchronized (this) {
            l = listener;
            listener = null;
            k = keeper;
            keeper = null;
            open = new ArrayList<>(links);
        }
        watch.close();
        if (k != null) {
            try {
                k.close();
            } catch (Exception e) {
                log.accept("closing the hosted bots' keeper: " + e);
            }
        }
        if (l != null) {
            try {
                l.close();
            } catch (Exception e) {
                log.accept("closing the hosted engine's listener: " + e);
            }
        }
        for (EngineLink link : open) {
            link.close();
        }
    }
}
