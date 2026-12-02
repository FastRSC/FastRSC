package fastrsc.backbone;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertTrue;

import fastrsc.backbone.admin.Accounts;
import fastrsc.backbone.bus.Endpoint;
import fastrsc.backbone.store.PgCharacterStore;
import fastrsc.server.login.Passwords;
import fastrsc.server.persist.CharacterStore;
import java.io.IOException;
import java.io.InputStream;
import java.nio.charset.StandardCharsets;
import java.nio.file.Path;
import java.util.List;
import java.util.Map;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

/**
 * {@code V13__users} on a database of accounts made before users: each account becomes a user of its own with the
 * account's rank, ban, mutes, {@code map_hidden}, password and legacy salt, nothing merged, so every account's game
 * login reads what it read before; a password login's website session made before stays valid.
 */
class UsersMigrationTest {

    @TempDir
    Path dir;

    /** An account as the schema before users held it. */
    private record Before(String name, int rank, long banned, String password, String salt, String key, String value) {}

    private static final List<Before> ACCOUNTS = List.of(
            new Before("Boss", 0, 0, Passwords.hash("Boss", "bosspass", ""), "", null, null),
            new Before("Moddy", 3, 0, Passwords.hash("Moddy", "modpass1", ""), "", "mute_expires", "1900000000000"),
            new Before("Banned", 10, -1, Passwords.hash("Banned", "banpass1", ""), "", "global_mute", "-1"),
            new Before("Hidden", 10, 0, Passwords.hash("Hidden", "hidepass", "pepper"), "pepper", "map_hidden", "true"),
            new Before("Bot0001", 10, 0, Passwords.hash("Bot0001", "botpass1", ""), "", null, null),
            new Before("Bot0002", 10, 0, Passwords.hash("Bot0002", "botpass1", ""), "", null, null));

    private static final Map<String, String> PLAIN = Map.of("Boss", "bosspass", "Moddy", "modpass1", "Banned", "banpass1",
            "Hidden", "hidepass", "Bot0001", "botpass1", "Bot0002", "botpass1");

    @Test
    void each_account_made_before_users_is_a_user_of_its_own_and_logs_in_as_before() throws Exception {
        String url = Pg.fresh();
        upTo(url, "V13__users");
        int hash = 1;
        for (Before b : ACCOUNTS) {
            String cache = "NULL, NULL, NULL";
            if (b.key() != null) {
                Pg.exec(url, "INSERT INTO cache_keys (name) VALUES ('" + b.key() + "') ON CONFLICT DO NOTHING");
                int type = b.value().equals("true") ? 2 : 3;
                cache = "ARRAY[(SELECT id FROM cache_keys WHERE name = '" + b.key() + "')]::smallint[], ARRAY[" + type + "]::smallint[],"
                        + " ARRAY['" + b.value() + "']";
            }
            Pg.exec(url, "INSERT INTO accounts (username, username_hash, rank, banned_until_ms, cache_key, cache_type, cache_value,"
                    + " password, password_salt, created_ws, creation_ip) VALUES ('" + b.name() + "', " + hash++ + ", " + b.rank() + ", "
                    + b.banned() + ", " + cache + ", '" + b.password() + "', '" + b.salt() + "', 1700000000, '10.0.0.1')");
            Pg.exec(url, "INSERT INTO sessions (account_id) SELECT id FROM accounts WHERE username = '" + b.name() + "'");
        }
        String before = Pg.text(url, "SELECT string_agg(username || ' ' || rank || ' ' || banned_until_ms || ' ' || coalesce(cache_value::text, '-')"
                + " || ' ' || password || ' ' || password_salt, '|' ORDER BY id) FROM accounts");

        try (Deployment d = Fixtures.pg(url, "migrated", Endpoint.Mode.STEPPED)) {
            assertEquals(ACCOUNTS.size(), Pg.one(url, "SELECT count(DISTINCT user_id) FROM accounts"), "a user each");
            assertEquals(ACCOUNTS.size(), Pg.one(url, "SELECT count(*) FROM users"), "nothing merged, nothing more");
            assertEquals(before, Pg.text(url, "SELECT string_agg(a.username || ' ' || u.rank || ' ' || u.banned_until_ms || ' '"
                    + " || coalesce(u.cache_value::text, '-') || ' ' || u.password || ' ' || u.password_salt, '|' ORDER BY a.id)"
                    + " FROM accounts a JOIN users u ON u.id = a.user_id"), "each user holds its account's state");
            assertEquals(0, Pg.one(url, "SELECT count(*) FROM accounts a JOIN users u ON u.id = a.user_id WHERE u.label <> a.username"
                    + " OR u.created_ms <> a.created_ws * 1000"));
            assertEquals(0, Pg.one(url, "SELECT count(*) FROM information_schema.columns WHERE table_name = 'users'"
                    + " AND column_name = 'made_for'"));

            try (WorldNode node = d.register(90, "Setup", Fixtures.AUTHENTIC, false);
                    PgCharacterStore store = new PgCharacterStore(node, Fixtures.defaults(), 2)) {
                for (Before b : ACCOUNTS) {
                    CharacterStore.LoginData login = store.loginData(b.name()).join().orElseThrow();
                    assertTrue(Passwords.check(PLAIN.get(b.name()), login.salt(), login.password()), b.name() + "'s game password");
                    assertFalse(Passwords.check("wrongpass", login.salt(), login.password()));
                    assertEquals(b.banned(), login.banned(), b.name() + "'s ban, as the game login reads it");
                }
            }
            Accounts accounts = new Accounts(d, Map.of(Fixtures.AUTHENTIC, Accounts.RealmRules.DEFAULT), () -> null, id -> null, dir,
                    System::currentTimeMillis);
            assertEquals(0, accounts.lookup("Boss").group());
            assertEquals(3, accounts.lookup("Moddy").group());
            assertEquals(1_900_000_000_000L, accounts.lookup("Moddy").muteExpires());
            assertEquals(-1, accounts.lookup("Banned").globalMute());
            // A change of one account is its own user's alone: the bots, which shared a password, are two users.
            accounts.setGroup("Bot0001", "Moderator", false);
            assertEquals(10, accounts.lookup("Bot0002").group());
        }
    }

