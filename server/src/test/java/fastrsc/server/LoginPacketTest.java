package fastrsc.server;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertTrue;
import static org.junit.jupiter.api.Assumptions.assumeTrue;

import fastrsc.backbone.Database;
import fastrsc.backbone.OneWorld;
import fastrsc.backbone.testing.TestPostgres;
import fastrsc.server.login.BCrypt;
import fastrsc.server.login.RsaKeys;
import fastrsc.server.login.SkillTable;
import fastrsc.server.persist.NewCharacter;
import fastrsc.server.rng.Streams;
import fastrsc.world.config.ConfSettings;
import fastrsc.world.config.ConfigParser;
import fastrsc.world.config.ServerConfig;
import java.io.ByteArrayOutputStream;
import java.io.DataInputStream;
import java.io.DataOutputStream;
import java.io.IOException;
import java.math.BigInteger;
import java.net.Socket;
import java.net.SocketTimeoutException;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.Arrays;
import java.util.Map;
import java.util.TreeMap;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

/**
 * The custom client's login packet where upstream's handler throws (LoginPacketHandler.java:476-535): a read past the
 * packet's end and an empty RSA block, the password's or the details', are closed unanswered by the channel's exception handler
 * (RSCConnectionHandler.java:154-173); what it catches, a password block shorter than 20 bytes, goes on with an empty
 * password; an opcode the lookup does not name and a custom RELOGIN are no request, the connection left open. On a live
 * world over sockets; runs only with {@code -Dfastrsc.dataRoot}.
 */
class LoginPacketTest {

    private static final String PASSWORD = "password1";
    private static final int CUSTOM_CLIENT = 10010;

    @Test
    void what_upstreams_reads_throw_on_closes_unanswered(@TempDir Path dir) throws Exception {
        String root = System.getProperty("fastrsc.dataRoot");
        assumeTrue(root != null && Files.isDirectory(Path.of(root)), "needs -Dfastrsc.dataRoot");
        Path dataRoot = Path.of(root);
        GameServer server = boot(dir, dataRoot);
        RsaKeys keys = RsaKeys.load(dataRoot);
        try {
            server.startLiveTicks();
            byte[] password = passwordBlock(String.format("%-20s", PASSWORD), keys);

            assertFalse(closesUnanswered(server, login("a2", password, details(keys), 8, new byte[0])), "a complete login is answered");
            assertTrue(closesUnanswered(server, login("a1", password, details(keys), 7, new byte[0])), "a uid cut short");
            assertTrue(closesUnanswered(server, login("a1", password, details(keys), 8, new byte[] {0, 1, 0})),
                    "limitations cut short");
            assertTrue(closesUnanswered(server, login("a1", new byte[0], details(keys), 8, new byte[0])), "an empty password block");
            assertTrue(closesUnanswered(server, login("a1", password, new byte[0], 8, new byte[0])), "an empty details block");
            assertTrue(closesUnanswered(server, frame(8, cat("a1\nold12345\nnew12345\n".getBytes(StandardCharsets.ISO_8859_1),
                    new byte[4]))), "a recovery attempt cut short before its uid");

            // A password block shorter than 20 bytes is caught upstream: the login goes on with no password.
            try (Socket s = connect(server)) {
                send(s, login("a1", passwordBlock("short", keys), details(keys), 8, new byte[0]));
                assertEquals(3, s.getInputStream().read());
            }

            // Opcode 50 and a custom RELOGIN are no request: the login after them is answered.
            try (Socket s = connect(server)) {
                byte[] filler = "twelve bytes".getBytes(StandardCharsets.ISO_8859_1);
                send(s, cat(frame(50, filler), frame(19, filler), login("a3", password, details(keys), 8, new byte[0])));
                assertEquals(0x40, s.getInputStream().read() & 0x40);
            }
        } finally {
            server.close();
        }
    }

    private static GameServer boot(Path dir, Path dataRoot) throws IOException {
        String conf = "uranium.conf";
        ServerConfig config = ConfigParser.parse(ConfSettings.empty().read(dataRoot.resolve("connections.conf"))
                .read(dataRoot.resolve(conf)), dataRoot, conf);
        SkillTable skills = SkillTable.of(config);
        Database.Config database = TestPostgres.scratch("login");
        String hash = BCrypt.hashpw(PASSWORD, BCrypt.gensalt(10, Streams.seeded(1).stream("bcrypt-salt", 0)));
        try (OneWorld.Offline offline = OneWorld.offline(database)) {
            var store = offline.store();
            for (String name : new String[] {"a1", "a2", "a3"}) {
                store.create(new NewCharacter(name, hash, "127.0.0.1", "127.0.0.1", 10, 120, 648, 0, 1, skills.minLevels().clone(),
                        skills.newXp())).join();
            }
        }
        Map<String, String> overrides = new TreeMap<>(Map.of("store_host", TestPostgres.host(), "store_database", TestPostgres.name(database), "server_port", "0", "server_name",
                "login", "session_id_sender_timer", "0", "max_logins_per_second", "1000", "max_connections_per_second", "1000"));
        return GameServer.boot(WorldHost.onItsOwn(), dataRoot, conf, overrides, dir.resolve("logs"));
    }

    private static Socket connect(GameServer server) throws IOException {
        Socket s = new Socket("127.0.0.1", server.port());
        s.setSoTimeout(15_000);
        new DataInputStream(s.getInputStream()).readFully(new byte[4]);
        return s;
    }

    private static void send(Socket s, byte[] bytes) throws IOException {
        s.getOutputStream().write(bytes);
        s.getOutputStream().flush();
    }

    /**
     * Whether the world closes the connection after {@code frame} without a byte. A complete login is answered instead,
     * which reads as false.
     */
    private static boolean closesUnanswered(GameServer server, byte[] frame) throws IOException {
        try (Socket s = connect(server)) {
            send(s, frame);
            s.setSoTimeout(5_000);
            try {
                return s.getInputStream().read() < 0;
            } catch (SocketTimeoutException e) {
                return false;
            } catch (IOException e) {
                return true;
            }
        }
    }

    /**
     * The custom client's login with RSA (LoginPacketHandler.java:476-535): the password block, the details block,
     * {@code uid} bytes of the uid, then {@code limits}.
     */
    static byte[] login(String name, byte[] password, byte[] details, int uid, byte[] limits) throws IOException {
        ByteArrayOutputStream b = new ByteArrayOutputStream();
        DataOutputStream d = new DataOutputStream(b);
        d.writeByte(0);
        d.writeInt(CUSTOM_CLIENT);
        d.write((name + "\n").getBytes(StandardCharsets.ISO_8859_1));
        d.writeByte(1);
        d.writeShort(password.length);
        d.write(password);
        d.writeShort(details.length);
        d.write(details);
        d.write(new byte[uid]);
        d.write(limits);
        return frame(0, b.toByteArray());
    }

    static byte[] passwordBlock(String text, RsaKeys keys) {
        return new BigInteger(1, text.getBytes(StandardCharsets.ISO_8859_1)).modPow(keys.exponent(), keys.modulus()).toByteArray();
    }

    static byte[] details(RsaKeys keys) {
        return passwordBlock("login packet test", keys);
    }

    private static byte[] frame(int opcode, byte[] payload) {
        return LoginLimitsTest.frame(opcode, payload);
    }

    private static byte[] cat(byte[]... parts) {
        byte[] out = new byte[0];
        for (byte[] p : parts) {
            int at = out.length;
            out = Arrays.copyOf(out, at + p.length);
            System.arraycopy(p, 0, out, at, p.length);
        }
        return out;
    }
}
