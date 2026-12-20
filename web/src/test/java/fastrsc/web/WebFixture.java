package fastrsc.web;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertTrue;

import fastrsc.backbone.Database;
import fastrsc.backbone.admin.Accounts;
import fastrsc.backbone.admin.Operator;
import fastrsc.backbone.admin.Users;
import fastrsc.backbone.testing.TestPostgres;
import fastrsc.server.NpcSpawnsTool;
import fastrsc.tools.realmbake.RealmBake;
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
import java.util.concurrent.ConcurrentHashMap;
import java.util.concurrent.TimeUnit;
import java.util.function.BooleanSupplier;
import java.util.function.LongSupplier;
import java.util.regex.Matcher;
import java.util.regex.Pattern;
import java.util.zip.GZIPOutputStream;
import openrsc.gamedata.ServerConf;
import openrsc.gamedata.defs.ExtraDefs;
import openrsc.gamedata.defs.ItemDefs;
import openrsc.mapbake.BakedTree;
import openrsc.mapbake.ItemViews;
import org.jspecify.annotations.Nullable;
import tools.jackson.databind.JsonNode;
import tools.jackson.databind.ObjectMapper;
import tools.jackson.databind.json.JsonMapper;

/**
 * A website over a scratch database, as its tests run it: the database reached through a link the test can cut
 * ({@link Link}), a realm's stand-in bake (or its real one, {@link #realBake}) with one world no JVM serves, a data root of empty confs (upstream's
 * defaults), a provider in the test's own process ({@link FakeProvider}, as Discord) that every sign-in goes through
 * ({@link #login}), a staff account (Kestrel, a Moderator) and a player's (Wren), both with the game password {@link
 * #PASSWORD}, and an operator's own way to the database beside the website's, for the test's writes. Settings given
 * after the fixture's own win.
 */
final class WebFixture implements AutoCloseable {

    static final String PASSWORD = "hunter22";
    static final ObjectMapper MAPPER = JsonMapper.builder().build();
    /** The website's session cookie, and its name before (the map's), which a request is still read by. */
    static final String COOKIE = "fastrsc_session";
    static final String FORMER_COOKIE = StaffAuth.COOKIE;
    private static final Pattern TOKEN = Pattern.compile(COOKIE + "=([A-Za-z0-9_-]{43});");
    private static final Pattern BINDING = Pattern.compile(OAuthEndpoints.BINDING + "=([A-Za-z0-9_-]{43});");

    final Path dir;
    final Link link;
    final Path webProperties;
    final Path operatorProperties;
    final Operator operator;
    final FakeProvider provider;
    final HttpClient http = HttpClient.newHttpClient();
    private final List<String> extra = new ArrayList<>();
    /** What the sign-up routes' rate limit counts its minutes by, epoch ms, as {@link #start} finds it. */
    LongSupplier limitClock = System::currentTimeMillis;
    @Nullable WebMain web;

    WebFixture(Path dir, String... extraSettings) throws Exception {
        this(dir, new LinkedHashMap<>(Map.of("radium", List.of(1))), extraSettings);
    }

    /** One realm whose characters may be iron men: its conf spawns the tutorial's Iron Man ({@code spawn_iron_man_npcs}). */
    static WebFixture ironMen(Path dir, String... extraSettings) throws Exception {
        return new WebFixture(dir, new LinkedHashMap<>(Map.of("radium", List.of(1))),
                "custom_features:\n\tspawn_iron_man_npcs: true\n", extraSettings);
    }

    /**
     * One realm without fatigue: its conf's {@code want_fatigue} off, as Kimchi's is, and the map's realm conf that conf,
     * named for the realm (a lone realm's key is its conf's name), so that the page has its client flags.
     */
    static WebFixture withoutFatigue(Path dir, String... extraSettings) throws Exception {
        String conf = "world:\n\twant_fatigue: false\n";
        List<String> settings = new ArrayList<>(List.of("map.data_root = root", "map.realm_conf = radium.conf"));
        settings.addAll(List.of(extraSettings));
        WebFixture f = new WebFixture(dir, new LinkedHashMap<>(Map.of("radium", List.of(1))), conf,
                settings.toArray(String[]::new));
        Files.writeString(dir.resolve("root").resolve("radium.conf"), conf);
        return f;
    }

