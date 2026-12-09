package fastrsc.web.map;

import java.io.BufferedInputStream;
import java.io.BufferedReader;
import java.io.IOException;
import java.io.InputStream;
import java.io.InputStreamReader;
import java.net.URI;
import java.net.http.HttpClient;
import java.net.http.HttpRequest;
import java.net.http.HttpResponse;
import java.nio.charset.StandardCharsets;
import java.time.Duration;
import java.util.ArrayList;
import java.util.List;
import java.util.Map;
import java.util.Set;
import java.util.concurrent.CancellationException;
import java.util.concurrent.CompletableFuture;
import java.util.concurrent.ExecutionException;
import java.util.concurrent.atomic.AtomicReference;
import openrsc.livemap.live.WorldWire;
import org.jspecify.annotations.Nullable;
import org.slf4j.Logger;
import org.slf4j.LoggerFactory;
import tools.jackson.core.JacksonException;
import tools.jackson.databind.JsonNode;
import tools.jackson.databind.ObjectMapper;

/**
 * Reads one world's feed, with the token, on a thread of its own for as long as it runs, applying
 * each frame to the world, telling the feed the players whose details the world watches ({@link FeedWorld#watch}) and
 * those whose views it follows ({@link FeedWorld#view(Set)}) as a watch naming the connection's reader, again for each
 * new connection, binary ({@link #BINARY}) or the JSON lines a feed asked for them sends, and publishing what changed to the hub. A feed that cannot be reached, refuses the token,
 * sends a frame that does not read or goes quiet for {@link #QUIET} is dropped: the world is emptied for its viewers,
 * and the feed asked again after a wait that doubles from {@link #RETRY_MIN} to {@link #RETRY_MAX}, back to the least
 * once a connection has carried a full snapshot.
 */
public final class FeedClient implements AutoCloseable {

    private static final Logger LOG = LoggerFactory.getLogger(FeedClient.class);

    static final Duration RETRY_MIN = Duration.ofSeconds(1);
    static final Duration RETRY_MAX = Duration.ofSeconds(30);
    /** A feed sends a frame every sampled tick, 640 ms apart: this long without one is a feed gone. */
    static final Duration QUIET = Duration.ofSeconds(20);
    /** The binary feed's media type, which the feed answers with unless it was asked for its JSON. */
    static final String BINARY = "application/vnd.fastrsc.world-feed";
    /** The largest frame read: a full snapshot of a crowded world is well under a megabyte. */
    static final long MAX_FRAME = 64L << 20;

    private final FeedWorld world;
    private final WorldHub hub;
    private final URI uri;
    private final String token;
    private final ObjectMapper mapper;
    private final HttpClient http;
    private final Thread thread;
    private final AtomicReference<@Nullable InputStream> open = new AtomicReference<>();
    private final AtomicReference<@Nullable CompletableFuture<HttpResponse<InputStream>>> asking =
            new AtomicReference<>();
    private volatile boolean closing;
    /** The id the connection being read was given ({@code Feed-Reader}), which a watch names; null for none. */
    private volatile @Nullable String reader;
    /**
     * The keys the feed was last told to watch for {@link #reader}, and those whose views it was told to follow, null for
     * none told yet; the asking thread's.
     */
    private @Nullable Set<Long> told;

    private @Nullable Set<Long> toldViews;

    private @Nullable String toldReader;
    /** The reader whose feed refused a watch, asked nothing more; the asking thread's. */
    private @Nullable String refusedReader;

    private boolean watchRefused;
    private final java.util.concurrent.ExecutorService asks = java.util.concurrent.Executors.newSingleThreadExecutor(
            Thread.ofVirtual().name("world feed watch").factory());
    private volatile long lastFrameNanos;
    private volatile @Nullable String lastError;
    /** Whether the connection being read has brought a full snapshot; the reader thread's. */
    private boolean carried;

    /** Starts reading the feed served at {@code uri} for {@code world}. */
    public FeedClient(FeedWorld world, WorldHub hub, URI uri, String token, ObjectMapper mapper) {
        this.world = world;
        this.hub = hub;
        this.uri = uri.resolve("/v1/feed");
        this.token = token;
        this.mapper = mapper;
        this.http = HttpClient.newBuilder()
                .version(HttpClient.Version.HTTP_1_1)
                .connectTimeout(Duration.ofSeconds(5))
                .build();
        this.thread = Thread.ofVirtual().name("world feed " + world.number()).start(this::run);
        world.askWith(keys -> ask());
    }

    /** A watch's body: {@code views} only when it names any, so a feed that follows no view reads every other watch. */
    private static Map<String, Object> body(String reader, List<Long> players, List<Long> views) {
        Map<String, Object> b = new java.util.LinkedHashMap<>();
        b.put("reader", reader);
        b.put("players", players);
        if (!views.isEmpty()) {
            b.put("views", views);
        }
        return b;
    }

