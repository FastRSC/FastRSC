package fastrsc.web;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertTrue;

import fastrsc.backbone.Database;
import fastrsc.backbone.admin.Accounts;
import fastrsc.backbone.admin.Operator;
import fastrsc.backbone.testing.TestPostgres;
import fastrsc.web.map.MapService;
import fastrsc.web.map.MapSettings;
import fastrsc.web.map.StaffAuth;
import java.io.IOException;
import java.io.InputStream;
import java.io.OutputStream;
import java.net.InetSocketAddress;
import java.net.ServerSocket;
import java.net.Socket;
import java.net.URI;
import java.net.http.HttpClient;
import java.net.http.HttpRequest;
import java.net.http.HttpResponse;
import java.net.http.WebSocket;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.sql.Connection;
import java.sql.ResultSet;
import java.sql.Statement;
import java.util.ArrayList;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.Objects;
import java.util.SequencedMap;
import java.util.Set;
import java.util.concurrent.CompletableFuture;
import java.util.concurrent.CompletionStage;
import java.util.concurrent.ConcurrentHashMap;
import java.util.concurrent.TimeUnit;
import java.util.function.BooleanSupplier;
import java.util.regex.Matcher;
import java.util.regex.Pattern;
import java.util.zip.GZIPOutputStream;
import openrsc.mapbake.BakedTree;
import org.jspecify.annotations.Nullable;
import tools.jackson.databind.JsonNode;
import tools.jackson.databind.ObjectMapper;
import tools.jackson.databind.json.JsonMapper;

/**
 * A website over a scratch database, as its tests run it: the database reached through a link the test can cut
 * ({@link Link}), a realm's stand-in bake with one world whose feed is never up, a data root of empty confs (upstream's
 * defaults), a staff account (Kestrel, a Moderator) and a player's (Wren), both with the password {@link #PASSWORD},
 * and an operator's own way to the database beside the website's, for the test's writes.
 */
final class WebFixture implements AutoCloseable {

    static final String PASSWORD = "hunter22";
    static final ObjectMapper MAPPER = JsonMapper.builder().build();
    /** The website's session cookie, and its name before (the map's), which a request is still read by. */
    static final String COOKIE = "fastrsc_session";
    static final String FORMER_COOKIE = StaffAuth.COOKIE;
    private static final Pattern TOKEN = Pattern.compile(COOKIE + "=([A-Za-z0-9_-]{43});");

    final Path dir;
    final Link link;
    final Path webProperties;
    final Path operatorProperties;
    final Operator operator;
    final HttpClient http = HttpClient.newHttpClient();
    private final List<String> extra = new ArrayList<>();
    @Nullable WebMain web;

    WebFixture(Path dir, String... extraSettings) throws Exception {
        this(dir, new LinkedHashMap<>(Map.of("authentic", List.of(1))), extraSettings);
    }

    /** One realm whose characters may be iron men: its conf spawns the tutorial's Iron Man ({@code spawn_iron_man_npcs}). */
    static WebFixture ironMen(Path dir, String... extraSettings) throws Exception {
        return new WebFixture(dir, new LinkedHashMap<>(Map.of("authentic", List.of(1))),
                "custom_features:\n\tspawn_iron_man_npcs: true\n", extraSettings);
    }

    /**
     * As above, over {@code realms} instead: each realm key's stand-in bake and worlds (none of them up), in the
     * order given; one realm of world 1 alone is the fixture above.
     */
    WebFixture(Path dir, SequencedMap<String, List<Integer>> realms, String... extraSettings) throws Exception {
        this(dir, realms, "", extraSettings);
    }

