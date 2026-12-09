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
import openrsc.livemap.live.WorldWire;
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

/** The page's socket with the map's topic, and the game client's page, served over HTTP as the service serves them. */
class MapWebTest {

    private static final ObjectMapper MAPPER = JsonMapper.builder().build();

    @TempDir
    Path dir;

    private final HttpClient http = HttpClient.newHttpClient();
    private @Nullable ConfigurableApplicationContext context;
    private final FeedWorld world1 = new FeedWorld(1);
    private @Nullable WorldHub hub;
    private @Nullable StaffAuth auth;
    private @Nullable PageSocket socket;
    /** The pages' versions the socket tells. */
    private Map<String, String> builds = Map.of();

    @AfterEach
    void stop() {
        if (context != null) {
            context.close();
        }
    }

    private static final StaffLogins NO_STAFF = new FakeSessions();

    private Properties settings() throws Exception {
        Files.writeString(dir.resolve("token"), "t".repeat(40) + "\n");
        Properties p = new Properties();
        p.setProperty("data_root", "root");
        p.setProperty("realm_conf", "radium.conf");
        p.setProperty("client_cache", "cache");
        p.setProperty("bake_dir", "bake");
        p.setProperty("feed_token_file", "token");
        p.setProperty("worlds", "1=127.0.0.1:44001, 2=127.0.0.1:44002");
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
        p.setProperty("link_origin", "wss://game.example.org");
        return p;
    }

    /** The JVM endpoint each world published, by number: world 1 none. */
    private Map<Integer, String> published = Map.of(2, "radium-1", 1001, "kimchi-1");

    /** Serves a hub of worlds 1 and 2 as the service does; the port it listens on. */
    private int start(Properties p) throws Exception {
        return start(p, NO_STAFF);
    }

