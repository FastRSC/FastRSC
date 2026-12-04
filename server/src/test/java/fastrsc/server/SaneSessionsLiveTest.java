package fastrsc.server;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertNull;
import static org.junit.jupiter.api.Assertions.assertTrue;

import fastrsc.server.event.GameEvent;
import fastrsc.server.model.GroundItem;
import fastrsc.server.model.player.Item;
import fastrsc.server.model.player.Player;
import java.io.ByteArrayOutputStream;
import java.io.DataOutputStream;
import java.io.IOException;
import java.net.Socket;
import java.nio.file.Path;
import java.util.Map;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

/**
 * A player leaves the world at its logout's pass, its final row taken as it leaves, and nothing of it runs, is seen or
 * changes after that, however long its final save's commit takes; its account is refused a login until that commit
 * (docs/item-integrity.md §15). A login whose connection closed before its join never joins. Live worlds over sockets
 * as the custom client, a commit held by a lock the test takes on the character's row; runs only with
 * {@code -Dfastrsc.dataRoot}.
 */
@SuppressWarnings("try")
class SaneSessionsLiveTest {

    static final int PICKAXE = 156;
    static final int HITS = 3;
    static final int WALK_TO_POINT = 187;
    static final int LOGOUT = 102;
    static final int GROUND_ITEM_TAKE = 247;
    static final int HEARTBEAT = 67;

    static byte[] shorts(int... values) throws IOException {
        ByteArrayOutputStream b = new ByteArrayOutputStream();
        DataOutputStream d = new DataOutputStream(b);
        for (int v : values) {
            d.writeShort(v);
        }
        return b.toByteArray();
    }

    static String character(String name) {
        return "(SELECT c.id FROM characters c JOIN accounts i ON i.id = c.account_id WHERE lower(i.username) = '" + name + "')";
    }

    /** The character's inventory set to {@code count} pickaxes, in the database, before it logs in. */
    static void storePickaxes(LiveWorld w, String name, int count) throws Exception {
        StringBuilder items = new StringBuilder();
        StringBuilder ones = new StringBuilder();
        StringBuilder no = new StringBuilder();
        for (int i = 0; i < count; i++) {
            items.append(i == 0 ? "" : ",").append(PICKAXE);
            ones.append(i == 0 ? "" : ",").append(1);
            no.append(i == 0 ? "" : ",").append("f");
        }
        w.exec("UPDATE characters SET inv_item = '{" + items + "}', inv_amount = '{" + ones + "}', inv_noted = '{" + no
                + "}', inv_worn = '{" + no + "}' WHERE id = " + character(name));
    }

    /** How many pickaxes the character is stored with: inventory, equipment and bank. */
    static long stored(LiveWorld w, String name) throws Exception {
        String c = character(name);
        return w.one("SELECT (SELECT coalesce(sum(u.a), 0) FROM characters c, unnest(c.inv_item, c.inv_amount) u (i, a) WHERE u.i = "
                + PICKAXE + " AND c.id = " + c + ") + (SELECT coalesce(sum(u.a), 0) FROM characters c, unnest(c.eq_item, c.eq_amount) u (i, a)"
                + " WHERE u.i = " + PICKAXE + " AND c.id = " + c + ") + (SELECT coalesce(sum(u.a), 0) FROM characters c JOIN character_banks b"
                + " ON b.character_id = c.id, unnest(b.item, b.amount) u (i, a) WHERE u.i = " + PICKAXE + " AND c.id = " + c + ")");
    }

    static long carried(Player p) {
        long n = 0;
        for (Item i : p.inventory) {
            n += i.id == PICKAXE ? i.amount : 0;
        }
        return n;
    }

    static long ground(LiveWorld w, int x, int y) throws Exception {
        return w.call(() -> {
            long n = 0;
            for (GroundItem g : w.server.world().ground.at(x, y)) {
                n += !g.removed && g.id == PICKAXE ? g.amount : 0;
            }
            return n;
        });
    }

    /** The player object of that name in the world list, logged in or not; null once it has left. */
    static Player inWorld(LiveWorld w, String name) throws Exception {
        return w.call(() -> w.server.world().onlinePlayer.apply(fastrsc.server.login.Logins.usernameToHash(name)));
    }

    static boolean anyRunning(LiveWorld w, Player p) throws Exception {
        return w.call(() -> w.server.world().events.playerEvents(p).stream().anyMatch(GameEvent::running));
    }

    static void await(LiveWorld.Check check, String what, long ms) throws Exception {
        long deadline = System.nanoTime() + ms * 1_000_000L;
        while (!check.holds()) {
            assertTrue(System.nanoTime() < deadline, "timed out waiting: " + what);
            Thread.sleep(20);
        }
    }

