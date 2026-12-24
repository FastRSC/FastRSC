package fastrsc.web.map;

import fastrsc.map.FeedWorld;
import java.io.ByteArrayOutputStream;
import java.net.URI;
import java.net.http.HttpClient;
import java.net.http.WebSocket;
import java.nio.ByteBuffer;
import java.nio.charset.StandardCharsets;
import java.time.Duration;
import java.util.ArrayList;
import java.util.List;
import java.util.Map;
import java.util.concurrent.CompletableFuture;
import java.util.concurrent.CompletionStage;
import java.util.concurrent.CopyOnWriteArrayList;
import java.util.concurrent.TimeUnit;
import java.util.function.Consumer;
import java.util.function.Function;
import java.util.function.IntFunction;
import openrsc.livemap.live.WorldWire;
import org.jspecify.annotations.Nullable;
import org.slf4j.Logger;
import org.slf4j.LoggerFactory;
import tools.jackson.databind.JsonNode;
import tools.jackson.databind.ObjectMapper;
import tools.jackson.databind.node.ObjectNode;

/**
 * The website's own view of each world (docs/2026-11-24-world-map.md §7.7): a map link to the JVM that serves it, signed
 * in by the website's own token ({@code site}), whose audience is sent the world's rows whole, applied to the world's
 * {@link FeedWorld} for the home page's cards and counts ({@link WorldsEndpoint}, {@link RealmCard3d}), which scope them
 * as the public's themselves. A link that ends empties its world and is opened again, after a wait that doubles from a
 * second to {@link #MAX_BACKOFF_MS}. Thread-safe.
 */
public final class SiteWorlds implements AutoCloseable {

    private static final Logger LOG = LoggerFactory.getLogger(SiteWorlds.class);

    /** The map link's subprotocol. */
    static final String SUBPROTOCOL = "fastrsc-map.1";

    static final long MAX_BACKOFF_MS = 30_000;
    private static final byte[] PREAMBLE = {'F', 'R', 'B', 'T', 2};
    private static final int HELLO = 0;
    private static final int WELCOME = 1;
    private static final int PING = 7;
    private static final int ERROR = 9;
    private static final int WATCH = 16;
    private static final int MAP = 17;
    private static final int MSG = 18;
    private static final int TOKEN = 21;
    private static final int MAX_FRAME = 16 << 20;

    private final List<FeedWorld> worlds = new ArrayList<>();
    private final List<Link> links = new ArrayList<>();
    private final List<Consumer<FeedWorld>> listeners = new CopyOnWriteArrayList<>();
    private final HttpClient http = HttpClient.newBuilder().connectTimeout(Duration.ofSeconds(10)).build();
    private volatile boolean closing;
    private final ObjectMapper mapper = new ObjectMapper();
    /** The asks waiting for their answers, by id ({@link #ask}). */
    private final Map<Long, CompletableFuture<JsonNode>> asks = new java.util.concurrent.ConcurrentHashMap<>();
    private final java.util.concurrent.atomic.AtomicLong askIds = new java.util.concurrent.atomic.AtomicLong();

    /** The most asks waiting for their answers at once. */
    public static final int ASKS_MOST = 64;

    /**
     * @param realms each world's realm, by number, in the order the worlds are listed
     * @param url world {@code n}'s link URL, null while no JVM endpoint serves it
     * @param token the website's own token of a realm, minted afresh at each ask
     */
    public SiteWorlds(Map<Integer, String> realms, IntFunction<@Nullable String> url, Function<String, String> token) {
        for (Map.Entry<Integer, String> e : realms.entrySet()) {
            FeedWorld w = new FeedWorld(e.getKey());
            worlds.add(w);
            links.add(new Link(w, e.getValue(), url, token));
        }
        for (Link l : links) {
            Thread.ofVirtual().name("site link " + l.world.number()).start(l::run);
        }
    }

    /** The worlds, in the order listed. */
    public List<FeedWorld> worlds() {
        return List.copyOf(worlds);
    }

    /** Runs {@code changed} with each world after a frame of it was applied, until the returned stop is run. */
    public Runnable listen(Consumer<FeedWorld> changed) {
        listeners.add(changed);
        return () -> listeners.remove(changed);
    }

    /**
     * {@code msg}, a map link's MSG, asked of the JVM serving realm {@code realm}, over the link of world {@code world}
     * where it is up, else of another world of the realm: its {@code id} set, answered by the first event {@code event}
     * of that id, its {@code d}. Null where no link of the realm is up, or {@link #ASKS_MOST} wait. The caller times it
     * out, which lets it go.
     */
    public @Nullable CompletableFuture<JsonNode> ask(String realm, int world, String event, ObjectNode msg) {
        Link to = null;
        for (Link l : links) {
            if (l.realm.equals(realm) && l.up() && (to == null || l.world.number() == world)) {
                to = l;
            }
        }
        if (to == null || asks.size() >= ASKS_MOST) {
            return null;
        }
        long id = askIds.incrementAndGet();
        msg.put("id", id);
        CompletableFuture<JsonNode> answer = new CompletableFuture<>();
        asks.put(id, answer);
        answer.whenComplete((v, e) -> asks.remove(id));
        if (!to.message(event, mapper.writeValueAsBytes(msg))) {
            answer.cancel(false);
            return null;
        }
        return answer;
    }

