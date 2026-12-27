package fastrsc.server;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertNotNull;
import static org.junit.jupiter.api.Assertions.assertNull;
import static org.junit.jupiter.api.Assertions.assertTrue;

import fastrsc.backbone.Database;
import fastrsc.server.model.player.Item;
import fastrsc.server.model.player.Player;
import fastrsc.server.net.EngineFrames;
import fastrsc.server.protocol.HostedDecoder;
import fastrsc.server.protocol.HostedFacts;
import fastrsc.server.protocol.HostedGenerator;
import java.nio.charset.StandardCharsets;
import java.nio.file.Path;
import java.sql.Connection;
import java.sql.DriverManager;
import java.sql.PreparedStatement;
import java.sql.ResultSet;
import java.util.ArrayList;
import java.util.HashMap;
import java.util.List;
import java.util.Map;
import java.util.TreeMap;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

/**
 * A hosted bot's memory kept by the world (docs/hosted-engine.md §10): written in the transaction of its character's
 * periodic and final saves, a trade's writing the character alone, so a crash after a trade rolls the character back
 * to the trade's save and its memory to the periodic save before it; a seat let go of (the
 * engine's SIGTERM) and taken up again by a restarted engine gets the memory it had, which the character's next save
 * writes; and the periodic saves that write it stay as spread out as the characters' own.
 * A deliberate deviation (design §2, D-hosted-engine). Needs {@code -Dfastrsc.dataRoot}.
 */
class HostedPersistenceTest {

    private static final long SEED = 11;
    private static final int COINS = 10;
    /** No periodic save within a test's ticks: the saves are the trade's and the logout's. */
    private static final Map<String, String> NO_AUTOSAVE = Map.of("auto_save", "86400000");
    /** The ticks between a character's periodic saves where they are on: room for a trade between two of them. */
    private static final int AUTOSAVE_TICKS = 40;
    private static final Map<String, String> AUTOSAVE = Map.of("auto_save", Integer.toString(AUTOSAVE_TICKS * 640));

    private static Player player(SteppedWorld w, String name) {
        return w.server.world().onlinePlayer.apply(fastrsc.server.login.Logins.usernameToHash(name));
    }

    private static int coins(Player p) {
        return p.inventory.stream().filter(i -> i.id == COINS).mapToInt(i -> i.amount).sum();
    }

    private static byte[] text(String s) {
        return s.getBytes(StandardCharsets.UTF_8);
    }

    /**
     * The memory seat {@code name}'s records sent it, once it all came: each store's part, {@code "store/part"}, its chunks
     * joined; null before its END.
     */
    private static Map<String, String> loaded(SteppedWorld w, String name) {
        Map<String, String> out = new TreeMap<>();
        for (byte[] r : ((SteppedWorld.Seat) w.client(name)).records) {
            for (HostedFacts.Frame f : HostedFacts.frames(r)) {
                if (f.op() != HostedGenerator.MEMORY) {
                    continue;
                }
                if (f.body()[0] == EngineFrames.STORE_END) {
                    return out;
                }
                out.merge(f.body()[0] + "/" + f.body()[1], new String(f.body(), 3, f.body().length - 3, StandardCharsets.ISO_8859_1),
                        String::concat);
            }
        }
        return null;
    }

    /** Steps, heartbeating {@code names}, until seat {@code name}'s memory all came, within 20 ticks; what came. */
    private static Map<String, String> awaitLoaded(SteppedWorld w, String name, List<String> names) throws Exception {
        for (int i = 0; i < 20; i++) {
            Map<String, String> got = loaded(w, name);
            if (got != null) {
                return got;
            }
            for (String n : names) {
                w.heartbeat(n);
            }
            w.step();
        }
        throw new AssertionError(name + "'s memory never came");
    }

