package fastrsc.server.net;

import java.util.ArrayList;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.TreeMap;
import fastrsc.server.persist.HostedMemory;
import java.util.function.Consumer;
import java.util.function.IntSupplier;

/**
 * One world as the hosted engine's links serve it (docs/hosted-engine.md §2): its seats by link, and the frame each link
 * is sent as each tick ends ({@link #tickEnd}), on the game thread. A link's commands come in on its reader's thread, and
 * become the world's own events. Each seat's bot's memory is held here as its engine sends it, its user's on the world
 * too, for its player's saves to write (docs/hosted-engine.md §10). A deliberate deviation (design §2, D-hosted-engine).
 */
public final class EngineWorld {

    /** What the world tells its links. */
    public interface Hooks {
        /** The custom client version a seat logs in as. */
        int clientVersion();

        /** The custom client's limits a seat's login carries ({@code LoginRequest.worldLimits}). */
        byte[] limits();

        /**
         * The player of {@code c} as {@code out} takes it, {@code index, x, y, flags} ({@link EngineFrames#WALKING}); false
         * for a connection with no player in the world.
         */
        boolean self(Connection c, int[] out);

        /**
         * The indices of the NPCs the world hides from the player of {@code c} ({@code ViewUpdater.npcHidden}), as
         * {@link fastrsc.server.protocol.HostedGenerator#HIDDEN_NPCS} has them, into {@code out[0]}, grown as needed; its
         * count. Called for a seat in the world, each tick.
         */
        default int hiddenNpcs(Connection c, int[][] out) {
            return 0;
        }

        /**
         * The player of {@code c}, in the world, has its views checked: from the next tick on, what its view holds into
         * {@code records} ({@link fastrsc.server.protocol.HostedGenerator#VIEW_CHECK}).
         */
        default void checkView(Connection c, EngineFrames.Out records) {}

        /** The bot of {@code c}, in the world, cares about {@code interests} from the next tick on. */
        default void interests(Connection c, int interests) {}

        /**
         * The player of {@code c}, held since its seat was let go of, is taken up by a new OPEN (a reattach): on the game
         * thread, the login state sent again as a reattached bot channel's is; {@code done} told whether the player could
         * be, false for one leaving or gone.
         */
        default void reattach(Connection c, Consumer<Boolean> done) {
            done.accept(false);
        }

        /** The CLOSED code of {@code c}'s close, as its player's logout gave it ({@link EngineFrames#closedCode}); 0 for none. */
        default int closedCode(Connection c) {
            return 0;
        }

        /**
         * The memory of the hosted bot of {@code c}, its player in the world, as kept: to {@code done}, on the game thread,
         * null where it could not be read. None is kept by default.
         */
        default void loadMemory(Connection c, Consumer<HostedMemory.Loaded> done) {
            done.accept(new HostedMemory.Loaded(0, HostedMemory.Kept.EMPTY, HostedMemory.Kept.EMPTY, HostedMemory.User.NONE));
        }

        /** A def's name, by its kind's number as the engine's notes give it ({@link BotNotes}) and its id; null for none. */
        default String defName(int kind, int id) {
            return null;
        }

        /** The world's {@code idle_timer}, in ms: a hosted bot it logs out idle waits a back-off of it. */
        default long idleMs() {
            return 300_000;
        }

        void log(String line);
    }

    /** A link's side of the world: its seats by the engine's numbers, and the controls waiting for the next frame. */
    private static final class Side {
        final TreeMap<Integer, HostedSeat> seats = new TreeMap<>();
        final EngineFrames.Out controls = new EngineFrames.Out();
        int controlCount;
        /** Sent a snapshot of the world since it came, or since it last asked for one: its deltas follow. */
        boolean synced;
        /** The accept ordinals a host took for seats not opened yet, by the engine's numbers (the relabel replay). */
        final Map<Integer, Integer> pinned = new java.util.HashMap<>();
    }

    final int number;
    final int tickMs;
    final Consumer<NetEvent> sink;
    private final IntSupplier ordinals;
    final Hooks hooks;
    private final EngineLinks links;
    private final Map<EngineLink, Side> sides = new LinkedHashMap<>();
    /** The seats let go of with their players in the world ({@link HostedSeat.State#DETACHED}), by the name a reattach finds. */
    private final Map<String, HostedSeat> held = new java.util.HashMap<>();

    /** The most of its seats' kept memory a link is sent a tick: many seats' at once go over several ticks. */
    static final int MEMORY_A_TICK = 4 << 20;
    /** The address of a seat whose user's address is not known: one that names no host. */
    static final String NO_ADDRESS = "0.0.0.0";
    /** The most of a store the world holds, a part as it comes or a log: what an engine sends never comes near it. */
    static final int MOST_HELD = 2 << 20;
    /** Ticks before a memory whose read failed is read again. */
    static final int MEMORY_AGAIN = 16;

    /**
     * A store of a bot's memory as its engine sent it: its base and its log, what it takes against its cap, and how many
     * changes came, against how many were written as of the last save stored. Guarded by the world.
     */
    static final class Held {
        byte[] base = new byte[0];
        final java.io.ByteArrayOutputStream log = new java.io.ByteArrayOutputStream();
        long kept;
        long changes;
        long written;

        void load(HostedMemory.Kept k) {
            base = k.base();
            log.reset();
            log.writeBytes(k.log());
            kept = k.kept();
        }

        HostedMemory.Kept kept() {
            return new HostedMemory.Kept(base, log.toByteArray(), kept);
        }
    }

    /** The users' memory beside their bots', the hub's ({@link HostedUsers}). */
    private final HostedUsers users;
    /** Closed: its seats hold nothing of the hub's from now on. Guarded by the world. */
    private boolean closed;

    /** What a save took ({@link #take}), until it is stored. */
    private record Taken(String name, Held bot, long botChanges, Held world, long worldChanges, long userId, long userVersion) {}

    /**
     * The seats that ended with changes of their bot's memory no save stored, by name, until one is: a final save of each
     * is to come. Guarded by the world.
     */
    private final Map<String, HostedSeat> unsaved = new java.util.HashMap<>();

