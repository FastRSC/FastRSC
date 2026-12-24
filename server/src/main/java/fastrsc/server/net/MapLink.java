package fastrsc.server.net;

import fastrsc.map.MapHub;
import fastrsc.map.MapToken;
import fastrsc.map.StaffScope;
import fastrsc.map.ViewScope;
import fastrsc.server.feed.OwnTaps;
import java.io.BufferedInputStream;
import java.io.IOException;
import java.io.InputStream;
import java.nio.charset.StandardCharsets;
import java.util.List;
import java.util.Objects;
import java.util.Set;
import java.util.concurrent.TimeUnit;
import java.util.concurrent.atomic.AtomicInteger;
import java.util.concurrent.locks.ReentrantLock;
import tools.jackson.databind.JsonNode;

/**
 * A page's live map of the JVM's worlds (docs/2026-11-24-world-map.md §7.1): the bot transport's framing, signed in by
 * a map token the website minted, sent the map hub's frames and events of the world it watches as its token's audience
 * is sent them. It opens no channel, and what it sends reaches no world: OPEN, DATA and BATCH are protocol errors.
 * A deliberate deviation (design §2, D-map-link). The characters its token's {@code ctl} names it may play, each a
 * control ({@link MapControl}, §7.8): CONTROL, COMMAND and CONTROLLED. A deliberate deviation (design §2, D-map-control).
 *
 * <p>Its reader is a virtual thread; its writer is a shard of the transport's ({@link ChannelLink}). What it is sent
 * waits as whole WebSocket frames, a frame of the hub's made once for every link it goes to ({@link #frame}), in a
 * queue of at most {@link #QUEUE_BYTES}; an offer past it drops what waits and every offer after it until the shard has
 * written the rest, which then has the hub seed the link afresh, so a slow page costs the hub, the world and the other
 * links nothing.
 */
final class MapLink implements MapHub.Sink, OwnTaps.Out {

    /** The control frames of a map link, past the bot transport's. */
    static final int WATCH = 16;

    static final int MAP = 17;
    static final int MSG = 18;
    static final int INTEREST = 19;
    static final int OWN = 20;
    static final int TOKEN = 21;
    /** A MAP frame's kinds: a world frame ({@code openrsc.livemap.live.WorldWire}), and an event. */
    static final int MAP_FRAME = 0;

    static final int MAP_EVENT = 1;
    /** The map protocol WELCOME names. */
    static final int PROTOCOL = 1;
    /** The most a link has waiting to be written. */
    static final int QUEUE_BYTES = 2 << 20;
    /** The largest frame a page sends. */
    static final int MAX_FRAME = 64 * 1024;
    /** A page's control frames: a bucket of this many, refilled at {@link #CONTROL_REFILL} a second. */
    static final int CONTROL_BURST = 32;

    static final int CONTROL_REFILL = 4;
    /** The most names one INTEREST gives. */
    static final int INTEREST_NAMES = 16;
    /**
     * How long an OWN frame waits for the tick's world frame, to go in one write with it: the taps hand a tick's streams
     * over as the tick ends, the hub its frame once the feed has read the tick, a few milliseconds on.
     */
    static final long OWN_WAIT_NANOS = TimeUnit.MILLISECONDS.toNanos(50);

    private static final AtomicInteger IDS = new AtomicInteger();

    final int id = IDS.incrementAndGet();
    private final MapLinks links;
    private final ChannelLink pipe;
    final String host;
    final long opened = System.nanoTime();
    volatile long lastRead = opened;
    volatile boolean welcomed;
    /** Whether it holds a place of {@link MapLinks}'s counts. */
    boolean placed;
    /** Whether its host's count holds it; false for one past its host's cap, which only the site's token may keep. */
    boolean hostCounted;

