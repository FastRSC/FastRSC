package fastrsc.web.map;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertNotNull;
import static org.junit.jupiter.api.Assertions.assertTrue;

import com.sun.net.httpserver.HttpExchange;
import com.sun.net.httpserver.HttpServer;
import java.io.IOException;
import java.io.OutputStream;
import java.net.InetAddress;
import java.net.InetSocketAddress;
import java.net.URI;
import java.nio.charset.StandardCharsets;
import java.nio.file.Path;
import java.util.List;
import java.util.Set;
import java.util.concurrent.BlockingQueue;
import java.util.concurrent.CountDownLatch;
import java.util.concurrent.LinkedBlockingQueue;
import java.util.concurrent.TimeUnit;
import java.util.concurrent.atomic.AtomicInteger;
import java.util.stream.Collectors;
import openrsc.livemap.live.WorldWire;
import openrsc.livemap.stream.Viewer;
import org.junit.jupiter.api.AfterEach;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;
import tools.jackson.databind.JsonNode;
import tools.jackson.databind.ObjectMapper;
import tools.jackson.databind.json.JsonMapper;

/**
 * The feed client against an HTTP server that serves the feed's golden frames, binary or JSON: the token
 * sent, the world rebuilt and published, emptied when the feed ends, and the feed asked again.
 */
class FeedClientTest {

    private static final String TOKEN = "0123456789abcdef0123456789abcdef-feed";

    private HttpServer server;
    private FeedClient client;
    private final AtomicInteger connections = new AtomicInteger();
    private final BlockingQueue<String> auths = new LinkedBlockingQueue<>();

    @AfterEach
    void down() {
        if (client != null) {
            client.close();
        }
        server.stop(0);
    }

    private void serve(boolean holdOpen, CountDownLatch release) throws IOException {
        serve(holdOpen, release, false);
    }

    /** Serves the golden frames, the binary ones as fastrsc serves them by default when {@code binary}. */
    private void serve(boolean holdOpen, CountDownLatch release, boolean binary) throws IOException {
        List<byte[]> golden = binary
                ? GoldenFramesTest.goldenBinary()
                : GoldenFramesTest.golden().stream()
                        .map(l -> (l + "\n").getBytes(StandardCharsets.UTF_8))
                        .toList();
        server = HttpServer.create(new InetSocketAddress(InetAddress.getLoopbackAddress(), 0), 4);
        server.createContext("/v1/feed", x -> handle(x, golden, holdOpen && connections.get() == 0, release, binary));
        server.start();
    }

    private void handle(HttpExchange x, List<byte[]> golden, boolean hold, CountDownLatch release, boolean binary)
            throws IOException {
        connections.incrementAndGet();
        String auth = x.getRequestHeaders().getFirst("Authorization");
        auths.add(auth == null ? "none" : auth);
        try (x) {
            if (!("Bearer " + TOKEN).equals(auth)) {
                x.sendResponseHeaders(401, -1);
                return;
            }
            x.getResponseHeaders()
                    .set("Content-Type", binary ? FeedClient.BINARY : "application/x-ndjson; charset=utf-8");
            x.sendResponseHeaders(200, 0);
            try (OutputStream out = x.getResponseBody()) {
                for (byte[] frame : golden) {
                    out.write(frame);
                    out.flush();
                }
                if (hold) {
                    release.await(10, TimeUnit.SECONDS);
                }
            } catch (InterruptedException e) {
                Thread.currentThread().interrupt();
            }
        }
    }

    @Test
    void theWorldIsRebuiltAndEmptiedWhenTheFeedEnds() throws Exception {
        rebuiltAndEmptied(false);
    }

    @Test
    void theBinaryFeedIsReadAsTheJsonOneIs() throws Exception {
        rebuiltAndEmptied(true);
    }

