package fastrsc.server;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assumptions.assumeTrue;

import fastrsc.backbone.Database;
import fastrsc.backbone.OneWorld;
import fastrsc.backbone.testing.TestPostgres;
import fastrsc.server.login.BCrypt;
import fastrsc.server.login.RsaKeys;
import fastrsc.server.login.SkillTable;
import fastrsc.server.model.player.Player;
import fastrsc.server.persist.CharacterRow;
import fastrsc.server.persist.NewCharacter;
import fastrsc.server.rng.Streams;
import fastrsc.world.config.ConfSettings;
import fastrsc.world.config.ConfigParser;
import fastrsc.world.config.ServerConfig;
import java.io.DataInputStream;
import java.io.InputStream;
import java.io.OutputStream;
import java.net.Socket;
import java.net.SocketTimeoutException;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.Map;
import java.util.TreeMap;
import java.util.concurrent.Callable;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

/**
 * What a logout's save stores: the kitten's growth and the gnome ball's progress the session's attributes hold, 0 for
 * one never set (Player.java:2754-2760), and the completed quests' points. Runs only with {@code -Dfastrsc.dataRoot}.
 */
class LogoutAttributesTest {

    @Test
    void the_kitten_and_gnome_ball_attributes_are_saved_at_logout(@TempDir Path dir) throws Exception {
        CharacterRow row = afterSession(dir, "kitty", p -> {
            p.attributes.put("kitten_events", 7);
            p.attributes.put("kitten_hunger", 3);
            p.attributes.put("gnomeball_goals", 2);
        });
        Map<String, Object> cache = row.cache();
        assertEquals(7, cache.get("kitten_events"));
        assertEquals(3, cache.get("kitten_hunger"));
        assertEquals(0, cache.get("kitten_loneliness"), "never set");
        assertEquals(2, cache.get("gnomeball_goals"));
        assertEquals(0, cache.get("gnomeball_npc"), "never set");
    }

    /**
     * A save stores the points the completed quests give and sets them on the player, whatever was added in play
     * (GameDatabase.java:817, Player.java:1401-1410): Black Knights' Fortress, quest 0, gives 3.
     */
    @Test
    void a_save_stores_the_completed_quests_points(@TempDir Path dir) throws Exception {
        CharacterRow row = afterSession(dir, "quester", p -> {
            p.setQuestStage(0, -1);
            p.questPoints = 40;
        });
        assertEquals(3, row.questPoints());
    }

    /**
     * A delayed ignore still waiting at the logout goes with the logout's save, its name, time and adds in the row's cache,
     * while the player's own cache is never changed by it: a deliberate deviation (design §2, D-delayed-ignore-expires).
     */
    @Test
    void a_delayed_ignore_waiting_at_the_logout_goes_with_its_save(@TempDir Path dir) throws Exception {
        long hash = fastrsc.server.login.Logins.usernameToHash("pest");
        long[] expires = {0};
        CharacterRow row = afterSession(dir, "ignorer", true, (server, p) -> {
            long now = server.world().wallTime();
            fastrsc.server.player.FriendsForTest.handle(server.friendsForTest(), p,
                    fastrsc.server.protocol.Inbound.Op.SOCIAL_ADD_DELAYED_IGNORE, "pest");
            expires[0] = now + 150_000;
            assertEquals(false, p.cache.containsKey("delayed_ignores"), "online, nothing in the player's cache");
        });
        String kept = (String) row.cache().get("delayed_ignores");
        String[] f = kept.split(":");
        assertEquals(hash, Long.parseLong(f[0]));
        assertEquals(1, Integer.parseInt(f[2]), "one add");
        long at = Long.parseLong(f[1]);
        assertEquals(true, at >= expires[0] && at <= expires[0] + 5_000, "150 s on from the add, " + at + " against " + expires[0]);
        assertEquals(true, row.ignores().stream().anyMatch(i -> i.hash() == hash), "still ignored");
    }

