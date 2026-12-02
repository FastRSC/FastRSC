package fastrsc.server;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertNotNull;
import static org.junit.jupiter.api.Assertions.assertTrue;
import static org.junit.jupiter.api.Assumptions.assumeTrue;

import fastrsc.backbone.Database;
import fastrsc.backbone.OneWorld;
import fastrsc.backbone.testing.TestPostgres;
import fastrsc.server.login.BCrypt;
import fastrsc.server.login.LoginTokens;
import fastrsc.server.login.SkillTable;
import fastrsc.server.net.BotWire;
import fastrsc.server.net.TestBotLink;
import fastrsc.server.persist.NewCharacter;
import fastrsc.server.rng.Streams;
import fastrsc.world.config.ConfSettings;
import fastrsc.world.config.ConfigParser;
import fastrsc.world.config.ServerConfig;
import java.io.IOException;
import java.io.InputStream;
import java.net.ServerSocket;
import java.nio.file.Files;
import java.nio.file.Path;
import java.security.SecureRandom;
import java.sql.Connection;
import java.sql.DriverManager;
import java.sql.PreparedStatement;
import java.time.Duration;
import java.util.HashMap;
import java.util.Map;
import java.util.TreeMap;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

/**
 * The bot transport on a live world (docs/bot-transport.md): links over TCP and over the WebSocket port's subprotocol,
 * channels opened by login token alone and played as a socket's connection, a takeover and a reattach within the hold
 * that leave the player in the world, a hold that runs out as a lost connection, a logout that ends its channel at once,
 * the per-host caps, and a remote client's link through a trusted proxy refused unless it offers zstd, and played through
 * it when it does. Runs only with {@code -Dfastrsc.dataRoot}.
 * The transport: a deliberate deviation (design §2, D-bot-transport).
 * The reattach: a deliberate deviation (design §2, D-bot-reattach).
 * The per-host bot cap: a deliberate deviation (design §2, D-bot-per-ip).
 * A bot channel's login never held to the host's login read rate: a deliberate deviation (design §2, D-login-read-rate).
 */
class BotTransportLiveTest {

    private static final Duration WAIT = Duration.ofSeconds(15);
    private static final int CONFIGS = 19;
    private static final int LOGOUT = 102;
    private static final int LOGGED_OUT = 4;
    private static final int HOLD_SECONDS = 3;
    private static final String[] NAMES = {"Alice", "Bob", "Carol", "Dave", "Erin", "Frank"};

