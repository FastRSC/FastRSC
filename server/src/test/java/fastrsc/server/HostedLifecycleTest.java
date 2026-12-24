package fastrsc.server;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertNotNull;
import static org.junit.jupiter.api.Assertions.assertSame;
import static org.junit.jupiter.api.Assertions.assertTrue;

import fastrsc.backbone.Database;
import fastrsc.server.model.Npc;
import fastrsc.server.model.player.Item;
import fastrsc.server.model.player.Player;
import fastrsc.server.protocol.HostedDecoder;
import fastrsc.server.protocol.HostedFacts;
import fastrsc.server.protocol.HostedGenerator;
import java.nio.file.Path;
import java.sql.Connection;
import java.sql.DriverManager;
import java.sql.PreparedStatement;
import java.util.ArrayList;
import java.util.List;
import java.util.Map;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

/**
 * A hosted seat's life past its login (docs/hosted-engine.md §9): an engine killed mid-fight finds its bots where they
 * stood, with no second session; a bot that leaves mid-fight is refused its logout, its seat let go of, and its character
 * stays until the fight ends and then leaves; a world restarted lets its seats log in again; the online limit holds a
 * seat and the per-IP cap does not, nor the packet filter's rate, which bans no seat's address; a command the server cannot
 * read closes its seat alone, and each close says why.
 * A deliberate deviation (design §2, D-hosted-engine). Needs {@code -Dfastrsc.dataRoot}.
 */
class HostedLifecycleTest {

    private static final long SEED = 9;
    /** {@code NpcId.MAN}. */
    private static final int MAN = 11;
    private static final int COINS = 10;

    private static Player player(SteppedWorld w, String name) {
        return w.server.world().onlinePlayer.apply(fastrsc.server.login.Logins.usernameToHash(name));
    }

    /** {@code name} beside a man, fighting it, with {@code coins}; the man. Game thread. */
    private static Npc fight(SteppedWorld w, String name, int coins) {
        Player p = player(w, name);
        p.inventory.add(new Item(COINS, coins, false, false));
        Npc n = DragonBreathLiveTest.besideNpc(w.server.world(), p, MAN);
        w.server.combatForTest().startCombat(p, n);
        return n;
    }

    /** Whether {@code name} is in the world, its connection here or not. */
    private static boolean in(SteppedWorld w, String name) throws Exception {
        return w.call(() -> {
            Player p = player(w, name);
            return p != null && p.loggedIn;
        });
    }

    private static int coins(Player p) {
        return p.inventory.stream().filter(i -> i.id == COINS).mapToInt(i -> i.amount).sum();
    }

    /** Whether the seat's records of the last tick hold one of {@code kind}. */
    private static boolean told(SteppedWorld w, String name, int kind) {
        SteppedWorld.Seat s = (SteppedWorld.Seat) w.client(name);
        return HostedFacts.frames(s.records.getLast()).stream().anyMatch(f -> f.op() == kind);
    }

    @Test
    void anEngineKilledMidFightFindsItsBotWhereItStoodWithNoSecondSession(@TempDir Path dir) throws Exception {
        String fighter = "fighter";
        try (SteppedWorld w = SteppedWorld.boot(dir, SEED, Map.of(), List.of(new SteppedWorld.Character(fighter, 120, 648)))) {
            w.login(fighter, true);
            w.loginAll(20);
            assertTrue(w.controls().stream().anyMatch(c -> c.startsWith("OPENED 1 ")), "the seat opened");
            Player before = w.call(() -> player(w, fighter));
            Npc man = w.call(() -> fight(w, fighter, 100));
            w.heartbeat(fighter);
            w.step();
            w.loseLink();
            for (int i = 0; i < 3; i++) {
                w.step();
            }
            assertTrue(w.call(() -> player(w, fighter).inCombat()), "the fighter fights on with no link");
            w.login(fighter, true);
            w.step();
            int seat = w.seat(fighter);
            assertEquals(List.of("OPENED " + seat), w.controls().stream().map(c -> c.substring(0, c.lastIndexOf(' '))).toList(),
                    "the new link's OPEN reattached");
            Player after = w.call(() -> player(w, fighter));
            assertSame(before, after, "the same player, taken up: no second login");
            assertEquals(1, w.online().values().stream().filter(fighter::equals).count(), "one session");
            assertEquals(100, (int) w.call(() -> coins(after)), "its items as they were");
            assertTrue(w.call(() -> after.inCombat() && man.opponent == after), "still in its fight");
            w.heartbeat(fighter);
            w.step();
            List<byte[]> records = ((SteppedWorld.Seat) w.client(fighter)).records;
            assertTrue(records.get(records.size() - 2).length > 0, "the login state again, on the new link");
        }
    }