    volatile MapToken token;
    /**
     * The hub's viewer, from the first WATCH or follow on; before a WATCH one of no world ({@link ViewScope#NOTHING}),
     * which only follows. Read by a reseed.
     */
    private volatile MapHub.Watcher watcher;
    /** The world it watches, -1 before the first WATCH. */
    private volatile int world = -1;
    /** The character the page follows ({@code follow}); null for none. Written by the reader. */
    private volatile String following;
    /** The hosted bot the page watches ({@code bot}), null for none. Written by the reader. */
    private volatile BotWatch.Watcher bot;
    /** What stops the page's watch of its login's hosted bots ({@code hosted}), null for none. Written by the reader. */
    private volatile Runnable hosted;
    /** The names of its characters the page draws, as its last INTEREST gave them. */
    volatile List<String> interest = List.of();
    /** What it asks of its world's owner taps (§7.5). */
    final OwnTaps.Viewer viewer = new OwnTaps.Viewer(this);
    /** The characters it plays (§7.8). */
    final MapControl control = new MapControl(this);
    /** The world whose OWN frames it takes, under {@link #lock}. */
    private int ownWorld = -1;
    /** Each slot's stream as the page holds it, under {@link #lock}: none, seeded, or broken by a frame dropped. */
    private final byte[] streams = new byte[OwnTaps.SLOTS];

    private static final byte STREAM_NONE = 0;
    private static final byte STREAM_SEEDED = 1;
    private static final byte STREAM_BROKEN = 2;

    private final BotTransport.Bucket controls = new BotTransport.Bucket(CONTROL_BURST, CONTROL_REFILL);

    /** Guards what is sent, so that the queue's order is the offers'. */
    private final ReentrantLock lock = new ReentrantLock();
    /** An offer went past the queue's bound: everything is dropped until the shard has run dry and the link is seeded afresh. */
    private volatile boolean reseed;
    /** The shard has run dry after a drop, and the link's seed is under way. Under {@link #lock}. */
    private boolean seeding;

    private boolean failing;
    private volatile boolean dead;
    private final java.util.concurrent.atomic.AtomicReference<String> endedBy =
            new java.util.concurrent.atomic.AtomicReference<>();

    MapLink(MapLinks links, ChannelLink pipe, String host) {
        this.links = links;
        this.pipe = pipe;
        this.host = host;
        pipe.onDrained(this::drained);
    }

    void start() {
        Thread.ofVirtual().name("map-link-" + id + "-read").start(this::readLoop);
    }

    BotTransport transport() {
        return links.transport;
    }

    /** What its WebSocket upgrade said of the page's browser. */
    Wire.Handshake handshake() {
        return pipe.handshake();
    }

    /** CONTROLLED: what became of control {@code id}, queued whatever the bound. A deliberate deviation (design §2, D-map-control). */
    void controlled(int id, int state, int code) {
        control(MapControl.CONTROLLED, new BotWire.Out(8).uv(id).u8(state).u8(code));
    }

    // ---- the hub's side: any thread, never blocking ----

    @Override
    public void event(String event, String data) {
        byte[] json = ("{\"e\":" + links.mapper.writeValueAsString(event) + ",\"d\":" + data + "}")
                .getBytes(StandardCharsets.UTF_8);
        offer(MAP, MAP_EVENT, json);
    }

    /** Each thread's last frame of the hub's and its message: the hub sends an audience's frame to each of its links in turn. */
    private static final ThreadLocal<byte[][]> FRAMED = ThreadLocal.withInitial(() -> new byte[2][]);

    @Override
    public void frame(byte[] frame) {
        byte[][] last = FRAMED.get();
        if (last[0] != frame) {
            last[1] = message(MAP, MAP_FRAME, frame);
            last[0] = frame;
        }
        offer(last[1]);
    }

    @Override
    public void end(int code, String msg) {
        if (code == 503) {
            // The hub dropped the link's audience: the link is seeded afresh as its queue's are.
            lock.lock();
            try {
                if (!failing && !dead) {
                    dropQueue();
                }
            } finally {
                lock.unlock();
            }
            return;
        }
        fail(BotWire.STOPPING, msg);
    }

    /** What waits is dropped and the link seeded afresh once the shard has run dry; every stream it held broken. Under the lock. */
    private void dropQueue() {
        reseed = true;
        pipe.drop();
        for (int s = 0; s < streams.length; s++) {
            if (streams[s] == STREAM_SEEDED) {
                streams[s] = STREAM_BROKEN;
            }
        }
    }

