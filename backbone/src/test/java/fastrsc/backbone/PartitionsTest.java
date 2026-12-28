package fastrsc.backbone;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertTrue;

import fastrsc.backbone.bus.Endpoint;
import fastrsc.backbone.store.PgCharacterStore;
import fastrsc.server.persist.GameLogRow;
import java.sql.Connection;
import java.sql.ResultSet;
import java.sql.Statement;
import java.time.Duration;
import java.util.ArrayList;
import java.util.List;
import java.util.OptionalInt;
import java.util.concurrent.CopyOnWriteArrayList;
import org.junit.jupiter.api.AfterEach;
import org.junit.jupiter.api.BeforeEach;
import org.junit.jupiter.api.Test;

/**
 * The partitions' upkeep (docs/schema.md §2.2, §2.4): {@code game_log_chunks}' today and tomorrow made ahead with their
 * open day's GINs on actors and targets, a closed day packed and indexed by actor and target, the days past a retention
 * dropped and the rest kept; {@code staff_actions}' and {@code handovers}' this month and next, and the login history's
 * by the wall clock; a row no partition covers kept in the default, never refused; one world's pass at a time. A read
 * of {@code game_log} bounded by its chunks' time or actors reads only their days and chunks.
 */
class PartitionsTest {

    /** A day of game time, 2026-11-18 (UTC), as the game clock's seconds count days. */
    private static final long D = java.time.LocalDate.of(2026, 11, 18).toEpochDay();
    private static final long DAY = Partitions.DAY;
    private static final long NOON = DAY / 2;

    private String url;
    private Database db;
    private final List<String> lines = new CopyOnWriteArrayList<>();

    @BeforeEach
    void up() {
        url = Pg.fresh();
        db = Pg.open(url, "partitions test");
    }

    @AfterEach
    void down() {
        db.close();
    }

