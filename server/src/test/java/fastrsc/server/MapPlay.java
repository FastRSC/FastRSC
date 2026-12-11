package fastrsc.server;

import static org.junit.jupiter.api.Assertions.assertEquals;

import fastrsc.backbone.Database;
import fastrsc.backbone.Deployment;
import fastrsc.backbone.DeploymentConfig;
import fastrsc.backbone.WorldNode;
import fastrsc.backbone.Worlds;
import fastrsc.backbone.admin.Accounts;
import fastrsc.backbone.bus.Endpoint;
import fastrsc.backbone.bus.PgBus;
import fastrsc.backbone.store.PgCharacterStore;
import fastrsc.backbone.testing.LiveRoot;
import fastrsc.backbone.testing.TestPostgres;
import fastrsc.map.MapToken;
import fastrsc.server.login.BCrypt;
import fastrsc.server.login.Logins;
import fastrsc.server.login.SessionTokens;
import fastrsc.server.login.SkillTable;
import fastrsc.server.model.player.Player;
import fastrsc.server.net.BotWire;
import fastrsc.server.net.TestBotLink;
import fastrsc.server.net.TestMapLink;
import fastrsc.server.persist.NewCharacter;
import fastrsc.server.rng.Streams;
import fastrsc.server.social.MapSession;
import fastrsc.testing.TestInputs;
import fastrsc.world.config.ConfSettings;
import fastrsc.world.config.ConfigParser;
import fastrsc.world.config.ServerConfig;
import java.net.ServerSocket;
import java.net.URI;
import java.net.http.HttpClient;
import java.nio.file.Path;
import java.security.SecureRandom;
import java.sql.PreparedStatement;
import java.sql.ResultSet;
import java.time.Duration;
import java.util.ArrayList;
import java.util.List;
import java.util.Map;
import java.util.TreeMap;
import java.util.concurrent.Callable;
import java.util.function.Function;
import tools.jackson.databind.json.JsonMapper;

/**
 * A deployment booted for play from the map (docs/2026-11-24-world-map.md §7.8): one JVM's worlds on its WebSocket
 * endpoint, characters of one user and one of another's, the user's website session, a launcher session of theirs, and
 * the map tokens the website would mint for the session. For {@link MapControlLiveTest}.
 * A deliberate deviation (design §2, D-map-control).
 */
final class MapPlay implements AutoCloseable {

    static final String REALM = "radium";
    static final String CONF = "uranium.conf";
    static final Duration WAIT = Duration.ofSeconds(20);
    static final List<String> MINE = List.of("Ann", "Ben", "Cat");
    static final String STRANGER = "Dan";
    static final String PATH = "/ws/jvm-a";

    final Worlds worlds;
    final Database db;
    final Deployment deployment;
    final Accounts accounts;
    final int endpoint;
    /** The user's launcher session's token. */
    final String launcher;
    final long user;
    final Accounts.MapSession site;
    private final Deployment.MapTokenKey key;
    private final HttpClient http = HttpClient.newHttpClient();
    private final List<AutoCloseable> open = new ArrayList<>();

    private MapPlay(Worlds worlds, Database db, Deployment deployment, int endpoint, String launcher) throws Exception {
        this.worlds = worlds;
        this.db = db;
        this.deployment = deployment;
        this.endpoint = endpoint;
        this.launcher = launcher;
        this.accounts = new Accounts(deployment, Map.of(REALM, Accounts.RealmRules.DEFAULT), () -> null, id -> null,
                Path.of(System.getProperty("java.io.tmpdir")), System::currentTimeMillis);
        this.user = db.idempotent(x -> {
            try (PreparedStatement p = x.prepareStatement("SELECT user_id FROM accounts WHERE lower(username) = 'ann'");
                    ResultSet rs = p.executeQuery()) {
                rs.next();
                return rs.getLong(1);
            }
        });
        accounts.users().link(null, user, "discord", "map-ann", false);
        long login = db.idempotent(x -> {
            try (PreparedStatement p = x.prepareStatement("SELECT id FROM user_logins WHERE user_id = ?")) {
                p.setLong(1, user);
                try (ResultSet rs = p.executeQuery()) {
                    rs.next();
                    return rs.getLong(1);
                }
            }
        });
        this.site = accounts.userLogin(user, login, "127.0.0.1", "test", Accounts.MapPolicy.of(true));
        this.key = deployment.mapTokenKey();
    }

