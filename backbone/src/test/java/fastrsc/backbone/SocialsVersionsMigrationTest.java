package fastrsc.backbone;

import static org.junit.jupiter.api.Assertions.assertEquals;

import fastrsc.backbone.bus.Endpoint;
import java.io.IOException;
import java.io.InputStream;
import java.nio.charset.StandardCharsets;
import org.junit.jupiter.api.Test;

/**
 * {@code V45__socials_versions} on a populated database at V44: each account's four privacy settings are those of its
 * last saved character, a character never saved coming last, and none for an account with no character; its friends,
 * ignores and characters are as they were; every account starts at place 0 on the bus with no delayed ignores of its
 * own. A deliberate deviation (design §2, D-socials-every-realm).
 */
class SocialsVersionsMigrationTest {

    private static final String CHARACTER_COLUMNS = "account_id, realm, last_login_ws, last_ip, hair_colour, top_colour, trouser_colour,"
            + " skin_colour, head_sprite, body_sprite, male, block_chat, block_private, block_trade, block_duel, camera_auto, one_mouse,"
            + " sound_off, cache_key, cache_type, cache_value, quest_id, quest_stage, kill_npc, kill_count, eq_slot, eq_item, eq_amount,"
            + " eq_noted, inv_item, inv_amount, inv_noted, inv_worn, skill_cur, skill_max, skill_xp, quest_points, pk_kills, pk_deaths,"
            + " npc_kills, combat_style, fatigue, x, y, holder, saved_at";

    /** The rows a migration must leave as they are, as one digest of each table's rows in a fixed order. */
    private static final String KEPT = "SELECT (SELECT md5(coalesce(string_agg(f::text, '|' ORDER BY f.account_id, f.hash), ''))"
            + " FROM account_friends f) || ' ' || (SELECT md5(coalesce(string_agg(i::text, '|' ORDER BY i.account_id, i.hash, i.nth),"
            + " '')) FROM account_ignores i) || ' ' || (SELECT md5(coalesce(string_agg(c::text, '|' ORDER BY c.id), '')) FROM characters c)";

    @Test
    void the_privacy_settings_become_the_accounts_and_nothing_else_moves() throws Exception {
        String url = Pg.fresh();
        Pg.exec(url, "CREATE TABLE schema_migrations (name text PRIMARY KEY, applied_at timestamptz NOT NULL DEFAULT now(),"
                + " checksum text)");
        for (String m : Database.MIGRATIONS) {
            if (m.equals("V45__socials_versions")) {
                break;
            }
            String sql = script(m);
            Pg.exec(url, sql);
            Pg.exec(url, "INSERT INTO schema_migrations (name, checksum) VALUES ('" + m + "', '" + Database.checksum(sql) + "')");
        }
        Pg.exec(url, "INSERT INTO realms (name) VALUES ('radium'), ('kimchi')");
        Pg.exec(url, "INSERT INTO users (label, created_ms) VALUES ('u', 0)");
        Pg.exec(url, "INSERT INTO accounts (username, username_hash, user_id, former_name, created_ws, creation_ip)"
                + " SELECT n, h, (SELECT id FROM users), '', 0, '' FROM (VALUES ('Same', 1), ('Split', 2), ('Unsaved', 3), ('Lonely', 4)) v (n, h)");
        // Same: both realms alike. Split: Kimchi's saved last. Unsaved: Radium's saved, Kimchi's never.
        Pg.exec(url, "INSERT INTO characters (" + CHARACTER_COLUMNS + ") SELECT a.id, r.id, 0, '', 2, 8, 14, 0, 1, 2, true, p.c, p.p, p.t,"
                + " p.d, false, false, false, '{}', '{}', '{}', '{}', '{}', '{}', '{}', '{}', '{}', '{}', '{}', '{}', '{}', '{}', '{}',"
                + " '{1}', '{1}', '{0}', 0, 0, 0, 0, 0, 0, 120, 648, 0, p.s FROM accounts a JOIN (VALUES"
                + " ('Same', 'radium', 1, 2, 0, 1, timestamptz '2026-12-01'), ('Same', 'kimchi', 1, 2, 0, 1, timestamptz '2026-12-02'),"
                + " ('Split', 'radium', 1, 1, 1, 1, timestamptz '2026-12-03'), ('Split', 'kimchi', 2, 0, 2, 0, timestamptz '2026-12-04'),"
                + " ('Unsaved', 'radium', 0, 2, 0, 0, timestamptz '2026-12-01'), ('Unsaved', 'kimchi', 1, 0, 0, 0, NULL))"
                + " p (n, realm, c, p, t, d, s) ON p.n = a.username JOIN realms r ON r.name = p.realm");
        Pg.exec(url, "INSERT INTO account_friends (account_id, hash, ord, name, former_name) SELECT id, 77, 0, 'Pal', 'Old' FROM accounts"
                + " WHERE username = 'Split' UNION ALL SELECT id, 78, 1, 'Mate', '' FROM accounts WHERE username = 'Split'");
        Pg.exec(url, "INSERT INTO account_ignores (account_id, hash, nth, ord, former_hash) SELECT id, 90, 0, 0, 91 FROM accounts"
                + " WHERE username IN ('Split', 'Same') UNION ALL SELECT id, 90, 1, 1, 91 FROM accounts WHERE username = 'Same'");
        String kept = Pg.text(url, KEPT);
        try (Deployment _ = Fixtures.pg(url, "migrated", Endpoint.Mode.STEPPED)) {
            assertEquals("Lonely 0 0 0 0|Same 1 2 0 1|Split 2 0 2 0|Unsaved 0 2 0 0", Pg.text(url, "SELECT string_agg(username || ' '"
                    + " || block_chat || ' ' || block_private || ' ' || block_trade || ' ' || block_duel, '|' ORDER BY username)"
                    + " FROM accounts"), "each account's, its last saved character's");
            assertEquals("0 0", Pg.text(url, "SELECT count(*) FILTER (WHERE socials_version <> 0) || ' ' || count(*) FILTER (WHERE"
                    + " delayed_ignores <> '') FROM accounts"), "every account at the bus's start, its delayed ignores its characters'");
            assertEquals(kept, Pg.text(url, KEPT), "the friends, ignores and characters as they were");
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
