package fastrsc.backbone;

import static org.junit.jupiter.api.Assertions.assertEquals;

import fastrsc.backbone.bus.Endpoint;
import java.io.IOException;
import java.io.InputStream;
import java.nio.charset.StandardCharsets;
import org.junit.jupiter.api.Test;

/**
 * {@code V23__identity_cleanup} on a database at V22 holding what it reshapes: the user's mutes and map opt-out move
 * from its cache arrays to its columns, a key never stored staying null; each session's token login, where its epoch is
 * still the session's, onto the session; the sessions, the login history and the tokens renamed with every row; a
 * character's creation time and address left to its account; the former names as they were; a website session a
 * password login made ended, with the token it minted, and one a provider's sign-in made kept; the recovery, contact
 * and security change tables gone, until V25 makes them anew.
 */
class IdentityCleanupMigrationTest {

    private static final String CHARACTER_COLUMNS = "account_id, realm, created_ws, creation_ip, last_login_ws, last_ip, hair_colour,"
            + " top_colour, trouser_colour, skin_colour, head_sprite, body_sprite, male, block_chat, block_private, block_trade,"
            + " block_duel, camera_auto, one_mouse, sound_off, cache_key, cache_type, cache_value, quest_id, quest_stage, kill_npc,"
            + " kill_count, eq_slot, eq_item, eq_amount, eq_noted, inv_item, inv_amount, inv_noted, inv_worn, skill_cur, skill_max,"
            + " skill_xp, quest_points, pk_kills, pk_deaths, npc_kills, combat_style, fatigue, x, y";