    @Test
    void links_open_characters_by_token_and_reattach_them(@TempDir Path dir) throws Exception {
        String root = System.getProperty("fastrsc.dataRoot");
        assumeTrue(root != null && Files.isDirectory(Path.of(root)), "needs -Dfastrsc.dataRoot");
        Path dataRoot = Path.of(root);
        Database.Config database = TestPostgres.scratch("bots");
        Map<String, String> tokens = accounts(dataRoot, database);
        int botPort = freePort();
        int wsPort = freePort();
        GameServer server = boot(dir, dataRoot, database, botPort, wsPort);
        try {
            server.startLiveTicks();

            TestBotLink one = TestBotLink.tcp(botPort, "127.0.0.1");
            TestBotLink.Welcome w = one.welcome(WAIT);
            assertNotNull(w, "WELCOME answers HELLO");
            assertEquals(1, w.protocol());
            assertEquals(HOLD_SECONDS, w.hold());
            assertEquals(CONFIGS, w.configs()[2] & 0xFF, "WELCOME carries the configs frame");

            one.open(0, "Alice", tokens.get("Alice"));
            TestBotLink.Opened alice = one.opened(0, WAIT);
            assertEquals(BotWire.OK, alice.status(), "a token opens its account: " + alice);
            assertEquals(0x40, alice.code() & 0x40, "with the custom login's success code");
            assertEquals(CONFIGS, one.frame(0, WAIT).opcode(), "the channel's stream is a custom join's, the configs first");

            one.open(1, "Bob", "Abcdefghij0123456789");
            assertEquals(new TestBotLink.Opened(1, BotWire.TOKEN_REJECTED, 3, 0), one.opened(1, WAIT), "a token of no account");
            one.open(1, "Bob", "password1");
            assertEquals(BotWire.TOKEN_REJECTED, one.opened(1, WAIT).status(), "a password is never taken");
            one.open(1, "Bob", tokens.get("Alice"));
            assertEquals(BotWire.TOKEN_REJECTED, one.opened(1, WAIT).status(), "another account's token");
            one.open(1, "Bob", tokens.get("Bob"));
            assertEquals(BotWire.OK, one.opened(1, WAIT).status(), "the channel id is free again after a refusal");
            assertEquals(CONFIGS, one.frame(1, WAIT).opcode());
            int before = one.batches();
            Thread.sleep(2000);
            assertTrue(one.batches() >= before + 2, "a batch a tick: " + (one.batches() - before));

            // A takeover: the same token on another link while the first still holds the channel.
            TestBotLink two = TestBotLink.tcp(botPort, "127.0.0.1");
            assertNotNull(two.welcome(WAIT));
            two.open(5, "Alice", tokens.get("Alice"));
            assertEquals(BotWire.OK, two.opened(5, WAIT).status(), "a reattach answers OK");
            assertEquals(new TestBotLink.Closed(0, BotWire.TAKEN_OVER), one.closed(0, WAIT), "the old channel is told it was taken over");
            assertEquals(CONFIGS, two.frame(5, WAIT).opcode(), "the full login state, the configs first");

            // A lost link within the hold: the player stays, and the reopen reattaches it.
            two.cut();
            Thread.sleep(500);
            TestBotLink three = TestBotLink.webSocket(wsPort, "/");
            assertNotNull(three.welcome(WAIT), "a link over the WebSocket port's subprotocol");
            three.open(0, "Alice", tokens.get("Alice"));
            assertEquals(BotWire.OK, three.opened(0, WAIT).status());
            assertEquals(CONFIGS, three.frame(0, WAIT).opcode());
            assertNotNull(three.await(0, 191, WAIT), "the next tick sends the player's region and view as new");
            String log = Files.readString(Path.of(server.logFile()));
            assertEquals(1, count(log, "login name=Alice"), "Alice joined once, whatever the links did");
            assertEquals(2, count(log, "reattach name=Alice"), "and was reattached twice");

            // A logout in the channel ends it at once, never held; what the client still sends for the channel, crossing the
            // server's CLOSED, is dropped, and the link's other channels play on.
            three.open(1, "Frank", tokens.get("Frank"));
            assertEquals(BotWire.OK, three.opened(1, WAIT).status());
            assertTrue(logOut(three, 0), "the logout confirmed and the channel closed by the server");
            three.packet(0, 67);
            three.closeChannel(0);
            three.drain(1);
            assertNotNull(three.frame(1, WAIT), "Frank's channel plays on");
            assertTrue(!three.ended(), "the link survives a channel the server closed");
            TestBotLink.Opened again = openRetrying(three, 0, "Alice", tokens.get("Alice"));
            assertEquals(BotWire.OK, again.status(), "after the logout an open is an ordinary login: " + again);
            assertNotNull(three.await(0, CONFIGS, WAIT), "joined");
            assertEquals(2, count(Files.readString(Path.of(server.logFile())), "login name=Alice"));

            // A hold that runs out: the player leaves as a lost connection; the next open logs in again.
            one.cut();
            Thread.sleep((HOLD_SECONDS + 3) * 1000L);
            TestBotLink four = TestBotLink.tcp(botPort, "127.0.0.1");
            assertNotNull(four.welcome(WAIT));
            TestBotLink.Opened bob = openRetrying(four, 0, "Bob", tokens.get("Bob"));
            assertEquals(BotWire.OK, bob.status(), "Bob logs in again: " + bob);
            assertNotNull(four.await(0, CONFIGS, WAIT), "joined");
            log = Files.readString(Path.of(server.logFile()));
            assertEquals(2, count(log, "login name=Bob"), "past the hold Bob left and joined again");
            assertEquals(0, count(log, "reattach name=Bob"));

            // The per-host caps, from a host that is not exempt (127.0.0.2): two links, two bot players.
            TestBotLink a = TestBotLink.tcp(botPort, "127.0.0.2");
            TestBotLink b = TestBotLink.tcp(botPort, "127.0.0.2");
            assertNotNull(a.welcome(WAIT));
            assertNotNull(b.welcome(WAIT));
            assertTrue(TestBotLink.refusedAtAccept(botPort, "127.0.0.2", Duration.ofSeconds(5)), "a third link is closed at accept");
            a.open(0, "Carol", tokens.get("Carol"));
            assertEquals(BotWire.OK, a.opened(0, WAIT).status());
            b.open(0, "Dave", tokens.get("Dave"));
            assertEquals(BotWire.OK, b.opened(0, WAIT).status());
            a.open(1, "Erin", tokens.get("Erin"));
            assertEquals(new TestBotLink.Opened(1, BotWire.BOT_LIMIT, 6, 0), a.opened(1, WAIT), "a third bot player from the host");
            a.packet(9, 67);
            assertEquals(BotWire.PROTOCOL_ERROR, a.error(WAIT).code(), "DATA on a channel never opened ends the link");

            // Through a tunnel: a remote client's link, its address from the trusted proxy's header, must offer zstd; one
            // that does plays its channels through one zstd stream. Every link above, from loopback, went uncompressed.
            TestBotLink bare = TestBotLink.webSocket(wsPort, "/", "203.0.113.7", 0);
            TestBotLink.Error refused = bare.error(WAIT);
            assertNotNull(refused, "a remote HELLO offering no zstd is refused");
            assertEquals(BotWire.COMPRESSION_REQUIRED, refused.code(), refused.text());
            TestBotLink zipped = TestBotLink.webSocket(wsPort, "/", "203.0.113.7", 20);
            TestBotLink.Welcome zw = zipped.welcome(WAIT);
            assertNotNull(zw);
            assertEquals(BotWire.ZSTD, zw.capabilities(), "zstd granted");
            assertEquals(CONFIGS, zw.configs()[2] & 0xFF, "WELCOME itself uncompressed");
            zipped.open(0, "Erin", tokens.get("Erin"));
            assertEquals(BotWire.OK, zipped.opened(0, WAIT).status());
            assertEquals(CONFIGS, zipped.frame(0, WAIT).opcode(), "the channel's stream through zstd, the configs first");
            assertNotNull(zipped.await(0, 191, WAIT), "and the view");
            int batches = zipped.batches();
            Thread.sleep(2000);
            assertTrue(zipped.batches() >= batches + 2, "a batch a tick, each decoded whole");
            assertTrue(zipped.compressedBytes() > 0);

            for (TestBotLink l : new TestBotLink[] {three, four, a, b, bare, zipped}) {
                l.close();
            }
        } finally {
            server.close();
        }
    }