    @Test
    void today_and_tomorrow_are_made_ahead_and_a_closed_day_is_indexed() throws Exception {
        List<String> months = months();
        Partitions.Pass first = pass(D - 1, OptionalInt.empty());
        assertTrue(first.ran());
        List<String> made = new ArrayList<>();
        for (String table : List.of("staff_actions", "handovers")) {
            made.add(table + "_" + months.get(0));
            made.add(table + "_" + months.get(1));
        }
        // The login history's months are the wall clock's, the day's: 2026-11 and the month after, but for those the
        // migration made, the database's this month and next.
        for (String table : List.of("game_session_log", "login_refusals")) {
            for (String m : List.of("202611", "202612")) {
                if (!months.contains(m)) {
                    made.add(table + "_" + m);
                }
            }
        }
        made.add("game_log_chunks_20261117");
        made.add("game_log_chunks_20261118");
        assertEquals(made, first.made());
        assertEquals(List.of("game_log_chunks_20261117_open_actor", "game_log_chunks_20261117_open_target", "game_log_chunks_20261118_open_actor",
                "game_log_chunks_20261118_open_target"), first.indexed(), "the open days' GINs, made with them");
        insert(D * DAY - 1);
        insert(D * DAY);

        Partitions.Pass second = pass(D, OptionalInt.empty());
        assertEquals(List.of("game_log_chunks_20261119"), second.made());
        assertEquals(List.of("game_log_chunks_20261119_open_actor", "game_log_chunks_20261119_open_target", "game_log_chunks_20261117_actor",
                "game_log_chunks_20261117_target"), second.indexed(), "tomorrow's open GINs; yesterday, closed, gets its own");
        assertEquals(List.of(), second.dropped());
        assertEquals("CREATE INDEX game_log_chunks_20261117_actor ON public.game_log_chunks_20261117 USING gin (actor)",
                text("SELECT indexdef FROM pg_indexes WHERE indexname = 'game_log_chunks_20261117_actor'"));
        assertEquals("CREATE INDEX game_log_chunks_20261117_target ON public.game_log_chunks_20261117 USING gin (target)",
                text("SELECT indexdef FROM pg_indexes WHERE indexname = 'game_log_chunks_20261117_target'"));
        assertEquals("gin _20261117_actor,brin _20261117_from_ws_to_ws_idx,gin _20261117_target", indexes("game_log_chunks_20261117"),
                "the closed day's open GINs are gone");
        for (String today : List.of("game_log_chunks_20261118", "game_log_chunks_20261119")) {
            String day = today.substring("game_log_chunks".length());
            assertEquals("brin " + day + "_from_ws_to_ws_idx,gin " + day + "_open_actor,gin " + day + "_open_target", indexes(today), today);
            assertEquals("CREATE INDEX " + today + "_open_actor ON public." + today + " USING gin (actor)",
                    text("SELECT indexdef FROM pg_indexes WHERE indexname = '" + today + "_open_actor'"), "fastupdate, the default");
            assertEquals("{toast_tuple_target=128}", text("SELECT reloptions::text FROM pg_class WHERE relname = '" + today + "'"));
        }
        assertEquals("game_log_chunks_20261117", text("SELECT tableoid::regclass::text FROM game_log_chunks WHERE from_ws = " + (D * DAY - 1)));
        assertEquals("game_log_chunks_20261118", text("SELECT tableoid::regclass::text FROM game_log_chunks WHERE from_ws = " + D * DAY));

        Pg.exec(url, "INSERT INTO staff_actions (world, action, detail) VALUES (1, 'test', '{}')");
        Pg.exec(url, "INSERT INTO handovers (at, realm, world, save_pass, pairing, giver, taker, item_id, noted, amount, cause)"
                + " VALUES (now(), 1, 1, 1, 0, 1, 2, 10, false, 5, 'trade')");
        assertEquals("staff_actions_" + months.get(0), text("SELECT tableoid::regclass::text FROM staff_actions"));
        assertEquals("handovers_" + months.get(0), text("SELECT tableoid::regclass::text FROM handovers"));

        Partitions.Pass third = pass(D, OptionalInt.empty());
        assertEquals(List.of(List.of(), List.of(), List.of()), List.of(third.made(), third.indexed(), third.dropped()),
                "a pass with nothing to do does nothing");
        assertEquals(List.of(), lines);
    }

    @Test
    void a_retention_drops_the_days_past_it_and_keeps_the_rest() throws Exception {
        for (long d = D; d <= D + 5; d++) {
            assertTrue(pass(d, OptionalInt.empty()).ran());
        }
        for (long d = D; d <= D + 6; d++) {
            insert(d * DAY + NOON);
        }
        Pg.exec(url, "INSERT INTO staff_actions (world, action, detail) VALUES (1, 'test', '{}')");
        Pg.exec(url, "INSERT INTO abuse_reports (at_ws, world, reporter_name, reported_name, reason) VALUES (" + D * DAY + ", 1, 'a', 'b', 4)");
        assertEquals(List.of(), pass(D + 5, OptionalInt.empty()).dropped(), "unset, the retention keeps every day");
        assertEquals(7, Pg.one(url, "SELECT count(*) FROM game_log"));

        Partitions.Pass p = pass(D + 5, OptionalInt.of(2));
        assertEquals(List.of("game_log_chunks_20261118", "game_log_chunks_20261119", "game_log_chunks_20261120"), p.dropped(),
                "a day is dropped once its every line is two days old");
        assertEquals(List.of("game_log_chunks_20261121", "game_log_chunks_20261122", "game_log_chunks_20261123", "game_log_chunks_20261124",
                "game_log_chunks_default"), partitions("game_log_chunks"));
        assertEquals(List.of((D + 3) * DAY + NOON, (D + 4) * DAY + NOON, (D + 5) * DAY + NOON, (D + 6) * DAY + NOON),
                longs("SELECT at_ws FROM game_log ORDER BY at_ws"));
        assertEquals(1, Pg.one(url, "SELECT count(*) FROM staff_actions"), "staff rows are kept whatever the retention");
        assertEquals(1, Pg.one(url, "SELECT count(*) FROM abuse_reports"), "abuse reports likewise");
        assertEquals(0, Pg.one(url, "SELECT count(*) FROM game_log_chunks_default"));
        assertEquals(List.of(), lines);
    }

