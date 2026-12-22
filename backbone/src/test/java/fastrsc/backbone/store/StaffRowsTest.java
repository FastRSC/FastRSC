package fastrsc.backbone.store;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertNull;

import fastrsc.backbone.Deployment;
import fastrsc.backbone.Fixtures;
import fastrsc.backbone.Pg;
import fastrsc.backbone.WorldNode;
import fastrsc.backbone.bus.Endpoint;
import fastrsc.server.persist.CharacterRow;
import fastrsc.server.persist.CharacterStore;
import fastrsc.server.persist.GameLogRow;
import fastrsc.server.persist.GameLogWriter;
import fastrsc.server.persist.StaffIndex;
import java.sql.Connection;
import java.sql.ResultSet;
import java.sql.Statement;
import java.util.ArrayList;
import java.util.List;
import org.junit.jupiter.api.AfterEach;
import org.junit.jupiter.api.BeforeEach;
import org.junit.jupiter.api.Test;

/** The rows staff commands write without a character's save, the staff index read back from them, and the game logs. */
class StaffRowsTest {

    private String url;
    private Deployment deployment;
    private WorldNode one;
    private PgCharacterStore store;

    @BeforeEach
    void up() {
        url = Pg.fresh();
        deployment = Fixtures.pg(url, "staff rows test", Endpoint.Mode.STEPPED);
        one = deployment.register(3, "Three", Fixtures.RADIUM, false);
        store = new PgCharacterStore(one, Fixtures.defaults(), 4);
    }

    @AfterEach
    void down() {
        store.close();
        one.close();
        deployment.close();
    }

    /**
     * Mutes inserted, updated (only where one is stored) and cleared by login IP, bans replaced, a password copied and a tile
     * moved: each in its rows, and the staff index loads them back by id.
     */
    @Test
    void staff_writes_reach_the_rows_and_the_index() {
        CharacterRow alice = store.create(Fixtures.registration("Alice", "pw")).join();
        CharacterRow bob = store.create(Fixtures.registration("Bob", "pw2")).join();
        store.insertMute("Alice", List.of(alice.id(), bob.id()), CharacterStore.Flag.MUTE_EXPIRES, 5000).join();
        store.updateMute("Alice", List.of(bob.id()), CharacterStore.Flag.MUTE_EXPIRES, 6000).join();
        store.updateMute("Alice", List.of(bob.id()), CharacterStore.Flag.GLOBAL_MUTE, 6000).join();
        store.insertMute("Alice", List.of(alice.id()), CharacterStore.Flag.GLOBAL_MUTE, -1).join();
        store.banAll(List.of("bob"), 9000, List.of()).join();
        store.banAll(List.of("Bob"), 7000, List.of()).join();

        List<StaffIndex.Entry> index = store.staffIndex().join();
        assertEquals(List.of("Alice", "Bob"), index.stream().map(e -> e.username).toList());
        StaffIndex.Entry a = index.get(0);
        StaffIndex.Entry b = index.get(1);
        assertEquals(List.of(alice.id(), 10, 0L, "0.0.0.0", "10.0.0.1"), List.of(a.id, a.groupId, a.banned, a.loginIp, a.creationIp));
        assertEquals(5000L, a.muteExpires);
        assertEquals(-1L, a.globalMute);
        assertEquals(6000L, b.muteExpires);
        assertNull(b.globalMute, "an update makes none");
        assertEquals(7000L, b.banned, "a ban replaces the last one, as upstream's one column does");

        store.clearMutesByLoginIp("0.0.0.0").join();
        index = store.staffIndex().join();
        assertEquals(0L, index.get(0).muteExpires);
        assertEquals(0L, index.get(0).globalMute);
        assertEquals(0L, index.get(1).muteExpires);
        assertNull(index.get(1).globalMute, "a lift makes none");

        store.insertMute("Bob", List.of(bob.id()), CharacterStore.Flag.GLOBAL_MUTE, 9).join();
        store.insertMute("Bob", List.of(bob.id()), CharacterStore.Flag.GLOBAL_MUTE, -1).join();
        assertEquals(-1L, store.staffIndex().join().get(1).globalMute, "an insert over one the index missed sets it");

        store.copyPassword("alice", "Bob").join();
        assertEquals("pw", store.loginData("bob").join().orElseThrow().password());
        store.copyPassword("bob", "alice").join();
        assertEquals("pw", store.loginData("alice").join().orElseThrow().password(), "copyPassword's target is named as stored");

        store.moveCharacter("Alice", alice.id(), 120, 3400).join();
        CharacterRow moved = store.load("alice").join().orElseThrow();
        assertEquals(List.of(120, 3400), List.of(moved.x(), moved.y()));
    }

