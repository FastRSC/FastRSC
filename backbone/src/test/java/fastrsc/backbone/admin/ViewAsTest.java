package fastrsc.backbone.admin;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertNotNull;
import static org.junit.jupiter.api.Assertions.assertNull;
import static org.junit.jupiter.api.Assertions.assertThrows;
import static org.junit.jupiter.api.Assertions.assertTrue;

import fastrsc.backbone.Deployment;
import fastrsc.backbone.Fixtures;
import fastrsc.backbone.Pg;
import fastrsc.backbone.bus.Endpoint;
import java.nio.file.Path;
import java.sql.Connection;
import java.sql.ResultSet;
import java.sql.Statement;
import java.time.Duration;
import java.util.ArrayList;
import java.util.List;
import java.util.Objects;
import java.util.concurrent.atomic.AtomicLong;
import org.junit.jupiter.api.AfterEach;
import org.junit.jupiter.api.BeforeEach;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

/**
 * View as (docs/staff-pages.md): a website session of a user an admin starts, a row of its own the admin's for an hour
 * at most, audited at its start and its end; refused below the capability, for a user not below the admin, for the admin
 * themselves and from another View as session; never a step-up for the user's account security; and a test login, which
 * no login may be linked to and which View as alone opens.
 */
class ViewAsTest {

    private static final Accounts.MapPolicy EVERYONE = Accounts.MapPolicy.of(true);
    private static final long HOUR = Duration.ofHours(1).toMillis();

    @TempDir
    Path dir;
    private Deployment deployment;
    private Accounts accounts;
    private Users users;
    private final AtomicLong now = new AtomicLong(AccountsTest.NOW);