    /** {@code login_history_retention_days}: a month of the login history is dropped once its every row is that old. */
    @Test
    void a_login_history_retention_drops_the_months_past_it() throws Exception {
        for (String t : List.of("game_session_log", "login_refusals")) {
            for (String m : List.of("2026-01", "2026-05")) {
                java.time.YearMonth ym = java.time.YearMonth.parse(m);
                Pg.exec(url, "CREATE TABLE " + t + "_" + m.replace("-", "") + " PARTITION OF " + t + " FOR VALUES FROM ("
                        + ym.atDay(1).toEpochDay() * DAY * 1000 + ") TO (" + ym.plusMonths(1).atDay(1).toEpochDay() * DAY * 1000 + ")");
            }
        }
        assertEquals(List.of(), Partitions.upkeep(db, D * DAY + NOON, OptionalInt.empty(), OptionalInt.empty(), lines::add).dropped()
                .stream().filter(n -> n.startsWith("login_")).toList(), "unset, every month is kept");
        Pg.exec(url, "INSERT INTO staff_actions (world, action, detail) VALUES (1, 'test', '{}')");

        Partitions.Pass p = Partitions.upkeep(db, D * DAY + NOON, OptionalInt.empty(), OptionalInt.of(200), lines::add);
        assertEquals(List.of("game_session_log_202601", "login_refusals_202601"), p.dropped().stream().sorted().toList(),
                "January's every row is more than 200 days old; May's last day is not");
        assertTrue(partitions("game_session_log").contains("game_session_log_202605"));
        assertTrue(partitions("login_refusals").contains("login_refusals_202605"));
        assertEquals(1, Pg.one(url, "SELECT count(*) FROM staff_actions"), "staff rows are kept whatever the retention");
        assertEquals(List.of(), lines);
    }

    /** A row no day's partition covers lands in the default and is written; that day's partition is then an ALERT. */
    @Test
    void a_row_before_any_day_partition_lands_in_the_default_and_is_not_refused() throws Exception {
        try (Deployment deployment = Fixtures.pg(url, "partitions store", Endpoint.Mode.STEPPED);
                WorldNode node = deployment.register(3, "Three", Fixtures.RADIUM, false)) {
            PgCharacterStore store = new PgCharacterStore(node, Fixtures.defaults(), 1);
            try {
                store.gameLogs().write(List.of(GameLogRow.of(GameLogRow.Table.CHAT_LOGS, D * DAY + NOON, 0, 0, "Alice", "early")));
                assertEquals(1, Pg.one(url, "SELECT count(*) FROM game_log_chunks_default WHERE message = '{early}'"));

                Partitions.Pass p = pass(D, OptionalInt.empty());
                assertTrue(p.made().contains("game_log_chunks_20261119") && !p.made().contains("game_log_chunks_20261118"),
                        String.valueOf(p.made()));
                assertTrue(p.made().stream().anyMatch(n -> n.startsWith("staff_actions_")), "the pass goes on past the refusal");
                assertEquals(1, lines.size(), String.valueOf(lines));
                assertTrue(lines.getFirst().startsWith("ALERT partitions: game_log_chunks_20261118 not made: game_log_chunks_default holds"
                        + " rows of its range, wall seconds " + D * DAY + " to " + (D + 1) * DAY), lines.getFirst());

                store.gameLogs().write(List.of(GameLogRow.of(GameLogRow.Table.CHAT_LOGS, D * DAY + NOON + 1, 0, 0, "Alice", "later"),
                        GameLogRow.of(GameLogRow.Table.CHAT_LOGS, (D + 1) * DAY, 0, 0, "Alice", "tomorrow")));
                assertEquals(2, Pg.one(url, "SELECT sum(cardinality(at_ws)) FROM game_log_chunks_default"),
                        "today's lines still go to the default");
                assertEquals("game_log_chunks_20261119", text("SELECT tableoid::regclass::text FROM game_log_chunks WHERE message = '{tomorrow}'"),
                        "a batch across midnight is a chunk each side");
            } finally {
                store.close();
            }
        }
    }

