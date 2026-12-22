package fastrsc.server;

import static org.junit.jupiter.api.Assertions.assertArrayEquals;
import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertNotEquals;
import static org.junit.jupiter.api.Assertions.assertSame;
import static org.junit.jupiter.api.Assertions.assertTrue;

import fastrsc.server.model.Npc;
import fastrsc.server.model.player.Item;
import fastrsc.server.model.player.Player;
import fastrsc.server.protocol.HostedDecoder;
import fastrsc.server.protocol.HostedFacts;
import fastrsc.server.protocol.HostedGenerator;
import java.io.ByteArrayOutputStream;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.List;
import java.util.Map;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

/**
 * One character played from several sessions at once (docs/hosted-engine.md §11): a client attaching to a hosted bot's
 * character is sent its state and its view, sees the bot's moves and has its own applied; either session leaving leaves
 * the other playing; a logout from one logs every one out, or is refused for all; every session dropped leaves the
 * character as a lost connection does, and a session attaching then takes it back; the sessions are bounded, a 235
 * client's login of a character in the world and a login on another world are refused, a session attaching while the
 * character sleeps is sent the word it sleeps on, none drawn anew, and a run with attaches, a sleep and detaches runs
 * again to the same bytes.
 * A deliberate deviation (design §2, D-attach). Needs {@code -Dfastrsc.dataRoot}.
 */
class MultiSessionTest {

    private static final long SEED = 11;
    private static final String SHARED = "shared";
    private static final String HUMAN = "human";
    /** {@code NpcId.MAN}. */
    private static final int MAN = 11;
    private static final int COINS = 10;
    private static final int HITS = 3;
    private static final Map<String, String> SESSIONS = Map.of("sessions_per_character", "4");
    private static final List<SteppedWorld.Character> CHARACTERS = List.of(new SteppedWorld.Character(SHARED, 120, 648));

    private static Player player(SteppedWorld w) {
        return w.server.world().onlinePlayer.apply(fastrsc.server.login.Logins.usernameToHash(SHARED));
    }

    private static boolean in(SteppedWorld w) throws Exception {
        return w.call(() -> {
            Player p = player(w);
            return p != null && p.loggedIn;
        });
    }

    private static int[] at(SteppedWorld w) throws Exception {
        return w.call(() -> new int[] {player(w).x, player(w).y});
    }

    /** The custom client's frames on socket {@code name}, past its login answer. */
    private static List<HostedFacts.Frame> frames(SteppedWorld w, String name) {
        byte[] all = ((SteppedWorld.SocketClient) w.client(name)).all();
        return HostedFacts.frames(all, 1, all.length);
    }

    /** The body of the last frame of {@code opcode} socket {@code name} was sent; null for none. */
    private static byte[] last(SteppedWorld w, String name, int opcode) {
        byte[] body = null;
        for (HostedFacts.Frame f : frames(w, name)) {
            if (f.op() == opcode) {
                body = f.body();
            }
        }
        return body;
    }

    private static boolean sent(SteppedWorld w, String name, int opcode) {
        return frames(w, name).stream().anyMatch(f -> f.op() == opcode);
    }

    /** The viewer's own tile in the last player update socket {@code name} was sent. */
    private static int[] seen(SteppedWorld w, String name) {
        HostedFacts.Frame last = null;
        for (HostedFacts.Frame f : frames(w, name)) {
            if (f.op() == 191) {
                last = f;
            }
        }
        assertTrue(last != null, name + " was sent a player update");
        long bits = 0;
        for (int i = 0; i < 3; i++) {
            bits = bits << 8 | last.body()[i] & 0xFF;
        }
        return new int[] {(int) (bits >>> 13), (int) (bits & 0x1FFF)};
    }

    /** Whether seat {@code name}'s records of the last tick hold one of {@code kind}. */
    private static boolean told(SteppedWorld w, String name, int kind) {
        SteppedWorld.Seat s = (SteppedWorld.Seat) w.client(name);
        return HostedFacts.frames(s.records.getLast()).stream().anyMatch(f -> f.op() == kind);
    }