    /** Asks to log out once a second until the confirm comes and the server closes the channel. */
    private static boolean logOut(TestBotLink l, int channel) throws Exception {
        for (int i = 0; i < 15; i++) {
            l.packet(channel, LOGOUT);
            if (l.await(channel, LOGGED_OUT, Duration.ofSeconds(1)) != null) {
                TestBotLink.Closed c = l.closed(channel, WAIT);
                return c != null && c.reason() == BotWire.BY_SERVER;
            }
        }
        return false;
    }

    /** An open, again while the account's last session is still on its way out (4). */
    private static TestBotLink.Opened openRetrying(TestBotLink l, int channel, String name, String token) throws Exception {
        TestBotLink.Opened o = null;
        for (int i = 0; i < 60; i++) {
            l.open(channel, name, token);
            o = l.opened(channel, WAIT);
            if (o == null || o.status() == BotWire.OK || !(o.status() == BotWire.REFUSED && o.code() == 4
                    || o.status() == BotWire.THROTTLED)) {
                return o;
            }
            Thread.sleep(250);
        }
        return o;
    }

    private static int count(String log, String text) {
        int n = 0;
        for (int at = log.indexOf(text); at >= 0; at = log.indexOf(text, at + 1)) {
            n++;
        }
        return n;
    }

    private static int freePort() throws IOException {
        try (ServerSocket s = new ServerSocket(0)) {
            return s.getLocalPort();
        }
    }

    /** Each account made, then a login token of its own minted straight into the token store. */
    private static Map<String, String> accounts(Path dataRoot, Database.Config database) throws Exception {
        String conf = "uranium.conf";
        ServerConfig config = ConfigParser.parse(ConfSettings.empty().read(dataRoot.resolve("connections.conf"))
                .read(dataRoot.resolve(conf)), dataRoot, conf);
        SkillTable skills = SkillTable.of(config);
        String hash = BCrypt.hashpw("password1", BCrypt.gensalt(10, Streams.seeded(1).stream("bcrypt-salt", 0)));
        try (OneWorld.Offline offline = OneWorld.offline(database)) {
            for (String name : NAMES) {
                offline.store().create(new NewCharacter(name, hash, "127.0.0.1", "127.0.0.1", 10, 120, 648, 1_000, 1,
                        skills.minLevels().clone(), skills.newXp())).join();
            }
        }
        Map<String, String> tokens = new HashMap<>();
        SecureRandom random = new SecureRandom();
        try (Connection c = DriverManager.getConnection(database.url(), database.user(), database.password())) {
            for (String name : NAMES) {
                String token = LoginTokens.mint(random);
                try (PreparedStatement p = c.prepareStatement("INSERT INTO login_tokens (token_hash, kind, account_id, user_id,"
                        + " created_ms, expires_ms, idle_ms) SELECT ?, 'browser', a.id, a.user_id, 0, 9000000000000, 600000 FROM accounts a"
                        + " WHERE lower(a.username) = lower(?)")) {
                    p.setBytes(1, LoginTokens.digest(token));
                    p.setString(2, name);
                    assertEquals(1, p.executeUpdate(), name + "'s token");
                }
                tokens.put(name, token);
            }
        }
        return tokens;
    }