    /**
     * An owner tap's OWN frame (§7.1, §7.5): {@code uv slot}, {@code u8 kind}, the payload. Bytes go only on a stream
     * seeded since its last break, and an end only for a stream the page holds; a seed or bytes past the queue's bound
     * break the stream, which the link's reseed ends and seeds again. A deliberate deviation (design §2, D-map-link).
     */
    @Override
    public void own(int world, int slot, int kind, byte[] payload) {
        byte[] f = kind == OwnTaps.ENDED ? null : ownFrame(slot, kind, payload);
        lock.lock();
        try {
            if (dead || failing || world != ownWorld) {
                return;
            }
            byte st = streams[slot];
            if (kind == OwnTaps.ENDED) {
                if (st != STREAM_NONE) {
                    streams[slot] = STREAM_NONE;
                    queueEnded(slot);
                }
                return;
            }
            if (kind == OwnTaps.BYTES && st != STREAM_SEEDED) {
                return;
            }
            if (reseed) {
                streams[slot] = STREAM_BROKEN;
                return;
            }
            if (pipe.queued() + f.length > QUEUE_BYTES) {
                dropQueue();
                streams[slot] = STREAM_BROKEN;
                return;
            }
            streams[slot] = STREAM_SEEDED;
            pipe.sendWithin(f, OWN_WAIT_NANOS);
        } finally {
            lock.unlock();
        }
    }

    private static byte[] ownFrame(int slot, int kind, byte[] payload) {
        BotWire.Out head = new BotWire.Out(16).uv(slot).u8(kind);
        return message(OWN, head, payload);
    }

    /** OWN kind 2 for {@code slot}, queued whatever the bound: a few bytes. Under the lock. */
    private void queueEnded(int slot) {
        pipe.send(ownFrame(slot, OwnTaps.ENDED, new byte[0]));
    }

    /** Every stream the page holds ended. Under the lock. */
    private void endStreams() {
        for (int s = 0; s < streams.length; s++) {
            if (streams[s] != STREAM_NONE) {
                streams[s] = STREAM_NONE;
                queueEnded(s);
            }
        }
    }

    /** The owner taps' viewer told what the page asks now, and the taps of {@code worlds} told it changed. */
    private void asked(int... worlds) {
        viewer.set(world, ownNames(token, interest));
        for (int w : worlds) {
            OwnTaps t = w < 0 ? null : links.taps(w);
            if (t != null) {
                t.due(viewer);
            }
        }
    }

    /** {@code interest}'s names in their slots, each that {@code t} names; null for any other. */
    static String[] ownNames(MapToken t, List<String> interest) {
        java.util.Set<String> mine = new java.util.HashSet<>();
        if (t != null) {
            for (String c : t.characters()) {
                mine.add(fastrsc.map.ChatLine.name(c));
            }
        }
        String[] out = new String[interest.size()];
        for (int i = 0; i < out.length; i++) {
            String n = interest.get(i);
            out[i] = n != null && mine.contains(fastrsc.map.ChatLine.name(n)) ? n : null;
        }
        return out;
    }

    /** The WebSocket message of control frame {@code type}: {@code kind}, then {@code body}. */
    private static byte[] message(int type, int kind, byte[] body) {
        return message(type, new BotWire.Out(1).u8(kind), body);
    }

    /** The WebSocket message of control frame {@code type}: {@code head}'s bytes, then {@code body}. */
    private static byte[] message(int type, BotWire.Out head, byte[] body) {
        BotWire.Out h = new BotWire.Out(head.size() + 12).uv(BotWire.control(type)).uv((long) head.size() + body.length)
                .raw(head.array(), 0, head.size());
        return WebSocketWire.binary(h.array(), h.size(), body, 0, body.length);
    }

    /** {@code f}, a whole message, queued within the bound. */
    private void offer(byte[] f) {
        lock.lock();
        try {
            if (dead || failing || reseed) {
                return;
            }
            if (pipe.queued() + f.length > QUEUE_BYTES) {
                dropQueue();
                return;
            }
            pipe.send(f);
        } finally {
            lock.unlock();
        }
    }

    /** A control frame {@code type} of {@code kind} then {@code body}, queued whole. */
    private void offer(int type, int kind, byte[] body) {
        offer(message(type, kind, body));
    }

