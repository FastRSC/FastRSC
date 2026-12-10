package fastrsc.web.map;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertNotNull;
import static org.junit.jupiter.api.Assertions.assertTrue;

import java.net.URI;
import java.net.http.HttpClient;
import java.net.http.HttpRequest;
import java.net.http.HttpResponse;
import java.net.http.WebSocket;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.List;
import java.util.Map;
import java.util.Properties;
import java.util.concurrent.BlockingQueue;
import java.util.concurrent.CompletionStage;
import java.util.concurrent.LinkedBlockingQueue;
import java.util.concurrent.TimeUnit;
import org.jspecify.annotations.Nullable;
import org.junit.jupiter.api.AfterEach;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;
import org.springframework.boot.SpringApplication;
import org.springframework.boot.SpringBootConfiguration;
import org.springframework.boot.autoconfigure.EnableAutoConfiguration;
import org.springframework.boot.web.server.context.WebServerApplicationContext;
import org.springframework.context.ConfigurableApplicationContext;
import org.springframework.context.annotation.Import;
import org.springframework.web.socket.config.annotation.EnableWebSocket;
import tools.jackson.databind.JsonNode;
import tools.jackson.databind.ObjectMapper;
import tools.jackson.databind.json.JsonMapper;

/** The page's socket, the game client's page and the worlds' links, served over HTTP as the service serves them. */
class MapWebTest {

    private static final ObjectMapper MAPPER = JsonMapper.builder().build();

    @TempDir
    Path dir;

    private final HttpClient http = HttpClient.newHttpClient();
    private @Nullable ConfigurableApplicationContext context;
    private @Nullable SiteWorlds worlds;
    private @Nullable StaffAuth auth;
    private @Nullable PageSocket socket;
    /** The pages' versions the socket tells. */
    private Map<String, String> builds = Map.of();

    @AfterEach
    void stop() {
        if (context != null) {
            context.close();
        }
        if (worlds != null) {
            worlds.close();
        }
    }

    private static final StaffLogins NO_STAFF = new FakeSessions();

    private Properties settings() throws Exception {
        Properties p = new Properties();
        p.setProperty("data_root", "root");
        p.setProperty("realm_conf", "radium.conf");
        p.setProperty("client_cache", "cache");
        p.setProperty("bake_dir", "bake");
        p.setProperty("worlds", "1, 2");
        p.setProperty("link_origin", "wss://game.example.org");
        return p;
    }

    private Properties withPlay() throws Exception {
        Files.createDirectories(dir.resolve("client/teavm"));
        Files.writeString(dir.resolve("client/teavm/classes.js"), "function main() {}\n");
        Files.writeString(dir.resolve("client/index.html"), "<script>server = location.search</script>\n");
        Files.createDirectories(dir.resolve("client/pack"));
        Files.writeString(dir.resolve("client/pack/a.orsc"), "pack\n");
        Properties p = settings();
        p.setProperty("play_client", "client");
        return p;
    }

    /** The JVM endpoint each world published, by number: world 1 none. */
    private Map<Integer, String> published = Map.of(2, "radium-1", 1001, "kimchi-1");

    /** Serves worlds 1 and 2 as the service does, none of them reachable; the port it listens on. */
    private int start(Properties p) throws Exception {
        return start(p, NO_STAFF);
    }

    /** {@link #start(Properties)} with the logins {@code logins} takes. */
    private int start(Properties p, StaffLogins logins) throws Exception {
        MapSettings settings = MapSettings.of(p, dir);
        MapService.Links links = TestLinks.of(settings.linkOrigin(), () -> published);
        worlds = new SiteWorlds(Map.of(1, "radium", 2, "radium"), w -> null, links.tokens()::site);
        StaffAuth auth = new StaffAuth(logins, System::currentTimeMillis, token -> {});
        this.auth = auth;
        PageSocket stream = new PageSocket(auth, MAPPER, settings.clientAddress(), builds);
        this.socket = stream;
        System.setProperty("org.springframework.boot.logging.LoggingSystem", "none");
        SpringApplication app = new SpringApplication(App.class);
        app.setRegisterShutdownHook(false);
        app.addInitializers(ctx -> {
            var beans = ctx.getBeanFactory();
            beans.registerSingleton("mapSettings", settings);
            beans.registerSingleton("siteWorlds", worlds);
            beans.registerSingleton("pageSocket", stream);
            beans.registerSingleton("worldLinks", links.links());
        });
        context = app.run(
                "--server.address=127.0.0.1",
                "--server.port=0",
                "--spring.main.banner-mode=off",
                "--spring.main.log-startup-info=false");
        return ((WebServerApplicationContext) context).getWebServer().getPort();
    }

    @SpringBootConfiguration
    @EnableAutoConfiguration
    @EnableWebSocket
    @Import({MapWeb.class, WorldsEndpoint.class})
    static class App {}

