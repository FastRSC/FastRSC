package fastrsc.backbone;

import static org.junit.jupiter.api.Assertions.assertEquals;

import fastrsc.backbone.bus.Endpoint;
import java.io.IOException;
import java.io.InputStream;
import java.nio.charset.StandardCharsets;
import org.junit.jupiter.api.Test;

/**
 * {@code V36__hosted_memory} on a database at V35: the hosted bots' memory tables, keyed by character, by user and world,
 * and by user. A deliberate deviation (design §2, D-hosted-engine).
 */
class HostedMemoryMigrationTest {

    @Test
    void the_tables_are_added_to_a_database_at_v35() {
        String url = Pg.fresh();
        Pg.exec(url, "CREATE TABLE schema_migrations (name text PRIMARY KEY, applied_at timestamptz NOT NULL DEFAULT now(),"
                + " checksum text)");
        for (String m : Database.MIGRATIONS) {
            if (m.equals("V36__hosted_memory")) {
                break;
            }
            String sql = script(m);
            Pg.exec(url, sql);
            Pg.exec(url, "INSERT INTO schema_migrations (name, checksum) VALUES ('" + m + "', '" + Database.checksum(sql) + "')");
        }
        try (Deployment _ = Fixtures.pg(url, "migrated", Endpoint.Mode.STEPPED)) {
            assertEquals("hosted_memory character_id|hosted_user_memory user_id|hosted_world_memory user_id,world",
                    Pg.text(url, "SELECT string_agg(t.relname || ' ' || k.cols, '|' ORDER BY t.relname) FROM pg_index i"
                            + " JOIN pg_class t ON t.oid = i.indrelid CROSS JOIN LATERAL (SELECT string_agg(a.attname, ','"
                            + " ORDER BY array_position(i.indkey::int2[], a.attnum)) cols FROM pg_attribute a WHERE a.attrelid = i.indrelid"
                            + " AND a.attnum = ANY (i.indkey)) k WHERE t.relname LIKE 'hosted\\_%memory' AND i.indisprimary"));
            assertEquals(1L, Pg.one(url, "SELECT count(*) FROM schema_migrations WHERE name = 'V36__hosted_memory'"));
        }
    }

    private static String script(String name) {
        try (InputStream in = Database.class.getResourceAsStream("db/" + name + ".sql")) {
            return new String(in.readAllBytes(), StandardCharsets.UTF_8);
        } catch (IOException e) {
            throw new IllegalStateException(e);
        }
    }
}