    /** A control frame of the link's own, queued whatever the bound: few and small. */
    private void control(int type, BotWire.Out body) {
        BotWire.Out out = new BotWire.Out(body.size() + 8).frame(BotWire.control(type), body);
        lock.lock();
        try {
            if (dead || failing) {
                return;
            }
            pipe.send(WebSocketWire.binary(out.array(), out.size()));
        } finally {
            lock.unlock();
        }
    }

    // ---- the reader ----

    private void readLoop() {
        try {
            InputStream in = new BufferedInputStream(new InputStream() {
                public int read() throws IOException {
                    byte[] one = new byte[1];
                    return read(one, 0, 1) < 0 ? -1 : one[0] & 0xFF;
                }

                public int read(byte[] b, int off, int len) throws IOException {
                    int n = pipe.read(b, off, len);
                    if (n > 0) {
                        links.transport.readBytes.add(n);
                    }
                    return n;
                }
            }, 8 * 1024);
            byte[] preamble = in.readNBytes(5);
            if (preamble.length < 5) {
                endedBy("closed by the page before its preamble");
                return;
            }
            for (int i = 0; i < 4; i++) {
                if (preamble[i] != BotWire.PREAMBLE[i]) {
                    throw new BotWire.ProtocolException(BotWire.BAD_PREAMBLE, "not a bot transport link");
                }
            }
            if (preamble[4] != BotWire.PROTOCOL) {
                throw new BotWire.ProtocolException(BotWire.UNSUPPORTED, "protocol " + preamble[4] + " is not served; "
                        + BotWire.PROTOCOL + " is: reload the page");
            }
            BotWire.Frame hello = BotWire.read(in, MAX_FRAME);
            if (hello == null) {
                endedBy("closed by the page before its HELLO");
                return;
            }
            if (hello.data() || hello.type() != BotWire.HELLO) {
                throw new BotWire.ProtocolException(BotWire.PROTOCOL_ERROR, "HELLO first");
            }
            BotWire.In h = new BotWire.In(hello.payload());
            h.str(256);
            MapToken t = verify(h.str(MapToken.MAX_LENGTH));
            String refused = links.admit(this, t);
            if (refused != null) {
                throw new BotWire.ProtocolException(BotWire.TOO_MANY, refused);
            }
            token = t;
            refuse(t);
            welcome();
            while (true) {
                BotWire.Frame f = BotWire.read(in, MAX_FRAME);
                if (f == null) {
                    endedBy("closed by the page");
                    return;
                }
                lastRead = System.nanoTime();
                if (f.data()) {
                    throw new BotWire.ProtocolException(BotWire.PROTOCOL_ERROR, "DATA on a map link");
                }
                BotWire.In p = new BotWire.In(f.payload());
                // A COMMAND is the game's to limit, as a channel's DATA is.
                // The website's own link carries every user's memory asks, which it limits per user and the JVM bounds.
                boolean site = f.type() == MSG && token.audience() == MapToken.Audience.SITE;
                if (f.type() != BotWire.PING && f.type() != BotWire.PONG && f.type() != MapControl.COMMAND && !site
                        && controls.take() > 0) {
                    throw new BotWire.ProtocolException(BotWire.TOO_MANY, "too many frames: at most " + CONTROL_REFILL
                            + " a second, " + CONTROL_BURST + " at once");
                }
                switch (f.type()) {
                    case WATCH -> watch(p.uvInt(Integer.MAX_VALUE));
                    case MSG -> message(f.payload());
                    case INTEREST -> interest(p);
                    case TOKEN -> renew(verify(p.str(MapToken.MAX_LENGTH)));
                    case MapControl.CONTROL -> control.control(p.uvInt(Integer.MAX_VALUE >> 1), p.uvInt(Integer.MAX_VALUE), p.str(64), token);
                    case MapControl.COMMAND -> control.command(p.uvInt(Integer.MAX_VALUE >> 1), p.rest());
                    case BotWire.PING -> control(BotWire.PONG, new BotWire.Out(10).uv(p.uv()));
                    case BotWire.PONG -> {}
                    case BotWire.ERROR -> {
                        endedBy("ended by its page: ERROR " + p.uv());
                        return;
                    }
                    default -> throw new BotWire.ProtocolException(BotWire.PROTOCOL_ERROR, "control frame " + f.type()
                            + " on a map link");
                }
            }
        } catch (BotWire.ProtocolException e) {
            fail(e.code, e.getMessage());
        } catch (IOException | RuntimeException e) {
            endedBy("read failed: " + e);
        } finally {
            lost();
        }
    }