    /** The kinds of the SAVE records of seat {@code name}'s last tick. */
    private static List<Integer> saves(SteppedWorld w, String name) {
        List<byte[]> records = ((SteppedWorld.Seat) w.client(name)).records;
        List<Integer> out = new ArrayList<>();
        for (HostedFacts.Frame f : HostedFacts.frames(records.getLast())) {
            if (f.op() == HostedGenerator.SAVE) {
                out.add((int) f.body()[0]);
            }
        }
        return out;
    }

    /** {@code name}'s {@code hosted_memory} row: its base and log as text, null for none. */
    private static String row(Database.Config database, String name) throws Exception {
        try (Connection c = DriverManager.getConnection(database.url(), database.user(), database.password());
                PreparedStatement p = c.prepareStatement("SELECT m.base, m.log, m.kept FROM hosted_memory m JOIN characters ch"
                        + " ON ch.id = m.character_id JOIN accounts a ON a.id = ch.account_id WHERE lower(a.username) = ?")) {
            p.setString(1, name);
            try (ResultSet rs = p.executeQuery()) {
                return rs.next() ? new String(rs.getBytes(1), StandardCharsets.ISO_8859_1) + "|" + new String(rs.getBytes(2),
                        StandardCharsets.ISO_8859_1) + "|" + rs.getLong(3) : null;
            }
        }
    }

    /** Steps, heartbeating {@code names}, until {@code name}'s row is {@code expected}, within 20 ticks: a save's commit lands between ticks. */
    private static void awaitRow(SteppedWorld w, String name, String expected, List<String> names, String message) throws Exception {
        String got = row(w.database, name);
        for (int i = 0; i < 20 && !expected.equals(got); i++) {
            steps(w, names, 1);
            got = row(w.database, name);
        }
        assertEquals(expected, got, message);
    }

    /** Steps, heartbeating {@code names}, {@code n} times. */
    private static void steps(SteppedWorld w, List<String> names, int n) throws Exception {
        for (int i = 0; i < n; i++) {
            for (String name : names) {
                w.heartbeat(name);
            }
            w.step();
        }
    }

    /** Steps, heartbeating {@code names}, until {@code name}'s last tick had a save of {@code kind}, within {@code most} ticks. */
    private static void awaitSave(SteppedWorld w, String name, int kind, List<String> names, int most, String message) throws Exception {
        for (int i = 0; i < most; i++) {
            steps(w, names, 1);
            if (saves(w, name).contains(kind)) {
                return;
            }
        }
        throw new AssertionError(message);
    }

    /**
     * Giver and taker logged in on {@code w}, the giver's memory "before" written by a periodic save, then a trade of its
     * 100 coins to the taker, which the bot notes in its memory ("+traded") as it confirms, up to the trade's save.
     */
    private static void tradeAfterAPeriodicSave(SteppedWorld w, String giver, String taker) throws Exception {
        List<String> both = List.of(giver, taker);
        w.login(giver, true);
        w.login(taker, true);
        w.loginAll(20);
        assertEquals(Map.of("0/0", "", "0/1", "", "1/0", "", "1/1", "", "2/0", ""), awaitLoaded(w, giver, both),
                "a character with no memory kept starts from none");
        w.call(() -> player(w, giver).inventory.add(new Item(COINS, 100, false, false)));
        w.memory(giver, EngineFrames.STORE_BOT, EngineFrames.PART_BASE, true, 60, text("before"));
        steps(w, both, 1);
        awaitSave(w, giver, fastrsc.server.persist.HostedMemory.PERIODIC, both, 2 * AUTOSAVE_TICKS, "the giver's periodic save");
        awaitRow(w, giver, "before||60", both, "the memory in the periodic save, with what it takes as its engine sent it");
        int giverIndex = w.call(() -> player(w, giver).index);
        int takerIndex = w.call(() -> player(w, taker).index);
        w.command(giver, HostedDecoder.TRADE_REQUEST, new EngineFrames.Out().u16(takerIndex).toByteArray());
        steps(w, both, 1);
        w.command(taker, HostedDecoder.TRADE_REQUEST, new EngineFrames.Out().u16(giverIndex).toByteArray());
        steps(w, both, 1);
        w.command(giver, HostedDecoder.TRADE_OFFER, new EngineFrames.Out().u8(1).u16(COINS).u32(100).u8(0).toByteArray());
        steps(w, both, 1);
        w.command(giver, HostedDecoder.TRADE_ACCEPT, new byte[0]);
        w.command(taker, HostedDecoder.TRADE_ACCEPT, new byte[0]);
        steps(w, both, 1);
        w.memory(giver, EngineFrames.STORE_BOT, EngineFrames.PART_LOG, true, 130, text("+traded"));
        w.command(giver, HostedDecoder.TRADE_CONFIRM, new byte[0]);
        w.command(taker, HostedDecoder.TRADE_CONFIRM, new byte[0]);
        awaitSave(w, giver, fastrsc.server.persist.HostedMemory.DURABLE, both, 5, "the trade's save, a durable one, told the giver's engine");
        assertEquals(0, (int) w.call(() -> coins(player(w, giver))), "the coins traded");
        assertEquals(100, (int) w.call(() -> coins(player(w, taker))));
        steps(w, both, 3);
        assertEquals("before||60", row(w.database, giver), "the trade's save wrote the character alone");
    }