    private WebFixture(Path dir, SequencedMap<String, List<Integer>> realms, String conf, String... extraSettings)
            throws Exception {
        this.dir = dir;
        Database.Config db = TestPostgres.scratch("web test");
        String name = TestPostgres.name(db);
        int port = Integer.parseInt(TestPostgres.host().substring(TestPostgres.host().lastIndexOf(':') + 1));
        link = new Link(port);
        Path root = Files.createDirectories(dir.resolve("root"));
        Files.writeString(root.resolve("connections.conf"), "");
        Files.writeString(root.resolve("empty.conf"), conf);
        Files.writeString(dir.resolve("feed-token"), "t".repeat(40) + "\n");
        boolean one = realms.size() == 1;
        List<String> deployment = new ArrayList<>(List.of(
                "database.user = " + TestPostgres.USER,
                "database.pool = 2",
                "realms = " + String.join(", ", realms.keySet())));
        List<String> map = new ArrayList<>(List.of("map.listen = 127.0.0.1:0", "map.feed_token_file = feed-token"));
        if (!one) {
            map.add("map.realms = " + String.join(", ", realms.keySet()));
        }
        for (Map.Entry<String, List<Integer>> r : realms.entrySet()) {
            String key = r.getKey();
            String label = Character.toUpperCase(key.charAt(0)) + key.substring(1);
            Path bake = dir.resolve(one ? "bake" : "bake-" + key);
            bake(bake, key);
            for (int w : r.getValue()) {
                deployment.addAll(List.of("world." + w + ".name = " + label + " " + w, "world." + w + ".realm = " + key,
                        "world." + w + ".data_root = root", "world." + w + ".conf = empty.conf"));
            }
            String feeds = String.join(", ", r.getValue().stream().map(w -> w + "=127.0.0.1:9").toList());
            String prefix = one ? "map." : "map.realm." + key + ".";
            map.addAll(List.of(prefix + "bake_dir = " + dir.relativize(bake), prefix + "worlds = " + feeds));
            if (!one) {
                map.add(prefix + "name = " + label);
            }
        }
        deployment.addAll(List.of("admin.scratch = scratch", ""));
        operatorProperties = dir.resolve("operator.properties");
        Files.writeString(operatorProperties, "database.url = " + db.url() + "\n" + String.join("\n", deployment));
        webProperties = dir.resolve("web.properties");
        List<String> lines = new ArrayList<>(List.of(
                "database.url = jdbc:postgresql://127.0.0.1:" + link.port() + "/" + name,
                String.join("\n", deployment)));
        lines.addAll(map);
        lines.addAll(List.of(
                "map.session_cookie = " + COOKIE,
                "map.session_cookie_former = " + FORMER_COOKIE));
        lines.addAll(List.of(extraSettings));
        Files.writeString(webProperties, String.join("\n", lines) + "\n");
        operator = Operator.open(operatorProperties, Files.createDirectories(dir.resolve("operator-scratch")));
        Accounts a = operator.accounts();
        a.create("Kestrel", PASSWORD, "0.0.0.0");
        a.setGroup("Kestrel", "Moderator", false);
        a.create("Wren", PASSWORD, "0.0.0.0");
    }

    /** Starts the website, with {@code routes} beside its own; it is closed with the fixture. */
    WebMain start(Class<?>... routes) throws Exception {
        WebSettings s = WebSettings.load(webProperties);
        List<MapService.RealmData> data = new ArrayList<>();
        for (MapSettings.Realm r : s.map().realms()) {
            data.add(new MapService.RealmData(r, BakedTree.open(r.bakeDir())));
        }
        web = WebMain.start(s, data, List.of(routes));
        return web;
    }

    /** Stops the website, as a restart does; its sessions stay in the database. */
    void stop() {
        if (web != null) {
            web.close();
            web = null;
        }
    }

    @Override
    public void close() {
        stop();
        operator.close();
        link.close();
    }

    HttpResponse<String> send(String method, String path, @Nullable String json, String... headers) throws Exception {
        HttpRequest.Builder b = HttpRequest.newBuilder(URI.create(
                        "http://127.0.0.1:" + Objects.requireNonNull(web).port() + path))
                .method(method, json == null
                        ? HttpRequest.BodyPublishers.noBody()
                        : HttpRequest.BodyPublishers.ofString(json));
        if (json != null) {
            b.header("Content-Type", "application/json");
        }
        if (headers.length > 0) {
            b.headers(headers);
        }
        return http.send(b.build(), HttpResponse.BodyHandlers.ofString());
    }

    HttpResponse<String> get(String path, String... headers) throws Exception {
        return send("GET", path, null, headers);
    }

    HttpResponse<String> login(String name) throws Exception {
        return send("POST", "/api/auth/login",
                "{\"username\":\"" + name + "\",\"password\":\"" + PASSWORD + "\"}");
    }

    static String setCookie(HttpResponse<?> r) {
        return r.headers().firstValue("Set-Cookie").orElse("(none)");
    }

    static String token(HttpResponse<?> r) {
        Matcher m = TOKEN.matcher(setCookie(r));
        assertTrue(m.find(), r.statusCode() + " " + setCookie(r));
        return m.group(1);
    }

    static String cookie(String token) {
        return COOKIE + "=" + token;
    }

    JsonNode status(String token) throws Exception {
        HttpResponse<String> r = get("/api/auth/status", "Cookie", cookie(token));
        assertEquals(200, r.statusCode(), r.body());
        return MAPPER.readTree(r.body());
    }

    /** The {@code session} event a socket opened with {@code cookie} (none for null) is sent first. */
    JsonNode hello(@Nullable String cookie) throws Exception {
        CompletableFuture<JsonNode> first = new CompletableFuture<>();
        WebSocket.Builder b = http.newWebSocketBuilder();
        if (cookie != null) {
            b.header("Cookie", cookie);
        }
        WebSocket ws = b.buildAsync(
                        URI.create("ws://127.0.0.1:" + Objects.requireNonNull(web).port() + "/api/ws"),
                        new WebSocket.Listener() {
                            private final StringBuilder text = new StringBuilder();

                            @Override
                            public CompletionStage<?> onText(WebSocket w, CharSequence data, boolean last) {
                                text.append(data);
                                if (last && !first.isDone()) {
                                    first.complete(MAPPER.readTree(text.toString()));
                                }
                                w.request(1);
                                return null;
                            }

                            @Override
                            public CompletionStage<?> onClose(WebSocket w, int code, String reason) {
                                first.completeExceptionally(new IllegalStateException("closed: " + code + " " + reason));
                                return null;
                            }
                        })
                .get(10, TimeUnit.SECONDS);
        try {
            JsonNode f = first.get(15, TimeUnit.SECONDS);
            assertEquals("session", f.path("e").asString(), f.toString());
            return f.path("d");
        } finally {
            ws.abort();
        }
    }