    /** Ends the link when its session's news came as {@code t} was verified ({@link MapLinks#refusal}). */
    private void refuse(MapToken t) throws BotWire.ProtocolException {
        String refused = links.refusal(t);
        if (refused != null) {
            throw new BotWire.ProtocolException(BotWire.SESSION_REJECTED, refused);
        }
    }

    private MapToken verify(String raw) throws BotWire.ProtocolException {
        try {
            return links.verify(raw);
        } catch (MapToken.Refused e) {
            throw new BotWire.ProtocolException(BotWire.SESSION_REJECTED, e.getMessage());
        }
    }

    /** WELCOME: the protocol, the realm, the JVM's worlds, the heartbeat and how often the token is renewed. */
    private void welcome() {
        List<Integer> worlds = links.hub.worlds().stream().map(fastrsc.map.FeedWorld::number).toList();
        BotWire.Out w = new BotWire.Out(64).uv(PROTOCOL).str(links.transport.realm).uv(worlds.size());
        for (int n : worlds) {
            w.uv(n);
        }
        w.uv(links.transport.settings.heartbeatSeconds()).uv(MapLinks.TOKEN_SECONDS / 2);
        welcomed = true;
        control(BotWire.WELCOME, w);
    }

    /** WATCH: the world the page shows, seeded; one the JVM has not is refused. */
    private void watch(int number) throws BotWire.ProtocolException {
        if (links.hub.world(number) == null) {
            throw new BotWire.ProtocolException(BotWire.PROTOCOL_ERROR, "no world " + number + " here");
        }
        int was = world;
        world = number;
        if (was != number) {
            lock.lock();
            try {
                ownWorld = number;
                endStreams();
            } finally {
                lock.unlock();
            }
            asked(was, number);
        }
        if (watcher == null) {
            watcher = join(number);
        } else if (was < 0) {
            rejoin();
        } else {
            links.hub.watch(watcher, number);
        }
    }

    /**
     * The hub's viewer made again for the link's token as it stands: of the world it watches, else of none, its follow
     * kept while the token names it.
     */
    private void rejoin() {
        MapHub.Watcher was = watcher;
        if (was != null) {
            links.hub.leave(was);
        }
        MapToken t = token;
        watcher = world >= 0 ? join(world) : links.hub.join(this, ViewScope.NOTHING, MapHub.FIRST);
        String f = following;
        if (f != null) {
            if (mayKeep(t, f)) {
                links.hub.follow(watcher, f, t.group());
            } else {
                denied(f);
                following = null;
            }
        }
    }

    private void denied(String name) {
        event("character", links.mapper.writeValueAsString(java.util.Map.of("name", name, "denied", true)));
    }

    /** The hub's viewer of the link's token, seeded with world {@code number}. */
    private MapHub.Watcher join(int number) {
        MapToken t = token;
        return switch (t.audience()) {
            case PUBLIC -> links.hub.joinAnonymous(this, number);
            // The website's own reader: the world's rows whole, which it scopes as the public's itself (its cards).
            case SITE -> links.hub.join(this, ViewScope.EVERYTHING, number);
            case OWNER -> links.hub.joinOwner(this, t.characters(), number);
            case STAFF -> links.hub.join(this, staffScope(t), number);
        };
    }

    private static ViewScope staffScope(MapToken t) {
        ViewScope s = StaffScope.of(t.group(), t.chat(), t.pms(), t.details());
        return t.characters().isEmpty() ? s : ViewScope.staff(s, Set.copyOf(t.characters()));
    }

