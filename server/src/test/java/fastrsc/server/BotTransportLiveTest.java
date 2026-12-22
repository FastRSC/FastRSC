package fastrsc.server;

import static org.junit.jupiter.api.Assertions.assertArrayEquals;
import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertNotNull;
import static org.junit.jupiter.api.Assertions.assertTrue;

import fastrsc.backbone.Database;
import fastrsc.backbone.OneWorld;
import fastrsc.backbone.testing.TestPostgres;
import fastrsc.embeddedpg.HeldPort;
import fastrsc.server.login.BCrypt;
import fastrsc.server.login.RsaKeys;
import fastrsc.server.login.SessionTokens;
import fastrsc.server.login.SkillTable;
import fastrsc.server.model.player.Player;
import fastrsc.server.net.BotWire;
import fastrsc.server.net.TestBotLink;
import fastrsc.server.persist.NewCharacter;
import fastrsc.server.rng.Streams;
import fastrsc.testing.TestInputs;
import fastrsc.world.config.ConfSettings;
import fastrsc.world.config.ConfigParser;
import fastrsc.world.config.ServerConfig;
import java.io.IOException;
import java.io.InputStream;
import java.net.InetAddress;
import java.net.Socket;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.security.SecureRandom;
import java.sql.Connection;
import java.sql.DriverManager;
import java.sql.PreparedStatement;
import java.time.Duration;
import java.util.Map;
import java.util.TreeMap;
import java.util.concurrent.Callable;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

/**
 * The bot transport on a live world (docs/bot-transport.md): links over TCP and over the WebSocket port's subprotocol,
 * signed in by their user's session token, channels opened by name alone and played as a socket's connection, another
 * user's character refused, a takeover and a reattach that leave the player in the world, a lost link's player leaving at
 * the activity time-out on the tick a silent direct client's does, a logout that ends its channel at once, the per-host caps, a remote client's link
 * through a trusted proxy refused unless it offers zstd and played through it when it does, a bad session token and an
 * old protocol refused, and channels of the 235, 177 and 69 families logging in and exchanging their own frames. Runs
 * only with {@code -Dfastrsc.dataRoot}.
 * The transport: a deliberate deviation (design §2, D-bot-transport).
 * The reattach: a deliberate deviation (design §2, D-bot-reattach).
 * The per-host bot cap: a deliberate deviation (design §2, D-bot-per-ip).
 * A bot channel's login never held to the host's login read rate: a deliberate deviation (design §2, D-login-read-rate).
 * Password logins off: a deliberate deviation (design §2, D-password-logins).
 */
class BotTransportLiveTest {

    private static final Duration WAIT = Duration.ofSeconds(15);
    private static final int CONFIGS = 19;
    private static final int LOGOUT = 102;
    private static final int LOGGED_OUT = 4;
    private static final String[] NAMES = {"Alice", "Bob", "Carol", "Dave", "Erin", "Frank", "Gwen", "Hank", "Ivy", "Jill", "Newt"};
    /** A character never logged in before: its first login grants the starter items and opens the appearance screen. */
    private static final String FIRST = "Newt";
    /** An account of another user's. */
    private static final String STRANGER = "Stranger";
    private static final int CUSTOM = 10010;

