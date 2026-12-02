package fastrsc.server;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertTrue;
import static org.junit.jupiter.api.Assumptions.assumeTrue;

import fastrsc.backbone.Database;
import fastrsc.backbone.OneWorld;
import fastrsc.backbone.testing.TestPostgres;
import fastrsc.server.login.BCrypt;
import fastrsc.server.login.Logins;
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
import java.io.OutputStream;
import java.net.Socket;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.List;
import java.util.Map;
import java.util.TreeMap;
import java.util.concurrent.Callable;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

/**
 * A player's save and its logout save in one pass, as an autosave and a logout in one tick queue them: the pass holds
 * both (PlayerSaveRequest.java:85-98) in the order its shuffle gives, and each pair either way round writes the player
 * and releases its session once, no save refused as a write after the release. Eight players, so the shuffle puts the
 * logout first for some of them. Runs only with {@code -Dfastrsc.dataRoot}.
 */
class SaveAndLogoutInOnePassTest {

    private static final int PLAYERS = 8;

    @Test
    void a_save_and_a_logout_save_in_one_pass_release_the_session_once(@TempDir Path dir) throws Exception {
        String root = System.getProperty("fastrsc.dataRoot");
        assumeTrue(root != null && Files.isDirectory(Path.of(root)), "needs -Dfastrsc.dataRoot");
        Path dataRoot = Path.of(root);
        String conf = "uranium.conf";
        ServerConfig config = ConfigParser.parse(ConfSettings.empty().read(dataRoot.resolve("connections.conf"))
                .read(dataRoot.resolve(conf)), dataRoot, conf);
        SkillTable skills = SkillTable.of(config);
        Database.Config database = TestPostgres.scratch("onepass");
        String hash = BCrypt.hashpw(LiveLoadTest.PASSWORD, BCrypt.gensalt(10, Streams.seeded(1).stream("bcrypt-salt", 0)));
        List<String> names = new ArrayList<>();
        try (OneWorld.Offline offline = OneWorld.offline(database)) {
            for (int i = 0; i < PLAYERS; i++) {
                names.add("pair" + i);
                offline.store().create(new NewCharacter("pair" + i, hash, "127.0.0.1", "127.0.0.1", 10, 120 + i, 648, 0, 1,
                        skills.minLevels().clone(), skills.newXp())).join();
            }
        }
        Map<String, String> overrides = new TreeMap<>(Map.of("store_host", TestPostgres.host(), "store_database", TestPostgres.name(database),
                "server_port", "0", "server_name", "onepass", "session_id_sender_timer", "0"));
        GameServer server = GameServer.boot(WorldHost.onItsOwn(), dataRoot, conf, overrides, dir.resolve("logs"));
        RsaKeys keys = RsaKeys.load(dataRoot);
        List<Socket> sockets = new ArrayList<>();
        try {
            server.startLiveTicks();
            for (String name : names) {
                sockets.add(logIn(server.port(), name, keys));
            }
            List<Player> players = new ArrayList<>();
            for (String name : names) {
                players.add(until(server, () -> server.online(name)));
            }
            Logins logins = (Logins) server.world().bankPins;
            server.call(() -> {
                for (Player p : players) {
                    p.cache.put("one_pass", 1);
                    p.saving = true;
                    logins.queuePeriodicSave(p);
                    logins.queueSave(p, true);
                }
                return null;
            }, 10_000);
            for (String name : names) {
                until(server, () -> server.online(name) == null ? Boolean.TRUE : null);
            }
            String log = Files.readString(Path.of(server.logFile()));
            assertFalse(log.contains("go unsaved"), log);
            assertFalse(log.contains("could not save"), log);
        } finally {
            for (Socket s : sockets) {
                s.close();
            }
            server.close();
        }
        try (OneWorld.Offline offline = OneWorld.offline(database)) {
            for (String name : names) {
                assertEquals(1, offline.store().load(name).join().orElseThrow().cache().get("one_pass"), name);
            }
        }
    }

    /**
     * Logs {@code name} in, trying again as a client does when its login goes unanswered: a pass past the tick's
     * {@code max_logins_per_server_per_tick} drops the rest (LoginExecutor.java:64-69).
     */
    private static Socket logIn(int port, String name, RsaKeys keys) throws IOException {
        for (int attempt = 0; ; attempt++) {
            Socket s = new Socket("127.0.0.1", port);
            s.setSoTimeout(3_000);
            DataInputStream in = new DataInputStream(s.getInputStream());
            int answer;
            try {
                in.readFully(new byte[4]);
                OutputStream out = s.getOutputStream();
                out.write(LiveLoadTest.loginFrame(name, keys));
                out.flush();
                answer = in.read();
            } catch (java.net.SocketTimeoutException e) {
                s.close();
                assertTrue(attempt < 5, name + " never answered");
                continue;
            }
            assertTrue((answer & 0x40) != 0, name + " logged in: " + answer);
            Thread.ofVirtual().start(() -> {
                try {
                    in.transferTo(OutputStream.nullOutputStream());
                } catch (IOException e) {
                    // closed
                }
            });
            return s;
        }
    }

    private static <T> T until(GameServer server, Callable<T> probe) throws Exception {
        long deadline = System.nanoTime() + 15_000_000_000L;
        while (System.nanoTime() < deadline) {
            T t = server.call(probe, 10_000);
            if (t != null) {
                return t;
            }
            Thread.sleep(20);
        }
        throw new AssertionError("never happened");
    }
}