    /**
     * MSG: a page's ask, a JSON object: {@code {"op": "inspect", "key"}}, {@code {"op": "inspectNamed", "name"}}, {@code
     * {"op": "peek", "key"}}, each after a WATCH, or a staff page's {@code {"op": "follow", "name"}}, a null name for none,
     * which needs no WATCH: the hub follows the name across the JVM's worlds. An owner's or a staff page's {@code {"op":
     * "bot", "name"}} follows the character as {@code follow} does and watches its hosted bot ({@link BotWatch}), a null
     * name for none, and {@code {"op": "botVars"}} asks for its variables; {@code {"op": "hosted"}} watches the login's
     * own hosted bots of the realm ({@link #watchHosted}). The website's {@code {"op": "memory", …}} shows or edits a
     * user's kept memory ({@link MapLinks.Memory}, docs/hosted-engine.md §10.1), answered by a {@code memory} event.
     * A deliberate deviation (design §2, D-map-link).
     */
    private void message(byte[] payload) throws BotWire.ProtocolException {
        JsonNode m;
        try {
            m = links.mapper.readTree(payload);
        } catch (RuntimeException e) {
            throw new BotWire.ProtocolException(BotWire.PROTOCOL_ERROR, "MSG is a JSON object");
        }
        String op = m.path("op").asString("");
        if (op.equals("memory")) {
            if (token.audience() != MapToken.Audience.SITE) {
                throw new BotWire.ProtocolException(BotWire.PROTOCOL_ERROR, "MSG memory is the website's");
            }
            links.memory().ask(m, answer -> event("memory", answer));
            return;
        }
        if (op.equals("bot")) {
            watchBot(m.hasNonNull("name") ? m.get("name").asString() : null);
            return;
        }
        if (op.equals("hosted")) {
            watchHosted();
            return;
        }
        if (op.equals("botVars")) {
            BotWatch.Watcher b = bot;
            if (b != null) {
                links.bots().askVars(b);
            }
            return;
        }
        if (op.equals("follow")) {
            String name = m.hasNonNull("name") ? m.get("name").asString() : null;
            MapToken t = token;
            BotWatch.Watcher b = bot;
            if (b != null) {
                links.bots().unwatch(b);
                bot = null;
            }
            if (name != null && !t.mayFollow(name)) {
                denied(name);
                return;
            }
            following = name;
            if (watcher == null) {
                if (name == null) {
                    return;
                }
                watcher = links.hub.join(this, ViewScope.NOTHING, MapHub.FIRST);
            }
            links.hub.follow(watcher, name, t.group());
            return;
        }
        MapHub.Watcher w = watcher;
        if (w == null || world < 0) {
            throw new BotWire.ProtocolException(BotWire.PROTOCOL_ERROR, "MSG before WATCH");
        }
        switch (op) {
            case "inspect" -> links.hub.inspect(w, m.path("key").asLong(-1));
            case "inspectNamed" -> links.hub.inspectNamed(w, m.path("name").asString(""));
            case "peek" -> links.hub.peek(w, m.path("key").asLong(-1));
            default -> throw new BotWire.ProtocolException(BotWire.PROTOCOL_ERROR, "no MSG op " + m.path("op"));
        }
    }

    /**
     * The page watches the hosted bot of {@code name}, the token's own character or one a staff token may follow, and
     * follows the character; null for none. A name it may not, or one past the watch's bounds, is denied.
     * A deliberate deviation (design §2, D-hosted-engine).
     */
    private void watchBot(String name) {
        MapToken t = token;
        BotWatch.Watcher was = bot;
        if (was != null) {
            links.bots().unwatch(was);
            bot = null;
        }
        if (name == null) {
            if (watcher != null && following != null) {
                links.hub.follow(watcher, null, t.group());
                following = null;
            }
            return;
        }
        if (!mayWatch(t, name)) {
            denied(name);
            return;
        }
        BotWatch.Watcher w = links.bots().watch(this::event, t.login() == null ? "" : t.login(), name);
        if (w == null) {
            event("bot", links.mapper.writeValueAsString(java.util.Map.of("name", BotWatch.fold(name), "denied", true,
                    "why", "too many bots watched")));
            return;
        }
        bot = w;
        following = name;
        if (watcher == null) {
            watcher = links.hub.join(this, ViewScope.NOTHING, MapHub.FIRST);
        }
        links.hub.follow(watcher, name, t.group());
    }

