package fastrsc.backbone.engine;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertNull;
import static org.junit.jupiter.api.Assertions.assertTrue;

import fastrsc.backbone.Pg;
import fastrsc.backbone.Worlds;
import fastrsc.server.GameServer;
import fastrsc.server.WorldAccess;
import fastrsc.server.event.GameEvent;
import fastrsc.server.login.Logins;
import fastrsc.server.login.RsaKeys;
import fastrsc.server.model.GroundItem;
import fastrsc.server.model.player.Item;
import fastrsc.server.model.player.Player;
import java.nio.file.Path;
import java.sql.Connection;
import java.sql.Statement;
import java.time.Duration;
import java.util.concurrent.CompletableFuture;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

/**
 * A hop while the old world's final save is held at its commit: the old world took the row and put the player out of
 * its world at the logout's pass, so it runs, drops and shows nothing of it while the new world refuses the hop; once
 * the commit lands, the new world claims the session and reads that row, and the pack is held once, on the new world.
 * Two Uranium worlds of one realm in one JVM, live; runs only with {@code -Dfastrsc.dataRoot}.
 */
class HopDuringFinalSaveTest {

    private static final int PICKAXE = 156;
    private static final int GIVEN = 6;

    @Test
    void a_hop_waits_for_the_final_commit_and_the_old_world_holds_nothing_of_the_player_meanwhile(@TempDir Path logs) throws Exception {
        Path root = Deployed.dataRoot();
        String url = Pg.fresh();
        Deployed.accounts(url, root, "Alice");
        String alice = "(SELECT c.id FROM characters c JOIN accounts a ON a.id = c.account_id WHERE a.username = 'Alice')";
        Pg.exec(url, "UPDATE characters SET inv_item = '{156,156,156,156,156,156}', inv_amount = '{1,1,1,1,1,1}',"
                + " inv_noted = '{f,f,f,f,f,f}', inv_worn = '{f,f,f,f,f,f}' WHERE id = " + alice);
        RsaKeys keys = RsaKeys.load(root);
        long hash = Logins.usernameToHash("alice");
        try (Worlds worlds = Worlds.boot(Deployed.config(url, root, logs, 1, 2))) {
            GameServer one = worlds.worlds().get(0).server();
            GameServer two = worlds.worlds().get(1).server();
            int portTwo = two.port();
            Client first = login(one.port(), keys);
            Player left = one.call(() -> WorldAccess.world(one).onlinePlayer.apply(hash), 10_000);
            assertEquals(GIVEN, (long) one.call(() -> count(left), 10_000), "the pack loaded");
            Client hopped;
            try (Connection lock = new org.postgresql.Driver().connect(url, props())) {
                lock.setAutoCommit(false);
                try (Statement st = lock.createStatement()) {
                    st.execute("SELECT 1 FROM characters WHERE id = " + alice + " FOR UPDATE");
                }
                CompletableFuture<Boolean> out = CompletableFuture.supplyAsync(() -> {
                    try {
                        return first.logOut(Duration.ofSeconds(30));
                    } catch (Exception e) {
                        return false;
                    }
                }, Thread::startVirtualThread);
                long deadline = System.nanoTime() + Duration.ofSeconds(30).toNanos();
                while (one.call(() -> WorldAccess.world(one).onlinePlayer.apply(hash), 10_000) != null) {
                    assertTrue(System.nanoTime() < deadline, "Alice out of world 1's list");
                    Thread.sleep(50);
                }
                assertTrue(out.join(), "Alice logs out of world 1");
                assertTrue(one.call(() -> left.departing && left.removed, 10_000), "departing, its final commit held");
                assertFalse(one.call(() -> WorldAccess.world(one).events.playerEvents(left).stream().anyMatch(GameEvent::running), 10_000),
                        "none of its events runs on world 1");
                for (int i = 0; i < 3; i++) {
                    try (Client c = Client.connect(portTwo, "Alice")) {
                        c.sendLogin(Deployed.PASSWORD, keys);
                        assertEquals(Client.ACCOUNT_LOGGEDIN, c.answer(), "the hop refused while world 1's final save is held");
                    }
                    Thread.sleep(500);
                }
                assertEquals(0, ground(one, left), "nothing of hers on world 1's ground");
                lock.commit();
                hopped = hop(portTwo, keys);
            }
            try (Client inTwo = hopped) {
                assertNull(one.call(() -> WorldAccess.world(one).onlinePlayer.apply(hash), 10_000), "not on world 1");
                assertFalse(one.call(() -> left.departing, 10_000), "world 1's final save answered before the claim");
                long deadline = System.nanoTime() + Duration.ofSeconds(10).toNanos();
                Player now;
                while ((now = two.call(() -> WorldAccess.world(two).onlinePlayer.apply(hash), 10_000)) == null) {
                    assertTrue(System.nanoTime() < deadline, "Alice on world 2");
                    Thread.sleep(50);
                }
                Player onTwo = now;
                assertEquals(GIVEN, (long) two.call(() -> count(onTwo), 10_000), "the pack on world 2, as world 1 stored it");
                assertEquals(0, ground(one, left), "nothing of hers on world 1's ground");
                assertTrue(inTwo.logOut(Duration.ofSeconds(20)), "Alice logs out of world 2");
            }
        }
        assertEquals(0, Pg.one(url, "SELECT count(*) FROM game_sessions WHERE world IS NOT NULL"), "every session released");
        assertEquals(GIVEN, Pg.one(url, "SELECT coalesce(sum(u.a), 0) FROM characters c, unnest(c.inv_item, c.inv_amount) u (i, a)"
                + " WHERE u.i = " + PICKAXE), "stored once");
    }

    private static long count(Player p) {
        long n = 0;
        for (Item i : p.inventory) {
            n += i.id == PICKAXE ? i.amount : 0;
        }
        return n;
    }

    private static long ground(GameServer s, Player at) throws Exception {
        return s.call(() -> {
            long n = 0;
            for (GroundItem g : WorldAccess.world(s).ground.at(at.x, at.y)) {
                n += !g.removed && g.id == PICKAXE ? g.amount : 0;
            }
            return n;
        }, 10_000);
    }

    private static Client login(int port, RsaKeys keys) throws Exception {
        Client c = Client.connect(port, "Alice");
        c.sendLogin(Deployed.PASSWORD, keys);
        int answer = c.answer();
        assertEquals(0x40, answer & 0x40, "Alice's login: " + answer);
        assertTrue(c.await(f -> true, Duration.ofSeconds(10)) != null, "entered");
        return c;
    }

    private static Client hop(int port, RsaKeys keys) throws Exception {
        long start = System.nanoTime();
        while (true) {
            Client c = Client.connect(port, "Alice");
            c.sendLogin(Deployed.PASSWORD, keys);
            int answer = c.answer();
            if ((answer & 0x40) != 0) {
                assertTrue(c.await(f -> true, Duration.ofSeconds(10)) != null, "entered world 2");
                return c;
            }
            assertEquals(Client.ACCOUNT_LOGGEDIN, answer, "a hop waits for the final save");
            c.close();
            assertTrue(System.nanoTime() - start < Duration.ofSeconds(30).toNanos(), "the hop never got in");
            Thread.sleep(100);
        }
    }

    private static java.util.Properties props() {
        java.util.Properties p = new java.util.Properties();
        p.setProperty("user", "postgres");
        return p;
    }
}
