package fastrsc.web;

import fastrsc.backbone.Database;
import fastrsc.backbone.HostedOwners;
import fastrsc.map.FeedWorld;
import fastrsc.server.feed.OwnTaps;
import fastrsc.server.net.FakeBots;
import fastrsc.server.net.LinkRouter;
import fastrsc.server.net.MapEndpoint;
import fastrsc.server.net.MapLinks;
import java.io.IOException;
import java.net.ServerSocket;
import java.net.Socket;
import java.net.URI;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.HashSet;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.Objects;
import java.util.Set;
import java.util.function.Consumer;
import java.util.function.LongFunction;
import java.util.function.Supplier;
import org.jspecify.annotations.Nullable;
import tools.jackson.databind.JsonNode;
import tools.jackson.databind.node.ArrayNode;

/**
 * The worlds a test's website and pages read, as the deployment serves them: each JVM's endpoint of map links ({@link
 * MapEndpoint}, {@code /ws/<name>}) behind one origin ({@link LinkRouter}), each world fed by {@code e2e/fakes.py}, the
 * tokens checked with the keys of the website's database. The website reaches them at {@link #origin}, its {@code
 * link_origin}.
 *
 * <p>For the Rust site ({@link RustSite}) the game process is Rust's too ({@link RustWorlds}): its endpoints and its own
 * routes, which the Rust site reads, on one port, the origin; the tokens checked with the keys of the database the
 * fixture gives it. What a test gives an endpoint (a world's rows, its owner taps, its memory, its owners' watch, its
 * bots) goes to that process's.
 */
final class FakeWorlds implements AutoCloseable {

    private final LongFunction<byte @Nullable []> keys;
    private final @Nullable LinkRouter router;
    private final @Nullable RustWorlds rust;
    private final Map<String, MapEndpoint> endpoints = new LinkedHashMap<>();
    private final Set<String> rustEndpoints = new HashSet<>();
    private final List<Process> feeds = new ArrayList<>();
    /** The worlds published on this JVM's endpoints, by endpoint and number. */
    private final Map<String, FeedWorld> published = new LinkedHashMap<>();
    private final List<AutoCloseable> closing = new ArrayList<>();
    /** Each world read from a feed: its endpoint's {@link FeedWorld} in this JVM, its endpoint's name in Rust's. */
    private final Map<Integer, FeedWorld> read = new LinkedHashMap<>();
    private final Map<Integer, String> readOn = new LinkedHashMap<>();

    /** The keys of {@code fixture}'s database, once it is made. */
    FakeWorlds(Supplier<WebFixture> fixture) throws IOException {
        this(id -> fixture.get().operator.deployment().mapTokenSecret(id));
    }

    FakeWorlds(LongFunction<byte @Nullable []> keys) throws IOException {
        this.keys = keys;
        if (RustSite.on()) {
            try {
                rust = new RustWorlds();
            } catch (Exception e) {
                throw new IOException(e);
            }
            router = null;
        } else {
            rust = null;
            router = new LinkRouter();
        }
    }

    /** {@code link_origin} for a website reading these worlds. */
    String origin() {
        return rust != null ? rust.origin() : "ws://127.0.0.1:" + Objects.requireNonNull(router).port();
    }

    /** The JVM endpoint {@code link} of {@code realm}: the worlds table's {@code link} of its worlds. */
    MapEndpoint endpoint(String link, String realm) throws IOException {
        if (rust != null) {
            throw new IllegalStateException("the Rust game process's endpoints are its own: " + link);
        }
        MapEndpoint e = endpoints.get(link);
        if (e == null) {
            e = new MapEndpoint(realm, link, keys, line -> {});
            endpoints.put(link, e);
            Objects.requireNonNull(router).route(link, e.port());
        }
        return e;
    }

    /** The endpoint {@code link} of {@code realm} in the Rust game process, made at its first use. */
    private RustWorlds rustEndpoint(String link, String realm) throws Exception {
        RustWorlds r = Objects.requireNonNull(rust);
        if (rustEndpoints.add(link)) {
            r.endpoint(link, realm);
        }
        return r;
    }

    /** World {@code world} of {@code realm} on the JVM endpoint {@code link}, its rows as the test publishes them. */
    void world(String link, String realm, int world) throws Exception {
        if (rust != null) {
            rustEndpoint(link, realm).world(link, world);
        } else {
            published.put(link + " " + world, endpoint(link, realm).world(world));
        }
    }

    /** {@code frame}, a feed frame, applied to world {@code world} of the endpoint {@code link} and sent to its viewers. */
    void publish(String link, String realm, int world, JsonNode frame) throws Exception {
        if (rust != null) {
            rustEndpoint(link, realm).publish(link, world, frame);
        } else {
            endpoint(link, realm).publish(published(link, world), frame);
        }
    }

