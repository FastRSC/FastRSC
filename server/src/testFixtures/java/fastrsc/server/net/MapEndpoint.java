package fastrsc.server.net;

import fastrsc.map.FeedWorld;
import fastrsc.map.MapHub;
import java.io.IOException;
import java.io.UncheckedIOException;
import java.net.InetAddress;
import java.net.URI;
import java.net.http.HttpClient;
import java.net.http.HttpRequest;
import java.net.http.HttpResponse;
import java.util.ArrayList;
import java.util.List;
import java.util.Set;
import java.util.concurrent.CompletableFuture;
import java.util.function.Consumer;
import java.util.function.LongFunction;
import java.util.stream.Stream;
import javax.net.ssl.SSLContext;
import org.jspecify.annotations.Nullable;
import tools.jackson.databind.JsonNode;
import tools.jackson.databind.ObjectMapper;
import tools.jackson.databind.json.JsonMapper;

/**
 * A JVM's WebSocket endpoint that serves map links alone (docs/2026-11-24-world-map.md §7), for a test of the pages that
 * read it: a bot transport of {@code realm} listening on loopback, its worlds' rows fed by the test, frame by frame
 * ({@link #publish}) or from a JSON-lines feed such as the web module's {@code e2e/fakes.py} ({@link #read}), whose
 * watch the hub's is passed on to. Tokens are checked with the keys {@code keys} gives by id.
 */
public final class MapEndpoint implements AutoCloseable {

    private static final ObjectMapper MAPPER = JsonMapper.builder().build();

    private final BotTransport transport;
    private final List<AutoCloseable> feeds = new ArrayList<>();
    private final HttpClient http = HttpClient.newHttpClient();

    /**
     * @param name the endpoint's name ({@code /ws/<name>}), as the worlds table's {@code link}
     * @param keys a map token key's secret by id; null for none
     */
    public MapEndpoint(String realm, String name, LongFunction<byte @Nullable []> keys, Consumer<String> log)
            throws IOException {
        this(realm, name, keys, log, TrustedPeers.NONE, Set.of());
    }

    /**
     * An endpoint that takes {@code peers}' word on who a link's client is, from the request headers named
     * {@code headers}.
     */
    public MapEndpoint(String realm, String name, LongFunction<byte @Nullable []> keys, Consumer<String> log,
            TrustedPeers peers, Set<String> headers) throws IOException {
        transport = new BotTransport(BotSettings.OFF, realm);
        transport.attach(new BotTransport.Hooks() {
            public int world() {
                return 0;
            }

            public byte[] configFrame() {
                return new byte[0];
            }

            public void reattach(Connection c, Consumer<Boolean> done) {
                done.accept(false);
            }

            public CompletableFuture<fastrsc.server.login.SessionTokens.Opens> tokenKind(byte[] hash) {
                return CompletableFuture.completedFuture(fastrsc.server.login.SessionTokens.Opens.of(fastrsc.server.login.SessionTokens.Kind.SESSION));
            }

            public void logOut(Connection c) {
                c.close();
            }

            public void log(String line) {
                log.accept(line);
            }

            public int clientVersion() {
                return 10009;
            }

            public byte[] mapLimits() {
                return new byte[0];
            }

            public int idleMs() {
                return 300_000;
            }

            public void onGameThread(Runnable r) {
                r.run();
            }

            public @Nullable Connection online(long hash) {
                return null;
            }

            public void queue(Connection c, Frame f) {}

            public CompletableFuture<byte[]> mapKey(long id) {
                return CompletableFuture.supplyAsync(() -> keys.apply(id));
            }

            public @Nullable SSLContext tls() {
                return null;
            }

            public boolean trustedPeer(InetAddress peer) {
                return false;
            }
        }, e -> {}, () -> 0);
        transport.listenWebSocket(InetAddress.getLoopbackAddress(), 0, name, peers, headers, Set.of());
    }

    public int port() {
        return transport.webSocketPort();
    }

    /** World {@code number}, from now on on the map: its rows as the test publishes them. */
    public FeedWorld world(int number) {
        FeedWorld w = new FeedWorld(number, false);
        transport.maps().attach(w);
        return w;
    }

    /** {@code taps}, its world's owner taps, from now on what the links' INTERESTs ask. */
    public void tap(fastrsc.server.feed.OwnTaps taps) {
        transport.maps().tap(taps);
    }

    /** What answers the website's asks of kept memory from now on ({@link MapLinks#memory}). */
    public void memory(MapLinks.Memory m) {
        transport.maps().memory(m);
    }

    /** What watches the owners' bots for the pages from now on ({@link MapLinks#owners}), unless one was given before. */
    public void owners(MapLinks.Owners o) {
        transport.maps().owners(() -> o);
    }

    /** The endpoint's map links. */
    MapLinks maps() {
        return transport.maps();
    }

    /** The endpoint's map hub, which its worlds' frames are published to. */
    public MapHub hub() {
        return transport.maps().hub();
    }

    /** {@code frame}, a feed frame as JSON, applied to {@code world} and sent to its viewers. */
    public void publish(FeedWorld world, JsonNode frame) {
        transport.maps().hub().publish(world, world.apply(frame, System.currentTimeMillis()));
    }

    /**
     * World {@code number} from now on read from the JSON-lines feed at {@code feed} ({@code GET /v1/feed}), the players
     * its viewers inspect watched there ({@code PUT /v1/feed/watch}); read again half a second after it ends or cannot
     * be reached, until closed.
     */
    public FeedWorld read(int number, URI feed) {
        FeedWorld w = world(number);
        Thread t = Thread.ofVirtual().name("map endpoint feed " + number).start(() -> {
            while (!Thread.currentThread().isInterrupted()) {
                try {
                    HttpResponse<Stream<String>> r = http.send(HttpRequest.newBuilder(feed.resolve("/v1/feed")).build(),
                            HttpResponse.BodyHandlers.ofLines());
                    String reader = r.headers().firstValue("Feed-Reader").orElse("");
                    java.util.function.Consumer<Set<Long>> ask = keys -> {
                        String body = "{\"reader\":\"" + reader + "\",\"players\":" + MAPPER.writeValueAsString(keys) + "}";
                        http.sendAsync(HttpRequest.newBuilder(feed.resolve("/v1/feed/watch"))
                                .PUT(HttpRequest.BodyPublishers.ofString(body)).build(),
                                HttpResponse.BodyHandlers.discarding());
                    };
                    w.askWith(ask);
                    ask.accept(w.watched());
                    r.body().forEach(line -> publish(w, MAPPER.readTree(line)));
                } catch (IOException | UncheckedIOException e) {
                    // the feed down: read again
                } catch (InterruptedException e) {
                    return;
                } finally {
                    transport.maps().hub().publish(w, w.lost());
                }
                try {
                    Thread.sleep(500);
                } catch (InterruptedException e) {
                    return;
                }
            }
        });
        feeds.add(t::interrupt);
        return w;
    }

    @Override
    public void close() {
        for (AutoCloseable f : feeds) {
            try {
                f.close();
            } catch (Exception e) {
                // closing anyway
            }
        }
        transport.close();
    }
}
