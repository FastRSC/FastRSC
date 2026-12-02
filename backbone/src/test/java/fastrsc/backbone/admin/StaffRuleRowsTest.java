package fastrsc.backbone.admin;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertThrows;
import static org.junit.jupiter.api.Assertions.assertTrue;

import fastrsc.backbone.Deployment;
import fastrsc.backbone.Fixtures;
import fastrsc.backbone.Pg;
import fastrsc.backbone.bus.Endpoint;
import fastrsc.server.staff.StaffRules;
import fastrsc.server.staff.StaffRules.Capability;
import org.junit.jupiter.api.AfterEach;
import org.junit.jupiter.api.BeforeEach;
import org.junit.jupiter.api.Test;

/** The deployment's staff rules as the admin module and the worlds read them from {@code staff_rules}. */
class StaffRuleRowsTest {

    private String url;
    private Deployment deployment;

    @BeforeEach
    void up() {
        url = Pg.fresh();
        deployment = Fixtures.pg(url, "staff rules test", Endpoint.Mode.STEPPED);
    }

    @AfterEach
    void down() {
        deployment.close();
    }

    @Test
    void noRowsAreTheDefaults() {
        assertEquals(StaffRules.DEFAULT, StaffRuleRows.read(deployment.db()));
    }

    @Test
    void aRowMovesOneCapability() {
        StaffRuleRows.set(deployment.db(), Capability.SEE_PRIVATE, StaffRules.SUPER_MOD);
        StaffRules r = StaffRuleRows.read(deployment.db());
        assertTrue(r.allows(StaffRules.SUPER_MOD, Capability.SEE_PRIVATE));
        assertFalse(r.allows(StaffRules.SUPER_MOD, Capability.AUDIT_ALL));
        StaffRuleRows.set(deployment.db(), Capability.SEE_PRIVATE, StaffRules.ADMIN);
        assertEquals(StaffRules.DEFAULT, StaffRuleRows.read(deployment.db()));
        assertEquals(1, Pg.one(url, "SELECT count(*) FROM staff_rules"));
    }

    /** A world's staff row names its issuer's account by the issuer's name; the operator's tools (world 0) name none. */
    @Test
    void aWorldsStaffRowNamesItsIssuersAccount() {
        Pg.exec(url, "WITH u AS (INSERT INTO users (label, password, created_ms) VALUES ('Kestrel', 'x', 0) RETURNING id)"
                + " INSERT INTO accounts (username, username_hash, user_id, created_ws, creation_ip) SELECT 'Kestrel', 1, id, 1, '' FROM u");
        deployment.db().tx(c -> {
            fastrsc.backbone.store.AccountRows.staffRow(c, 3, null, null, "kestrel", "ban", "{}");
            fastrsc.backbone.store.AccountRows.staffRow(c, 0, null, null, "kestrel", "unban", "{}");
            return null;
        });
        long id = Pg.one(url, "SELECT id FROM accounts WHERE username = 'Kestrel'");
        assertEquals(id, Pg.one(url, "SELECT issuer_id FROM staff_actions WHERE action = 'ban'"));
        assertEquals(1, Pg.one(url, "SELECT count(*) FROM staff_actions WHERE action = 'unban' AND issuer_id IS NULL"));
    }

    @Test
    void groupsOffTheChainAreRefused() {
        assertThrows(IllegalArgumentException.class, () -> StaffRuleRows.set(deployment.db(), Capability.SEE_PRIVATE, StaffRules.DEV));
        assertThrows(IllegalStateException.class, () -> Pg.exec(url, "INSERT INTO staff_rules VALUES ('see_private', 5)"));
        Pg.exec(url, "INSERT INTO staff_rules VALUES ('see_ips', 2)");
        assertThrows(IllegalArgumentException.class, () -> StaffRuleRows.read(deployment.db()));
    }
}