    /** Each of {@code names}' keepalive, then a tick. */
    private static void step(SteppedWorld w, String... names) throws Exception {
        for (String n : names) {
            w.heartbeat(n);
        }
        w.step();
    }

    /** The bot's seat in, then the ten seconds a logout is refused for after the world's start. */
    private static SteppedWorld botIn(Path dir, Map<String, String> overrides) throws Exception {
        SteppedWorld w = SteppedWorld.boot(dir, SEED, overrides, CHARACTERS);
        try {
            w.login(SHARED, true);
            w.loginAll(20);
            for (int i = 0; i < 20; i++) {
                step(w, SHARED);
            }
            w.controls();
        } catch (Exception | Error e) {
            w.close();
            throw e;
        }
        return w;
    }

    /** A custom client's player in, then the ten seconds a logout is refused for after the world's start. */
    private static SteppedWorld clientIn(Path dir, Map<String, String> overrides) throws Exception {
        SteppedWorld w = SteppedWorld.boot(dir, SEED, overrides, CHARACTERS);
        try {
            w.login(SHARED, false);
            w.loginAll(20);
            for (int i = 0; i < 20; i++) {
                step(w, SHARED);
            }
        } catch (Exception | Error e) {
            w.close();
            throw e;
        }
        return w;
    }

    /** The character asleep, its word drawn. */
    private static void sleep(SteppedWorld w) throws Exception {
        w.call(() -> {
            w.server.world().sleep.enterSleep(player(w));
            return null;
        });
    }

    /** The sleep word streams drawn in {@code t}, with their counters, as its digest has them. */
    private static List<String> sleepDraws(SteppedWorld.Tick t) {
        return SteppedWorld.digestOf(t.digest()).stream().filter(l -> l.startsWith("sleepword/")).toList();
    }

    /** The login answer socket {@code name} was sent, the world stepped until it was; -1 for none. */
    private static int answer(SteppedWorld w, String name, String... others) throws Exception {
        SteppedWorld.SocketClient c = (SteppedWorld.SocketClient) w.client(name);
        for (int i = 0; i < 10 && c.all().length == 0; i++) {
            step(w, others);
        }
        return c.all().length == 0 ? -1 : c.all()[0];
    }

    /** A custom client attaching to the character as {@code name}, its login answered and its state sent. */
    private static void attach(SteppedWorld w, String name, String... others) throws Exception {
        w.attach(name, SHARED, false);
        for (int i = 0; i < 10 && !sentState(w, name); i++) {
            step(w, others);
        }
        assertTrue(sentState(w, name), name + " attached and was sent the character's state");
    }

    private static boolean sentState(SteppedWorld w, String name) {
        byte[] all = ((SteppedWorld.SocketClient) w.client(name)).all();
        return all.length > 1 && sent(w, name, 25) && sent(w, name, 191);
    }

    private static Npc fight(SteppedWorld w) throws Exception {
        return w.call(() -> {
            Player p = player(w);
            // Strong enough to outlast the man for as long as a test fights it.
            p.level[HITS] = 99;
            p.maxLevel[HITS] = 99;
            Npc n = DragonBreathLiveTest.besideNpc(w.server.world(), p, MAN);
            w.server.combatForTest().startCombat(p, n);
            return n;
        });
    }