    /** The saves taken and not yet stored, the oldest dropped past a bound: one that failed is taken again. */
    private final Map<HostedMemory.Saved, Taken> taken = new java.util.LinkedHashMap<>(16, 0.75f, false) {
        @Override
        protected boolean removeEldestEntry(Map.Entry<HostedMemory.Saved, Taken> e) {
            return size() > 4096;
        }
    };

    /**
     * A watched seat's bot ({@link BotWatch}): whether its engine was told, what of it came since its last part, and when
     * its variables were last asked for. Guarded by the world.
     */
    private static final class Watched {
        final String name;
        /** The watch its engine was told of ({@link EngineFrames#WATCH}'s code). */
        int told;
        int state;
        String why = "";
        boolean stateNew;
        int turn;
        long taken;
        long bucket;
        String vars;
        String[][] heard;
        long varsAt = Long.MIN_VALUE;
        /** Its status, as last told, null for not yet; whether it changed since the last part. */
        String status;
        boolean statusNew;
        /** Its log's last entries, as its engine keeps them, and those since the last part; whether those are the whole. */
        final java.util.ArrayDeque<String> ring = new java.util.ArrayDeque<>();
        List<String> log;
        boolean logWhole;
        /** The program whose templates went with its last part that held them. */
        String program;

        Watched(String name) {
            this.name = name;
        }
    }

    /** The seats watched, by seat. */
    private final Map<HostedSeat, Watched> watched = new java.util.IdentityHashMap<>();
    /** The last state each seat's bot was in ({@link EngineFrames#STATUS}), which a watcher new to it is sent. */
    private final Map<HostedSeat, Integer> states = new java.util.IdentityHashMap<>();
    /** Each open seat's character name as the watch keys it ({@link BotWatch#fold}), folded once. */
    private final Map<HostedSeat, String> folded = new java.util.IdentityHashMap<>();

    EngineWorld(EngineLinks links, int number, int tickMs, Consumer<NetEvent> sink, IntSupplier ordinals, Hooks hooks) {
        this.links = links;
        this.users = links.users();
        this.number = number;
        this.tickMs = tickMs;
        this.sink = sink;
        this.ordinals = ordinals;
        this.hooks = hooks;
    }

    public int number() {
        return number;
    }

    /** A def's name as the world's defs have it ({@link Hooks#defName}). */
    String defName(int kind, int id) {
        return hooks.defName(kind, id);
    }

    /** The links this world serves, for the host's fences. */
    public synchronized List<EngineLink> links() {
        return new ArrayList<>(sides.keySet());
    }

    synchronized void serve(EngineLink l) {
        sides.putIfAbsent(l, new Side());
    }

    /** Whether any link is served: the world's feed is then wanted for its WORLD sections. */
    public synchronized boolean served() {
        return !sides.isEmpty();
    }

    /** Whether a link waits for a snapshot of the world: the next sample is to be a full one. */
    public synchronized boolean wantsSnapshot() {
        for (Side s : sides.values()) {
            if (!s.synced) {
                return true;
            }
        }
        return false;
    }

    /** Whether a seat's bot cares about chat ({@link fastrsc.server.protocol.HostedGenerator#CHAT}): the WORLD sections carry it. */
    public synchronized boolean wantsChat() {
        for (Side side : sides.values()) {
            for (HostedSeat s : side.seats.values()) {
                if (!s.gone && (s.interests & fastrsc.server.protocol.HostedGenerator.CHAT) != 0) {
                    return true;
                }
            }
        }
        return false;
    }

    /** The engine of {@code l} checks the views of seat {@code seat}; none open is nothing. */
    synchronized void checkViews(EngineLink l, int seat) {
        HostedSeat s = sides.get(l).seats.get(seat);
        if (s != null && !s.gone) {
            s.checkViews = true;
        }
    }

    /** The bot of seat {@code seat} of {@code l} cares about {@code interests} from the next tick on; none open is nothing. */
    synchronized void interests(EngineLink l, int seat, int interests) {
        HostedSeat s = sides.get(l).seats.get(seat);
        if (s != null && !s.gone) {
            s.interests = interests;
        }
    }

    /**
     * What became of bot {@code bot} the world asked for, on seat {@code seat} of {@code l} (0 for none opened): handed
     * to the hub's statuses, and to the seat's watchers.
     */
    void status(EngineLink l, int seat, EngineLinks.Status status, byte[] last) {
        synchronized (this) {
            HostedSeat s = sides.get(l).seats.get(seat);
            if (s != null) {
                states.put(s, status.state());
                Watched w = watched.get(s);
                if (w != null) {
                    w.state = status.state();
                    w.why = status.reason();
                    w.stateNew = true;
                }
            }
        }
        links.status(status, last, this::defName);
    }

    /** The turn of the watched seat {@code seat}'s bot this tick, for its next part; one not watched is nothing. */
    synchronized void cpu(EngineLink l, int seat, int turn, long taken, long bucket) {
        HostedSeat s = sides.get(l).seats.get(seat);
        Watched w = s == null ? null : watched.get(s);
        if (w != null) {
            w.turn = turn;
            w.taken = taken;
            w.bucket = bucket;
        }
    }

    /**
     * The players' chat the watched seat {@code seat}'s bot was shown this tick, each {@code {"public", from, text}}, for
     * its next part; one not watched is nothing.
     */
    synchronized void heard(EngineLink l, int seat, String[][] lines) {
        HostedSeat s = sides.get(l).seats.get(seat);
        Watched w = s == null ? null : watched.get(s);
        if (w != null) {
            w.heard = lines;
        }
    }

    /**
     * The notes of the watched seat {@code seat}'s bot ({@link BotNotes}): its status where it came (null where not), and
     * its log's entries, {@code whole} for its ring entire, for its next part; one not watched is nothing.
     */
    synchronized void notes(EngineLink l, int seat, String status, boolean whole, List<String> log) {
        HostedSeat s = sides.get(l).seats.get(seat);
        Watched w = s == null ? null : watched.get(s);
        if (w == null) {
            return;
        }
        if (status != null) {
            w.status = status;
            w.statusNew = true;
        }
        if (whole) {
            w.ring.clear();
            w.log = new ArrayList<>(log);
            w.logWhole = true;
        } else if (!log.isEmpty()) {
            if (w.log == null) {
                w.log = new ArrayList<>();
            }
            w.log.addAll(log);
        }
        for (String e : log) {
            w.ring.addLast(e);
            if (w.ring.size() > LOG_ENTRIES) {
                w.ring.removeFirst();
            }
        }
    }

