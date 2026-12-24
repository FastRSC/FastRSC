package fastrsc.server.net;

import java.nio.charset.StandardCharsets;
import java.util.ArrayList;
import java.util.HashMap;
import java.util.List;
import java.util.Map;
import java.util.concurrent.ArrayBlockingQueue;
import java.util.concurrent.BlockingQueue;
import java.util.concurrent.atomic.AtomicLong;
import java.util.function.Consumer;

/**
 * The hosted bots of a realm's worlds on the JVM as their owners watch them live (docs/hosted-engine.md §13): what only
 * the engine knows of a bot, its run state, its turn's CPU each tick, the lines it was sent, its notes (its status and
 * its log, {@link BotNotes}) and its variables when asked. An owner's list of bots watches its bots' statuses alone
 * ({@link #watchList}). Its tile, levels, pack and bank come from the map's follow of the character, which the feed sends. Each part
 * goes only while someone watches the bot, only as it changes, and the engine sends its turns only for a bot watched
 * ({@link EngineFrames#WATCH}). A watcher watches one bot; a login at most {@link #PER_LOGIN}, the JVM at most {@link
 * #MOST}. The game thread hands each tick's parts over as they are ({@link #post}); a thread of the watch's writes them
 * and hands them to the watchers, whose sends never block. A deliberate deviation (design §2, D-hosted-engine).
 */
public final class BotWatch implements AutoCloseable {

    /** The bots a login watches at once, every page's. */
    public static final int PER_LOGIN = 8;
    /** The watchers of the JVM's worlds at once. */
    public static final int MOST = 512;
    /** The lines of a bot a tick's part carries, the rest dropped; each cut to {@link #LINE_MOST} characters. */
    static final int LINES_A_TICK = 32;

    static final int LINE_MOST = 240;
    /** The soonest a bot's variables are asked for again. */
    static final long VARS_EVERY_NANOS = 1_000_000_000L;
    /** Ticks' parts waiting to be written; past it a tick's are dropped and its bots' watchers sent all afresh. */
    static final int QUEUE = 256;

    /** Where a watcher's parts go: an event and its JSON, from the watch's thread, never blocking. */
    public interface Viewer {
        void event(String event, String json);
    }

    /** A watcher of the bot of character {@code name}, as {@link #fold} folds it, for login {@code login}. */
    public final class Watcher {
        final Viewer viewer;
        final String login;
        final String name;
        /** A part of every kind is to go next, as to a watcher new to the bot. */
        volatile boolean fresh = true;
        /** Its page asked for the bot's variables. */
        volatile boolean varsAsked;

        long varsAt = Long.MIN_VALUE;
        /** A list's watcher: the names of its bots, each sent its status alone; those it is new to. Guarded by the watch. */
        final List<String> names;

        final java.util.Set<String> newTo = new java.util.HashSet<>();

        private Watcher(Viewer viewer, String login, String name, List<String> names) {
            this.viewer = viewer;
            this.login = login;
            this.name = name;
            this.names = names;
        }
    }

    /**
     * A bot's parts of one tick, as the game thread took them: its notes' {@code status} where it changed or the part is
     * full, null else; its log's entries since the last part, or all its ring with {@code logWhole}, null for none; its
     * program's SHA-256 and {@code templates} where the part is full or its program changed, null else.
     */
    record Part(String name, int world, int tick, boolean full, int state, String why, int turn, long taken, long bucket,
            List<String[]> lines, String vars, String status, boolean logWhole, List<String> log, String program,
            String templates) {

        Part(String name, int world, int tick, boolean full, int state, String why, int turn, long taken, long bucket,
                List<String[]> lines, String vars) {
            this(name, world, tick, full, state, why, turn, taken, bucket, lines, vars, null, false, null, null, null);
        }

        Part withoutVars() {
            return new Part(name, world, tick, full, state, why, turn, taken, bucket, lines, null, status, logWhole, log,
                    program, templates);
        }
    }

