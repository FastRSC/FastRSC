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
import java.net.Socket;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.List;
import java.util.Map;
import java.util.TreeMap;
import java.util.concurrent.atomic.AtomicBoolean;
import java.util.concurrent.atomic.AtomicLong;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

/**
 * A live world against packets a hostile client sends (no test capability, so {@code not_built} contains). A handler that
 * throws asks only its player to leave, as {@code PayloadProcessorManager.processed} has it (PayloadProcessorManager.java:
 * 166-168, Player.java:2515-2525), and the tick and every other player go on; a parser that throws on three ticks in a row
 * drops the connection; past {@code packet_limit} waiting, a packet is dropped (Player.java:2401-2411). Runs only with
 * {@code -Dfastrsc.dataRoot=<a data root>}.
 */
class HostilePacketsLiveTest {

    /** The custom client's opcodes (PayloadCustomParser.java:22-304). */
    private static final int PLAYER_ATTACK = 171;
    private static final int PLAYER_FOLLOW = 165;
    private static final int GAME_SETTING = 111;
    private static final int CHAT_MESSAGE = 216;

    private static GameServer boot(Path dir, Map<String, String> more, List<String> names) throws IOException {
        String root = System.getProperty("fastrsc.dataRoot");
        assumeTrue(root != null && Files.isDirectory(Path.of(root)), "needs -Dfastrsc.dataRoot");
        Path dataRoot = Path.of(root);
        String conf = "uranium.conf";
        ServerConfig config = ConfigParser.parse(ConfSettings.empty().read(dataRoot.resolve("connections.conf"))
                .read(dataRoot.resolve(conf)), dataRoot, conf);
        SkillTable skills = SkillTable.of(config);
        Database.Config database = TestPostgres.scratch("hostile");
        String hash = BCrypt.hashpw(LiveLoadTest.PASSWORD, BCrypt.gensalt(10, Streams.seeded(1).stream("bcrypt-salt", 0)));
        try (OneWorld.Offline offline = OneWorld.offline(database)) {
            var store = offline.store();
            for (String name : names) {
                store.create(new NewCharacter(name, hash, "127.0.0.1", "127.0.0.1", 10, 120, 648, 0, 1, skills.minLevels().clone(),
                        skills.newXp())).join();
            }
        }
        Map<String, String> overrides = new TreeMap<>(Map.of("store_host", TestPostgres.host(), "store_database", TestPostgres.name(database),
                "server_port", "0", "server_name", "hostile", "session_id_sender_timer", "0"));
        overrides.putAll(more);
        return GameServer.boot(WorldHost.onItsOwn(), dataRoot, conf, overrides, dir.resolve("logs"));
    }

    @Test
    void a_handler_that_throws_asks_its_player_alone_to_leave_and_the_tick_goes_on(@TempDir Path dir) throws Exception {
        GameServer server = boot(dir, Map.of(), List.of("attacker", "follower", "bystander"));
        RsaKeys keys = RsaKeys.load(Path.of(System.getProperty("fastrsc.dataRoot")));
        try {
            server.startLiveTicks();
            try (Socket attacker = logIn(server.port(), "attacker", keys); Socket follower = logIn(server.port(), "follower", keys);
                    Socket bystander = logIn(server.port(), "bystander", keys)) {
                Drain attackerOut = drain(attacker.getInputStream());
                Drain followerOut = drain(follower.getInputStream());
                Drain bystanderOut = drain(bystander.getInputStream());
                waitFor(() -> online(server, "attacker", "follower", "bystander") == 3, "all three in");
                long tickAt = server.call(() -> server.world().tick(), 10_000);
                // World.getPlayer(-1) and (2000) throw past the list of 2000 (World.java:263-265).
                attacker.getOutputStream().write(LiveLoadTest.frame(PLAYER_ATTACK, (byte) 0xFF, (byte) 0xFF));
                attacker.getOutputStream().flush();
                follower.getOutputStream().write(LiveLoadTest.frame(PLAYER_FOLLOW, (byte) 0x07, (byte) 0xD0));
                follower.getOutputStream().flush();
                waitFor(() -> attackerOut.ended.get() && followerOut.ended.get(), "both asked to leave, their connections closed");
                waitFor(() -> online(server, "attacker", "follower") == 0, "both out of the world");
                long bystanderAt = bystanderOut.bytes.get();
                waitFor(() -> server.call(() -> server.world().tick(), 10_000) >= tickAt + 8, "the ticks go on");
                assertEquals(1, online(server, "bystander"));
                waitFor(() -> bystanderOut.bytes.get() > bystanderAt, "the bystander is sent its ticks");
                String log = Files.readString(Path.of(server.logFile()));
                assertFalse(log.contains("exception in server tick"), log);
            }
        } finally {
            server.close();
        }
    }

