package fastrsc.backbone;

import static org.junit.jupiter.api.Assertions.assertEquals;

import fastrsc.backbone.admin.StaffRuleRows;
import fastrsc.backbone.bus.Endpoint;
import fastrsc.server.staff.StaffRules;
import java.io.IOException;
import java.io.InputStream;
import java.nio.charset.StandardCharsets;
import org.junit.jupiter.api.Test;

/**
 * {@code V17__see_private}: a deployment's {@code see_ip} and {@code read_pms} rows become one {@code see_private} row, the
 * stricter of the two, the default Admin standing for the one not moved; a deployment that moved neither keeps no row.
 */
class SeePrivateMigrationTest {

    private static String migrated(String rows) throws Exception {
        String url = Pg.fresh();
        Pg.exec(url, "CREATE TABLE schema_migrations (name text PRIMARY KEY, applied_at timestamptz NOT NULL DEFAULT now(),"
                + " checksum text)");
        for (String m : Database.MIGRATIONS) {
            if (m.equals("V17__see_private")) {
                break;
            }
            String sql = script(m);
            Pg.exec(url, sql);
            Pg.exec(url, "INSERT INTO schema_migrations (name, checksum) VALUES ('" + m + "', '" + Database.checksum(sql) + "')");
        }
        if (!rows.isEmpty()) {
            Pg.exec(url, "INSERT INTO staff_rules (capability, min_group) VALUES " + rows);
        }
        try (Deployment d = Fixtures.pg(url, "migrated", Endpoint.Mode.STEPPED)) {
            StaffRuleRows.read(d.db());
            String out = Pg.text(url, "SELECT string_agg(capability || ' ' || min_group, ', ' ORDER BY capability) FROM staff_rules");
            return out == null ? "" : out;
        }
    }

    @Test
    void the_stricter_of_the_two_thresholds_is_kept() throws Exception {
        assertEquals("see_private 2", migrated("('see_ip', 2), ('read_pms', 3)"));
        assertEquals("see_private 1", migrated("('see_ip', 2)"), "read_pms at its default, Admin, is the stricter");
        assertEquals("see_private 0", migrated("('read_pms', 0)"));
        assertEquals("audit_all 0", migrated("('audit_all', 0)"), "no row of either: none made");
        assertEquals(StaffRules.ADMIN, StaffRules.DEFAULT.minGroup(StaffRules.Capability.SEE_PRIVATE));
    }

    private static String script(String name) {
        try (InputStream in = Database.class.getResourceAsStream("db/" + name + ".sql")) {
            return new String(in.readAllBytes(), StandardCharsets.UTF_8);
        } catch (IOException e) {
            throw new IllegalStateException(e);
        }
    }
}