    /** The log entries a bot's engine keeps (bot_lang's api.rs {@code LOG_ENTRIES}). */
    static final int LOG_ENTRIES = 50;

    /**
     * The variables of seat {@code seat}'s bot, a JSON object, for its next part; one not watched is nothing. The watch's
     * writer reads it ({@link BotWatch}), off the game thread.
     */
    void vars(EngineLink l, int seat, String json) {
        synchronized (this) {
            HostedSeat s = sides.get(l).seats.get(seat);
            Watched w = s == null ? null : watched.get(s);
            if (w != null) {
                w.vars = json;
            }
        }
    }

    /**
     * Each seat's watch brought up to date as the tick ends, under the world: the engine told of a seat watched or no more
     * ({@link EngineFrames#WATCH}), its variables asked for ({@link EngineFrames#ASK_VARS}), and each watched seat's part
     * taken onto {@code parts}, the lines from its records as the tick left them.
     */
    private void watch(Side side, HostedSeat s, int tick, long nanos, BotWatch bots, List<BotWatch.Part> parts) {
        Watched w = watched.get(s);
        String name = s.name == null || s.gone || s.state != HostedSeat.State.OPEN ? null
                : folded.computeIfAbsent(s, k -> BotWatch.fold(k.name));
        boolean page = name != null && bots.watched(name);
        boolean list = name != null && bots.listed(name);
        if (!page && !list) {
            if (w != null) {
                watched.remove(s);
                if (!s.gone && w.told != 0) {
                    control(side, EngineFrames.WATCH, s.id, 0);
                }
            }
            return;
        }
        if (w == null) {
            w = new Watched(name);
            Integer state = states.get(s);
            if (state != null) {
                w.state = state;
                w.stateNew = true;
            }
            watched.put(s, w);
        }
        int code = (page ? EngineFrames.WATCH_PAGE : 0) | (list ? EngineFrames.WATCH_LIST : 0);
        if (w.told != code) {
            control(side, EngineFrames.WATCH, s.id, code);
            w.told = code;
        }
        int taken = bots.take(name, nanos, w.varsAt);
        if ((taken & BotWatch.ASK) != 0) {
            control(side, EngineFrames.ASK_VARS, s.id, 0);
            w.varsAt = nanos;
        }
        boolean full = (taken & BotWatch.FRESH) != 0;
        List<String[]> lines = lines(s.records, w.heard);
        boolean noted = w.statusNew || w.log != null;
        if (full || w.stateNew || w.turn != 0 || !lines.isEmpty() || w.vars != null || noted) {
            boolean state = full || w.stateNew;
            String status = full || w.statusNew ? w.status : null;
            List<String> log = full ? new ArrayList<>(w.ring) : w.log;
            String program = null;
            String templates = null;
            if (full || noted) {
                Map.Entry<String, String> p = links.program(number, name);
                if (p != null && (full || !p.getKey().equals(w.program))) {
                    program = p.getKey();
                    templates = p.getValue();
                    w.program = program;
                }
            }
            parts.add(new BotWatch.Part(name, number, tick, full, state ? w.state : 0, state ? w.why : "", w.turn, w.taken,
                    w.bucket, lines, w.vars, status, full || w.logWhole, log, program, templates));
        }
        w.statusNew = false;
        w.log = null;
        w.logWhole = false;
        w.stateNew = false;
        w.turn = 0;
        w.vars = null;
        w.heard = null;
    }

    /**
     * The lines of {@code records} the player was sent, messages, private messages and its own sent, then the players'
     * chat its engine says it was shown ({@code heard}, null for none): at most {@link BotWatch#LINES_A_TICK}.
     */
    static List<String[]> lines(EngineFrames.Out records, String[][] heard) {
        List<String[]> out = null;
        EngineFrames.In in = new EngineFrames.In(records.array(), 0, records.size());
        while (in.left() >= 3) {
            int size = in.u16();
            int kind = in.u8();
            if (size < 3 || size - 3 > in.left()) {
                break;
            }
            if (kind != fastrsc.server.protocol.HostedGenerator.MESSAGE && kind != fastrsc.server.protocol.HostedGenerator.PRIVATE_MESSAGE
                    && kind != fastrsc.server.protocol.HostedGenerator.PRIVATE_MESSAGE_SENT) {
                in.skip(size - 3);
                continue;
            }
            EngineFrames.In r = new EngineFrames.In(in.bytes(size - 3));
            if (out == null) {
                out = new ArrayList<>();
            }
            if (out.size() >= BotWatch.LINES_A_TICK) {
                continue;
            }
            out.add(switch (kind) {
                case fastrsc.server.protocol.HostedGenerator.MESSAGE -> {
                    r.u32();
                    r.u8();
                    r.u8();
                    String text = r.str();
                    yield new String[] {"game", r.str(), cut(text)};
                }
                case fastrsc.server.protocol.HostedGenerator.PRIVATE_MESSAGE -> {
                    String from = r.str();
                    r.str();
                    r.u32();
                    yield new String[] {"pm", from, cut(r.str())};
                }
                default -> {
                    String to = r.str();
                    yield new String[] {"pmSent", to, cut(r.str())};
                }
            });
        }
        if (heard != null) {
            if (out == null) {
                out = new ArrayList<>();
            }
            for (int i = 0; i < heard.length && out.size() < BotWatch.LINES_A_TICK; i++) {
                out.add(new String[] {heard[i][0], heard[i][1], cut(heard[i][2])});
            }
        }
        return out == null ? List.of() : out;
    }

    private static String cut(String s) {
        return s.length() <= BotWatch.LINE_MOST ? s : s.substring(0, BotWatch.LINE_MOST);
    }

