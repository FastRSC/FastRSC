package fastrsc.backbone.admin;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertNotEquals;
import static org.junit.jupiter.api.Assertions.assertNotNull;
import static org.junit.jupiter.api.Assertions.assertNull;
import static org.junit.jupiter.api.Assertions.assertThrows;
import static org.junit.jupiter.api.Assertions.assertTrue;

import fastrsc.backbone.Deployment;
import fastrsc.backbone.Fixtures;
import fastrsc.backbone.Pg;
import fastrsc.backbone.bus.Endpoint;
import java.nio.charset.StandardCharsets;
import java.nio.file.Path;
import java.security.MessageDigest;
import java.sql.Connection;
import java.sql.ResultSet;
import java.sql.Statement;
import java.time.Duration;
import java.util.ArrayList;
import java.util.HexFormat;
import java.util.List;
import java.util.concurrent.atomic.AtomicLong;
import org.junit.jupiter.api.AfterEach;
import org.junit.jupiter.api.BeforeEach;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

/**
 * The world map's sessions in {@code website_sessions}: the token a login hands out, of which only its hash is kept; the
 * sliding expiry and its cap; the logout; and the session's end at a ban, a password change or a change of group.
 */
class MapSessionsTest {

    private static final Accounts.MapPolicy STAFF = Accounts.MapPolicy.of(false);
    private static final Accounts.MapPolicy EVERYONE = Accounts.MapPolicy.of(true);
    private static final long DAY = Duration.ofDays(1).toMillis();

    @TempDir
    Path dir;
    private Deployment deployment;
    private Accounts accounts;
    private final AtomicLong now = new AtomicLong(AccountsTest.NOW);

    @BeforeEach
    void up() {
        deployment = Fixtures.pg(Pg.fresh(), "map sessions test", Endpoint.Mode.STEPPED);
        accounts = AccountsTest.accounts(deployment, null, dir, now::get);
        accounts.create("Kestrel", "hunter22", "0.0.0.0");
        accounts.setGroup("Kestrel", "Moderator", false);
        accounts.create("Plain Joe", "hunter22", "0.0.0.0");
    }

    @AfterEach
    void down() {
        deployment.close();
    }

    private List<String> query(String sql) throws Exception {
        List<String> out = new ArrayList<>();
        try (Connection c = deployment.db().connection(); Statement s = c.createStatement(); ResultSet rs = s.executeQuery(sql)) {
            int n = rs.getMetaData().getColumnCount();
            while (rs.next()) {
                List<String> row = new ArrayList<>();
                for (int i = 1; i <= n; i++) {
                    row.add(String.valueOf(rs.getObject(i)));
                }
                out.add(String.join(" ", row));
            }
            c.commit();
        }
        return out;
    }

    private List<String> ends() throws Exception {
        return query("SELECT detail->>'session', detail->>'reason' FROM staff_actions WHERE action = 'map_session'"
                + " AND detail->>'event' = 'end' ORDER BY id");
    }

    private static String sha256(String s) throws Exception {
        return HexFormat.of().formatHex(MessageDigest.getInstance("SHA-256").digest(s.getBytes(StandardCharsets.UTF_8)));
    }

    private Accounts.MapSession login(String name, Accounts.MapPolicy policy) {
        return accounts.mapLogin(name, "hunter22", "10.0.0.7", "Mozilla/5.0 test", policy);
    }

    @Test
    void staff_is_a_group_the_deployments_staff_rules_give_a_capability_a_player_moderator_among_them() throws Exception {
        accounts.create("Kite", "hunter22", "0.0.0.0");
        accounts.setGroup("Kite", "8", false);
        Accounts.MapSession pmod = login("Kite", STAFF);
        assertTrue(pmod.staff(), "a Player Moderator holds staff capabilities: staff");
        assertTrue(accounts.mapResolve(pmod.token(), STAFF).staff());
        assertTrue(login("Kestrel", STAFF).staff());
        assertFalse(login("Plain Joe", EVERYONE).staff(), "a player is not");
        for (fastrsc.server.staff.StaffRules.Capability c : fastrsc.server.staff.StaffRules.Capability.values()) {
            StaffRuleRows.set(deployment.db(), c, 3);
        }
        assertNull(accounts.mapResolve(pmod.token(), STAFF), "no capability left to the group: its session ends");
        assertEquals(List.of("revoked: group changed"), query("SELECT detail->>'reason' FROM staff_actions"
                + " WHERE action = 'map_session' AND detail->>'event' = 'end'"));
    }