    @BeforeEach
    void up() {
        deployment = Fixtures.pg(Pg.fresh(), "view as test", Endpoint.Mode.STEPPED);
        accounts = AccountsTest.accounts(deployment, null, dir, now::get);
        users = accounts.users();
        accounts.create("Kestrel", "hunter22", "0.0.0.0");
        accounts.setGroup("Kestrel", "1", false);
        accounts.create("Wren", "hunter22", "0.0.0.0");
        accounts.setGroup("Wren", "1", false);
        accounts.create("Kite", "hunter22", "0.0.0.0");
        accounts.setGroup("Kite", "3", false);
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

    private long user(String account) {
        return Objects.requireNonNull(users.resolve("account:" + account), account);
    }

    private StaffActor actor(String account) {
        Accounts.MapSession s = SignIns.of(accounts, account, "10.0.0.9", "Mozilla/5.0 test", EVERYONE);
        return accounts.staffActor(s.token(), "10.0.0.9", EVERYONE);
    }

    private Accounts.Refusal refusal(StaffActor a, long user) {
        return assertThrows(Accounts.Refused.class, () -> accounts.viewAs(a, user, "", EVERYONE)).kind();
    }

    @Test
    void an_admin_starts_a_session_of_the_user_for_an_hour_its_start_audited_with_who_as_whom_and_where() throws Exception {
        StaffActor admin = actor("Kestrel");
        long joe = user("Plain Joe");
        Accounts.MapSession s = accounts.viewAs(admin, joe, "Mozilla/5.0 tab", EVERYONE);
        assertEquals(Accounts.VIEW_AS_VIA, s.via());
        assertEquals(joe, s.userId());
        assertEquals(AccountsTest.NOW + HOUR, s.expiresMs());
        assertTrue(s.token().matches("[A-Za-z0-9_-]{43}"));
        Accounts.MapSession resolved = accounts.mapResolve(s.token(), EVERYONE);
        assertNotNull(resolved);
        assertEquals(joe, resolved.userId());
        assertEquals(List.of("Plain Joe"), resolved.characters(), "the user's characters, as their own sign-in has them");
        assertEquals(List.of("null " + admin.userId() + " 10.0.0.9 " + (AccountsTest.NOW + HOUR)),
                query("SELECT login_id, viewed_by, peer, operator_until_ms FROM website_sessions WHERE id = '" + s.id() + "'"));
        String handle = users.user(joe).handle();
        assertEquals(List.of("Kestrel " + admin.userId() + " " + joe + " start " + handle + " " + s.id() + " 10.0.0.9 " + (AccountsTest.NOW + HOUR)),
                query("SELECT issuer, issuer_user_id, user_id, detail->>'event', detail->>'as', detail->>'session', detail->>'peer',"
                        + " detail->>'until_ms' FROM staff_actions WHERE action = 'view_as'"));
        assertTrue(query("SELECT detail::text FROM staff_actions").stream().noneMatch(r -> r.contains(s.token())), "the token is not kept");
        assertTrue(accounts.sessionsOf(joe, EVERYONE).isEmpty(), "the session is staff's, not among the user's");
        assertFalse(accounts.endSessionOf(joe, s.id(), "revoked by its user"), "nor the user's to end");
        assertNotNull(accounts.mapResolve(s.token(), EVERYONE));
    }

    @Test
    void it_lapses_after_its_hour_whatever_its_use_and_its_end_is_the_admins() throws Exception {
        StaffActor admin = actor("Kestrel");
        long joe = user("Plain Joe");
        Accounts.MapSession s = accounts.viewAs(admin, joe, "", EVERYONE);
        now.addAndGet(HOUR - 1);
        assertNotNull(accounts.mapResolve(s.token(), EVERYONE), "used to its last moment");
        now.addAndGet(1);
        assertNull(accounts.mapResolve(s.token(), EVERYONE));
        assertEquals(List.of("Kestrel " + admin.userId() + " " + joe + " " + s.id() + " expired"),
                query("SELECT issuer, issuer_user_id, user_id, detail->>'session', detail->>'reason' FROM staff_actions"
                        + " WHERE action = 'view_as' AND detail->>'event' = 'end'"));
        assertEquals(List.of("0"), query("SELECT count(*) FROM website_sessions WHERE viewed_by IS NOT NULL"));
    }

    @Test
    void its_logout_ends_it_alone_audited() throws Exception {
        StaffActor admin = actor("Kestrel");
        Accounts.MapSession own = SignIns.of(accounts, "Plain Joe", "10.0.0.5", "", EVERYONE);
        Accounts.MapSession s = accounts.viewAs(admin, user("Plain Joe"), "", EVERYONE);
        assertTrue(accounts.mapLogoutByToken(s.token(), "logout"));
        assertNull(accounts.mapResolve(s.token(), EVERYONE));
        assertNotNull(accounts.mapResolve(own.token(), EVERYONE), "the user's own session holds");
        assertEquals(List.of("Kestrel logout"), query("SELECT issuer, detail->>'reason' FROM staff_actions WHERE action = 'view_as'"
                + " AND detail->>'event' = 'end'"));
        assertEquals(List.of("0"), query("SELECT count(*) FROM staff_actions WHERE action = 'map_session' AND detail->>'session' = '"
                + s.id() + "'"));
    }

    @Test
    void refused_below_admin_for_a_user_not_below_the_admin_for_themselves_and_under_view_as() throws Exception {
        StaffActor admin = actor("Kestrel");
        assertEquals(Accounts.Refusal.FORBIDDEN, refusal(actor("Kite"), user("Plain Joe")), "a Moderator may not");
        assertEquals(Accounts.Refusal.FORBIDDEN, refusal(admin, user("Wren")), "an admin is not below an admin");
        assertEquals(Accounts.Refusal.FORBIDDEN, refusal(admin, user("Kestrel")), "nor oneself");
        accounts.create("Boss", "hunter22", "0.0.0.0");
        accounts.setGroup("Boss", "0", true);
        assertEquals(Accounts.Refusal.FORBIDDEN, refusal(admin, user("Boss")));
        Accounts.MapSession asMod = accounts.viewAs(admin, user("Kite"), "", EVERYONE);
        StaffActor underViewAs = accounts.staffActor(asMod.token(), "10.0.0.9", EVERYONE);
        assertEquals(3, underViewAs.group(), "the Moderator's staff pages, as theirs");
        assertEquals(Accounts.VIEW_AS_VIA, underViewAs.provider());
        Accounts.MapSession asAdmin = accounts.viewAs(actor("Boss"), user("Wren"), "", EVERYONE);
        StaffActor admin2 = accounts.staffActor(asAdmin.token(), "10.0.0.9", EVERYONE);
        assertEquals(Accounts.Refusal.FORBIDDEN, refusal(admin2, user("Plain Joe")), "never from a View as session");
        assertEquals(List.of("2"), query("SELECT count(*) FROM staff_actions WHERE action = 'view_as'"), "a refusal starts nothing");
    }

    @Test
    void the_admin_no_longer_holding_the_capability_ends_it() throws Exception {
        Accounts.MapSession s = accounts.viewAs(actor("Kestrel"), user("Plain Joe"), "", EVERYONE);
        accounts.setGroup("Kestrel", "3", false);
        assertNull(accounts.mapResolve(s.token(), EVERYONE));
        assertEquals(List.of("revoked: View as no longer allowed"), query("SELECT detail->>'reason' FROM staff_actions"
                + " WHERE action = 'view_as' AND detail->>'event' = 'end'"));
    }

    @Test
    void under_view_as_no_change_wanting_a_fresh_sign_in_is_made() {
        StaffActor admin = actor("Kestrel");
        Accounts.MapSession s = accounts.viewAs(admin, user("Kite"), "", EVERYONE);
        StaffActor under = accounts.staffActor(s.token(), "10.0.0.9", EVERYONE);
        assertEquals(Accounts.Refusal.STEP_UP, assertThrows(Accounts.Refused.class, () -> Users.steppedUp(under, AccountsTest.NOW)).kind());
    }

    @Test
    void a_test_login_has_no_sign_in_method_takes_none_makes_accounts_and_is_deleted_while_it_owns_none() throws Exception {
        users.setPolicy(null, true, null, null);
        StaffActor admin = SteppedUp.of(actor("Kestrel"));
        String handle = users.createTest(admin, " Tester ");
        long t = Objects.requireNonNull(users.resolve("handle:" + handle));
        Users.User u = users.user(t);
        assertTrue(u.test());
        assertEquals("Tester", u.label());
        assertTrue(u.logins().isEmpty());
        assertEquals(10, u.rank(), "a player's group");
        assertEquals(List.of("user_made Tester true"), query("SELECT action, detail->>'label', detail->>'test' FROM staff_actions"
                + " WHERE user_id = " + t));
        assertEquals(Accounts.Refusal.FORBIDDEN, assertThrows(Accounts.Refused.class,
                () -> users.link(admin, t, "discord", "4242", false)).kind(), "no sign-in method is ever linked");
        assertEquals(Accounts.Refusal.FORBIDDEN, assertThrows(Accounts.Refused.class,
                () -> users.deleteTest(admin, user("Plain Joe"))).kind(), "an ordinary user is not deleted here");
        Accounts.MapSession s = accounts.viewAs(admin, t, "", EVERYONE);
        assertEquals("Tester", s.username());
        users.createAccount(t, "Test Char", "10.0.0.9");
        assertEquals(List.of("Test Char"), Objects.requireNonNull(accounts.mapResolve(s.token(), EVERYONE)).characters());
        assertEquals(Accounts.Refusal.RULES, assertThrows(Accounts.Refused.class, () -> users.deleteTest(admin, t)).kind(),
                "not while it owns an account");
        String other = users.createTest(admin, "Spare");
        long spare = Objects.requireNonNull(users.resolve("handle:" + other));
        users.deleteTest(admin, spare);
        assertNull(users.resolve("handle:" + other));
        assertEquals(List.of("user_deleted " + other), query("SELECT action, detail->>'handle' FROM staff_actions"
                + " WHERE action = 'user_deleted'"));
        assertEquals(Accounts.Refusal.FORBIDDEN, assertThrows(Accounts.Refused.class,
                () -> users.createTest(actor("Kite"), "Nope")).kind(), "below the users capability");
    }
}