    private void rebuiltAndEmptied(boolean binary) throws Exception {
        CountDownLatch release = new CountDownLatch(1);
        serve(true, release, binary);
        FeedWorld w = new FeedWorld(1);
        assertFalse(w.heard(), "a world made is unheard from, its players unknown");
        WorldHub hub =
                new WorldHub(List.of(w), ViewScope.NOTHING, JsonMapper.builder().build());
        Viewer staff = new Viewer(true);
        hub.join(Subs.of(staff.client), "token", WorldHub.FIRST);
        client = new FeedClient(
                w,
                hub,
                URI.create("http://127.0.0.1:" + server.getAddress().getPort()),
                TOKEN,
                JsonMapper.builder().build());
        assertEquals("Bearer " + TOKEN, auths.poll(5, TimeUnit.SECONDS));
        JsonNode chat = staff.next("chat");
        assertEquals(4, chat.get("lines").size(), "every frame was read and published");
        assertEquals(List.of(0L, 2L, 3L, 4L, 1L), w.keys("players"));
        assertTrue(w.live());
        assertTrue(w.heard(), "heard from once its full snapshot is read");

        release.countDown();
        JsonNode gone = staff.next("world");
        while (!gone.path("players").has("r")) {
            gone = staff.next("world");
        }
        assertEquals(5, gone.get("players").get("r").size(), "the world is emptied when its feed ends");
        assertTrue(auths.poll(5, TimeUnit.SECONDS) != null, "the feed is asked again");
        assertTrue(connections.get() >= 2);
    }

    /**
     * The service stopping takes the public ids before it closes its feeds, whose closing empties their worlds and ends
     * every login: the ids left for the next service are those its public viewers hold.
     */
    @Test
    void stoppingLeavesTheIdsTheFeedsClosingWouldEnd(@TempDir Path dir) throws Exception {
        CountDownLatch release = new CountDownLatch(1);
        serve(true, release, true);
        FeedWorld w = new FeedWorld(1);
        ObjectMapper mapper = JsonMapper.builder().build();
        WorldHub hub = new WorldHub(List.of(w), ViewScope.PUBLIC, mapper);
        client = new FeedClient(
                w, hub, URI.create("http://127.0.0.1:" + server.getAddress().getPort()), TOKEN, mapper);
        long until = System.nanoTime() + TimeUnit.SECONDS.toNanos(5);
        while (w.chat().isEmpty() && System.nanoTime() < until) {
            Thread.sleep(20);
        }
        assertEquals(4, w.chat().size(), "every frame read");
        AnonymousViewer anon = new AnonymousViewer(hub, List.of());
        anon.nextWorld();
        Set<Long> held = anon.rows.get("players").keySet();
        assertEquals(2, held.size(), "Alpha and Delta");

        Path file = dir.resolve("public-ids.json");
        MapService.stopFeeds(hub, List.of(client), file, mapper);
        release.countDown();
        assertTrue(w.keys("players").isEmpty(), "the feed's closing emptied the world");
        KeptIds kept = KeptIds.take(file, mapper, System.currentTimeMillis());
        assertNotNull(kept);
        assertEquals(
                held,
                kept.worlds().get(1).stream().map(ScopedPool.Kept::id).collect(Collectors.toSet()),
                "the ids the public was sent");
    }

