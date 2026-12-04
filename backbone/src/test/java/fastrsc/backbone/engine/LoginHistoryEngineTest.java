package fastrsc.backbone.engine;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertTrue;

import fastrsc.backbone.Pg;
import fastrsc.backbone.Worlds;
import fastrsc.backbone.admin.AccountsCli;
import fastrsc.server.login.RsaKeys;
import java.io.ByteArrayOutputStream;
import java.io.PrintStream;
import java.io.Writer;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.time.Duration;
import java.util.function.BooleanSupplier;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

/**
 * The login history as a running world writes it (V6__login_history.sql): a session a row from the join to its end,
 * how it ended taken from where the world decides the logout (the logout button, a connection lost, a ban, another
 * world's claim, a client gone silent, a staff kick, the world's stop), the client's and the connection's facts, the
 * character's figures at both ends; the refused logins beside them; and a world killed with a session open, whose row
 * the next boot closes as {@code server_stop}. Runs only with {@code -Dfastrsc.dataRoot}; the kill needs the jar of {@code :backbone:fatJar}.
 */
class LoginHistoryEngineTest {

    private static final Duration WAIT = Duration.ofSeconds(20);

    private static void until(BooleanSupplier holds, String what) throws InterruptedException {
        long deadline = System.nanoTime() + WAIT.toNanos();
        while (!holds.getAsBoolean()) {
            assertTrue(System.nanoTime() < deadline, "timed out waiting: " + what);
            Thread.sleep(100);
        }
    }

    private static String account(String name) {
        return "(SELECT id FROM accounts WHERE lower(username) = '" + name + "')";
    }

    private static long sessions(String url, String name, String and) {
        return Pg.one(url, "SELECT count(*) FROM game_session_log WHERE account_id = " + account(name) + and);
    }

    /** The account's one session's {@code columns}, '|'-joined (concat_ws, which leaves nulls out). */
    private static String session(String url, String name, String columns) {
        return Pg.text(url, "SELECT concat_ws('|', " + columns + ") FROM game_session_log WHERE account_id = " + account(name));
    }

    private static void ended(String url, String name) throws InterruptedException {
        until(() -> sessions(url, name, " AND logout_ms IS NOT NULL") == 1, name + "'s session closed");
    }

    private static int cli(Path config, String... args) throws Exception {
        String[] all = new String[args.length + 1];
        all[0] = config.toString();
        System.arraycopy(args, 0, all, 1, args.length);
        ByteArrayOutputStream sink = new ByteArrayOutputStream();
        return AccountsCli.run(all, new PrintStream(sink, true, StandardCharsets.UTF_8), new PrintStream(sink, true, StandardCharsets.UTF_8));
    }

    private static Client in(int port, String name, RsaKeys keys, long uid) throws Exception {
        Client c = Client.connect(port, name);
        c.write(Client.loginFrame(name, Deployed.PASSWORD, keys, uid));
        assertEquals(0x40, c.answer() & 0x40, name + " logged in");
        assertTrue(c.await(f -> true, Duration.ofSeconds(10)) != null, name + " entered");
        return c;
    }

    private static int refused(int port, String name, String password, RsaKeys keys) throws Exception {
        try (Client c = Client.connect(port, name)) {
            c.write(Client.loginFrame(name, password, keys));
            return c.answer();
        }
    }

