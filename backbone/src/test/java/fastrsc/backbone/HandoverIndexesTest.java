package fastrsc.backbone;

import static org.junit.jupiter.api.Assertions.assertEquals;

import java.io.IOException;
import java.io.InputStream;
import java.nio.charset.StandardCharsets;
import org.junit.jupiter.api.Test;

/**
 * {@code handovers}' indexes are by giver and by taker, on every partition, whether the schema was made whole or a
 * database made by {@code V1__schema} alone, its rows in it, was migrated.
 */
class HandoverIndexesTest {

    private static final String INDEXES = "SELECT string_agg(indexname, ',' ORDER BY indexname) FROM pg_indexes"
            + " WHERE tablename = 'handovers'";

    @Test
    void a_new_schema_indexes_handovers_by_giver_and_taker() {
        String url = Pg.fresh();
        Pg.open(url, "new").close();

        assertEquals("handovers_giver,handovers_taker", text(url, INDEXES));
    }

    @Test
    void a_database_of_the_first_schema_keeps_its_rows_and_loses_the_item_index() {
        String url = Pg.fresh();
        String v1 = script("V1__schema");
        Pg.exec(url, v1);
        Pg.exec(url, "CREATE TABLE schema_migrations (name text PRIMARY KEY, applied_at timestamptz NOT NULL DEFAULT now(),"
                + " checksum text)");
        Pg.exec(url, "INSERT INTO schema_migrations (name, checksum) VALUES ('V1__schema', '" + Database.checksum(v1) + "')");
        Pg.exec(url, "CREATE TABLE handovers_202611 PARTITION OF handovers FOR VALUES FROM ('2026-11-01 00:00:00+00')"
                + " TO ('2026-12-01 00:00:00+00')");
        Pg.exec(url, "INSERT INTO handovers (at, realm, world, save_pass, pairing, giver, taker, item_id, noted, amount, cause)"
                + " VALUES ('2026-11-27 01:02:53+00', 1, 1, 274506, 29887604846493697, 22, 6, 10, false, 150000, 'trade')");

        Pg.open(url, "migrated").close();

        assertEquals("handovers_giver,handovers_taker", text(url, INDEXES));
        assertEquals("handovers_202611_giver_at_idx,handovers_202611_taker_at_idx", text(url, INDEXES.replace("'handovers'",
                "'handovers_202611'")));
        assertEquals(1, Pg.one(url, "SELECT count(*) FROM handovers WHERE taker = 6 AND item_id = 10"));
    }

    private static String script(String name) {
        try (InputStream in = Database.class.getResourceAsStream("db/" + name + ".sql")) {
            return new String(in.readAllBytes(), StandardCharsets.UTF_8);
        } catch (IOException e) {
            throw new IllegalStateException(e);
        }
    }

    private static String text(String url, String sql) {
        try (var c = new org.postgresql.Driver().connect(url, props()); var s = c.createStatement(); var rs = s.executeQuery(sql)) {
            rs.next();
            return rs.getString(1);
        } catch (java.sql.SQLException e) {
            throw new IllegalStateException(e);
        }
    }

    private static java.util.Properties props() {
        java.util.Properties p = new java.util.Properties();
        p.setProperty("user", "postgres");
        return p;
    }
}
