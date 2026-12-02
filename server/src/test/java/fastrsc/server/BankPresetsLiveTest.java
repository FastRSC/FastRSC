package fastrsc.server;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertNull;
import static org.junit.jupiter.api.Assumptions.assumeTrue;

import fastrsc.backbone.Database;
import fastrsc.backbone.OneWorld;
import fastrsc.backbone.testing.TestPostgres;
import fastrsc.server.login.BCrypt;
import fastrsc.server.login.RsaKeys;
import fastrsc.server.login.SkillTable;
import fastrsc.server.model.player.Item;
import fastrsc.server.model.player.Player;
import fastrsc.server.persist.CharacterRow;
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
import java.util.Arrays;
import java.util.List;
import java.util.Map;
import java.util.TreeMap;
import java.util.concurrent.Callable;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

/**
 * A bank preset saved in the bank (BANK_SAVE_PRESET, BankHandler.java:135-171) is there at the next login, as upstream
 * saves the presets with each save and loads them with the player on a world that has them (GameDatabase.java:895-948,
 * PlayerService.java:312-330); a world without them neither loads nor saves them, and the stored ones stay. Runs only
 * with {@code -Dfastrsc.dataRoot}.
 */
class BankPresetsLiveTest {

    private static final String CONF = "uranium.conf";
    private static final int SAVE_PRESET = 27;
    private static final int LOGOUT = 102;
    private static final int COINS = 10;
    private static final int BRONZE_DAGGER = 62;
    private static final int BRONZE_HELMET = 104;

    @Test
    void a_preset_saved_is_there_at_the_next_login(@TempDir Path dir) throws Exception {
        String root = System.getProperty("fastrsc.dataRoot");
        assumeTrue(root != null && Files.isDirectory(Path.of(root)), "needs -Dfastrsc.dataRoot");
        Path dataRoot = Path.of(root);
        ServerConfig config = ConfigParser.parse(ConfSettings.empty().read(dataRoot.resolve("connections.conf"))
                .read(dataRoot.resolve(CONF)), dataRoot, CONF);
        SkillTable skills = SkillTable.of(config);
        Database.Config database = TestPostgres.scratch("presets");
        String hash = BCrypt.hashpw(LiveLoadTest.PASSWORD, BCrypt.gensalt(10, Streams.seeded(1).stream("bcrypt-salt", 0)));
        try (OneWorld.Offline offline = OneWorld.offline(database)) {
            offline.store().create(new NewCharacter("presetter", hash, "127.0.0.1", "127.0.0.1", 10, 120, 648, 0, 1,
                    skills.minLevels().clone(), skills.newXp())).join();
        }
        Map<String, String> presets = new TreeMap<>(Map.of("want_bank_presets", "true", "want_custom_banks", "true", "want_equipment_tab",
                "true"));

        GameServer server = boot(dataRoot, database, dir, presets);
        int helmetSlot = on(server, () -> server.world().image.definitions().item(BRONZE_HELMET).wornItemIndex());
        try {
            try (Socket s = login(server, dataRoot)) {
                Player p = until(server, () -> server.online("presetter"));
                on(server, () -> {
                    p.inventory.add(new Item(COINS, 777, false, false));
                    p.inventory.add(new Item(BRONZE_DAGGER, 1, false, false));
                    p.equipment[helmetSlot] = new Item(BRONZE_HELMET, 1, false, false);
                    p.accessingBank = true;
                    return null;
                });
                send(s, SAVE_PRESET, 0, 1);
                until(server, () -> p.presetInventory[1][0]);
                logOut(server, s);
            }
            try (Socket s = login(server, dataRoot)) {
                Player p = until(server, () -> server.online("presetter"));
                assertEquals(List.of("10x777", "62x1", "-"), on(server, () -> shown(Arrays.copyOf(p.presetInventory[1], 3))));
                assertEquals("104x1", on(server, () -> shown(new Item[] {p.presetEquipment[1][helmetSlot]}).getFirst()));
                assertNull(on(server, () -> p.presetInventory[0][0]), "the preset never saved is empty");
                logOut(server, s);
            }
        } finally {
            server.close();
        }

        // A world without presets: none loaded, and its saves leave the stored ones as they are.
        GameServer without = boot(dataRoot, database, dir, Map.of());
        try (Socket s = login(without, dataRoot)) {
            Player p = until(without, () -> without.online("presetter"));
            assertNull(on(without, () -> p.presetInventory[1][0]));
            logOut(without, s);
        } finally {
            without.close();
        }
        try (OneWorld.Offline offline = OneWorld.offline(database)) {
            CharacterRow row = offline.store().load("presetter").join().orElseThrow();
            assertEquals(List.of(new CharacterRow.Slot(0, COINS, 777, false, false), new CharacterRow.Slot(1, BRONZE_DAGGER, 1, false, false)),
                    row.presets().get(1).inventory());
            assertEquals(1, row.presets().get(1).equipment().size());
        }
    }

    private static List<String> shown(Item[] items) {
        return Arrays.stream(items).map(i -> i == null ? "-" : i.id + "x" + i.amount).toList();
    }

    private static GameServer boot(Path dataRoot, Database.Config database, Path dir, Map<String, String> extra) throws Exception {
        Map<String, String> overrides = new TreeMap<>(Map.of("store_host", TestPostgres.host(), "store_database", TestPostgres.name(database),
                "server_port", "0", "server_name", "presets", "session_id_sender_timer", "0"));
        overrides.putAll(extra);
        GameServer server = GameServer.boot(WorldHost.onItsOwn(), dataRoot, CONF, overrides, dir.resolve("logs"));
        server.startLiveTicks();
        return server;
    }

    /** A login of the account, retried while the last session is still being released; the server's frames drained. */
    private static Socket login(GameServer server, Path dataRoot) throws Exception {
        long deadline = System.nanoTime() + 20_000_000_000L;
        while (true) {
            Socket s = new Socket("127.0.0.1", server.port());
            s.setSoTimeout(15_000);
            new DataInputStream(s.getInputStream()).readFully(new byte[4]);
            OutputStream out = s.getOutputStream();
            out.write(LiveLoadTest.loginFrame("presetter", RsaKeys.load(dataRoot)));
            out.flush();
            int answer = s.getInputStream().read();
            if ((answer & 0x40) != 0) {
                Thread.ofVirtual().start(() -> {
                    try {
                        s.getInputStream().transferTo(OutputStream.nullOutputStream());
                    } catch (java.io.IOException e) {
                        // closed
                    }
                });
                return s;
            }
            s.close();
            if (System.nanoTime() > deadline) {
                throw new AssertionError("the login was refused: " + answer);
            }
            Thread.sleep(200);
        }
    }

    /** Asks to log out once a second until the player is gone: a logout within three seconds of the login is refused (Player.java:831-834). */
    private static void logOut(GameServer server, Socket s) throws Exception {
        long deadline = System.nanoTime() + 20_000_000_000L;
        while (System.nanoTime() < deadline) {
            send(s, LOGOUT);
            for (int i = 0; i < 50; i++) {
                if (on(server, () -> server.online("presetter")) == null) {
                    return;
                }
                Thread.sleep(20);
            }
        }
        throw new AssertionError("never logged out");
    }

    private static void send(Socket s, int opcode, int... payload) throws Exception {
        byte[] b = new byte[payload.length];
        for (int i = 0; i < payload.length; i++) {
            b[i] = (byte) payload[i];
        }
        s.getOutputStream().write(LiveLoadTest.frame(opcode, b));
        s.getOutputStream().flush();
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