    @Test
    void links_open_characters_by_token_and_reattach_them(@TempDir Path dir) throws Exception {
        Path dataRoot = TestInputs.dataRoot();
        Database.Config database = TestPostgres.scratch("bots");
        String session = accounts(dataRoot, database);
        int botPort = HeldPort.forTheJvm();
        int wsPort = HeldPort.forTheJvm();
        GameServer server = boot(dir, dataRoot, database, botPort, wsPort);
        try {
            server.startLiveTicks();

            TestBotLink one = TestBotLink.tcp(botPort, "127.0.0.1", session);
            TestBotLink.Welcome w = one.welcome(WAIT);
            assertNotNull(w, "WELCOME answers HELLO");
            assertEquals(2, w.protocol());
            assertEquals(1, w.worlds().size(), "a world on its own is its JVM's one");
            int world = w.worlds().getFirst();
            assertEquals(30, w.hold(), "the hold is the activity time-out");
            assertEquals(CONFIGS, w.configs()[2] & 0xFF, "WELCOME carries the configs frame");

            one.open(0, world, CUSTOM, "Alice");
            TestBotLink.Opened alice = one.opened(0, WAIT);
            assertEquals(BotWire.OK, alice.status(), "the session opens its user's character: " + alice);
            assertEquals(0x40, alice.code() & 0x40, "with the custom login's success code");
            assertEquals(CONFIGS, one.frame(0, WAIT).opcode(), "the channel's stream is a custom join's, the configs first");

            one.open(1, world, CUSTOM, STRANGER);
            assertEquals(new TestBotLink.Opened(1, BotWire.NOT_YOURS, 3, 0), one.opened(1, WAIT), "another user's character");
            one.open(1, world, CUSTOM, "Nobody");
            assertEquals(BotWire.NOT_YOURS, one.opened(1, WAIT).status(), "a name of no account");
            one.open(1, world + 7, CUSTOM, "Bob");
            assertEquals(BotWire.NO_WORLD, one.opened(1, WAIT).status(), "a world not on the JVM");
            one.open(1, world, 12, "Bob");
            assertEquals(new TestBotLink.Opened(1, BotWire.NOT_TAKEN, 5, 0), one.opened(1, WAIT), "a version of no family");
            one.open(1, world, CUSTOM, "Bob");
            assertEquals(BotWire.OK, one.opened(1, WAIT).status(), "the channel id is free again after a refusal");
            assertTrue(!one.ended(), "a refused open leaves the link up");
            assertEquals(CONFIGS, one.frame(1, WAIT).opcode());
            int before = one.batches();
            batchesAtLeast(one, before + 2, "a batch a tick, idle or not");

            // A takeover: the same session on another link while the first still holds the channel.
            TestBotLink two = TestBotLink.tcp(botPort, "127.0.0.1", session);
            assertNotNull(two.welcome(WAIT));
            two.open(5, world, CUSTOM, "Alice");
            assertEquals(BotWire.OK, two.opened(5, WAIT).status(), "a reattach answers OK");
            assertEquals(new TestBotLink.Closed(0, BotWire.TAKEN_OVER), one.closed(0, WAIT), "the old channel is told it was taken over");
            assertEquals(CONFIGS, two.frame(5, WAIT).opcode(), "the full login state, the configs first");

            // A character's first session, asleep, its appearance screen still open.
            two.open(6, world, CUSTOM, FIRST);
            assertEquals(BotWire.OK, two.opened(6, WAIT).status());
            assertNotNull(two.await(6, 191, WAIT), "joined");
            int[] first = server.call(() -> {
                fastrsc.server.model.player.Player p = server.online(FIRST.toLowerCase(java.util.Locale.ROOT));
                server.world().sleep.enterSleep(p);
                return new int[] {p.inventory.size(), p.changingAppearance ? 1 : 0};
            }, 5000);
            assertEquals(1, first[1], "the first login opened the appearance screen");

            // A lost link: the player stays, and the reopen reattaches it.
            two.cut();
            Thread.sleep(500);
            TestBotLink three = TestBotLink.webSocket(wsPort, ENDPOINT, session);
            assertNotNull(three.welcome(WAIT), "a link over the WebSocket port's subprotocol");
            three.open(0, world, CUSTOM, "Alice", BotWire.REATTACH_ONLY);
            assertEquals(BotWire.OK, three.opened(0, WAIT).status(), "a reopen takes the held player up");
            assertEquals(CONFIGS, three.frame(0, WAIT).opcode());
            assertNotNull(three.await(0, 191, WAIT), "the next tick sends the player's region and view as new");
            // The reattach sends the login state but not the first login's grants: no second set of starter items, the
            // screen still open, the sleeper still asleep and sent the sleep screen.
            // A deliberate deviation (design §2, D-bot-reattach).
            three.open(2, world, CUSTOM, FIRST, BotWire.REATTACH_ONLY);
            assertEquals(BotWire.OK, three.opened(2, WAIT).status());
            assertNotNull(three.await(2, 117, WAIT), "the sleep screen again");
            int[] reattached = server.call(() -> {
                fastrsc.server.model.player.Player p = server.online(FIRST.toLowerCase(java.util.Locale.ROOT));
                return new int[] {p.inventory.size(), p.changingAppearance ? 1 : 0, p.sleeping ? 1 : 0};
            }, 5000);
            assertArrayEquals(new int[] {first[0], 1, 1}, reattached, "inventory size, appearance screen, asleep");
            String log = Files.readString(Path.of(server.logFile()));
            assertEquals(1, count(log, "login name=Alice"), "Alice joined once, whatever the links did");
            assertEquals(2, count(log, "reattach name=Alice"), "and was reattached twice");

            // A logout in the channel ends it at once, never held; what the client still sends for the channel, crossing the
            // server's CLOSED, is dropped, and the link's other channels play on.
            three.open(1, world, CUSTOM, "Frank");
            assertEquals(BotWire.OK, three.opened(1, WAIT).status());
            assertTrue(logOut(three, 0), "the logout confirmed and the channel closed by the server");
            three.packet(0, 67);
            three.closeChannel(0);
            three.drain(1);
            assertNotNull(three.frame(1, WAIT), "Frank's channel plays on");
            assertTrue(!three.ended(), "the link survives a channel the server closed");
            TestBotLink.Opened again = openRetrying(three, 0, world, "Alice");
            assertEquals(BotWire.OK, again.status(), "after the logout an open is an ordinary login: " + again);
            assertNotNull(three.await(0, CONFIGS, WAIT), "joined");
            assertEquals(2, count(Files.readString(Path.of(server.logFile())), "login name=Alice"));

            // A lost link not reattached: its player is told nothing, as a world whose client's connection was cut silently
            // hears nothing, and leaves at the activity time-out (GameStateUpdater.java:116-118) on the tick a direct client
            // gone silent with it leaves, its connection never closed first; the next open logs in again.
            Socket jill = new Socket(InetAddress.getByName("127.0.0.1"), server.port());
            jill.setSoTimeout(15_000);
            assertEquals(0x40, login(jill, "Jill", "password1", RsaKeys.load(dataRoot)) & 0x40, "a direct client, by its password");
            one.cut();
            Thread.sleep(2000);
            server.call(() -> {
                long silent = server.world().gameTime() - fastrsc.server.player.PlayerEvents.CLIENT_TIMEOUT_MS
                        + 3L * server.world().gameTick;
                server.online("bob").lastClientActivity = silent;
                server.online("jill").lastClientActivity = silent;
                return null;
            }, 5000);
            long[] left = new long[2];
            long deadline = System.nanoTime() + WAIT.toNanos();
            while ((left[0] == 0 || left[1] == 0) && System.nanoTime() < deadline) {
                server.call(() -> {
                    String[] names = {"bob", "jill"};
                    for (int i = 0; i < 2; i++) {
                        fastrsc.server.model.player.Player p = server.online(names[i]);
                        if (left[i] == 0 && (p == null || p.unregisterRequested || p.unregistering)) {
                            left[i] = server.world().tick();
                            assertTrue(p == null || !p.connectionClosed, names[i] + " left by the time-out, not a closed connection");
                        }
                    }
                    return null;
                }, 5000);
                Thread.sleep(20);
            }
            assertTrue(left[0] != 0, "Bob left");
            assertEquals(left[1], left[0], "the lost link's player and the silent client's leave on one tick");
            jill.close();
            for (int i = 0; i < 200 && server.call(() -> server.online("bob") != null, 5000); i++) {
                Thread.sleep(50);
            }
            TestBotLink four = TestBotLink.tcp(botPort, "127.0.0.1", session);
            assertNotNull(four.welcome(WAIT));
            // A reopen that finds no player to take up, as after a restarted JVM, is refused, never a fresh login.
            TestBotLink.Opened reopen = null;
            for (int i = 0; i < 60 && (reopen == null || reopen.status() == BotWire.REFUSED && reopen.code() == 4); i++) {
                four.open(0, world, CUSTOM, "Bob", BotWire.REATTACH_ONLY);
                reopen = four.opened(0, WAIT);
                Thread.sleep(250);
            }
            assertNotNull(reopen);
            assertEquals(BotWire.REFUSED, reopen.status(), "a reopen of a player gone: " + reopen);
            assertTrue(reopen.code() != 4, "not the leaving player's 4, which a reopen waits out: " + reopen);
            TestBotLink.Opened bob = openRetrying(four, 0, world, "Bob");
            assertEquals(BotWire.OK, bob.status(), "Bob logs in again: " + bob);
            assertNotNull(four.await(0, CONFIGS, WAIT), "joined");
            log = Files.readString(Path.of(server.logFile()));
            assertEquals(2, count(log, "login name=Bob"), "past the time-out Bob left and joined again");
            assertEquals(0, count(log, "reattach name=Bob"));

            // The per-host caps, from a host that is not exempt (127.0.0.2): two links, two bot players.
            TestBotLink a = TestBotLink.tcp(botPort, "127.0.0.2", session);
            TestBotLink b = TestBotLink.tcp(botPort, "127.0.0.2", session);
            assertNotNull(a.welcome(WAIT));
            assertNotNull(b.welcome(WAIT));
            assertTrue(TestBotLink.refusedAtAccept(botPort, "127.0.0.2", Duration.ofSeconds(5)), "a third link is closed at accept");
            a.open(0, world, CUSTOM, "Carol");
            assertEquals(BotWire.OK, a.opened(0, WAIT).status());
            b.open(0, world, CUSTOM, "Dave");
            assertEquals(BotWire.OK, b.opened(0, WAIT).status());
            a.open(1, world, CUSTOM, "Erin");
            assertEquals(new TestBotLink.Opened(1, BotWire.BOT_LIMIT, 6, 0), a.opened(1, WAIT), "a third bot player from the host");
            a.packet(9, 67);
            assertEquals(BotWire.PROTOCOL_ERROR, a.error(WAIT).code(), "DATA on a channel never opened ends the link");

            // Through a tunnel: a remote client's link, its address from the trusted proxy's header, must offer zstd; one
            // that does plays its channels through one zstd stream. Every link above, from loopback, went uncompressed.
            TestBotLink bare = TestBotLink.webSocket(wsPort, ENDPOINT, "203.0.113.7", session, 0);
            TestBotLink.Error refused = bare.error(WAIT);
            assertNotNull(refused, "a remote HELLO offering no zstd is refused");
            assertEquals(BotWire.COMPRESSION_REQUIRED, refused.code(), refused.text());
            TestBotLink zipped = TestBotLink.webSocket(wsPort, ENDPOINT, "203.0.113.7", session, 20);
            TestBotLink.Welcome zw = zipped.welcome(WAIT);
            assertNotNull(zw);
            assertEquals(BotWire.ZSTD, zw.capabilities(), "zstd granted");
            assertEquals(CONFIGS, zw.configs()[2] & 0xFF, "WELCOME itself uncompressed");
            zipped.open(0, world, CUSTOM, "Erin");
            assertEquals(BotWire.OK, zipped.opened(0, WAIT).status());
            assertEquals(CONFIGS, zipped.frame(0, WAIT).opcode(), "the channel's stream through zstd, the configs first");
            assertNotNull(zipped.await(0, 191, WAIT), "and the view");
            int batches = zipped.batches();
            batchesAtLeast(zipped, batches + 2, "a batch a tick, each decoded whole");
            assertTrue(zipped.compressedBytes() > 0);

            // A session token that opens nothing, and a launcher of the protocol before, are refused on the link.
            TestBotLink stranger = TestBotLink.tcp(botPort, "127.0.0.1", "Zzzzzzzzzz0123456789");
            TestBotLink.Error rejected = stranger.error(WAIT);
            assertNotNull(rejected, "a session token of no sign-in");
            assertEquals(BotWire.SESSION_REJECTED, rejected.code(), rejected.text());
            assertTrue(stranger.welcome(Duration.ofMillis(200)) == null, "and no WELCOME");
            TestBotLink old = TestBotLink.tcp(botPort, "127.0.0.1", session, 0, 1);
            TestBotLink.Error unsupported = old.error(WAIT);
            assertNotNull(unsupported, "protocol 1");
            assertEquals(BotWire.UNSUPPORTED, unsupported.code(), unsupported.text());

            // Every family a channel: 235, 177 and 69 log in on the session, are sent their join in their own frames, in the
            // clear, and are read in them: a logout ends the channel.
            TestBotLink families = TestBotLink.tcp(botPort, "127.0.0.1", session);
            assertNotNull(families.welcome(WAIT));
            families.open(0, world, 235, "Gwen");
            TestBotLink.Opened gwen = families.opened(0, WAIT);
            assertEquals(BotWire.OK, gwen.status(), "a 235 channel: " + gwen);
            assertEquals(0x40, gwen.code() & 0x40, "with 235's success code");
            families.open(1, world, 177, "Hank");
            TestBotLink.Opened hank = families.opened(1, WAIT);
            assertEquals(BotWire.OK, hank.status(), "a 177 channel: " + hank);
            assertTrue(hank.code() <= 1, "with 177's success code: " + hank);
            families.open(2, world, 69, "Ivy");
            TestBotLink.Opened ivy = families.opened(2, WAIT);
            assertEquals(BotWire.OK, ivy.status(), "a 69 channel: " + ivy);
            assertTrue(ivy.code() <= 1, "with 69's success code: " + ivy);
            for (int c = 0; c < 3; c++) {
                assertTrue(joined(families, c), "channel " + c + "'s join, read in its family's frames");
            }
            logWith(server, "login name=Gwen", 1);
            logWith(server, "login name=Hank", 1);
            log = logWith(server, "login name=Ivy", 1);
            assertTrue(log.contains("login name=Gwen ip=127.0.0.1 client=r235 version=235"), "joined as 235");
            assertTrue(log.contains("login name=Hank ip=127.0.0.1 client=r177 version=177"), "joined as 177");
            assertTrue(log.contains("login name=Ivy ip=127.0.0.1 client=r69 version=69"), "joined as 69");
            // 235's logout, opcode 102 in the clear, is confirmed, opcode 4, and then the channel closed, as its socket gets
            // the confirm and then the close (ActionSender.java:1130-1146, Payload235Generator.java:26).
            assertTrue(logOut(families, 0), "235's logout read, confirmed and its channel closed by the server");
            assertTrue(logOutAs(families, 1, 6), "177's logout, opcode 6");
            families.closeChannel(2);
            assertNotNull(families.closed(2, WAIT), "a CLOSE answered");
            // A CLOSE is the client's leaving, as a socket its client closes (RSCConnectionHandler.java:137-151): the player
            // is not held, so an open within the hold logs in afresh rather than reattaching.
            TestBotLink.Opened ivyAgain = openRetryingAs(families, 2, world, 69, "Ivy");
            assertEquals(BotWire.OK, ivyAgain.status(), "Ivy opens again: " + ivyAgain);
            assertTrue(joined(families, 2), "joined");
            log = logWith(server, "login name=Ivy", 2);
            assertEquals(2, count(log, "login name=Ivy"), "a closed channel's player left at once and joined again");
            assertEquals(0, count(log, "reattach name=Ivy"), "never held for a reattach");

            for (TestBotLink l : new TestBotLink[] {three, four, a, b, bare, zipped, stranger, old, families}) {
                l.close();
            }
        } finally {
            server.close();
        }
    }

