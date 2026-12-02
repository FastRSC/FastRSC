package fastrsc.server;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertNotEquals;
import static org.junit.jupiter.api.Assertions.assertTrue;
import static org.junit.jupiter.api.Assumptions.assumeTrue;

import fastrsc.backbone.Database;
import fastrsc.backbone.OneWorld;
import fastrsc.backbone.testing.TestPostgres;
import fastrsc.server.login.BCrypt;
import fastrsc.server.login.GenericRequest;
import fastrsc.server.login.RsaKeys;
import fastrsc.server.login.SkillTable;
import fastrsc.server.model.player.Player;
import fastrsc.server.persist.NewCharacter;
import fastrsc.server.rng.Streams;
import fastrsc.world.config.ConfSettings;
import fastrsc.world.config.ConfigParser;
import fastrsc.world.config.ServerConfig;
import java.io.DataInputStream;
import java.io.OutputStream;
import java.net.Socket;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.Map;
import java.util.TreeMap;
import java.util.concurrent.Callable;
import java.util.function.Supplier;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

/**
 * The login executor's bank PIN requests on a live world: asked for on the game thread as content's script asks, each
 * processed by a later pass with its bcrypt off the game thread, its outcome on the player once {@code processed()}
 * (BankPinChangeRequest.java:44-121, BankPinVerifyRequest.java:43-77). Runs only with {@code -Dfastrsc.dataRoot}.
 */
class BankPinLaneTest {

    @Test
    void a_pin_is_set_checked_changed_and_removed(@TempDir Path dir) throws Exception {
        String root = System.getProperty("fastrsc.dataRoot");
        assumeTrue(root != null && Files.isDirectory(Path.of(root)), "needs -Dfastrsc.dataRoot");
        Path dataRoot = Path.of(root);
        String conf = "uranium.conf";
        ServerConfig config = ConfigParser.parse(ConfSettings.empty().read(dataRoot.resolve("connections.conf"))
                .read(dataRoot.resolve(conf)), dataRoot, conf);
        SkillTable skills = SkillTable.of(config);
        Database.Config database = TestPostgres.scratch("pins");
        String hash = BCrypt.hashpw(LiveLoadTest.PASSWORD, BCrypt.gensalt(10, Streams.seeded(1).stream("bcrypt-salt", 0)));
        try (OneWorld.Offline offline = OneWorld.offline(database)) {
            var store = offline.store();
            store.create(new NewCharacter("pinner", hash, "127.0.0.1", "127.0.0.1", 10, 120, 648, 0, 1, skills.minLevels().clone(),
                    skills.newXp())).join();
        }
        Map<String, String> overrides = new TreeMap<>(Map.of("store_host", TestPostgres.host(), "store_database", TestPostgres.name(database), "server_port", "0",
                "server_name", "pins", "session_id_sender_timer", "0"));
        GameServer server = GameServer.boot(WorldHost.onItsOwn(), dataRoot, conf, overrides, dir.resolve("logs"));
        try (Socket s = new Socket("127.0.0.1", server.port())) {
            server.startLiveTicks();
            s.setSoTimeout(15_000);
            new DataInputStream(s.getInputStream()).readFully(new byte[4]);
            OutputStream out = s.getOutputStream();
            out.write(LiveLoadTest.loginFrame("pinner", RsaKeys.load(dataRoot)));
            out.flush();
            assertEquals(0x40, s.getInputStream().read() & 0x40);
            Thread.ofVirtual().start(() -> {
                try {
                    s.getInputStream().transferTo(OutputStream.nullOutputStream());
                } catch (java.io.IOException e) {
                    // closed
                }
            });
            Player p = until(server, () -> server.online("pinner"));

            run(server, () -> server.world().bankPins.changeBankPin(p, null, "1234"));
            String set = (String) on(server, () -> p.cache.get("bank_pin"));
            assertTrue(set.startsWith("$2y$10$"), set);
            assertEquals(true, on(server, () -> p.attributes.get("bankpin")));

            on(server, () -> p.attributes.put("bankpin", false));
            run(server, () -> server.world().bankPins.verifyBankPin(p, "9999"));
            assertEquals(false, on(server, () -> p.attributes.get("bankpin")));
            run(server, () -> server.world().bankPins.verifyBankPin(p, "1234"));
            assertEquals(true, on(server, () -> p.attributes.get("bankpin")));

            run(server, () -> server.world().bankPins.changeBankPin(p, "0000", "4321"));
            assertEquals(set, on(server, () -> p.cache.get("bank_pin")), "a wrong old PIN changes nothing");
            run(server, () -> server.world().bankPins.changeBankPin(p, null, "4321"));
            assertEquals(set, on(server, () -> p.cache.get("bank_pin")), "a PIN already set is not set again");
            run(server, () -> server.world().bankPins.changeBankPin(p, "1234", "4321"));
            assertNotEquals(set, on(server, () -> p.cache.get("bank_pin")), "changed");
            run(server, () -> server.world().bankPins.changeBankPin(p, "4321", null));
            assertFalse(on(server, () -> p.cache.containsKey("bank_pin")), "removed");
            run(server, () -> server.world().bankPins.changeBankPin(p, "4321", null));
            assertFalse(on(server, () -> p.cache.containsKey("bank_pin")));
        } finally {
            server.close();
        }
    }

    /** Asks for the request on the game thread, then waits, as the script does a tick at a time, until it has run. */
    private static void run(GameServer server, Supplier<GenericRequest> ask) throws Exception {
        GenericRequest r = on(server, ask::get);
        until(server, () -> r.processed() ? Boolean.TRUE : null);
    }

    private static <T> T on(GameServer server, Callable<T> work) throws Exception {
        return server.call(work, 10_000);
    }

    private static <T> T until(GameServer server, Callable<T> probe) throws Exception {
        long deadline = System.nanoTime() + 15_000_000_000L;
        while (System.nanoTime() < deadline) {
            T t = on(server, probe);
            if (t != null) {
                return t;
            }
            Thread.sleep(20);
        }
        throw new AssertionError("never happened");
    }
}