    /** The engine of {@code l} lost its mirror of the world: its deltas stop until the next snapshot. */
    synchronized void snapshot(EngineLink l) {
        Side side = sides.get(l);
        if (side != null) {
            side.synced = false;
        }
    }

    /**
     * Logs {@code username} in on seat {@code seat} of {@code l}, its password {@code token}, as a bot channel's login is
     * made: the world sees a connection accepted and its one login packet.
     */
    void open(EngineLink l, int seat, String username, String token, String address, int interests) {
        HostedSeat s;
        boolean reattach;
        String name = BotTransport.sanitize(username);
        byte[] digest = fastrsc.server.login.SessionTokens.digest(token);
        // A seat is its user's: it logs in from the address its OPEN names, else from the one the website recorded of the
        // user's request that started or assigned its bot, else from 0.0.0.0, an address that names no host, which no IP
        // sanction holds and no per-address count shares with anyone. A deliberate deviation (design §2, D-hosted-engine).
        String from = !address.isEmpty() ? address : links.seatAddress(number, token);
        synchronized (this) {
            Side side = sides.get(l);
            HostedSeat was = side.seats.get(seat);
            if (was != null && !was.gone) {
                throw new EngineFrames.Malformed("seat " + seat + " of world " + number + " is open");
            }
            if (was != null) {
                // Its number taken again before the frame that ends it: what it was written last goes now.
                side.seats.remove(seat);
            }
            HostedSeat h = held.get(name);
            reattach = h != null && !h.told && java.security.MessageDigest.isEqual(digest, h.token);
            if (reattach) {
                // The player of a seat let go of, by the same token: taken up, with no login and no second session.
                held.remove(name);
                h.reattaching(l, seat, interests);
                s = h;
            } else {
                Integer pin = side.pinned.remove(seat);
                // The relabel replay's seat stands for a socket recorded from loopback.
                String host = !from.isEmpty() ? from : pin != null ? "127.0.0.1" : NO_ADDRESS;
                s = new HostedSeat(this, l, seat, pin != null ? pin : ordinals.getAsInt(), host);
                s.interests = interests;
                s.name = name;
                s.token = digest;
            }
            side.seats.put(seat, s);
        }
        if (reattach) {
            HostedSeat taken = s;
            hooks.reattach(s, ok -> reattached(l, seat, taken, ok));
            return;
        }
        byte[] frame = seatLogin(username, token);
        sink.accept(new NetEvent.Accepted(s));
        byte[] payload = java.util.Arrays.copyOfRange(frame, 3, frame.length);
        sink.accept(new NetEvent.Read(s, new Frame(frame[2] & 0xFF, payload, frame.length, false, payload.length, null, false)));
    }

    /** The login packet a seat's OPEN of {@code username} with {@code token} makes, framed as the custom client frames it. */
    public byte[] seatLogin(String username, String token) {
        return BotTransport.loginFrame(hooks.clientVersion(), username, token, 0, hooks.limits());
    }

    /** The engine's close of seat {@code seat} of {@code l}, as a client closes its socket; none open is nothing. */
    void close(EngineLink l, int seat) {
        HostedSeat s;
        synchronized (this) {
            s = sides.get(l).seats.get(seat);
            if (s == null || s.gone) {
                return;
            }
            ended(s);
            if (!tell(s)) {
                return;
            }
        }
        sink.accept(new NetEvent.Closed(s));
    }

    /**
     * The engine lets seat {@code seat} of {@code l} go ({@link EngineFrames#DETACH}): one open stands as a lost
     * connection, held for a reattach until its player leaves; one still logging in ends as a lost connection. None open
     * is nothing.
     */
    void detach(EngineLink l, int seat) {
        HostedSeat s;
        synchronized (this) {
            Side side = sides.get(l);
            s = side.seats.get(seat);
            if (s == null || s.gone) {
                return;
            }
            side.seats.remove(seat);
            if (!let(s)) {
                return;
            }
        }
        sink.accept(new NetEvent.Closed(s));
    }

    /**
     * {@code s} let go of by its link: open or taking up a player, it is held, silent, for a reattach; still logging in,
     * it ends, and true where the world is then to hear of its close.
     */
    private boolean let(HostedSeat s) {
        s.link = null;
        s.records.reset();
        s.memoryOut.clear();
        java.util.Arrays.fill(s.parts, null);
        if (s.state == HostedSeat.State.OPEN || s.state == HostedSeat.State.REATTACHING) {
            s.state = HostedSeat.State.DETACHED;
            if (s.name != null) {
                held.put(s.name, s);
            }
            return false;
        }
        if (s.state == HostedSeat.State.LOGIN) {
            // A login no one will hear the answer to ends as a lost connection.
            ended(s);
            return tell(s);
        }
        return false;
    }

    /**
     * The world's answer to the reattach of {@code s} as seat {@code seat} of {@code l}: OPENED with its login's own
     * answer; or REFUSED as already logged in (4), the seat then ending as a lost connection. Nothing where the seat
     * has moved on since. Game thread.
     */
    private void reattached(EngineLink l, int seat, HostedSeat s, boolean ok) {
        synchronized (this) {
            Side side = sides.get(l);
            if (side == null || s.link != l || s.id != seat || s.state != HostedSeat.State.REATTACHING) {
                return;
            }
            if (ok) {
                s.state = HostedSeat.State.OPEN;
                control(side, EngineFrames.OPENED, seat, s.answer);
                if (s.memory == HostedSeat.Memory.HELD) {
                    send(s);
                }
                hooks.log("the hosted engine's " + l + " reattached " + s + " as seat " + seat);
                return;
            }
            ended(s);
            control(side, EngineFrames.REFUSED, seat, 4);
            if (!tell(s)) {
                return;
            }
        }
        sink.accept(new NetEvent.Closed(s));
    }

