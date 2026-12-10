package fastrsc.web;

import fastrsc.server.net.LinkRouter;
import fastrsc.server.net.MapEndpoint;
import java.io.IOException;
import java.net.ServerSocket;
import java.net.Socket;
import java.net.URI;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.function.LongFunction;
import java.util.function.Supplier;
import org.jspecify.annotations.Nullable;

/**
 * The worlds a test's website and pages read, as the deployment serves them: each JVM's endpoint of map links ({@link
 * MapEndpoint}, {@code /ws/<name>}) behind one origin ({@link LinkRouter}), each world fed by {@code e2e/fakes.py}, the
 * tokens checked with the keys of the website's database. The website reaches them at {@link #origin}, its {@code
 * link_origin}.
 */
final class FakeWorlds implements AutoCloseable {

    private final LongFunction<byte @Nullable []> keys;
    private final LinkRouter router;
    private final Map<String, MapEndpoint> endpoints = new LinkedHashMap<>();
    private final List<Process> feeds = new ArrayList<>();

    /** The keys of {@code fixture}'s database, once it is made. */
    FakeWorlds(Supplier<WebFixture> fixture) throws IOException {
        this(id -> fixture.get().operator.deployment().mapTokenSecret(id));
    }

    FakeWorlds(LongFunction<byte @Nullable []> keys) throws IOException {
        this.keys = keys;
        this.router = new LinkRouter();
    }

    /** {@code link_origin} for a website reading these worlds. */
    String origin() {
        return "ws://127.0.0.1:" + router.port();
    }

    /** The JVM endpoint {@code link} of {@code realm}: the worlds table's {@code link} of its worlds. */
    MapEndpoint endpoint(String link, String realm) throws IOException {
        MapEndpoint e = endpoints.get(link);
        if (e == null) {
            e = new MapEndpoint(realm, link, keys, line -> {});
            endpoints.put(link, e);
            router.route(link, e.port());
        }
        return e;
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
        endpoint(link, realm).read(world, URI.create("http://127.0.0.1:" + port + "/"));
        return port;
    }

    @Override
    public void close() {
        endpoints.values().forEach(MapEndpoint::close);
        feeds.forEach(Process::destroy);
        try {
            router.close();
        } catch (IOException e) {
            // closing anyway
        }
    }
}