    /** A heartbeat from each client every second until interrupted, so no one is timed out. */
    static Thread heartbeats(LiveWorld.Client... clients) {
        return Thread.ofVirtual().start(() -> {
            try {
                while (!Thread.currentThread().isInterrupted()) {
                    for (LiveWorld.Client c : clients) {
                        try {
                            if (!c.closed()) {
                                c.send(HEARTBEAT);
                            }
                        } catch (IOException e) {
                            // that one closed
                        }
                    }
                    Thread.sleep(1_000);
                }
            } catch (InterruptedException e) {
                // done
            }
        });
    }

    /** A login's answer byte, its connection then closed. */
    static int loginAnswer(LiveWorld w, String name) throws Exception {
        try (Socket s = w.connect()) {
            s.getOutputStream().write(w.loginFrame(name));
            s.getOutputStream().flush();
            return s.getInputStream().read();
        }
    }

    /** A login is refused for the first seconds after one, and in a fight: the logout asked until the world takes it. */
    static void logOut(LiveWorld w, LiveWorld.Client c, String name) throws Exception {
        for (int i = 0; i < 30 && w.call(() -> {
            Player p = w.server.world().onlinePlayer.apply(fastrsc.server.login.Logins.usernameToHash(name));
            return p != null && !p.logoutQueued;
        }); i++) {
            c.send(LOGOUT);
            w.ticks(2);
        }
    }

    /**
     * The exploit hunt's logout tick: a poisoned player logs out while its final save's commit is held. Its row is taken
     * and it leaves the world at the same pass, so the poison never runs again, nothing drops, and the pack stored is the
     * pack it left with, nowhere else.
     */
    static final class LogoutTick {
        @Test
        void a_player_whose_final_commit_is_held_is_out_of_the_world_and_nothing_is_stored_twice(@TempDir Path dir) throws Exception {
            try (LiveWorld w = LiveWorld.boot(dir, "uranium.conf", Map.of(), new LiveWorld.Character("leaver", 10, 121, 648),
                    new LiveWorld.Character("taker", 10, 122, 648))) {
                int given = 6;
                storePickaxes(w, "leaver", given);
                try (LiveWorld.Client leaver = w.logIn("leaver"); LiveWorld.Client taker = w.logIn("taker")) {
                    Thread beats = heartbeats(leaver, taker);
                    Player left = w.of("leaver", p -> {
                        p.level[HITS] = 99;
                        p.maxLevel[HITS] = 99;
                        p.poisonDamage = 100;
                        w.server.combatForTest().poison.start(p);
                        return p;
                    });
                    assertEquals(given, (long) w.of("leaver", SaneSessionsLiveTest::carried));
                    // canLogout's ten seconds since the last fight's timer, which the login sets.
                    w.ticks(20);
                    try (java.sql.Connection lock = w.sql()) {
                        lock.setAutoCommit(false);
                        try (java.sql.Statement st = lock.createStatement()) {
                            st.execute("SELECT 1 FROM characters WHERE id = " + character("leaver") + " FOR UPDATE");
                        }
                        logOut(w, leaver, "leaver");
                        await(() -> inWorld(w, "leaver") == null, "the leaver out of the world list", 10_000);
                        assertTrue(w.call(() -> left.departing && left.removed && !left.loggedIn), "departing");
                        assertFalse(anyRunning(w, left), "none of its events runs");
                        // Low hits: had the poison run on, its next hit would kill and drop the pack (Death.java:72).
                        w.call(() -> {
                            left.level[HITS] = 1;
                            return null;
                        });
                        assertEquals(4, loginAnswer(w, "leaver"), "its account still logged in: refused 4");
                        w.ticks(30);
                        assertEquals(0, ground(w, 121, 648), "no pile");
                        assertNull(inWorld(w, "leaver"), "still out");
                        assertTrue(w.call(() -> left.departing), "its final save still held");
                        taker.send(WALK_TO_POINT, shorts(121, 648));
                        w.ticks(3);
                        taker.send(GROUND_ITEM_TAKE, shorts(121, 648, PICKAXE));
                        w.ticks(3);
                        assertEquals(0L, (long) w.of("taker", SaneSessionsLiveTest::carried), "nothing to take");
                        lock.commit();
                    }
                    await(() -> !w.call(() -> left.departing), "the leaver's final save answered", 20_000);
                    logOut(w, taker, "taker");
                    await(() -> inWorld(w, "taker") == null, "the taker gone", 20_000);
                    beats.interrupt();
                }
                await(() -> w.one("SELECT count(*) FROM game_sessions WHERE world IS NOT NULL") == 0, "every session released", 20_000);
                long l = stored(w, "leaver");
                long t = stored(w, "taker");
                assertEquals(given, l, "the leaver stored with the pack it left with");
                assertEquals(0, t, "the taker with none");
            }
        }
    }