    @Test
    void a_login_hands_out_a_new_random_token_of_which_only_its_hash_is_kept() throws Exception {
        Accounts.MapSession in = login("kestrel", STAFF);
        assertTrue(in.token().matches("[A-Za-z0-9_-]{43}"), in.token());
        assertTrue(in.id().matches("[0-9a-f]{32}"), in.id());
        assertNotEquals(in.id(), in.token(), "the id logs name is not the credential");
        assertEquals(AccountsTest.NOW + Duration.ofDays(30).toMillis(), in.expiresMs());
        assertEquals(List.of(in.id() + " true 10.0.0.7 Mozilla/5.0 test " + AccountsTest.NOW + " " + in.expiresMs()),
                query("SELECT id, staff, peer, user_agent, created_ms, expires_ms FROM website_sessions"));
        assertEquals(List.of(sha256(in.token())), query("SELECT encode(token_sha256, 'hex') FROM website_sessions"));
        assertTrue(query("SELECT t::text FROM website_sessions t").stream().noneMatch(r -> r.contains(in.token())), "the token is not kept");
        assertTrue(query("SELECT detail::text FROM staff_actions").stream().noneMatch(r -> r.contains(in.token())));

        Accounts.MapSession again = login("Kestrel", STAFF);
        assertNotEquals(in.token(), again.token(), "every login a new token");
        assertNotEquals(in.id(), again.id());

        Accounts.MapSession found = accounts.mapResolve(in.token(), STAFF);
        assertNotNull(found);
        assertEquals(in.id(), found.id());
        assertEquals("Kestrel", found.username());
        assertTrue(found.staff());
        assertEquals(List.of("Kestrel"), found.characters());
        assertNull(found.token(), "a token is handed out at its login alone");

        assertNull(accounts.mapResolve(null, STAFF));
        assertNull(accounts.mapResolve("", STAFF));
        assertNull(accounts.mapResolve("not a token", STAFF));
        assertNull(accounts.mapResolve("A".repeat(43), STAFF), "a token no login handed out");
        assertNull(accounts.mapResolve(in.token() + "x", STAFF));
        assertNull(accounts.mapResolve(sha256(in.token()), STAFF), "nor its hash");
        assertEquals(2, query("SELECT id FROM website_sessions").size());

        accounts.mapLogin("Kestrel", "hunter22", "p", "u".repeat(300), STAFF);
        assertEquals(List.of("256"), query("SELECT max(length(user_agent)) FROM website_sessions"), "a long User-Agent is cut, not refused");
    }

    @Test
    void a_session_lasts_thirty_days_after_its_last_use_and_ninety_at_most() throws Exception {
        long t0 = now.get();
        Accounts.MapSession in = login("Kestrel", STAFF);
        now.set(t0 + 29 * DAY);
        assertEquals(t0 + 59 * DAY, accounts.mapResolve(in.token(), STAFF).expiresMs(), "each use moves the end on");
        now.addAndGet(Accounts.MAP_RENEW_MS - 1);
        assertEquals(t0 + 59 * DAY, accounts.mapResolve(in.token(), STAFF).expiresMs(), "at most once a minute");
        now.set(t0 + 58 * DAY);
        assertEquals(t0 + 88 * DAY, accounts.mapResolve(in.token(), STAFF).expiresMs());
        now.set(t0 + 87 * DAY);
        assertEquals(t0 + 90 * DAY, accounts.mapResolve(in.token(), STAFF).expiresMs(), "never past ninety days from the login");
        now.set(t0 + 90 * DAY - 1);
        assertNotNull(accounts.mapResolve(in.token(), STAFF));
        now.set(t0 + 90 * DAY);
        assertNull(accounts.mapResolve(in.token(), STAFF));
        assertEquals(List.of(), query("SELECT id FROM website_sessions"));
        assertEquals(List.of(in.id() + " expired"), ends());

        Accounts.MapSession idle = login("Kestrel", STAFF);
        assertEquals(StateOf.VALID, state(idle));
        now.addAndGet(30 * DAY);
        assertEquals(StateOf.INVALID, state(idle), "read without being ended");
        assertNull(accounts.mapResolve(idle.token(), STAFF), "thirty days unused");
        assertEquals(StateOf.GONE, state(idle));

        Accounts.MapSession stale = login("Kestrel", STAFF);
        now.addAndGet(31 * DAY);
        Accounts.MapSession fresh = login("Kestrel", STAFF);
        assertEquals(List.of(fresh.id()), query("SELECT id FROM website_sessions"), "a login clears the expired rows");
        assertEquals(List.of(in.id() + " expired", idle.id() + " expired", stale.id() + " expired"), ends(), "each end recorded");
    }

