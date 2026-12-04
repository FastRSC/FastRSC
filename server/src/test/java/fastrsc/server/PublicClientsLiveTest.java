package fastrsc.server;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertTrue;
import static org.junit.jupiter.api.Assumptions.assumeTrue;

import fastrsc.backbone.Database;
import fastrsc.backbone.OneWorld;
import fastrsc.backbone.testing.TestPostgres;
import fastrsc.server.login.BCrypt;
import fastrsc.server.login.RsaKeys;
import fastrsc.server.login.SkillTable;
import fastrsc.server.net.WebSocketClient;
import fastrsc.server.persist.NewCharacter;
import fastrsc.server.rng.Streams;
import fastrsc.world.config.ConfSettings;
import fastrsc.world.config.ConfigParser;
import fastrsc.world.config.ServerConfig;
import java.io.DataInputStream;
import java.io.IOException;
import java.io.InputStream;
import java.net.InetAddress;
import java.net.ServerSocket;
import java.net.Socket;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.List;
import java.util.Map;
import java.util.TreeMap;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

/**
 * A live world under {@code public_clients_only} behind a trusted proxy on loopback, its ports bound to loopback alone:
 * a WebSocket from the proxy naming no client, or a private one, refused before the world sees it; one naming a public
 * client logged in at that address, which the account keeps; a login from loopback or a peer not trusted with a private
 * address refused, answered 8, unless the account is one of {@code operator_local_accounts}, which logs in operator-local
 * and leaves the account's stored address as it was; the login history records each session and refusal not public as
 * 0.0.0.0. A deliberate deviation (design §2, D-public-clients). Runs only with
 * {@code -Dfastrsc.dataRoot}.
 */
class PublicClientsLiveTest {

    private static final String PASSWORD = "password1";
    private static final String PATH = "/ws/1";

    @Test
    void every_session_has_a_public_address_or_is_the_operators_own(@TempDir Path dir) throws Exception {
        String root = System.getProperty("fastrsc.dataRoot");
        assumeTrue(root != null && Files.isDirectory(Path.of(root)), "needs -Dfastrsc.dataRoot");
        Path dataRoot = Path.of(root);
        Database.Config database = TestPostgres.scratch("publicclients");
        GameServer server = boot(dir, dataRoot, database);
        RsaKeys keys = RsaKeys.load(dataRoot);
        List<AutoCloseable> held = new ArrayList<>();
        try {
            server.startLiveTicks();
            assertTrue(server.webSocketPort() > 0, "the WebSocket listener started");

            try (WebSocketClient none = ws(server, "127.0.0.1", null)) {
                assertTrue(none.in.read() < 0, "the proxy's WebSocket naming no client is refused");
            }
            try (WebSocketClient lan = ws(server, "127.0.0.1", "192.168.1.5")) {
                assertTrue(lan.in.read() < 0, "the proxy's WebSocket naming a private client is refused");
            }

            WebSocketClient pub = ws(server, "127.0.0.1", "5.6.7.8");
            held.add(pub);
            assertEquals(0x40, login(frames(pub), b -> pub.send(2, b), "pub1", PASSWORD, keys) & 0x40, "a public client plays");

            try (Socket s = direct(server)) {
                assertEquals(8, login(s.getInputStream(), b -> send(s, b), "other1", PASSWORD, keys),
                        "loopback on the game port, which takes no word under proxy_protocol off: refused");
            }
            try (WebSocketClient stranger = ws(server, "127.0.0.2", "5.6.7.9")) {
                assertEquals(8, login(frames(stranger), b -> stranger.send(2, b), "other1", PASSWORD, keys),
                        "a peer not trusted is its own client, not public: refused");
            }

            Socket local = direct(server);
            held.add(local);
            assertEquals(0x40, login(local.getInputStream(), b -> send(local, b), "local1", PASSWORD, keys) & 0x40,
                    "an account of operator_local_accounts plays from loopback");

            for (String line : List.of("login name=pub1 ip=5.6.7.8 client=", "login name=local1 ip=127.0.0.1 operator-local client=",
                    "refusing a WebSocket from 127.0.0.1: it names no client by cf-connecting-ip (public_clients_only)",
                    "refusing a WebSocket from 127.0.0.1: its cf-connecting-ip header names 192.168.1.5, not a public address",
                    "refusing the login of other1 from 127.0.0.1: not a public address",
                    "refusing the login of other1 from 127.0.0.2: not a public address")) {
                long end = System.nanoTime() + 10_000_000_000L;
                while (!Files.readString(Path.of(server.logFile()), StandardCharsets.UTF_8).contains(line)) {
                    assertTrue(System.nanoTime() < end, "the log says " + line);
                    Thread.sleep(50);
                }
            }
        } finally {
            for (AutoCloseable c : held) {
                c.close();
            }
            server.close();
        }
        try (OneWorld.Offline offline = OneWorld.offline(database)) {
            var store = offline.store();
            assertEquals("5.6.7.8", store.load("pub1").join().orElseThrow().lastIp(), "a public session's address is stored");
            assertEquals("0.0.0.0", store.load("local1").join().orElseThrow().lastIp(),
                    "an operator-local session's is not: the account keeps the address it had");
        }
        try (java.sql.Connection c = java.sql.DriverManager.getConnection(database.url(), database.user(), database.password());
                java.sql.Statement st = c.createStatement()) {
            assertEquals(List.of("local1 0.0.0.0", "pub1 5.6.7.8"), rows(st, "SELECT username || ' ' || ip FROM game_session_log"
                    + " ORDER BY username"), "the login history records an operator-local session as 0.0.0.0");
            assertEquals(List.of("other1 0.0.0.0", "other1 0.0.0.0"), rows(st, "SELECT name || ' ' || ip FROM login_refusals"
                    + " ORDER BY id"), "and a login refused for its address alike");
        }
    }

