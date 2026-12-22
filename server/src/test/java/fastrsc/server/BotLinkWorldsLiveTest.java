package fastrsc.server;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertNotNull;
import static org.junit.jupiter.api.Assertions.assertTrue;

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
import fastrsc.embeddedpg.HeldPort;
import fastrsc.server.login.BCrypt;
import fastrsc.server.login.SessionTokens;
import fastrsc.server.login.Logins;
import fastrsc.server.login.SkillTable;
import fastrsc.server.model.player.Player;
import fastrsc.server.net.BotWire;
import fastrsc.server.net.TestBotLink;
import fastrsc.server.persist.NewCharacter;
import fastrsc.server.rng.Streams;
import fastrsc.testing.TestInputs;
import fastrsc.world.config.ConfSettings;
import fastrsc.world.config.ConfigParser;
import fastrsc.world.config.ServerConfig;
import java.nio.file.Files;
import java.nio.file.Path;
import java.security.SecureRandom;
import java.sql.PreparedStatement;
import java.sql.ResultSet;
import java.time.Duration;
import java.util.ArrayList;
import java.util.List;
import java.util.Map;
import java.util.TreeMap;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

/**
 * One JVM's link (docs/launcher-tunnel.md §6, docs/bot-transport.md §12.2) on two worlds of a deployment booted in it:
 * WELCOME names the realm and both worlds; one link signed in by a launcher session opens its user's characters on
 * either, a 235 channel on one and a 69 channel on the other, each logging in and exchanging packets in its family's own
 * frames; another user's character is refused NOT_YOURS; a bad session token and the protocol before are refused on the
 * link; and revoking the session logs out the characters it opened and ends the link. The browser client's link, signed in
 * by the website's token for one character, through a tunnel: see {@link
 * #a_browser_link_plays_its_character_deflated_and_ends_with_the_website_session}. Needs {@code
 * -Dfastrsc.dataRoot}. A deliberate deviation (design §2, D-bot-transport).
 */
class BotLinkWorldsLiveTest {

    private static final String REALM = "radium";
    private static final String CONF = "uranium.conf";
    private static final Duration WAIT = Duration.ofSeconds(20);
    private static final List<String> MINE = List.of("Ann", "Ben", "Cat");
    private static final String STRANGER = "Dan";

    /** The characters made, all but {@link #STRANGER} one user's, and that user's launcher session: its token. */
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

    private static DeploymentConfig.World world(int number, Path dataRoot, Path logs, int botPort) {
        return world(number, dataRoot, logs, botPort, Map.of());
    }

    private static DeploymentConfig.World world(int number, Path dataRoot, Path logs, int botPort, Map<String, String> more) {
        Map<String, String> o = new TreeMap<>(Map.of("server_name", "W" + number, "server_port", "0", "session_id_sender_timer", "0",
                "enforce_custom_client_version", "false", "max_logins_per_second", "1000", "max_connections_per_second", "1000",
                "fastrsc_websocket", "true", "bot_transport_port", Integer.toString(botPort)));
        o.putAll(more);
        return new DeploymentConfig.World(number, "W" + number, REALM, dataRoot, CONF, o, false, 4, logs.resolve("w" + number), true);
    }

    private static boolean online(GameServer server, String name) throws Exception {
        return server.call(() -> {
            Player p = server.world().onlinePlayer.apply(Logins.usernameToHash(name));
            return p != null && p.loggedIn;
        }, 10_000);
    }

    private static void waitFor(java.util.concurrent.Callable<Boolean> c, String what) throws Exception {
        long deadline = System.nanoTime() + WAIT.toNanos();
        while (System.nanoTime() < deadline) {
            if (c.call()) {
                return;
            }
            Thread.sleep(50);
        }
        throw new AssertionError("not in " + WAIT + ": " + what);
    }

    /** Whether {@code channel} is sent three game frames, each within {@link #WAIT}: its join's. */
    private static boolean joined(TestBotLink l, int channel) throws Exception {
        for (int n = 0; n < 3; n++) {
            if (l.frame(channel, WAIT) == null) {
                return false;
            }
        }
        return true;
    }