    /** An event of a link: an ask's answer where it is one. */
    private void event(byte[] b, int off, int len) {
        JsonNode m;
        try {
            m = mapper.readTree(new String(b, off, len, StandardCharsets.UTF_8));
        } catch (RuntimeException e) {
            return;
        }
        JsonNode d = m.path("d");
        if (!d.path("id").isNumber()) {
            return;
        }
        CompletableFuture<JsonNode> a = asks.get(d.path("id").asLong());
        if (a != null) {
            a.complete(d);
        }
    }

    private void changed(FeedWorld w) {
        for (Consumer<FeedWorld> l : listeners) {
            try {
                l.accept(w);
            } catch (RuntimeException e) {
                LOG.warn("world {}: a listener failed", w.number(), e);
            }
        }
    }

    @Override
    public void close() {
        closing = true;
        for (Link l : links) {
            l.stop();
        }
    }

    /** One world's link, opened again whenever it ends. */
    private final class Link implements WebSocket.Listener {
        final FeedWorld world;
        private final String realm;
        private final IntFunction<@Nullable String> url;
        private final Function<String, String> token;
        private final ByteArrayOutputStream in = new ByteArrayOutputStream();
        private WorldWire.Decoder decoder = new WorldWire.Decoder();
        private final CompletableFuture<Void> ended = new CompletableFuture<>();
        private volatile @Nullable WebSocket socket;
        private volatile CompletableFuture<Void> done = new CompletableFuture<>();
        private volatile int renewS;
        private volatile int heartbeatS;
        private final Object sending = new Object();
        private volatile boolean welcomed;

        Link(FeedWorld world, String realm, IntFunction<@Nullable String> url, Function<String, String> token) {
            this.world = world;
            this.realm = realm;
            this.url = url;
            this.token = token;
        }

        void run() {
            long backoff = 1_000;
            while (!closing) {
                String u = url.apply(world.number());
                if (u != null) {
                    try {
                        session(URI.create(u));
                        backoff = 1_000;
                    } catch (RuntimeException e) {
                        LOG.debug("world {}: the site link failed: {}", world.number(), e.toString());
                    }
                    changed(world, world.lost());
                }
                if (closing) {
                    return;
                }
                try {
                    Thread.sleep(backoff);
                } catch (InterruptedException e) {
                    return;
                }
                backoff = Math.min(MAX_BACKOFF_MS, backoff * 2);
            }
        }

        /** One link, from its opening to its end. */
        private void session(URI uri) {
            done = new CompletableFuture<>();
            welcomed = false;
            in.reset();
            decoder = new WorldWire.Decoder();
            renewS = 0;
            WebSocket ws = http.newWebSocketBuilder()
                    .subprotocols(SUBPROTOCOL)
                    .connectTimeout(Duration.ofSeconds(10))
                    .buildAsync(uri, this)
                    .join();
            socket = ws;
            ByteArrayOutputStream hello = new ByteArrayOutputStream();
            hello.writeBytes(PREAMBLE);
            frame(hello, HELLO, cat(str("fastrsc-site"), str(token.apply(realm)), uv(0)));
            send(ws, hello.toByteArray());
            long lastPing = System.nanoTime();
            long lastToken = System.nanoTime();
            try {
                while (!done.isDone() && !closing) {
                    try {
                        done.get(1, TimeUnit.SECONDS);
                    } catch (java.util.concurrent.TimeoutException e) {
                        // a second gone: time to ping or renew?
                    }
                    long now = System.nanoTime();
                    int hb = heartbeatS;
                    if (hb > 0 && now - lastPing > TimeUnit.SECONDS.toNanos(hb)) {
                        lastPing = now;
                        sendFrame(ws, PING, uv(now & 0x7FFFFFFF));
                    }
                    int r = renewS;
                    if (r > 0 && now - lastToken > TimeUnit.SECONDS.toNanos(r)) {
                        lastToken = now;
                        sendFrame(ws, TOKEN, str(token.apply(realm)));
                    }
                }
            } catch (InterruptedException e) {
                Thread.currentThread().interrupt();
            } catch (java.util.concurrent.ExecutionException e) {
                throw new IllegalStateException(e.getCause());
            } finally {
                welcomed = false;
                ws.abort();
                socket = null;
            }
        }

        boolean up() {
            return socket != null && welcomed;
        }

        /** A MSG sent, whole; false where the link is not up or the send failed. */
        boolean message(String event, byte[] json) {
            WebSocket ws = socket;
            if (ws == null || !welcomed) {
                return false;
            }
            try {
                sendFrame(ws, MSG, json);
                return true;
            } catch (RuntimeException e) {
                LOG.debug("world {}: a {} ask not sent: {}", world.number(), event, e.toString());
                return false;
            }
        }

