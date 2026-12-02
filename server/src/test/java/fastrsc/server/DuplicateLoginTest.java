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
import java.io.DataInputStream;
import java.io.IOException;
import java.io.OutputStream;
import java.net.Socket;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.Map;
import java.util.TreeMap;
import java.util.concurrent.TimeUnit;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

/**
 * Two logins of one account sent together, on a live world over real sockets: both reach one login pass, the first
 * answered and its join held for the next tick while the second is validated. The second is refused already logged in
 * (4) and its connection closed, nothing loaded for it (a deliberate deviation (design §2, U1): upstream answers both and drops
 * the second at its join, World.java:672-673); the first plays. Once it has logged out, the next pair does the same.
 * Runs only with {@code -Dfastrsc.dataRoot=<a data root>}.
 */
class DuplicateLoginTest {

    private static final int ROUNDS = 3;

    @Test
    void of_two_logins_of_one_account_at_once_one_gets_in_and_the_other_is_refused(@TempDir Path dir) throws Exception {
        String root = System.getProperty("fastrsc.dataRoot");
        assumeTrue(root != null && Files.isDirectory(Path.of(root)), "needs -Dfastrsc.dataRoot");
        Path dataRoot = Path.of(root);
        String conf = "uranium.conf";
        ServerConfig config = ConfigParser.parse(ConfSettings.empty().read(dataRoot.resolve("connections.conf"))
                .read(dataRoot.resolve(conf)), dataRoot, conf);
        SkillTable skills = SkillTable.of(config);
        Database.Config database = TestPostgres.scratch("live");
        String hash = BCrypt.hashpw(LiveLoadTest.PASSWORD, BCrypt.gensalt(10, Streams.seeded(1).stream("bcrypt-salt", 0)));
        try (OneWorld.Offline offline = OneWorld.offline(database)) {
            var store = offline.store();
            store.create(new NewCharacter("twice", hash, "127.0.0.1", "127.0.0.1", 10, 120, 648, 0, 1, skills.minLevels().clone(),
                    skills.newXp())).join();
        }
        Map<String, String> overrides = new TreeMap<>(Map.of("store_host", TestPostgres.host(), "store_database", TestPostgres.name(database), "server_port", "0",
                "server_name", "dupes", "session_id_sender_timer", "0"));
        GameServer server = GameServer.boot(WorldHost.onItsOwn(), dataRoot, conf, overrides, dir.resolve("logs"));
        RsaKeys keys = RsaKeys.load(dataRoot);
        try {
            server.startLiveTicks();
            byte[] login = LiveLoadTest.loginFrame("twice", keys);
            for (int round = 0; round < ROUNDS; round++) {
                try (Socket a = connect(server.port()); Socket b = connect(server.port())) {
                    OutputStream outA = a.getOutputStream();
                    OutputStream outB = b.getOutputStream();
                    outA.write(login);
                    outB.write(login);
                    outA.flush();
                    outB.flush();
                    int answerA = a.getInputStream().read();
                    int answerB = b.getInputStream().read();
                    assertTrue((answerA & 0x40) != 0 ^ (answerB & 0x40) != 0, "round " + round + ": " + answerA + ", " + answerB);
                    Socket in = (answerA & 0x40) != 0 ? a : b;
                    Socket out = in == a ? b : a;
                    assertEquals(4, in == a ? answerB : answerA, "round " + round + ": the other is already logged in");
                    assertEquals(-1, out.getInputStream().read(), "round " + round + ": the refused one is closed after its answer");
                    assertTrue(in.getInputStream().read() >= 0, "round " + round + ": the one in plays");
                    logOut(in, round);
                }
            }
        } finally {
            server.close();
        }
    }

    /**
     * Asks to log out once a second until the server closes the connection. A logout within three seconds of the
     * login is refused: a player's last exchange time starts at its creation (Player.java:135), and the logout waits
     * three seconds past it (Player.java:831-834).
     */
    private static void logOut(Socket s, int round) throws IOException, InterruptedException {
        s.setSoTimeout(0);
        Thread drain = Thread.ofVirtual().start(() -> {
            try {
                s.getInputStream().transferTo(OutputStream.nullOutputStream());
            } catch (IOException e) {
                // closed
            }
        });
        long deadline = System.nanoTime() + TimeUnit.SECONDS.toNanos(20);
        while (drain.isAlive() && System.nanoTime() < deadline) {
            try {
                s.getOutputStream().write(LiveLoadTest.frame(102));
                s.getOutputStream().flush();
            } catch (IOException e) {
                break;
            }
            drain.join(1000);
        }
        drain.join(5000);
        assertFalse(drain.isAlive(), "round " + round + ": never logged out");
    }

    private static Socket connect(int port) throws IOException {
        Socket s = new Socket("127.0.0.1", port);
        s.setTcpNoDelay(true);
        s.setSoTimeout(15_000);
        new DataInputStream(s.getInputStream()).readFully(new byte[4]);
        return s;
    }
}
