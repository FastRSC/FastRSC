package fastrsc.backbone;

import static org.junit.jupiter.api.Assertions.assertEquals;

import java.io.IOException;
import java.io.InputStream;
import java.nio.charset.StandardCharsets;
import org.junit.jupiter.api.Test;

/**
 * A character's experience is a bigint array whether the schema was made whole or migrated, and the migration keeps
 * each stored int: one stored negative, upstream's int past 2^31, becomes its unsigned value (Skills.java:214). A
 * deliberate deviation (design §2, D-uncapped-experience).
 */
class SkillXpBigintTest {

    private static final String TYPE = "SELECT format_type(atttypid, atttypmod) FROM pg_attribute WHERE attrelid = 'characters'::regclass"
            + " AND attname = 'skill_xp'";

    @Test
    void a_new_schema_keeps_experience_as_bigints() {
        String url = Pg.fresh();
        Pg.open(url, "new").close();

        assertEquals("bigint[]", text(url, TYPE));
    }

    @Test
    void a_migrated_database_keeps_each_count_and_reads_a_wrapped_one_unsigned() {
        String url = Pg.fresh();
        String v1 = script("V1__schema");
        Pg.exec(url, v1);
        Pg.exec(url, "CREATE TABLE schema_migrations (name text PRIMARY KEY, applied_at timestamptz NOT NULL DEFAULT now(),"
                + " checksum text)");
        Pg.exec(url, "INSERT INTO schema_migrations (name, checksum) VALUES ('V1__schema', '" + Database.checksum(v1) + "')");
        Pg.exec(url, "INSERT INTO realms (name) VALUES ('authentic')");
        Pg.exec(url, "INSERT INTO accounts (username, username_hash, password, created_ws, creation_ip)"
                + " VALUES ('alice', 1, 'x', 1700000000, '10.0.0.1'), ('bob', 2, 'x', 1700000000, '10.0.0.1')");
        Pg.exec(url, "INSERT INTO characters (account_id, realm, created_ws, creation_ip, last_login_ws, last_ip, hair_colour,"
                + " top_colour, trouser_colour, skin_colour, head_sprite, body_sprite, male, block_chat, block_private,"
                + " block_trade, block_duel, camera_auto, one_mouse, sound_off, cache_key, cache_type, cache_value, quest_id,"
                + " quest_stage, kill_npc, kill_count, eq_slot, eq_item, eq_amount, eq_noted, inv_item, inv_amount, inv_noted,"
                + " inv_worn, skill_cur, skill_max, skill_xp, quest_points, pk_kills, pk_deaths, npc_kills, combat_style,"
                + " fatigue, x, y) SELECT a.id, 1, 1700000000, '10.0.0.1', 1764300000, '10.0.0.7', 2, 8, 14, 0, 1, 2, true,"
                + " 0, 0, 0, 0, false, false, false, '{}', '{}', '{}', '{}', '{}', '{}', '{}', '{}', '{}', '{}', '{}', '{}',"
                + " '{}', '{}', '{}', '{1,1,1,1,1,1}', '{1,1,1,1,1,1}',"
                + " CASE a.username WHEN 'alice' THEN '{0,4000,2147483647,-2147483648,-294967296,-1}'::integer[] ELSE '{}' END,"
                + " 0, 0, 0, 0, 0, 0, 120, 648 FROM accounts a");

        Pg.open(url, "migrated").close();

        assertEquals("bigint[]", text(url, TYPE));
        assertEquals("{0,4000,2147483647,2147483648,4000000000,4294967295}", text(url,
                "SELECT c.skill_xp::text FROM characters c JOIN accounts a ON a.id = c.account_id WHERE a.username = 'alice'"));
        assertEquals("{}", text(url,
                "SELECT c.skill_xp::text FROM characters c JOIN accounts a ON a.id = c.account_id WHERE a.username = 'bob'"));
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