    /**
     * An {@code Error} from a handler is contained as an exception is: {@code processed} calls the handler through
     * {@code Method.invoke}, which hands an {@code Error} over as an {@code InvocationTargetException}, and its catch of
     * {@code Exception} answers false (PayloadProcessorManager.java:165-168), so the player is asked to leave. Here the
     * chat handler's read of the baby-mode threshold throws one, and the line is logged, a
     * deliberate deviation (design §2, U106).
     */
    @Test
    void a_handler_that_throws_an_error_asks_its_player_alone_to_leave_and_the_tick_goes_on(@TempDir Path dir) throws Exception {
        GameServer server = boot(dir, Map.of(), List.of("chatter", "bystander"));
        RsaKeys keys = RsaKeys.load(Path.of(System.getProperty("fastrsc.dataRoot")));
        try {
            server.startLiveTicks();
            try (Socket chatter = logIn(server.port(), "chatter", keys); Socket bystander = logIn(server.port(), "bystander", keys)) {
                Drain chatterOut = drain(chatter.getInputStream());
                Drain bystanderOut = drain(bystander.getInputStream());
                waitFor(() -> online(server, "chatter", "bystander") == 2, "both in");
                server.call(() -> server.world().babyModeLevelThreshold = () -> {
                    throw new StackOverflowError("a test's");
                }, 10_000);
                long tickAt = server.call(() -> server.world().tick(), 10_000);
                chatter.getOutputStream().write(LiveLoadTest.frame(CHAT_MESSAGE, (byte) 4, (byte) 'h', (byte) 'e', (byte) 'l', (byte) 'l'));
                chatter.getOutputStream().flush();
                waitFor(() -> chatterOut.ended.get(), "asked to leave, the connection closed");
                waitFor(() -> online(server, "chatter") == 0, "out of the world");
                long bystanderAt = bystanderOut.bytes.get();
                waitFor(() -> server.call(() -> server.world().tick(), 10_000) >= tickAt + 8, "the ticks go on");
                assertEquals(1, online(server, "bystander"));
                waitFor(() -> bystanderOut.bytes.get() > bystanderAt, "the bystander is sent its ticks");
                String log = Files.readString(Path.of(server.logFile()));
                assertFalse(log.contains("exception in server tick"), log);
            }
        } finally {
            server.close();
        }
    }