        void stop() {
            done.complete(null);
            WebSocket ws = socket;
            if (ws != null) {
                ws.abort();
            }
        }

        @Override
        public CompletionStage<?> onBinary(WebSocket ws, ByteBuffer data, boolean last) {
            byte[] b = new byte[data.remaining()];
            data.get(b);
            in.writeBytes(b);
            try {
                read(ws);
            } catch (RuntimeException e) {
                done.completeExceptionally(e);
                return null;
            }
            ws.request(1);
            return null;
        }

        @Override
        public CompletionStage<?> onClose(WebSocket ws, int status, String reason) {
            done.complete(null);
            return null;
        }

        @Override
        public void onError(WebSocket ws, Throwable error) {
            done.completeExceptionally(error);
        }

        /** Each whole frame read so far, taken out of {@link #in}. */
        private void read(WebSocket ws) {
            byte[] b = in.toByteArray();
            int at = 0;
            while (true) {
                int[] p = {at};
                long head = varint(b, p);
                if (head < 0) {
                    break;
                }
                long len = varint(b, p);
                if (len < 0) {
                    break;
                }
                if (len > MAX_FRAME) {
                    throw new IllegalStateException("a frame of " + len + " bytes");
                }
                if (b.length - p[0] < len) {
                    break;
                }
                control(ws, (int) head, b, p[0], (int) len);
                at = p[0] + (int) len;
            }
            in.reset();
            in.write(b, at, b.length - at);
        }

        private void control(WebSocket ws, int head, byte[] b, int off, int len) {
            if ((head & 1) == 0) {
                throw new IllegalStateException("DATA on a map link");
            }
            switch (head >> 1) {
                case WELCOME -> {
                    int[] p = {off};
                    varint(b, p);
                    p[0] += (int) varint(b, p);
                    for (long n = varint(b, p); n > 0; n--) {
                        varint(b, p);
                    }
                    heartbeatS = (int) varint(b, p);
                    renewS = (int) varint(b, p);
                    sendFrame(ws, WATCH, uv(world.number()));
                    welcomed = true;
                }
                case MAP -> {
                    if (len > 0 && b[off] == 0) {
                        WorldWire.Frame f = decoder.decode(b, off + 1, len - 1);
                        changed(world, world.apply(f, System.currentTimeMillis()));
                    } else if (len > 0 && b[off] == 1) {
                        event(b, off + 1, len - 1);
                    }
                }
                case ERROR -> {
                    int[] p = {off};
                    long code = varint(b, p);
                    int n = (int) varint(b, p);
                    throw new IllegalStateException(
                            "ERROR " + code + " " + new String(b, p[0], n, StandardCharsets.UTF_8));
                }
                default -> {}
            }
        }

        private void changed(FeedWorld w, FeedWorld.Change change) {
            if (!change.empty()) {
                SiteWorlds.this.changed(w);
            }
        }

        private void sendFrame(WebSocket ws, int type, byte[] body) {
            ByteArrayOutputStream out = new ByteArrayOutputStream();
            frame(out, type, body);
            send(ws, out.toByteArray());
        }

        private void send(WebSocket ws, byte[] bytes) {
            synchronized (sending) {
                ws.sendBinary(ByteBuffer.wrap(bytes), true).join();
            }
        }
    }

    private static void frame(ByteArrayOutputStream out, int type, byte[] body) {
        out.writeBytes(uv(type << 1 | 1));
        out.writeBytes(uv(body.length));
        out.writeBytes(body);
    }

    private static byte[] uv(long v) {
        ByteArrayOutputStream out = new ByteArrayOutputStream();
        while ((v & ~0x7FL) != 0) {
            out.write((int) ((v & 0x7F) | 0x80));
            v >>>= 7;
        }
        out.write((int) v);
        return out.toByteArray();
    }

    private static byte[] str(String s) {
        byte[] b = s.getBytes(StandardCharsets.UTF_8);
        return cat(uv(b.length), b);
    }

    private static byte[] cat(byte[]... parts) {
        ByteArrayOutputStream out = new ByteArrayOutputStream();
        for (byte[] p : parts) {
            out.writeBytes(p);
        }
        return out.toByteArray();
    }

    /** The unsigned varint at {@code at[0]}, {@code at[0]} moved past it; -1 for one not whole yet. */
    private static long varint(byte[] b, int[] at) {
        long v = 0;
        for (int shift = 0, i = at[0]; i < b.length; shift += 7, i++) {
            if (shift > 56) {
                throw new IllegalStateException("a varint past 64 bits");
            }
            v |= (long) (b[i] & 0x7F) << shift;
            if (b[i] >= 0) {
                at[0] = i + 1;
                return v;
            }
        }
        return -1;
    }
}