    /** {@code worlds} worlds (1 or 2) of one JVM on its endpoint, with {@code more} settings each. */
    static MapPlay boot(Path dir, String database, int worlds, Map<String, String> more) throws Exception {
        Path dataRoot = LiveRoot.of(TestInputs.dataRoot());
        Database.Config config = TestPostgres.scratch(database);
        String launcher = characters(config, dataRoot);
        int botPort = freePort();
        int endpoint = freePort();
        List<DeploymentConfig.World> list = new ArrayList<>();
        for (int n = 1; n <= worlds; n++) {
            Map<String, String> o = new TreeMap<>(Map.of("server_name", "W" + n, "server_port", "0", "session_id_sender_timer", "0",
                    "enforce_custom_client_version", "false", "max_logins_per_second", "1000", "max_connections_per_second", "1000",
                    "fastrsc_websocket", "true", "bot_transport_port", Integer.toString(botPort), "want_feature_websockets", "true",
                    "upstream_websocket", "false"));
            o.put("fastrsc_websocket_port", Integer.toString(endpoint));
            o.put("fastrsc_websocket_name", "jvm-a");
            o.putAll(more);
            list.add(new DeploymentConfig.World(n, "W" + n, REALM, dataRoot, CONF, o, false, 4, dir.resolve("w" + n), true));
        }
        DeploymentConfig c = new DeploymentConfig(config.withPool(8), false, Duration.ofSeconds(30), Duration.ofSeconds(2),
                Duration.ofMinutes(10), java.util.OptionalInt.empty(), List.of(REALM), list, Map.of(), "off");
        Worlds booted = Worlds.boot(c);
        Database db = Database.open(config);
        Deployment d = new Deployment(db, new PgBus(db, Endpoint.Mode.LIVE, Duration.ofMillis(100)), Duration.ofSeconds(30),
                Duration.ofMinutes(10));
        return new MapPlay(booted, db, d, endpoint, launcher);
    }

    /** The characters, all but {@link #STRANGER} one user's, and that user's launcher session: its token. */
    private static String characters(Database.Config database, Path dataRoot) throws Exception {
        ServerConfig config = ConfigParser.parse(ConfSettings.empty().read(dataRoot.resolve("connections.conf")).read(dataRoot.resolve(CONF)),
                dataRoot, CONF);
        SkillTable skills = SkillTable.of(config);
        String hash = BCrypt.hashpw("password1", BCrypt.gensalt(10, Streams.seeded(1).stream("bcrypt-salt", 0)));
        Database db = Database.open(database);
        try (Deployment d = new Deployment(db, new PgBus(db, Endpoint.Mode.STEPPED, Duration.ofMillis(200)), Duration.ofSeconds(30),
                Duration.ofMinutes(10))) {
            d.defineRealm(REALM);
            try (WorldNode node = d.register(90, "Setup", REALM, false);
                    PgCharacterStore store = new PgCharacterStore(node, new PgCharacterStore.RealmDefaults(120, 648,
                            skills.minLevels().clone(), skills.newXp()), 2)) {
                for (String name : java.util.stream.Stream.concat(MINE.stream(), java.util.stream.Stream.of(STRANGER)).toList()) {
                    store.create(new NewCharacter(name, hash, "127.0.0.1", "127.0.0.1", 10, 120, 648, 1_000, 1,
                            skills.minLevels().clone(), skills.newXp())).join();
                }
            }
        }
        String token = SessionTokens.mint(new SecureRandom());
        try (Database db2 = Database.open(database)) {
            db2.tx(c -> {
                try (PreparedStatement p = c.prepareStatement("UPDATE accounts SET user_id = (SELECT user_id FROM accounts WHERE"
                        + " lower(username) = lower(?)) WHERE lower(username) <> lower(?)")) {
                    p.setString(1, MINE.getFirst());
                    p.setString(2, STRANGER);
                    assertEquals(MINE.size(), p.executeUpdate());
                }
                try (PreparedStatement p = c.prepareStatement("UPDATE users SET online_limit = 100")) {
                    p.executeUpdate();
                }
                try (PreparedStatement p = c.prepareStatement("INSERT INTO session_tokens (token_hash, kind, user_id, created_ms,"
                        + " expires_ms, idle_ms) SELECT ?, 'launcher', a.user_id, 0, 9000000000000, 600000 FROM accounts a"
                        + " WHERE lower(a.username) = lower(?)")) {
                    p.setBytes(1, SessionTokens.digest(token));
                    p.setString(2, MINE.getFirst());
                    assertEquals(1, p.executeUpdate(), "the session");
                }
                return null;
            });
        }
        return token;
    }

    static int freePort() throws Exception {
        try (ServerSocket s = new ServerSocket(0)) {
            return s.getLocalPort();
        }
    }

    GameServer server(int world) {
        return worlds.worlds().get(world - 1).server();
    }

    /** A token of the user's website session that may play {@code control}. */
    String token(List<String> control) {
        long now = System.currentTimeMillis();
        MapToken t = new MapToken(REALM, MapToken.Audience.OWNER, "ann-user", MINE, -1, false, false, false, List.of(), control,
                MapSession.key(site.id()), now, now / 1000 + 100);
        return MapToken.sign(t, key.id(), key.secret(), JsonMapper.builder().build());
    }