    /** The header a feed names a reader by, which its watch names. */
    static final String READER_HEADER = "Feed-Reader";

    /**
     * Tells the feed, on the asking thread, the world's watched keys and the keys whose views it follows, unless it was
     * told them for this reader.
     */
    private void ask() {
        if (closing) {
            return;
        }
        asks.execute(() -> {
            String r = reader;
            Set<Long> keys = world.watched();
            Set<Long> views = world.viewed();
            if (r == null
                    || r.equals(refusedReader)
                    || (r.equals(toldReader) && keys.equals(told) && views.equals(toldViews))
                    || closing) {
                return;
            }
            List<Long> sorted = new ArrayList<>(keys);
            java.util.Collections.sort(sorted);
            List<Long> sortedViews = new ArrayList<>(views);
            java.util.Collections.sort(sortedViews);
            HttpRequest req = HttpRequest.newBuilder(uri.resolve("/v1/feed/watch"))
                    .timeout(Duration.ofSeconds(10))
                    .header("Authorization", "Bearer " + token)
                    .header("Content-Type", "application/json")
                    .PUT(HttpRequest.BodyPublishers.ofString(
                            mapper.writeValueAsString(body(r, sorted, sortedViews)), StandardCharsets.UTF_8))
                    .build();
            try {
                HttpResponse<Void> answer = http.send(req, HttpResponse.BodyHandlers.discarding());
                switch (answer.statusCode()) {
                    case 204 -> {
                        toldReader = r;
                        told = keys;
                        toldViews = views;
                        world.takesWatch(true);
                    }
                    // A feed that takes no watch answers its GET-only stream's refusal.
                    case 405 -> {
                        refusedReader = r;
                        world.takesWatch(false);
                        if (!watchRefused) {
                            watchRefused = true;
                            LOG.warn("world {} feed at {}: it takes no watch; no details", world.number(), uri);
                        }
                    }
                    // The reader is gone: its connection's end, which a new one's ask follows.
                    case 404 -> {}
                    default ->
                        LOG.warn("world {} feed at {}: a watch answered {}", world.number(), uri, answer.statusCode());
                }
            } catch (IOException e) {
                LOG.warn("world {} feed at {}: a watch failed: {}", world.number(), uri, e.getMessage());
            } catch (InterruptedException e) {
                Thread.currentThread().interrupt();
            }
        });
    }

    /** Why the last connection ended; null while none has. */
    public @Nullable String lastError() {
        return lastError;
    }

    private void run() {
        Duration wait = RETRY_MIN;
        while (!closing) {
            carried = false;
            boolean unknown = false;
            try {
                read();
                lastError = "the feed ended";
            } catch (FeedWorld.UnknownFormat e) {
                lastError = e.getMessage();
                unknown = true;
            } catch (IOException | FeedWorld.BadFrame | JacksonException e) {
                lastError = e.getMessage() != null ? e.getMessage() : e.toString();
            } catch (RuntimeException e) {
                lastError = e.toString();
                LOG.warn("world {} feed at {}: reading it failed", world.number(), uri, e);
            } catch (InterruptedException e) {
                return;
            } finally {
                hub.publish(world, world.lost());
            }
            if (closing) {
                return;
            }
            if (unknown) {
                // Every frame would be misread; the feed is asked again only to see whether it has changed back.
                wait = RETRY_MAX;
                LOG.error(
                        "world {} feed at {}: {}; asking again in {} s",
                        world.number(),
                        uri,
                        lastError,
                        wait.toSeconds());
            } else {
                if (carried) {
                    wait = RETRY_MIN;
                }
                LOG.warn(
                        "world {} feed at {}: {}; asking again in {} s",
                        world.number(),
                        uri,
                        lastError,
                        wait.toSeconds());
            }
            try {
                Thread.sleep(wait);
            } catch (InterruptedException e) {
                return;
            }
            wait = min(wait.multipliedBy(2), RETRY_MAX);
        }
    }

