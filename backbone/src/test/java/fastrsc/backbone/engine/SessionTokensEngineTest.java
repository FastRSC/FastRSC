package fastrsc.backbone.engine;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertThrows;
import static org.junit.jupiter.api.Assertions.assertTrue;

import fastrsc.backbone.Fixtures;
import fastrsc.backbone.Pg;
import fastrsc.backbone.Worlds;
import fastrsc.backbone.admin.Accounts;
import fastrsc.backbone.admin.Launchers;
import fastrsc.backbone.admin.Operator;
import fastrsc.backbone.admin.Users;
import fastrsc.backbone.store.SessionTokenRows;
import fastrsc.server.login.SessionTokens;
import fastrsc.server.login.RsaKeys;
import java.io.Writer;
import java.nio.file.Files;
import java.nio.file.Path;
import java.time.Duration;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

/**
 * The browser client's login tokens on a running world, over real sockets (docs/2026-11-27-users-and-accounts.md, Login
 * tokens): a token the website mints for a user's character logs it in in the password's place, with no game password set,
 * and again after its logout, as the client's reconnect does; another account, another realm, an expired or a revoked
 * token is a wrong password; a game password of a token's shape logs in as a password. A launcher's session token
 * (docs/launcher.md §4.1) logs in every character of its user until revoked, which kicks them. Runs only with {@code
 * -Dfastrsc.dataRoot}. A login token in the password's place is a deliberate deviation (design §2, D-login-token).
 */
class SessionTokensEngineTest {

    private static final long UNUSED_MS = 120_000;
    private static final long IDLE_MS = 900_000;

    private static int login(int port, String name, String password, RsaKeys keys) throws Exception {
        try (Client c = Client.connect(port, name)) {
            c.sendLogin(password, keys);
            int answer = c.answer();
            if ((answer & 0x40) != 0) {
                assertTrue(c.logOut(Duration.ofSeconds(20)), name + " logged out");
            }
            return answer;
        }
    }

    /** {@link #login}, tried again while the last session's release is still on its way. */
    private static int loginOnce(int port, String name, String password, RsaKeys keys) throws Exception {
        int answer = Client.ACCOUNT_LOGGEDIN;
        for (int tries = 0; tries < 50 && answer == Client.ACCOUNT_LOGGEDIN; tries++) {
            answer = login(port, name, password, keys);
            if (answer == Client.ACCOUNT_LOGGEDIN) {
                Thread.sleep(200);
            }
        }
        return answer;
    }

    /** A client logged in, tried again while the last session's release is still on its way. */
    private static Client loggedIn(int port, String name, String password, RsaKeys keys) throws Exception {
        for (int tries = 0; tries < 50; tries++) {
            Client c = Client.connect(port, name);
            c.sendLogin(password, keys);
            int answer = c.answer();
            if ((answer & 0x40) != 0) {
                return c;
            }
            c.close();
            assertEquals(Client.ACCOUNT_LOGGEDIN, answer, name + " logs in again, as the client's reconnect does");
            Thread.sleep(200);
        }
        throw new AssertionError(name + " still logged in");
    }

    private static long tokens(String url) {
        return Pg.one(url, "SELECT count(*) FROM session_tokens");
    }