    @Test
    void one_world_passes_at_a_time() throws Exception {
        try (Connection c = db.dedicated("another world"); Statement s = c.createStatement()) {
            s.execute("SELECT pg_advisory_lock(" + Partitions.LOCK + ")");
            Partitions.Pass held = pass(D, OptionalInt.empty());
            assertFalse(held.ran(), "another world's pass holds the lock");
            assertEquals(List.of("game_log_chunks_default"), partitions("game_log_chunks"));
        }
        assertTrue(pass(D, OptionalInt.empty()).ran());
        assertEquals(List.of("game_log_chunks_20261118", "game_log_chunks_20261119", "game_log_chunks_default"), partitions("game_log_chunks"));
        try (Connection c = db.dedicated("the next world"); Statement s = c.createStatement();
                ResultSet rs = s.executeQuery("SELECT pg_try_advisory_lock(" + Partitions.LOCK + ")")) {
            rs.next();
            assertTrue(rs.getBoolean(1), "a pass that has returned holds the lock no longer, its session's end not waited for");
        }
    }

    /** A live heartbeat passes once the world's game clock is given: today's and tomorrow's partitions are made. */
    @Test
    void a_live_heartbeat_keeps_the_partitions() throws Exception {
        try (Deployment deployment = Fixtures.pg(url, "partitions beat", Endpoint.Mode.STEPPED);
                WorldNode node = deployment.register(3, "Three", Fixtures.RADIUM, false)) {
            node.log(lines::add);
            node.startHeartbeat(Duration.ofMillis(100));
            node.wallClock(() -> (D * DAY + NOON) * 1000);
            long until = System.nanoTime() + 20_000_000_000L;
            while (partitions("game_log_chunks").size() < 3 && System.nanoTime() < until) {
                Thread.sleep(50);
            }
            assertEquals(List.of("game_log_chunks_20261118", "game_log_chunks_20261119", "game_log_chunks_default"),
                    partitions("game_log_chunks"));
        }
    }

    /**
     * A closed day's lines are packed again a world and kind at a time, in their order, into chunks of up to a thousand,
     * before its GIN is made; a day with its index is left alone.
     */
    @Test
    void a_closed_day_is_packed_again_into_runs_of_a_thousand() throws Exception {
        pass(D - 1, OptionalInt.empty());
        long base = (D - 1) * DAY + 10;
        chunk(1, "chat", base, 1, 600);
        chunk(2, "chat", base, 1, 2);
        chunk(1, "chat", base, 601, 1500);
        chunk(1, "generic", base, 1, 1);
        assertEquals(List.of(), pass(D - 1, OptionalInt.empty()).indexed(), "the open day is left as written");

        Partitions.Pass p = pass(D, OptionalInt.empty());
        assertEquals(List.of("game_log_chunks_20261119_open_actor", "game_log_chunks_20261119_open_target", "game_log_chunks_20261117_actor",
                "game_log_chunks_20261117_target"), p.indexed());
        assertEquals("1 chat 1000 " + (base + 1) + " " + (base + 1000) + ", 1 chat 500 " + (base + 1001) + " " + (base + 1500)
                + ", 1 generic 1 " + (base + 1) + " " + (base + 1) + ", 2 chat 2 " + (base + 1) + " " + (base + 2),
                text("SELECT string_agg(concat_ws(' ', world, kind, cardinality(at_ws), from_ws, to_ws), ', ' ORDER BY id)"
                + " FROM game_log_chunks_20261117"));
        assertEquals(1500, Pg.one(url, "SELECT count(*) FROM (SELECT at_ws, actor, message, row_number() OVER (ORDER BY chunk, line) AS r"
                + " FROM game_log WHERE world = 1 AND kind = 'chat') x WHERE at_ws = " + base + " + r AND actor = r AND message = 'm' || r"),
                "every line kept, in its order");
        assertEquals(1, Pg.one(url, "SELECT count(*) FROM game_log_chunks_20261117 WHERE kind = 'generic' AND target IS NULL"));
        String ids = text("SELECT string_agg(id::text, ',' ORDER BY id) FROM game_log_chunks_20261117");

        assertEquals(List.of(), pass(D, OptionalInt.empty()).indexed());
        assertEquals(ids, text("SELECT string_agg(id::text, ',' ORDER BY id) FROM game_log_chunks_20261117"), "a packed day is left alone");
        assertEquals(List.of(), lines);
    }