    @Test
    void a_logout_deletes_the_row() throws Exception {
        Accounts.MapSession in = login("Kestrel", STAFF);
        Accounts.MapSession other = login("Kestrel", STAFF);
        accounts.mapLogout(in.id(), "logout");
        assertNull(accounts.mapResolve(in.token(), STAFF));
        assertEquals(List.of(other.id()), query("SELECT id FROM website_sessions"), "the account's other session stays");
        assertEquals(Accounts.Refusal.NOT_FOUND,
                assertThrows(Accounts.Refused.class, () -> accounts.mapLogout(in.id(), "logout")).kind());
        assertTrue(accounts.mapLogoutByToken(other.token(), "logout"), "by its token too");
        assertFalse(accounts.mapLogoutByToken(other.token(), "logout"));
        assertFalse(accounts.mapLogoutByToken("garbage", "logout"));
        assertEquals(List.of(), query("SELECT id FROM website_sessions"));
        assertEquals(List.of(in.id() + " logout", other.id() + " logout"), ends());
        assertEquals(2, query("SELECT 1 FROM staff_actions WHERE action = 'map_session' AND detail->>'event' = 'login'").size());
    }

    @Test
    void a_ban_leaves_the_session_and_takes_its_staff_view_until_it_is_lifted() throws Exception {
        Accounts.MapSession in = login("Kestrel", STAFF);
        accounts.ban("Kestrel", 5, "test");
        Accounts.MapSession banned = accounts.mapResolve(in.token(), STAFF);
        assertNotNull(banned, "a ban refuses the game's login, never the website's");
        assertFalse(banned.staff(), "but takes every staff capability");
        assertEquals(List.of("Kestrel"), banned.characters(), "its own characters stay its");
        assertEquals(10, accounts.staffActor(in.token(), "10.0.0.7", STAFF).group(), "its reads a player's");
        Accounts.MapSession fresh = login("Kestrel", STAFF);
        assertFalse(fresh.staff(), "a banned account logs in, as a player");
        accounts.unban("Kestrel");
        assertTrue(accounts.mapResolve(in.token(), STAFF).staff(), "lifted: staff again");
        assertTrue(accounts.mapResolve(fresh.token(), STAFF).staff(), "both sessions");
        assertEquals(List.of(), ends(), "no session ended");
    }

    @Test
    void a_password_change_ends_every_session_of_the_account() throws Exception {
        Accounts.MapSession a = login("Kestrel", STAFF);
        Accounts.MapSession b = login("Kestrel", STAFF);
        Accounts.MapSession joe = login("Plain Joe", EVERYONE);
        accounts.setPassword("Kestrel", "newpass1");
        assertNull(accounts.mapResolve(a.token(), STAFF));
        assertNull(accounts.mapResolve(b.token(), STAFF));
        assertNotNull(accounts.mapResolve(joe.token(), EVERYONE), "another account's stays");
        assertEquals(List.of(a.id() + " revoked: password changed", b.id() + " revoked: password changed"), ends());
        assertNotNull(accounts.mapResolve(accounts.mapLogin("Kestrel", "newpass1", "p", null, STAFF).token(), STAFF),
                "the new password logs in");
    }

    @Test
    void a_change_of_group_ends_the_session_so_the_next_login_is_of_the_new_group() throws Exception {
        Accounts.MapSession mod = login("Kestrel", EVERYONE);
        Accounts.MapSession joe = login("Plain Joe", EVERYONE);
        assertTrue(mod.staff());
        assertFalse(joe.staff());
        accounts.setGroup("Kestrel", "10", false);
        accounts.setGroup("Plain Joe", "Moderator", false);
        assertNull(accounts.mapResolve(mod.token(), EVERYONE), "a demoted moderator loses the staff view");
        assertNull(accounts.mapResolve(joe.token(), EVERYONE), "a promoted player logs in again for it");
        assertFalse(login("Kestrel", EVERYONE).staff());

        Accounts.MapSession player = login("Kestrel", EVERYONE);
        assertEquals(StateOf.INVALID, state(player, STAFF));
        assertNull(accounts.mapResolve(player.token(), STAFF), "a player's session, once the switch is off");
        assertEquals(List.of(mod.id() + " revoked: group changed", joe.id() + " revoked: group changed",
                player.id() + " revoked: staff only"), ends());
    }

    private enum StateOf { VALID, INVALID, GONE }

    private StateOf state(Accounts.MapSession s) {
        return state(s, STAFF);
    }

    private StateOf state(Accounts.MapSession s, Accounts.MapPolicy policy) {
        try {
            return accounts.mapSession(s.id(), policy).valid() ? StateOf.VALID : StateOf.INVALID;
        } catch (Accounts.Refused e) {
            assertEquals(Accounts.Refusal.NOT_FOUND, e.kind());
            return StateOf.GONE;
        }
    }
}
