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
import fastrsc.server.persist.CharacterRow;
import fastrsc.server.persist.NewCharacter;
import fastrsc.server.rng.Streams;
import fastrsc.world.config.ConfSettings;
import fastrsc.world.config.ConfigParser;
import fastrsc.world.config.ServerConfig;
import java.io.DataInputStream;
import java.io.IOException;
import java.io.InputStream;
import java.net.Socket;
import java.nio.file.Files;
import java.nio.file.Path;
import java.sql.Connection;
import java.sql.ResultSet;
import java.sql.Statement;
import java.util.Map;
import java.util.TreeMap;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

/**
 * {@code ::update}'s countdown on a live world, to its end ({@code closeProcess}, Server.java:169-194): a second is
 * refused while it runs, the world says it has run out, a login is refused, and its host's stop saves everyone, with
 * what changed in the countdown's seconds; a chat line is in the game logs. Runs only with
 * {@code -Dfastrsc.dataRoot=<a data root>}.
 */
class CountdownLiveTest {

    @Test
    void an_update_counts_down_to_the_final_save(@TempDir Path dir) throws Exception {
        String root = System.getProperty("fastrsc.dataRoot");
        assumeTrue(root != null && Files.isDirectory(Path.of(root)), "needs -Dfastrsc.dataRoot");
        Path dataRoot = Path.of(root);
        String conf = "uranium.conf";
        ServerConfig config = ConfigParser.parse(ConfSettings.empty().read(dataRoot.resolve("connections.conf"))
                .read(dataRoot.resolve(conf)), dataRoot, conf);
        SkillTable skills = SkillTable.of(config);
        Database.Config database = TestPostgres.scratch("countdown");
        String hash = BCrypt.hashpw(LiveLoadTest.PASSWORD, BCrypt.gensalt(10, Streams.seeded(1).stream("bcrypt-salt", 0)));
        try (OneWorld.Offline offline = OneWorld.offline(database)) {
            for (String[] a : new String[][] {{"updater", "1"}, {"stayer", "10"}, {"latecomer", "10"}}) {
                offline.store().create(new NewCharacter(a[0], hash, "127.0.0.1", "127.0.0.1", Integer.parseInt(a[1]), 120, 648, 0, 1,
                        skills.minLevels().clone(), skills.newXp())).join();
            }
        }
        Map<String, String> overrides = new TreeMap<>(Map.of("store_host", TestPostgres.host(), "store_database", TestPostgres.name(database),
                "server_port", "0", "server_name", "countdown", "session_id_sender_timer", "0"));
        GameServer server = GameServer.boot(WorldHost.onItsOwn(), dataRoot, conf, overrides, dir.resolve("logs"));
        RsaKeys keys = RsaKeys.load(dataRoot);
        try {
            server.startLiveTicks();
            try (Socket updater = logIn(server.port(), "updater", keys); Socket stayer = logIn(server.port(), "stayer", keys)) {
                drain(updater.getInputStream());
                drain(stayer.getInputStream());
                waitFor(() -> server.call(() -> online(server, "stayer") && online(server, "updater"), 10_000), "both players in");
                stayer.getOutputStream().write(LiveLoadTest.frame(216, (byte) 4, (byte) 'h', (byte) 'e', (byte) 'l', (byte) 'l'));
                waitFor(() -> server.call(() -> server.world().snapshots.spokeWithinAMinute("stayer", server.world().wallTime()), 10_000),
                        "the chat line");
                // Admins.java:891-920's call; the content's command needs the content, which this module's tests do not hold.
                assertTrue(server.call(() -> server.world().countdown.closeProcess(3, "a test"), 10_000));
                assertTrue(!server.call(() -> server.world().countdown.closeProcess(3, "a second"), 10_000), "one countdown at a time");
                server.call(() -> server.world().onlinePlayer.apply(fastrsc.server.login.Logins.usernameToHash("stayer")).cache
                        .put("countdown_test", 7), 10_000);
                waitFor(server::shuttingDown, "the countdown's end");
                assertEquals(24, attempt(server.port(), "latecomer", keys), "no login once the countdown has run out");
            }
            assertTrue(!server.restarting(), "an update stops the world");
        } finally {
            server.close();
        }
        try (OneWorld.Offline offline = OneWorld.offline(database)) {
            CharacterRow saved = offline.store().load("stayer").join().orElseThrow();
            assertEquals(7, saved.cache().get("countdown_test"), "the stop's final save");
        }
        try (Database db = Database.open(database); Connection c = db.connection(); Statement s = c.createStatement()) {
            assertEquals(1, count(s, "SELECT count(*) FROM game_log g JOIN characters c ON c.id = g.actor JOIN accounts a ON a.id = c.account_id"
                    + " WHERE g.kind = 'chat' AND lower(a.username) = 'stayer'"), "the chat line's row");
        }
    }

    private static long count(Statement s, String sql) throws Exception {
        try (ResultSet rs = s.executeQuery(sql)) {
            rs.next();
            return rs.getLong(1);
        }
    }

    private static boolean online(GameServer server, String name) {
        fastrsc.server.model.player.Player p = server.world().onlinePlayer.apply(fastrsc.server.login.Logins.usernameToHash(name));
        return p != null && p.loggedIn;
    }

    private static Socket logIn(int port, String name, RsaKeys keys) throws IOException {
        Socket s = new Socket("127.0.0.1", port);
        s.setTcpNoDelay(true);
        s.setSoTimeout(15_000);
        DataInputStream in = new DataInputStream(s.getInputStream());
        in.readFully(new byte[4]);
        s.getOutputStream().write(LiveLoadTest.loginFrame(name, keys));
        s.getOutputStream().flush();
        int answer = in.read();
        assertTrue((answer & 0x40) != 0, name + " logged in: " + answer);
        s.setSoTimeout(0);
        return s;
    }

    /** A login's answer, the connection closed after. */
    private static int attempt(int port, String name, RsaKeys keys) throws IOException {
        try (Socket s = new Socket("127.0.0.1", port)) {
            s.setSoTimeout(15_000);
            DataInputStream in = new DataInputStream(s.getInputStream());
            in.readFully(new byte[4]);
            s.getOutputStream().write(LiveLoadTest.loginFrame(name, keys));
            s.getOutputStream().flush();
            return in.read();
        }
    }

    private static void drain(InputStream in) {
        Thread.ofVirtual().start(() -> {
            byte[] buf = new byte[4096];
            try {
                while (in.read(buf) >= 0) {
                    // the bytes are not looked at
                }
            } catch (IOException e) {
                // closed
            }
        });
    }

    private interface Check {
        boolean holds() throws Exception;
    }

    private static void waitFor(Check check, String what) throws Exception {
        long deadline = System.nanoTime() + 30_000_000_000L;
        while (!check.holds()) {
            assertTrue(System.nanoTime() < deadline, "timed out waiting: " + what);
            Thread.sleep(100);
        }
    }
}