    @Test
    void aBotLeavingMidFightStaysUntilTheFightEndsAndEachCloseSaysWhy(@TempDir Path dir) throws Exception {
        String fighter = "fighter";
        String quitter = "quitter";
        String broken = "broken";
        try (SteppedWorld w = SteppedWorld.boot(dir, SEED, Map.of(), List.of(new SteppedWorld.Character(fighter, 120, 648),
                new SteppedWorld.Character(quitter, 122, 648), new SteppedWorld.Character(broken, 124, 648)))) {
            w.login(fighter, true);
            w.login(quitter, true);
            w.login(broken, true);
            w.loginAll(20);
            w.controls();
            // A logout is refused within ten seconds of the world's start.
            for (int i = 0; i < 20; i++) {
                for (String name : List.of(fighter, quitter, broken)) {
                    w.heartbeat(name);
                }
                w.step();
            }
            Npc man = w.call(() -> fight(w, fighter, 1));
            w.heartbeat(fighter);
            w.step();
            w.command(fighter, HostedDecoder.LOGOUT, new byte[0]);
            w.command(quitter, HostedDecoder.LOGOUT, new byte[0]);
            w.command(broken, 255, new byte[] {1, 2, 3});
            w.step();
            assertTrue(told(w, fighter, HostedGenerator.CANT_LOGOUT), "the fighter's logout refused");
            int quitterSeat = w.seat(quitter);
            int brokenSeat = w.seat(broken);
            int fighterSeat = w.seat(fighter);
            List<String> controls = new ArrayList<>(w.controls());
            for (int i = 0; i < 20 && controls.size() < 2; i++) {
                w.step();
                controls.addAll(w.controls());
            }
            assertTrue(controls.contains("CLOSED " + quitterSeat + " 1"), "the quitter's close says it logged out: " + controls);
            assertTrue(controls.contains("CLOSED " + brokenSeat + " 12"), "the broken seat's close says its command was malformed: " + controls);
            for (int i = 0; i < 10 && w.online().containsValue(broken); i++) {
                w.heartbeat(fighter);
                w.step();
            }
            assertFalse(w.online().containsValue(broken), "the broken seat's player left");

            w.detach(fighter);
            for (int i = 0; i < 10; i++) {
                w.step();
                assertTrue(in(w, fighter), "the fighter stays while it fights, tick " + i);
            }
            assertTrue(w.call(() -> player(w, fighter).inCombat()), "still fighting");
            w.call(() -> {
                w.server.combatForTest().damage(man, 100);
                return null;
            });
            int left = -1;
            for (int i = 0; i < 200 && left < 0; i++) {
                w.step();
                if (!in(w, fighter)) {
                    left = i;
                }
            }
            assertTrue(left >= 0, "the fighter left once its fight was over and its connection timed out");
            assertFalse(w.controls().stream().anyMatch(c -> c.startsWith("CLOSED " + fighterSeat + " ")), "a seat let go of is told nothing");
        }
    }

    @Test
    void aRestartedWorldLetsItsSeatsLogInAgainThroughItsLogin(@TempDir Path dir) throws Exception {
        String bot = "restarter";
        List<SteppedWorld.Character> chars = List.of(new SteppedWorld.Character(bot, 120, 648));
        Database.Config database;
        try (SteppedWorld w = SteppedWorld.boot(dir.resolve("first"), SEED, Map.of(), chars)) {
            w.login(bot, true);
            w.loginAll(20);
            database = w.database;
            w.call(() -> player(w, bot).inventory.add(new Item(COINS, 7, false, false)));
            w.heartbeat(bot);
            w.step();
        }
        try (SteppedWorld w = SteppedWorld.restart(dir.resolve("second"), SEED, Map.of(), database)) {
            w.login(bot, true);
            w.loginAll(20);
            assertTrue(w.controls().stream().anyMatch(c -> c.startsWith("OPENED " + w.seat(bot) + " ")), "the seat logged in again");
            assertEquals(7, (int) w.call(() -> coins(player(w, bot))), "its character as the stop saved it");
        }
    }