    /** Asks to log out once a second until the confirm comes and the server closes the channel. */
    private static boolean logOut(TestBotLink l, int channel) throws Exception {
        for (int i = 0; i < 15; i++) {
            l.packet(channel, LOGOUT);
            if (l.await(channel, LOGGED_OUT, Duration.ofSeconds(1)) != null) {
                TestBotLink.Closed c = l.closed(channel, WAIT);
                return c != null && c.reason() == BotWire.BY_SERVER;
            }
        }
        return false;
    }

    /** Whether {@code channel} is sent three game frames, each within {@link #WAIT}: its join's. */
    private static boolean joined(TestBotLink l, int channel) throws Exception {
        for (int n = 0; n < 3; n++) {
            if (l.frame(channel, WAIT) == null) {
                return false;
            }
        }
        return true;
    }

    /** Waits until {@code l} has read {@code n} batches. */
    private static void batchesAtLeast(TestBotLink l, int n, String what) throws Exception {
        long deadline = System.nanoTime() + WAIT.toNanos();
        while (l.batches() < n) {
            assertTrue(System.nanoTime() < deadline, what + ": " + l.batches() + " of " + n + " batches in " + WAIT);
            Thread.sleep(20);
        }
    }

    /** Asks to log out with {@code opcode} once a second until the server closes the channel. */
    private static boolean logOutAs(TestBotLink l, int channel, int opcode) throws Exception {
        for (int i = 0; i < 15; i++) {
            l.packet(channel, opcode);
            TestBotLink.Closed c = l.closed(channel, Duration.ofSeconds(1));
            if (c != null) {
                return c.reason() == BotWire.BY_SERVER;
            }
        }
        return false;
    }