    /**
     * One realm with the auction house: its conf spawns the auctioneers ({@code spawn_auction_npcs}), its bake's items the
     * game's ({@code -Dfastrsc.dataRoot}).
     */
    static WebFixture auctions(Path dir, String... extraSettings) throws Exception {
        return new WebFixture(dir, new LinkedHashMap<>(Map.of("radium", List.of(1))),
                "custom_features:\n\tspawn_auction_npcs: true\n", true, extraSettings);
    }

    /**
     * One realm whose world reads the game's data ({@code -Dfastrsc.dataRoot}, Uranium's conf): its definitions and rules,
     * which an edit of a stored character is made by.
     */
    static WebFixture gameData(Path dir, String... extraSettings) throws Exception {
        return new WebFixture(dir, new LinkedHashMap<>(Map.of("radium", List.of(1))), null, extraSettings);
    }

    /**
     * As {@link #gameData}, the realm served from its real bake in place of a stand-in: its floors, their images and
     * collision, and the route planner's files under {@code api/nav/} ({@link #radiumBake}).
     */
    static WebFixture realBake(Path dir, String... extraSettings) throws Exception {
        return new WebFixture(dir, new LinkedHashMap<>(Map.of("radium", List.of(1))), null, true,
                Map.of("radium", new Baked(radiumBake(), "uranium.conf")), extraSettings);
    }

    /**
     * The bot lab's two realms, radium (Uranium's conf, world 1) and kimchi (Coleslaw's, world 2), each served from its real
     * bake with the lab's world in it ({@link #labBake}), radium's with its 3D world too, no world up.
     */
    static WebFixture labBakes(Path dir, String... extraSettings) throws Exception {
        SequencedMap<String, List<Integer>> realms = new LinkedHashMap<>();
        realms.put("radium", List.of(1));
        realms.put("kimchi", List.of(2));
        return new WebFixture(dir, realms, null, true, Map.of(
                "radium", new Baked(labBake("radium", "uranium.conf"), "uranium.conf"),
                "kimchi", new Baked(labBake("kimchi", "rsccoleslaw.conf"), "rsccoleslaw.conf")), extraSettings);
    }

    /** A realm's real bake and the conf it is of. */
    private record Baked(Path dir, String conf) {}

    /** Where {@link #radiumBake} finds nav-web's build folder, which {@code :web:browserTest} names. */
    static final String NAV_WEB = "fastrsc.web.navWeb";

    /**
     * Where {@link #labBake} finds the world's module and its runtime ({@code :sandbox}'s {@code worldModule}), and the lab's
     * world bundles, one folder a realm ({@code :sandbox}'s {@code labBundle}), which {@code :web:browserTest} names.
     */
    static final String WORLD_MODULE = "fastrsc.web.worldModule";
    static final String LAB_BUNDLE = "fastrsc.web.labBundle";
    /**
     * Where {@link #labBake} finds radium's 3D world ({@code :web}'s {@code labMap3d}, a folder a realm), and the client's
     * cache it is of, which {@code :web:browserTest} names.
     */
    static final String LAB_WORLD3D = "fastrsc.web.labWorld3d";
    static final String CLIENT_CACHE = "fastrsc.web.clientCache";

    /**
     * Where {@link #radiumBake} finds {@code :realm-bake}'s runtime classpath, which {@code :web:browserTest} names: the bake
     * runs on its own, as {@code mapBake} runs it, for the 2D map's baker stays out of the website's classpath.
     */
    static final String REALM_BAKE = "fastrsc.web.realmBakeClasspath";
    /** The folder of the walker's tools (:bot-lang-rs:walkerTools), empty in a build without the walker. */
    static final String WALKER_TOOLS = "fastrsc.web.walkerTools";
    private static final Map<String, Path> BAKES = new ConcurrentHashMap<>();

    /**
     * Radium's bake as a deployment's {@code mapBake} makes it ({@link RealmBake}, in a JVM of its own): Uranium's
     * conf on the data root ({@code -Dfastrsc.dataRoot}), the NPC spawns as its worlds place them ({@link
     * NpcSpawnsTool}) and nav-web's module ({@code -Dfastrsc.web.navWeb}); without the client's cache, so without the 3D
     * world, whose bake takes minutes, and without the bot lab's world. Made once a test JVM, in a folder deleted at the
     * JVM's exit; the bake's log goes to the test's output.
     */
    static Path radiumBake() throws Exception {
        return realBake("radium", "uranium.conf", false);
    }