    /** A map link signed in by a token that may play the user's characters. */
    TestMapLink link() throws Exception {
        return link(token(MINE));
    }

    TestMapLink link(String token) throws Exception {
        TestMapLink l = new TestMapLink(http, URI.create("ws://127.0.0.1:" + endpoint + PATH));
        open.add(l);
        l.hello(token);
        assertEquals(BotWire.WELCOME, l.next().type(), "welcomed");
        return l;
    }

    /** The launcher's link, its session the user's. */
    TestBotLink launcher() throws Exception {
        TestBotLink l = TestBotLink.webSocket(endpoint, PATH, launcher);
        open.add(l);
        if (l.welcome(WAIT) == null) {
            throw new AssertionError("the launcher's link not welcomed");
        }
        return l;
    }

    /** CONTROL of {@code name} on {@code world} as {@code id}, granted. */
    static void play(TestMapLink l, int id, int world, String name) throws Exception {
        l.controlOf(id, world, name);
        TestMapLink.Controlled c = l.controlled();
        assertEquals(id, c.id(), "the control's answer: " + c);
        assertEquals(0, c.state(), name + " granted: " + c);
    }

    <T> T on(int world, Callable<T> work) throws Exception {
        return server(world).call(work, 10_000);
    }

    /** What {@code read} makes of {@code name}'s player on {@code world}; null while it is not in the world. */
    <T> T of(int world, String name, Function<Player, T> read) throws Exception {
        GameServer s = server(world);
        return s.call(() -> {
            Player p = s.world().onlinePlayer.apply(Logins.usernameToHash(name));
            return p == null || !p.loggedIn ? null : read.apply(p);
        }, 10_000);
    }

    boolean online(int world, String name) throws Exception {
        return of(world, name, p -> true) != null;
    }

    /** Whether {@code name} is in the world {@code test} holds of. */
    boolean is(int world, String name, java.util.function.Predicate<Player> test) throws Exception {
        return Boolean.TRUE.equals(of(world, name, test::test));
    }

    /** {@code read} of {@code name}'s player, which must be in the world. */
    int count(int world, String name, java.util.function.ToIntFunction<Player> read) throws Exception {
        Integer n = of(world, name, read::applyAsInt);
        if (n == null) {
            throw new AssertionError(name + " not in world " + world);
        }
        return n;
    }

    /** How many sessions of {@code name} the realm holds: the one game session, or none. */
    long sessions(String name) {
        return db.idempotent(x -> {
            try (PreparedStatement p = x.prepareStatement("SELECT count(*) FROM game_sessions s JOIN accounts a ON a.id = s.account_id"
                    + " WHERE lower(a.username) = lower(?) AND s.world IS NOT NULL")) {
                p.setString(1, name);
                try (ResultSet rs = p.executeQuery()) {
                    rs.next();
                    return rs.getLong(1);
                }
            }
        });
    }

    /** The shop screens of world {@code world}'s players, as content opens a shop. */
    fastrsc.server.player.Shops shops(int world) throws Exception {
        java.lang.reflect.Field f = GameServer.class.getDeclaredField("playerTick");
        f.setAccessible(true);
        return ((fastrsc.server.player.PlayerTick) f.get(server(world))).packets().shops();
    }

    /** Whether the world's game log holds a line saying {@code message}, in any case, once its writer is flushed. */
    boolean logged(String message) throws Exception {
        on(1, () -> {
            server(1).world().gameLogs.flush();
            return null;
        });
        return db.idempotent(x -> {
            try (PreparedStatement p = x.prepareStatement("SELECT count(*) FROM game_log WHERE strpos(lower(coalesce(message, '') || ' '"
                    + " || coalesce(detail::text, '')), lower(?)) > 0")) {
                p.setString(1, message);
                try (ResultSet rs = p.executeQuery()) {
                    rs.next();
                    return rs.getLong(1) > 0;
                }
            }
        });
    }

    static void waitFor(Callable<Boolean> c, String what) throws Exception {
        waitFor(c, what, WAIT);
    }

    static void waitFor(Callable<Boolean> c, String what, Duration within) throws Exception {
        long deadline = System.nanoTime() + within.toNanos();
        while (System.nanoTime() < deadline) {
            if (Boolean.TRUE.equals(c.call())) {
                return;
            }
            Thread.sleep(50);
        }
        throw new AssertionError("not in " + within + ": " + what);
    }

    @Override
    public void close() {
        for (AutoCloseable c : open) {
            try {
                c.close();
            } catch (Exception e) {
                // closing anyway
            }
        }
        worlds.close();
        deployment.close();
        db.close();
    }
}