    /** An open, again while the account's last session is still on its way out (4). */
    private static TestBotLink.Opened openRetrying(TestBotLink l, int channel, int world, String name) throws Exception {
        return openRetryingAs(l, channel, world, CUSTOM, name);
    }

    private static TestBotLink.Opened openRetryingAs(TestBotLink l, int channel, int world, int version, String name)
            throws Exception {
        TestBotLink.Opened o = null;
        for (int i = 0; i < 60; i++) {
            l.open(channel, world, version, name);
            o = l.opened(channel, WAIT);
            if (o == null || o.status() == BotWire.OK || !(o.status() == BotWire.REFUSED && o.code() == 4
                    || o.status() == BotWire.THROTTLED)) {
                return o;
            }
            Thread.sleep(250);
        }
        return o;
    }

    /** The server's log once it holds {@code n} lines of {@code text}: its writer is behind the game thread. */
    private static String logWith(GameServer server, String text, int n) throws Exception {
        long deadline = System.nanoTime() + WAIT.toNanos();
        while (true) {
            String log = Files.readString(Path.of(server.logFile()));
            if (count(log, text) >= n || System.nanoTime() >= deadline) {
                return log;
            }
            Thread.sleep(20);
        }
    }

    private static int count(String log, String text) {
        int n = 0;
        for (int at = log.indexOf(text); at >= 0; at = log.indexOf(text, at + 1)) {
            n++;
        }
        return n;
    }