    @Test
    void aClientAttachingToAHostedCharacterGetsItsStateSeesTheBotAndPlaysIt(@TempDir Path dir) throws Exception {
        try (SteppedWorld w = botIn(dir, SESSIONS)) {
            Player before = w.call(() -> player(w));
            w.call(() -> player(w).inventory.add(new Item(COINS, 5, false, false)));
            attach(w, HUMAN, SHARED);
            byte[] all = ((SteppedWorld.SocketClient) w.client(HUMAN)).all();
            assertNotEquals(4, all[0], "answered as a login, not as already logged in");
            assertTrue(sent(w, HUMAN, 53), "sent the inventory");
            assertTrue(w.sessions.stream().anyMatch(s -> s.startsWith("attach ")), "the attach in the inbound log");
            assertSame(before, w.call(() -> player(w)), "the same player");
            assertEquals(1, w.online().size(), "one character");
            assertTrue(w.call(() -> player(w).hosted), "still played as the bot's");

            w.walk(SHARED, 123, 648);
            for (int i = 0; i < 10 && at(w)[0] != 123; i++) {
                step(w, SHARED, HUMAN);
            }
            step(w, SHARED, HUMAN);
            assertEquals(123, at(w)[0], "the bot's walk applied");
            assertEquals(List.of(123, 648), List.of(seen(w, HUMAN)[0], seen(w, HUMAN)[1]), "the client sees where the bot walked");

            w.walk(HUMAN, 121, 646);
            for (int i = 0; i < 10 && at(w)[1] != 646; i++) {
                step(w, SHARED, HUMAN);
            }
            assertEquals(List.of(121, 646), List.of(at(w)[0], at(w)[1]), "the client's walk applied");
            w.call(() -> {
                var world = w.server.world();
                fastrsc.server.model.GroundItem g = new fastrsc.server.model.GroundItem(COINS, 3, false, 0, world.gameTime(), 121, 646, null);
                world.ground.add(g);
                world.regions.add(g);
                return null;
            });
            w.take(HUMAN, 121, 646, COINS);
            boolean told = false;
            for (int i = 0; i < 5 && !told; i++) {
                step(w, SHARED, HUMAN);
                told = told(w, SHARED, HostedGenerator.INVENTORY_ITEM) || told(w, SHARED, HostedGenerator.INVENTORY);
            }
            assertTrue(told, "the seat told of the client's take");
            assertTrue(sent(w, HUMAN, 90), "and the client");
        }
    }

    @Test
    void theBotLeavingLeavesTheClientPlayingAndItsLeavingLogsOut(@TempDir Path dir) throws Exception {
        try (SteppedWorld w = botIn(dir, SESSIONS)) {
            attach(w, HUMAN, SHARED);
            w.closeSeat(SHARED);
            for (int i = 0; i < 5 && w.sessions.stream().noneMatch(s -> s.startsWith("detach ")); i++) {
                step(w, HUMAN);
            }
            assertTrue(w.sessions.stream().anyMatch(s -> s.startsWith("detach ")), "the seat let go of, in the inbound log");
            for (int i = 0; i < 5; i++) {
                step(w, HUMAN);
                assertTrue(in(w), "the client plays on, tick " + i);
            }
            assertFalse(w.call(() -> player(w).hosted), "played as the client's now");
            w.walk(HUMAN, 121, 646);
            for (int i = 0; i < 10 && at(w)[1] != 646; i++) {
                step(w, HUMAN);
            }
            assertEquals(List.of(121, 646), List.of(at(w)[0], at(w)[1]), "the client's walk applied");

            w.drop(HUMAN);
            int left = -1;
            for (int i = 0; i < 200 && left < 0; i++) {
                w.step();
                if (!in(w)) {
                    left = i;
                }
            }
            assertTrue(left >= 0, "the last session's loss logs the character out as a lost connection does");
        }
    }

    @Test
    void aLogoutFromOneSessionLogsEverySessionOut(@TempDir Path dir) throws Exception {
        try (SteppedWorld w = botIn(dir, SESSIONS)) {
            attach(w, HUMAN, SHARED);
            int seat = w.seat(SHARED);
            w.heartbeat(SHARED);
            ((SteppedWorld.SocketClient) w.client(HUMAN)).send(LiveLoadTest.frame(102));
            w.step();
            assertTrue(told(w, SHARED, HostedGenerator.LOGOUT), "the seat told of the logout");
            assertTrue(sent(w, HUMAN, 4), "the client sent the logout");
            assertTrue(((SteppedWorld.SocketClient) w.client(HUMAN)).closedWithin(10_000), "the client's connection closed");
            w.forget(HUMAN);
            List<String> controls = new ArrayList<>(w.controls());
            for (int i = 0; i < 5 && controls.isEmpty(); i++) {
                w.step();
                controls.addAll(w.controls());
            }
            assertTrue(controls.contains("CLOSED " + seat + " 1"), "the seat closed as logged out: " + controls);
            for (int i = 0; i < 10 && in(w); i++) {
                w.step();
            }
            assertFalse(in(w), "the character gone");
        }
    }