    @Test
    void each_end_is_recorded_where_the_world_decides_it(@TempDir Path dir) throws Exception {
        Path root = Deployed.dataRoot();
        String url = Pg.fresh();
        RsaKeys keys = RsaKeys.load(root);
        Deployed.accounts(url, root, "alice", "bob", "carol", "dave", "erin", "frank");
        Path config = dir.resolve("tools.properties");
        try (Writer w = Files.newBufferedWriter(config)) {
            Deployed.properties(url, root, dir, 1).store(w, "the deployment the tools change");
        }
        fastrsc.backbone.DeploymentConfig deployment = Deployed.config(url, root, dir, 1);
        // An autosave every 2 s, so a session another world took is found lost at the next one.
        deployment.worlds().getFirst().overrides().put("auto_save", "2000");
        try (Worlds worlds = Worlds.boot(deployment)) {
            int port = worlds.worlds().getFirst().server().port();
            long instance = worlds.worlds().getFirst().node().instance();
            // frank sends nothing from his login on: the world times him out after 30 s, the others' turns meanwhile.
            Client frank = in(port, "frank", keys, 0);
            long frankIn = System.nanoTime();

            try (Client alice = in(port, "alice", keys, 0x1234_5678_9abcL)) {
                until(() -> sessions(url, "alice", "") == 1, "alice's session opened");
                assertEquals("127.0.0.1|f|custom|10010|f|20015998343868|test|f|120|648", session(url, "alice", "net, websocket,"
                        + " client_family, client_version, android, client_uid, client_hash, reconnect, login_x, login_y"));
                assertEquals(instance + "|1|1", session(url, "alice", "instance, world, (response & 64) / 64"));
                assertTrue(alice.logOut(WAIT), "alice logged out");
            }
            ended(url, "alice");
            assertEquals("logout|f|t|t|t", session(url, "alice", "logout_reason, logout_estimated, logout_ms >= login_ms,"
                    + " logout_total = login_total AND logout_total > 0, logout_played_ms IS NOT NULL AND logout_coins IS NOT NULL"));

            Client bob = in(port, "bob", keys, 0);
            until(() -> sessions(url, "bob", "") == 1, "bob's session opened");
            bob.close();
            ended(url, "bob");
            assertEquals("connection_lost", session(url, "bob", "logout_reason"));

            try (Client carol = in(port, "carol", keys, 0)) {
                assertEquals(0, cli(config, "ban", "carol", "60"));
                until(carol::ended, "the ban logs carol out");
            }
            ended(url, "carol");
            assertEquals("banned", session(url, "carol", "logout_reason"));

            try (Client dave = in(port, "dave", keys, 0)) {
                // Another world's claim: the session's epoch and the character's holder moved on together (docs/schema.md §2.3).
                Pg.exec(url, "WITH s AS (UPDATE game_sessions SET epoch = epoch + 1 WHERE account_id = " + account("dave")
                        + " RETURNING account_id, epoch) UPDATE characters c SET holder = s.epoch FROM s WHERE c.account_id = s.account_id");
                assertTrue(dave.await(f -> f.opcode() == Client.LOGGED_OUT, WAIT) != null, "the next autosave lets dave go");
            }
            ended(url, "dave");
            assertEquals("session_lost|t", session(url, "dave", "logout_reason, logout_x IS NOT NULL AND logout_coins IS NULL"),
                    "no final save: the tile and the levels alone");

            assertEquals(3, refused(port, "alice", "wrong", keys));
            assertEquals(3, refused(port, "nosuch", Deployed.PASSWORD, keys));
            try (Client erin = in(port, "erin", keys, 0)) {
                assertTrue(!erin.ended());
                assertEquals(Client.ACCOUNT_LOGGEDIN, refused(port, "erin", Deployed.PASSWORD, keys));
                until(() -> Pg.one(url, "SELECT count(*) FROM login_refusals") == 3, "the refusals written");
                assertEquals("invalid_credentials|3|" + Pg.one(url, "SELECT " + account("alice")) + "|127.0.0.1|custom",
                        Pg.text(url, "SELECT concat_ws('|', refusal, response, account_id, ip, client_family) FROM login_refusals"
                                + " WHERE name = 'alice'"));
                assertEquals("invalid_credentials|t", Pg.text(url, "SELECT concat_ws('|', refusal, account_id IS NULL) FROM login_refusals"
                        + " WHERE name = 'nosuch'"));
                assertEquals("already_logged_in", Pg.text(url, "SELECT refusal::text FROM login_refusals WHERE name = 'erin'"));
                until(() -> sessions(url, "erin", "") == 1, "erin's session opened");
            }
            // Not awaited on frank's connection, whose wait sends heartbeats.
            while (sessions(url, "frank", " AND logout_ms IS NOT NULL") == 0) {
                assertTrue(System.nanoTime() - frankIn < Duration.ofSeconds(50).toNanos(), "frank, silent, timed out");
                Thread.sleep(200);
            }
            frank.close();
            assertEquals("client_timeout", session(url, "frank", "logout_reason"));
        }
        // erin's close: her connection's end and the stop race; whichever the world decided, the world closed the row.
        assertEquals(1L, sessions(url, "erin", " AND logout_ms IS NOT NULL AND NOT logout_estimated"));
        assertEquals(0L, Pg.one(url, "SELECT count(*) FROM game_session_log WHERE logout_ms IS NULL"), "nothing left open");
        assertEquals(1L, Pg.one(url, "SELECT count(DISTINCT instance) FROM game_session_log"));
    }

    @Test
    void the_stop_closes_every_session_open(@TempDir Path dir) throws Exception {
        Path root = Deployed.dataRoot();
        String url = Pg.fresh();
        RsaKeys keys = RsaKeys.load(root);
        Deployed.accounts(url, root, "erin");
        Client erin;
        try (Worlds worlds = Worlds.boot(Deployed.config(url, root, dir, 1))) {
            erin = in(worlds.worlds().getFirst().server().port(), "erin", keys, 0);
            until(() -> sessions(url, "erin", "") == 1, "erin's session opened");
        }
        erin.close();
        assertEquals("server_stop|f|t", session(url, "erin", "logout_reason, logout_estimated, logout_x IS NOT NULL"));
    }

    @Test
    void a_session_a_killed_world_left_open_is_closed_at_its_next_boot(@TempDir Path dir) throws Exception {
        try (KilledWorld w = KilledWorld.with(dir, "crashy", "boss", "kicked")) {
            w.give("crashy", KilledWorld.COINS, 500).group("boss", 3);
            w.boot();
            Client boss = w.logIn("boss");
            w.logIn("kicked");
            w.command(boss, "kick kicked");
            w.until(() -> sessions(w.url, "kicked", " AND logout_ms IS NOT NULL") == 1, "the kicked session closed");
            assertEquals("kicked|You have been kicked by boss", session(w.url, "kicked", "logout_reason, logout_detail"));
            w.logIn("crashy");
            long first = Pg.one(w.url, "SELECT instance FROM worlds WHERE number = 1");
            w.until(() -> sessions(w.url, "crashy", "") == 1, "the session opened");
            assertEquals("500", session(w.url, "crashy", "login_coins"));
            w.kill();
            assertEquals(1L, sessions(w.url, "crashy", " AND logout_ms IS NULL"), "left open by the kill");
            assertEquals(1L, sessions(w.url, "boss", " AND logout_ms IS NULL"));
            w.boot();
            assertEquals("server_stop|t|t", session(w.url, "crashy", "logout_reason, logout_estimated, logout_ms >= login_ms"),
                    "closed as the next boot reaped the killed instance");
            assertEquals("server_stop|t", session(w.url, "boss", "logout_reason, logout_estimated"));
            Client again = w.logIn("crashy");
            w.until(() -> sessions(w.url, "crashy", "") == 2, "the next session opened");
            w.logOut(again, "crashy");
            w.until(() -> sessions(w.url, "crashy", " AND logout_reason = 'logout' AND instance <> " + first) == 1, "the next one ended");
        }
    }
}