    /**
     * Each account made, every one but {@link #STRANGER} then moved to the first one's user, and that user's launcher
     * session token minted straight into the token store: its text.
     */
    private static String accounts(Path dataRoot, Database.Config database) throws Exception {
        String conf = "uranium.conf";
        ServerConfig config = ConfigParser.parse(ConfSettings.empty().read(dataRoot.resolve("connections.conf"))
                .read(dataRoot.resolve(conf)), dataRoot, conf);
        SkillTable skills = SkillTable.of(config);
        String hash = BCrypt.hashpw("password1", BCrypt.gensalt(10, Streams.seeded(1).stream("bcrypt-salt", 0)));
        try (OneWorld.Offline offline = OneWorld.offline(database)) {
            for (String name : java.util.stream.Stream.concat(java.util.Arrays.stream(NAMES), java.util.stream.Stream.of(STRANGER))
                    .toList()) {
                offline.store().create(new NewCharacter(name, hash, "127.0.0.1", "127.0.0.1", 10, 120, 648, 1_000, name.equals(FIRST) ? 0 : 1,
                        skills.minLevels().clone(), skills.newXp())).join();
            }
        }
        String token = SessionTokens.mint(new SecureRandom());
        try (Connection c = DriverManager.getConnection(database.url(), database.user(), database.password())) {
            try (PreparedStatement p = c.prepareStatement("UPDATE accounts SET user_id = (SELECT user_id FROM accounts WHERE"
                    + " lower(username) = lower(?)) WHERE lower(username) <> lower(?)")) {
                p.setString(1, NAMES[0]);
                p.setString(2, STRANGER);
                assertEquals(NAMES.length, p.executeUpdate());
            }
            try (PreparedStatement p = c.prepareStatement("UPDATE users SET online_limit = 100")) {
                p.executeUpdate();
            }
            try (PreparedStatement p = c.prepareStatement("INSERT INTO session_tokens (token_hash, kind, user_id, created_ms, expires_ms,"
                    + " idle_ms) SELECT ?, 'launcher', a.user_id, 0, 9000000000000, 600000 FROM accounts a WHERE lower(a.username) = lower(?)")) {
                p.setBytes(1, SessionTokens.digest(token));
                p.setString(2, NAMES[0]);
                assertEquals(1, p.executeUpdate(), "the session");
            }
        }
        return token;
    }

