package fastrsc.server;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertTrue;

import fastrsc.backbone.Database;
import fastrsc.backbone.OneWorld;
import fastrsc.backbone.testing.TestPostgres;
import fastrsc.server.login.BCrypt;
import fastrsc.server.login.RsaKeys;
import fastrsc.server.login.SkillTable;
import fastrsc.server.persist.NewCharacter;
import fastrsc.server.rng.Streams;
import fastrsc.testing.TestInputs;
import fastrsc.world.config.ConfSettings;
import fastrsc.world.config.ConfigParser;
import fastrsc.world.config.ServerConfig;
import java.io.ByteArrayOutputStream;
import java.io.DataInputStream;
import java.io.DataOutputStream;
import java.io.IOException;
import java.math.BigInteger;
import java.net.InetAddress;
import java.net.Socket;
import java.net.SocketTimeoutException;
import java.nio.charset.StandardCharsets;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.List;
import java.util.Map;
import java.util.TreeMap;
import java.util.concurrent.TimeUnit;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

/**
 * The packet filter's limits on a live world, each from a loopback address of its own (127.0.0.1 itself is exempt from
 * most): ten bad passwords bar the IP's logins for five minutes (7), a flood of connections bans the IP (11), a second
 * player from one IP past {@code max_players_per_ip} (6), a player past {@code max_packets_per_second} loses its
 * connection and bans its IP, and logins past {@code max_logins_per_second} (7). Needs {@code -Dfastrsc.dataRoot}.
 */
class LoginLimitsTest {

    private static final String PASSWORD = "password1";
    private static final int CUSTOM_CLIENT = 10010;

    @Test
    void guesses_floods_players_per_ip_and_packets(@TempDir Path dir) throws Exception {
        Path dataRoot = dataRoot();
        GameServer server = boot(dir, dataRoot, Map.of("max_logins_per_second", "1000", "max_connections_per_second", "1000",
                "max_connections_per_ip", "20", "max_players_per_ip", "1", "max_packets_per_second", "5",
                "network_flood_ip_ban_minutes", "1", "max_logins_per_server_per_tick", "1000"));
        RsaKeys keys = RsaKeys.load(dataRoot);
        List<Socket> held = new ArrayList<>();
        try {
            server.startLiveTicks();
            for (int i = 0; i < 10; i++) {
                assertEquals(3, attempt(server, "127.0.0.2", "a1", "wrong" + i, keys), "guess " + i);
            }
            assertEquals(7, attempt(server, "127.0.0.2", "a1", PASSWORD, keys), "the eleventh login of the five minutes");
            for (int i = 0; i < 12; i++) {
                assertEquals(3, attempt(server, "127.0.0.1", "a4", "wrong" + i, keys), "127.0.0.1 guesses freely");
            }

            Socket first = connect(server, "127.0.0.3");
            held.add(first);
            assertEquals(0x40, login(first, "a2", PASSWORD, keys) & 0x40);
            // The world entry's first bytes: from here on the connection's packets are the player's.
            assertTrue(first.getInputStream().read() >= 0);
            assertEquals(6, attempt(server, "127.0.0.3", "a3", PASSWORD, keys), "one player per IP");

            // A burst past max_packets_per_second: the connection goes, the IP is banned for a minute.
            ByteArrayOutputStream burst = new ByteArrayOutputStream();
            for (int i = 0; i < 10; i++) {
                burst.writeBytes(frame(67));
            }
            first.getOutputStream().write(burst.toByteArray());
            first.getOutputStream().flush();
            assertTrue(closes(first), "the flooding player's connection closes");
            assertEquals(11, attempt(server, "127.0.0.3", "a3", PASSWORD, keys), "the IP is banned");

            // max_connections_per_ip, 20: the twenty-first connection held at once is refused, and its IP banned.
            for (int i = 0; i < 20; i++) {
                Socket s = connect(server, "127.0.0.5");
                held.add(s);
                new DataInputStream(s.getInputStream()).readFully(new byte[4]);
            }
            Socket extra = connect(server, "127.0.0.5");
            held.add(extra);
            assertTrue(closes(extra), "the twenty-first connection is refused, no session id");
            for (Socket s : held.subList(1, held.size())) {
                s.close();
            }
            // Their closes handled, so the next is refused for the ban and not for their count.
            long deadline = System.nanoTime() + TimeUnit.SECONDS.toNanos(60);
            while (server.call(() -> server.world().packetFilter.connectionCount("127.0.0.5"), 10_000) > 0) {
                assertTrue(System.nanoTime() < deadline, "the closes handled");
                Thread.sleep(10);
            }
            assertEquals(11, attempt(server, "127.0.0.5", "a3", PASSWORD, keys), "the flooding IP is banned");
        } finally {
            for (Socket s : held) {
                s.close();
            }
            server.close();
        }
    }

