package fastrsc.backbone;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertTrue;

import java.io.InputStream;
import java.nio.charset.StandardCharsets;
import java.sql.Connection;
import java.sql.ResultSet;
import java.sql.Statement;
import java.util.ArrayList;
import java.util.List;
import java.util.OptionalInt;
import org.junit.jupiter.api.Test;

/**
 * V5__game_log_packed on a database whose {@code game_log} is V1's table of lines: each day's lines are packed into that
 * day of {@code game_log_chunks}, a chunk a world, kind and second, and read back through the {@code game_log} view as
 * they were, in their order; a closed day takes its GIN at the next upkeep.
 */
class GameLogMigrationTest {

    private static final long DAY = Partitions.DAY;
    private static final long D = java.time.LocalDate.of(2026, 11, 18).toEpochDay();

    @Test
    void each_day_is_packed_and_read_back_as_it_was() throws Exception {
        String url = Pg.fresh();
        String v1 = script("V1__schema");
        Pg.exec(url, v1);
        Pg.exec(url, "CREATE TABLE schema_migrations (name text PRIMARY KEY, applied_at timestamptz NOT NULL DEFAULT now(), checksum text)");
        Pg.exec(url, "INSERT INTO schema_migrations (name, checksum) VALUES ('V1__schema', '" + Database.checksum(v1) + "')");
        Pg.exec(url, "CREATE TABLE game_log_20261117 PARTITION OF game_log FOR VALUES FROM (" + (D - 1) * DAY + ") TO (" + D * DAY + ")");
        Pg.exec(url, "CREATE INDEX game_log_20261117_actor ON game_log_20261117 (actor, at_ws)");
        Pg.exec(url, "CREATE TABLE game_log_20261118 PARTITION OF game_log FOR VALUES FROM (" + D * DAY + ") TO (" + (D + 1) * DAY + ")");
        long y = (D - 1) * DAY + 100;
        long t = D * DAY + 100;
        Pg.exec(url, "INSERT INTO game_log (at_ws, world, kind, actor, target, message, detail) VALUES"
                + " (" + y + ", 1, 'chat', 5, NULL, 'second', NULL),"
                + " (" + y + ", 1, 'chat', NULL, NULL, 'first', '{\"sender\": \"Nobody\"}'),"
                + " (" + y + ", 2, 'chat', 6, NULL, 'other world', NULL),"
                + " (" + y + ", 1, 'drop', 5, NULL, NULL, '{\"item\": 10, \"amount\": 3, \"npc\": 4}'),"
                + " (" + (y + 1) + ", 1, 'trade', 5, 6, NULL, '{\"player1_items\": \"\"}'),"
                + " (" + t + ", 1, 'generic', NULL, NULL, 'today', NULL),"
                + " (" + (D + 5) * DAY + ", 1, 'live_feed', 5, NULL, 'past every day', NULL)");
        List<String> before = lines(url, "ctid");

        try (Database db = Pg.open(url, "migrated")) {
            assertEquals(before, lines(url, "chunk, line"), "every line, as it was, in its order");
            assertEquals("v", text(url, "SELECT relkind::text FROM pg_class WHERE relname = 'game_log'"));
            assertEquals("game_log_chunks_20261117,game_log_chunks_20261118,game_log_chunks_default", text(url,
                    "SELECT string_agg(c.relname, ',' ORDER BY c.relname) FROM pg_inherits i JOIN pg_class c ON c.oid = i.inhrelid"
                    + " WHERE i.inhparent = 'game_log_chunks'::regclass"));
            assertEquals("{toast_tuple_target=128}", text(url, "SELECT reloptions::text FROM pg_class WHERE relname = 'game_log_chunks_20261117'"));
            assertEquals("CHECK ((to_ws < " + D * DAY + "))", text(url, "SELECT pg_get_constraintdef(oid) FROM pg_constraint"
                    + " WHERE conrelid = 'game_log_chunks_20261117'::regclass AND contype = 'c'"));
            assertEquals(6, Pg.one(url, "SELECT count(*) FROM game_log_chunks"), "a chunk a world, kind and second");
            assertEquals(1, Pg.one(url, "SELECT count(*) FROM game_log_chunks WHERE world = 1 AND kind = 'chat' AND from_ws = " + y
                    + " AND to_ws = " + y + " AND actor = '{5,NULL}' AND target IS NULL AND message = '{second,first}'"));
            assertEquals(1, Pg.one(url, "SELECT count(*) FROM game_log_chunks_default WHERE kind = 'live_feed'"));

            Partitions.Pass p = Partitions.upkeep(db, D * DAY + DAY / 2, OptionalInt.empty(), line -> {});
            assertTrue(p.indexed().contains("game_log_chunks_20261117_actor"), String.valueOf(p.indexed()));
        }
    }

    private static List<String> lines(String url, String order) throws Exception {
        List<String> out = new ArrayList<>();
        try (Connection c = new org.postgresql.Driver().connect(url, props()); Statement s = c.createStatement();
                ResultSet rs = s.executeQuery("SELECT at_ws, world, kind, actor, target, message, detail::text FROM game_log"
                        + " ORDER BY world, kind, at_ws, " + order)) {
            while (rs.next()) {
                StringBuilder b = new StringBuilder();
                for (int i = 1; i <= 7; i++) {
                    b.append(i == 1 ? "" : " | ").append(rs.getString(i));
                }
                out.add(b.toString());
            }
        }
        return out;
    }

    private static String text(String url, String sql) throws Exception {
        try (Connection c = new org.postgresql.Driver().connect(url, props()); Statement s = c.createStatement();
                ResultSet rs = s.executeQuery(sql)) {
            return rs.next() ? rs.getString(1) : null;
        }
    }

    private static java.util.Properties props() {
        java.util.Properties p = new java.util.Properties();
        p.setProperty("user", "postgres");
        return p;
    }

    private static String script(String name) throws Exception {
        try (InputStream in = Database.class.getResourceAsStream("db/" + name + ".sql")) {
            return new String(in.readAllBytes(), StandardCharsets.UTF_8);
        }
    }
}