    /**
     * Part {@code part} of store {@code store} of the memory of the bot of seat {@code seat} of {@code l}, its last chunk
     * or not ({@link EngineFrames#MEMORY}), with what the store takes once the part stands, {@code kept}: held once its last
     * chunk came. None open is nothing.
     */
    synchronized void memory(EngineLink l, int seat, int store, int part, boolean last, long kept, byte[] bytes) {
        HostedSeat s = sides.get(l).seats.get(seat);
        if (s == null || s.state != HostedSeat.State.OPEN) {
            return;
        }
        if (s.memory != HostedSeat.Memory.HELD) {
            throw new EngineFrames.Malformed("the memory of seat " + seat + " before the world sent it its own");
        }
        if (store > EngineFrames.STORE_USER || part > EngineFrames.PART_LOG
                || store == EngineFrames.STORE_USER && part != EngineFrames.PART_BASE) {
            throw new EngineFrames.Malformed("a memory's store " + store + " part " + part);
        }
        int k = store * 2 + part;
        java.io.ByteArrayOutputStream p = s.parts[k] != null ? s.parts[k] : (s.parts[k] = new java.io.ByteArrayOutputStream());
        if (p.size() + bytes.length > MOST_HELD) {
            throw new EngineFrames.Malformed("a memory's part past " + MOST_HELD + " bytes");
        }
        p.writeBytes(bytes);
        if (!last) {
            return;
        }
        byte[] got = p.toByteArray();
        s.parts[k] = null;
        if (store == EngineFrames.STORE_USER) {
            users.sent(s.userId, user(got, kept));
            return;
        }
        // Under the hub's lock: whether a user's world store is all written is read on its other worlds' threads.
        synchronized (users) {
            Held h = store == EngineFrames.STORE_BOT ? s.bot : users.world(s.userId, number);
            if (part == EngineFrames.PART_BASE) {
                h.base = got;
                h.log.reset();
            } else {
                if (h.log.size() + got.length > MOST_HELD) {
                    throw new EngineFrames.Malformed("a memory's log past " + MOST_HELD + " bytes");
                }
                h.log.writeBytes(got);
            }
            h.kept = kept;
            h.changes++;
        }
    }

    /**
     * {@code m}, the memory of the bot of {@code s} as kept, read: held, its user's too where the hub holds none of it,
     * and sent to its engine where it is open; null, read again later. Game thread.
     */
    private synchronized void loaded(HostedSeat s, HostedMemory.Loaded m, int tick) {
        long mark = s.reading;
        s.reading = 0;
        try {
            hold(s, m, tick, mark);
        } finally {
            // After the hold: a user this read may have found stale is freed only once it is back.
            if (mark != 0) {
                users.back(mark);
            }
        }
    }

    private void hold(HostedSeat s, HostedMemory.Loaded m, int tick, long mark) {
        if (s.gone || closed || s.memory != HostedSeat.Memory.ASKED) {
            return;
        }
        // A read that may have run before an edit of the user's rows committed is read again (docs/hosted-engine.md §10.1).
        if (m == null || users.stale(m.userId(), mark)) {
            s.memory = HostedSeat.Memory.WANTED;
            s.memoryAgainAt = tick + MEMORY_AGAIN;
            return;
        }
        s.userId = m.userId();
        s.bot.load(m.bot());
        users.seated(m, number);
        s.memory = HostedSeat.Memory.HELD;
        if (s.state == HostedSeat.State.OPEN && s.link != null) {
            send(s);
        }
    }

    /** Who holds a store of kept memory on a world ({@link #holder}), to whom an edit of it goes. */
    sealed interface Owner permits Fleet, Copy, Settling {}

    /** A seat's fleet, on its link: the engine changes the store live. */
    record Fleet(EngineLink link, int seat, int world) implements Owner {}

    /**
     * A seat let go of ({@link HostedSeat.State#DETACHED}) holds the store in this world, which its next save writes: the
     * seat's bot's ({@code store} {@link EngineFrames#STORE_BOT}), its user's on this world, or its user's.
     */
    record Copy(EngineWorld world, HostedSeat seat, int store) implements Owner {}

    /** The store is passing from one owner to another: a seat logging in, or a save of it being stored. */
    enum Settling implements Owner {
        WAIT
    }

    /** What a {@link Copy} holds: its base and log (the user's: their row, its version first), and the mark it is at. */
    record Snapshot(byte[] base, byte[] log, long mark) {}

    /**
     * Who holds store {@code store} of user {@code userId} on this world, its world {@code world}'s or character {@code
     * character}'s: an open seat whose memory is held; else a seat of it let go of; {@link Settling#WAIT} where a seat of
     * the character is yet to hold it or a save of its bot's memory is yet to be stored; null where nothing of it is here.
     */
    synchronized Owner holder(int store, long userId, int world, String character) {
        String name = store == EngineFrames.STORE_BOT ? BotTransport.sanitize(character) : null;
        if (store == EngineFrames.STORE_WORLD && world != number) {
            return null;
        }
        boolean settling = false;
        for (Side side : sides.values()) {
            for (HostedSeat s : side.seats.values()) {
                if (s.gone) {
                    continue;
                }
                boolean mine = name != null ? name.equals(s.name) : s.memory == HostedSeat.Memory.HELD && s.userId == userId;
                if (!mine) {
                    continue;
                }
                if (s.state == HostedSeat.State.OPEN && s.memory == HostedSeat.Memory.HELD && s.link != null) {
                    return new Fleet(s.link, s.id, number);
                }
                settling |= name != null;
            }
        }
        for (HostedSeat d : held.values()) {
            if (name != null ? name.equals(d.name) : d.userId == userId && d.memory == HostedSeat.Memory.HELD) {
                if (d.memory != HostedSeat.Memory.HELD) {
                    return Settling.WAIT;
                }
                return new Copy(this, d, store);
            }
        }
        if (name != null) {
            HostedSeat ended = unsaved.get(name);
            if (ended != null && ended.bot.changes > ended.bot.written) {
                settling = true;
            }
            settling |= taken.values().stream().anyMatch(t -> name.equals(t.name()));
        }
        return settling ? Settling.WAIT : null;
    }