    /** {@code r} with its inventory and bank as given, the rest as it is. */
    private static CharacterRow with(CharacterRow r, List<CharacterRow.Slot> inventory, List<CharacterRow.Slot> bank) {
        return new CharacterRow(r.id(), r.username(), r.password(), r.groupId(), r.x(), r.y(), r.createdAt(), r.lastLogin(), r.lastIp(),
                r.fatigue(), r.combatStyle(), r.questPoints(), r.level(), r.maxLevel(), r.xp(), inventory, r.equipment(), bank, r.cache(),
                r.quests(), r.kills(), r.appearance(), r.counts(), r.settings(), r.ironMan(), r.friends(), r.ignores(), r.presets());
    }

    private static List<CharacterRow.Slot> swapped(List<CharacterRow.Slot> slots, int slot, CharacterRow.Slot now) {
        List<CharacterRow.Slot> out = new ArrayList<>(slots);
        out.replaceAll(s -> s.slot() == slot ? now : s);
        return out;
    }

    /**
     * A plugin's removal names an item it loaded and touches no other item. Between the load and the removal the player
     * logs in and out with another item in that slot: that item stays, and the stack now in the loaded bank slot keeps its
     * amount, as a deliberate deviation (design §2, U177) keeps them.
     */
    @Test
    void a_removal_of_a_loaded_item_takes_nothing_else_from_its_slot() {
        CharacterRow made = store.create(Fixtures.registration("Alice", "pw")).join();
        store.saveAndRelease(Fixtures.played(store.claim(made).join().orElseThrow(), 1)).join();
        CharacterRow loaded = store.load("alice").join().orElseThrow();

        CharacterRow.Slot otherItem = new CharacterRow.Slot(2, 500, 1, false, false);
        CharacterRow.Slot otherStack = new CharacterRow.Slot(3, 600, 40, false, false);
        CharacterRow played = store.claim(loaded).join().orElseThrow();
        store.saveAndRelease(with(played, swapped(played.inventory(), 2, otherItem), swapped(played.bank(), 3, otherStack))).join();

        store.removeItem("Alice", made.id(), 0, loaded.inventory().get(2)).join();
        store.setItemAmount("Alice", made.id(), 2, loaded.bank().get(3), loaded.bank().get(3).amount() - 1).join();

        CharacterRow after = store.load("alice").join().orElseThrow();
        assertEquals(otherItem, after.inventory().stream().filter(s -> s.slot() == 2).findFirst().orElse(null), "the item now in the slot");
        assertEquals(otherStack, after.bank().stream().filter(s -> s.slot() == 3).findFirst().orElse(null), "the stack now in the slot");
    }

