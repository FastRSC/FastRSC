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
 * A live world behind trusted proxies, a PROXY header on its game port and {@code CF-Connecting-IP} on its WebSocket
 * port, both from 127.0.0.1: one player per client address across both, a client's bad passwords barring that client
 * and not another behind the same proxy, the login logged with the client's address, and a peer not trusted its own
 * client whatever header it sends. A deliberate deviation (design §2, D-trusted-proxies). Runs only with
 * {@code -Dfastrsc.dataRoot}.
 */
class TrustedProxyLiveTest {

    private static final String PASSWORD = "password1";
    private static final String PATH = "/ws/1";

    @Test
    void per_ip_limits_and_bars_apply_to_the_client_behind_the_proxy(@TempDir Path dir) throws Exception {
        String root = System.getProperty("fastrsc.dataRoot");
        assumeTrue(root != null && Files.isDirectory(Path.of(root)), "needs -Dfastrsc.dataRoot");
        Path dataRoot = Path.of(root);
        GameServer server = boot(dir, dataRoot);
        RsaKeys keys = RsaKeys.load(dataRoot);
        List<AutoCloseable> held = new ArrayList<>();
        try {
            server.startLiveTicks();
            assertTrue(server.webSocketPort() > 0, "the WebSocket listener started");

            Socket first = proxied(server, "198.51.100.7");
            held.add(first);
            assertEquals(0x40, login(first.getInputStream(), b -> send(first, b), "a1", PASSWORD, keys) & 0x40);
            WebSocketClient same = ws(server, "127.0.0.1", "198.51.100.7");
            held.add(same);
            assertEquals(6, login(frames(same), b -> same.send(2, b), "a2", PASSWORD, keys),
                    "one player per client address, across the game port and the WebSocket port");
            WebSocketClient other = ws(server, "127.0.0.1", "198.51.100.8");
            held.add(other);
            assertEquals(0x40, login(frames(other), b -> other.send(2, b), "a2", PASSWORD, keys) & 0x40,
                    "another client behind the same proxy");

            for (int i = 0; i < 10; i++) {
                try (Socket s = proxied(server, "203.0.113.9")) {
                    assertEquals(3, login(s.getInputStream(), b -> send(s, b), "a3", "wrong" + i, keys), "guess " + i);
                }
            }
            try (Socket s = proxied(server, "203.0.113.9")) {
                assertEquals(7, login(s.getInputStream(), b -> send(s, b), "a3", PASSWORD, keys), "the guessing client is barred");
            }
            Socket bystander = proxied(server, "203.0.113.10");
            held.add(bystander);
            assertEquals(0x40, login(bystander.getInputStream(), b -> send(bystander, b), "a3", PASSWORD, keys) & 0x40,
                    "not another client behind the same proxy");

            // 127.0.0.2 is not trusted: its CF-Connecting-IP, naming the client a1 plays from, is not read.
            WebSocketClient spoof = ws(server, "127.0.0.2", "198.51.100.7");
            held.add(spoof);
            assertEquals(0x40, login(frames(spoof), b -> spoof.send(2, b), "a4", PASSWORD, keys) & 0x40,
                    "a peer not trusted is its own client");

            // Each line is the join's, at the tick after the answer.
            for (String line : List.of("login name=a1 ip=198.51.100.7 ", "login name=a2 ip=198.51.100.8 ",
                    "login name=a3 ip=203.0.113.10 ", "login name=a4 ip=127.0.0.2 ")) {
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
    }

    private interface Sender {
        void send(byte[] b) throws IOException;
    }

    private static void send(Socket s, byte[] b) throws IOException {
        s.getOutputStream().write(b);
        s.getOutputStream().flush();
    }

    /** A connection to the game port from 127.0.0.1 whose PROXY v1 header names {@code client}. */
    private static Socket proxied(GameServer server, String client) throws IOException {
        Socket s = new Socket(InetAddress.getByName("127.0.0.1"), server.port());
        s.setSoTimeout(15_000);
        send(s, ("PROXY TCP4 " + client + " 127.0.0.1 40000 " + server.port() + "\r\n").getBytes(StandardCharsets.US_ASCII));
        return s;
    }

    /** A WebSocket from {@code from} whose upgrade's {@code CF-Connecting-IP} names {@code client}. */
    private static WebSocketClient ws(GameServer server, String from, String client) throws Exception {
        WebSocketClient c = new WebSocketClient(server.webSocketPort(), false, from);
        assertEquals(101, c.request("GET " + PATH + " HTTP/1.1", "Host: localhost", "Upgrade: websocket", "Connection: Upgrade",
                "Sec-WebSocket-Key: " + WebSocketClient.key(), "Sec-WebSocket-Version: 13", "Sec-WebSocket-Protocol: binary",
                "CF-Connecting-IP: " + client));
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

    private static GameServer boot(Path dir, Path dataRoot) throws IOException {
        String conf = "uranium.conf";
        ServerConfig config = ConfigParser.parse(ConfSettings.empty().read(dataRoot.resolve("connections.conf"))
                .read(dataRoot.resolve(conf)), dataRoot, conf);
        SkillTable skills = SkillTable.of(config);
        Database.Config database = TestPostgres.scratch("proxied");
        String hash = BCrypt.hashpw(PASSWORD, BCrypt.gensalt(10, Streams.seeded(1).stream("bcrypt-salt", 0)));
        try (OneWorld.Offline offline = OneWorld.offline(database)) {
            var store = offline.store();
            for (String name : List.of("a1", "a2", "a3", "a4")) {
                store.create(new NewCharacter(name, hash, "127.0.0.1", "127.0.0.1", 10, 120, 648, 0, 1, skills.minLevels().clone(),
                        skills.newXp())).join();
            }
        }
        Path cert = dir.resolve("cert.pem");
        Path key = dir.resolve("key.pem");
        try (InputStream c = TrustedProxyLiveTest.class.getResourceAsStream("net/cert.pem");
                InputStream k = TrustedProxyLiveTest.class.getResourceAsStream("net/key.pem")) {
            Files.write(cert, c.readAllBytes());
            Files.write(key, k.readAllBytes());
        }
        int wsPort;
        try (ServerSocket free = new ServerSocket(0)) {
            wsPort = free.getLocalPort();
        }
        Map<String, String> overrides = new TreeMap<>(Map.of("store_host", TestPostgres.host(), "store_database",
                TestPostgres.name(database), "server_port", "0", "server_name", "proxied", "session_id_sender_timer", "0",
                "max_logins_per_second", "1000", "max_connections_per_second", "1000", "max_players_per_ip", "1",
                "want_feature_websockets", "true", "ws_server_port", Integer.toString(wsPort)));
        overrides.put("ssl_server_cert_path", cert.toString());
        overrides.put("ssl_server_key_path", key.toString());
        overrides.put("ws_server_path", PATH);
        overrides.put("trusted_proxies", "127.0.0.1");
        overrides.put("client_address_headers", "CF-Connecting-IP");
        overrides.put("proxy_protocol", "required");
        overrides.put("max_logins_per_server_per_tick", "1000");
        return GameServer.boot(WorldHost.onItsOwn(), dataRoot, conf, overrides, dir.resolve("logs"));
    }
}