    @Test
    void aLogoutRefusedInAFightLeavesEverySession(@TempDir Path dir) throws Exception {
        try (SteppedWorld w = botIn(dir, SESSIONS)) {
            attach(w, HUMAN, SHARED);
            fight(w);
            step(w, SHARED, HUMAN);
            int seat = w.seat(SHARED);
            w.heartbeat(HUMAN);
            w.command(SHARED, HostedDecoder.LOGOUT, new byte[0]);
            w.step();
            assertTrue(told(w, SHARED, HostedGenerator.CANT_LOGOUT), "the seat told the logout is refused");
            assertTrue(sent(w, HUMAN, 183), "the client told the logout is refused");
            for (int i = 0; i < 5; i++) {
                step(w, SHARED, HUMAN);
            }
            assertFalse(w.controls().stream().anyMatch(c -> c.startsWith("CLOSED " + seat + " ")), "the seat stays");
            assertFalse(((SteppedWorld.SocketClient) w.client(HUMAN)).closedWithin(100), "the client stays");
            assertTrue(in(w), "the character stays");
            assertFalse(sent(w, HUMAN, 4), "no logout sent");
        }
    }

    @Test
    void everySessionDroppedMidFightLeavesTheCharacterUntilTheFightAndTheTimeOutEnd(@TempDir Path dir) throws Exception {
        try (SteppedWorld w = botIn(dir, SESSIONS)) {
            attach(w, HUMAN, SHARED);
            Npc man = fight(w);
            step(w, SHARED, HUMAN);
            w.closeSeat(SHARED);
            w.drop(HUMAN);
            for (int i = 0; i < 10; i++) {
                w.step();
                assertTrue(in(w), "the character stays while it fights, tick " + i);
            }
            assertTrue(w.call(() -> player(w).connectionClosed), "its last session gone");
            w.call(() -> {
                w.server.combatForTest().damage(man, 100);
                return null;
            });
            int left = -1;
            for (int i = 0; i < 200 && left < 0; i++) {
                w.step();
                if (!in(w)) {
                    left = i;
                }
            }
            assertTrue(left >= 0, "the character left once its fight was over and its connection timed out");
        }
    }

    @Test
    void aSessionAttachingAfterEveryOneDroppedTakesTheCharacterBack(@TempDir Path dir) throws Exception {
        try (SteppedWorld w = botIn(dir, SESSIONS)) {
            attach(w, HUMAN, SHARED);
            Player before = w.call(() -> player(w));
            Npc man = fight(w);
            step(w, SHARED, HUMAN);
            w.closeSeat(SHARED);
            w.drop(HUMAN);
            for (int i = 0; i < 10 && !w.call(() -> player(w).connectionClosed); i++) {
                w.step();
            }
            assertTrue(w.call(() -> player(w).connectionClosed), "its last session gone");
            attach(w, "back");
            assertSame(before, w.call(() -> player(w)), "the same player, taken back");
            assertFalse(w.call(() -> player(w).connectionClosed || player(w).unregistering), "its wait to leave ended");
            w.call(() -> {
                w.server.combatForTest().damage(man, 100);
                return null;
            });
            for (int i = 0; i < 200; i++) {
                step(w, "back");
            }
            assertTrue(in(w), "the character stays, played from the session that came back");
            // The fight put the character beside a man: a step from where it stands.
            int[] from = at(w);
            w.walk("back", from[0], from[1] + 1);
            for (int i = 0; i < 10 && at(w)[1] == from[1]; i++) {
                step(w, "back");
            }
            assertEquals(List.of(from[0], from[1] + 1), List.of(at(w)[0], at(w)[1]), "the new session's walk applied");
        }
    }