    /** {@code name}'s fight held on, its combat and its last shot not yet over, until {@link #endFight}. */
    private static void holdFight(GameServer server, String name) throws Exception {
        assertTrue(server.call(() -> {
            Player fighting = server.world().onlinePlayer.apply(Logins.usernameToHash(name));
            fighting.combatTimer = Long.MAX_VALUE / 2;
            fighting.lastShot = Long.MAX_VALUE / 2;
            return true;
        }, 10_000));
    }

    /** {@code name}'s fight's last blow now: over in its 10 s. */
    private static void endFight(GameServer server, String name) throws Exception {
        assertTrue(server.call(() -> {
            Player fighting = server.world().onlinePlayer.apply(Logins.usernameToHash(name));
            fighting.combatTimer = server.world().gameTime();
            fighting.lastShot = 0;
            return true;
        }, 10_000));
    }

    /** Waits until {@code n} more of {@code server}'s ticks have run. */
    private static void ticks(GameServer server, int n) throws Exception {
        long until = server.call(() -> server.world().tick(), 10_000) + n;
        waitFor(() -> server.call(() -> server.world().tick(), 10_000) >= until, n + " ticks");
    }

    /**
     * The JVM's one WebSocket endpoint ({@code fastrsc_websocket_port}, {@code /ws/<fastrsc_websocket_name>}): one link
     * over it opens characters on both worlds of the JVM, neither world opens a WebSocket port of its own under {@code
     * upstream_websocket: false}, a game WebSocket and any other path are refused there, and each world publishes the
     * endpoint's name for the website's world list.
     */
    @Test
    void one_websocket_endpoint_serves_every_world_of_its_jvm_and_each_world_publishes_its_name(@TempDir Path dir) throws Exception {
        Path dataRoot = LiveRoot.of(TestInputs.dataRoot());
        Database.Config database = TestPostgres.scratch("botendpoint");
        String session = characters(database, dataRoot);
        int botPort = HeldPort.forTheJvm();
        int endpoint = HeldPort.forTheJvm();
        Map<String, String> more = Map.of("want_feature_websockets", "true", "upstream_websocket", "false",
                "fastrsc_websocket_port", Integer.toString(endpoint), "fastrsc_websocket_name", "jvm-a");
        DeploymentConfig c = new DeploymentConfig(database.withPool(8), false, Duration.ofSeconds(30), Duration.ofSeconds(2),
                Duration.ofMinutes(10), java.util.OptionalInt.empty(), List.of(REALM), List.of(world(1, dataRoot, dir, botPort, more),
                        world(2, dataRoot, dir, botPort, more)), Map.of(), "off");
        try (Worlds worlds = Worlds.boot(c); Database db = Database.open(database);
                Deployment d = new Deployment(db, new PgBus(db, Endpoint.Mode.LIVE, Duration.ofMillis(100)), Duration.ofSeconds(30),
                        Duration.ofMinutes(10))) {
            GameServer one = worlds.worlds().get(0).server();
            GameServer two = worlds.worlds().get(1).server();
            assertEquals(-1, one.webSocketPort(), "no WebSocket port of world 1's own");
            assertEquals(-1, two.webSocketPort(), "nor of world 2's");
            assertEquals(Map.of(1, "jvm-a", 2, "jvm-a"), d.links(), "each world names the JVM's endpoint");

            try (fastrsc.server.net.WebSocketClient plain = new fastrsc.server.net.WebSocketClient(endpoint, false)) {
                assertEquals(403, plain.request("GET /ws/jvm-a HTTP/1.1", "Host: localhost", "Upgrade: websocket", "Connection: Upgrade",
                        "Sec-WebSocket-Key: " + fastrsc.server.net.WebSocketClient.key(), "Sec-WebSocket-Version: 13",
                        "Sec-WebSocket-Protocol: binary"), "the game's own WebSocket refused on the endpoint");
            }
            try (fastrsc.server.net.WebSocketClient other = new fastrsc.server.net.WebSocketClient(endpoint, false)) {
                assertEquals(200, other.request("GET /ws/1 HTTP/1.1", "Host: localhost", "Upgrade: websocket", "Connection: Upgrade",
                        "Sec-WebSocket-Key: " + fastrsc.server.net.WebSocketClient.key(), "Sec-WebSocket-Version: 13",
                        "Sec-WebSocket-Protocol: " + fastrsc.server.net.WebSocketWire.BOT_SUBPROTOCOL),
                        "a world's own path is no link's: no upgrade");
            }

            TestBotLink l = TestBotLink.webSocket(endpoint, "/ws/jvm-a", session);
            TestBotLink.Welcome w = l.welcome(WAIT);
            assertNotNull(w, "WELCOME answers HELLO on the endpoint");
            assertEquals(List.of(1, 2), w.worlds(), "both worlds of the JVM, on its one WebSocket");
            l.open(0, 1, 10010, "Ann");
            assertEquals(BotWire.OK, l.opened(0, WAIT).status(), "a channel on world 1");
            l.open(1, 2, 10010, "Ben");
            assertEquals(BotWire.OK, l.opened(1, WAIT).status(), "a channel on world 2, over the same link");
            waitFor(() -> online(one, "Ann") && online(two, "Ben"), "each on its own world");
            assertTrue(!online(two, "Ann") && !online(one, "Ben"));
            l.close();
        }
    }