    @Test
    void bot_channel_logins_are_not_held_to_the_login_read_rate(@TempDir Path dir) throws Exception {
        Path dataRoot = TestInputs.dataRoot();
        Database.Config database = TestPostgres.scratch("botreads");
        String session = accounts(dataRoot, database);
        int botPort = HeldPort.forTheJvm();
        // Two login reads a second from a host: twice max_logins_per_second, above login_reads_per_second.
        GameServer server = boot(dir, dataRoot, database, botPort, HeldPort.forTheJvm(), Map.of("login_reads_per_second", "1",
                "max_logins_per_second", "1", "bot_transport_max_players_per_ip", "10"));
        try {
            server.startLiveTicks();
            TestBotLink l = TestBotLink.tcp(botPort, "127.0.0.2", session);
            TestBotLink.Welcome w = l.welcome(WAIT);
            assertNotNull(w);
            for (int i = 0; i < 4; i++) {
                l.open(i, w.worlds().getFirst(), CUSTOM, NAMES[i]);
            }
            int ok = 0;
            for (int i = 0; i < 4; i++) {
                TestBotLink.Opened o = l.opened(i, WAIT);
                assertNotNull(o, "open " + i + " answered");
                ok += o.status() == BotWire.OK ? 1 : 0;
            }
            // Token opens are held to no login rate (D-bot-logins).
            assertEquals(4, ok, "every open let in, past max_logins_per_second");
            assertTrue(!Files.readString(Path.of(server.logFile())).contains("past login_reads_per_second"),
                    "four logins in a tick from one host, every one read");
        } finally {
            server.close();
        }
    }

    /**
     * With {@code password_logins} off a game password logs no one in, answered as a wrong password, as does a session
     * token on the game port, while a bot channel opens its user's character as ever.
     * A deliberate deviation (design §2, D-password-logins).
     */
    @Test
    void with_password_logins_off_only_a_bot_channel_logs_in(@TempDir Path dir) throws Exception {
        Path dataRoot = TestInputs.dataRoot();
        Database.Config database = TestPostgres.scratch("nopasswords");
        String session = accounts(dataRoot, database);
        int botPort = HeldPort.forTheJvm();
        GameServer server = boot(dir, dataRoot, database, botPort, HeldPort.forTheJvm(), Map.of("password_logins", "false"));
        RsaKeys keys = RsaKeys.load(dataRoot);
        try {
            server.startLiveTicks();
            assertEquals(3, gameLogin(server, "Alice", "password1", keys), "the game password is a wrong password");
            assertEquals(3, gameLogin(server, "Nobody", "password1", keys), "a name of no account, as ever");
            try (Socket s = new Socket(InetAddress.getByName("127.0.0.1"), server.port())) {
                s.setSoTimeout(15_000);
                assertEquals(3, login(s, "Alice", session, keys), "a session token on the game port is a wrong password");
            }
            TestBotLink l = TestBotLink.tcp(botPort, "127.0.0.1", session);
            TestBotLink.Welcome w = l.welcome(WAIT);
            assertNotNull(w);
            l.open(0, w.worlds().getFirst(), CUSTOM, "Bob");
            assertEquals(BotWire.OK, l.opened(0, WAIT).status(), "a bot channel opens its user's character");
        } finally {
            server.close();
        }
    }