    /** An offline character's item removed by its slot and a bank stack cut, the rest as saved; a gap loads and saves whole. */
    @Test
    void offline_items_are_removed_by_slot() {
        CharacterRow made = store.create(Fixtures.registration("Alice", "pw")).join();
        CharacterRow claimed = store.claim(made).join().orElseThrow();
        CharacterRow saved = Fixtures.played(claimed, 1);
        store.saveAndRelease(saved).join();

        store.removeItem("Alice", made.id(), 0, saved.inventory().get(2)).join();
        store.setItemAmount("Alice", made.id(), 2, saved.bank().get(3), 7).join();
        store.removeItem("Alice", made.id(), 2, saved.bank().get(0)).join();
        CharacterRow after = store.load("alice").join().orElseThrow();
        assertEquals(List.of(0, 1, 3, 4), after.inventory().stream().map(CharacterRow.Slot::slot).toList());
        assertEquals(29, after.bank().size());
        assertEquals(7, after.bank().stream().filter(s -> s.slot() == 3).findFirst().orElseThrow().amount());

        CharacterRow again = store.claim(after).join().orElseThrow();
        List<CharacterRow.Slot> packed = new ArrayList<>();
        for (int i = 0; i < again.inventory().size(); i++) {
            CharacterRow.Slot s = again.inventory().get(i);
            packed.add(new CharacterRow.Slot(i, s.id(), s.amount(), s.noted(), s.wielded()));
        }
        CharacterRow next = new CharacterRow(again.id(), again.username(), again.password(), again.groupId(), again.x(), again.y(),
                again.createdAt(), again.lastLogin(), again.lastIp(), again.fatigue(), again.combatStyle(), again.questPoints(), again.level(),
                again.maxLevel(), again.xp(), packed, again.equipment(), again.bank(), again.cache(), again.quests(), again.kills(),
                again.appearance(), again.counts(), again.settings(), again.ironMan(), again.friends(), again.ignores(),
                again.presets());
        store.saveAndRelease(next).join();
        assertEquals(List.of(0, 1, 2, 3), store.load("alice").join().orElseThrow().inventory().stream().map(CharacterRow.Slot::slot).toList());
    }