    /**
     * A website session a password login started before users, as the production host's were: after the migration it is the session
     * of its account's own user, shown by the account's name with that user's accounts and their characters (an account
     * that never played has none); it ends at its next check once password logins are off, and every such session of
     * anyone's ends at the next sign-in, used again or not.
     */
    @Test
    void a_password_logins_session_made_before_users_is_its_accounts_users_until_password_logins_are_off() throws Exception {
        String url = Pg.fresh();
        upTo(url, "V13__users");
        Pg.exec(url, "INSERT INTO realms (name) VALUES ('" + Fixtures.AUTHENTIC + "')");
        String[][] made = {{"Tester", "0", "testpass"}, {"test", "3", "testpas2"}};
        java.util.List<String> tokens = new java.util.ArrayList<>();
        int hash = 1;
        for (String[] a : made) {
            String stored = Passwords.hash(a[0], a[2], "");
            Pg.exec(url, "INSERT INTO accounts (username, username_hash, rank, password, created_ws, creation_ip) VALUES ('" + a[0]
                    + "', " + hash++ + ", " + a[1] + ", '" + stored + "', 1700000000, '10.0.0.1')");
            Pg.exec(url, "INSERT INTO sessions (account_id) SELECT id FROM accounts WHERE username = '" + a[0] + "'");
            String token = "T".repeat(42) + a[0].length();
            tokens.add(token);
            long now = System.currentTimeMillis();
            Pg.exec(url, "INSERT INTO website_sessions (id, token_sha256, account_id, staff, password_sha256, created_ms, last_seen_ms,"
                    + " expires_ms, peer, user_agent) SELECT 's-" + a[0] + "', '\\x" + hex(sha256(token)) + "', id, true, '\\x"
                    + hex(sha256(stored + "\n")) + "', " + now + ", " + now + ", " + (now + 86_400_000L) + ", '10.0.0.1', ''"
                    + " FROM accounts WHERE username = '" + a[0] + "'");
        }
        Pg.exec(url, "INSERT INTO characters (account_id, realm, created_ws, creation_ip, last_login_ws, last_ip, hair_colour,"
                + " top_colour, trouser_colour, skin_colour, head_sprite, body_sprite, male, block_chat, block_private,"
                + " block_trade, block_duel, camera_auto, one_mouse, sound_off, cache_key, cache_type, cache_value, quest_id,"
                + " quest_stage, kill_npc, kill_count, eq_slot, eq_item, eq_amount, eq_noted, inv_item, inv_amount, inv_noted,"
                + " inv_worn, skill_cur, skill_max, skill_xp, quest_points, pk_kills, pk_deaths, npc_kills, combat_style,"
                + " fatigue, x, y) SELECT a.id, 1, 1700000000, '10.0.0.1', 1764300000, '10.0.0.7', 2, 8, 14, 0, 1, 2, true,"
                + " 0, 0, 0, 0, false, false, false, '{}', '{}', '{}', '{}', '{}', '{}', '{}', '{}', '{}', '{}', '{}', '{}',"
                + " '{}', '{}', '{}', '{1}', '{5}', '{0}', 0, 0, 0, 0, 0, 0, 120, 648 FROM accounts a WHERE a.username = 'Tester'");

        try (Deployment d = Fixtures.pg(url, "migrated", Endpoint.Mode.STEPPED)) {
            Accounts accounts = new Accounts(d, Map.of(Fixtures.AUTHENTIC, Accounts.RealmRules.DEFAULT), () -> null, id -> null, dir,
                    System::currentTimeMillis);
            Accounts.MapPolicy on = Accounts.MapPolicy.of(true);
            for (int i = 0; i < made.length; i++) {
                Accounts.MapSession s = accounts.mapResolve(tokens.get(i), on);
                assertTrue(s != null, made[i][0] + "'s session survives the migration");
                long user = Pg.one(url, "SELECT user_id FROM accounts WHERE username = '" + made[i][0] + "'");
                assertEquals(user, s.userId(), "the session is its account's own user's");
                assertEquals(made[i][0], s.username());
                assertEquals("password", s.via());
                assertEquals(List.of(made[i][0]), s.characters());
                fastrsc.backbone.admin.Users.User u = accounts.users().user(s.userId());
                assertEquals(made[i][0], u.label());
                assertEquals(i == 0 ? 1 : 0, u.accounts().getFirst().characters().size(),
                        "the account's characters, none for an account that never played");
            }
            Accounts.MapPolicy off = on.withPasswordLogins(false);
            assertEquals(null, accounts.mapResolve(tokens.get(0), off), "password logins off: ended at its next check");
            assertEquals("revoked: password logins off", Pg.text(url, "SELECT detail ->> 'reason' FROM staff_actions WHERE action ="
                    + " 'map_session' AND detail ->> 'session' = 's-Tester'"));
            long tester = Pg.one(url, "SELECT user_id FROM accounts WHERE username = 'Tester'");
            fastrsc.backbone.admin.Users.SignedIn in = accounts.users().signIn(new fastrsc.backbone.admin.Users.Proved("discord", "1",
                    "me", "Me", ""));
            accounts.users().link(null, tester, "discord", "2", false);
            accounts.userLogin(tester, Pg.one(url, "SELECT id FROM user_logins WHERE subject = '2'"), "10.0.0.1", "", off);
            assertEquals(0, Pg.one(url, "SELECT count(*) FROM website_sessions WHERE password_sha256 IS NOT NULL"),
                    "the next sign-in ends every password login's session, used again or not");
            assertTrue(in.made());
        }
    }

    /** The schema's migrations before {@code stop}, run one by one and recorded as a boot records them. */
    private static void upTo(String url, String stop) {
        Pg.exec(url, "CREATE TABLE schema_migrations (name text PRIMARY KEY, applied_at timestamptz NOT NULL DEFAULT now(),"
                + " checksum text)");
        for (String m : Database.MIGRATIONS) {
            if (m.equals(stop)) {
                break;
            }
            String sql = script(m);
            Pg.exec(url, sql);
            Pg.exec(url, "INSERT INTO schema_migrations (name, checksum) VALUES ('" + m + "', '" + Database.checksum(sql) + "')");
        }
    }

    private static byte[] sha256(String s) throws Exception {
        return java.security.MessageDigest.getInstance("SHA-256").digest(s.getBytes(StandardCharsets.UTF_8));
    }

    private static String hex(byte[] b) {
        return java.util.HexFormat.of().formatHex(b);
    }

    private static String script(String name) {
        try (InputStream in = Database.class.getResourceAsStream("db/" + name + ".sql")) {
            return new String(in.readAllBytes(), StandardCharsets.UTF_8);
        } catch (IOException e) {
            throw new IllegalStateException(e);
        }
    }
}
