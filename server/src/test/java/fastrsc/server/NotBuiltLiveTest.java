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
import fastrsc.server.model.player.Player;
import fastrsc.server.persist.NewCharacter;
import fastrsc.server.rng.Streams;
import fastrsc.world.config.ConfSettings;
import fastrsc.world.config.ConfigParser;
import fastrsc.world.config.ServerConfig;
import java.io.DataInputStream;
import java.io.IOException;
import java.io.InputStream;
import java.io.OutputStream;
import java.net.Socket;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.List;
import java.util.Map;
import java.util.TreeMap;
import java.util.concurrent.atomic.AtomicLong;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

/**
 * A live world's containment of a "not built" refusal (design §2's lead decision, {@link NotBuilt}): booted from live
 * settings (no test capability, so {@code not_built} contains), two players in, one sends a line of chat while a seam
 * the chat handler reads refuses as a gap would, then as an {@link Unreachable} guard would. Each refusal is logged with
 * the player and the packet, under its own name and count; only that packet's action fails. Both players stay in, both
 * go on being sent their ticks, and the ticks go on. Runs only with {@code -Dfastrsc.dataRoot=<a data root>}.
 */
class NotBuiltLiveTest {

    @Test
    void a_live_world_contains_a_not_built_packet_and_ticks_on(@TempDir Path dir) throws Exception {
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
            for (String name : List.of("gapper", "bystander")) {
                store.create(new NewCharacter(name, hash, "127.0.0.1", "127.0.0.1", 10, 120, 648, 0, 1, skills.minLevels().clone(),
                        skills.newXp())).join();
            }
        }
        Map<String, String> overrides = new TreeMap<>(Map.of("store_host", TestPostgres.host(), "store_database", TestPostgres.name(database),
                "server_port", "0", "server_name", "gaps", "session_id_sender_timer", "0"));
        GameServer server = GameServer.boot(WorldHost.onItsOwn(), dataRoot, conf, overrides, dir.resolve("logs"));
        RsaKeys keys = RsaKeys.load(dataRoot);
        try {
            assertEquals(NotBuilt.Mode.CONTAIN, server.call(() -> server.world().notBuilt.mode(), 10_000));
            server.startLiveTicks();
            try (Socket gapper = logIn(server.port(), "gapper", keys); Socket bystander = logIn(server.port(), "bystander", keys)) {
                AtomicLong gapperBytes = drain(gapper.getInputStream());
                AtomicLong bystanderBytes = drain(bystander.getInputStream());
                waitFor(() -> online(server) == 2, "both players in");
                long tickBefore = server.call(() -> server.world().tick(), 10_000);
                server.call(() -> server.world().babyModeLevelThreshold = () -> {
                    throw new UnsupportedOperationException("not built: a test's gap");
                }, 10_000);
                // CHAT_MESSAGE (216): an encrypted line of four characters.
                OutputStream out = gapper.getOutputStream();
                out.write(LiveLoadTest.frame(216, (byte) 4, (byte) 'h', (byte) 'e', (byte) 'l', (byte) 'l'));
                out.flush();
                waitFor(() -> Files.readString(Path.of(server.logFile())).contains("NOT BUILT, contained: packet 216 of player gapper"),
                        "the refusal logged with the player and the packet");
                server.call(() -> server.world().babyModeLevelThreshold = () -> {
                    throw new Unreachable("a test's guard");
                }, 10_000);
                out.write(LiveLoadTest.frame(216, (byte) 4, (byte) 'h', (byte) 'e', (byte) 'l', (byte) 'l'));
                out.flush();
                waitFor(() -> Files.readString(Path.of(server.logFile())).contains(
                        "UNREACHABLE, contained: packet 216 of player gapper failed: unreachable: a test's guard"),
                        "the guard logged apart, with the player and the packet");
                assertEquals(1, server.call(() -> server.world().metrics.notBuiltCount(), 10_000), "the gap counted once");
                assertEquals(1, server.call(() -> server.world().metrics.unreachableCount(), 10_000), "the guard counted apart");
                long gapperAt = gapperBytes.get();
                long bystanderAt = bystanderBytes.get();
                long tickAt = server.call(() -> server.world().tick(), 10_000);
                waitFor(() -> server.call(() -> server.world().tick(), 10_000) >= tickAt + 5, "five more ticks");
                assertTrue(tickAt > tickBefore, "the tick it was handled in ran through");
                assertEquals(2, online(server), "both players stay in");
                waitFor(() -> gapperBytes.get() > gapperAt && bystanderBytes.get() > bystanderAt, "both are sent their ticks");
                String log = Files.readString(Path.of(server.logFile()));
                assertTrue(log.contains("not_built: contain"), log);
                assertTrue(!log.contains("exception in server tick"), "no tick failed:\n" + log);
            }
        } finally {
            server.close();
        }
    }

    private static int online(GameServer server) throws Exception {
        return server.call(() -> {
            int n = 0;
            for (String name : List.of("gapper", "bystander")) {
                Player p = server.world().onlinePlayer.apply(fastrsc.server.login.Logins.usernameToHash(name));
                n += p != null && p.loggedIn ? 1 : 0;
            }
            return n;
        }, 10_000);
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

    /** Reads the stream to its end on a thread of its own, counting what came. */
    private static AtomicLong drain(InputStream in) {
        AtomicLong bytes = new AtomicLong();
        Thread.ofVirtual().start(() -> {
            byte[] buf = new byte[4096];
            try {
                for (int n; (n = in.read(buf)) >= 0; ) {
                    bytes.addAndGet(n);
                }
            } catch (IOException e) {
                // closed
            }
        });
        return bytes;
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