    /**
     * Every kind lands in its table with the world's number, a batch at a time: the lossy ones in {@code game_log}, a chunk
     * a kind of the batch, by their characters' ids, a name kept in {@code detail} only where no character stands for it;
     * staff rows in {@code staff_actions} by the affected player's account; abuse reports in {@code abuse_reports} by both
     * characters, the names as typed beside them. A null value is NULL.
     */
    @Test
    void game_logs_reach_their_tables() throws Exception {
        long alice = store.create(Fixtures.registration("Alice", "pw")).join().id();
        long bob = store.create(Fixtures.registration("Bob", "pw")).join().id();
        long mod = store.create(Fixtures.registration("Mod", "pw")).join().id();
        List<String> lines = new ArrayList<>();
        try (GameLogWriter w = new GameLogWriter(store.gameLogs(), java.util.EnumSet.allOf(GameLogRow.Table.class), lines::add)) {
            w.add(GameLogRow.of(GameLogRow.Table.CHAT_LOGS, 100, alice, 0, "Alice", "hello"));
            w.add(GameLogRow.of(GameLogRow.Table.CHAT_LOGS, 100, 0, 0, "Nobody", "typed"));
            w.add(GameLogRow.of(GameLogRow.Table.PRIVATE_MESSAGE_LOGS, 101, alice, bob, "Alice", "hi", "Bob"));
            w.add(GameLogRow.of(GameLogRow.Table.PRIVATE_MESSAGE_LOGS, 101, alice, 0, "Alice", "to all", "Global$"));
            w.add(GameLogRow.of(GameLogRow.Table.TRADE_LOGS, 102, alice, bob, "Alice", "Bob", "10:1,", "", "10.0.0.1", "10.0.0.2"));
            w.add(GameLogRow.of(GameLogRow.Table.STAFF_LOGS, 103, mod, bob, "Mod", 11, "Bob", 120, 648, 121, 649, "10.0.0.3", "10.0.0.2",
                    "x"));
            w.add(GameLogRow.of(GameLogRow.Table.STAFF_LOGS, 103, mod, 0, "Mod", 10, null, 120, 648, 0, 0, "10.0.0.3", null, null));
            w.add(GameLogRow.of(GameLogRow.Table.STAFF_COMMANDS, 103, mod, bob, "Mod", 3, "::info", "bob", "Bob", 120, 648, "ran",
                    "Player Information:"));
            w.add(GameLogRow.of(GameLogRow.Table.GENERIC_LOGS, 104, alice, 0, "Alice picked up Coins x5 at (120, 648)"));
            w.add(GameLogRow.of(GameLogRow.Table.LIVE_FEEDS, 105, alice, bob, "Alice", "has PKed Bob"));
            w.add(GameLogRow.of(GameLogRow.Table.GAME_REPORTS, 106, alice, bob, "Alice", "bob", 4, "", 120, 648, -1, -1, false, true));
            w.add(GameLogRow.of(GameLogRow.Table.GAME_REPORTS, 106, alice, 0, "Alice", "Gone", 6, null, 120, 648, -1, -1, true, false));
            for (int i = 0; i < 2_500; i++) {
                w.add(GameLogRow.of(GameLogRow.Table.CHAT_LOGS, 200, bob, 0, "Bob", "line " + i));
            }
            w.flush();
        }
        assertEquals(List.of(), lines);
        assertEquals(2_502, Pg.one(url, "SELECT count(*) FROM game_log WHERE world = 3 AND kind = 'chat'"));
        assertEquals(1, Pg.one(url, "SELECT count(*) FROM game_log_chunks WHERE kind = 'private' AND at_ws = '{101,101}'"
                + " AND target = ARRAY[" + bob + ", NULL]::bigint[]"), "a batch's lines of a kind are one chunk, in the batch's order");
        assertEquals(1, Pg.one(url, "SELECT count(*) FROM game_log_chunks WHERE kind = 'trade' AND message IS NULL"),
                "a column with no value is NULL");
        assertEquals(1, Pg.one(url, "SELECT count(*) FROM game_log WHERE kind = 'chat' AND actor = " + alice
                + " AND target IS NULL AND message = 'hello' AND at_ws = 100 AND detail IS NULL"));
        assertEquals(1, Pg.one(url, "SELECT count(*) FROM game_log WHERE kind = 'chat' AND actor IS NULL AND message = 'typed'"
                + " AND detail = '{\"sender\": \"Nobody\"}'"), "a name no character stands for stays a name");
        assertEquals(1, Pg.one(url, "SELECT count(*) FROM game_log WHERE kind = 'private' AND actor = " + alice + " AND target = " + bob
                + " AND message = 'hi' AND at_ws = 101 AND detail IS NULL"));
        assertEquals(1, Pg.one(url, "SELECT count(*) FROM game_log WHERE kind = 'private' AND target IS NULL"
                + " AND detail = '{\"receiver\": \"Global$\"}'"));
        assertEquals(1, Pg.one(url, "SELECT count(*) FROM game_log WHERE kind = 'trade' AND actor = " + alice + " AND target = " + bob
                + " AND message IS NULL AND detail = '{\"player1_items\": \"10:1,\", \"player2_items\": \"\", \"player1_ip\": \"10.0.0.1\","
                + " \"player2_ip\": \"10.0.0.2\"}' AND at_ws = 102"));
        assertEquals(1, Pg.one(url, "SELECT count(*) FROM game_log WHERE kind = 'generic' AND actor = " + alice + " AND at_ws = 104"
                + " AND message = 'Alice picked up Coins x5 at (120, 648)'"));
        assertEquals(1, Pg.one(url, "SELECT count(*) FROM game_log WHERE kind = 'live_feed' AND actor = " + alice + " AND target = " + bob
                + " AND message = 'has PKed Bob' AND detail IS NULL"));
        assertEquals(1, Pg.one(url, "SELECT count(*) FROM staff_actions WHERE world = 3 AND issuer = 'Mod' AND action = 'staff_log 11'"
                + " AND account_id = (SELECT account_id FROM characters WHERE id = " + bob + ") AND version IS NULL"
                + " AND detail = '{\"time_ws\": 103, \"staff_character\": " + mod + ", \"affected_character\": " + bob + ","
                + " \"affected_player\": \"Bob\", \"staff_x\": 120, \"staff_y\": 648, \"affected_x\": 121, \"affected_y\": 649,"
                + " \"staff_ip\": \"10.0.0.3\", \"affected_ip\": \"10.0.0.2\", \"extra\": \"x\"}'"));
        // A staff command's use, a deliberate deviation (design §2, D-staff-audit): a staff row by the staff member's account.
        assertEquals(1, Pg.one(url, "SELECT count(*) FROM staff_actions WHERE world = 3 AND issuer = 'Mod' AND action = 'staff_command'"
                + " AND issuer_id = (SELECT account_id FROM characters WHERE id = " + mod + ")"
                + " AND account_id = (SELECT account_id FROM characters WHERE id = " + bob + ")"
                + " AND detail = '{\"time_ws\": 103, \"staff_character\": " + mod + ", \"affected_character\": " + bob + ","
                + " \"group\": 3, \"command\": \"::info\", \"arguments\": \"bob\", \"target\": \"Bob\", \"staff_x\": 120,"
                + " \"staff_y\": 648, \"result\": \"ran\", \"answer\": \"Player Information:\"}'"));
        assertEquals(1, Pg.one(url, "SELECT count(*) FROM staff_actions WHERE action = 'staff_log 10' AND account_id IS NULL"
                + " AND detail->'affected_character' = 'null' AND detail->'affected_player' = 'null' AND detail->'affected_ip' = 'null'"
                + " AND detail->'extra' = 'null'"));
        assertEquals(2, Pg.one(url, "SELECT count(*) FROM staff_actions WHERE action LIKE 'staff_log %'"
                + " AND issuer_id = (SELECT account_id FROM characters WHERE id = " + mod + ")"), "an in-game command's issuer is its staff account");
        assertEquals(1, Pg.one(url, "SELECT count(*) FROM abuse_reports WHERE world = 3 AND at_ws = 106 AND reporter = " + alice
                + " AND reporter_name = 'Alice' AND reported = " + bob + " AND reported_name = 'bob' AND reason = 4 AND chatlog = ''"
                + " AND reporter_x = 120 AND reporter_y = 648 AND reported_x = -1 AND reported_y = -1 AND tried_apply_action"
                + " AND NOT suggests_or_mutes"));
        assertEquals(1, Pg.one(url, "SELECT count(*) FROM abuse_reports WHERE reported IS NULL AND reported_name = 'Gone'"
                + " AND chatlog IS NULL AND suggests_or_mutes"));
        try (Connection c = deployment.db().connection(); Statement s = c.createStatement();
                ResultSet rs = s.executeQuery("SELECT message FROM game_log WHERE actor = " + bob + " ORDER BY chunk, line OFFSET 2499 LIMIT 1")) {
            rs.next();
            assertEquals("line 2499", rs.getString(1), "rows keep the order they were added in");
        }
    }