    @Test
    void aCrashAfterATradeRollsTheCharacterBackToTheTradesSaveAndItsMemoryToItsLastPeriodicOne(@TempDir Path dir) throws Exception {
        String giver = "giver";
        String taker = "taker";
        Database.Config database;
        SteppedWorld w = SteppedWorld.boot(dir.resolve("first"), SEED, AUTOSAVE, List.of(new SteppedWorld.Character(giver, 120, 648),
                new SteppedWorld.Character(taker, 121, 648)));
        try {
            database = w.database;
            tradeAfterAPeriodicSave(w, giver, taker);
            // After the trade's save: a change to the character and one more to its memory, neither saved before the crash.
            w.call(() -> player(w, giver).inventory.add(new Item(COINS, 5, false, false)));
            w.memory(giver, EngineFrames.STORE_BOT, EngineFrames.PART_LOG, true, 190, text("+after"));
            steps(w, List.of(giver, taker), 1);
            assertTrue(w.call(() -> player(w, giver).hostedMemory.take(fastrsc.server.persist.HostedMemory.PERIODIC)) != null,
                    "the world holds changes the crash loses");
        } finally {
            w.server.halt();
        }
        try (SteppedWorld again = SteppedWorld.restart(dir.resolve("second"), SEED, AUTOSAVE, database)) {
            again.login(giver, true);
            again.loginAll(20);
            Map<String, String> got = awaitLoaded(again, giver, List.of(giver));
            assertEquals("before", got.get("0/0"));
            assertEquals("", got.get("0/1"), "the memory of the periodic save before the trade");
            assertEquals(0, (int) again.call(() -> coins(player(again, giver))), "the character of the trade's save");
        }
    }

    @Test
    void aTradesSaveWritesTheCharacterAloneAndTheNextPeriodicSaveItsMemory(@TempDir Path dir) throws Exception {
        String giver = "giver";
        String taker = "taker";
        try (SteppedWorld w = SteppedWorld.boot(dir, SEED, AUTOSAVE, List.of(new SteppedWorld.Character(giver, 120, 648),
                new SteppedWorld.Character(taker, 121, 648)))) {
            tradeAfterAPeriodicSave(w, giver, taker);
            List<String> both = List.of(giver, taker);
            awaitSave(w, giver, fastrsc.server.persist.HostedMemory.PERIODIC, both, 2 * AUTOSAVE_TICKS, "the giver's next periodic save");
            awaitRow(w, giver, "before|+traded|130", both, "the memory in the next periodic save");
        }
    }