    private static List<String> rows(java.sql.Statement st, String sql) throws java.sql.SQLException {
        List<String> out = new ArrayList<>();
        try (java.sql.ResultSet rs = st.executeQuery(sql)) {
            while (rs.next()) {
                out.add(rs.getString(1));
            }
        }
        return out;
    }

    private interface Sender {
        void send(byte[] b) throws IOException;
    }

    private static void send(Socket s, byte[] b) throws IOException {
        s.getOutputStream().write(b);
        s.getOutputStream().flush();
    }

    /** A connection to the game port from 127.0.0.1, which names no other client. */
    private static Socket direct(GameServer server) throws IOException {
        Socket s = new Socket(InetAddress.getByName("127.0.0.1"), server.port());
        s.setSoTimeout(15_000);
        return s;
    }

    /** A WebSocket from {@code from} whose upgrade's {@code CF-Connecting-IP} names {@code client}; none for null. */
    private static WebSocketClient ws(GameServer server, String from, String client) throws Exception {
        WebSocketClient c = new WebSocketClient(server.webSocketPort(), false, from);
        List<String> lines = new ArrayList<>(List.of("GET " + PATH + " HTTP/1.1", "Host: localhost", "Upgrade: websocket",
                "Connection: Upgrade", "Sec-WebSocket-Key: " + WebSocketClient.key(), "Sec-WebSocket-Version: 13",
                "Sec-WebSocket-Protocol: binary"));
        if (client != null) {
            lines.add("CF-Connecting-IP: " + client);
        }
        assertEquals(101, c.request(lines.toArray(String[]::new)));
        return c;
    }

    /** The stream the WebSocket's binary frames carry. */
    private static InputStream frames(WebSocketClient c) {
        return new InputStream() {
            byte[] payload = new byte[0];
            int at;

            @Override
            public int read() throws IOException {
                while (at >= payload.length) {
                    WebSocketClient.Frame f = c.read();
                    if (f == null) {
                        return -1;
                    }
                    payload = f.payload();
                    at = 0;
                }
                return payload[at++] & 0xFF;
            }
        };
    }

    /** The session id read, then a custom client's login sent: the answer. */
    private static int login(InputStream in, Sender out, String name, String password, RsaKeys keys) throws IOException {
        new DataInputStream(in).readFully(new byte[4]);
        out.send(LoginLimitsTest.loginFrame(name, password, keys));
        return in.read();
    }

    private static GameServer boot(Path dir, Path dataRoot, Database.Config database) throws IOException {
        String conf = "uranium.conf";
        ServerConfig config = ConfigParser.parse(ConfSettings.empty().read(dataRoot.resolve("connections.conf"))
                .read(dataRoot.resolve(conf)), dataRoot, conf);
        SkillTable skills = SkillTable.of(config);
        String hash = BCrypt.hashpw(PASSWORD, BCrypt.gensalt(10, Streams.seeded(1).stream("bcrypt-salt", 0)));
        try (OneWorld.Offline offline = OneWorld.offline(database)) {
            var store = offline.store();
            for (String name : List.of("pub1", "local1", "other1")) {
                store.create(new NewCharacter(name, hash, "0.0.0.0", "0.0.0.0", 10, 120, 648, 0, 1, skills.minLevels().clone(),
                        skills.newXp())).join();
            }
        }
        Path cert = dir.resolve("cert.pem");
        Path key = dir.resolve("key.pem");
        try (InputStream c = PublicClientsLiveTest.class.getResourceAsStream("net/cert.pem");
                InputStream k = PublicClientsLiveTest.class.getResourceAsStream("net/key.pem")) {
            Files.write(cert, c.readAllBytes());
            Files.write(key, k.readAllBytes());
        }
        int wsPort;
        try (ServerSocket free = new ServerSocket(0)) {
            wsPort = free.getLocalPort();
        }
        Map<String, String> overrides = new TreeMap<>(Map.of("store_host", TestPostgres.host(), "store_database",
                TestPostgres.name(database), "server_port", "0", "server_name", "publicclients", "session_id_sender_timer", "0",
                "max_logins_per_second", "1000", "max_connections_per_second", "1000", "want_feature_websockets", "true",
                "ws_server_port", Integer.toString(wsPort)));
        overrides.put("ssl_server_cert_path", cert.toString());
        overrides.put("ssl_server_key_path", key.toString());
        overrides.put("ws_server_path", PATH);
        overrides.put("trusted_proxies", "127.0.0.1");
        overrides.put("client_address_headers", "CF-Connecting-IP");
        overrides.put("public_clients_only", "true");
        overrides.put("operator_local_accounts", "Local*");
        overrides.put("bind_address", "127.0.0.1");
        overrides.put("max_logins_per_server_per_tick", "1000");
        return GameServer.boot(WorldHost.onItsOwn(), dataRoot, conf, overrides, dir.resolve("logs"));
    }
}