    @Test
    void three_ticks_of_packets_the_parser_throws_on_drop_the_connection(@TempDir Path dir) throws Exception {
        GameServer server = boot(dir, Map.of(), List.of("garbler"));
        RsaKeys keys = RsaKeys.load(Path.of(System.getProperty("fastrsc.dataRoot")));
        try {
            server.startLiveTicks();
            try (Socket garbler = logIn(server.port(), "garbler", keys)) {
                Drain out = drain(garbler.getInputStream());
                waitFor(() -> online(server, "garbler") == 1, "in");
                // Opcode 1 is not in the custom map, so isPossiblyValid's switch throws (PayloadCustomParser.java:347-348).
                // Each tick's parse stops at the first and leaves the rest for the next, so six in one write fail three
                // ticks in a row; a tick with nothing queued would run through and clear the count.
                ByteArrayOutputStream burst = new ByteArrayOutputStream();
                for (int i = 0; i < 6; i++) {
                    burst.writeBytes(LiveLoadTest.frame(1));
                }
                garbler.getOutputStream().write(burst.toByteArray());
                garbler.getOutputStream().flush();
                waitFor(() -> out.ended.get(), "the connection dropped");
                waitFor(() -> online(server, "garbler") == 0, "out of the world");
            }
        } finally {
            server.close();
        }
    }

    @Test
    void past_packet_limit_waiting_a_packet_is_dropped(@TempDir Path dir) throws Exception {
        GameServer server = boot(dir, Map.of("packet_limit", "3", "max_packets_per_second", "1000"), List.of("flooder"));
        RsaKeys keys = RsaKeys.load(Path.of(System.getProperty("fastrsc.dataRoot")));
        // GameSettingHandler's cache settings that take an Integer (GameSettingHandler.java:18-107), each set to 77.
        int[] settings = {4, 9, 16, 17, 18, 19, 20, 22, 23, 28};
        String[] keysSet = {"setting_android_longpress", "setting_block_global", "setting_volume_function", "setting_swipe_rotate_mode",
            "setting_swipe_scroll_mode", "setting_press_delay", "setting_font_size", "setting_swipe_zoom_mode", "setting_last_zoom",
            "setting_ground_items"};
        try {
            server.startLiveTicks();
            try (Socket flooder = logIn(server.port(), "flooder", keys)) {
                drain(flooder.getInputStream());
                waitFor(() -> online(server, "flooder") == 1, "in");
                // Ten in one write: the fifth finds four waiting, past packet_limit (3), and the rest with it are dropped.
                ByteArrayOutputStream burst = new ByteArrayOutputStream();
                for (int index : settings) {
                    burst.writeBytes(LiveLoadTest.frame(GAME_SETTING, (byte) index, (byte) 77));
                }
                flooder.getOutputStream().write(burst.toByteArray());
                flooder.getOutputStream().flush();
                long tick = server.call(() -> server.world().tick(), 10_000);
                waitFor(() -> server.call(() -> server.world().tick(), 10_000) > tick + 3, "the settings handled");
                int applied = server.call(() -> {
                    Player p = server.online("flooder");
                    int n = 0;
                    for (String k : keysSet) {
                        n += Integer.valueOf(77).equals(p.cache.get(k)) ? 1 : 0;
                    }
                    return n;
                }, 10_000);
                assertTrue(applied >= 4 && applied < settings.length, applied + " of the ten applied");
            }
        } finally {
            server.close();
        }
    }

    private static int online(GameServer server, String... names) throws Exception {
        return server.call(() -> {
            int n = 0;
            for (String name : names) {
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

    private record Drain(AtomicLong bytes, AtomicBoolean ended) {}

    /** Reads the stream to its end on a thread of its own, counting what came. */
    private static Drain drain(InputStream in) {
        Drain d = new Drain(new AtomicLong(), new AtomicBoolean());
        Thread.ofVirtual().start(() -> {
            byte[] buf = new byte[4096];
            try {
                for (int n; (n = in.read(buf)) >= 0; ) {
                    d.bytes.addAndGet(n);
                }
            } catch (IOException e) {
                // closed
            } finally {
                d.ended.set(true);
            }
        });
        return d;
    }

    private interface Check {
        boolean holds() throws Exception;
    }

    private static void waitFor(Check check, String what) throws Exception {
        long deadline = System.nanoTime() + 30_000_000_000L;
        while (!check.holds()) {
            assertTrue(System.nanoTime() < deadline, "timed out waiting: " + what);
            Thread.sleep(50);
        }
    }
}
