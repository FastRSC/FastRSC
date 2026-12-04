package fastrsc.backbone;

import static org.junit.jupiter.api.Assertions.assertEquals;

import fastrsc.backbone.bus.Endpoint;
import java.io.IOException;
import java.io.InputStream;
import java.nio.charset.StandardCharsets;
import org.junit.jupiter.api.Test;

/**
 * {@code V20__realm_names}: realms named authentic and cabbage become radium and kimchi in place, their ids and the rows
 * that refer to them kept; another realm keeps its name.
 */
class RealmNamesMigrationTest {

    @Test
    @SuppressWarnings("try")
    void the_former_names_are_renamed_in_place() throws Exception {
        String url = Pg.fresh();
        Pg.exec(url, "CREATE TABLE schema_migrations (name text PRIMARY KEY, applied_at timestamptz NOT NULL DEFAULT now(),"
                + " checksum text)");
        for (String m : Database.MIGRATIONS) {
            if (m.equals("V20__realm_names")) {
                break;
            }
            String sql = script(m);
            Pg.exec(url, sql);
            Pg.exec(url, "INSERT INTO schema_migrations (name, checksum) VALUES ('" + m + "', '" + Database.checksum(sql) + "')");
        }
        Pg.exec(url, "INSERT INTO realms (id, name) VALUES (1, 'authentic'), (6, 'cabbage'), (9, 'second')");
        Pg.exec(url, "INSERT INTO worlds (number, realm, name, instance, up, heartbeat, booted_at)"
                + " VALUES (1, 1, '1', 1, false, now(), now()), (1001, 6, '1001', 2, false, now(), now())");
        try (Deployment d = Fixtures.pg(url, "migrated", Endpoint.Mode.STEPPED)) {
            assertEquals("1 radium, 6 kimchi, 9 second",
                    Pg.text(url, "SELECT string_agg(id || ' ' || name, ', ' ORDER BY id) FROM realms"));
            assertEquals("1 radium, 1001 kimchi", Pg.text(url, "SELECT string_agg(w.number || ' ' || r.name, ', '"
                    + " ORDER BY w.number) FROM worlds w JOIN realms r ON r.id = w.realm"));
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