    /** A feed whose hello names a format the service does not read is read no further: the world stays empty. */
    @Test
    void aFeedOfAnotherFormatIsNotRead() throws Exception {
        List<byte[]> golden = GoldenFramesTest.goldenBinary();
        byte[] hello = golden.getFirst().clone();
        assertEquals(WorldWire.HELLO, hello[1], "a length, then the hello");
        hello[2] = (byte) (WorldWire.FORMAT + 1);
        List<byte[]> frames = new java.util.ArrayList<>(golden);
        frames.set(0, hello);
        server = HttpServer.create(new InetSocketAddress(InetAddress.getLoopbackAddress(), 0), 4);
        server.createContext("/v1/feed", x -> handle(x, frames, false, new CountDownLatch(0), true));
        server.start();
        FeedWorld w = new FeedWorld(1);
        WorldHub hub =
                new WorldHub(List.of(w), ViewScope.NOTHING, JsonMapper.builder().build());
        client = new FeedClient(
                w,
                hub,
                URI.create("http://127.0.0.1:" + server.getAddress().getPort()),
                TOKEN,
                JsonMapper.builder().build());
        assertEquals("Bearer " + TOKEN, auths.poll(5, TimeUnit.SECONDS));
        long until = System.nanoTime() + 5_000_000_000L;
        while (client.lastError() == null && System.nanoTime() < until) {
            Thread.sleep(20);
        }
        assertEquals(
                "the feed's frames are of format " + (WorldWire.FORMAT + 1) + "; this map service reads format "
                        + WorldWire.FORMAT + " only, so it reads none of them: run the map service and the worlds of one build",
                client.lastError());
        assertEquals(0, w.count("players"));
        assertTrue(!w.live());
        assertEquals(null, auths.poll(1, TimeUnit.SECONDS), "asked again only after the longest wait");
    }

    @Test
    void aRefusedTokenIsAskedAgainLater() throws Exception {
        serve(false, new CountDownLatch(0));
        FeedWorld w = new FeedWorld(1);
        WorldHub hub =
                new WorldHub(List.of(w), ViewScope.NOTHING, JsonMapper.builder().build());
        client = new FeedClient(
                w,
                hub,
                URI.create("http://127.0.0.1:" + server.getAddress().getPort()),
                "wrong-token-wrong-token-wrong-token",
                JsonMapper.builder().build());
        assertEquals("Bearer wrong-token-wrong-token-wrong-token", auths.poll(5, TimeUnit.SECONDS));
        assertTrue(auths.poll(5, TimeUnit.SECONDS) != null, "asked again after its wait");
        assertEquals("the feed refused the token (401)", client.lastError());
        assertEquals(0, w.count("players"));
        assertTrue(w.heard(), "a feed lost is heard from: the world down, no players");
    }

    /**
     * The world's watch is told the feed as a watch naming the connection's reader, at once and again for each new
     * connection; a feed that takes no watch (no {@code Feed-Reader}) is never asked.
     */
    @Test
    void theWatchNamesEachConnectionsReader() throws Exception {
        List<byte[]> golden = GoldenFramesTest.goldenBinary();
        BlockingQueue<String> watches = new LinkedBlockingQueue<>();
        CountDownLatch release = new CountDownLatch(1);
        server = HttpServer.create(new InetSocketAddress(InetAddress.getLoopbackAddress(), 0), 4);
        server.createContext("/v1/feed", x -> {
            int n = connections.get() + 1;
            x.getResponseHeaders().set(FeedClient.READER_HEADER, "reader" + n);
            handle(x, golden, true, n == 1 ? release : new CountDownLatch(1), true);
        });
        // The stream holds its thread; the watch needs one of its own.
        server.setExecutor(java.util.concurrent.Executors.newCachedThreadPool());
        server.createContext("/v1/feed/watch", x -> {
            try (x) {
                watches.add(x.getRequestMethod() + " " + x.getRequestHeaders().getFirst("Authorization") + " "
                        + new String(x.getRequestBody().readAllBytes(), StandardCharsets.UTF_8));
                x.sendResponseHeaders(204, -1);
            }
        });
        server.start();
        FeedWorld w = new FeedWorld(1);
        WorldHub hub =
                new WorldHub(List.of(w), ViewScope.NOTHING, JsonMapper.builder().build());
        client = new FeedClient(
                w,
                hub,
                URI.create("http://127.0.0.1:" + server.getAddress().getPort()),
                TOKEN,
                JsonMapper.builder().build());
        w.watch(Set.of(4L, 0L));
        String bearer = "PUT Bearer " + TOKEN + " ";
        assertEquals(bearer + "{\"reader\":\"reader1\",\"players\":[0,4]}", watches.poll(5, TimeUnit.SECONDS));
        w.watch(Set.of(4L));
        assertEquals(bearer + "{\"reader\":\"reader1\",\"players\":[4]}", watches.poll(5, TimeUnit.SECONDS));
        w.view(Set.of(9L, 2L));
        assertEquals(
                bearer + "{\"reader\":\"reader1\",\"players\":[4],\"views\":[2,9]}",
                watches.poll(5, TimeUnit.SECONDS),
                "the views followed, when any");
        release.countDown();
        // The lost feed's frame goes through the hub, whose sessions follow no view here: the views asked go with it.
        assertEquals(
                bearer + "{\"reader\":\"reader2\",\"players\":[4]}",
                watches.poll(10, TimeUnit.SECONDS),
                "a new connection is told the watch again");
        assertEquals(null, watches.poll(300, TimeUnit.MILLISECONDS), "and once");
    }