    /** {@link #start(Properties)} with the logins {@code logins} takes. */
    private int start(Properties p, StaffLogins logins) throws Exception {
        MapSettings settings = MapSettings.of(p, dir);
        hub = new WorldHub(List.of(world1, new FeedWorld(2)), ViewScope.PUBLIC, MAPPER);
        StaffAuth auth = new StaffAuth(logins, System::currentTimeMillis, token -> {});
        this.auth = auth;
        PageSocket stream = new PageSocket(auth, MAPPER, settings.clientAddress(), builds);
        stream.register("map", new MapTopic(hub));
        this.socket = stream;
        System.setProperty("org.springframework.boot.logging.LoggingSystem", "none");
        SpringApplication app = new SpringApplication(App.class);
        app.setRegisterShutdownHook(false);
        app.addInitializers(ctx -> {
            var beans = ctx.getBeanFactory();
            beans.registerSingleton("mapSettings", settings);
            beans.registerSingleton("worldHub", hub);
            beans.registerSingleton("pageSocket", stream);
            if (settings.linkOrigin() != null) {
                beans.registerSingleton("worldLinks", new WorldLinks(settings.linkOrigin(), () -> published, System::nanoTime));
            }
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

    /** Subscribes {@code ws} to the map, as subscription 1, with {@code args}. */
    static void subscribeMap(WebSocket ws, String args) throws Exception {
        ws.sendText("{\"op\":\"sub\",\"id\":1,\"topic\":\"map\",\"args\":" + args + "}", true).get(5, TimeUnit.SECONDS);
    }

    /** The world of the first chat history a map subscription with {@code args} is sent: the world it was seeded. */
    private int seeded(int port, String args) throws Exception {
        BlockingQueue<String> frames = new LinkedBlockingQueue<>();
        StringBuilder part = new StringBuilder();
        WebSocket ws = http.newWebSocketBuilder()
                .buildAsync(URI.create("ws://127.0.0.1:" + port + "/api/ws"), new WebSocket.Listener() {
                    @Override
                    public @Nullable CompletionStage<?> onText(WebSocket w, CharSequence data, boolean last) {
                        part.append(data);
                        if (last) {
                            frames.add(part.toString());
                            part.setLength(0);
                        }
                        w.request(1);
                        return null;
                    }
                })
                .get(5, TimeUnit.SECONDS);
        try {
            subscribeMap(ws, args);
            while (true) {
                String f = frames.poll(5, TimeUnit.SECONDS);
                assertNotNull(f, "expected a chat history for " + args);
                JsonNode n = MAPPER.readTree(f);
                if (n.get("e").asString().equals("chat-history")) {
                    assertEquals(1, n.get("s").asInt(), "tagged with its subscription");
                    return n.get("d").get("world").asInt();
                }
            }
        } finally {
            ws.abort();
        }
    }

    /**
     * A login that is not staff's, its cookie on the socket's handshake, is sent over the public map what its online
     * character's game client holds, as the server's view of that player names it: the character, a player beside it in
     * the wilderness by name, and the chat that reached the character; not a player in the wilderness out of its view,
     * nor a line it was not sent. An anonymous socket and another login, whose characters are not online, are sent the
     * public map alone.
     */
    @Test
    void anOwnersSocketIsSentWhatItsCharactersClientHolds() throws Exception {
        FakeSessions owner =
                new FakeSessions().player("wren", List.of("Alpha")).player("kite", List.of("Kite"));
        int port = start(settings(), owner);
        StaffAuth.Session session = java.util.Objects.requireNonNull(java.util.Objects.requireNonNull(auth)
                .adopt(owner.start("wren", "")));
        StaffAuth.Session other = java.util.Objects.requireNonNull(java.util.Objects.requireNonNull(auth)
                .adopt(owner.start("kite", "")));
        WorldHub h = java.util.Objects.requireNonNull(hub);
        String columns = MAPPER.writeValueAsString(FeedWorld.COLUMNS);
        h.publish(
                world1,
                world1.apply(
                        MAPPER.readTree("{\"e\":\"hello\",\"d\":{\"world\":1,\"realm\":\"r\","
                                + "\"name\":\"W1\",\"interval\":1,\"columns\":" + columns + "}}"),
                        0));
        // Alpha in the wilderness with Charlie beside it and Delta out of its view; Bravo in Lumbridge.
        h.publish(
                world1,
                world1.apply(
                        MAPPER.readTree("{\"e\":\"tick\",\"d\":{\"tick\":1,\"full\":true,"
                                + "\"players\":{\"u\":[[1,0,200,300,\"Alpha\",2,null,10,10,3,\"look\"],"
                                + "[2,0,120,650,\"Bravo\",2,null,10,10,3,\"look\"],"
                                + "[3,0,204,302,\"Charlie\",2,null,10,10,3,\"look\"],"
                                + "[4,0,250,300,\"Delta\",2,null,10,10,3,\"look\"]]}}}"),
                        640));
        Socket mine = new Socket();
        Socket theirs = new Socket();
        Socket anyone = new Socket();
        WebSocket a = http.newWebSocketBuilder()
                .header("Cookie", StaffAuth.COOKIE + "=" + session.token())
                .buildAsync(URI.create("ws://127.0.0.1:" + port + "/api/ws"), mine)
                .get(5, TimeUnit.SECONDS);
        WebSocket k = http.newWebSocketBuilder()
                .header("Cookie", StaffAuth.COOKIE + "=" + other.token())
                .buildAsync(URI.create("ws://127.0.0.1:" + port + "/api/ws"), theirs)
                .get(5, TimeUnit.SECONDS);
        WebSocket b = http.newWebSocketBuilder()
                .buildAsync(URI.create("ws://127.0.0.1:" + port + "/api/ws"), anyone)
                .get(5, TimeUnit.SECONDS);
        try {
            subscribeMap(a, "{}");
            subscribeMap(k, "{}");
            subscribeMap(b, "{}");
            for (Socket s : List.of(mine, theirs, anyone)) {
                while (!"chat-history".equals(s.events.poll(5, TimeUnit.SECONDS))) {
                    // Its seed first.
                }
            }
            assertEquals(java.util.Set.of(1L), world1.viewed(), "the feed is asked for Alpha's view");
            h.publish(
                    world1,
                    world1.views(java.util.Map.of(
                            1L, new FeedWorld.View(2, new long[] {3}, new long[0], new long[0]))));
            h.publish(
                    world1,
                    world1.apply(
                            MAPPER.readTree("{\"e\":\"tick\",\"d\":{\"tick\":2,\"chat\":["
                                    + "{\"k\":\"private\",\"f\":\"Bravo\",\"i\":2,\"t\":\"Alpha\",\"m\":\"to alpha\","
                                    + "\"h\":[1]},"
                                    + "{\"k\":\"public\",\"f\":\"Charlie\",\"i\":3,\"m\":\"near\",\"h\":[1,3]},"
                                    + "{\"k\":\"public\",\"f\":\"Delta\",\"i\":4,\"m\":\"far\",\"h\":[4]},"
                                    + "{\"k\":\"public\",\"f\":\"Bravo\",\"i\":2,\"m\":\"not heard\",\"h\":[2]}]}}"),
                            1280));
            Heard mine1 = heard(mine);
            assertEquals(List.of("to alpha", "near"), mine1.lines(), "the lines its character was sent");
            assertEquals(List.of("Alpha", "Charlie", "null"), mine1.names(), "Bravo nameless as the public has it");
            for (Socket s : List.of(theirs, anyone)) {
                Heard public1 = heard(s);
                assertEquals(List.of(), public1.lines(), "no chat");
                assertEquals(List.of("null"), public1.names(), "Bravo alone, nameless");
            }
        } finally {
            a.abort();
            k.abort();
            b.abort();
        }
    }

    /** The chat lines a socket was sent, and the names of the players it shows, its own layer's over the public's. */
    private record Heard(List<String> lines, List<String> names) {}

    private static Heard heard(Socket s) throws InterruptedException {
        WorldWire.Decoder open = new WorldWire.Decoder();
        WorldWire.Decoder own = new WorldWire.Decoder();
        List<String> lines = new java.util.ArrayList<>();
        for (byte[] f; (f = s.binary.poll(1, TimeUnit.SECONDS)) != null; ) {
            boolean layer = f.length > 0 && (f[0] & 0xFF) == WorldHub.OWN;
            WorldWire.Frame frame =
                    layer ? own.decode(f, 1, f.length - 1) : open.decode(f);
            if (frame instanceof WorldWire.Tick t) {
                t.chat().forEach(c -> lines.add(c.text()));
            }
        }
        java.util.Map<Long, List<@Nullable Object>> shown = new java.util.LinkedHashMap<>(open.rows("players"));
        shown.putAll(own.rows("players"));
        List<String> names = new java.util.ArrayList<>();
        for (List<@Nullable Object> row : shown.values()) {
            names.add(String.valueOf(row.size() > WorldWire.NAME ? row.get(WorldWire.NAME) : null));
        }
        java.util.Collections.sort(names);
        return new Heard(lines, names);
    }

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
     * more until it subscribes. A topic it does not know is refused (404), a second map (409) and an id already open
     * (400), each as that subscription's own frame, the map going on; an unsubscribed map is sent nothing more.
     */
    @Test
    void aSocketCarriesThePagesSubscriptions() throws Exception {
        builds = Map.of("home", "h1", "world", "w1");
        int port = start(settings());
        WorldHub h = java.util.Objects.requireNonNull(hub);
        String columns = MAPPER.writeValueAsString(FeedWorld.COLUMNS);
        h.publish(world1, world1.apply(MAPPER.readTree("{\"e\":\"hello\",\"d\":{\"world\":1,\"realm\":\"r\","
                + "\"name\":\"W1\",\"interval\":1,\"columns\":" + columns + "}}"), 0));
        Socket s = new Socket();
        WebSocket ws = http.newWebSocketBuilder()
                .buildAsync(URI.create("ws://127.0.0.1:" + port + "/api/ws"), s)
                .get(5, TimeUnit.SECONDS);
        try {
            assertEquals("session", text(s).path("e").asString());
            assertEquals(MAPPER.readTree("{\"e\":\"build\",\"d\":{\"home\":\"h1\",\"world\":\"w1\"}}"), text(s));
            assertEquals(null, s.texts.poll(300, TimeUnit.MILLISECONDS), "nothing more before a subscription");
            assertEquals(0, s.binary.size());

            ws.sendText("{\"op\":\"sub\",\"id\":5,\"topic\":\"chat\",\"args\":{}}", true).get(5, TimeUnit.SECONDS);
            assertEquals(404, refusal(s, 5));
            subscribeMap(ws, "{}");
            JsonNode first = text(s);
            assertEquals("snapshot", first.path("e").asString(), first.toString());
            assertEquals(1, first.path("s").asInt());
            assertNotNull(s.binary.poll(5, TimeUnit.SECONDS), "the map's hello");
            ws.sendText("{\"op\":\"sub\",\"id\":2,\"topic\":\"map\",\"args\":{}}", true).get(5, TimeUnit.SECONDS);
            assertEquals(409, refusal(s, 2), "a second map");
            subscribeMap(ws, "{\"world\":2}");
            assertEquals(400, refusal(s, 1), "an id open already");

            s.binary.clear();
            h.publish(world1, world1.apply(MAPPER.readTree("{\"e\":\"tick\",\"d\":{\"tick\":1,\"full\":true,"
                    + "\"players\":{\"u\":[[2,0,120,650,\"Bravo\",2,null,10,10,3,\"look\"]]}}}"), 640));
            assertNotNull(s.binary.poll(5, TimeUnit.SECONDS), "the map goes on");
            ws.sendText("{\"op\":\"unsub\",\"id\":1}", true).get(5, TimeUnit.SECONDS);
            // A socket's messages are handled in order: the refusal after it, the unsubscribe is done.
            ws.sendText("{\"op\":\"sub\",\"id\":9,\"topic\":\"chat\",\"args\":{}}", true).get(5, TimeUnit.SECONDS);
            assertEquals(404, refusal(s, 9));
            s.binary.clear();
            s.texts.clear();
            h.publish(world1, world1.apply(MAPPER.readTree("{\"e\":\"tick\",\"d\":{\"tick\":2,"
                    + "\"players\":{\"p\":[[2,2,121]]}}}"), 1280));
            assertEquals(null, s.binary.poll(500, TimeUnit.MILLISECONDS), "nothing after the unsubscribe");
            assertEquals(null, s.texts.poll(10, TimeUnit.MILLISECONDS));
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

    @Test
    void aMapSubscriptionWatchesTheWorldItsArgsName() throws Exception {
        int port = start(settings());
        assertEquals(2, seeded(port, "{\"world\":2}"), "a resubscription names the world picked");
        assertEquals(1, seeded(port, "{}"));
        assertEquals(1, seeded(port, "{\"world\":9}"), "a world the realm has not");
        assertEquals(1, seeded(port, "{\"world\":\"two\"}"));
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

    /**
     * Several anonymous sockets watch a world through a run of ticks: every socket is sent every frame whole, each
     * decodes, and each holds the same world after each, so a frame one encoding sends to every viewer reaches each.
     */
    @Test
    void everySocketReadsEveryFrameItSharesWithTheOthers() throws Exception {
        int port = start(settings());
        WorldHub h = hub;
        assertNotNull(h);
        List<Socket> sockets = new java.util.ArrayList<>();
        List<WebSocket> open = new java.util.ArrayList<>();
        List<byte[]> hellos = new java.util.ArrayList<>();
        for (int i = 0; i < 4; i++) {
            Socket s = new Socket();
            WebSocket ws = http.newWebSocketBuilder()
                    .buildAsync(URI.create("ws://127.0.0.1:" + port + "/api/ws"), s)
                    .get(5, TimeUnit.SECONDS);
            open.add(ws);
            subscribeMap(ws, "{\"world\":1}");
            sockets.add(s);
            byte[] hello = s.binary.poll(5, TimeUnit.SECONDS);
            assertNotNull(hello);
            hellos.add(hello);
            assertEquals(
                    new openrsc.livemap.live.WorldWire.Hello(1, null, null, 1),
                    new openrsc.livemap.live.WorldWire.Decoder().decode(hello),
                    "a socket's first binary frame is a hello naming the format");
            assertNotNull(s.binary.poll(5, TimeUnit.SECONDS), "a seed");
        }
        try {
            List<String> golden = GoldenFramesTest.golden();
            for (String line : golden) {
                h.publish(world1, world1.apply(MAPPER.readTree(line), 0));
            }
            StringBuilder rows = new StringBuilder();
            for (int i = 0; i < 30; i++) {
                rows.append(i == 0 ? "" : ",")
                        .append("[" + (10 + i) + ",0," + (120 + i) + ",650,\"P" + i + "\",2,null,10,10,3,\"look" + i
                                + "\",null,null,null,null,null,null,null,null,10]");
            }
            h.publish(
                    world1,
                    world1.apply(
                            MAPPER.readTree("{\"e\":\"tick\",\"d\":{\"tick\":200,\"players\":{\"u\":[" + rows + "]}}}"),
                            0));
            for (int t = 201; t < 240; t++) {
                StringBuilder p = new StringBuilder();
                for (int i = 0; i < 30; i++) {
                    p.append(i == 0 ? "" : ",").append("[" + (10 + i) + ",2," + (120 + i + (t % 2)) + "]");
                }
                h.publish(
                        world1,
                        world1.apply(
                                MAPPER.readTree(
                                        "{\"e\":\"tick\",\"d\":{\"tick\":" + t + ",\"players\":{\"p\":[" + p + "]}}}"),
                                0));
            }
            List<Map<Long, List<@Nullable Object>>> held = new java.util.ArrayList<>();
            for (int k = 0; k < sockets.size(); k++) {
                Socket s = sockets.get(k);
                openrsc.livemap.live.WorldWire.Decoder d = new openrsc.livemap.live.WorldWire.Decoder();
                // The frames are of the format the socket's hello names, as the page reads them.
                d.decode(hellos.get(k));
                int frames = 0;
                for (byte[] f; (f = s.binary.poll(2, TimeUnit.SECONDS)) != null; ) {
                    d.decode(f);
                    frames++;
                }
                assertTrue(frames >= 40, "every tick's frame reached the socket: " + frames);
                held.add(new java.util.TreeMap<>(d.rows("players")));
                assertEquals(
                        1,
                        s.events.stream().filter("snapshot"::equals).count(),
                        "no socket was dropped and joined again");
            }
            for (Map<Long, List<@Nullable Object>> m : held) {
                assertEquals(held.getFirst(), m, "every socket holds the same world");
            }
            assertTrue(
                    held.getFirst().size() >= 30,
                    "the players outside the wilderness: " + held.getFirst().size());
        } finally {
            open.forEach(WebSocket::abort);
        }
    }

    /** The {@code Sec-WebSocket-Extensions} a handshake offering what a browser offers is answered with; "" for none. */
    private static String negotiatedExtensions(int port) throws Exception {
        try (java.net.Socket s = new java.net.Socket(java.net.InetAddress.getLoopbackAddress(), port)) {
            s.setSoTimeout(5_000);
            String req = "GET /api/ws HTTP/1.1\r\nHost: 127.0.0.1:" + port + "\r\nUpgrade: websocket\r\n"
                    + "Connection: Upgrade\r\nSec-WebSocket-Key: dGhlIHNhbXBsZSBub25jZQ==\r\n"
                    + "Sec-WebSocket-Version: 13\r\n"
                    + "Sec-WebSocket-Extensions: permessage-deflate; client_max_window_bits\r\n\r\n";
            s.getOutputStream().write(req.getBytes(java.nio.charset.StandardCharsets.US_ASCII));
            s.getOutputStream().flush();
            java.io.BufferedReader in = new java.io.BufferedReader(
                    new java.io.InputStreamReader(s.getInputStream(), java.nio.charset.StandardCharsets.US_ASCII));
            String status = in.readLine();
            assertTrue(status != null && status.contains(" 101 "), "the upgrade: " + status);
            String extensions = "";
            for (String h; (h = in.readLine()) != null && !h.isEmpty(); ) {
                if (h.toLowerCase(java.util.Locale.ROOT).startsWith("sec-websocket-extensions:")) {
                    extensions = h.substring(h.indexOf(':') + 1).strip();
                }
            }
            return extensions;
        }
    }

    @Test
    void aBrowsersDeflateOfferIsDeclinedForTheFramesComeDeflated() throws Exception {
        assertEquals("", negotiatedExtensions(start(settings())));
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
            assertFalse(r.body().contains("t".repeat(40)), outside);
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
