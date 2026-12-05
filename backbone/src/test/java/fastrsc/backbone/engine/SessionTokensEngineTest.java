package fastrsc.backbone.engine;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertNotNull;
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
import fastrsc.server.net.BotWire;
import fastrsc.server.net.TestBotLink;
import java.io.Writer;
import java.net.ServerSocket;
import java.nio.file.Files;
import java.nio.file.Path;
import java.time.Duration;
import java.util.Map;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

/**
 * The browser client's login tokens on a running world (docs/2026-11-27-users-and-accounts.md, Login tokens), in the
 * HELLO of a bot link (docs/bot-transport.md §12.2): a token the website mints for a user's character opens it there, with
 * no game password set, and again after its logout, as the client's reconnect does; another account or another realm is
 * a wrong password, and an expired or a revoked token is refused at HELLO. On the game port a token is a wrong password,
 * and a game password of a token's shape logs in as a password. A launcher's session token (docs/launcher.md §4.1) opens
 * every character of its user until revoked, which logs them out (no kick: a logout request, then the connection
 * closed). Needs {@code -Dfastrsc.dataRoot}.
 * A token signing in a link, the browser client's: a deliberate deviation (design §2, D-browser-link).
 * A revoked session's characters logged out, not kicked: a deliberate deviation (design §2, D-self-service-logout).
 */
class SessionTokensEngineTest {

    private static final long UNUSED_MS = 120_000;
    private static final long IDLE_MS = 900_000;

    private static final Duration WAIT = Duration.ofSeconds(20);
    private static final int LOGOUT = 102;

    private static int freePort() throws Exception {
        try (ServerSocket s = new ServerSocket(0)) {
            return s.getLocalPort();
        }
    }

    /** The deployment's world {@code 1}, its bot links on {@code botPort}. */
    private static fastrsc.backbone.DeploymentConfig deployment(String url, Path root, Path dir, int botPort) {
        return Deployed.config(url, root, dir, Map.of("fastrsc_websocket", "true", "bot_transport_port", Integer.toString(botPort)), 1);
    }

    /** A custom client's login on the game port with {@code password}: its answer, logged out again when it joined. */
    private static int socketLogin(int port, String name, String password, RsaKeys keys) throws Exception {
        try (Client c = Client.connect(port, name)) {
            c.sendLogin(password, keys);
            int answer = c.answer();
            if ((answer & 0x40) != 0) {
                assertTrue(c.logOut(Duration.ofSeconds(20)), name + " logged out");
            }
            return answer;
        }
    }

    /** {@link #socketLogin}, tried again while the last session's release is still on its way. */
    private static int socketLoginOnce(int port, String name, String password, RsaKeys keys) throws Exception {
        int answer = Client.ACCOUNT_LOGGEDIN;
        for (int tries = 0; tries < 50 && answer == Client.ACCOUNT_LOGGEDIN; tries++) {
            answer = socketLogin(port, name, password, keys);
            if (answer == Client.ACCOUNT_LOGGEDIN) {
                Thread.sleep(200);
            }
        }
        return answer;
    }

    /** The logout in channel {@code channel}, sent until the server confirms it by closing the channel. */
    private static boolean logOut(TestBotLink l, int channel) throws Exception {
        for (int i = 0; i < 15; i++) {
            l.packet(channel, LOGOUT);
            TestBotLink.Closed c = l.closed(channel, Duration.ofSeconds(1));
            if (c != null) {
                return c.reason() == BotWire.BY_SERVER;
            }
        }
        return false;
    }

    /**
     * A link signed in by {@code token} and a custom client's channel of {@code name} opened on it: the link, the channel
     * open, or null when HELLO is refused or the open is answered with {@code answer[0]}'s code.
     */
    private static TestBotLink open(int botPort, String name, String token, int[] answer) throws Exception {
        TestBotLink l = TestBotLink.tcp(botPort, "127.0.0.1", token);
        TestBotLink.Welcome w = l.welcome(WAIT);
        if (w == null) {
            TestBotLink.Error e = l.error(WAIT);
            assertNotNull(e, "HELLO answered");
            assertEquals(BotWire.SESSION_REJECTED, e.code(), "HELLO refused for the token: " + e);
            l.close();
            answer[0] = REJECTED;
            return null;
        }
        l.open(0, w.worlds().getFirst(), Client.CUSTOM_CLIENT, name);
        TestBotLink.Opened o = l.opened(0, WAIT);
        assertNotNull(o, name + "'s open answered");
        answer[0] = o.code();
        if (o.status() != BotWire.OK) {
            l.close();
            return null;
        }
        return l;
    }

