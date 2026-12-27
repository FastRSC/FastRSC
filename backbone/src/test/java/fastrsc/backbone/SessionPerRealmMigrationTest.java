package fastrsc.backbone;

import static org.junit.jupiter.api.Assertions.assertEquals;

import fastrsc.backbone.bus.Endpoint;
import java.io.IOException;
import java.io.InputStream;
import java.nio.charset.StandardCharsets;
import org.junit.jupiter.api.Test;

/**
 * {@code V30__session_per_realm} on a populated database at V29: a session held on a Radium world stays that realm's,
 * the account's Kimchi character gets a free row at its epoch; a free session becomes a row for each character, its
 * opener kept; the privacy settings are Kimchi's in every realm; the online limit and the bus's kept state take the
 * realm. Then {@code V31__online_limit_per_realm}: the default limit is 300, a user's own kept.
 * A deliberate deviation (design §2, D-session-per-realm).
 */
class SessionPerRealmMigrationTest {

    private static final String CHARACTER_COLUMNS = "account_id, realm, last_login_ws, last_ip, hair_colour, top_colour, trouser_colour,"
            + " skin_colour, head_sprite, body_sprite, male, block_chat, block_private, block_trade, block_duel, camera_auto, one_mouse,"
            + " sound_off, cache_key, cache_type, cache_value, quest_id, quest_stage, kill_npc, kill_count, eq_slot, eq_item, eq_amount,"
            + " eq_noted, inv_item, inv_amount, inv_noted, inv_worn, skill_cur, skill_max, skill_xp, quest_points, pk_kills, pk_deaths,"
            + " npc_kills, combat_style, fatigue, x, y, holder";