    @Test
    void one_link_opens_its_users_characters_on_two_worlds_of_its_jvm(@TempDir Path dir) throws Exception {
        Path dataRoot = LiveRoot.of(TestInputs.dataRoot());
        Database.Config database = TestPostgres.scratch("botworlds");
        String session = characters(database, dataRoot);
        int botPort = HeldPort.forTheJvm();
        DeploymentConfig c = new DeploymentConfig(database.withPool(8), false, Duration.ofSeconds(30), Duration.ofSeconds(2),
                Duration.ofMinutes(10), java.util.OptionalInt.empty(), List.of(REALM), List.of(world(1, dataRoot, dir, botPort),
                        world(2, dataRoot, dir, botPort)), Map.of(), "off");
        try (Worlds worlds = Worlds.boot(c); Database db = Database.open(database)) {
            GameServer one = worlds.worlds().get(0).server();
            GameServer two = worlds.worlds().get(1).server();

            TestBotLink l = TestBotLink.tcp(botPort, "127.0.0.1", session);
            TestBotLink.Welcome w = l.welcome(WAIT);
            assertNotNull(w, "WELCOME answers HELLO");
            assertEquals(BotWire.PROTOCOL, w.protocol());
            assertEquals(REALM, w.realm());
            assertEquals(List.of(1, 2), w.worlds(), "both worlds of the JVM, on the one port");

            l.open(0, 1, 235, "Ann");
            TestBotLink.Opened ann = l.opened(0, WAIT);
            assertEquals(BotWire.OK, ann.status(), "a 235 channel on world 1: " + ann);
            assertEquals(0x40, ann.code() & 0x40, "235's own success code");
            l.open(1, 2, 69, "Ben");
            TestBotLink.Opened ben = l.opened(1, WAIT);
            assertEquals(BotWire.OK, ben.status(), "a 69 channel on world 2: " + ben);
            assertTrue(ben.code() <= 1, "69's own success code: " + ben);
            l.open(2, 2, 10010, "Cat");
            assertEquals(BotWire.OK, l.opened(2, WAIT).status(), "a custom channel on world 2");
            waitFor(() -> online(one, "Ann") && online(two, "Ben") && online(two, "Cat"), "each on its own world");
            assertTrue(!online(two, "Ann") && !online(one, "Ben"));
            for (int ch = 0; ch < 3; ch++) {
                assertTrue(joined(l, ch), "channel " + ch + "'s join, read in its family's frames");
            }
            // 235 sends its heartbeat as 67 in the clear; 69 its own as 5: both read, each player still in its world.
            for (int i = 0; i < 3; i++) {
                l.packet(0, 67);
                l.packet(1, 5);
                Thread.sleep(500);
            }
            assertTrue(online(one, "Ann") && online(two, "Ben"));

            l.open(3, 1, 10010, STRANGER);
            assertEquals(new TestBotLink.Opened(3, BotWire.NOT_YOURS, 3, 0), l.opened(3, WAIT), "another user's character");
            l.open(3, 1, 177, STRANGER);
            TestBotLink.Opened old = l.opened(3, WAIT);
            assertEquals(BotWire.NOT_YOURS, old.status(), "refused in 177's codes too");
            assertTrue(!l.ended(), "a refusal leaves the link and its channels up");

            TestBotLink bad = TestBotLink.tcp(botPort, "127.0.0.1", "Zzzzzzzzzz0123456789");
            TestBotLink.Error rejected = bad.error(WAIT);
            assertNotNull(rejected, "a session token of no sign-in");
            assertEquals(BotWire.SESSION_REJECTED, rejected.code(), rejected.text());
            TestBotLink before = TestBotLink.tcp(botPort, "127.0.0.1", session, 0, 1);
            TestBotLink.Error unsupported = before.error(WAIT);
            assertNotNull(unsupported, "protocol 1");
            assertEquals(BotWire.UNSUPPORTED, unsupported.code(), unsupported.text());

            // A second link of the session, from another loopback address, which nothing has refused: the check a refusal
            // asks for comes at most once in 5 s (BotTransport.recheck), so the refusals above leave one due on l, which may
            // run before the revoke below or after it, and end l before it answers another OPEN.
            TestBotLink after = TestBotLink.tcp(botPort, "127.0.0.2", session);
            assertNotNull(after.welcome(WAIT), "a second link of the session");

            // The session revoked as the website revokes it: the characters it opened are kicked on both worlds, and a link,
            // which checks its session again on a refusal, ends.
            List<Object> ids = db.idempotent(x -> {
                List<Object> out = new ArrayList<>();
                try (PreparedStatement p = x.prepareStatement("SELECT t.user_id, t.handle, (SELECT count(*) FROM game_sessions g WHERE"
                        + " g.token_hash = t.token_hash) FROM session_tokens t WHERE t.token_hash = ?")) {
                    p.setBytes(1, SessionTokens.digest(session));
                    try (ResultSet rs = p.executeQuery()) {
                        rs.next();
                        out.add(rs.getLong(1));
                        out.add(rs.getString(2));
                        out.add(rs.getLong(3));
                    }
                }
                return out;
            });
            assertEquals(3L, ids.get(2), "each character claimed under the session");
            try (Deployment d = new Deployment(db, new PgBus(db, Endpoint.Mode.LIVE, Duration.ofMillis(100)), Duration.ofSeconds(30),
                    Duration.ofMinutes(10))) {
                Accounts accounts = new Accounts(d, Map.of(REALM, Accounts.RealmRules.DEFAULT), () -> null, id -> null, dir,
                        System::currentTimeMillis);
                assertTrue(accounts.launchers().revoke((Long) ids.get(0), (String) ids.get(1)));
                waitFor(() -> !online(one, "Ann") && !online(two, "Ben") && !online(two, "Cat"), "every character it opened kicked");
            }
            after.open(0, 1, 10010, "Ann");
            TestBotLink.Opened gone = after.opened(0, WAIT);
            assertNotNull(gone, "the OPEN answered");
            assertEquals(BotWire.NOT_YOURS, gone.status(), "the session opens nothing now: " + gone);
            TestBotLink.Error ended = after.error(WAIT);
            assertNotNull(ended, "the link ends");
            assertEquals(BotWire.SESSION_REJECTED, ended.code(), ended.text());
            // l ends too: by the check its earlier refusals left due, or by the one this refusal asks for.
            try {
                l.open(4, 1, 10010, "Ann");
            } catch (java.io.IOException e) {
                // Closed under the write by that check: its ERROR is read below.
            }
            TestBotLink.Opened refused = l.opened(4, WAIT);
            assertTrue(refused == null ? l.ended() : refused.status() == BotWire.NOT_YOURS, "refused, or ended first: " + refused);
            TestBotLink.Error lEnded = l.error(WAIT);
            assertNotNull(lEnded, "the first link ends");
            assertEquals(BotWire.SESSION_REJECTED, lEnded.code(), lEnded.text());
            for (TestBotLink x : new TestBotLink[] {l, bad, before, after}) {
                x.close();
            }
        }
    }