    @Test
    void a_login_token_logs_in_its_character_where_it_was_minted_for_alone(@TempDir Path dir) throws Exception {
        Path root = Deployed.dataRoot();
        String url = Pg.fresh();
        RsaKeys keys = RsaKeys.load(root);
        Path config = dir.resolve("tools.properties");
        try (Writer w = Files.newBufferedWriter(config)) {
            Deployed.properties(url, root, dir, 1).store(w, "the deployment");
        }
        try (Worlds worlds = Worlds.boot(Deployed.config(url, root, dir, 1));
                Operator op = Operator.open(config, dir)) {
            int port = worlds.worlds().getFirst().server().port();
            Accounts accounts = op.accounts();
            Users users = accounts.users();
            Users.SignedIn in = users.signIn(new Users.Proved("discord", "123456789", "tester", "Tester", ""));
            users.createAccount(in.user(), "Tokie", "10.0.0.1");
            users.createAccount(in.user(), "Other", "10.0.0.1");
            Accounts.MapSession site = accounts.userLogin(in.user(), in.login(), "10.0.0.1", "", Accounts.MapPolicy.of(true));

            Users.SignedIn stranger = users.signIn(new Users.Proved("discord", "987654321", "stranger", "Stranger", ""));
            users.createAccount(stranger.user(), "Stranger", "10.0.0.2");
            assertEquals(Accounts.Refusal.NOT_FOUND, assertThrows(Accounts.Refused.class,
                    () -> users.playToken(in.user(), site.id(), "Stranger", 1, UNUSED_MS, IDLE_MS)).kind(), "another user's character");
            Pg.exec(url, "INSERT INTO worlds (number, realm, name, instance, up, heartbeat, booted_at) SELECT 2, id, 'Two', 0, false,"
                    + " now(), now() FROM realms WHERE name = '" + Fixtures.KIMCHI + "'");
            assertEquals(0, Pg.one(url, "SELECT count(*) FROM characters c JOIN realms r ON r.id = c.realm WHERE r.name = '"
                    + Fixtures.KIMCHI + "'"), "no world has made a character of that realm");
            assertEquals(Accounts.Refusal.NOT_FOUND, assertThrows(Accounts.Refused.class,
                    () -> users.playToken(in.user(), site.id(), "Tokie", 2, UNUSED_MS, IDLE_MS)).kind(),
                    "a world of a realm the account has no character in");
            assertEquals(Accounts.Refusal.NOT_FOUND, assertThrows(Accounts.Refused.class,
                    () -> users.playToken(in.user(), site.id(), "Tokie", 3, UNUSED_MS, IDLE_MS)).kind(), "a world the deployment has not");
            assertEquals(0, tokens(url));

            Users.PlayToken t = users.playToken(in.user(), site.id(), "tOKIE", 1, UNUSED_MS, IDLE_MS);
            assertEquals(1, Pg.one(url, "SELECT count(*) FROM session_tokens t JOIN accounts a ON a.id = t.account_id"
                    + " WHERE a.username = 'Tokie' AND t.realm = (SELECT realm FROM worlds WHERE number = 1)"), "the name in any case, the world's realm");
            assertEquals("Tokie", t.account());
            assertTrue(SessionTokens.shaped(t.token()), "a token is a password block of [A-Za-z0-9]");
            assertEquals(3, loginOnce(port, "Tokie", "notapassword", keys), "no game password set");
            assertEquals(64, loginOnce(port, "Tokie", t.token(), keys) & 0x7f, "the token logs its character in");
            assertTrue(Pg.one(url, "SELECT last_used_ms FROM session_tokens") > 0, "its login's claim marked it used");

            try (Client c = loggedIn(port, "Tokie", t.token(), keys)) {
                Pg.exec(url, "UPDATE session_tokens SET expires_ms = " + SessionTokenRows.NOW_MS + " + 1000");
                assertTrue(c.logOut(Duration.ofSeconds(20)));
            }
            long deadline = System.nanoTime() + Duration.ofSeconds(15).toNanos();
            while (Pg.one(url, "SELECT expires_ms - " + SessionTokenRows.NOW_MS + " FROM session_tokens") < IDLE_MS - 60_000
                    && System.nanoTime() < deadline) {
                Thread.sleep(100);
            }
            assertTrue(Pg.one(url, "SELECT expires_ms - " + SessionTokenRows.NOW_MS + " FROM session_tokens") >= IDLE_MS - 60_000,
                    "the logout keeps it open for its idle time");
            assertEquals(64, loginOnce(port, "Tokie", t.token(), keys) & 0x7f, "so a reconnect after the logout logs in");

            assertEquals(3, loginOnce(port, "Other", t.token(), keys), "another account of the user's is a wrong password");
            Pg.exec(url, "UPDATE session_tokens SET realm = (SELECT id FROM realms WHERE name = '" + Fixtures.KIMCHI + "')");
            assertEquals(3, loginOnce(port, "Tokie", t.token(), keys), "a token of another realm");
            Pg.exec(url, "UPDATE session_tokens SET realm = (SELECT id FROM realms WHERE name = '" + Fixtures.RADIUM + "'),"
                    + " expires_ms = " + SessionTokenRows.NOW_MS + " - 1");
            assertEquals(3, loginOnce(port, "Tokie", t.token(), keys), "an expired token");

            Users.PlayToken out = users.playToken(in.user(), site.id(), "Tokie", 1, UNUSED_MS, IDLE_MS);
            assertTrue(accounts.mapLogoutByToken(site.token(), "logout"));
            assertEquals(0, tokens(url), "a logout revokes the user's tokens");
            assertEquals(3, loginOnce(port, "Tokie", out.token(), keys), "a revoked token");

            Accounts.MapSession second = accounts.userLogin(in.user(), in.login(), "10.0.0.1", "", Accounts.MapPolicy.of(true));
            users.playToken(in.user(), second.id(), "Tokie", 1, UNUSED_MS, IDLE_MS);
            accounts.mapLogout(second.id(), "expired");
            assertEquals(0, tokens(url), "the end of the website session that minted it revokes it");

            Accounts.MapSession third = accounts.userLogin(in.user(), in.login(), "10.0.0.1", "", Accounts.MapPolicy.of(true));
            Users.PlayToken before = users.playToken(in.user(), third.id(), "Tokie", 1, UNUSED_MS, IDLE_MS);
            String shaped = "Abcdefghij0123456789";
            accounts.setPassword("Tokie", shaped);
            assertEquals(0, tokens(url), "a write of the game password revokes the user's tokens");
            assertEquals(3, loginOnce(port, "Tokie", before.token(), keys));
            assertEquals(64, loginOnce(port, "Tokie", shaped, keys) & 0x7f, "a game password of a token's shape is a password");

            users.playToken(in.user(), third.id(), "Tokie", 1, UNUSED_MS, IDLE_MS);
            accounts.ban("Other", 60, "operator");
            assertEquals(0, tokens(url), "a ban revokes the user's tokens");
            Accounts.Refused refused = assertThrows(Accounts.Refused.class,
                    () -> users.playToken(in.user(), third.id(), "Tokie", 1, UNUSED_MS, IDLE_MS));
            assertEquals(Accounts.Refusal.FORBIDDEN, refused.kind(), "and a banned user is minted none");
        }
    }

