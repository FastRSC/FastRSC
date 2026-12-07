package fastrsc.backbone.engine;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertTrue;

import fastrsc.backbone.Pg;
import fastrsc.backbone.Worlds;
import fastrsc.backbone.admin.Accounts;
import fastrsc.backbone.admin.Operator;
import fastrsc.backbone.admin.Users;
import fastrsc.server.login.RsaKeys;
import fastrsc.server.net.BotWire;
import fastrsc.server.net.TestBotLink;
import java.io.Writer;
import java.nio.file.Files;
import java.nio.file.Path;
import java.net.ServerSocket;
import java.time.Duration;
import java.util.List;
import java.util.Map;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

/**
 * The online limit on a running world, over real sockets (docs/2026-11-27-users-and-accounts.md, The online limit): a
 * user with a limit of two plays two characters, one by the game password and one by the website's login token on a bot
 * link (docs/bot-transport.md), and a
 * third login of theirs is answered 6, "You may only use 1 character at once."; a logout lets it in. Needs
 * {@code -Dfastrsc.dataRoot}. A limit per person, a deliberate deviation (design §2, D-online-limit).
 */
class OnlineLimitEngineTest {

    private static final int OVER_THE_LIMIT = 6;

    /**
     * A client logged in, tried again while the last session's release is still on its way (answered 4), and while
     * {@code waits} also over the limit (another character's logout still on its way); null when answered otherwise, the
     * answer in {@code answer}.
     */
    private static Client loggedIn(int port, String name, String password, RsaKeys keys, int[] answer, boolean waits) throws Exception {
        for (int tries = 0; tries < 50; tries++) {
            Client c = Client.connect(port, name);
            c.sendLogin(password, keys);
            answer[0] = c.answer();
            if ((answer[0] & 0x40) != 0) {
                return c;
            }
            c.close();
            if (answer[0] != Client.ACCOUNT_LOGGEDIN && !(waits && answer[0] == OVER_THE_LIMIT)) {
                return null;
            }
            Thread.sleep(200);
        }
        throw new AssertionError(name + " still not let in: " + answer[0]);
    }

    /** {@code name} opened on a link signed in by {@code token}, tried again while the last session's release is on its way. */
    private static TestBotLink linked(int botPort, String name, String token) throws Exception {
        for (int tries = 0; tries < 50; tries++) {
            TestBotLink l = TestBotLink.tcp(botPort, "127.0.0.1", token);
            TestBotLink.Welcome w = l.welcome(Duration.ofSeconds(20));
            assertTrue(w != null, "HELLO answered");
            l.open(0, w.worlds().getFirst(), Client.CUSTOM_CLIENT, name);
            TestBotLink.Opened o = l.opened(0, Duration.ofSeconds(20));
            assertTrue(o != null, name + "'s open answered");
            if (o.status() == BotWire.OK) {
                return l;
            }
            l.close();
            assertEquals(Client.ACCOUNT_LOGGEDIN, o.code(), name + " let in: " + o);
            Thread.sleep(200);
        }
        throw new AssertionError(name + " still not let in");
    }

    /** A logout on the link's channel 0, sent until the server closes the channel. */
    private static boolean logOut(TestBotLink l) throws Exception {
        for (int i = 0; i < 20; i++) {
            l.packet(0, 102);
            TestBotLink.Closed c = l.closed(0, Duration.ofSeconds(1));
            if (c != null) {
                return c.reason() == BotWire.BY_SERVER;
            }
        }
        return false;
    }

    @Test
    void a_user_plays_up_to_their_limit_and_a_logout_lets_the_next_in(@TempDir Path dir) throws Exception {
        Path root = Deployed.dataRoot();
        String url = Pg.fresh();
        RsaKeys keys = RsaKeys.load(root);
        Path config = dir.resolve("tools.properties");
        try (Writer w = Files.newBufferedWriter(config)) {
            Deployed.properties(url, root, dir, 1).store(w, "the deployment");
        }
        int botPort;
        try (ServerSocket free = new ServerSocket(0)) {
            botPort = free.getLocalPort();
        }
        try (Worlds worlds = Worlds.boot(Deployed.config(url, root, dir, Map.of("fastrsc_websocket", "true", "bot_transport_port",
                Integer.toString(botPort)), 1));
                Operator op = Operator.open(config, dir)) {
            int port = worlds.worlds().getFirst().server().port();
            Accounts accounts = op.accounts();
            Users users = accounts.users();
            Users.SignedIn in = users.signIn(new Users.Proved("discord", "123456789", "tester", "Tester", ""));
            for (String name : new String[] {"Arya", "Brienne", "Cersei"}) {
                users.createAccount(in.user(), name, "10.0.0.1");
            }
            accounts.setPassword("Arya", "gamepass");
            users.setOnlineLimit(null, in.user(), 2);
            Accounts.MapSession site = accounts.userLogin(in.user(), in.login(), "10.0.0.1", "", Accounts.MapPolicy.of(true));
            Users.PlayToken token = users.playToken(in.user(), site.id(), "Brienne", 1, 120_000, 900_000);

            int[] answer = new int[1];
            try (Client arya = loggedIn(port, "Arya", "gamepass", keys, answer, false);
                    TestBotLink second = linked(botPort, "Brienne", token.token())) {
                assertTrue(arya != null && second != null, "two characters, by the password and by a login token");
                assertEquals(List.of(2), List.copyOf(users.user(in.user()).onlineLimit().online().values()), "two in the one realm");
                assertEquals(null, loggedIn(port, "Cersei", "gamepass", keys, answer, false));
                assertEquals(OVER_THE_LIMIT, answer[0], "the third is over the limit");
                assertTrue(arya.logOut(Duration.ofSeconds(20)));
                try (Client cersei = loggedIn(port, "Cersei", "gamepass", keys, answer, true)) {
                    assertTrue(cersei != null, "a logout lets the next in: " + answer[0]);
                    assertEquals(null, loggedIn(port, "Arya", "gamepass", keys, answer, false));
                    assertEquals(OVER_THE_LIMIT, answer[0]);
                    assertTrue(cersei.logOut(Duration.ofSeconds(20)));
                }
                assertTrue(logOut(second));
            }
        }
    }
}