    @Test
    void theSessionsOfACharacterAreBounded(@TempDir Path dir) throws Exception {
        try (SteppedWorld w = botIn(dir, Map.of("sessions_per_character", "2"))) {
            attach(w, HUMAN, SHARED);
            w.attach("third", SHARED, false);
            for (int i = 0; i < 10 && ((SteppedWorld.SocketClient) w.client("third")).all().length == 0; i++) {
                step(w, SHARED, HUMAN);
            }
            assertEquals(4, ((SteppedWorld.SocketClient) w.client("third")).all()[0], "a session past the bound refused as already logged in");
        }
        try (SteppedWorld w = botIn(dir.resolve("one"), Map.of())) {
            w.attach(HUMAN, SHARED, false);
            for (int i = 0; i < 10 && ((SteppedWorld.SocketClient) w.client(HUMAN)).all().length == 0; i++) {
                step(w, SHARED);
            }
            assertEquals(4, ((SteppedWorld.SocketClient) w.client(HUMAN)).all()[0], "one session a character unless set");
        }
    }

    @Test
    void aLoginOfA235ClientToACharacterInTheWorldIsRefusedAsAlreadyLoggedIn(@TempDir Path dir) throws Exception {
        // ACCOUNT_LOGGEDIN, 4, as a login of version 93 or later is answered it.
        int loggedIn = fastrsc.server.login.Logins.legacyCode(4);
        try (SteppedWorld w = botIn(dir, SESSIONS)) {
            attach(w, HUMAN, SHARED);
            w.login235("authentic", SHARED);
            assertEquals(loggedIn, answer(w, "authentic", SHARED, HUMAN), "beside a seat and a custom client");
            assertEquals(1, w.call(() -> player(w).attached.size()), "the custom client alone attached");
        }
        try (SteppedWorld w = SteppedWorld.boot(dir.resolve("authentic"), SEED, SESSIONS, CHARACTERS)) {
            w.login235("first", SHARED);
            for (int i = 0; i < 20 && !in(w); i++) {
                w.step();
            }
            assertTrue(in(w), "a 235 client plays the character");
            w.login235("second", SHARED);
            for (int i = 0; i < 10 && ((SteppedWorld.SocketClient) w.client("second")).all().length == 0; i++) {
                w.step();
            }
            assertEquals(loggedIn, ((SteppedWorld.SocketClient) w.client("second")).all()[0], "beside a 235 client");
            w.attach(HUMAN, SHARED, false);
            for (int i = 0; i < 10 && ((SteppedWorld.SocketClient) w.client(HUMAN)).all().length == 0; i++) {
                w.step();
            }
            assertEquals(4, ((SteppedWorld.SocketClient) w.client(HUMAN)).all()[0], "a custom client beside a 235 client");
            assertTrue(w.call(() -> player(w).attached.isEmpty()), "nothing attached");
        }
    }

    @Test
    void aSessionAttachingWhileTheCharacterSleepsIsSentTheWordItSleepsOn(@TempDir Path dir) throws Exception {
        try (SteppedWorld w = clientIn(dir, SESSIONS)) {
            sleep(w);
            for (int i = 0; i < 5 && last(w, SHARED, 117) == null; i++) {
                step(w, SHARED);
            }
            byte[] png = last(w, SHARED, 117);
            assertTrue(png != null && png.length > 8 && png[1] == 'P', "the custom client sent its word's PNG");
            String word = w.call(() -> player(w).sleepword);
            assertFalse(w.ticks.stream().allMatch(t -> sleepDraws(t).isEmpty()), "the word drawn, in the digest's streams");
            int from = w.ticks.size();
            int firstSeen = frames(w, SHARED).size();

            attach(w, HUMAN, SHARED);
            step(w, SHARED, HUMAN);
            assertArrayEquals(png, last(w, HUMAN, 117), "a client attaching sent the same picture");
            assertTrue(sent(w, HUMAN, 244), "and the sleep screen's fatigue");
            assertEquals(word, w.call(() -> player(w).sleepword), "the same word");
            assertTrue(w.ticks.subList(from, w.ticks.size()).stream().allMatch(t -> sleepDraws(t).isEmpty()), "no word drawn anew");
            assertFalse(frames(w, SHARED).subList(firstSeen, frames(w, SHARED).size()).stream().anyMatch(f -> f.op() == 117),
                    "nothing sent again to the session that slept");
        }
    }