    /**
     * Password changes in game: never on a fastrsc link, even with every switch on, and on no connection under {@code
     * password_changes} off, each refused as upstream refuses a change it does not queue, nothing changed and nothing sent
     * (SecuritySettingsHandler.java:29-37). A deliberate deviation (design §2, D-password-changes).
     */
    static class PasswordChanges {

        @Test
        void a_link_changes_no_password_and_is_sent_no_screen_with_every_switch_on(@TempDir Path dir) throws Exception {
            Path dataRoot = TestInputs.dataRoot();
            Database.Config database = TestPostgres.scratch("linkchanges");
            String session = accounts(dataRoot, database);
            int botPort = HeldPort.forTheJvm();
            GameServer server = boot(dir, dataRoot, database, botPort, HeldPort.forTheJvm(), Map.of("password_logins", "true",
                    "password_changes", "true", "want_packet_register", "true", "upstream_websocket", "true",
                    "account_recovery", "true", "security_change_interval_seconds", "0"));
            RsaKeys keys = RsaKeys.load(dataRoot);
            try {
                server.startLiveTicks();
                TestBotLink l = TestBotLink.tcp(botPort, "127.0.0.1", session);
                TestBotLink.Welcome w = l.welcome(WAIT);
                assertNotNull(w);
                l.open(0, w.worlds().getFirst(), CUSTOM, "Bob");
                assertEquals(BotWire.OK, l.opened(0, WAIT).status());
                Player bob = until(server, () -> server.online("Bob"));
                assertTrue(server.call(() -> bob.linked, 10_000));
                l.packet(0, 25, "password1\nnewpass1\n".getBytes(StandardCharsets.ISO_8859_1));
                until(server, () -> server.world().gameTime() - bob.currentLogin > 2000 ? Boolean.TRUE : null);
                l.packet(0, 197);
                l.packet(0, 247);
                boolean flipped = !server.call(() -> bob.gameSettings[0], 10_000);
                l.packet(0, 111, (byte) 0, (byte) (flipped ? 1 : 0));

                // The same change by a socket's player of another user is made: the switches are on.
                try (Socket s = new Socket(InetAddress.getByName("127.0.0.1"), server.port())) {
                    s.setSoTimeout(15_000);
                    assertEquals(0x40, login(s, STRANGER, "password1", keys) & 0x40);
                    until(server, () -> server.online(STRANGER));
                    s.getOutputStream().write(LoginLimitsTest.frame(25, "password1\nnewpass1\n".getBytes(StandardCharsets.ISO_8859_1)));
                    s.getOutputStream().flush();
                    untilTrue(() -> BCrypt.checkpw("newpass1", server.storeForTest().loginData(STRANGER).join().orElseThrow().password()));
                }
                // A game setting sent after them, so each was handled once it has changed.
                until(server, () -> bob.gameSettings[0] == flipped ? Boolean.TRUE : null);
                assertTrue(!server.call(() -> bob.attributes.containsKey("CHANGE_PASS_at"), 10_000), "refused before the change is asked");
                assertTrue(BCrypt.checkpw("password1", server.storeForTest().loginData("Bob").join().orElseThrow().password()),
                        "the link's player's password is unchanged");
                assertTrue(!server.call(() -> bob.changingRecovery || bob.changingDetails, 10_000), "no screen was sent");
                assertTrue(server.call(() -> server.online("Bob") == bob, 10_000), "the link's player plays on");
            } finally {
                server.close();
            }
        }