    /**
     * As {@link #radiumBake}, the realm {@code key}'s of {@code conf}, with the bot lab's world in it: the realm's world
     * bundle ({@code -Dfastrsc.web.labBundle}) and the world's module ({@code -Dfastrsc.web.worldModule}); radium's with
     * its 3D world ({@link #LAB_WORLD3D}).
     */
    static Path labBake(String key, String conf) throws Exception {
        return realBake(key, conf, true);
    }

    private static synchronized Path realBake(String key, String conf, boolean lab) throws Exception {
        String id = key + (lab ? " lab" : "");
        Path made = BAKES.get(id);
        if (made != null) {
            return made;
        }
        Path root = fastrsc.testing.TestInputs.dataRoot();
        String navWeb = System.getProperty(NAV_WEB);
        if (navWeb == null || !Files.isRegularFile(Path.of(navWeb, "nav.wasm"))) {
            throw new IllegalStateException("no nav-web module: -D" + NAV_WEB + "=<rsc-map-renderer's nav-web/target/nav-web>,"
                    + " which :web:browserTest gives, is " + navWeb);
        }
        String classpath = System.getProperty(REALM_BAKE);
        if (classpath == null || classpath.isBlank()) {
            throw new IllegalStateException("no realm bake: -D" + REALM_BAKE + "=<:realm-bake's runtime classpath>, which"
                    + " :web:browserTest gives");
        }
        Path work = Files.createTempDirectory("fastrsc-web-bake");
        Runtime.getRuntime().addShutdownHook(new Thread(() -> {
            try (var walk = Files.walk(work)) {
                for (Path p : walk.sorted(java.util.Comparator.reverseOrder()).toList()) {
                    Files.deleteIfExists(p);
                }
            } catch (IOException e) {
                // the JVM exits anyway
            }
        }));
        Path spawns = work.resolve("npc-spawns");
        assertEquals(0, NpcSpawnsTool.run(new String[] {"--data-root", root.toString(), "--out", spawns.toString(),
                key + "=" + conf}, System.out, System.err), key + "'s NPC spawns written");
        Path bake = work.resolve("bake");
        List<String> command = new ArrayList<>(List.of(Path.of(System.getProperty("java.home"), "bin", "java").toString(),
                "-Xmx1g", "-cp", classpath, RealmBake.class.getName(), "--out", bake.toString(), "--data-root",
                root.toString(), "--conf", conf, "--key", key, "--npc-spawns", spawns.resolve(key + ".json").toString(),
                "--nav-web", navWeb));
        if (lab) {
            String module = System.getProperty(WORLD_MODULE);
            String bundles = System.getProperty(LAB_BUNDLE);
            if (module == null || !Files.isRegularFile(Path.of(module, "world.wasm"))) {
                throw new IllegalStateException("no world module: -D" + WORLD_MODULE + "=<:sandbox's worldModule>, which"
                        + " :web:browserTest gives, is " + module);
            }
            if (bundles == null || !Files.isDirectory(Path.of(bundles, key))) {
                throw new IllegalStateException("no lab bundle of " + key + ": -D" + LAB_BUNDLE + "=<:sandbox's labBundle>,"
                        + " which :web:browserTest gives, is " + bundles);
            }
            command.addAll(List.of("--world-bundle", Path.of(bundles, key).toString(), "--world-module", module));
            // The hosted planner's files, which the lab's bots route with: where the build has the walker's tools.
            String tools = System.getProperty(WALKER_TOOLS);
            if (tools != null && Files.isRegularFile(Path.of(tools, "table"))) {
                command.addAll(List.of("--walker-tools", tools));
            }
            // Radium's 3D world, which the lab's world view draws; kimchi's bake goes without one.
            if (key.equals("radium")) {
                String world3d = System.getProperty(LAB_WORLD3D);
                String cache = System.getProperty(CLIENT_CACHE);
                if (world3d == null || !Files.isDirectory(Path.of(world3d, key))) {
                    throw new IllegalStateException("no 3D world of " + key + ": -D" + LAB_WORLD3D + "=<web's labMap3d>,"
                            + " which :web:browserTest gives, is " + world3d);
                }
                if (cache == null || !Files.isDirectory(Path.of(cache))) {
                    throw new IllegalStateException("no client cache: -D" + CLIENT_CACHE + ", which :web:browserTest gives,"
                            + " is " + cache);
                }
                command.addAll(List.of("--client-cache", cache, "--world3d", Path.of(world3d, key).toString()));
            }
        }
        Process p = new ProcessBuilder(command).redirectErrorStream(true).start();
        long start = System.nanoTime();
        try (var lines = new java.io.BufferedReader(new java.io.InputStreamReader(p.getInputStream()))) {
            for (String line; (line = lines.readLine()) != null; ) {
                System.out.printf("realm bake +%ds: %s%n", (System.nanoTime() - start) / 1_000_000_000L, line);
            }
        }
        assertEquals(0, p.waitFor(), id + " baked");
        BAKES.put(id, bake);
        return bake;
    }