    @Test
    void bot_channel_logins_are_not_held_to_the_login_read_rate(@TempDir Path dir) throws Exception {
        String root = System.getProperty("fastrsc.dataRoot");
        assumeTrue(root != null && Files.isDirectory(Path.of(root)), "needs -Dfastrsc.dataRoot");
        Path dataRoot = Path.of(root);
        Database.Config database = TestPostgres.scratch("botreads");
        Map<String, String> tokens = accounts(dataRoot, database);
        int botPort = freePort();
        // Two login reads a second from a host: twice max_logins_per_second, above login_reads_per_second.
        GameServer server = boot(dir, dataRoot, database, botPort, freePort(), Map.of("login_reads_per_second", "1",
                "max_logins_per_second", "1", "bot_transport_max_players_per_ip", "10"));
        try {
            server.startLiveTicks();
            TestBotLink l = TestBotLink.tcp(botPort, "127.0.0.2");
            assertNotNull(l.welcome(WAIT));
            for (int i = 0; i < 4; i++) {
                l.open(i, NAMES[i], tokens.get(NAMES[i]));
            }
            int ok = 0;
            for (int i = 0; i < 4; i++) {
                TestBotLink.Opened o = l.opened(i, WAIT);
                assertNotNull(o, "open " + i + " answered");
                ok += o.status() == BotWire.OK ? 1 : 0;
            }
            assertTrue(ok >= 1, "the first login of the second is let in");
            assertTrue(!Files.readString(Path.of(server.logFile())).contains("past login_reads_per_second"),
                    "four logins in a tick from one host, every one read: the opens past max_logins_per_second refused by it");
        } finally {
            server.close();
        }
    }

    private static GameServer boot(Path dir, Path dataRoot, Database.Config database, int botPort, int wsPort) throws IOException {
        return boot(dir, dataRoot, database, botPort, wsPort, Map.of());
    }

    private static GameServer boot(Path dir, Path dataRoot, Database.Config database, int botPort, int wsPort, Map<String, String> more)
            throws IOException {
        Path cert = dir.resolve("cert.pem");
        Path key = dir.resolve("key.pem");
        try (InputStream c = BotTransportLiveTest.class.getResourceAsStream("net/cert.pem");
                InputStream k = BotTransportLiveTest.class.getResourceAsStream("net/key.pem")) {
            Files.write(cert, c.readAllBytes());
            Files.write(key, k.readAllBytes());
        }
        Map<String, String> overrides = new TreeMap<>(Map.of("store_host", TestPostgres.host(), "store_database", TestPostgres.name(database),
                "server_port", "0", "server_name", "bots", "session_id_sender_timer", "0", "want_feature_websockets", "true",
                "ws_server_port", Integer.toString(wsPort), "enforce_custom_client_version", "false"));
        overrides.put("max_logins_per_second", "1000");
        overrides.put("max_connections_per_second", "1000");
        overrides.put("ssl_server_cert_path", cert.toString());
        overrides.put("ssl_server_key_path", key.toString());
        overrides.put("bot_transport", "true");
        overrides.put("bot_transport_port", Integer.toString(botPort));
        overrides.put("bot_transport_hold_seconds", Integer.toString(HOLD_SECONDS));
        overrides.put("bot_transport_max_links_per_ip", "2");
        overrides.put("bot_transport_max_players_per_ip", "2");
        overrides.put("trusted_proxies", "127.0.0.1");
        overrides.put("client_address_headers", "CF-Connecting-IP");
        overrides.putAll(more);
        return GameServer.boot(WorldHost.onItsOwn(), dataRoot, "uranium.conf", overrides, dir.resolve("logs"));
    }
}