    /** What {@code c} holds now; null where its seat no longer stands let go of. */
    synchronized Snapshot snapshot(Copy c) {
        if (!stands(c)) {
            return null;
        }
        synchronized (users) {
            return switch (c.store()) {
                case EngineFrames.STORE_BOT -> new Snapshot(c.seat().bot.base, c.seat().bot.log.toByteArray(), c.seat().bot.changes);
                case EngineFrames.STORE_WORLD -> {
                    Held w = users.world(c.seat().userId, number);
                    yield w == null ? null : new Snapshot(w.base, w.log.toByteArray(), w.changes);
                }
                default -> {
                    HostedMemory.User u = users.of(c.seat().userId);
                    yield new Snapshot(userRow(u), new byte[0], u.version());
                }
            };
        }
    }

    /**
     * An edit's result, {@code bytes} of {@code part} ({@link EngineFrames#PART_BASE}, {@link EngineFrames#PART_LOG},
     * {@link EngineFrames#MEMORY_LIVE}), put in {@code c} where it still stands as it did at {@code mark}, as a change its
     * engine sent: written with the seat's next save. Whether it was; a user's memory the engine changed live is taken
     * where it is past what {@code c} holds, and it is done either way.
     */
    synchronized boolean edited(Copy c, long mark, int part, long kept, byte[] bytes) {
        if (!stands(c)) {
            return part == EngineFrames.MEMORY_LIVE;
        }
        synchronized (users) {
            if (c.store() == EngineFrames.STORE_USER) {
                return users.edited(c.seat().userId, mark, user(bytes, kept), part == EngineFrames.MEMORY_LIVE);
            }
            Held h = c.store() == EngineFrames.STORE_BOT ? c.seat().bot : users.world(c.seat().userId, number);
            if (h == null || h.changes != mark) {
                return false;
            }
            if (part == EngineFrames.PART_LOG) {
                h.log.writeBytes(bytes);
            } else {
                h.base = bytes;
                h.log.reset();
            }
            h.kept = kept;
            h.changes++;
            return true;
        }
    }

    /** A user's memory as the engine takes it: its version, then its bytes; none for none kept. */
    static byte[] userRow(HostedMemory.User u) {
        return u.version() == 0 ? new byte[0]
                : java.nio.ByteBuffer.allocate(8 + u.bytes().length).putLong(u.version()).put(u.bytes()).array();
    }

    /**
     * {@link #userRow}'s bytes read back, with what the engine counts it takes, {@code kept}; {@link EngineFrames.Malformed}
     * for fewer than its version.
     */
    static HostedMemory.User user(byte[] row, long kept) {
        if (row.length < 8) {
            throw new EngineFrames.Malformed("a user's memory of " + row.length + " bytes");
        }
        return new HostedMemory.User(java.nio.ByteBuffer.wrap(row).getLong(), java.util.Arrays.copyOfRange(row, 8, row.length), kept);
    }

    private boolean stands(Copy c) {
        HostedSeat s = c.seat();
        return c.world() == this && s.state == HostedSeat.State.DETACHED && s.memory == HostedSeat.Memory.HELD
                && held.get(s.name) == s;
    }

    /** The memory held for {@code s}'s bot, as MEMORY records to its engine: its own, its user's, then the END. */
    private void send(HostedSeat s) {
        s.memoryOut.clear();
        byte[] worldBase;
        byte[] worldLog;
        HostedMemory.User mine;
        synchronized (users) {
            Held world = users.world(s.userId, number);
            worldBase = world.base;
            worldLog = world.log.toByteArray();
            mine = users.of(s.userId);
        }
        memoryRecords(s.memoryOut, EngineFrames.STORE_BOT, EngineFrames.PART_BASE, s.bot.base);
        memoryRecords(s.memoryOut, EngineFrames.STORE_BOT, EngineFrames.PART_LOG, s.bot.log.toByteArray());
        memoryRecords(s.memoryOut, EngineFrames.STORE_WORLD, EngineFrames.PART_BASE, worldBase);
        memoryRecords(s.memoryOut, EngineFrames.STORE_WORLD, EngineFrames.PART_LOG, worldLog);
        memoryRecords(s.memoryOut, EngineFrames.STORE_USER, EngineFrames.PART_BASE, userRow(mine));
        memoryRecords(s.memoryOut, EngineFrames.STORE_END, EngineFrames.PART_BASE, new byte[0]);
    }

    /** {@code bytes}, part {@code part} of store {@code store}, as MEMORY records, a chunk each, onto {@code out}. */
    static void memoryRecords(java.util.Collection<byte[]> out, int store, int part, byte[] bytes) {
        int at = 0;
        do {
            int n = Math.min(EngineFrames.MEMORY_CHUNK, bytes.length - at);
            EngineFrames.Out r = new EngineFrames.Out(6 + n);
            r.u16(6 + n).u8(fastrsc.server.protocol.HostedGenerator.MEMORY).u8(store).u8(part).u8(at + n == bytes.length ? 1 : 0);
            r.bytes(bytes, at, n);
            out.add(r.toByteArray());
            at += n;
        } while (at < bytes.length);
    }

    /** The SAVE record of a save of {@code kind}, onto {@code out}. */
    static void saveRecord(EngineFrames.Out out, int kind) {
        out.u16(4).u8(fastrsc.server.protocol.HostedGenerator.SAVE).u8(kind);
    }

    /**
     * A save of the player of {@code s} is taken, of {@code kind}: a SAVE record to its engine where it is open, and what
     * of its memory changed since last written, null for nothing ({@link HostedMemory.Source#take}). A durable save takes
     * none: the memory goes with the periodic and final saves alone, whose spread bounds its writes whatever a script
     * makes durable saves of (docs/hosted-engine.md §10).
     */
    synchronized HostedMemory.Saved take(HostedSeat s, int kind) {
        if (s.link != null && s.state == HostedSeat.State.OPEN) {
            saveRecord(s.records, kind);
        }
        if (s.memory != HostedSeat.Memory.HELD || kind == HostedMemory.DURABLE) {
            return null;
        }
        HostedMemory.Kept bot = s.bot.changes > s.bot.written ? s.bot.kept() : null;
        Held w;
        HostedMemory.Kept world;
        long worldChanges;
        HostedMemory.User user;
        // A seat ended may take after its user was freed, all of it written: nothing of theirs to take then.
        synchronized (users) {
            w = users.world(s.userId, number);
            worldChanges = w == null ? 0 : w.changes;
            world = w != null && w.changes > w.written ? w.kept() : null;
            user = users.unwritten(s.userId);
        }
        HostedMemory.Saved saved = new HostedMemory.Saved(s.userId, number, bot, world, user);
        if (saved.isEmpty()) {
            return null;
        }
        taken.put(saved, new Taken(s.name, s.bot, s.bot.changes, w, worldChanges, s.userId, user == null ? 0 : user.version()));
        return saved;
    }