    @Test
    void logins_past_the_rate_are_refused(@TempDir Path dir) throws Exception {
        Path dataRoot = dataRoot();
        GameServer server = boot(dir, dataRoot, Map.of("max_connections_per_second", "1000", "max_logins_per_second", "2",
                "max_logins_per_server_per_tick", "1000"));
        RsaKeys keys = RsaKeys.load(dataRoot);
        List<Socket> sockets = new ArrayList<>();
        try {
            for (int i = 0; i < 3; i++) {
                Socket s = connect(server, "127.0.0.6");
                sockets.add(s);
                new DataInputStream(s.getInputStream()).readFully(new byte[4]);
            }
            // All three in one pass, within a second of game time: the third is past max_logins_per_second, 2. Unknown
            // accounts, whose answer needs no bcrypt.
            for (int i = 0; i < 3; i++) {
                sockets.get(i).getOutputStream().write(loginFrame("nobody" + i, "wrong", keys));
                sockets.get(i).getOutputStream().flush();
            }
            server.startLiveTicks();
            List<Integer> answers = new ArrayList<>();
            for (Socket s : sockets) {
                answers.add(s.getInputStream().read());
            }
            answers.sort(null);
            assertEquals(List.of(3, 3, 7), answers);
        } finally {
            for (Socket s : sockets) {
                s.close();
            }
            server.close();
        }
    }

    private static Path dataRoot() {
        return TestInputs.dataRoot();
    }

    /** A live Uranium world on a store file holding accounts a1 to a4, with {@code limits} over its conf. */
    private static GameServer boot(Path dir, Path dataRoot, Map<String, String> limits) throws IOException {
        String conf = "uranium.conf";
        ServerConfig config = ConfigParser.parse(ConfSettings.empty().read(dataRoot.resolve("connections.conf"))
                .read(dataRoot.resolve(conf)), dataRoot, conf);
        SkillTable skills = SkillTable.of(config);
        Database.Config database = TestPostgres.scratch("limits");
        String hash = BCrypt.hashpw(PASSWORD, BCrypt.gensalt(10, Streams.seeded(1).stream("bcrypt-salt", 0)));
        try (OneWorld.Offline offline = OneWorld.offline(database)) {
            var store = offline.store();
            for (String name : List.of("a1", "a2", "a3", "a4")) {
                store.create(new NewCharacter(name, hash, "127.0.0.1", "127.0.0.1", 10, 120, 648, 0, 1, skills.minLevels().clone(),
                        skills.newXp())).join();
            }
        }
        Map<String, String> overrides = new TreeMap<>(limits);
        overrides.putAll(Map.of("store_host", TestPostgres.host(), "store_database", TestPostgres.name(database), "server_port", "0", "server_name", "limits",
                "session_id_sender_timer", "0"));
        return GameServer.boot(WorldHost.onItsOwn(), dataRoot, conf, overrides, dir.resolve("logs"));
    }

    private static Socket connect(GameServer server, String from) throws IOException {
        Socket s = new Socket(InetAddress.getByName("127.0.0.1"), server.port(), InetAddress.getByName(from), 0);
        s.setSoTimeout(15_000);
        return s;
    }

    /** A login on a connection of its own: the answer, the connection closed. */
    private static int attempt(GameServer server, String from, String name, String password, RsaKeys keys) throws IOException {
        try (Socket s = connect(server, from)) {
            return login(s, name, password, keys);
        }
    }

    private static int login(Socket s, String name, String password, RsaKeys keys) throws IOException {
        new DataInputStream(s.getInputStream()).readFully(new byte[4]);
        s.getOutputStream().write(loginFrame(name, password, keys));
        s.getOutputStream().flush();
        return s.getInputStream().read();
    }

    /** Whether the server ends the connection within a few seconds, whatever it sends first. */
    private static boolean closes(Socket s) throws IOException {
        s.setSoTimeout(5_000);
        try {
            byte[] buf = new byte[4096];
            while (s.getInputStream().read(buf) >= 0) {
                // what the tick sent before the close
            }
            return true;
        } catch (SocketTimeoutException e) {
            return false;
        } catch (IOException e) {
            return true;
        }
    }

    static byte[] frame(int opcode, byte... payload) {
        byte[] out = new byte[3 + payload.length];
        int length = payload.length + 1;
        out[0] = (byte) (length >> 8);
        out[1] = (byte) length;
        out[2] = (byte) opcode;
        System.arraycopy(payload, 0, out, 3, payload.length);
        return out;
    }

    static byte[] loginFrame(String name, String password, RsaKeys keys) throws IOException {
        ByteArrayOutputStream b = new ByteArrayOutputStream();
        DataOutputStream d = new DataOutputStream(b);
        d.writeByte(0);
        d.writeInt(CUSTOM_CLIENT);
        d.write((name + "\n").getBytes(StandardCharsets.ISO_8859_1));
        d.writeByte(1);
        byte[] padded = String.format("%-20s", password).getBytes(StandardCharsets.ISO_8859_1);
        byte[] block = new BigInteger(1, padded).modPow(keys.exponent(), keys.modulus()).toByteArray();
        d.writeShort(block.length);
        d.write(block);
        // The details block: upstream closes the connection unanswered on an empty one (LoginPacketHandler.java:494-496).
        byte[] details = new BigInteger(1, "test client".getBytes(StandardCharsets.ISO_8859_1)).modPow(keys.exponent(), keys.modulus())
                .toByteArray();
        d.writeShort(details.length);
        d.write(details);
        d.writeLong(0);
        return frame(0, b.toByteArray());
    }
}