    /** One connection until it ends, {@link #carried} set once it brings a full snapshot. */
    private void read() throws IOException, InterruptedException {
        HttpRequest req = HttpRequest.newBuilder(uri)
                .header("Authorization", "Bearer " + token)
                .GET()
                .build();
        lastFrameNanos = System.nanoTime();
        CompletableFuture<HttpResponse<InputStream>> answer =
                http.sendAsync(req, HttpResponse.BodyHandlers.ofInputStream());
        asking.set(answer);
        HttpResponse<InputStream> r;
        try {
            r = answer.get();
        } catch (CancellationException e) {
            throw new IOException("the feed did not answer in " + QUIET.toSeconds() + " s", e);
        } catch (ExecutionException e) {
            throw e.getCause() instanceof IOException io ? io : new IOException(e.getCause());
        } finally {
            asking.set(null);
        }
        try (InputStream body = r.body()) {
            if (r.statusCode() != 200) {
                throw new IOException(
                        switch (r.statusCode()) {
                            case 401 -> "the feed refused the token (401)";
                            case 503 -> "the feed has all the readers it takes (503)";
                            default -> "the feed answered " + r.statusCode();
                        });
            }
            open.set(body);
            if (closing) {
                return;
            }
            reader = r.headers().firstValue(READER_HEADER).orElse(null);
            world.takesWatch(reader != null);
            ask();
            lastFrameNanos = System.nanoTime();
            String type = r.headers().firstValue("Content-Type").orElse("");
            LOG.info("world {} feed at {}: reading {}", world.number(), uri, type);
            if (type.startsWith(BINARY)) {
                readBinary(body);
                return;
            }
            BufferedReader lines = new BufferedReader(new InputStreamReader(body, StandardCharsets.UTF_8));
            for (String line; (line = lines.readLine()) != null; ) {
                if (line.isBlank()) {
                    continue;
                }
                lastFrameNanos = System.nanoTime();
                JsonNode frame = mapper.readTree(line);
                FeedWorld.Change change = "views".equals(frame.path("e").asString(""))
                        ? world.views(FeedWorld.views(frame.path("d")))
                        : world.apply(frame, System.currentTimeMillis());
                carried |= world.live();
                hub.publish(world, change);
            }
        } finally {
            open.set(null);
            reader = null;
        }
    }

    /** The binary feed's frames, each after its length as a varint, until the stream ends. */
    private void readBinary(InputStream body) throws IOException {
        InputStream in = new BufferedInputStream(body, 1 << 16);
        WorldWire.Decoder decoder = new WorldWire.Decoder();
        byte[] buf = new byte[1 << 16];
        while (true) {
            long len = 0;
            int shift = 0;
            int c;
            do {
                c = in.read();
                if (c < 0) {
                    if (shift == 0) {
                        return;
                    }
                    throw new IOException("the feed ended inside a frame's length");
                }
                len |= (long) (c & 0x7F) << shift;
                shift += 7;
            } while ((c & 0x80) != 0 && shift < 35);
            if ((c & 0x80) != 0 || len > MAX_FRAME) {
                throw new FeedWorld.BadFrame("a frame of " + len + " bytes");
            }
            if (len > buf.length) {
                buf = new byte[(int) len];
            }
            if (in.readNBytes(buf, 0, (int) len) != len) {
                throw new IOException("the feed ended inside a frame");
            }
            lastFrameNanos = System.nanoTime();
            if (len > 0 && (buf[0] & 0xFF) == FeedWorld.VIEWS) {
                hub.publish(world, world.views(FeedWorld.views(buf, 0, (int) len)));
                continue;
            }
            WorldWire.Frame frame;
            try {
                frame = decoder.decode(buf, 0, (int) len);
            } catch (WorldWire.UnknownFormat e) {
                throw new FeedWorld.UnknownFormat(e.format());
            } catch (WorldWire.Malformed e) {
                throw new FeedWorld.BadFrame(e.getMessage());
            }
            FeedWorld.Change change = world.apply(frame, System.currentTimeMillis());
            carried |= world.live();
            hub.publish(world, change);
        }
    }

    /** Drops a connection that has gone {@link #QUIET}, answering or not; called now and then by the service. */
    void checkQuiet() {
        CompletableFuture<HttpResponse<InputStream>> waiting = asking.get();
        if (waiting != null && System.nanoTime() - lastFrameNanos > QUIET.toNanos()) {
            waiting.cancel(true);
        }
        InputStream in = open.get();
        if (in != null && System.nanoTime() - lastFrameNanos > QUIET.toNanos()) {
            LOG.warn("world {} feed at {}: no frame in {} s; dropping it", world.number(), uri, QUIET.toSeconds());
            closeQuietly(in);
        }
    }

    private static Duration min(Duration a, Duration b) {
        return a.compareTo(b) <= 0 ? a : b;
    }

    private static void closeQuietly(InputStream in) {
        try {
            in.close();
        } catch (IOException e) {
            // The reader's read fails either way.
        }
    }

    @Override
    public void close() {
        closing = true;
        CompletableFuture<HttpResponse<InputStream>> waiting = asking.get();
        if (waiting != null) {
            waiting.cancel(true);
        }
        InputStream in = open.get();
        if (in != null) {
            closeQuietly(in);
        }
        thread.interrupt();
        asks.shutdownNow();
        http.shutdownNow();
        try {
            thread.join(Duration.ofSeconds(5));
        } catch (InterruptedException e) {
            Thread.currentThread().interrupt();
        }
    }
}