    @Test
    void aSeatsCommandsAreHeldToNoPacketRateAndBanNoAddress(@TempDir Path dir) throws Exception {
        String flooder = "flooder";
        try (SteppedWorld w = SteppedWorld.boot(dir, SEED, Map.of("max_packets_per_second", "5"),
                List.of(new SteppedWorld.Character(flooder, 120, 648)))) {
            w.login(flooder, true, HostedGenerator.ALL, "10.0.0.7");
            w.loginAll(20);
            w.controls();
            int seat = w.seat(flooder);
            for (int i = 0; i < 5; i++) {
                for (int k = 0; k < 20; k++) {
                    w.command(flooder, HostedDecoder.HEARTBEAT, new byte[0]);
                }
                w.step();
            }
            assertTrue(w.online().containsValue(flooder), "100 commands in 5 ticks under a limit of 5 a second, still in");
            assertFalse(w.controls().stream().anyMatch(c -> c.startsWith("CLOSED " + seat + " ")), "its seat not closed");
            assertFalse(w.call(() -> w.server.filterForTest().isHostIpBanned("10.0.0.7")), "its address not banned");
        }
    }

    @Test
    void theOnlineLimitHoldsASeatAndThePerIpCapDoesNot(@TempDir Path dir) throws Exception {
        String owner = "owner";
        String second = "second";
        String one = "seatone";
        String two = "seattwo";
        try (SteppedWorld w = SteppedWorld.boot(dir, SEED, Map.of("max_players_per_ip", "1"), List.of(new SteppedWorld.Character(owner, 120, 648),
                new SteppedWorld.Character(second, 121, 648), new SteppedWorld.Character(one, 122, 648),
                new SteppedWorld.Character(two, 123, 648)))) {
            try (Connection c = DriverManager.getConnection(w.database.url(), w.database.user(), w.database.password())) {
                try (PreparedStatement p = c.prepareStatement("UPDATE accounts SET user_id = (SELECT user_id FROM accounts WHERE"
                        + " lower(username) = ?) WHERE lower(username) = ?")) {
                    p.setString(1, owner);
                    p.setString(2, second);
                    assertEquals(1, p.executeUpdate());
                }
                try (PreparedStatement p = c.prepareStatement("UPDATE users SET online_limit = 1 WHERE id = (SELECT user_id FROM accounts"
                        + " WHERE lower(username) = ?)")) {
                    p.setString(1, owner);
                    assertEquals(1, p.executeUpdate());
                }
                // Its token kept again, as the user's now.
                try (PreparedStatement p = c.prepareStatement("DELETE FROM session_tokens WHERE account_id = (SELECT id FROM accounts"
                        + " WHERE lower(username) = ?)")) {
                    p.setString(1, second);
                    p.executeUpdate();
                }
            }
            assertTrue(w.server.hostedToken(second, SteppedWorld.token(second)));
            w.login(owner, false);
            w.login(one, true, HostedGenerator.ALL, "10.0.0.5");
            w.login(two, true, HostedGenerator.ALL, "10.0.0.5");
            w.loginAll(20);
            assertTrue(w.online().values().containsAll(List.of(one, two)), "two seats of one address under a cap of one");
            w.controls();
            w.login(second, true);
            String answer = null;
            for (int i = 0; i < 10 && answer == null; i++) {
                for (String name : List.of(owner, one, two)) {
                    w.heartbeat(name);
                }
                w.step();
                answer = w.controls().stream().filter(c -> c.startsWith("REFUSED " + w.seat(second) + " ")).findFirst().orElse(null);
            }
            assertNotNull(answer, "the second character of a user at its limit refused");
            assertEquals("REFUSED " + w.seat(second) + " 6", answer, "answered as the online limit is");
            assertFalse(w.online().containsValue(second));
        }
    }
}
