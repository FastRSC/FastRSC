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
import fastrsc.server.model.player.Player;
import fastrsc.server.persist.NewCharacter;
import fastrsc.server.rng.Streams;
import fastrsc.world.config.ConfSettings;
import fastrsc.world.config.ConfigParser;
import fastrsc.world.config.ServerConfig;
import java.io.ByteArrayOutputStream;
import java.io.DataInputStream;
import java.io.IOException;
import java.io.InputStream;
import java.io.OutputStream;
import java.net.Socket;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.List;
import java.util.Map;
import java.util.TreeMap;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

/**
 * {@code ::follow}, the reference's embedded-only test command (reference Admins.java:251, :288-297 and Player.java:2431-2439
 * at {@code b62470c93}), is the test capability's alone: on a world booted from live settings an admin's {@code ::follow}
 * of another player answers nothing and moves nobody, as upstream, which has no such command, does. Runs only with
 * {@code -Dfastrsc.dataRoot=<a data root>}.
 */
class FollowLiveTest {

    @Test
    void a_live_world_has_no_follow_command(@TempDir Path dir) throws Exception {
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
            store.create(new NewCharacter("follower", hash, "127.0.0.1", "127.0.0.1", 1, 120, 648, 0, 1, skills.minLevels().clone(),
                    skills.newXp())).join();
            store.create(new NewCharacter("leader", hash, "127.0.0.1", "127.0.0.1", 10, 126, 652, 0, 1, skills.minLevels().clone(),
                    skills.newXp())).join();
        }
        Map<String, String> overrides = new TreeMap<>(Map.of("store_host", TestPostgres.host(), "store_database", TestPostgres.name(database),
                "server_port", "0", "server_name", "follow", "session_id_sender_timer", "0"));
        GameServer server = GameServer.boot(WorldHost.onItsOwn(), dataRoot, conf, overrides, dir.resolve("logs"));
        RsaKeys keys = RsaKeys.load(dataRoot);
        try {
            assertFalse(server.call(() -> server.settings().testCapability(), 10_000), "live settings");
            server.startLiveTicks();
            try (Socket follower = logIn(server.port(), "follower", keys); Socket leader = logIn(server.port(), "leader", keys)) {
                ByteArrayOutputStream seen = new ByteArrayOutputStream();
                drain(follower.getInputStream(), seen);
                drain(leader.getInputStream(), new ByteArrayOutputStream());
                waitFor(() -> player(server, "follower") != null && player(server, "leader") != null, "both players in");
                long tickAt = server.call(() -> server.world().tick(), 10_000);
                OutputStream out = follower.getOutputStream();
                byte[] command = "follow leader\n".getBytes(StandardCharsets.ISO_8859_1);
                out.write(LiveLoadTest.frame(38, command));
                out.flush();
                waitFor(() -> server.call(() -> server.world().tick(), 10_000) >= tickAt + 6, "six more ticks");
                int[] at = server.call(() -> {
                    Player p = online(server, "follower");
                    return new int[] {p.x, p.y};
                }, 10_000);
                assertEquals(List.of(120, 648), List.of(at[0], at[1]), "the follower stays where it stood");
                String text;
                synchronized (seen) {
                    text = seen.toString(StandardCharsets.ISO_8859_1);
                }
                assertFalse(text.contains("following"), "no answer to the command");
                assertTrue(server.call(() -> online(server, "follower").isAdmin(), 10_000), "an admin, as the command asks");
            }
        } finally {
            server.close();
        }
    }

    private static Player player(GameServer server, String name) throws Exception {
        return server.call(() -> online(server, name), 10_000);
    }

    /** The logged-in player of that name, null for none; on the game thread. */
    private static Player online(GameServer server, String name) {
        Player p = server.world().onlinePlayer.apply(fastrsc.server.login.Logins.usernameToHash(name));
        return p != null && p.loggedIn ? p : null;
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

    /** Reads the stream to its end on a thread of its own, keeping what came. */
    private static void drain(InputStream in, ByteArrayOutputStream into) {
        Thread.ofVirtual().start(() -> {
            byte[] buf = new byte[4096];
            try {
                for (int n; (n = in.read(buf)) >= 0; ) {
                    synchronized (into) {
                        into.write(buf, 0, n);
                    }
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
        long deadline = System.nanoTime() + 20_000_000_000L;
        while (!check.holds()) {
            assertTrue(System.nanoTime() < deadline, "timed out waiting: " + what);
            Thread.sleep(100);
        }
    }
}
