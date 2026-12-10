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
import java.util.ArrayDeque;
import java.util.List;
import java.util.Objects;
import java.util.Set;
import java.util.concurrent.TimeUnit;
import java.util.concurrent.atomic.AtomicInteger;
import java.util.concurrent.locks.Condition;
import java.util.concurrent.locks.ReentrantLock;
import tools.jackson.databind.JsonNode;

/**
 * A page's live map of the JVM's worlds (docs/2026-11-24-world-map.md §7.1): the bot transport's framing, signed in by
 * a map token the website minted, sent the map hub's frames and events of the world it watches as its token's audience
 * is sent them. It opens no channel, and what it sends reaches no world: OPEN, DATA and BATCH are protocol errors.
 * A deliberate deviation (design §2, D-map-link).
 *
 * <p>Its reader is a virtual thread, and so is its writer. What it is sent waits in a queue of at most {@link
 * #QUEUE_BYTES}; an offer past it drops what waits and every offer after it until the writer runs dry, which then has
 * the hub seed the link afresh, so a slow page costs the hub and the world nothing.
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

    private static final AtomicInteger IDS = new AtomicInteger();

    final int id = IDS.incrementAndGet();
    private final MapLinks links;
    private final BotLink.Pipe pipe;
    final String host;
    final long opened = System.nanoTime();
    volatile long lastRead = opened;
    volatile boolean welcomed;
    /** Whether it holds a place of {@link MapLinks}'s counts. */
    boolean placed;
    /** Whether its host's count holds it; false for one past its host's cap, which only the site's token may keep. */
    boolean hostCounted;

    volatile MapToken token;
    /** The hub's viewer, from the first WATCH on; the reader's. */
    private MapHub.Watcher watcher;
    /** The world it watches, -1 before the first WATCH. */
    private volatile int world = -1;
    /** The character the page follows ({@code follow}); null for none. The reader's. */
    private String following;
    /** The names of its characters the page draws, as its last INTEREST gave them. */
    volatile List<String> interest = List.of();
    /** What it asks of its world's owner taps (§7.5). */
    final OwnTaps.Viewer viewer = new OwnTaps.Viewer(this);
    /** The world whose OWN frames it takes, under {@link #lock}. */
    private int ownWorld = -1;
    /** Each slot's stream as the page holds it, under {@link #lock}: none, seeded, or broken by a frame dropped. */
    private final byte[] streams = new byte[OwnTaps.SLOTS];

    private static final byte STREAM_NONE = 0;
    private static final byte STREAM_SEEDED = 1;
    private static final byte STREAM_BROKEN = 2;

    private final BotTransport.Bucket controls = new BotTransport.Bucket(CONTROL_BURST, CONTROL_REFILL);

    private final ReentrantLock lock = new ReentrantLock();
    private final Condition wake = lock.newCondition();
    /** What waits to be written, each a whole frame; under {@link #lock}. */
    private final ArrayDeque<byte[]> queue = new ArrayDeque<>();

    private int queued;
    /** An offer went past the queue's bound: everything is dropped until the writer seeds the link afresh. */
    private boolean reseed;

    private boolean failing;
    private volatile boolean dead;
    private final java.util.concurrent.atomic.AtomicReference<String> endedBy =
            new java.util.concurrent.atomic.AtomicReference<>();

    MapLink(MapLinks links, BotLink.Pipe pipe, String host) {
        this.links = links;
        this.pipe = pipe;
        this.host = host;
    }

    void start() {
        Thread.ofVirtual().name("map-link-" + id + "-read").start(this::readLoop);
        Thread.ofVirtual().name("map-link-" + id + "-write").start(this::writeLoop);
    }

    // ---- the hub's side: any thread, never blocking ----

    @Override
    public void event(String event, String data) {
        byte[] json = ("{\"e\":" + links.mapper.writeValueAsString(event) + ",\"d\":" + data + "}")
                .getBytes(StandardCharsets.UTF_8);
        offer(MAP, MAP_EVENT, json);
    }

    @Override
    public void frame(byte[] frame) {
        offer(MAP, MAP_FRAME, frame);
    }

    @Override
    public void end(int code, String msg) {
        if (code == 503) {
            // The hub dropped the link's audience: the link is seeded afresh as its queue's are.
            lock.lock();
            try {
                dropQueue();
            } finally {
                lock.unlock();
            }
            return;
        }
        fail(BotWire.STOPPING, msg);
    }

    /** What waits is dropped and the link seeded afresh once the writer has run dry; every stream it held broken. Under the lock. */
    private void dropQueue() {
        queue.clear();
        queued = 0;
        reseed = true;
        for (int s = 0; s < streams.length; s++) {
            if (streams[s] == STREAM_SEEDED) {
                streams[s] = STREAM_BROKEN;
            }
        }
        wake.signalAll();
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
            if (queued + f.length > QUEUE_BYTES) {
                dropQueue();
                streams[slot] = STREAM_BROKEN;
                return;
            }
            streams[slot] = STREAM_SEEDED;
            queue.addLast(f);
            queued += f.length;
            if (queue.size() == 1) {
                wake.signalAll();
            }
        } finally {
            lock.unlock();
        }
    }

    private static byte[] ownFrame(int slot, int kind, byte[] payload) {
        BotWire.Out body = new BotWire.Out(payload.length + 8).uv(slot).u8(kind).raw(payload, 0, payload.length);
        BotWire.Out out = new BotWire.Out(body.size() + 8).frame(BotWire.control(OWN), body);
        return java.util.Arrays.copyOf(out.array(), out.size());
    }

    /** OWN kind 2 for {@code slot}, queued whatever the bound: a few bytes. Under the lock. */
    private void queueEnded(int slot) {
        byte[] f = ownFrame(slot, OwnTaps.ENDED, new byte[0]);
        queue.addLast(f);
        queued += f.length;
        wake.signalAll();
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

    /** A control frame {@code type} of {@code kind} then {@code body}, queued whole. */
    private void offer(int type, int kind, byte[] body) {
        BotWire.Out out = new BotWire.Out(body.length + 12);
        out.uv(BotWire.control(type)).uv(body.length + 1L).u8(kind).raw(body, 0, body.length);
        byte[] f = java.util.Arrays.copyOf(out.array(), out.size());
        lock.lock();
        try {
            if (dead || failing || reseed) {
                return;
            }
            if (queued + f.length > QUEUE_BYTES) {
                dropQueue();
                return;
            }
            queue.addLast(f);
            queued += f.length;
            if (queue.size() == 1) {
                wake.signalAll();
            }
        } finally {
            lock.unlock();
        }
    }

    /** A control frame of the link's own, queued whatever the bound: few and small. */
    private void control(int type, BotWire.Out body) {
        BotWire.Out out = new BotWire.Out(body.size() + 8).frame(BotWire.control(type), body);
        lock.lock();
        try {
            if (dead) {
                return;
            }
            queue.addLast(java.util.Arrays.copyOf(out.array(), out.size()));
            queued += out.size();
            wake.signalAll();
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
                if (f.type() != BotWire.PING && f.type() != BotWire.PONG && controls.take() > 0) {
                    throw new BotWire.ProtocolException(BotWire.TOO_MANY, "too many frames: at most " + CONTROL_REFILL
                            + " a second, " + CONTROL_BURST + " at once");
                }
                switch (f.type()) {
                    case WATCH -> watch(p.uvInt(Integer.MAX_VALUE));
                    case MSG -> message(f.payload());
                    case INTEREST -> interest(p);
                    case TOKEN -> renew(verify(p.str(MapToken.MAX_LENGTH)));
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
        } else {
            links.hub.watch(watcher, number);
        }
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
     * {"op": "peek", "key"}}, or a staff page's {@code {"op": "follow", "name"}}, a null name for none.
     */
    private void message(byte[] payload) throws BotWire.ProtocolException {
        JsonNode m;
        try {
            m = links.mapper.readTree(payload);
        } catch (RuntimeException e) {
            throw new BotWire.ProtocolException(BotWire.PROTOCOL_ERROR, "MSG is a JSON object");
        }
        MapHub.Watcher w = watcher;
        if (w == null) {
            throw new BotWire.ProtocolException(BotWire.PROTOCOL_ERROR, "MSG before WATCH");
        }
        switch (m.path("op").asString("")) {
            case "inspect" -> links.hub.inspect(w, m.path("key").asLong(-1));
            case "inspectNamed" -> links.hub.inspectNamed(w, m.path("name").asString(""));
            case "peek" -> links.hub.peek(w, m.path("key").asLong(-1));
            case "follow" -> {
                String name = m.hasNonNull("name") ? m.get("name").asString() : null;
                MapToken t = token;
                if (name != null && !t.mayFollow(name)) {
                    event("character", links.mapper.writeValueAsString(java.util.Map.of("name", name, "denied", true)));
                    return;
                }
                following = name;
                links.hub.follow(w, name, t.group());
            }
            default -> throw new BotWire.ProtocolException(BotWire.PROTOCOL_ERROR, "no MSG op " + m.path("op"));
        }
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
        boolean scope = !t.characters().equals(was.characters()) || t.group() != was.group() || t.chat() != was.chat()
                || t.pms() != was.pms() || t.details() != was.details();
        if (!t.characters().equals(was.characters())) {
            asked(world);
        }
        if (scope && watcher != null) {
            links.hub.leave(watcher);
            watcher = join(world);
            if (following != null) {
                if (t.mayFollow(following)) {
                    links.hub.follow(watcher, following, t.group());
                } else {
                    event("character", links.mapper.writeValueAsString(java.util.Map.of("name", following, "denied", true)));
                    following = null;
                }
            }
        } else if (following != null && watcher != null && !t.mayFollow(following)) {
            links.hub.follow(watcher, null, t.group());
            event("character", links.mapper.writeValueAsString(java.util.Map.of("name", following, "denied", true)));
            following = null;
        }
    }

    // ---- the writer ----

    private void writeLoop() {
        BotWire.Out out = new BotWire.Out(64 * 1024);
        try {
            while (true) {
                boolean seed = false;
                lock.lock();
                try {
                    while (queue.isEmpty() && !dead && !(reseed && !failing)) {
                        wake.await();
                    }
                    if (dead && queue.isEmpty()) {
                        return;
                    }
                    while (!queue.isEmpty() && out.size() < 256 * 1024) {
                        byte[] f = queue.pollFirst();
                        queued -= f.length;
                        out.raw(f, 0, f.length);
                    }
                    if (out.size() == 0 && reseed && !failing) {
                        reseed = false;
                        seed = true;
                        for (int s = 0; s < streams.length; s++) {
                            if (streams[s] == STREAM_BROKEN) {
                                streams[s] = STREAM_NONE;
                                queueEnded(s);
                            }
                        }
                    }
                } finally {
                    lock.unlock();
                }
                if (seed) {
                    MapHub.Watcher w = watcher;
                    if (w != null && world >= 0) {
                        links.hub.watch(w, world);
                        viewer.reseed();
                        OwnTaps t = links.taps(world);
                        if (t != null) {
                            t.due(viewer);
                        }
                    }
                    continue;
                }
                if (out.size() > 0) {
                    pipe.write(out.array(), out.size());
                    links.transport.writtenBytes.add(out.size());
                    out.reset();
                    if (queueEmpty()) {
                        pipe.flush();
                    }
                }
                if (failing && queueEmpty()) {
                    pipe.flush();
                    end();
                    return;
                }
            }
        } catch (InterruptedException e) {
            Thread.currentThread().interrupt();
        } catch (IOException | RuntimeException e) {
            endedBy("write failed: " + e);
            end();
        }
    }

    private boolean queueEmpty() {
        lock.lock();
        try {
            return queue.isEmpty();
        } finally {
            lock.unlock();
        }
    }

    // ---- ending ----

    private void endedBy(String why) {
        var _ = endedBy.compareAndSet(null, why);
    }

    /** Ends the link with ERROR, after what waits for it. Any thread. */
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
            queue.addLast(java.util.Arrays.copyOf(f.array(), f.size()));
            wake.signalAll();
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
        pipe.close();
        lock.lock();
        try {
            wake.signalAll();
        } finally {
            lock.unlock();
        }
    }

    /** The reader is done: the hub lets the link go, and so do the counts. */
    private void lost() {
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