    private final Map<String, List<Watcher>> watchers = new HashMap<>();
    /** The lists watching each bot. */
    private final Map<String, List<Watcher>> lists = new HashMap<>();
    private final Map<String, Integer> perLogin = new HashMap<>();
    private int count;
    private volatile boolean any;
    /** The names watched, read by the game threads without the lock: a copy made at each change. */
    private volatile java.util.Set<String> names = java.util.Set.of();
    private volatile java.util.Set<String> listed = java.util.Set.of();
    private final BlockingQueue<List<Part>> queue = new ArrayBlockingQueue<>(QUEUE);
    private final Consumer<String> log;
    private Thread writer;
    private volatile boolean closed;

    /** The parts written, their bytes, and the time the game threads and the writer spent on them. */
    final AtomicLong parts = new AtomicLong();

    final AtomicLong bytes = new AtomicLong();
    final AtomicLong gameNanos = new AtomicLong();
    final AtomicLong writeNanos = new AtomicLong();

    public BotWatch(Consumer<String> log) {
        this.log = log;
    }

    /** A character's name as the watch keys it: lower case, its spaces and underscores one. */
    public static String fold(String name) {
        return BotTransport.sanitize(name).toLowerCase(java.util.Locale.ROOT).replace('_', ' ');
    }

    /** Whether any bot is watched. */
    boolean any() {
        return any;
    }

    /**
     * {@code viewer} watches the bot of character {@code name} for {@code login} from now on; null where the login or
     * the JVM watches as many as it may.
     */
    public synchronized Watcher watch(Viewer viewer, String login, String name) {
        if (count >= MOST || perLogin.getOrDefault(login, 0) >= PER_LOGIN) {
            return null;
        }
        Watcher w = new Watcher(viewer, login, fold(name), null);
        watchers.computeIfAbsent(w.name, k -> new ArrayList<>()).add(w);
        perLogin.merge(login, 1, Integer::sum);
        count++;
        any = true;
        names = java.util.Set.copyOf(watchers.keySet());
        start();
        return w;
    }

    /**
     * {@code viewer} watches the statuses of the bots of characters {@code characters}, an owner's list of them, for
     * {@code login} from now on: a {@code botStatus} event of each as it changes ({@link #statusJson}). It counts as one
     * bot watched; null where the login or the JVM watches as many as it may.
     */
    public synchronized Watcher watchList(Viewer viewer, String login, List<String> characters) {
        if (count >= MOST || perLogin.getOrDefault(login, 0) >= PER_LOGIN) {
            return null;
        }
        List<String> folded = characters.stream().map(BotWatch::fold).distinct().toList();
        Watcher w = new Watcher(viewer, login, "", folded);
        w.newTo.addAll(folded);
        for (String n : folded) {
            lists.computeIfAbsent(n, k -> new ArrayList<>()).add(w);
        }
        perLogin.merge(login, 1, Integer::sum);
        count++;
        any = true;
        listed = java.util.Set.copyOf(lists.keySet());
        start();
        return w;
    }

    /** {@code w} watches no more. */
    public synchronized void unwatch(Watcher w) {
        if (w.names != null) {
            boolean was = false;
            for (String n : w.names) {
                List<Watcher> l = lists.get(n);
                if (l != null && l.remove(w)) {
                    was = true;
                    if (l.isEmpty()) {
                        lists.remove(n);
                    }
                }
            }
            if (was) {
                listed = java.util.Set.copyOf(lists.keySet());
                perLogin.computeIfPresent(w.login, (k, n) -> n > 1 ? n - 1 : null);
                count--;
                any = count > 0;
            }
            return;
        }
        List<Watcher> l = watchers.get(w.name);
        if (l == null || !l.remove(w)) {
            return;
        }
        if (l.isEmpty()) {
            watchers.remove(w.name);
            names = java.util.Set.copyOf(watchers.keySet());
        }
        perLogin.computeIfPresent(w.login, (k, n) -> n > 1 ? n - 1 : null);
        count--;
        any = count > 0;
    }

    /** {@code w}'s page asks for its bot's variables: asked of the engine at the next tick no sooner than a second on. */
    public void askVars(Watcher w) {
        w.varsAsked = true;
    }