    @Test
    void aSeatLetGoAtTheEnginesStopIsTakenUpWithItsMemoryWhichItsNextSaveWrites(@TempDir Path dir) throws Exception {
        String bot = "sleeper";
        try (SteppedWorld w = SteppedWorld.boot(dir, SEED, NO_AUTOSAVE, List.of(new SteppedWorld.Character(bot, 120, 648)))) {
            w.login(bot, true);
            w.loginAll(20);
            awaitLoaded(w, bot, List.of(bot));
            w.memory(bot, EngineFrames.STORE_BOT, EngineFrames.PART_BASE, true, 40, text("kept"));
            w.memory(bot, EngineFrames.STORE_BOT, EngineFrames.PART_LOG, false, 70, text("+on"));
            w.memory(bot, EngineFrames.STORE_BOT, EngineFrames.PART_LOG, true, 70, text("e"));
            w.memory(bot, EngineFrames.STORE_WORLD, EngineFrames.PART_BASE, true, 60, text("shared"));
            w.memory(bot, EngineFrames.STORE_USER, EngineFrames.PART_BASE, true, 10,
                    new EngineFrames.Out().u64(3).bytes(text("everywhere"), 0, 10).toByteArray());
            steps(w, List.of(bot), 1);
            // The engine stops: its bot let go of, its character held in the world.
            w.detach(bot);
            w.step();
            w.loseLink();
            for (int i = 0; i < 3; i++) {
                w.step();
            }
            assertNull(row(w.database, bot), "nothing saved yet");
            w.login(bot, true);
            Map<String, String> got = awaitLoaded(w, bot, List.of(bot));
            assertEquals(Map.of("0/0", "kept", "0/1", "+one", "1/0", "shared", "1/1", "", "2/0",
                    new String(new EngineFrames.Out().u64(3).bytes(text("everywhere"), 0, 10).toByteArray(), StandardCharsets.ISO_8859_1)),
                    got, "taken up with the memory it had");
            w.command(bot, HostedDecoder.LOGOUT, new byte[0]);
            for (int i = 0; i < 20 && w.online().containsValue(bot); i++) {
                w.step();
            }
            assertFalse(w.online().containsValue(bot), "logged out");
            awaitRow(w, bot, "kept|+one|70", List.of(), "its logout's save wrote it, with what it takes");
        }
    }

    @Test
    void theMemoryRidesTheCharactersOwnPeriodicSavesSpreadAsTheyAre(@TempDir Path dir) throws Exception {
        int n = 12;
        int interval = 10;
        List<String> names = new ArrayList<>();
        List<SteppedWorld.Character> chars = new ArrayList<>();
        for (int i = 0; i < n; i++) {
            names.add("spread" + i);
            chars.add(new SteppedWorld.Character("spread" + i, 120 + i, 648));
        }
        Map<String, String> conf = Map.of("auto_save", Integer.toString(interval * 640));
        try (SteppedWorld w = SteppedWorld.boot(dir, SEED, conf, chars)) {
            List<String> in = new ArrayList<>();
            // One login a tick.
            for (String name : names) {
                w.login(name, true);
                in.add(name);
                w.loginAll(20);
            }
            for (String name : names) {
                awaitLoaded(w, name, in);
            }
            Map<String, Integer> periodic = new HashMap<>();
            int most = 0;
            for (int t = 0; t < 3 * interval; t++) {
                for (String name : names) {
                    // Every bot changes its memory every tick.
                    w.memory(name, EngineFrames.STORE_BOT, EngineFrames.PART_LOG, true, t, text("t" + t + ";"));
                    w.heartbeat(name);
                }
                w.step();
                int now = 0;
                for (String name : names) {
                    if (saves(w, name).contains(fastrsc.server.persist.HostedMemory.PERIODIC)) {
                        periodic.merge(name, 1, Integer::sum);
                        now++;
                    }
                }
                most = Math.max(most, now);
            }
            for (String name : names) {
                assertTrue(periodic.getOrDefault(name, 0) >= 2, name + " saved each interval: " + periodic);
                assertNotNull(row(w.database, name), name + "'s memory written with its saves");
            }
            assertTrue(most <= 2, "at most " + most + " of " + n + " characters' periodic saves in one tick");
        }
    }
}
