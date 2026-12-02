package fastrsc.backbone;

import static org.junit.jupiter.api.Assertions.assertEquals;

import fastrsc.backbone.bus.Endpoint;
import java.io.IOException;
import java.io.InputStream;
import java.nio.charset.StandardCharsets;
import org.junit.jupiter.api.Test;

/**
 * {@code V19__ip_sanction_list_for_good}: a host held for good and not listed, as a ban for good of a host held for a
 * while left it, is listed, so a reload holds it still; a timed hold is not, and a listed host stays as it is.
 */
class IpSanctionListMigrationTest {

    @Test
    @SuppressWarnings("try")
    void every_host_held_for_good_is_listed() throws Exception {
        String url = Pg.fresh();
        Pg.exec(url, "CREATE TABLE schema_migrations (name text PRIMARY KEY, applied_at timestamptz NOT NULL DEFAULT now(),"
                + " checksum text)");
        for (String m : Database.MIGRATIONS) {
            if (m.equals("V19__ip_sanction_list_for_good")) {
                break;
            }
            String sql = script(m);
            Pg.exec(url, sql);
            Pg.exec(url, "INSERT INTO schema_migrations (name, checksum) VALUES ('" + m + "', '" + Database.checksum(sql) + "')");
        }
        Pg.exec(url, "INSERT INTO ip_sanctions (kind, host, expires_ms) VALUES ('ban', '10.0.0.1', NULL), ('ban', '10.0.0.2', NULL),"
                + " ('ban', '10.0.0.3', 5000), ('mute', '10.0.0.4', NULL)");
        Pg.exec(url, "INSERT INTO ip_sanction_list (kind, host) VALUES ('ban', '10.0.0.2'), ('ban', '10.0.0.9')");
        try (Deployment d = Fixtures.pg(url, "migrated", Endpoint.Mode.STEPPED)) {
            assertEquals("ban 10.0.0.1, ban 10.0.0.2, ban 10.0.0.9, mute 10.0.0.4",
                    Pg.text(url, "SELECT string_agg(kind || ' ' || host, ', ' ORDER BY kind, host) FROM ip_sanction_list"));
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