    /**
     * No row is refused for what it holds (docs/schema.md §2.1, rule 5): NUL characters, which Postgres's text and jsonb
     * cannot hold, become U+FFFD; quotes, backslashes, braces, a lone surrogate and the text NULL are kept; a value of
     * another type than its column's takes its text or NULL.
     */
    @Test
    void no_row_is_refused_for_what_it_holds() {
        String odd = "a\0b \"q\" \\ {x,y} \ud800 \u0001";
        List<String> lines = new ArrayList<>();
        try (GameLogWriter w = new GameLogWriter(store.gameLogs(), java.util.EnumSet.allOf(GameLogRow.Table.class), lines::add)) {
            w.add(GameLogRow.of(GameLogRow.Table.CHAT_LOGS, 1, 0, 0, odd, odd));
            w.add(GameLogRow.of(GameLogRow.Table.CHAT_LOGS, 1, 0, 0, "NULL", "NULL"));
            w.add(GameLogRow.of(GameLogRow.Table.TRADE_LOGS, 2, 0, 0, odd, null, odd, odd, null, 1.5));
            w.add(GameLogRow.of(GameLogRow.Table.STAFF_LOGS, 3, 0, 0, odd, odd, odd, Double.NaN, 7L, null, null, odd, odd, odd));
            w.add(GameLogRow.of(GameLogRow.Table.GAME_REPORTS, 4, 0, 0, null, odd, "x", odd, 5L, "6", Long.MAX_VALUE, null, 1, "true"));
            w.flush();
        }
        assertEquals(List.of(), lines);
        assertEquals(1, Pg.one(url, "SELECT count(*) FROM game_log WHERE kind = 'chat' AND position(E'\\uFFFD' IN message) = 2"
                + " AND position(E'\\uFFFD' IN detail->>'sender') = 2 AND position('{x,y}' IN message) > 0"));
        assertEquals(1, Pg.one(url, "SELECT count(*) FROM game_log WHERE kind = 'chat' AND message = 'NULL' AND detail->>'sender' = 'NULL'"));
        assertEquals(1, Pg.one(url, "SELECT count(*) FROM game_log WHERE kind = 'trade' AND detail->'player2' = 'null'"
                + " AND detail->>'player2_ip' = '1.5'"));
        assertEquals(1, Pg.one(url, "SELECT count(*) FROM staff_actions WHERE detail->>'staff_x' = 'NaN' AND detail->'staff_y' = '7'"));
        assertEquals(1, Pg.one(url, "SELECT count(*) FROM abuse_reports WHERE reporter_name = '' AND reason = 0 AND reporter_x = 5"
                + " AND reporter_y = 6 AND reported_x = 0 AND reported_y IS NULL AND suggests_or_mutes AND tried_apply_action"));
    }