    /**
     * A link whose token its check finds opening nothing is signed out before it ends: each of its players sent an
     * ordinary logout request and its connection closed two ticks on (D-self-service-logout), and the link's ERROR 11
     * written once every channel has closed. One free to log out is sent the logout and then its CLOSED; one in a fight is
     * sent the refusal (CantLogout) and its CLOSED, and stays in the world until the fight is over, as a client going away
     * does (RSCConnectionHandler.java:149, UnregisterRequest.java:50-69). The ERROR comes last.
     * A deliberate deviation (design §2, D-self-service-logout).
     */
    @Test
    void a_link_whose_token_opens_nothing_logs_its_players_out_before_its_error(@TempDir Path dir) throws Exception {
        Path dataRoot = LiveRoot.of(TestInputs.dataRoot());
        Database.Config database = TestPostgres.scratch("botsignout");
        String session = characters(database, dataRoot);
        int botPort = HeldPort.forTheJvm();
        DeploymentConfig c = new DeploymentConfig(database.withPool(8), false, Duration.ofSeconds(30), Duration.ofSeconds(2),
                Duration.ofMinutes(10), java.util.OptionalInt.empty(), List.of(REALM), List.of(world(1, dataRoot, dir, botPort)), Map.of(),
                "off");
        try (Worlds worlds = Worlds.boot(c); Database db = Database.open(database)) {
            GameServer one = worlds.worlds().get(0).server();
            TestBotLink l = TestBotLink.tcp(botPort, "127.0.0.1", session);
            assertNotNull(l.welcome(WAIT), "WELCOME");
            l.open(0, 1, 10010, "Ann");
            assertEquals(BotWire.OK, l.opened(0, WAIT).status());
            l.open(1, 1, 10010, "Ben");
            assertEquals(BotWire.OK, l.opened(1, WAIT).status());
            waitFor(() -> online(one, "Ann") && online(one, "Ben"), "both in the world");
            // Ben in a fight that lasts until the test ends it.
            holdFight(one, "Ben");
            // The token gone with no revocation's logout of the characters it opened: the link's check alone finds it.
            db.idempotent(x -> {
                try (PreparedStatement p = x.prepareStatement("DELETE FROM session_tokens WHERE token_hash = ?")) {
                    p.setBytes(1, SessionTokens.digest(session));
                    assertEquals(1, p.executeUpdate());
                }
                return null;
            });
            l.open(2, 1, 10010, STRANGER);
            assertEquals(BotWire.NOT_YOURS, l.opened(2, WAIT).status(), "a refusal, which asks for the check");
            TestBotLink.Error ended = l.error(WAIT);
            assertNotNull(ended, "the link ends");
            assertEquals(BotWire.SESSION_REJECTED, ended.code(), ended.text());
            assertTrue(online(one, "Ben"), "held by its fight after its connection closed");

            List<String> order = l.order();
            assertEquals("ERROR " + BotWire.SESSION_REJECTED, order.getLast(), "the ERROR last: " + order);
            int logout = order.indexOf("DATA 0 4");
            int annClosed = order.indexOf("CLOSED 0");
            assertTrue(logout >= 0 && logout < annClosed, "Ann's logout (4), then its CLOSED: " + order);
            int refused = order.indexOf("DATA 1 183");
            int benClosed = order.indexOf("CLOSED 1");
            assertTrue(refused >= 0 && refused < benClosed, "Ben's refusal (183), then its CLOSED: " + order);
            for (int i = annClosed + 1; i < order.size(); i++) {
                assertTrue(!order.get(i).startsWith("DATA 0 "), "nothing of Ann's after its CLOSED: " + order);
            }
            waitFor(() -> !online(one, "Ann"), "Ann logged out");
            assertTrue(online(one, "Ben"), "still held by its fight");
            endFight(one, "Ben");
            waitFor(() -> !online(one, "Ben"), "the fight over, Ben leaves");
            l.close();
        }
    }