    /**
     * {@code game_log_between} reads only the days of its time, the default aside, and of them the chunks the BRIN finds;
     * {@code game_log_by_actor} reads a closed day by its GIN. Their lines come in their order.
     */
    @Test
    void a_bounded_read_reads_only_its_days_and_chunks() throws Exception {
        pass(D - 1, OptionalInt.empty());
        pass(D + 1, OptionalInt.empty());
        Pg.exec(url, "INSERT INTO game_log_chunks (from_ws, to_ws, world, kind, at_ws, actor, message) VALUES"
                + " (" + (D * DAY + 10) + ", " + (D * DAY + 12) + ", 1, 'chat', ARRAY[" + (D * DAY + 12) + ", " + (D * DAY + 10) + "], ARRAY[7, NULL], ARRAY['b', 'a']),"
                + " (" + (D * DAY + 20) + ", " + (D * DAY + 20) + ", 1, 'generic', ARRAY[" + (D * DAY + 20) + "], NULL, ARRAY['c'])");
        long a = D * DAY;
        long b = (D + 1) * DAY - 1;
        String plan = plan("SELECT * FROM game_log_between(" + a + ", " + b + ")");
        assertTrue(plan.contains("game_log_chunks_20261118") && plan.contains("game_log_chunks_default"), plan);
        assertFalse(plan.contains("game_log_chunks_20261117") || plan.contains("game_log_chunks_20261119")
                || plan.contains("game_log_chunks_20261120"), plan);
        assertEquals(List.of(a + 12, a + 10, a + 20), longs("SELECT at_ws FROM game_log_between(" + a + ", " + b + ") ORDER BY chunk, line"));
        assertEquals(List.of(a + 12), longs("SELECT at_ws FROM game_log_between(" + (a + 11) + ", " + (a + 13) + ")"),
                "from the first second up to the last");

        String byActor = plan("SET LOCAL enable_seqscan = off; SELECT * FROM game_log_by_actor(7) WHERE chunk_from_ws < " + b);
        assertTrue(byActor.contains("game_log_chunks_20261118_actor") && !byActor.contains("game_log_chunks_20261119"), byActor);
        assertEquals(List.of(a + 12), longs("SELECT at_ws FROM game_log_by_actor(7)"));
        assertEquals(List.of(), lines);
    }

    /**
     * A day made before the open days had GINs is given them by the next pass, and a day closed before closed days had a
     * GIN on targets is given that one, neither packed again.
     */
    @Test
    void days_made_before_the_targets_gin_are_given_it() throws Exception {
        pass(D, OptionalInt.empty());
        Pg.exec(url, "DROP INDEX game_log_chunks_20261118_open_actor, game_log_chunks_20261118_open_target");
        insert(D * DAY + 5);
        assertEquals(List.of("game_log_chunks_20261118_open_actor", "game_log_chunks_20261118_open_target"), pass(D, OptionalInt.empty()).indexed());
        pass(D + 1, OptionalInt.empty());
        Pg.exec(url, "DROP INDEX game_log_chunks_20261118_target");
        String ids = text("SELECT string_agg(id::text, ',' ORDER BY id) FROM game_log_chunks_20261118");
        assertEquals(List.of("game_log_chunks_20261118_target"), pass(D + 1, OptionalInt.empty()).indexed());
        assertEquals(ids, text("SELECT string_agg(id::text, ',' ORDER BY id) FROM game_log_chunks_20261118"), "not packed again");
        assertEquals(List.of(), lines);
    }