    /**
     * The writer drains once a second: rows added within a second go in one batch, without a flush. Its second is counted
     * on a clock the test moves on.
     */
    @Test
    void the_writer_drains_once_a_second() throws Exception {
        List<Integer> batches = new java.util.concurrent.CopyOnWriteArrayList<>();
        java.util.concurrent.atomic.AtomicLong clock = new java.util.concurrent.atomic.AtomicLong();
        try (GameLogWriter w = new GameLogWriter(rows -> batches.add(rows.size()), java.util.EnumSet.allOf(GameLogRow.Table.class),
                line -> {}, clock::get)) {
            w.add(GameLogRow.of(GameLogRow.Table.GENERIC_LOGS, 1, 0, 0, "first"));
            clock.set(999_999_999L);
            Thread.sleep(200);
            assertEquals(List.of(), batches, "nothing is written before the second is out");
            w.add(GameLogRow.of(GameLogRow.Table.GENERIC_LOGS, 1, 0, 0, "second"));
            // The second out, and a second more each pass, however late the writer counted from.
            long until = System.nanoTime() + 60_000_000_000L;
            while (batches.isEmpty() && System.nanoTime() < until) {
                clock.addAndGet(1_000_000_000L);
                Thread.sleep(20);
            }
            assertEquals(List.of(2), batches);
        }
    }

    /** A kind {@code game_logs} leaves out is not written. */
    @Test
    void a_kind_left_out_is_not_written() {
        try (GameLogWriter w = new GameLogWriter(store.gameLogs(), java.util.EnumSet.of(GameLogRow.Table.CHAT_LOGS), line -> {})) {
            w.add(GameLogRow.of(GameLogRow.Table.CHAT_LOGS, 1, 0, 0, "Alice", "kept"));
            w.add(GameLogRow.of(GameLogRow.Table.TRADE_LOGS, 2, 0, 0, "Alice", "Bob", "", "", "10.0.0.1", "10.0.0.2"));
            w.flush();
        }
        assertEquals(1, Pg.one(url, "SELECT count(*) FROM game_log WHERE kind = 'chat'"));
        assertEquals(0, Pg.one(url, "SELECT count(*) FROM game_log WHERE kind = 'trade'"));
    }

    /** A store that refuses: the writer never throws into its caller and drops the rows at close. */
    @Test
    void a_refusing_store_never_throws_into_the_game() {
        List<String> lines = new ArrayList<>();
        GameLogWriter w = new GameLogWriter(rows -> {
            throw new IllegalStateException("down");
        }, java.util.EnumSet.allOf(GameLogRow.Table.class), lines::add);
        for (int i = 0; i < GameLogWriter.CAPACITY + 2_000; i++) {
            w.add(GameLogRow.of(GameLogRow.Table.GENERIC_LOGS, i, 0, 0, "x"));
        }
        w.close();
        assertEquals(true, lines.stream().anyMatch(l -> l.contains("the queue is full, 1 rows dropped")), String.valueOf(lines));
        assertEquals(true, lines.stream().anyMatch(l -> l.contains("not written at close")), String.valueOf(lines));
    }
}