    /**
     * An account's sockets are capped, over all its sessions: the one past {@link PageSocket#MAX_PER_ACCOUNT} is closed as
     * it opens (1008). Another account's, and the anonymous ones, are counted apart.
     */
    @Test
    void anAccountsSocketsAreCapped() throws Exception {
        FakeSessions two = new FakeSessions()
                .player("wren", List.of("Wren"))
                .player("kite", List.of("Kite"));
        int port = start(settings(), two);
        String[] wren = {two.start("wren", "").token(), two.start("wren", "").token()};
        String kite = two.start("kite", "").token();
        List<WebSocket> open = new java.util.ArrayList<>();
        try {
            for (int i = 0; i < PageSocket.MAX_PER_ACCOUNT; i++) {
                Capped c = capped(port, wren[i % 2], open);
                assertEquals("session", c.events.poll(5, TimeUnit.SECONDS), "socket " + i);
                assertEquals(1, c.closed.getCount(), "socket " + i + " stays open");
            }
            Capped over = capped(port, wren[0], open);
            assertTrue(over.closed.await(5, TimeUnit.SECONDS), "the one past the cap is closed");
            assertEquals(1008, over.code);
            Capped other = capped(port, kite, open);
            assertEquals("session", other.events.poll(5, TimeUnit.SECONDS), "another account's");
            Capped anonymous = capped(port, null, open);
            assertEquals("session", anonymous.events.poll(5, TimeUnit.SECONDS), "an anonymous one");
            assertEquals(1, other.closed.getCount());
            assertEquals(1, anonymous.closed.getCount());
        } finally {
            open.forEach(WebSocket::abort);
        }
    }

    /** A socket's text frames' events, and its close. */
    private static final class Capped implements WebSocket.Listener {
        final BlockingQueue<String> events = new LinkedBlockingQueue<>();
        final java.util.concurrent.CountDownLatch closed = new java.util.concurrent.CountDownLatch(1);
        volatile int code;
        private final StringBuilder text = new StringBuilder();

        @Override
        public @Nullable CompletionStage<?> onText(WebSocket w, CharSequence data, boolean last) {
            text.append(data);
            if (last) {
                events.add(MAPPER.readTree(text.toString()).get("e").asString());
                text.setLength(0);
            }
            w.request(1);
            return null;
        }

        @Override
        public @Nullable CompletionStage<?> onBinary(WebSocket w, java.nio.ByteBuffer data, boolean last) {
            w.request(1);
            return null;
        }

        @Override
        public @Nullable CompletionStage<?> onClose(WebSocket w, int statusCode, String reason) {
            code = statusCode;
            closed.countDown();
            return null;
        }
    }

    private Capped capped(int port, @Nullable String token, List<WebSocket> open) throws Exception {
        Capped c = new Capped();
        WebSocket.Builder b = http.newWebSocketBuilder();
        if (token != null) {
            b.header("Cookie", StaffAuth.COOKIE + "=" + token);
        }
        open.add(b.buildAsync(URI.create("ws://127.0.0.1:" + port + "/api/ws"), c).get(5, TimeUnit.SECONDS));
        return c;
    }

    /**
     * A socket carries a page's subscriptions: it is told the login it is served as and the pages' builds, and nothing
     * more until it subscribes. A topic it does not know is refused (404), as that subscription's own frame.
     */
    @Test
    void aSocketCarriesThePagesSubscriptions() throws Exception {
        builds = Map.of("home", "h1", "world", "w1");
        int port = start(settings());
        Socket s = new Socket();
        WebSocket ws = http.newWebSocketBuilder()
                .buildAsync(URI.create("ws://127.0.0.1:" + port + "/api/ws"), s)
                .get(5, TimeUnit.SECONDS);
        try {
            assertEquals("session", text(s).path("e").asString());
            assertEquals(MAPPER.readTree("{\"e\":\"build\",\"d\":{\"home\":\"h1\",\"world\":\"w1\"}}"), text(s));
            assertEquals(null, s.texts.poll(300, TimeUnit.MILLISECONDS), "nothing more before a subscription");
            assertEquals(0, s.binary.size());
            for (String topic : List.of("chat", "map", "staff/character")) {
                ws.sendText("{\"op\":\"sub\",\"id\":5,\"topic\":\"" + topic + "\",\"args\":{}}", true)
                        .get(5, TimeUnit.SECONDS);
                assertEquals(404, refusal(s, 5), topic + ": the map is read over the worlds' links");
            }
        } finally {
            ws.abort();
        }
    }

    /** {@code s}'s next text frame. */
    private static JsonNode text(Socket s) throws InterruptedException {
        String t = s.texts.poll(5, TimeUnit.SECONDS);
        assertNotNull(t, "a text frame");
        return MAPPER.readTree(t);
    }

    /** The code subscription {@code id} of {@code s} is refused with, its frames before the refusal passed over. */
    private static int refusal(Socket s, int id) throws InterruptedException {
        while (true) {
            JsonNode f = text(s);
            if (f.path("s").asInt() == id && f.path("e").asString().equals("err")) {
                return f.path("d").path("code").asInt();
            }
        }
    }