    /**
     * The page watches its login's hosted bots of the realm, an owner's or a staff member's own ({@link MapLinks.Owners}):
     * each {@code hosted} event the bots of the token's characters, all of them, sent at once and again at each change;
     * and each running bot's status ({@link BotWatch#watchList}), a {@code botStatus} event as it changes.
     * A token of no login watches none. A deliberate deviation (design §2, D-hosted-engine).
     */
    private void watchHosted() {
        MapToken t = token;
        Runnable was = hosted;
        hosted = null;
        if (was != null) {
            was.run();
        }
        if (t.login() == null || t.audience() != MapToken.Audience.OWNER && t.audience() != MapToken.Audience.STAFF) {
            return;
        }
        Runnable rows = links.owners().watch(t.characters(), data -> event("hosted", links.mapper.writeValueAsString(data)));
        BotWatch.Watcher statuses = links.bots().watchList(this::event, t.login(), t.characters());
        hosted = () -> {
            rows.run();
            if (statuses != null) {
                links.bots().unwatch(statuses);
            }
        };
    }

    /** Whether the page's follow of {@code name} stands under {@code t}: a bot's watch's as {@link #mayWatch} has it. */
    private boolean mayKeep(MapToken t, String name) {
        return bot != null ? mayWatch(t, name) : t.mayFollow(name);
    }

    /**
     * Whether a page of {@code t} may watch the bot of {@code name}: one of the login's own characters, an owner's or a
     * staff member's, or one staff may follow.
     */
    static boolean mayWatch(MapToken t, String name) {
        if (t.mayFollow(name)) {
            return true;
        }
        return owns(t, name);
    }

    /** Whether {@code name} is one of the characters of {@code t}'s login: an owner's or a staff member's own. */
    static boolean owns(MapToken t, String name) {
        if (t.audience() != MapToken.Audience.OWNER && t.audience() != MapToken.Audience.STAFF || t.login() == null) {
            return false;
        }
        String folded = fastrsc.map.ChatLine.name(name);
        for (String c : t.characters()) {
            if (fastrsc.map.ChatLine.name(c).equals(folded)) {
                return true;
            }
        }
        return false;
    }

    /**
     * INTEREST: the names of the token's characters the page draws now, at most {@link #INTEREST_NAMES}, each at its slot;
     * an empty name keeps a slot free. The world's owner taps follow it at their next cleanup; a name the token does not
     * name is none.
     */
    private void interest(BotWire.In p) throws BotWire.ProtocolException {
        int n = p.uvInt(INTEREST_NAMES);
        List<String> names = new java.util.ArrayList<>(n);
        for (int i = 0; i < n; i++) {
            names.add(p.str(64));
        }
        interest = List.copyOf(names);
        asked(world);
    }

    /**
     * TOKEN: the link's token renewed. It must be the same login's of the same audience; when what the hub sends the
     * link changed with it (its characters, its reads), the link is seeded afresh in its new scope.
     */
    private void renew(MapToken t) throws BotWire.ProtocolException {
        MapToken was = token;
        if (t.audience() != was.audience() || !Objects.equals(t.login(), was.login())) {
            throw new BotWire.ProtocolException(BotWire.SESSION_REJECTED, "a token of another login");
        }
        token = t;
        refuse(t);
        // A character the renewed token no longer names is controlled no more: a deliberate deviation (design §2, D-map-control).
        control.signOut(t::mayControl);
        boolean scope = !t.characters().equals(was.characters()) || t.group() != was.group() || t.chat() != was.chat()
                || t.pms() != was.pms() || t.details() != was.details();
        if (!t.characters().equals(was.characters())) {
            asked(world);
        }
        if (scope && watcher != null) {
            rejoin();
        } else if (following != null && watcher != null && !mayKeep(t, following)) {
            links.hub.follow(watcher, null, t.group());
            denied(following);
            following = null;
        }
        BotWatch.Watcher b = bot;
        if (b != null && following == null) {
            links.bots().unwatch(b);
            bot = null;
        }
        if (hosted != null && !t.characters().equals(was.characters())) {
            watchHosted();
        }
    }

    // ---- the writer: the shard's ----

