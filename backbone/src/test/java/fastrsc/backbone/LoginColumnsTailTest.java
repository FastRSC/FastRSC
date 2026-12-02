package fastrsc.backbone;

import static org.junit.jupiter.api.Assertions.assertEquals;

import java.io.IOException;
import java.io.InputStream;
import java.nio.charset.StandardCharsets;
import org.junit.jupiter.api.Test;

/**
 * A character's login time and IP are the last columns of its row, after those every save changes, whether the schema
 * was made whole or a database made by {@code V1__schema} alone, its characters in it, was migrated.
 */
class LoginColumnsTailTest {

    private static final String LAST = "SELECT string_agg(attname, ',' ORDER BY attnum) FROM (SELECT attname, attnum FROM pg_attribute"
            + " WHERE attrelid = 'characters'::regclass AND attnum > 0 AND NOT attisdropped ORDER BY attnum DESC LIMIT 4) a";

    @Test
    void a_new_schema_ends_the_character_row_with_the_login() {
        String url = Pg.fresh();
        Pg.open(url, "new").close();

        assertEquals("save_seq,saved_at,last_login_ws,last_ip", text(url, LAST));
    }

    @Test
    void a_database_of_the_first_schema_keeps_each_characters_login() {
        String url = Pg.fresh();
        String v1 = script("V1__schema");
        Pg.exec(url, v1);
        Pg.exec(url, "CREATE TABLE schema_migrations (name text PRIMARY KEY, applied_at timestamptz NOT NULL DEFAULT now(),"
                + " checksum text)");
        Pg.exec(url, "INSERT INTO schema_migrations (name, checksum) VALUES ('V1__schema', '" + Database.checksum(v1) + "')");
        Pg.exec(url, "INSERT INTO realms (name) VALUES ('authentic')");
        Pg.exec(url, "INSERT INTO accounts (username, username_hash, password, created_ws, creation_ip)"
                + " VALUES ('alice', 1, 'x', 1700000000, '10.0.0.1')");
        Pg.exec(url, "INSERT INTO characters (account_id, realm, created_ws, creation_ip, last_login_ws, last_ip, hair_colour,"
                + " top_colour, trouser_colour, skin_colour, head_sprite, body_sprite, male, block_chat, block_private,"
                + " block_trade, block_duel, camera_auto, one_mouse, sound_off, cache_key, cache_type, cache_value, quest_id,"
                + " quest_stage, kill_npc, kill_count, eq_slot, eq_item, eq_amount, eq_noted, inv_item, inv_amount, inv_noted,"
                + " inv_worn, skill_cur, skill_max, skill_xp, quest_points, pk_kills, pk_deaths, npc_kills, combat_style,"
                + " fatigue, x, y) SELECT a.id, 1, 1700000000, '10.0.0.1', 1764300000, '10.0.0.7', 2, 8, 14, 0, 1, 2, true,"
                + " 0, 0, 0, 0, false, false, false, '{}', '{}', '{}', '{}', '{}', '{}', '{}', '{}', '{}', '{}', '{}', '{}',"
                + " '{}', '{}', '{}', '{1}', '{1}', '{0}', 0, 0, 0, 0, 0, 0, 120, 648 FROM accounts a");

        Pg.open(url, "migrated").close();

        assertEquals("save_seq,saved_at,last_login_ws,last_ip", text(url, LAST));
        assertEquals("1764300000 10.0.0.7 120 648", text(url, "SELECT last_login_ws || ' ' || last_ip || ' ' || x || ' ' || y"
                + " FROM characters"));
        assertEquals("true", text(url, "SELECT bool_and(attnotnull)::text FROM pg_attribute WHERE attrelid = 'characters'::regclass"
                + " AND attname IN ('last_login_ws', 'last_ip')"));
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