    /**
     * A feed of before the watch, which names no reader, or one that refuses it: the map reads it as ever, asks it
     * nothing or nothing again, and a staff viewer inspecting a player is sent its rows and no details.
     */
    @Test
    void aFeedThatTakesNoWatchIsReadAsEverAndItsPlayersHaveNoDetails() throws Exception {
        for (boolean namesReader : List.of(false, true)) {
            List<byte[]> golden = GoldenFramesTest.goldenBinary();
            BlockingQueue<String> watches = new LinkedBlockingQueue<>();
            CountDownLatch release = new CountDownLatch(1);
            server = HttpServer.create(new InetSocketAddress(InetAddress.getLoopbackAddress(), 0), 4);
            server.setExecutor(java.util.concurrent.Executors.newCachedThreadPool());
            // The stream's context takes every path under it, as a feed of before the watch does.
            server.createContext("/v1/feed", x -> {
                if (x.getRequestMethod().equals("PUT")) {
                    try (x) {
                        watches.add(x.getRequestURI().getPath());
                        x.sendResponseHeaders(405, -1);
                    }
                    return;
                }
                if (namesReader) {
                    x.getResponseHeaders().set(FeedClient.READER_HEADER, "reader1");
                }
                handle(x, golden, true, release, true);
            });
            server.start();
            FeedWorld w = new FeedWorld(1);
            WorldHub hub = new WorldHub(
                    List.of(w), ViewScope.PUBLIC, JsonMapper.builder().build());
            Viewer staff = new Viewer(true);
            WorldHub.Watcher s = hub.join(Subs.of(staff.client), "staff", WorldHub.FIRST);
            client = new FeedClient(
                    w,
                    hub,
                    URI.create("http://127.0.0.1:" + server.getAddress().getPort()),
                    TOKEN,
                    JsonMapper.builder().build());
            while (staff.next("world").path("players").path("u").isEmpty()) {
                // The world's rows, once the feed's snapshot is read.
            }
            hub.inspect(s, 0);
            hub.inspect(s, 1);
            List<String> asked = new java.util.ArrayList<>();
            for (String a; (a = watches.poll(500, TimeUnit.MILLISECONDS)) != null; ) {
                asked.add(a);
            }
            assertEquals(namesReader ? List.of("/v1/feed/watch") : List.of(), asked, "asked once, if at all");
            for (String f; (f = staff.sent.poll(300, TimeUnit.MILLISECONDS)) != null; ) {
                // At most the answer that none will come.
                assertTrue(!f.contains("\"e\":\"details\"") || f.contains("\"none\":true"), "no details: " + f);
            }
            assertEquals(null, w.details(0));
            assertTrue(w.live(), "the feed still read");
            release.countDown();
            client.close();
            client = null;
            server.stop(0);
        }
        server = HttpServer.create(new InetSocketAddress(InetAddress.getLoopbackAddress(), 0), 1);
    }
}