    /** The rows of {@code sql}, each its columns joined by spaces, read straight from the database. */
    List<String> query(String sql) throws Exception {
        List<String> out = new ArrayList<>();
        try (Connection c = operator.deployment().db().connection();
                Statement s = c.createStatement();
                ResultSet rs = s.executeQuery(sql)) {
            int n = rs.getMetaData().getColumnCount();
            while (rs.next()) {
                List<String> row = new ArrayList<>();
                for (int i = 1; i <= n; i++) {
                    row.add(String.valueOf(rs.getObject(i)));
                }
                out.add(String.join(" ", row));
            }
            c.commit();
        }
        return out;
    }

    /**
     * Every website session of {@code account}'s user made as though a Discord sign-in had started it when it began, the
     * user given a Discord login for it: a password login's session stepped up ({@code Users.STEP_UP_MS}).
     */
    void stepUp(String account) throws Exception {
        List<String> sessions = query("WITH u AS (SELECT user_id FROM accounts WHERE username = '" + account + "'),"
                + " l AS (INSERT INTO user_logins (user_id, provider, subject, linked_ms) SELECT user_id, 'discord', 'step-up-' || user_id, 0"
                + " FROM u ON CONFLICT (user_id, provider) DO UPDATE SET subject = user_logins.subject RETURNING id, user_id)"
                + " UPDATE website_sessions s SET login_id = l.id FROM l WHERE s.user_id = l.user_id RETURNING s.id");
        assertTrue(!sessions.isEmpty(), account + " has no session");
    }

    static void eventually(BooleanSupplier ok, long ms, String what) throws InterruptedException {
        long end = System.nanoTime() + TimeUnit.MILLISECONDS.toNanos(ms);
        while (!ok.getAsBoolean() && System.nanoTime() < end) {
            Thread.sleep(100);
        }
        assertTrue(ok.getAsBoolean(), what);
    }

    /** A stand-in bake of {@code key}: each file a bake holds, its contents its path, and a gzipped items file. */
    static void bake(Path bakeDir, String key) throws Exception {
        Path files = Files.createDirectories(bakeDir.resolve("staging"));
        for (String f : BakedTree.required(false)) {
            Path out = files.resolve(f);
            Files.createDirectories(out.getParent());
            Files.writeString(out, f + " of " + key);
        }
        try (GZIPOutputStream gz = new GZIPOutputStream(Files.newOutputStream(files.resolve("api/items/defs.gz")))) {
            gz.write(("api/items/defs of " + key).getBytes(StandardCharsets.UTF_8));
        }
        String hash = BakedTree.hash(files);
        Files.move(files, bakeDir.resolve(hash));
        BakedTree.Info info =
                new BakedTree.Info(BakedTree.FORMAT, hash, key, key, null, "inputs", false, "2026-01-01T00:00:00Z");
        Files.write(bakeDir.resolve(BakedTree.INFO), MAPPER.writeValueAsBytes(info));
    }

    /**
     * The website's way to the database: every byte passed both ways, until {@link #cut}, which drops each connection
     * and refuses new ones (each closed as it is accepted) until {@link #mend}.
     */
    static final class Link implements AutoCloseable {

        private final int upstream;
        private final ServerSocket server;
        private final Set<Socket> open = ConcurrentHashMap.newKeySet();
        private volatile boolean cut;

        Link(int upstream) throws IOException {
            this.upstream = upstream;
            server = new ServerSocket();
            server.bind(new InetSocketAddress("127.0.0.1", 0));
            Thread.ofVirtual().start(this::accept);
        }

        int port() {
            return server.getLocalPort();
        }

        void cut() {
            cut = true;
            for (Socket s : List.copyOf(open)) {
                closeQuietly(s);
            }
        }

        void mend() {
            cut = false;
        }

        private void accept() {
            while (!server.isClosed()) {
                try {
                    Socket in = server.accept();
                    if (cut) {
                        in.close();
                        continue;
                    }
                    Socket out = new Socket("127.0.0.1", upstream);
                    open.add(in);
                    open.add(out);
                    Thread.ofVirtual().start(() -> pipe(in, out));
                    Thread.ofVirtual().start(() -> pipe(out, in));
                } catch (IOException e) {
                    // the server closed, or one connection failed
                }
            }
        }

        private void pipe(Socket from, Socket to) {
            try (InputStream in = from.getInputStream(); OutputStream out = to.getOutputStream()) {
                in.transferTo(out);
            } catch (IOException e) {
                // either end closed
            } finally {
                closeQuietly(from);
                closeQuietly(to);
                open.remove(from);
                open.remove(to);
            }
        }

        private static void closeQuietly(Socket s) {
            try {
                s.close();
            } catch (IOException e) {
                // closing anyway
            }
        }

        @Override
        public void close() {
            cut();
            try {
                server.close();
            } catch (IOException e) {
                // closing anyway
            }
        }
    }
}