    @Test
    void aLoginOnAnotherWorldIsRefused(@TempDir Path dir) throws Exception {
        try (SteppedWorld w = botIn(dir, SESSIONS)) {
            attach(w, HUMAN, SHARED);
            // Another world of the realm, on the same database, claiming the character's session as its login would.
            try (fastrsc.backbone.Deployment d = new fastrsc.backbone.Deployment(fastrsc.backbone.Database.open(w.database),
                    new fastrsc.backbone.bus.NoBus(fastrsc.backbone.bus.Endpoint.Mode.LIVE), java.time.Duration.ofDays(1),
                    java.time.Duration.ofDays(1));
                    fastrsc.backbone.WorldNode node = d.register(2, "other", fastrsc.backbone.OneWorld.REALM, true);
                    fastrsc.backbone.store.PgCharacterStore store = new fastrsc.backbone.store.PgCharacterStore(node, null, 1)) {
                var row = store.load(SHARED).join().orElseThrow();
                assertTrue(store.claim(row).join().isEmpty(), "another world's claim of the character refused: already logged in");
            }
            step(w, SHARED, HUMAN);
            assertTrue(in(w), "the character stays on its world");
        }
    }

    private record Run(List<String> human, List<String> back, List<String> seat, List<List<String>> digests, List<String> sessions) {}

    private static Run run(Path dir) throws Exception {
        try (SteppedWorld w = botIn(dir, SESSIONS)) {
            int from = w.ticks.size();
            attach(w, HUMAN, SHARED);
            w.walk(SHARED, 123, 648);
            for (int i = 0; i < 5; i++) {
                step(w, SHARED, HUMAN);
            }
            w.walk(HUMAN, 121, 646);
            for (int i = 0; i < 5; i++) {
                step(w, SHARED, HUMAN);
            }
            ByteArrayOutputStream records = new ByteArrayOutputStream();
            for (byte[] r : ((SteppedWorld.Seat) w.client(SHARED)).records) {
                records.writeBytes(r);
            }
            w.closeSeat(SHARED);
            for (int i = 0; i < 3; i++) {
                step(w, HUMAN);
            }
            sleep(w);
            step(w, HUMAN);
            attach(w, "back", HUMAN);
            step(w, HUMAN, "back");
            w.call(() -> {
                w.server.world().sleep.wakeUp(player(w), true, true);
                return null;
            });
            w.walk("back", 122, 650);
            for (int i = 0; i < 5; i++) {
                step(w, HUMAN, "back");
            }
            List<List<String>> digests = new ArrayList<>();
            for (SteppedWorld.Tick t : w.ticks.subList(from, w.ticks.size())) {
                digests.add(SteppedWorld.digestOf(t.digest()));
            }
            List<String> seat = List.of(java.util.HexFormat.of().formatHex(records.toByteArray()));
            return new Run(List.copyOf(((SteppedWorld.SocketClient) w.client(HUMAN)).segments),
                    List.copyOf(((SteppedWorld.SocketClient) w.client("back")).segments), seat, digests, List.copyOf(w.sessions));
        }
    }

    @Test
    void aRunWithAttachesAndDetachesRunsAgainToTheSameBytes(@TempDir Path dir) throws Exception {
        Run a = run(dir.resolve("a"));
        Run b = run(dir.resolve("b"));
        assertEquals(a.sessions(), b.sessions(), "the same attaches and detaches");
        assertTrue(a.sessions().size() >= 3, "two attaches and a detach: " + a.sessions());
        assertEquals(a.human(), b.human(), "the same bytes to the first client");
        assertEquals(a.back(), b.back(), "the same bytes to the second");
        assertEquals(a.seat(), b.seat(), "the same records to the seat");
        assertEquals(a.digests(), b.digests(), "the same world");
    }
}