        @Test
        void with_password_changes_off_a_socket_changes_no_password(@TempDir Path dir) throws Exception {
            Path dataRoot = TestInputs.dataRoot();
            Database.Config database = TestPostgres.scratch("nochanges");
            accounts(dataRoot, database);
            GameServer server = boot(dir, dataRoot, database, HeldPort.forTheJvm(), HeldPort.forTheJvm(), Map.of("password_changes", "false",
                    "security_change_interval_seconds", "0"));
            RsaKeys keys = RsaKeys.load(dataRoot);
            try {
                server.startLiveTicks();
                try (Socket s = new Socket(InetAddress.getByName("127.0.0.1"), server.port())) {
                    s.setSoTimeout(15_000);
                    assertEquals(0x40, login(s, STRANGER, "password1", keys) & 0x40);
                    Player p = until(server, () -> server.online(STRANGER));
                    s.getOutputStream().write(LoginLimitsTest.frame(25, "password1\nnewpass1\n".getBytes(StandardCharsets.ISO_8859_1)));
                    boolean flipped = !server.call(() -> p.gameSettings[0], 10_000);
                    s.getOutputStream().write(LoginLimitsTest.frame(111, (byte) 0, (byte) (flipped ? 1 : 0)));
                    s.getOutputStream().flush();
                    until(server, () -> p.gameSettings[0] == flipped ? Boolean.TRUE : null);
                    assertTrue(!server.call(() -> p.attributes.containsKey("CHANGE_PASS_at"), 10_000), "refused before the change is asked");
                    assertTrue(BCrypt.checkpw("password1", server.storeForTest().loginData(STRANGER).join().orElseThrow().password()));
                    assertTrue(server.call(() -> server.online(STRANGER) != null, 10_000), "the player plays on");
                }
            } finally {
                server.close();
            }
        }
    }

    private static <T> T until(GameServer server, Callable<T> probe) throws Exception {
        long deadline = System.nanoTime() + 15_000_000_000L;
        while (System.nanoTime() < deadline) {
            T t = server.call(probe, 10_000);
            if (t != null) {
                return t;
            }
            Thread.sleep(20);
        }
        throw new AssertionError("never happened");
    }

    private static void untilTrue(Callable<Boolean> probe) throws Exception {
        long deadline = System.nanoTime() + 15_000_000_000L;
        while (System.nanoTime() < deadline) {
            if (probe.call()) {
                return;
            }
            Thread.sleep(50);
        }
        throw new AssertionError("never happened");
    }

    /** A custom client's login on the game port from 127.0.0.1, its connection closed after the answer. */
    private static int gameLogin(GameServer server, String name, String password, RsaKeys keys) throws IOException {
        try (Socket s = new Socket(InetAddress.getByName("127.0.0.1"), server.port())) {
            s.setSoTimeout(15_000);
            return login(s, name, password, keys);
        }
    }

    /** The session id read, then a custom client's login sent: the answer. */
    private static int login(Socket s, String name, String password, RsaKeys keys) throws IOException {
        new java.io.DataInputStream(s.getInputStream()).readFully(new byte[4]);
        s.getOutputStream().write(LoginLimitsTest.loginFrame(name, password, keys));
        s.getOutputStream().flush();
        return s.getInputStream().read();
    }

    /** The JVM's WebSocket endpoint's path, {@code fastrsc_websocket_name}'s. */
    private static final String ENDPOINT = "/ws/bots-1";

    /** A world on its own whose links are on {@code botPort} over TCP and on {@code wsPort}, the JVM's WebSocket endpoint. */
    private static GameServer boot(Path dir, Path dataRoot, Database.Config database, int botPort, int wsPort) throws IOException {
        return boot(dir, dataRoot, database, botPort, wsPort, Map.of());
    }

    private static GameServer boot(Path dir, Path dataRoot, Database.Config database, int botPort, int wsPort, Map<String, String> more)
            throws IOException {
        Path cert = dir.resolve("cert.pem");
        Path key = dir.resolve("key.pem");
        try (InputStream c = BotTransportLiveTest.class.getResourceAsStream("net/cert.pem");
                InputStream k = BotTransportLiveTest.class.getResourceAsStream("net/key.pem")) {
            Files.write(cert, c.readAllBytes());
            Files.write(key, k.readAllBytes());
        }
        Map<String, String> overrides = new TreeMap<>(Map.of("store_host", TestPostgres.host(), "store_database", TestPostgres.name(database),
                "server_port", "0", "server_name", "bots", "session_id_sender_timer", "0", "want_feature_websockets", "true",
                "ws_server_port", Integer.toString(HeldPort.forTheJvm()), "enforce_custom_client_version", "false"));
        overrides.put("max_logins_per_second", "1000");
        overrides.put("max_connections_per_second", "1000");
        overrides.put("ssl_server_cert_path", cert.toString());
        overrides.put("ssl_server_key_path", key.toString());
        overrides.put("fastrsc_websocket", "true");
        overrides.put("fastrsc_websocket_port", Integer.toString(wsPort));
        overrides.put("fastrsc_websocket_name", "bots-1");
        overrides.put("bot_transport_port", Integer.toString(botPort));
        overrides.put("bot_transport_max_links_per_ip", "2");
        overrides.put("bot_transport_max_players_per_ip", "2");
        overrides.put("trusted_proxies", "127.0.0.1");
        overrides.put("client_address_headers", "CF-Connecting-IP");
        overrides.putAll(more);
        return GameServer.boot(WorldHost.onItsOwn(), dataRoot, "uranium.conf", overrides, dir.resolve("logs"));
    }
}