    /** {@code saved}, which {@link #take} gave, is committed: what it holds is written. */
    synchronized void stored(HostedMemory.Saved saved) {
        Taken t = taken.remove(saved);
        if (t == null) {
            return;
        }
        t.bot.written = Math.max(t.bot.written, t.botChanges);
        unsaved.values().removeIf(e -> e.bot.changes <= e.bot.written);
        users.written(t.userId(), t.userVersion(), t.world(), t.worldChanges());
    }

    /** The engine's command {@code kind} with {@code body} for seat {@code seat} of {@code l}; none open is nothing. */
    void command(EngineLink l, int seat, int kind, byte[] body) {
        HostedSeat s;
        synchronized (this) {
            s = sides.get(l).seats.get(seat);
            if (s == null || s.state != HostedSeat.State.OPEN) {
                return;
            }
        }
        s.command(kind, body);
    }

    /**
     * Takes the next accept ordinal now for seat {@code seat} of {@code l}: a replay that plays a recorded connection as a
     * seat (the relabel replay) takes it where the connection was accepted, so every later connection keeps its own. Its
     * OPEN gets it; or, where {@code socketLogin}, the seat is accepted now, as the socket was, and logs in with the
     * socket's own login packet ({@link #relabelled}) instead of an OPEN. Needs the test capability (the host's).
     */
    public int pin(EngineLink l, int seat, boolean socketLogin) {
        HostedSeat s;
        synchronized (this) {
            Side side = sides.get(l);
            if (side == null) {
                throw new IllegalStateException("the link is not served world " + number);
            }
            HostedSeat was = side.seats.get(seat);
            if (was != null && !was.gone || side.pinned.containsKey(seat)) {
                throw new IllegalStateException("seat " + seat + " of world " + number + " is taken");
            }
            int ordinal = ordinals.getAsInt();
            if (!socketLogin) {
                side.pinned.put(seat, ordinal);
                return ordinal;
            }
            s = new HostedSeat(this, l, seat, ordinal, "127.0.0.1", true);
            side.seats.put(seat, s);
        }
        sink.accept(new NetEvent.Accepted(s));
        return s.ordinal();
    }

    /**
     * A recorded custom client's packet for seat {@code seat} of {@code l}, read when it is handled (the relabel replay,
     * {@link Frame#relabel}); false where the seat has no player in the world to take it, which drops it, as a command.
     */
    public boolean relabelled(EngineLink l, int seat, int opcode, byte[] payload) {
        HostedSeat s;
        synchronized (this) {
            Side side = sides.get(l);
            s = side == null ? null : side.seats.get(seat);
            if (s == null || s.state != HostedSeat.State.OPEN && !(s.socketLogin && s.state == HostedSeat.State.LOGIN)) {
                return false;
            }
        }
        return s.relabelled(opcode, payload);
    }

    /** {@code l} is gone: its seats stay as silent connections, their players held to the activity time-out. */
    void lost(EngineLink l) {
        List<HostedSeat> unanswered = new ArrayList<>();
        synchronized (this) {
            Side side = sides.remove(l);
            if (side == null) {
                return;
            }
            for (HostedSeat s : side.seats.values()) {
                if (!s.gone && let(s)) {
                    unanswered.add(s);
                }
            }
        }
        for (HostedSeat s : unanswered) {
            sink.accept(new NetEvent.Closed(s));
        }
    }

    /**
     * What the world wrote to {@code s}: in its login, the first byte is the answer, a success from 0x40 on (as the custom
     * client's from 205, {@code BotChannel}); after it, records for its engine.
     */
    synchronized void written(HostedSeat s, byte[] b, int off, int len) {
        if (s.link == null || s.state == HostedSeat.State.ENDED || s.state == HostedSeat.State.DETACHED) {
            return;
        }
        Side side = sides.get(s.link);
        if (s.state == HostedSeat.State.LOGIN) {
            if (s.socketLogin && len != 1) {
                // Its session id, which a socket is sent before its login's one-byte answer: the engine has no use for it.
                return;
            }
            int code = b[off] & 0xFF;
            off++;
            len--;
            if ((code & 0x40) != 0) {
                s.state = HostedSeat.State.OPEN;
                s.answer = code;
                control(side, EngineFrames.OPENED, s.id, code);
            } else {
                ended(s);
                control(side, EngineFrames.REFUSED, s.id, code);
                return;
            }
        }
        if (len > 0) {
            s.records.bytes(b, off, len);
        }
    }

    /**
     * The world closes {@code s}: its engine is told, unless the seat had ended already; true the first time the world is
     * to hear of the close.
     */
    boolean closed(HostedSeat s) {
        int code = s.closingFor != 0 ? s.closingFor : hooks.closedCode(s);
        synchronized (this) {
            return closed(s, code);
        }
    }

    private boolean closed(HostedSeat s, int code) {
        if (s.link != null && (s.state == HostedSeat.State.OPEN || s.state == HostedSeat.State.LOGIN
                || s.state == HostedSeat.State.REATTACHING)) {
            control(sides.get(s.link), EngineFrames.CLOSED, s.id, code);
        }
        if (s.name != null) {
            held.remove(s.name, s);
        }
        ended(s);
        return tell(s);
    }

    /** {@code s} ends ({@link #release}). */
    private void ended(HostedSeat s) {
        s.state = HostedSeat.State.ENDED;
        s.gone = true;
        if (s.name != null && s.memory == HostedSeat.Memory.HELD && s.bot.changes > s.bot.written) {
            unsaved.put(s.name, s);
        }
        release(s);
    }