    /** A socket's binary frames, each whole, and its text frames' events. */
    private static final class Socket implements WebSocket.Listener {
        final BlockingQueue<byte[]> binary = new LinkedBlockingQueue<>();
        final BlockingQueue<String> events = new LinkedBlockingQueue<>();
        /** Its text frames whole. */
        final BlockingQueue<String> texts = new LinkedBlockingQueue<>();

        private final java.io.ByteArrayOutputStream part = new java.io.ByteArrayOutputStream();
        private final StringBuilder text = new StringBuilder();

        @Override
        public @Nullable CompletionStage<?> onBinary(WebSocket w, java.nio.ByteBuffer data, boolean last) {
            byte[] b = new byte[data.remaining()];
            data.get(b);
            part.writeBytes(b);
            if (last) {
                binary.add(part.toByteArray());
                part.reset();
            }
            w.request(1);
            return null;
        }

        @Override
        public @Nullable CompletionStage<?> onText(WebSocket w, CharSequence data, boolean last) {
            text.append(data);
            if (last) {
                events.add(MAPPER.readTree(text.toString()).get("e").asString());
                texts.add(text.toString());
                text.setLength(0);
            }
            w.request(1);
            return null;
        }
    }

    private HttpResponse<String> get(int port, String path) throws Exception {
        return http.send(
                HttpRequest.newBuilder(URI.create("http://127.0.0.1:" + port + path))
                        .build(),
                HttpResponse.BodyHandlers.ofString());
    }

    @Test
    void thePlayPageListsTheRealmsWorldsWithAGameSocketAndServesTheClient() throws Exception {
        Properties p = withPlay();
        String realm = MapSettings.of(p, dir).realms().getFirst().name();
        int port = start(p);
        HttpResponse<String> worlds = get(port, "/api/play");
        assertEquals(200, worlds.statusCode());
        assertEquals(
                MAPPER.readTree("[{\"world\": 2, \"name\": \"2\", \"realm\": \"" + realm
                        + "\", \"link\": \"wss://game.example.org/ws/radium-1\"}]"),
                MAPPER.readTree(worlds.body()),
                "world 1 has no JVM endpoint, and 1001 is another realm's");
        for (String old : List.of("/play?world=2", "/play/?world=2")) {
            HttpResponse<String> bare = get(port, old);
            assertEquals(302, bare.statusCode(), old);
            assertEquals("/play/web?world=2", bare.headers().firstValue("Location").orElse(""), old);
        }
        HttpResponse<String> frame = get(port, "/play/web/frame?world=2");
        assertEquals(200, frame.statusCode());
        assertTrue(frame.body().contains("/play/web/client/teavm/classes.js"), frame.body());
        assertEquals("SAMEORIGIN", frame.headers().firstValue("X-Frame-Options").orElse(""));
        assertEquals(
                "function main() {}\n",
                get(port, "/play/web/client/teavm/classes.js").body());
        assertEquals("pack\n", get(port, "/play/web/client/pack/a.orsc").body());
        for (String outside : List.of(
                "/play/web/client/../token", "/play/web/client/%2e%2e/token", "/play/web/client/..%2Ftoken",
                "/play/web/client/../../token", "/play/web/client/index.html", "/play/web/client/teavm/../index.html",
                "/play/web/client/teavm/..%2Findex.html")) {
            HttpResponse<String> r = get(port, outside);
            assertTrue(r.statusCode() >= 400, outside + ": " + r.statusCode());
            assertFalse(r.body().contains("location.search"), outside);
        }
    }

    /**
     * Two worlds one JVM serves share its endpoint's URL, so the clients keep one link for both; {@code /api/worlds} gives
     * each its link too, and a world with none is no browser world.
     */
    @Test
    void worldsOfOneJvmShareItsLink() throws Exception {
        Properties p = withPlay();
        published = Map.of(1, "radium-1", 2, "radium-1");
        int port = start(p);
        var listed = MAPPER.readTree(get(port, "/api/play").body());
        assertEquals(2, listed.size());
        assertEquals("wss://game.example.org/ws/radium-1", listed.get(0).get("link").asString());
        assertEquals("wss://game.example.org/ws/radium-1", listed.get(1).get("link").asString());
        var all = MAPPER.readTree(get(port, "/api/worlds").body());
        assertEquals("wss://game.example.org/ws/radium-1", all.get(0).get("link").asString(), all.toString());
        assertTrue(all.get(0).get("browser").asBoolean());
    }

    @Test
    void aWorldWithNoEndpointIsNoBrowserWorld() throws Exception {
        Properties p = withPlay();
        published = Map.of();
        int port = start(p);
        assertEquals(0, MAPPER.readTree(get(port, "/api/play").body()).size());
        var all = MAPPER.readTree(get(port, "/api/worlds").body());
        assertTrue(all.get(0).get("link").isNull(), all.toString());
        assertFalse(all.get(0).get("browser").asBoolean());
    }

    @Test
    void withoutAClientThereIsNoPlayPage() throws Exception {
        int port = start(settings());
        for (String path : List.of(
                "/play", "/play/", "/play/web", "/play/web/frame", "/api/play", "/play/web/client/teavm/classes.js")) {
            assertEquals(404, get(port, path).statusCode(), path);
        }
    }
}