    /**
     * A character's lines by target and by either party, today's by the open day's GINs and a closed day's by its own:
     * {@code game_log_by_target}, {@code game_log_by_party} and {@code game_log_by_actor}.
     */
    @Test
    void reads_by_actor_target_and_party_use_each_days_gins() throws Exception {
        pass(D, OptionalInt.empty());
        long t = D * DAY + 100;
        Pg.exec(url, "INSERT INTO game_log_chunks (from_ws, to_ws, world, kind, at_ws, actor, target, message) VALUES"
                + " (" + t + ", " + (t + 2) + ", 1, 'private', ARRAY[" + t + ", " + (t + 1) + ", " + (t + 2) + "], ARRAY[7, 8, 9],"
                + " ARRAY[8, 7, NULL], ARRAY['to 8', 'to 7', 'alone']),"
                + " (" + (t + 3) + ", " + (t + 3) + ", 1, 'trade', ARRAY[" + (t + 3) + "], ARRAY[9], ARRAY[7], NULL)");
        for (String day : List.of("open", "closed")) {
            if (day.equals("closed")) {
                pass(D + 1, OptionalInt.empty());
            }
            String index = day.equals("open") ? "game_log_chunks_20261118_open_" : "game_log_chunks_20261118_";
            String byTarget = plan("SET LOCAL enable_seqscan = off; SELECT * FROM game_log_by_target(7)");
            assertTrue(byTarget.contains(index + "target"), byTarget);
            String byParty = plan("SET LOCAL enable_seqscan = off; SELECT * FROM game_log_by_party(7)");
            assertTrue(byParty.contains(index + "target") && byParty.contains(index + "actor"), byParty);
            assertTrue(plan("SET LOCAL enable_seqscan = off; SELECT * FROM game_log_by_actor(7)").contains(index + "actor"), day);
            assertEquals(List.of(t + 1, t + 3), longs("SELECT at_ws FROM game_log_by_target(7) ORDER BY at_ws"), day);
            assertEquals(List.of(t, t + 1, t + 3), longs("SELECT at_ws FROM game_log_by_party(7) ORDER BY at_ws"), day);
            assertEquals(List.of(t), longs("SELECT at_ws FROM game_log_by_actor(7) ORDER BY at_ws"), day);
            assertEquals(List.of(), longs("SELECT at_ws FROM game_log_by_party(10)"), day);
        }
        assertEquals(List.of(), lines);
    }

    /** {@code game_log_retention_days} and {@code login_history_retention_days}: unset keep 365 days; a day at least. */
    @Test
    void the_retentions_keep_a_year_by_default_and_a_day_at_least() throws Exception {
        java.util.Properties p = new java.util.Properties();
        p.putAll(java.util.Map.of("database.url", "jdbc:postgresql://localhost/x", "database.user", "x", "realms", "radium",
                "world.1.name", "One", "world.1.realm", "radium", "world.1.data_root", "/srv", "world.1.conf", "a.conf"));
        java.nio.file.Path base = java.nio.file.Path.of("/");
        assertEquals(OptionalInt.of(365), DeploymentConfig.of(p, base).gameLogRetentionDays());
        p.setProperty("game_log_retention_days", " 90 ");
        assertEquals(OptionalInt.of(90), DeploymentConfig.of(p, base).gameLogRetentionDays());
        p.setProperty("game_log_retention_days", "0");
        IllegalArgumentException refused = org.junit.jupiter.api.Assertions.assertThrows(IllegalArgumentException.class,
                () -> DeploymentConfig.of(p, base));
        assertEquals("game_log_retention_days is at least 1, not 0; unset keeps 365 days", refused.getMessage());
        p.setProperty("game_log_retention_days", "90");
        assertEquals(OptionalInt.of(365), DeploymentConfig.of(p, base).loginHistoryRetentionDays());
        p.setProperty("login_history_retention_days", "30");
        assertEquals(OptionalInt.of(30), DeploymentConfig.of(p, base).loginHistoryRetentionDays());
    }