    /** Whether the bot of {@code name}, folded, is watched by a page of it. */
    boolean watched(String name) {
        return names.contains(name);
    }

    /** Whether the bot of {@code name}, folded, is watched by its owner's list. */
    boolean listed(String name) {
        return listed.contains(name);
    }

    /**
     * Of the watchers of {@code name}, folded: whether any is new to it (each now not), and whether its variables are to
     * be asked of the engine at {@code nanos} ({@code askedAt} the last ask's time, the asks taken where they are).
     */
    synchronized int take(String name, long nanos, long askedAt) {
        int out = 0;
        for (Watcher w : lists.getOrDefault(name, List.of())) {
            if (w.newTo.remove(name)) {
                out |= FRESH;
            }
        }
        List<Watcher> l = watchers.get(name);
        if (l == null) {
            return out;
        }
        boolean due = nanos - askedAt >= VARS_EVERY_NANOS || askedAt == Long.MIN_VALUE;
        for (Watcher w : l) {
            if (w.fresh) {
                w.fresh = false;
                out |= FRESH;
            }
            if (w.varsAsked && due) {
                w.varsAsked = false;
                out |= ASK;
            }
        }
        return out;
    }

    static final int FRESH = 1;
    static final int ASK = 2;

    /** A tick's parts from a game thread, written on the watch's thread; past {@link #QUEUE} dropped, their bots' watchers sent all afresh. */
    void post(List<Part> tick) {
        if (tick.isEmpty()) {
            return;
        }
        if (!queue.offer(tick)) {
            synchronized (this) {
                for (Part p : tick) {
                    for (Watcher w : watchers.getOrDefault(p.name(), List.of())) {
                        w.fresh = true;
                    }
                    for (Watcher w : lists.getOrDefault(p.name(), List.of())) {
                        w.newTo.add(p.name());
                    }
                }
            }
        }
    }

    private synchronized void start() {
        if (writer == null && !closed) {
            writer = Thread.ofVirtual().name("bot-watch").start(this::write);
        }
    }

    private void write() {
        tools.jackson.databind.ObjectMapper mapper = new tools.jackson.databind.ObjectMapper();
        while (!closed) {
            List<Part> tick;
            try {
                tick = queue.take();
            } catch (InterruptedException e) {
                return;
            }
            long t0 = System.nanoTime();
            for (Part p : tick) {
                List<Watcher> to;
                List<Watcher> listing;
                synchronized (this) {
                    to = List.copyOf(watchers.getOrDefault(p.name(), List.of()));
                    listing = List.copyOf(lists.getOrDefault(p.name(), List.of()));
                }
                if (!listing.isEmpty() && (p.status() != null || p.templates() != null)) {
                    String json;
                    try {
                        json = statusJson(p);
                    } catch (RuntimeException e) {
                        log.accept("a listed bot's status not written: " + e);
                        json = null;
                    }
                    if (json != null) {
                        parts.incrementAndGet();
                        bytes.addAndGet((long) json.getBytes(StandardCharsets.UTF_8).length * listing.size());
                        for (Watcher w : listing) {
                            w.viewer.event("botStatus", json);
                        }
                    }
                }
                if (to.isEmpty()) {
                    continue;
                }
                if (p.vars() != null && !object(mapper, p.vars())) {
                    log.accept("world " + p.world() + ": " + p.name() + "'s variables not a JSON object: not sent");
                    p = p.withoutVars();
                }
                String json;
                try {
                    json = json(mapper, p);
                } catch (RuntimeException e) {
                    log.accept("a watched bot's part not written: " + e);
                    continue;
                }
                parts.incrementAndGet();
                bytes.addAndGet((long) json.getBytes(StandardCharsets.UTF_8).length * to.size());
                for (Watcher w : to) {
                    w.viewer.event("bot", json);
                }
            }
            writeNanos.addAndGet(System.nanoTime() - t0);
        }
    }

