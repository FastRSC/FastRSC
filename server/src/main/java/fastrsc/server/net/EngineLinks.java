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
     * character's name, the character's hosted token, its program: the SHA-256 of its IR, in hex, and the IR; the
     * hashes of the names of its user's characters, ascending; and the user's own address, as the website recorded the
     * request that last started or assigned it, empty for none, which its seat logs in from ({@link #seatAddress}). A
     * change of any but the address is a new RUN: the address is the next login's.
     */
    public record Wanted(long id, String user, String character, String token, String program, String ir, long[] mine,
            String address) {
        @Override
        public boolean equals(Object o) {
            return o instanceof Wanted w && w.id == id && w.user.equals(user) && w.character.equals(character)
                    && w.token.equals(token) && w.program.equals(program) && java.util.Arrays.equals(w.mine, mine);
        }

        @Override
        public int hashCode() {
            return Long.hashCode(id) * 31 + program.hashCode();
        }
    }

    /**
     * What became of bot {@code id} of world {@code world} ({@link EngineFrames#STATUS}), {@code why} the engine's words;
     * {@code notes} its last status's JSON as a page reads it ({@link BotNotes#status}), null for none.
     */
    public record Status(int world, long id, int state, int end, int code, String why, String notes) {

        public Status(int world, long id, int state, int end, int code, String why) {
            this(world, id, state, end, code, why, null);
        }

        /** Why its owner reads, where the engine's why is not for them: {@link #reason(int, int, int, String)}. */
        public String reason() {
            return reason(state, end, code, why);
        }

        /**
         * A bot's state as its owner reads why it is so: none while it runs; a refused login as {@code Login refused:} and
         * the world's answer in words; a close as the world's reason; a detach as its logout refused, its character left in
         * the world; a fault as the script's error, its runaway as out of CPU and the engine's own as an engine error,
         * without the engine's tick.
         */
        public static String reason(int state, int end, int code, String why) {
            if (state == EngineFrames.STATE_RUNNING) {
                return "";
            }
            Hold h = hold(state, end, code, why);
            if (h != null) {
                return waiting(h, state, end, code);
            }
            if (banned(state, end, code)) {
                return "Banned";
            }
            if (state == EngineFrames.STATE_FAULTED) {
                return fault(why);
            }
            return switch (end) {
                case EngineFrames.END_REFUSED -> "Login refused: " + refusal(code);
                case EngineFrames.END_CLOSED -> closed(code);
                // Let go of where its leaving's logout was refused (a fight) or unanswered: the character stays a while.
                case EngineFrames.END_DETACHED -> "Logout refused: stays until it can log out";
                default -> why;
            };
        }

        /** What a waiting bot waits for ({@code fastrsc_engine_link::Hold}, docs/hosted-engine.md §12.5). */
        public enum Hold {
            /** Its world is full: a slot freeing lets it in. */
            FULL,
            /** Its user has their online limit's characters in: one of theirs leaving lets it in. */
            LIMIT,
            /** The server's own trouble, or one that passes: it tries again after a while. */
            AGAIN,
            /** The game logged it out idle: it starts again once a back-off its row keeps has passed. */
            IDLE
        }

        /**
         * What holds back a bot of this STATUS, which waits to log in again rather than stops
         * ({@code fastrsc_engine_link::hold}); null where it stops for good (its owner's stop, its script's logout, end or
         * fault, a ban, a kick) or runs. A refusal as members only is its world's conf at fault: every hosted bot's world
         * is a members' world.
         */
        public static Hold hold(int state, int end, int code, String why) {
            if (state == EngineFrames.STATE_FAULTED) {
                return engineFault(why) ? Hold.AGAIN : null;
            }
            if (state != EngineFrames.STATE_STOPPED) {
                return null;
            }
            return switch (end) {
                case EngineFrames.END_CLOSED -> switch (code) {
                    case 1, 5, 6 -> null;
                    case 2 -> Hold.IDLE;
                    default -> Hold.AGAIN;
                };
                case EngineFrames.END_REFUSED -> switch (code) {
                    case 11, 12 -> null;
                    case 14 -> Hold.FULL;
                    case 6 -> Hold.LIMIT;
                    default -> Hold.AGAIN;
                };
                default -> null;
            };
        }

        /** Whether a fault, {@code tick N: why} or the engine's words for a program, is the engine's own. */
        static boolean engineFault(String why) {
            java.util.regex.Matcher m = TICK.matcher(why);
            String s = m.lookingAt() ? why.substring(m.end()) : why;
            return s.startsWith("engine error") || s.startsWith("a record not read") || s.startsWith("its program does not load");
        }

        /** Whether a bot of this STATUS is banned. */
        static boolean banned(int state, int end, int code) {
            return state == EngineFrames.STATE_STOPPED && (end == EngineFrames.END_CLOSED && code == 6
                    || end == EngineFrames.END_REFUSED && (code == 11 || code == 12));
        }

        /** A waiting bot's state as its owner reads it. */
        private static String waiting(Hold h, int state, int end, int code) {
            return switch (h) {
                case FULL -> "Waiting: world full";
                case LIMIT -> "Waiting: online limit";
                case AGAIN -> {
                    if (state == EngineFrames.STATE_FAULTED) {
                        yield "Waiting: engine error";
                    } else if (end == EngineFrames.END_REFUSED && code == 4) {
                        yield "Waiting: character in use";
                    } else if (end == EngineFrames.END_REFUSED && code == 15) {
                        yield "Waiting: server fault";
                    } else if (end == EngineFrames.END_CLOSED && (code == EngineFrames.CLOSED_SERVER_STOP
                            || code == EngineFrames.CLOSED_SERVER_RESTART) || end == EngineFrames.END_REFUSED && code == 24) {
                        yield "Waiting: world restarting";
                    }
                    yield "Reconnecting";
                }
                case IDLE -> "Waiting: idle";
            };
        }

        /** The engine's fault, {@code tick N: why}: the engine's own error, a runaway, or the script's. */
        private static String fault(String why) {
            java.util.regex.Matcher m = TICK.matcher(why);
            if (!m.lookingAt()) {
                return why;
            }
            String s = why.substring(m.end());
            if (s.startsWith("engine error") || s.startsWith("a record not read")) {
                return "Engine error";
            }
            if (s.equals(RUNAWAY)) {
                return "Out of CPU: a loop that never ends?";
            }
            if (s.startsWith("the route goes through")) {
                return "T" + s.substring(1);
            }
            return "Script error: " + s;
        }

        private static final java.util.regex.Pattern TICK = java.util.regex.Pattern.compile("tick \\d+: ");

        /** The bot language's runaway fault (bot-lang-rs/src/api.rs {@code RUNAWAY}): a tick past the CPU it may take. */
        static final String RUNAWAY = "More than 8 shares of work in one tick: a loop that never ends?";

        /** A login's refusal code (the custom client's answer, {@code Logins}) in words. */
        static String refusal(int code) {
            return switch (code) {
                case 3 -> "sign-in not accepted";
                case 4 -> "character in use";
                case 5 -> "client out of date";
                case 6 -> "online limit reached";
                case 7 -> "too many attempts";
                case 8 -> "refused by the world";
                case 11, 12 -> "banned";
                case 14 -> "world full";
                case 15 -> "members only";
                case 24 -> "world shutting down";
                default -> "answer " + code;
            };
        }

        /** A CLOSED code ({@link EngineFrames#closedCode}) as why the bot stopped. */
        static String closed(int code) {
            return switch (code) {
                case 1 -> "Logged out";
                case 2 -> "Logged out: idle";
                case 3 -> "Logged out: timed out";
                case 4 -> "Logged out: connection lost";
                case 5 -> "Kicked";
                case 6 -> "Banned";
                case 7 -> "Logged in elsewhere";
                case 8 -> "Logged out: world error";
                case EngineFrames.CLOSED_SERVER_STOP -> "World stopped";
                case EngineFrames.CLOSED_SERVER_RESTART -> "World restarted";
                case EngineFrames.CLOSED_MALFORMED -> "Engine error";
                case EngineFrames.CLOSED_FLOOD -> "Logged out: commands too fast";
                default -> "Logged out by the world";
            };
        }
    }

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
    /** Each world's wanted bots' addresses, by their tokens. */
    private final Map<Integer, Map<String, String>> addresses = new HashMap<>();
    private volatile Consumer<Status> statuses = s -> {};
    /** The worlds' hosted bots as their owners watch them. */
    private final BotWatch watch;
    /** The users' {@code bot.userMemory}, one across the worlds. */
    private final HostedUsers users = new HostedUsers();
    /** The website's asks of the users' kept memory (docs/hosted-engine.md §10.1). */
    private final HostedMemoryAsks asks = new HostedMemoryAsks(this);
    /** What keeps {@link #wanted}, started as the hub listens or at the first HELLO; null for none. */
    private Supplier<AutoCloseable> wantedBy;
    private AutoCloseable keeper;
    /** The bytes every link has read from its engine, together. */
    private final java.util.concurrent.atomic.AtomicLong read = new java.util.concurrent.atomic.AtomicLong();

    public EngineLinks(Consumer<String> log) {
        this.log = log;
        this.watch = new BotWatch(log);
    }

    /** The bytes every link has read from its engine so far, together: what a host that steps the world waits for. */
    public long bytesRead() {
        return read.get();
    }

    void read(int n) {
        read.addAndGet(n);
    }

    /** The worlds' hosted bots as their owners watch them. */
    public BotWatch watch() {
        return watch;
    }

    HostedUsers users() {
        return users;
    }

    /** What answers the website's asks of the users' kept memory: its rows read and written through {@code store}. */
    public MapLinks.Memory memory(fastrsc.server.persist.CharacterStore store) {
        asks.rows(store);
        return asks;
    }

    HostedMemoryAsks asks() {
        return asks;
    }

    synchronized List<EngineWorld> worlds() {
        return new ArrayList<>(worlds.values());
    }

    /** A link welcomed and open, the first opened; null for none. */
    synchronized EngineLink anyLink() {
        for (EngineLink l : links) {
            if (l.open()) {
                return l;
            }
        }
        return null;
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
     * A trusted link ({@code grant}) whose bytes go to {@code peer}, served every world attached when its HELLO comes, or
     * world {@code only} alone where it is not -1; {@code ordinal} its number, or -1 for the hub's next.
     */
    public synchronized EngineLink open(HostedWire.Trusted grant, EngineLink.Peer peer, int only, int ordinal) {
        EngineLink l = new EngineLink(this, grant, peer, only, ordinal >= 0 ? ordinal : nextOrdinal++);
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
     * What keeps the worlds' wanted bots ({@link #want}), made by {@code by} when the hub listens for the engine or the first
     * link's HELLO comes, so that no engine costs nothing; the first given stands. Closed with the hub.
     */
    public synchronized void wantedBy(Supplier<AutoCloseable> by) {
        if (wantedBy == null) {
            wantedBy = by;
        }
    }

    /** The bots last stopped, by their numbers: the program their last STATUS's status is of. */
    private final Map<Long, Wanted> stopped = new java.util.LinkedHashMap<>(16, 0.75f, false) {
        @Override
        protected boolean removeEldestEntry(Map.Entry<Long, Wanted> e) {
            return size() > 1024;
        }
    };

    /** A program's templates: their JSON ({@link BotNotes#templates}) and each one's fixed parts. */
    private record Templates(String json, List<List<String>> parts) {}

    /** Each program's templates, by its SHA-256, the latest asked for kept. */
    private final Map<String, Templates> templates = new java.util.LinkedHashMap<>(16, 0.75f, true) {
        @Override
        protected boolean removeEldestEntry(Map.Entry<String, Templates> e) {
            return size() > 256;
        }
    };

    /**
     * The program of the bot world {@code world} wants run on character {@code name}, as {@link BotWatch#fold} folds it:
     * its SHA-256 and its templates' JSON ({@link BotNotes#templates}); null for none wanted.
     */
    public Map.Entry<String, String> program(int world, String name) {
        Wanted b = byName.getOrDefault(world, Map.of()).get(name);
        return b == null ? null : Map.entry(b.program(), templatesOf(b).json());
    }

    /** The templates of {@code b}'s program, read once; under their own lock, which a world's may hold. */
    private Templates templatesOf(Wanted b) {
        synchronized (templates) {
            return templates.computeIfAbsent(b.program(), k -> {
                String json = BotNotes.templates(b.ir());
                return new Templates(json, BotNotes.parts(json));
            });
        }
    }

    /** Each world's wanted bots by their characters' names as {@link BotWatch#fold} folds them, a copy made at each change. */
    private volatile Map<Integer, Map<String, Wanted>> byName = Map.of();

    /** Where what became of each wanted bot goes, on a link's reader thread: never blocking. */
    public void statuses(Consumer<Status> to) {
        statuses = to;
    }

    /**
     * {@code s} to where statuses go, with {@code last}, the status its bot last set (bot_lang's notes.rs bytes, none
     * for none), read with its templates' fixed parts in place ({@link BotNotes#status(byte[], BotNotes.Names, List)})
     * and its defs named by {@code names}.
     */
    void status(Status s, byte[] last, BotNotes.Names names) {
        if (last.length > 0) {
            Wanted b;
            synchronized (this) {
                b = wanted.getOrDefault(s.world(), Map.of()).get(s.id());
                if (b == null) {
                    b = stopped.get(s.id());
                }
            }
            String notes = BotNotes.status(last, names, b == null ? List.of() : templatesOf(b).parts());
            s = new Status(s.world(), s.id(), s.state(), s.end(), s.code(), s.why(), notes);
        }
        statuses.accept(s);
    }

    /** The numbers of the worlds attached. */
    public synchronized List<Integer> worldNumbers() {
        return new ArrayList<>(worlds.keySet());
    }

    /**
     * World {@code world} wants {@code bots} run, and no others: each link serving it is sent a RUN for each bot new or
     * changed, after the PROGRAM of each program the link has not had, and a STOP for each gone, in BOTS frames. Entries
     * are the engine's to take more than once: a RUN of a bot running its program, or a STOP of one not running, is
     * nothing.
     */
    public void want(int world, java.util.Collection<Wanted> bots) {
        List<Wanted> runs = new ArrayList<>();
        List<Long> stops = new ArrayList<>();
        List<EngineLink> to = new ArrayList<>();
        Set<String> live = new java.util.HashSet<>();
        EngineWorld w;
        synchronized (this) {
            w = worlds.get(world);
            Map<Long, Wanted> was = wanted.getOrDefault(world, Map.of());
            Map<Long, Wanted> now = new java.util.LinkedHashMap<>();
            for (Wanted b : bots) {
                now.put(b.id(), b);
                live.add(b.program());
            }
            for (Map.Entry<Long, Wanted> e : was.entrySet()) {
                if (!now.containsKey(e.getKey())) {
                    stops.add(e.getKey());
                    stopped.put(e.getKey(), e.getValue());
                }
            }
            for (Wanted b : now.values()) {
                if (!b.equals(was.get(b.id()))) {
                    runs.add(b);
                }
            }
            Map<Integer, Map<String, Wanted>> names = new HashMap<>(byName);
            Map<String, Wanted> named = new HashMap<>();
            for (Wanted b : now.values()) {
                named.put(BotWatch.fold(b.character()), b);
            }
            names.put(world, Map.copyOf(named));
            byName = Map.copyOf(names);
            if (now.isEmpty()) {
                wanted.remove(world);
                addresses.remove(world);
            } else {
                wanted.put(world, now);
                Map<String, String> byToken = new HashMap<>();
                for (Wanted b : now.values()) {
                    byToken.put(b.token(), b.address());
                }
                addresses.put(world, byToken);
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

    /**
     * The address a seat of world {@code world} opened with {@code token} logs in from: its wanted bot's user's own, as
     * the website recorded it; empty for none, or for a token no bot wanted holds.
     */
    synchronized String seatAddress(int world, String token) {
        return addresses.getOrDefault(world, Map.of()).getOrDefault(token, "");
    }

    /** World {@code world}'s {@code idle_timer}, in ms, as its hooks say; {@code fallback} where it is not attached. */
    public long idleMs(int world, long fallback) {
        EngineWorld w;
        synchronized (this) {
            w = worlds.get(world);
        }
        return w == null ? fallback : w.hooks.idleMs();
    }

    /** Whether a link welcomed and open serves world {@code world}. */
    public boolean served(int world) {
        List<EngineLink> all;
        synchronized (this) {
            all = new ArrayList<>(links);
        }
        // Outside the hub's lock: a link takes its own first, then the hub's.
        for (EngineLink l : all) {
            if (l.open() && l.serves(world)) {
                return true;
            }
        }
        return false;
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
        keep(start);
    }

    /** The keeper {@code start} makes, started outside the hub's lock; none for null. */
    private void keep(Supplier<AutoCloseable> start) {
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
    public boolean listen(String path, java.util.concurrent.Callable<AutoCloseable> open) throws Exception {
        Supplier<AutoCloseable> start = null;
        synchronized (this) {
            if (listening != null) {
                return listening.equals(path);
            }
            listener = open.call();
            listening = path;
            // An engine is expected from now on: its keeper reads the bots wanted, and says them waiting for it while no
            // link serves their world.
            if (keeper == null && wantedBy != null) {
                start = wantedBy;
                keeper = () -> {};
            }
        }
        keep(start);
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
