package fastrsc.backbone.engine;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertNotNull;
import static org.junit.jupiter.api.Assertions.assertTrue;

import fastrsc.backbone.Database;
import fastrsc.backbone.DeploymentConfig;
import fastrsc.backbone.Fixtures;
import fastrsc.backbone.Pg;
import fastrsc.backbone.RestartablePostgres;
import fastrsc.backbone.Worlds;
import fastrsc.server.login.RsaKeys;
import java.nio.file.Files;
import java.nio.file.Path;
import java.time.Duration;
import java.util.ArrayList;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.function.BooleanSupplier;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

/**
 * Two Uranium worlds of one JVM on a Postgres that is stopped for three expiries while players are online and then
 * started again (docs/backbone.md, Outages): no world is fenced or reaped, the players stay online and play, the saves
 * the outage met (an autosave, a logout's final save) are written once it is back, the logout's session freed with it,
 * and the bus carries a private message across the worlds after. Runs only with {@code -Dfastrsc.dataRoot}, with
 * {@code -Pfastrsc.testHeap=1g} for two worlds in one JVM.
 */
class OutageEngineTest {

    private static final Duration EXPIRY = Duration.ofSeconds(4);

    private static void await(BooleanSupplier done, Duration within, String what) throws InterruptedException {
        long deadline = System.nanoTime() + within.toNanos();
        while (!done.getAsBoolean()) {
            if (System.nanoTime() > deadline) {
                throw new AssertionError("not within " + within + ": " + what);
            }
            Thread.sleep(100);
        }
    }

    private static long one(String url, String sql) {
        try {
            return Pg.one(url, sql);
        } catch (IllegalStateException e) {
            return Long.MIN_VALUE;
        }
    }

    private static String of(String name) {
        return " FROM characters c JOIN accounts i ON i.id = c.account_id WHERE i.username = '" + name + "'";
    }

    private static Client login(int port, String name, RsaKeys keys) throws Exception {
        Client c = Client.connect(port, name);
        c.sendLogin(Deployed.PASSWORD, keys);
        assertEquals(0x40, c.answer() & 0x40, name + "'s login");
        assertNotNull(c.await(f -> true, Duration.ofSeconds(10)), name + " entered the world");
        return c;
    }

    /** Keeps every client's connection alive for {@code d}, each heartbeating once a second. */
    private static void play(Duration d, Client... clients) throws Exception {
        long end = System.nanoTime() + d.toNanos();
        while (System.nanoTime() < end) {
            for (Client c : clients) {
                c.await(f -> false, Duration.ofMillis(200));
            }
        }
    }

    @Test
    void two_worlds_ride_out_postgres_stopped_and_started_with_players_online(@TempDir Path dir) throws Exception {
        Path root = Deployed.dataRoot();
        try (RestartablePostgres pg = new RestartablePostgres(dir.resolve("pg"))) {
            String url = pg.fresh("outage");
            Deployed.accounts(url, root, "stayer", "leaver", "other");
            RsaKeys keys = RsaKeys.load(root);
            Path logs = Files.createDirectories(dir.resolve("logs"));
            List<DeploymentConfig.World> worlds = new ArrayList<>();
            for (int n : new int[] {1, 2}) {
                DeploymentConfig.World w = Deployed.world(n, root, logs);
                Map<String, String> o = new LinkedHashMap<>(w.overrides());
                o.put("auto_save", "2000");
                worlds.add(new DeploymentConfig.World(n, w.name(), w.realm(), w.dataRoot(), w.conf(), o, false, w.storeLanes(), logs, w.lazyAutosaves()));
            }
            DeploymentConfig config = new DeploymentConfig(Database.Config.of(url, "postgres", null, "fastrsc").withPool(8)
                    .withTimeouts(Duration.ofSeconds(1), Duration.ofSeconds(5)), false, EXPIRY, Duration.ofSeconds(1),
                    Duration.ofMinutes(10), java.util.OptionalInt.empty(), List.of(Fixtures.RADIUM, Fixtures.KIMCHI), worlds, Map.of(), "off");
            try (Worlds booted = Worlds.boot(config)) {
                int one = booted.worlds().get(0).server().port();
                int two = booted.worlds().get(1).server().port();
                try (Client other = login(two, "other", keys); Client stayer = login(one, "stayer", keys);
                        Client leaver = login(one, "leaver", keys)) {
                    play(Duration.ofSeconds(4), other, stayer, leaver);
                    stayer.addFriend("other");
                    assertNotNull(stayer.await(f -> f.opcode() == Client.FRIEND_UPDATE && Client.FriendUpdate.of(f).name().equals("other")
                            && Client.FriendUpdate.of(f).status() == 4, Duration.ofSeconds(10)), "other online on world Two");

                    pg.stop();
                    long stopped = System.nanoTime();
                    // In the outage: the stayer walks two tiles east, the leaver one, and the leaver logs out, which closes
                    // its connection at once while its final save waits for the database.
                    stayer.send(187, (byte) 0, (byte) 122, (byte) 2, (byte) 136);
                    leaver.send(187, (byte) 0, (byte) 121, (byte) 2, (byte) 136);
                    play(Duration.ofSeconds(4), other, stayer, leaver);
                    assertTrue(leaver.logOut(Duration.ofSeconds(20)), "the leaver is logged out in the outage");
                    play(Duration.ofSeconds(3 * EXPIRY.toSeconds()).minusNanos(System.nanoTime() - stopped), other, stayer);
                    assertFalse(stayer.ended(), "the stayer is online through the outage");
                    assertFalse(other.ended(), "so is the player on world Two");
                    pg.start();

                    // Back: the waiting saves are written, the logout's session freed with its save.
                    await(() -> one(url, "SELECT c.x" + of("leaver")) == 121, Duration.ofSeconds(30), "the leaver's final save");
                    await(() -> one(url, "SELECT count(*) FROM game_sessions s JOIN accounts i ON i.id = s.account_id"
                            + " WHERE i.username = 'leaver' AND s.world IS NULL") == 1, Duration.ofSeconds(10), "the leaver's session freed");
                    play(Duration.ofSeconds(3), other, stayer);
                    await(() -> one(url, "SELECT c.x" + of("stayer")) == 122, Duration.ofSeconds(20), "the stayer's autosave");
                    // Every world up, none fenced, past an expiry after the beats came back.
                    play(EXPIRY.plusSeconds(2), other, stayer);
                    assertEquals(2, Pg.one(url, "SELECT count(*) FROM worlds WHERE up AND number IN (1, 2)"));
                    for (Worlds.World w : booted.worlds()) {
                        assertFalse(w.node().fenced(), "world " + w.config().number() + " fenced");
                    }
                    assertEquals(2, Pg.one(url, "SELECT count(*) FROM game_sessions WHERE world IS NOT NULL"), "the two online hold theirs");
                    // The bus: a private message across the worlds.
                    stayer.privateMessage("other", "still here");
                    assertNotNull(stayer.await(f -> f.opcode() == Client.MESSAGE_SENT, Duration.ofSeconds(10)), "sent");
                    assertNotNull(other.await(f -> f.opcode() == Client.MESSAGE_RECEIVED, Duration.ofSeconds(15)), "world Two delivers it");
                    assertFalse(stayer.ended());
                    assertFalse(other.ended());
                }
            }
            String log = Files.readString(logs.resolve("one.log"));
            assertTrue(log.contains("the database is out of reach: saves wait for it"), log);
            assertTrue(log.contains("the database answers again"), log);
            assertFalse(log.contains("fenced"), log);
            assertFalse(Files.readString(logs.resolve("two.log")).contains("fenced"));
        }
    }
}