    /**
     * A delayed ignore still waiting at a stop goes with the stop's save as with a logout's, so it comes off after a
     * restart: a deliberate deviation (design §2, D-delayed-ignore-expires).
     */
    @Test
    void a_delayed_ignore_waiting_at_a_stop_goes_with_its_save(@TempDir Path dir) throws Exception {
        long hash = fastrsc.server.login.Logins.usernameToHash("pest");
        CharacterRow row = afterSession(dir, "stopped", false, (server, p) -> {
            fastrsc.server.player.FriendsForTest.handle(server.friendsForTest(), p,
                    fastrsc.server.protocol.Inbound.Op.SOCIAL_ADD_DELAYED_IGNORE, "pest");
            assertEquals(false, p.cache.containsKey("delayed_ignores"), "online, nothing in the player's cache");
        });
        String kept = (String) row.cache().get("delayed_ignores");
        assertEquals(hash, Long.parseLong(kept.split(":")[0]));
        assertEquals(1, Integer.parseInt(kept.split(":")[2]), "one add");
        assertEquals(true, row.ignores().stream().anyMatch(i -> i.hash() == hash), "still ignored");
    }

    /** A session with nothing waiting saves no delayed ignores. */
    @Test
    void a_session_with_no_delayed_ignore_saves_none(@TempDir Path dir) throws Exception {
        CharacterRow row = afterSession(dir, "plain", p -> {});
        assertEquals(false, row.cache().containsKey("delayed_ignores"));
    }

    /** The character's row once {@code name} has logged in, had {@code during} done on the game thread, and logged out. */
    private static CharacterRow afterSession(Path dir, String name, java.util.function.Consumer<Player> during) throws Exception {
        return afterSession(dir, name, true, (server, p) -> during.accept(p));
    }

    /** The character's row once the session ends, at its logout or, without {@code logout}, at the server's stop. */
    private static CharacterRow afterSession(Path dir, String name, boolean logout,
            java.util.function.BiConsumer<GameServer, Player> during) throws Exception {
        String root = System.getProperty("fastrsc.dataRoot");
        assumeTrue(root != null && Files.isDirectory(Path.of(root)), "needs -Dfastrsc.dataRoot");
        Path dataRoot = Path.of(root);
        String conf = "uranium.conf";
        ServerConfig config = ConfigParser.parse(ConfSettings.empty().read(dataRoot.resolve("connections.conf"))
                .read(dataRoot.resolve(conf)), dataRoot, conf);
        SkillTable skills = SkillTable.of(config);
        Database.Config database = TestPostgres.scratch("logout-" + name);
        String hash = BCrypt.hashpw(LiveLoadTest.PASSWORD, BCrypt.gensalt(10, Streams.seeded(1).stream("bcrypt-salt", 0)));
        try (OneWorld.Offline offline = OneWorld.offline(database)) {
            offline.store().create(new NewCharacter(name, hash, "127.0.0.1", "127.0.0.1", 10, 120, 648, 0, 1,
                    skills.minLevels().clone(), skills.newXp())).join();
        }
        Map<String, String> overrides = new TreeMap<>(Map.of("store_host", TestPostgres.host(), "store_database", TestPostgres.name(database),
                "server_port", "0", "server_name", "logout", "session_id_sender_timer", "0"));
        GameServer server = GameServer.boot(WorldHost.onItsOwn(), dataRoot, conf, overrides, dir.resolve("logs"));
        try (Socket s = new Socket("127.0.0.1", server.port())) {
            server.startLiveTicks();
            s.setSoTimeout(15_000);
            new DataInputStream(s.getInputStream()).readFully(new byte[4]);
            OutputStream out = s.getOutputStream();
            out.write(LiveLoadTest.loginFrame(name, RsaKeys.load(dataRoot)));
            out.flush();
            assertEquals(0x40, s.getInputStream().read() & 0x40);
            Player p = until(server, () -> server.online(name));
            on(server, () -> {
                during.accept(server, p);
                return null;
            });
            if (logout) {
                // A logout is refused for three seconds after the login (Player.java:831-834): ask once a second until closed.
                s.setSoTimeout(1_000);
                InputStream in = s.getInputStream();
                byte[] drain = new byte[4096];
                long deadline = System.nanoTime() + 20_000_000_000L;
                boolean closed = false;
                while (!closed && System.nanoTime() < deadline) {
                    out.write(LiveLoadTest.frame(102));
                    out.flush();
                    try {
                        while (in.read(drain) >= 0) {
                            // the world's packets until the close
                        }
                        closed = true;
                    } catch (SocketTimeoutException e) {
                        // still open: ask again
                    }
                }
                assertEquals(true, closed, "logged out");
                until(server, () -> server.online(name) == null ? Boolean.TRUE : null);
            }
        } finally {
            server.close();
        }
        try (OneWorld.Offline offline = OneWorld.offline(database)) {
            return offline.store().load(name).join().orElseThrow();
        }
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