    /** The launcher's session token, in a class of its own: each boots a world. */
    static class Launcher {

        /** A launcher of user {@code user} signed in: its device code, the user code typed and approved, the poll. */
        private static Launchers.SignedIn signIn(Launchers launchers, long user) {
            Launchers.Device d = launchers.device("launcher", "box", "10.0.0.1", 60_000);
            launchers.link(user, d.userCode(), true);
            Launchers.Poll p = launchers.poll(d.deviceCode(), "10.0.0.1", 0, 90 * 86_400_000L);
            return ((Launchers.Poll.Approved) p).session();
        }

        private static void awaitOffline(String url, String why) throws InterruptedException {
            long deadline = System.nanoTime() + Duration.ofSeconds(20).toNanos();
            while (Pg.one(url, "SELECT count(*) FROM game_sessions WHERE world IS NOT NULL") > 0 && System.nanoTime() < deadline) {
                Thread.sleep(100);
            }
            assertEquals(0L, Pg.one(url, "SELECT count(*) FROM game_sessions WHERE world IS NOT NULL"), why);
        }

        @Test
        void a_launchers_session_logs_in_every_character_of_its_user_until_revoked_which_kicks_them(@TempDir Path dir)
                throws Exception {
            Path root = Deployed.dataRoot();
            String url = Pg.fresh();
            RsaKeys keys = RsaKeys.load(root);
            Path config = dir.resolve("tools.properties");
            try (Writer w = Files.newBufferedWriter(config)) {
                Deployed.properties(url, root, dir, 1).store(w, "the deployment");
            }
            try (Worlds worlds = Worlds.boot(Deployed.config(url, root, dir, 1));
                    Operator op = Operator.open(config, dir)) {
                int port = worlds.worlds().getFirst().server().port();
                Accounts accounts = op.accounts();
                Users users = accounts.users();
                Launchers launchers = accounts.launchers();
                Users.SignedIn in = users.signIn(new Users.Proved("discord", "123456789", "tester", "Tester", ""));
                users.createAccount(in.user(), "Launchy", "10.0.0.1");
                users.createAccount(in.user(), "Botty", "10.0.0.1");
                Users.SignedIn stranger = users.signIn(new Users.Proved("discord", "987654321", "stranger", "Stranger", ""));
                users.createAccount(stranger.user(), "Stranger", "10.0.0.2");
                Launchers.SignedIn session = signIn(launchers, in.user());
                assertTrue(SessionTokens.shaped(session.token()), "a login token's shape");

                assertEquals(3, loginOnce(port, "Stranger", session.token(), keys), "another user's account is a wrong password");
                assertEquals(64, loginOnce(port, "Launchy", session.token(), keys) & 0x7f, "it logs in one character of its user");
                assertEquals(64, loginOnce(port, "Launchy", session.token(), keys) & 0x7f, "and again, as a bot's relog does");
                try (Client _ = loggedIn(port, "Launchy", session.token(), keys);
                        Client _ = loggedIn(port, "Botty", session.token(), keys)) {
                    assertEquals(2L, Pg.one(url, "SELECT count(*) FROM game_sessions WHERE token_hash IS NOT NULL"), "each login's opener kept");
                    assertTrue(launchers.revoke(in.user(), session.handle()));
                    assertEquals(0, tokens(url), "the session's token revoked");
                    awaitOffline(url, "revoking the session kicks the characters it logged in");
                }
                assertEquals(3, loginOnce(port, "Launchy", session.token(), keys), "a revoked session is a wrong password");

                // A revoke between a login's check of the token and its claim of it: the claim finds no token, and the
                // login is refused, never left open with nothing to kick it.
                Launchers.SignedIn raced = signIn(launchers, in.user());
                String hash = java.util.HexFormat.of().formatHex(SessionTokens.digest(raced.token()));
                try (fastrsc.backbone.Database db = Pg.open(url, "race")) {
                    int answer = db.tx(c -> {
                        try (var st = c.createStatement()) {
                            st.executeQuery("SELECT 1 FROM session_tokens WHERE token_hash = decode('" + hash + "', 'hex') FOR UPDATE").close();
                        }
                        var login = java.util.concurrent.CompletableFuture.supplyAsync(() -> {
                            try {
                                return login(port, "Launchy", raced.token(), keys);
                            } catch (Exception e) {
                                throw new IllegalStateException(e);
                            }
                        });
                        long until = System.nanoTime() + Duration.ofSeconds(20).toNanos();
                        while (Pg.one(url, "SELECT count(*) FROM pg_stat_activity WHERE wait_event_type = 'Lock'"
                                + " AND query LIKE 'UPDATE session_tokens%'") == 0 && System.nanoTime() < until) {
                            try {
                                Thread.sleep(20);
                            } catch (InterruptedException e) {
                                throw new IllegalStateException(e);
                            }
                        }
                        assertEquals(1L, Pg.one(url, "SELECT count(*) FROM pg_stat_activity WHERE wait_event_type = 'Lock'"
                                + " AND query LIKE 'UPDATE session_tokens%'"), "the login checked the token and waits at its claim");
                        try (var st = c.createStatement()) {
                            st.executeUpdate("DELETE FROM session_tokens WHERE token_hash = decode('" + hash + "', 'hex')");
                        }
                        c.commit();
                        return login.join();
                    });
                    assertEquals(3, answer, "the token revoked under the login: a wrong password");
                }
                assertEquals(0L, Pg.one(url, "SELECT count(*) FROM game_sessions WHERE token_hash = decode('" + hash + "', 'hex')"),
                        "no login opened by it");
                awaitOffline(url, "and none left online");

                // A session in use never lapses: listed while its character plays, kept open by the world.
                Launchers.SignedIn kept = signIn(launchers, in.user());
                try (Client _ = loggedIn(port, "Launchy", kept.token(), keys)) {
                    Pg.exec(url, "UPDATE session_tokens SET expires_ms = 0");
                    assertEquals(java.util.List.of(kept.handle()), launchers.sessions(in.user()).stream().map(Launchers.Session::id).toList(),
                            "a lapsed session whose character plays is still listed, to revoke");
                    launchers.device("runner", "sweeper", "10.0.0.9", 60_000);
                    assertEquals(1, tokens(url), "and not swept");
                    long deadline = System.nanoTime() + Duration.ofSeconds(90).toNanos();
                    while (Pg.one(url, "SELECT count(*) FROM session_tokens WHERE expires_ms > " + SessionTokenRows.NOW_MS) == 0
                            && System.nanoTime() < deadline) {
                        Thread.sleep(500);
                    }
                    assertEquals(1L, Pg.one(url, "SELECT count(*) FROM session_tokens WHERE expires_ms > " + SessionTokenRows.NOW_MS),
                            "the world keeps the token of a login it holds open");

                    // A game password change revokes the user's tokens and kicks what they logged in, as a revoke does.
                    accounts.setPassword("Launchy", "freshpass1");
                    assertEquals(0, tokens(url));
                    awaitOffline(url, "a game password change kicks the characters its revoked tokens logged in");
                }
            }
        }
    }
}