    /** {@code s}'s read let go of, and its user's memory no longer held for it. */
    private void release(HostedSeat s) {
        if (s.reading != 0) {
            users.back(s.reading);
            s.reading = 0;
        }
        if (s.memory == HostedSeat.Memory.HELD && !s.unseated) {
            s.unseated = true;
            users.unseated(s.userId);
        }
    }

    /** Whether the world is yet to hear that {@code s} closed; it has from now on. */
    private static boolean tell(HostedSeat s) {
        if (s.told) {
            return false;
        }
        s.told = true;
        return true;
    }

    private int[][] hiddenNow = {new int[8]};

    /** The seat's {@link fastrsc.server.protocol.HostedGenerator#HIDDEN_NPCS} record, when the set changed. */
    private void hidden(HostedSeat s) {
        int n = hooks.hiddenNpcs(s, hiddenNow);
        int[] now = hiddenNow[0];
        if (java.util.Arrays.equals(now, 0, n, s.hidden, 0, s.hidden.length)) {
            return;
        }
        s.hidden = java.util.Arrays.copyOf(now, n);
        s.records.u16(5 + 2 * n).u8(fastrsc.server.protocol.HostedGenerator.HIDDEN_NPCS).u16(n);
        for (int i = 0; i < n; i++) {
            s.records.u16(now[i]);
        }
    }

    private static void control(Side side, int kind, int seat, int code) {
        side.controls.u8(kind).u32(seat & 0xFFFFFFFFL).u8(code);
        side.controlCount++;
    }

    /**
     * Tick {@code tick} ends: each link is sent the world's frame, its seats' players and what the world wrote to each,
     * then its controls, in the seats' order, then the tick's WORLD section from {@code world} (null for none): its delta
     * to each link sent a snapshot since it came or asked for one, else its snapshot, else none. A seat gone is
     * dropped once its frame carried it.
     */
    public void tickEnd(int tick, fastrsc.server.feed.EngineWire world) {
        boolean delta = world != null && world.hasDelta();
        boolean snapshot = world != null && world.hasSnapshot();
        List<EngineLink> to = new ArrayList<>();
        List<byte[]> frames = new ArrayList<>();
        int[] self = new int[4];
        // Each open seat whose player is in the world has its bot's memory read, once (docs/hosted-engine.md §10).
        List<HostedSeat> read = new ArrayList<>();
        synchronized (this) {
            for (Side side : sides.values()) {
                for (HostedSeat s : side.seats.values()) {
                    if (s.state == HostedSeat.State.OPEN && s.memory == HostedSeat.Memory.WANTED && tick - s.memoryAgainAt >= 0
                            && hooks.self(s, self)) {
                        s.memory = HostedSeat.Memory.ASKED;
                        s.reading = users.asking();
                        read.add(s);
                    }
                }
            }
        }
        for (HostedSeat s : read) {
            hooks.loadMemory(s, m -> loaded(s, m, tick));
        }
        BotWatch bots = links.watch();
        long watchNanos = 0;
        List<BotWatch.Part> parts = null;
        long now = System.nanoTime();
        synchronized (this) {
            if (bots.any() || !watched.isEmpty()) {
                parts = new ArrayList<>();
            }
            for (Map.Entry<EngineLink, Side> e : sides.entrySet()) {
                Side side = e.getValue();
                int memoryLeft = MEMORY_A_TICK;
                EngineFrames.Out body = new EngineFrames.Out(64);
                body.u16(number).u32(tick & 0xFFFFFFFFL).u16(0);
                int count = 0;
                for (java.util.Iterator<HostedSeat> it = side.seats.values().iterator(); it.hasNext(); ) {
                    HostedSeat s = it.next();
                    boolean in = s.state == HostedSeat.State.OPEN && hooks.self(s, self);
                    if (in) {
                        if (s.interests != s.applied) {
                            hooks.interests(s, s.interests);
                            s.applied = s.interests;
                        }
                        hidden(s);
                        if (s.checkViews) {
                            hooks.checkView(s, s.records);
                        }
                    }
                    if (parts != null) {
                        long t0 = System.nanoTime();
                        watch(side, s, tick, now, bots, parts);
                        watchNanos += System.nanoTime() - t0;
                    }
                    while (memoryLeft > 0 && s.state == HostedSeat.State.OPEN && !s.memoryOut.isEmpty()) {
                        byte[] r = s.memoryOut.poll();
                        s.records.bytes(r, 0, r.length);
                        memoryLeft -= r.length;
                    }
                    if (in || s.records.size() > 0) {
                        body.u32(s.id & 0xFFFFFFFFL).u8(in ? EngineFrames.IN_WORLD | self[3] : 0);
                        body.u16(in ? self[0] : 0).u16(in ? self[1] : 0).u16(in ? self[2] : 0);
                        body.u32(s.records.size());
                        s.records.appendTo(body);
                        s.records.reset();
                        count++;
                    }
                    if (s.gone) {
                        it.remove();
                        states.remove(s);
                        watched.remove(s);
                        folded.remove(s);
                    }
                }
                if (count > 0xFFFF) {
                    throw new IllegalStateException(count + " seats in one frame");
                }
                body.putU16(6, count);
                body.u16(side.controlCount);
                side.controls.appendTo(body);
                side.controls.reset();
                side.controlCount = 0;
                if (side.synced && delta) {
                    world.appendDelta(body);
                } else if (snapshot) {
                    world.appendSnapshot(body);
                    side.synced = true;
                } else {
                    body.u8(fastrsc.server.feed.EngineWire.NONE);
                }
                to.add(e.getKey());
                frames.add(EngineFrames.frame(EngineFrames.TICK, body.toByteArray()));
            }
        }
        if (world != null) {
            world.sent();
        }
        if (parts != null) {
            long t0 = System.nanoTime();
            bots.post(parts);
            bots.gameNanos.addAndGet(watchNanos + System.nanoTime() - t0);
        }
        for (int i = 0; i < to.size(); i++) {
            to.get(i).tick(this, frames.get(i));
        }
    }

    /** Leaves the links: the world is closing. */
    public void close() {
        synchronized (this) {
            closed = true;
            for (Side side : sides.values()) {
                side.seats.values().forEach(this::release);
            }
            held.values().forEach(this::release);
        }
        links.detach(this);
    }
}