    /** A HELLO refused for its token: no account opens. */
    private static final int REJECTED = -1;

    /**
     * A login of {@code name} on a link signed in by {@code token}: the login's answer, logged out again when it joined, or
     * {@link #REJECTED}.
     */
    private static int login(int botPort, String name, String token) throws Exception {
        int[] answer = {0};
        try (TestBotLink l = open(botPort, name, token, answer)) {
            if (l != null) {
                assertTrue(logOut(l, 0), name + " logged out");
            }
        }
        return answer[0];
    }

    /** {@link #login}, tried again while the last session's release is still on its way. */
    private static int loginOnce(int botPort, String name, String token) throws Exception {
        int answer = Client.ACCOUNT_LOGGEDIN;
        for (int tries = 0; tries < 50 && answer == Client.ACCOUNT_LOGGEDIN; tries++) {
            answer = login(botPort, name, token);
            if (answer == Client.ACCOUNT_LOGGEDIN) {
                Thread.sleep(200);
            }
        }
        return answer;
    }

    /** A link with {@code name} logged in on its channel 0, tried again while the last session's release is on its way. */
    private static TestBotLink loggedIn(int botPort, String name, String token) throws Exception {
        for (int tries = 0; tries < 50; tries++) {
            int[] answer = {0};
            TestBotLink l = open(botPort, name, token, answer);
            if (l != null) {
                return l;
            }
            assertEquals(Client.ACCOUNT_LOGGEDIN, answer[0], name + " logs in again, as the client's reconnect does");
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
        int botPort = freePort();
        try (Worlds worlds = Worlds.boot(deployment(url, root, dir, botPort));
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
            assertEquals(3, socketLoginOnce(port, "Tokie", "notapassword", keys), "no game password set");
            assertEquals(3, socketLoginOnce(port, "Tokie", t.token(), keys), "on the game port a token is a wrong password");
            assertEquals(64, loginOnce(botPort, "Tokie", t.token()) & 0x7f, "in a link's HELLO the token logs its character in");
            assertTrue(Pg.one(url, "SELECT last_used_ms FROM session_tokens") > 0, "its login's claim marked it used");

            try (TestBotLink c = loggedIn(botPort, "Tokie", t.token())) {
                Pg.exec(url, "UPDATE session_tokens SET expires_ms = " + SessionTokenRows.NOW_MS + " + 1000");
                assertTrue(logOut(c, 0));
            }
            long deadline = System.nanoTime() + Duration.ofSeconds(15).toNanos();
            while (Pg.one(url, "SELECT expires_ms - " + SessionTokenRows.NOW_MS + " FROM session_tokens") < IDLE_MS - 60_000
                    && System.nanoTime() < deadline) {
                Thread.sleep(100);
            }
            assertTrue(Pg.one(url, "SELECT expires_ms - " + SessionTokenRows.NOW_MS + " FROM session_tokens") >= IDLE_MS - 60_000,
                    "the logout keeps it open for its idle time");
            assertEquals(64, loginOnce(botPort, "Tokie", t.token()) & 0x7f, "so a reconnect after the logout logs in");

            assertEquals(3, loginOnce(botPort, "Other", t.token()), "another account of the user's is a wrong password");
            Pg.exec(url, "UPDATE session_tokens SET realm = (SELECT id FROM realms WHERE name = '" + Fixtures.KIMCHI + "')");
            assertEquals(3, loginOnce(botPort, "Tokie", t.token()), "a token of another realm");
            Pg.exec(url, "UPDATE session_tokens SET realm = (SELECT id FROM realms WHERE name = '" + Fixtures.RADIUM + "'),"
                    + " expires_ms = " + SessionTokenRows.NOW_MS + " - 1");
            assertEquals(REJECTED, loginOnce(botPort, "Tokie", t.token()), "an expired token");

            Accounts.MapSession elsewhere = accounts.userLogin(in.user(), in.login(), "10.0.0.2", "", Accounts.MapPolicy.of(true));
            users.playToken(in.user(), elsewhere.id(), "Tokie", 1, UNUSED_MS, IDLE_MS);
            Users.PlayToken out = users.playToken(in.user(), site.id(), "Tokie", 1, UNUSED_MS, IDLE_MS);
            assertTrue(accounts.mapLogoutByToken(site.token(), "logout"));
            assertEquals(1, tokens(url), "a logout revokes its own session's tokens, not another session's of the user");
            assertEquals(REJECTED, loginOnce(botPort, "Tokie", out.token()), "a revoked token");
            accounts.mapLogout(elsewhere.id(), "expired");
            assertEquals(0, tokens(url));

            Accounts.MapSession second = accounts.userLogin(in.user(), in.login(), "10.0.0.1", "", Accounts.MapPolicy.of(true));
            users.playToken(in.user(), second.id(), "Tokie", 1, UNUSED_MS, IDLE_MS);
            accounts.mapLogout(second.id(), "expired");
            assertEquals(0, tokens(url), "the end of the website session that minted it revokes it");

            Accounts.MapSession third = accounts.userLogin(in.user(), in.login(), "10.0.0.1", "", Accounts.MapPolicy.of(true));
            Users.PlayToken before = users.playToken(in.user(), third.id(), "Tokie", 1, UNUSED_MS, IDLE_MS);
            String shaped = "Abcdefghij0123456789";
            accounts.setPassword("Tokie", shaped);
            assertEquals(0, tokens(url), "a write of the game password revokes the user's tokens");
            assertEquals(REJECTED, loginOnce(botPort, "Tokie", before.token()));
            assertEquals(64, socketLoginOnce(port, "Tokie", shaped, keys) & 0x7f, "a game password of a token's shape is a password");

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
        void a_launchers_session_logs_in_every_character_of_its_user_until_revoked_which_logs_them_out(@TempDir Path dir)
                throws Exception {
            Path root = Deployed.dataRoot();
            String url = Pg.fresh();
            RsaKeys keys = RsaKeys.load(root);
            Path config = dir.resolve("tools.properties");
            try (Writer w = Files.newBufferedWriter(config)) {
                Deployed.properties(url, root, dir, 1).store(w, "the deployment");
            }
            int botPort = freePort();
            try (Worlds worlds = Worlds.boot(deployment(url, root, dir, botPort));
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

                assertEquals(3, socketLoginOnce(port, "Launchy", session.token(), keys), "on the game port a session is a wrong password");
                assertEquals(3, loginOnce(botPort, "Stranger", session.token()), "another user's account is a wrong password");
                assertEquals(64, loginOnce(botPort, "Launchy", session.token()) & 0x7f, "it logs in one character of its user");
                assertEquals(64, loginOnce(botPort, "Launchy", session.token()) & 0x7f, "and again, as a bot's relog does");
                try (TestBotLink _ = loggedIn(botPort, "Launchy", session.token());
                        TestBotLink _ = loggedIn(botPort, "Botty", session.token())) {
                    assertEquals(2L, Pg.one(url, "SELECT count(*) FROM game_sessions WHERE token_hash IS NOT NULL"), "each login's opener kept");
                    assertTrue(launchers.revoke(in.user(), session.handle()));
                    assertEquals(0, tokens(url), "the session's token revoked");
                    awaitOffline(url, "revoking the session logs out the characters it logged in");
                }
                assertEquals(REJECTED, loginOnce(botPort, "Launchy", session.token()), "a revoked session is refused at HELLO");

                // A revoke between a login's check of the token and its claim of it: the claim finds no token, and the
                // login is refused, never left open with nothing to log it out.
                Launchers.SignedIn raced = signIn(launchers, in.user());
                String hash = java.util.HexFormat.of().formatHex(SessionTokens.digest(raced.token()));
                try (fastrsc.backbone.Database db = Pg.open(url, "race")) {
                    int answer = db.tx(c -> {
                        try (var st = c.createStatement()) {
                            st.executeQuery("SELECT 1 FROM session_tokens WHERE token_hash = decode('" + hash + "', 'hex') FOR UPDATE").close();
                        }
                        var login = java.util.concurrent.CompletableFuture.supplyAsync(() -> {
                            try {
                                return login(botPort, "Launchy", raced.token());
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
                try (TestBotLink _ = loggedIn(botPort, "Launchy", kept.token())) {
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

                    // A game password change revokes the user's tokens and logs out what they logged in, as a revoke does.
                    accounts.setPassword("Launchy", "freshpass1");
                    assertEquals(0, tokens(url));
                    awaitOffline(url, "a game password change logs out the characters its revoked tokens logged in");
                }
            }
        }
    }
}