    /**
     * The shard has written everything queued: a link whose queue was dropped is seeded afresh, on a thread of its own,
     * since the hub's seed is no shard's work.
     */
    private void drained() {
        if (!reseed) {
            return;
        }
        lock.lock();
        try {
            if (!reseed || seeding || failing || dead || pipe.queued() > 0) {
                return;
            }
            seeding = true;
        } finally {
            lock.unlock();
        }
        Thread.ofVirtual().name("map-link-" + id + "-seed").start(this::seed);
    }

    /**
     * The link seeded afresh: the streams the drop broke ended, its world's hello and seed, its owner taps' streams, a
     * follow's records. Offers are taken again under the world's monitor, which the hub publishes under, so that no
     * frame of the world comes between the drop and the hello.
     */
    private void seed() {
        MapHub.Watcher w = watcher;
        int at = world;
        fastrsc.map.FeedWorld fw = at >= 0 ? links.hub.world(at) : null;
        if (w != null && fw != null) {
            synchronized (fw) {
                resume();
                links.hub.watch(w, at);
            }
            viewer.reseed();
            OwnTaps t = links.taps(at);
            if (t != null) {
                t.due(viewer);
            }
        } else {
            resume();
        }
        String f = following;
        if (w != null && f != null) {
            // The follow's records sent afresh: the changes dropped with the queue are not sent again.
            links.hub.follow(w, f, token.group());
        }
    }

    /** Offers taken again after a drop, the streams it broke ended. */
    private void resume() {
        lock.lock();
        try {
            reseed = false;
            seeding = false;
            for (int s = 0; s < streams.length; s++) {
                if (streams[s] == STREAM_BROKEN) {
                    streams[s] = STREAM_NONE;
                    queueEnded(s);
                }
            }
        } finally {
            lock.unlock();
        }
    }

    // ---- ending ----

    private void endedBy(String why) {
        var _ = endedBy.compareAndSet(null, why);
    }

    /**
     * Ends the link with ERROR, after what waits for it, then the WebSocket's Close, as a bot link ends: the socket closed
     * once the page answers it, or {@link WebSocketWire#CLOSE_WAIT_MS} on. No other frame of the link's follows the
     * ERROR. Any thread.
     */
    void fail(int code, String text) {
        lock.lock();
        try {
            if (failing || dead) {
                return;
            }
            failing = true;
            reseed = false;
            BotWire.Out e = new BotWire.Out(16 + text.length()).uv(code).str(text);
            BotWire.Out f = new BotWire.Out(e.size() + 8).frame(BotWire.control(BotWire.ERROR), e);
            pipe.send(WebSocketWire.binary(f.array(), f.size()));
            // A Close, where a socket closed straight after the ERROR could lose it: a client that reads the end of the
            // stream as soon as the last message may drop that message, as java.net.http's WebSocket does.
            var _ = pipe.close(code == BotWire.STOPPING ? WebSocketWire.GOING_AWAY : WebSocketWire.NORMAL);
        } finally {
            lock.unlock();
        }
        endedBy("ERROR " + code + " " + text);
        links.transport.timers.schedule(() -> end(), 5, TimeUnit.SECONDS);
    }

    /** The socket closed for {@code why}. */
    void kill(String why) {
        endedBy(why);
        end();
    }

    private void end() {
        dead = true;
        pipe.abort();
    }

    /**
     * The link's session ended (§7.2): its controls ended, CONTROLLED 2, 2, a session the map started that no other link
     * controls logged out, and the link ended with ERROR 11. A deliberate deviation (design §2, D-map-control).
     */
    void signOut(String why) {
        control.signOutAll();
        fail(BotWire.SESSION_REJECTED, why);
    }

    /** The reader is done: the hub lets the link go, and so do the counts; its controls held as a lost link's. */
    private void lost() {
        control.lost();
        BotWatch.Watcher b = bot;
        if (b != null) {
            links.bots().unwatch(b);
            bot = null;
        }
        Runnable h = hosted;
        hosted = null;
        if (h != null) {
            h.run();
        }
        MapHub.Watcher w = watcher;
        if (w != null) {
            links.hub.leave(w);
        }
        viewer.gone();
        OwnTaps t = world < 0 ? null : links.taps(world);
        if (t != null) {
            t.due(viewer);
        }
        if (!failing) {
            end();
        }
        links.lost(this);
    }
}