    /**
     * As above, over {@code realms} instead: each realm key's stand-in bake and worlds (none of them up), in the
     * order given; one realm of world 1 alone is the fixture above.
     */
    WebFixture(Path dir, SequencedMap<String, List<Integer>> realms, String... extraSettings) throws Exception {
        this(dir, realms, "", extraSettings);
    }

    private WebFixture(Path dir, SequencedMap<String, List<Integer>> realms, @Nullable String conf, String... extraSettings)
            throws Exception {
        this(dir, realms, conf, conf == null, extraSettings);
    }

    private WebFixture(Path dir, SequencedMap<String, List<Integer>> realms, @Nullable String conf, boolean items,
            String... extraSettings) throws Exception {
        this(dir, realms, conf, items, Map.of(), extraSettings);
    }

    /** {@code baked}: real bakes by realm, which the fixture serves in place of the stand-ins it writes. */
    private WebFixture(Path dir, SequencedMap<String, List<Integer>> realms, @Nullable String conf, boolean items,
            Map<String, Baked> baked, String... extraSettings) throws Exception {
        this.dir = dir;
        provider = new FakeProvider();
        Files.writeString(dir.resolve("discord-secret"), FakeProvider.SECRET + "\n");
        Database.Config db = TestPostgres.scratch("web test");
        String name = TestPostgres.name(db);
        int port = Integer.parseInt(TestPostgres.host().substring(TestPostgres.host().lastIndexOf(':') + 1));
        link = new Link(port);
        Path root = Files.createDirectories(dir.resolve("root"));
        Files.writeString(root.resolve("connections.conf"), "");
        Files.writeString(root.resolve("empty.conf"), conf == null ? "" : conf);
        // A real bake's realm is listed (map.realms), so that it names the bake's inputs under its own key: their conf gives
        // the page the realm's client flags (ClientFlags), where a lone realm's conf would name it.
        boolean one = realms.size() == 1 && baked.isEmpty();
        List<String> deployment = new ArrayList<>(List.of(
                "database.user = " + TestPostgres.USER,
                "database.pool = 2",
                "realms = " + String.join(", ", realms.keySet())));
        List<String> map = new ArrayList<>(List.of("map.listen = 127.0.0.1:0", "map.link_origin = ws://127.0.0.1:9"));
        if (!one) {
            map.add("map.realms = " + String.join(", ", realms.keySet()));
        }
        for (Map.Entry<String, List<Integer>> r : realms.entrySet()) {
            String key = r.getKey();
            String label = Character.toUpperCase(key.charAt(0)) + key.substring(1);
            Path bake;
            Baked real = baked.get(key);
            String realmConf = real == null ? "uranium.conf" : real.conf();
            if (real != null) {
                bake = real.dir();
                map.addAll(List.of("map.realm." + key + ".data_root = " + fastrsc.testing.TestInputs.dataRoot(),
                        "map.realm." + key + ".conf = " + realmConf));
            } else {
                bake = dir.resolve(one ? "bake" : "bake-" + key);
                bake(bake, key, items ? fastrsc.testing.TestInputs.dataRoot() : null);
            }
            for (int w : r.getValue()) {
                deployment.addAll(List.of("world." + w + ".name = " + label + " " + w, "world." + w + ".realm = " + key,
                        "world." + w + ".data_root = " + (conf == null ? fastrsc.testing.TestInputs.dataRoot() : "root"),
                        "world." + w + ".conf = " + (conf == null ? realmConf : "empty.conf")));
            }
            String feeds = String.join(", ", r.getValue().stream().map(String::valueOf).toList());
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
        lines.addAll(provider.settings("discord-secret"));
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
        web = WebMain.start(s, data, List.of(routes), limitClock);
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
        provider.close();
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

    /**
     * A whole sign-in of the account {@code name}'s user with their Discord login, by a fresh browser, through {@link
     * #provider}: the login linked by the operator first when the user has none (its subject {@code account-<name>}), its
     * display name the account's. Each request carries {@code headers} (name, value pairs), a {@code Cookie} among them
     * beside the sign-in's binding. The callback's answer, a redirect whose cookie is the session's; the start's when it
     * sends the browser anywhere but the provider (the database out of reach).
     */
    HttpResponse<String> login(String name, String... headers) throws Exception {
        String subject = discordOf(name);
        HttpResponse<String> begun = get("/api/auth/oauth/discord/start?return=/", headers);
        String to = begun.headers().firstValue("Location").orElse("");
        if (begun.statusCode() != 302 || !to.startsWith(provider.base() + "/authorize?")) {
            return begun;
        }
        Matcher m = BINDING.matcher(String.join("\n", begun.headers().allValues("Set-Cookie")));
        assertTrue(m.find(), begun.headers().toString());
        List<String> cookie = new ArrayList<>(List.of(OAuthEndpoints.BINDING + "=" + m.group(1)));
        List<String> rest = new ArrayList<>();
        for (int i = 0; i < headers.length; i += 2) {
            if (headers[i].equalsIgnoreCase("Cookie")) {
                cookie.add(headers[i + 1]);
            } else {
                rest.addAll(List.of(headers[i], headers[i + 1]));
            }
        }
        rest.addAll(List.of("Cookie", String.join("; ", cookie)));
        return get(provider.grant(URI.create(to), subject, name, name), rest.toArray(String[]::new));
    }

    /**
     * {@code name} signs in in {@code browser} as a person does: the login page's Discord button, the grant at {@link
     * #provider}, and back to {@code back}, the page then loaded.
     */
    void signIn(Chromium browser, String site, String name, String back) throws Exception {
        String subject = discordOf(name);
        browser.navigate(site + "/login?return=" + java.net.URLEncoder.encode(back, StandardCharsets.UTF_8));
        browser.waitFor("document.querySelector('a.discord-btn') != null");
        browser.eval("document.querySelector('a.discord-btn').click()");
        browser.waitFor("location.href.startsWith('" + provider.base() + "/authorize?')");
        String callback = provider.grant(URI.create(browser.eval("location.href").asString()), subject, name, name);
        browser.navigate(site + callback);
        assertTrue(browser.eval("fetch('/api/auth/status').then(r => r.json()).then(j => j.authed)").asBoolean(), name + " signed in");
    }

    /** The Discord subject of the account {@code name}'s user, linked as {@link #login} links it when it has none. */
    String discordOf(String name) {
        Users users = operator.accounts().users();
        long user = Objects.requireNonNull(users.resolve("account:" + name), "no account " + name);
        for (Users.Login l : users.user(user).logins()) {
            if (l.provider().equals("discord")) {
                return l.subject();
            }
        }
        String subject = "account-" + name.toLowerCase(java.util.Locale.ROOT);
        users.link(null, user, "discord", subject, false);
        return subject;
    }

    static String setCookie(HttpResponse<?> r) {
        return r.headers().firstValue("Set-Cookie").orElse("(none)");
    }

    static String token(HttpResponse<?> r) {
        Matcher m = TOKEN.matcher(setCookie(r));
        assertTrue(m.find(), r.statusCode() + " " + setCookie(r));
        return m.group(1);
    }

    private static final Pattern BOOT = Pattern.compile("<script id=\"boot\" type=\"application/json\">(.*?)</script>");

    /**
     * A world of radium booted once: its store writes the realm's new character (Uranium's skills), which each new account
     * is made with.
     */
    void realmBooted() {
        int[] level = new int[18];
        int[] xp = new int[18];
        java.util.Arrays.fill(level, 1);
        level[3] = 10;
        xp[3] = 4000;
        fastrsc.backbone.WorldNode node = operator.deployment().register(1, "Authentic 1", "radium", false);
        try (fastrsc.backbone.store.PgCharacterStore _ = new fastrsc.backbone.store.PgCharacterStore(node,
                new fastrsc.backbone.store.PgCharacterStore.RealmDefaults(216, 451, level, xp), 1)) {
            // Its boot is the whole of it.
        } finally {
            node.close();
        }
    }

    static String cookie(String token) {
        return COOKIE + "=" + token;
    }

    JsonNode status(String token) throws Exception {
        HttpResponse<String> r = get("/api/auth/status", "Cookie", cookie(token));
        assertEquals(200, r.statusCode(), r.body());
        return MAPPER.readTree(r.body());
    }

    /** The boot block of {@code path} as the website sends it to {@code cookie} (none for null). */
    JsonNode boot(String path, @Nullable String cookie) throws Exception {
        HttpResponse<String> page = cookie == null ? get(path) : get(path, "Cookie", cookie);
        assertEquals(200, page.statusCode(), path);
        Matcher m = BOOT.matcher(page.body());
        assertTrue(m.find(), path + " sent without its boot block: " + page.body());
        return MAPPER.readTree(m.group(1));
    }

    /** The login the map's page is sent to {@code cookie} (none for null) as, its boot block's {@code session}. */
    JsonNode pageSession(@Nullable String cookie) throws Exception {
        return boot("/map", cookie).path("session");
    }

    /**
     * World {@code number} of {@code realm} served by the JVM endpoint {@code name}, as its boot publishes it ({@code
     * fastrsc_websocket_name}): its row made down if it has none. A running website reads the links at most a second
     * old ({@code WorldLinks}), and its own reading of the worlds asks them from its start: this returns once it has read
     * this one.
     */
    void linked(int number, String realm, String name) throws Exception {
        query("INSERT INTO worlds (number, realm, name, instance, up, heartbeat, booted_at, link) SELECT " + number + ", id, '"
                + number + "', 0, false, now(), now(), '" + name + "' FROM realms WHERE name = '" + realm + "'"
                + " ON CONFLICT (number) DO UPDATE SET link = excluded.link RETURNING number");
        if (web != null) {
            fastrsc.web.map.WorldLinks links = web.map().context().getBean(fastrsc.web.map.WorldLinks.class);
            eventually(() -> (links.url(number) instanceof String u) && u.endsWith("/ws/" + name), 5_000,
                    "the website reads world " + number + "'s link");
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
     * Every website session of {@code account}'s user moved {@code ms} back in time, its sign-in with it: past {@code
     * Users.STEP_UP_MS} a staff member must sign in again for what needs a fresh sign-in, and moved forward again it is
     * fresh.
     */
    void ageSignIns(String account, long ms) throws Exception {
        List<String> sessions = query("UPDATE website_sessions s SET created_ms = s.created_ms - " + ms + " FROM accounts a"
                + " WHERE a.username = '" + account + "' AND s.user_id = a.user_id RETURNING s.id");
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
        bake(bakeDir, key, null);
    }

    /**
     * As above, its items' definitions ({@code api/items/defs} and {@code defs-full}) the game's of {@code dataRoot}'s
     * server tree where one is given, as a bake of it writes them.
     */
    static void bake(Path bakeDir, String key, @Nullable Path dataRoot) throws Exception {
        Path files = Files.createDirectories(bakeDir.resolve("staging"));
        for (String f : BakedTree.required(false)) {
            Path out = files.resolve(f);
            Files.createDirectories(out.getParent());
            Files.writeString(out, f + " of " + key);
        }
        if (dataRoot != null) {
            ServerConf conf = ServerConf.at(dataRoot.resolve("conf/server"));
            ItemDefs defs = ItemDefs.load(conf.defs().resolve("ItemDefs.json"), conf.defs().resolve("ItemDefsCustom.json"));
            Map<Integer, List<Integer>> affected = ExtraDefs.load(conf).affectedTypes().byType();
            Files.write(files.resolve("api/items/defs"), MAPPER.writeValueAsBytes(ItemViews.names(defs)));
            Files.write(files.resolve("api/items/defs-full"), MAPPER.writeValueAsBytes(
                    ItemViews.full(defs, type -> affected.getOrDefault(type, List.of()))));
        }
        try (GZIPOutputStream gz = new GZIPOutputStream(Files.newOutputStream(files.resolve("api/items/defs.gz")))) {
            gz.write(Files.readAllBytes(files.resolve("api/items/defs")));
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