    @Test
    void every_session_becomes_its_characters() throws Exception {
        String url = Pg.fresh();
        Pg.exec(url, "CREATE TABLE schema_migrations (name text PRIMARY KEY, applied_at timestamptz NOT NULL DEFAULT now(),"
                + " checksum text)");
        for (String m : Database.MIGRATIONS) {
            if (m.equals("V30__session_per_realm")) {
                break;
            }
            String sql = script(m);
            Pg.exec(url, sql);
            Pg.exec(url, "INSERT INTO schema_migrations (name, checksum) VALUES ('" + m + "', '" + Database.checksum(sql) + "')");
        }
        Pg.exec(url, "INSERT INTO realms (name) VALUES ('radium'), ('kimchi')");
        Pg.exec(url, "INSERT INTO worlds (number, realm, name, instance, up, heartbeat, booted_at) SELECT 1, id, 'One', 7, true, now(), now()"
                + " FROM realms WHERE name = 'radium'");
        Pg.exec(url, "INSERT INTO users (label, created_ms, online_limit) VALUES ('held', 0, null), ('free', 0, null), ('one', 0, 1)");
        Pg.exec(url, "INSERT INTO accounts (username, username_hash, user_id, former_name, created_ws, creation_ip)"
                + " SELECT 'Held', 1, id, '', 0, '' FROM users WHERE label = 'held'"
                + " UNION ALL SELECT 'Free', 2, id, '', 0, '' FROM users WHERE label = 'free'"
                + " UNION ALL SELECT 'One', 3, id, '', 0, '' FROM users WHERE label = 'one'");
        // Held and Free play in both realms, Kimchi's privacy settings theirs; One only in Radium.
        Pg.exec(url, "INSERT INTO characters (" + CHARACTER_COLUMNS + ") SELECT a.id, r.id, 0, '', 2, 8, 14, 0, 1, 2, true,"
                + " CASE r.name WHEN 'kimchi' THEN 1 ELSE 0 END, CASE r.name WHEN 'kimchi' THEN 2 ELSE 0 END,"
                + " CASE r.name WHEN 'kimchi' THEN 1 ELSE 2 END, 0, false, false, false, '{}', '{}', '{}', '{}', '{}', '{}', '{}',"
                + " '{}', '{}', '{}', '{}', '{}', '{}', '{}', '{}', '{1}', '{1}', '{0}', 0, 0, 0, 0, 0, 0, 120, 648,"
                + " CASE WHEN a.username = 'Held' AND r.name = 'radium' THEN 4 ELSE 0 END FROM accounts a, realms r"
                + " WHERE a.username <> 'One' OR r.name = 'radium'");
        Pg.exec(url, "INSERT INTO game_sessions (account_id, epoch, world, instance, token_hash) SELECT id, 4, 1, 7, '\\x01'::bytea"
                + " FROM accounts WHERE username = 'Held'"
                + " UNION ALL SELECT id, 9, NULL, NULL, '\\x02'::bytea FROM accounts WHERE username = 'Free'"
                + " UNION ALL SELECT id, 2, NULL, NULL, NULL FROM accounts WHERE username = 'One'");
        Pg.exec(url, "INSERT INTO bus_state (kind, key, from_world, instance, epoch, message_id, body) VALUES (1, 5, 1, 7, 1, 1,"
                + " '\\x00'::bytea)");
        try (Deployment _ = Fixtures.pg(url, "migrated", Endpoint.Mode.STEPPED)) {
            assertEquals("Free kimchi 9 - \\x02|Free radium 9 - \\x02|Held kimchi 4 - null|Held radium 4 1 \\x01|One radium 2 - null",
                    Pg.text(url, "SELECT string_agg(a.username || ' ' || r.name || ' ' || s.epoch || ' ' || coalesce(s.world::text, '-')"
                            + " || ' ' || coalesce(s.token_hash::text, 'null'), '|' ORDER BY a.username, r.name) FROM game_sessions s"
                            + " JOIN accounts a ON a.id = s.account_id JOIN realms r ON r.id = s.realm"));
            assertEquals("Held radium 4|Held kimchi 0", Pg.text(url, "SELECT string_agg(a.username || ' ' || r.name || ' ' || c.holder, '|'"
                    + " ORDER BY c.holder DESC) FROM characters c JOIN accounts a ON a.id = c.account_id JOIN realms r ON r.id = c.realm"
                    + " WHERE a.username = 'Held'"), "each character's holder as it was");
            assertEquals("1 2 1 0|1 2 1 0|1 2 1 0|1 2 1 0|0 0 2 0", Pg.text(url, "SELECT string_agg(c.block_chat || ' ' || c.block_private"
                    + " || ' ' || c.block_trade || ' ' || c.block_duel, '|' ORDER BY a.username <> 'One' DESC, c.id) FROM characters c"
                    + " JOIN accounts a ON a.id = c.account_id"), "Kimchi's privacy settings in every realm");
            assertEquals("1 2 1 0|1 2 1 0|0 0 2 0", Pg.text(url, "SELECT string_agg(block_chat || ' ' || block_private || ' '"
                    + " || block_trade || ' ' || block_duel, '|' ORDER BY username <> 'One' DESC, id) FROM accounts"),
                    "the account's, which V45 takes from its characters");
            assertEquals("true", Pg.text(url, "SELECT online_admits(a.id, r.id, 30)::text FROM accounts a, realms r WHERE a.username = 'Held'"
                    + " AND r.name = 'kimchi'"));
            assertEquals("300 1", Pg.text(url, "SELECT p.default_online_limit || ' ' || u.online_limit FROM signup_policy p, users u"
                    + " WHERE u.label = 'one'"), "V31's default per realm; a user's own limit kept, now a realm's");
            assertEquals("0", Pg.text(url, "SELECT count(*) FROM bus_state WHERE scope <> 0"), "every kept message unscoped");
            assertEquals("kind,key,scope", Pg.text(url, "SELECT string_agg(a.attname, ',' ORDER BY array_position(i.indkey::int2[], a.attnum))"
                    + " FROM pg_index i JOIN pg_attribute a ON a.attrelid = i.indrelid AND a.attnum = ANY (i.indkey)"
                    + " WHERE i.indrelid = 'bus_state'::regclass AND i.indisprimary"));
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