    /**
     * A part's JSON: {@code {"name", "world", "tick"}}, {@code "full": true} where it holds every kind, and those it
     * holds of {@code "state"} ({@code running}, {@code faulted}, {@code stopped}) with {@code "why"}, {@code "cpu"}
     * ({@code {"turn": "ran" | "satOut" | "late", "taken", "bucket"}}, in the language's units), {@code "lines"} (each
     * {@code {"kind": "game" | "pm" | "pmSent" | "public", "from", "text"}}), {@code "status"} ({@link BotNotes#status}),
     * {@code "log"} ({@code {"whole", "entries"}}, each {@link BotNotes#entry}), {@code "program"} and {@code "templates"}
     * (its program's, {@link BotNotes#templates}), and {@code "vars"} (each variable by {@code file#name}, its value as a
     * template shows it).
     */
    static String json(tools.jackson.databind.ObjectMapper mapper, Part p) {
        Map<String, Object> o = new java.util.LinkedHashMap<>();
        o.put("name", p.name());
        o.put("world", p.world());
        o.put("tick", p.tick());
        if (p.full()) {
            o.put("full", true);
        }
        if (p.state() != 0) {
            o.put("state", switch (p.state()) {
                case EngineFrames.STATE_RUNNING -> "running";
                case EngineFrames.STATE_FAULTED -> "faulted";
                default -> "stopped";
            });
            o.put("why", p.why());
        }
        if (p.turn() != 0) {
            o.put("cpu", Map.of("turn", switch (p.turn()) {
                case EngineFrames.TURN_RAN -> "ran";
                case EngineFrames.TURN_SAT_OUT -> "satOut";
                default -> "late";
            }, "taken", p.taken(), "bucket", p.bucket()));
        }
        if (!p.lines().isEmpty()) {
            List<Map<String, String>> lines = new ArrayList<>(p.lines().size());
            for (String[] l : p.lines()) {
                lines.add(Map.of("kind", l[0], "from", l[1], "text", l[2]));
            }
            o.put("lines", lines);
        }
        String body = mapper.writeValueAsString(o);
        StringBuilder out = new StringBuilder(body.length() + 64).append(body, 0, body.length() - 1);
        notes(out, p);
        if (p.log() != null) {
            out.append(",\"log\":{\"whole\":").append(p.logWhole()).append(",\"entries\":[");
            for (int i = 0; i < p.log().size(); i++) {
                out.append(i > 0 ? "," : "").append(p.log().get(i));
            }
            out.append("]}");
        }
        if (p.vars() != null) {
            // The engine's JSON as it came: an object, which the writer checked.
            out.append(",\"vars\":").append(p.vars());
        }
        return out.append('}').toString();
    }

    /**
     * The notes a list and a page both read of {@code p} onto {@code o}, an object's members so far: its status, its
     * program and its templates, those it holds, each JSON as {@link BotNotes} made it.
     */
    private static void notes(StringBuilder o, Part p) {
        if (p.status() != null) {
            o.append(",\"status\":").append(p.status());
        }
        if (p.templates() != null) {
            BotNotes.quote(o.append(",\"program\":"), p.program());
            o.append(",\"templates\":").append(p.templates());
        }
    }

    /**
     * A part's JSON for a list of bots, a {@code botStatus} event: {@code {"name", "world"}} and those of {@code
     * "status"} ({@link BotNotes#status}, null for none), {@code "program"} and {@code "templates"} it holds.
     */
    static String statusJson(Part p) {
        StringBuilder o = BotNotes.quote(new StringBuilder("{\"name\":"), p.name()).append(",\"world\":").append(p.world());
        notes(o, p);
        return o.append('}').toString();
    }

    private static boolean object(tools.jackson.databind.ObjectMapper mapper, String json) {
        try {
            tools.jackson.databind.JsonNode v = mapper.readTree(json);
            return v != null && v.isObject();
        } catch (RuntimeException e) {
            return false;
        }
    }

    @Override
    public void close() {
        Thread t;
        synchronized (this) {
            closed = true;
            t = writer;
        }
        if (t != null) {
            t.interrupt();
        }
    }
}