    @Test
    @SuppressWarnings("try")
    void every_row_survives_in_the_new_shape() throws Exception {
        String url = Pg.fresh();
        Pg.exec(url, "CREATE TABLE schema_migrations (name text PRIMARY KEY, applied_at timestamptz NOT NULL DEFAULT now(),"
                + " checksum text)");
        for (String m : Database.MIGRATIONS) {
            if (m.equals("V23__identity_cleanup")) {
                break;
            }
            String sql = script(m);
            Pg.exec(url, sql);
            Pg.exec(url, "INSERT INTO schema_migrations (name, checksum) VALUES ('" + m + "', '" + Database.checksum(sql) + "')");
        }
        Pg.exec(url, "INSERT INTO realms (name) VALUES ('radium'), ('kimchi')");
        Pg.exec(url, "INSERT INTO cache_keys (name) VALUES ('mute_expires'), ('global_mute'), ('shadow_mute'), ('map_hidden'),"
                + " ('tutorial')");
        // Muted until a time, globally for good and shadow muted; hidden from the map; neither.
        Pg.exec(url, "INSERT INTO users (label, created_ms, cache_key, cache_type, cache_value) VALUES"
                + " ('muted', 0, (SELECT array_agg(id ORDER BY id) FROM cache_keys WHERE name IN ('mute_expires', 'global_mute',"
                + " 'shadow_mute')), '{3,3,2}', '{1900000000000,-1,true}'),"
                + " ('hidden', 0, (SELECT array_agg(id) FROM cache_keys WHERE name = 'map_hidden'), '{2}', '{true}'),"
                + " ('plain', 0, NULL, NULL, NULL)");
        Pg.exec(url, "INSERT INTO accounts (username, username_hash, user_id, former_name, created_ws, creation_ip)"
                + " SELECT 'Mute', 11, id, '', 1700000001, '10.0.0.1' FROM users WHERE label = 'muted'"
                + " UNION ALL SELECT 'Hide', 12, id, '$Hidden', 1700000002, '10.0.0.2' FROM users WHERE label = 'hidden'"
                + " UNION ALL SELECT 'Plain', 13, id, 'Oldplain', 1700000003, '10.0.0.3' FROM users WHERE label = 'plain'");
        Pg.exec(url, "INSERT INTO account_former_names (account_id, ord, former_name, change_type, changed_ws, changed_by, reason)"
                + " SELECT id, 0, 'Hidden', 1, 1600000000, 'Staff', 'released' FROM accounts WHERE username = 'Hide'"
                + " UNION ALL SELECT id, 0, 'Oldplain', 0, 1600000001, 'Plain', '' FROM accounts WHERE username = 'Plain'");
        Pg.exec(url, "INSERT INTO characters (" + CHARACTER_COLUMNS + ") SELECT a.id, r.id, a.created_ws, a.creation_ip, 0,"
                + " '10.9.9.9', 2, 8, 14, 0, 1, 2, true, 0, 0, 0, 0, false, false, false,"
                + " (SELECT array_agg(id) FROM cache_keys WHERE name = 'tutorial'), '{0}', '{1}', '{}', '{}', '{}', '{}', '{}', '{}',"
                + " '{}', '{}', '{}', '{}', '{}', '{}', '{1}', '{1}', '{0}', 0, 0, 0, 0, 0, 0, 120, 648 FROM accounts a, realms r");
        Pg.exec(url, "INSERT INTO sessions (account_id, epoch) SELECT id, CASE username WHEN 'Mute' THEN 5 WHEN 'Hide' THEN 3"
                + " ELSE 0 END FROM accounts");
        // The hidden user's website sessions: one a provider's sign-in made, one a password login made.
        Pg.exec(url, "INSERT INTO user_logins (user_id, provider, subject, linked_ms) SELECT id, 'discord', '1', 0 FROM users"
                + " WHERE label = 'hidden'");
        Pg.exec(url, "INSERT INTO website_sessions (id, token_sha256, account_id, staff, password_sha256, created_ms, last_seen_ms,"
                + " expires_ms, peer, user_agent, user_id, login_id) SELECT 'provider', '\\x11'::bytea, NULL, false, NULL, 0, 0,"
                + " 9000000000000, '', '', a.user_id, l.id FROM accounts a JOIN user_logins l ON l.user_id = a.user_id"
                + " WHERE a.username = 'Hide'"
                + " UNION ALL SELECT 'password', '\\x12'::bytea, id, false, '\\x99'::bytea, 0, 0, 9000000000000, '', '', user_id, NULL"
                + " FROM accounts WHERE username = 'Hide'");
        // A launcher's token of the muted user's, which opened its current session; a browser token of the hidden user's,
        // whose login was an epoch before the session's, minted by the provider's session; one the password login minted.
        Pg.exec(url, "INSERT INTO login_tokens (token_hash, kind, account_id, user_id, created_ms, expires_ms, idle_ms, label,"
                + " website_session)"
                + " SELECT '\\x01'::bytea, 'launcher', NULL, user_id, 0, 9000000000000, 1, 'box', NULL FROM accounts WHERE username = 'Mute'"
                + " UNION ALL SELECT '\\x02'::bytea, 'browser', id, user_id, 0, 9000000000000, 1, '', 'provider' FROM accounts"
                + " WHERE username = 'Hide'"
                + " UNION ALL SELECT '\\x03'::bytea, 'browser', id, user_id, 0, 9000000000000, 1, '', 'password' FROM accounts"
                + " WHERE username = 'Hide'");
        Pg.exec(url, "INSERT INTO token_logins (account_id, token_hash, epoch) SELECT id, '\\x01'::bytea, 5 FROM accounts WHERE username = 'Mute'"
                + " UNION ALL SELECT id, '\\x02'::bytea, 2 FROM accounts WHERE username = 'Hide'");
        Pg.exec(url, "INSERT INTO login_sessions (login_ms, instance, seq, world, realm, account_id, character_id, username, ip, port,"
                + " websocket, client_version, android, reconnect, response, logout_ms, logout_reason) SELECT"
                + " (extract(epoch FROM now()) * 1000)::bigint, 1, c.id::int, 1, c.realm, a.id, c.id, a.username, '10.9.9.9', 4000, true, 235,"
                + " false, false, 0, NULL, NULL FROM accounts a JOIN characters c ON c.account_id = a.id");
        try (Deployment d = Fixtures.pg(url, "migrated", Endpoint.Mode.STEPPED)) {
            assertEquals("Hide null null null t|Mute 1900000000000 -1 t f|Plain null null null f", users(url));
            assertEquals("0", Pg.text(url, "SELECT count(*) FROM information_schema.columns WHERE table_name = 'users'"
                    + " AND column_name LIKE 'cache%'"));

            assertEquals("Hide $Hidden Hidden:1|Mute  |Plain Oldplain Oldplain:0", Pg.text(url, "SELECT string_agg(a.username || ' '"
                    + " || a.former_name || ' ' || coalesce((SELECT string_agg(f.former_name || ':' || f.change_type, ',' ORDER BY f.ord)"
                    + " FROM account_former_names f WHERE f.account_id = a.id), ''), '|' ORDER BY a.username) FROM accounts a"));

            // V30 gives each character its session, the account's as it was.
            assertEquals("Hide 3 null|Mute 5 \\x01|Plain 0 null", Pg.text(url, "SELECT string_agg(a.username || ' ' || s.epoch || ' '"
                    + " || coalesce(s.token_hash::text, 'null'), '|' ORDER BY a.username) FROM (SELECT DISTINCT account_id, epoch, token_hash"
                    + " FROM game_sessions) s JOIN accounts a ON a.id = s.account_id"));
            assertEquals("\\x01 launcher|\\x02 browser", Pg.text(url, "SELECT string_agg(token_hash::text || ' ' || kind, '|'"
                    + " ORDER BY token_hash) FROM session_tokens"));
            assertEquals("6", Pg.text(url, "SELECT count(*) FROM game_session_log"));
            assertEquals("6", Pg.text(url, "SELECT count(*) FROM game_session_log_" + Pg.text(url,
                    "SELECT to_char(now() AT TIME ZONE 'UTC', 'YYYYMM')")));
            assertEquals("", Pg.text(url, "SELECT coalesce(string_agg(table_name, ' '), '') FROM information_schema.tables"
                    + " WHERE table_name IN ('sessions', 'token_logins', 'login_tokens', 'login_sessions')"));

            assertEquals("provider", Pg.text(url, "SELECT string_agg(id, ' ') FROM website_sessions"));
            // An operator's session has no provider login (V24).
            assertEquals("login_id YES", Pg.text(url, "SELECT string_agg(column_name || ' ' || is_nullable, ' ') FROM"
                    + " information_schema.columns WHERE table_name = 'website_sessions' AND column_name IN ('account_id',"
                    + " 'password_sha256', 'login_id')"));
            // V25 makes the account's recovery tables anew, empty, and the security change rows' under their role's name.
            assertEquals("", Pg.text(url, "SELECT coalesce(string_agg(table_name, ' '), '') FROM information_schema.tables"
                    + " WHERE table_name = 'security_events'"));
            assertEquals("0", Pg.text(url, "SELECT (SELECT count(*) FROM account_recovery) + (SELECT count(*) FROM"
                    + " account_recovery_attempts) + (SELECT count(*) FROM account_contact_details) + (SELECT count(*) FROM"
                    + " account_security_changes)"));
            assertEquals("0", Pg.text(url, "SELECT count(*) FROM information_schema.columns WHERE table_name = 'accounts'"
                    + " AND column_name = 'last_recovery_try'"));

            assertEquals("0", Pg.text(url, "SELECT count(*) FROM information_schema.columns WHERE table_name = 'characters'"
                    + " AND column_name IN ('created_ws', 'creation_ip')"));
            assertEquals("6 tutorial", Pg.text(url, "SELECT count(*) || ' ' || min(k.name) FROM characters c"
                    + " JOIN cache_keys k ON k.id = ANY (c.cache_key)"));
        }
    }

    /** Each user's account, mutes, shadow mute and map opt-out, as columns, by account name. */
    private static String users(String url) {
        return Pg.text(url, "SELECT string_agg(a.username || ' ' || coalesce(u.mute_until_ms::text, 'null') || ' '"
                + " || coalesce(u.global_mute_until_ms::text, 'null') || ' ' || coalesce(left(u.shadow_mute::text, 1), 'null') || ' '"
                + " || left(u.map_hidden::text, 1), '|' ORDER BY a.username) FROM users u JOIN accounts a ON a.user_id = u.id");
    }

    private static String script(String name) {
        try (InputStream in = Database.class.getResourceAsStream("db/" + name + ".sql")) {
            return new String(in.readAllBytes(), StandardCharsets.UTF_8);
        } catch (IOException e) {
            throw new IllegalStateException(e);
        }
    }
}