    /**
     * What a departing player left on the ground, taken by another after it left: the taker's saves wait for the giver's
     * final row, so the take is stored no sooner than the giver's row without it, and never on both sides at once.
     */
    static final class TakenFromDeparting {
        @Test
        void a_take_from_a_departing_player_is_stored_after_its_final_row(@TempDir Path dir) throws Exception {
            try (LiveWorld w = LiveWorld.boot(dir, "uranium.conf", Map.of(), new LiveWorld.Character("giver", 10, 121, 648),
                    new LiveWorld.Character("taker", 10, 122, 648))) {
                int given = 3;
                storePickaxes(w, "giver", given);
                try (LiveWorld.Client giver = w.logIn("giver"); LiveWorld.Client taker = w.logIn("taker")) {
                    Thread beats = heartbeats(giver, taker);
                    Player gone = w.of("giver", p -> p);
                    w.ticks(20);
                    try (java.sql.Connection lock = w.sql()) {
                        lock.setAutoCommit(false);
                        try (java.sql.Statement st = lock.createStatement()) {
                            st.execute("SELECT 1 FROM characters WHERE id = " + character("giver") + " FOR UPDATE");
                        }
                        // The pack to the ground as a death with no killer leaves it, to anyone, the giver its source.
                        w.call(() -> {
                            var world = w.server.world();
                            while (carried(gone) > 0) {
                                Item it = gone.inventory.stream().filter(i -> i.id == PICKAXE).findFirst().orElseThrow();
                                gone.inventory.remove(it);
                                world.left(world.dropItem(PICKAXE, 1, false, null, gone.x, gone.y, false, 300), gone, "drop");
                            }
                            return null;
                        });
                        logOut(w, giver, "giver");
                        await(() -> inWorld(w, "giver") == null, "the giver out of the world", 10_000);
                        assertTrue(w.call(() -> gone.departing), "its final commit held");
                        taker.send(WALK_TO_POINT, shorts(121, 648));
                        w.ticks(3);
                        for (int i = 0; i < given; i++) {
                            taker.send(GROUND_ITEM_TAKE, shorts(121, 648, PICKAXE));
                            w.ticks(2);
                        }
                        await(() -> w.of("taker", SaneSessionsLiveTest::carried) == given, "the taker holds the pack", 10_000);
                        Player took = w.of("taker", p -> p);
                        logOut(w, taker, "taker");
                        await(() -> inWorld(w, "taker") == null, "the taker out of the world", 10_000);
                        w.ticks(5);
                        assertTrue(w.call(() -> took.departing && w.server.loginsForTest().departingUnasked().contains(took)),
                                "the taker's final waits for the giver's, not asked of the store");
                        assertEquals(0, stored(w, "taker"), "the take not stored before the giver's final row");
                        assertEquals(given, stored(w, "giver") + stored(w, "taker"), "stored once while the commit is held");
                        assertEquals(4, loginAnswer(w, "taker"), "the taker's account still logged in: refused 4");
                        lock.commit();
                        await(() -> !w.call(() -> took.departing), "the taker's final answered", 20_000);
                    }
                    beats.interrupt();
                }
                await(() -> w.one("SELECT count(*) FROM game_sessions WHERE world IS NOT NULL") == 0, "every session released", 20_000);
                assertEquals(0, stored(w, "giver"), "the giver stored without the pack");
                assertEquals(given, stored(w, "taker"), "the taker with it");
            }
        }
    }

    /**
     * A login answered as a success whose client closes before its join: it never joins, nothing of it is seen, and its
     * claim is let go, so the account logs in again at once. Upstream joins it with no connection, a ghost until the
     * client activity time-out 30 s on; a deliberate deviation (design §2, D-closed-before-join).
     */
    static final class ClosedBeforeJoin {
        @Test
        void a_login_closed_before_its_join_leaves_no_ghost(@TempDir Path dir) throws Exception {
            try (LiveWorld w = LiveWorld.boot(dir, "uranium.conf", Map.of(), new LiveWorld.Character("watcher", 10, 121, 648),
                    new LiveWorld.Character("ghost", 10, 122, 648)); LiveWorld.Client watcher = w.logIn("watcher")) {
                Thread beats = heartbeats(watcher);
                int answer = loginAnswer(w, "ghost");
                assertTrue((answer & 0x40) != 0, "answered as a success: " + answer);
                w.ticks(3);
                assertNull(inWorld(w, "ghost"), "no ghost in the world:\n" + w.log());
                await(() -> w.one("SELECT count(*) FROM game_sessions s JOIN accounts a ON a.id = s.account_id"
                        + " WHERE lower(a.username) = 'ghost' AND s.world IS NOT NULL") == 0, "its claim let go", 20_000);
                try (LiveWorld.Client again = w.logIn("ghost")) {
                    assertTrue(inWorld(w, "ghost") != null, "it logs in again at once");
                }
                beats.interrupt();
            }
        }
    }
}