    /** Has {@code asker} take the players world {@code world}'s viewers on the endpoint {@code link} inspect, as they change. */
    void askWith(String link, String realm, int world, Consumer<Set<Long>> asker) throws Exception {
        if (rust != null) {
            rustEndpoint(link, realm).askWith(link, world, asker);
        } else {
            published(link, world).askWith(asker);
        }
    }

    private FeedWorld published(String link, int world) {
        return Objects.requireNonNull(published.get(link + " " + world), "no world " + world + " published on " + link);
    }

    /** {@code taps}, a world's owner taps, from now on what the endpoint {@code link}'s INTERESTs ask of its world. */
    void tap(String link, String realm, OwnTaps taps) throws Exception {
        if (rust != null) {
            rustEndpoint(link, realm).tap(link, taps.world(), taps);
        } else {
            endpoint(link, realm).tap(taps);
        }
    }

    /** The owners' watch of the realm of id {@code realmId}'s bots in {@code db} on the endpoint {@code link}, until closed. */
    void owners(String link, String realm, short realmId, Database db) throws Exception {
        if (rust != null) {
            rustEndpoint(link, realm).owners(link, realmId);
        } else {
            HostedOwners o = HostedOwners.start(db, realmId, line -> {});
            closing.add(o);
            endpoint(link, realm).owners(o);
        }
    }

    /** {@code bots} watched on the endpoint {@code link}'s map links, and its memory asks answered ({@link FakeBots}), until closed. */
    void bots(String link, String realm, List<FakeBots.Bot> bots) throws Exception {
        if (rust != null) {
            ArrayNode list = WebFixture.MAPPER.createArrayNode();
            for (FakeBots.Bot b : bots) {
                list.addObject().put("name", b.name()).put("world", b.world()).put("state", b.state()).put("why", b.why());
            }
            FakeBots memory = new FakeBots(bots);
            closing.add(memory);
            rustEndpoint(link, realm).memory(link, memory::memory);
            Objects.requireNonNull(rust).bots(link, list);
        } else {
            closing.add(new FakeBots(endpoint(link, realm), bots));
        }
    }

    /** What answers the website's asks of kept memory of the JVM endpoint {@code link} of {@code realm} from now on. */
    void memory(String link, String realm, MapLinks.Memory m) throws Exception {
        if (rust != null) {
            rustEndpoint(link, realm).memory(link, m);
        } else {
            endpoint(link, realm).memory(m);
        }
    }

    /**
     * World {@code world} of {@code realm} on the JVM endpoint {@code link}, fed by {@code e2e/fakes.py} with {@code args}
     * more: the fake's port.
     */
    int feed(String link, String realm, int world, String... args) throws Exception {
        int port;
        try (ServerSocket s = new ServerSocket(0)) {
            port = s.getLocalPort();
        }
        List<String> cmd = new ArrayList<>(List.of("python3", "-I",
                Path.of("frontend/e2e/fakes.py").toAbsolutePath().toString(), String.valueOf(port), String.valueOf(world),
                realm, "640"));
        cmd.addAll(List.of(args));
        feeds.add(new ProcessBuilder(cmd)
                .redirectOutput(ProcessBuilder.Redirect.DISCARD)
                .redirectError(ProcessBuilder.Redirect.DISCARD)
                .start());
        int p = port;
        WebFixture.eventually(() -> {
            try (Socket _ = new Socket("127.0.0.1", p)) {
                return true;
            } catch (Exception e) {
                return false;
            }
        }, 15_000, "the feed of world " + world + " up");
        if (rust != null) {
            rustEndpoint(link, realm).read(link, world, port);
            readOn.put(world, link);
        } else {
            read.put(world, endpoint(link, realm).read(world, URI.create("http://127.0.0.1:" + port + "/")));
        }
        return port;
    }

    /** The key of the player {@code name} of world {@code world} as its endpoint has read it from its feed; -1 for none. */
    long playerNamed(int world, String name) throws Exception {
        if (rust != null) {
            return rust.playerNamed(Objects.requireNonNull(readOn.get(world), "no feed of world " + world), world, name);
        }
        return Objects.requireNonNull(read.get(world), "no feed of world " + world).playerNamed(name);
    }

    @Override
    public void close() {
        for (AutoCloseable c : closing.reversed()) {
            try {
                c.close();
            } catch (Exception e) {
                // closing anyway
            }
        }
        endpoints.values().forEach(MapEndpoint::close);
        if (rust != null) {
            rust.close();
        }
        feeds.forEach(Process::destroy);
        try {
            if (router != null) {
                router.close();
            }
        } catch (IOException e) {
            // closing anyway
        }
    }
}