    private Partitions.Pass pass(long day, OptionalInt retention) throws Exception {
        return Partitions.upkeep(db, day * DAY + NOON, retention, lines::add);
    }

    private void insert(long at) {
        Pg.exec(url, "INSERT INTO game_log_chunks (from_ws, to_ws, world, kind, at_ws, actor, message) VALUES (" + at + ", " + at
                + ", 1, 'chat', ARRAY[" + at + "], ARRAY[1], ARRAY['x'])");
    }

    /** A chunk of {@code world}'s lines {@code from} to {@code to} of {@code kind}: line g at {@code base + g}, by actor g, "m" g. */
    private void chunk(int world, String kind, long base, int from, int to) {
        Pg.exec(url, "INSERT INTO game_log_chunks (from_ws, to_ws, world, kind, at_ws, actor, message) SELECT min(" + base + " + g), max("
                + base + " + g), " + world + ", '" + kind + "', array_agg(" + base + " + g ORDER BY g), array_agg(g::bigint ORDER BY g),"
                + " array_agg('m' || g ORDER BY g) FROM generate_series(" + from + ", " + to + ") g");
    }

    /** {@code table}'s indexes as {@code am name}, the table's name taken off the front, in name order. */
    private String indexes(String table) {
        return text("SELECT string_agg(am.amname || ' ' || substr(i.relname, length('game_log_chunks') + 1), ',' ORDER BY i.relname)"
                + " FROM pg_index x JOIN pg_class i ON i.oid = x.indexrelid JOIN pg_am am ON am.oid = i.relam WHERE x.indrelid = '" + table
                + "'::regclass");
    }

    /** This month's and next month's names by the database's clock, as the upkeep names them. */
    private List<String> months() {
        return List.of(text("SELECT to_char(now() AT TIME ZONE 'UTC', 'YYYYMM')"),
                text("SELECT to_char(date_trunc('month', now() AT TIME ZONE 'UTC') + interval '1 month', 'YYYYMM')"));
    }

    private List<String> partitions(String table) throws Exception {
        List<String> out = new ArrayList<>();
        try (Connection c = db.connection(); Statement s = c.createStatement(); ResultSet rs = s.executeQuery("SELECT c.relname FROM pg_inherits i"
                + " JOIN pg_class c ON c.oid = i.inhrelid WHERE i.inhparent = '" + table + "'::regclass ORDER BY c.relname")) {
            while (rs.next()) {
                out.add(rs.getString(1));
            }
            c.rollback();
        }
        return out;
    }

    /** {@code sql}'s plan, the statements before its last run first in the same transaction. */
    private String plan(String sql) throws Exception {
        StringBuilder out = new StringBuilder();
        try (Connection c = db.connection(); Statement s = c.createStatement()) {
            String[] statements = sql.split("; ");
            for (int i = 0; i < statements.length - 1; i++) {
                s.execute(statements[i]);
            }
            try (ResultSet rs = s.executeQuery("EXPLAIN (COSTS OFF) " + statements[statements.length - 1])) {
                while (rs.next()) {
                    out.append(rs.getString(1)).append('\n');
                }
            }
            c.rollback();
        }
        return out.toString();
    }

    private List<Long> longs(String sql) throws Exception {
        List<Long> out = new ArrayList<>();
        try (Connection c = db.connection(); Statement s = c.createStatement(); ResultSet rs = s.executeQuery(sql)) {
            while (rs.next()) {
                out.add(rs.getLong(1));
            }
            c.rollback();
        }
        return out;
    }

    private String text(String sql) {
        return db.idempotent(c -> {
            try (Statement s = c.createStatement(); ResultSet rs = s.executeQuery(sql)) {
                return rs.next() ? rs.getString(1) : null;
            }
        });
    }
}