    /**
     * The website's browser client on our deployment's terms: the WebSocket port takes bot links alone, a plain game
     * WebSocket refused (D-ws-bot-links-only); a browser link from a remote host through the trusted proxy, signed in by the
     * browser token the website minted for one character of its session, offering no zstd, is granted permessage-deflate,
     * as a browser offers it, every message compressed by it, and opens that character alone; a bot link granted zstd sends
     * nothing deflated; a host's browser links are capped apart from its bot links, and a browser channel's player is held to
     * {@code max_players_per_ip} while a bot channel's from the same host is not; and the website session's end logs the
     * character out, held by its fight as a lost connection is, and ends the link. A deliberate deviation (design §2, D-browser-link).
     * The session's end no way out of the fight: a deliberate deviation (design §2, D-self-service-logout).
     */
    @Test
    void a_browser_link_plays_its_character_deflated_and_ends_with_the_website_session(@TempDir Path dir) throws Exception {
        Path dataRoot = LiveRoot.of(TestInputs.dataRoot());
        Database.Config database = TestPostgres.scratch("browserlink");
        String launcher = characters(database, dataRoot);
        Path cert = dir.resolve("cert.pem");
        Path key = dir.resolve("key.pem");
        try (java.io.InputStream c = BotLinkWorldsLiveTest.class.getResourceAsStream("net/cert.pem");
                java.io.InputStream k = BotLinkWorldsLiveTest.class.getResourceAsStream("net/key.pem")) {
            Files.write(cert, c.readAllBytes());
            Files.write(key, k.readAllBytes());
        }
        int botPort = HeldPort.forTheJvm();
        int wsPort = HeldPort.forTheJvm();
        Map<String, String> more = new TreeMap<>(Map.of("want_feature_websockets", "true", "fastrsc_websocket_port", Integer.toString(wsPort),
                "ssl_server_cert_path", cert.toString(), "ssl_server_key_path", key.toString(), "trusted_proxies", "127.0.0.1",
                "client_address_headers", "CF-Connecting-IP", "upstream_websocket", "false", "max_players_per_ip", "1",
                "bot_transport_max_links_per_ip", "1", "bot_transport_max_browser_links_per_ip", "2"));
        more.put("fastrsc_websocket_name", "kimchi-1");
        DeploymentConfig c = new DeploymentConfig(database.withPool(8), false, Duration.ofSeconds(30), Duration.ofSeconds(2),
                Duration.ofMinutes(10), java.util.OptionalInt.empty(), List.of(REALM), List.of(world(1, dataRoot, dir, botPort, more)),
                Map.of(), "off");
        String home = "203.0.113.9";
        try (Worlds worlds = Worlds.boot(c); Database db = Database.open(database);
                Deployment d = new Deployment(db, new PgBus(db, Endpoint.Mode.LIVE, Duration.ofMillis(100)), Duration.ofSeconds(30),
                        Duration.ofMinutes(10))) {
            GameServer one = worlds.worlds().get(0).server();
            Accounts accounts = new Accounts(d, Map.of(REALM, Accounts.RealmRules.DEFAULT), () -> null, id -> null, dir,
                    System::currentTimeMillis);
            long user = db.idempotent(x -> {
                try (PreparedStatement p = x.prepareStatement("SELECT user_id FROM accounts WHERE lower(username) = 'ann'");
                        ResultSet rs = p.executeQuery()) {
                    rs.next();
                    return rs.getLong(1);
                }
            });
            accounts.users().link(null, user, "discord", "browser-ann", false);
            long login = db.idempotent(x -> {
                try (PreparedStatement p = x.prepareStatement("SELECT id FROM user_logins WHERE user_id = ?")) {
                    p.setLong(1, user);
                    try (ResultSet rs = p.executeQuery()) {
                        rs.next();
                        return rs.getLong(1);
                    }
                }
            });
            Accounts.MapSession site = accounts.userLogin(user, login, "127.0.0.1", "test", Accounts.MapPolicy.of(true));
            String ann = accounts.users().playToken(user, site.id(), "Ann", 1, 120_000, 900_000).token();
            String ben = accounts.users().playToken(user, site.id(), "Ben", 1, 120_000, 900_000).token();

            try (fastrsc.server.net.WebSocketClient plain = new fastrsc.server.net.WebSocketClient(wsPort, false)) {
                assertEquals(403, plain.request("GET /ws/kimchi-1 HTTP/1.1", "Host: localhost", "Upgrade: websocket", "Connection: Upgrade",
                        "Sec-WebSocket-Key: " + fastrsc.server.net.WebSocketClient.key(), "Sec-WebSocket-Version: 13",
                        "Sec-WebSocket-Protocol: binary"), "the game's own WebSocket refused (D-ws-bot-links-only)");
            }

            TestBotLink a = TestBotLink.webSocket(wsPort, "/ws/kimchi-1", home, ann, 0);
            TestBotLink.Welcome w = a.welcome(WAIT);
            assertNotNull(w, "a remote browser link offering no zstd is welcomed");
            assertEquals(0, w.capabilities(), "and is granted no zstd");
            assertTrue(a.deflate(), "but permessage-deflate");
            a.open(1, 1, 10010, "Cat");
            assertEquals(BotWire.NOT_YOURS, a.opened(1, WAIT).status(), "another character of the user's, not the token's");
            a.open(0, 1, 10010, "Ann");
            TestBotLink.Opened opened = a.opened(0, WAIT);
            assertEquals(BotWire.OK, opened.status(), "the token's character: " + opened);
            assertEquals(0x40, opened.code() & 0x40);
            assertTrue(joined(a, 0), "joined");
            waitFor(() -> online(one, "Ann"), "Ann in the world");
            assertTrue(a.deflatedMessages() >= 3, "the link's messages deflated: " + a.deflatedMessages());
            assertEquals(0, a.plainMessages(), "every one of them");

            TestBotLink b = TestBotLink.webSocket(wsPort, "/ws/kimchi-1", home, ben, 0);
            assertNotNull(b.welcome(WAIT), "a second browser link from the host");
            b.open(0, 1, 10010, "Ben");
            TestBotLink.Opened full = b.opened(0, WAIT);
            assertEquals(new TestBotLink.Opened(0, BotWire.REFUSED, 6, 0), full, "the host's players at max_players_per_ip");
            TestBotLink bare = TestBotLink.webSocket(wsPort, "/ws/kimchi-1", home, launcher, 0);
            TestBotLink.Error zstd = bare.error(WAIT);
            assertNotNull(zstd);
            assertEquals(BotWire.COMPRESSION_REQUIRED, zstd.code(), "a launcher's session still needs zstd from afar");
            bare.close();
            TestBotLink third = TestBotLink.webSocket(wsPort, "/ws/kimchi-1", home, ann, 0);
            TestBotLink.Error tooMany = third.error(WAIT);
            assertNotNull(tooMany, "a third browser link from the host");
            assertEquals(BotWire.TOO_MANY, tooMany.code(), tooMany.text());
            third.close();
            Thread.sleep(500);

            TestBotLink bots = TestBotLink.webSocket(wsPort, "/ws/kimchi-1", home, launcher, 20);
            TestBotLink.Welcome bw = bots.welcome(WAIT);
            assertNotNull(bw, "a bot link from the host besides its browser links");
            assertEquals(BotWire.ZSTD, bw.capabilities());
            bots.open(0, 1, 10010, "Cat");
            assertEquals(BotWire.OK, bots.opened(0, WAIT).status(), "a bot player held to the bot cap, not max_players_per_ip");
            assertTrue(joined(bots, 0), "Cat joined");
            assertTrue(bots.deflate(), "the bot link's upgrade granted permessage-deflate, as it grants it to any");
            assertEquals(0, bots.deflatedMessages(), "but zstd granted, nothing is deflated over it");
            assertTrue(bots.plainMessages() > 0);

            // In a fight: the session's end is no way out of it. Its logout request is refused, as the logout button's
            // would be, and its connection closed, which waits out the fight as a client going away does
            // (RSCConnectionHandler.java:149, UnregisterRequest.java:50-69): not a kick.
            holdFight(one, "Ann");
            assertTrue(accounts.endSessionOf(user, site.id(), "revoked by its user"));
            TestBotLink.Closed closed = a.closed(0, WAIT);
            assertEquals(new TestBotLink.Closed(0, BotWire.BY_SERVER), closed, "its channel closed by the server");
            assertTrue(online(one, "Ann"), "held by the fight after its connection closed");
            ticks(one, 5);
            assertTrue(online(one, "Ann"), "still held: the fight is not over");
            endFight(one, "Ann");
            waitFor(() -> !online(one, "Ann"), "the fight over, the character it opened leaves");
            assertTrue(online(one, "Cat"), "the launcher's character stays");
            // The link's check of its token, due since Cat's refusal, may have ended it during the fight: then the open is
            // never answered.
            TestBotLink.Opened gone = null;
            try {
                a.open(2, 1, 10010, "Ann");
                gone = a.opened(2, WAIT);
            } catch (java.io.IOException ended) {
                // The link already ended.
            }
            assertTrue(gone == null || gone.status() == BotWire.NOT_YOURS, "the token opens nothing now: " + gone);
            TestBotLink.Error ended = a.error(WAIT);
            assertNotNull(ended, "the browser link ends");
            assertEquals(BotWire.SESSION_REJECTED, ended.code(), ended.text());
            for (TestBotLink x : new TestBotLink[] {a, b, third, bots, bare}) {
                x.close();
            }
        }
    }
}
