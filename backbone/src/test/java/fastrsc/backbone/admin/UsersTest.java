package fastrsc.backbone.admin;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertNotEquals;
import static org.junit.jupiter.api.Assertions.assertNull;
import static org.junit.jupiter.api.Assertions.assertThrows;
import static org.junit.jupiter.api.Assertions.assertTrue;

import fastrsc.backbone.Deployment;
import fastrsc.backbone.Fixtures;
import fastrsc.backbone.Pg;
import fastrsc.backbone.bus.Endpoint;
import fastrsc.server.login.Passwords;
import fastrsc.server.staff.StaffRules;
import java.nio.file.Path;
import java.sql.Connection;
import java.sql.ResultSet;
import java.sql.Statement;
import java.util.ArrayList;
import java.util.List;
import java.util.Map;
import java.util.concurrent.CountDownLatch;
import java.util.concurrent.ExecutorService;
import java.util.concurrent.Executors;
import java.util.concurrent.Future;
import java.util.concurrent.TimeUnit;
import org.junit.jupiter.api.AfterEach;
import org.junit.jupiter.api.BeforeEach;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

/**
 * Users (docs/2026-11-27-users-and-accounts.md) on a deployment's database: a provider's first sign-in makes the user
 * and later ones find it; a new account's name follows registration's rules, free across the deployment and of every
 * former name; the creation bucket holds against creates at once, refills and outlives a restart, the operator's tools
 * outside it; an admin sets the online limit; the game password is the user's and every account's; a
 * change of any account's rank or ban is the user's, every account's version moved on; and every staff action on a
 * user is a staff row, lookups included, refused below the capability. A user's state is every account of theirs,
 * a deliberate deviation (design §2, D-user-state).
 */
class UsersTest {

    private static final String PASSWORD = "hunter22";

    @TempDir
    Path dir;
    private String url;
    private Deployment deployment;
    private Accounts accounts;
    private Users users;

    @BeforeEach
    void up() {
        url = Pg.fresh();
        deployment = Fixtures.pg(url, "users test", Endpoint.Mode.STEPPED);
        accounts = AccountsTest.accounts(deployment, null, dir, System::currentTimeMillis);
        users = accounts.users();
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

    private Users.SignedIn discord(String subject, String name) {
        return users.signIn(new Users.Proved("discord", subject, name, name + " Display", "abc123"));
    }

    @Test
    void a_first_sign_in_makes_the_user_and_later_ones_find_it_with_the_names_brought_up_to_date() throws Exception {
        Users.SignedIn first = discord("1001", "wren");
        assertTrue(first.made());
        Users.SignedIn again = users.signIn(new Users.Proved("discord", "1001", "wren2", "Wren Two", ""));
        assertFalse(again.made());
        assertEquals(first.user(), again.user());
        assertEquals(first.login(), again.login());
        Users.User u = users.user(first.user());
        assertEquals("wren Display", u.label(), "the label is the first sign-in's display name");
        assertEquals("wren2 Wren Two", u.logins().getFirst().username() + " " + u.logins().getFirst().displayName());
        assertEquals(10, u.rank());
        assertEquals(List.of(""), query("SELECT password FROM users WHERE id = " + first.user()), "no game password");
        assertEquals(new Users.OnlineLimit(Map.of(), 300, null), u.onlineLimit());
        assertEquals(0, u.nextCreateMs(), "a full creation bucket");
        assertNotEquals(first.user(), discord("1002", "kestrel").user(), "another subject is another user");
        assertEquals(List.of("1 user_made"), query("SELECT count(*), min(action) FROM staff_actions WHERE user_id = " + first.user()));
        assertEquals(first.user(), users.signIn(new Users.Proved("discord", "1001", "wren2", "Wren Two", ""), false).user(),
                "a sign-in that may not make a user still finds one");
        assertNull(users.signIn(new Users.Proved("discord", "1003", "new", "New", ""), false), "and makes none");
        assertEquals(List.of("0"), query("SELECT count(*) FROM user_logins WHERE subject = '1003'"));
    }

    @Test
    void first_sign_ins_of_one_subject_at_once_make_one_user() throws Exception {
        ExecutorService pool = Executors.newFixedThreadPool(8);
        try {
            CountDownLatch go = new CountDownLatch(1);
            List<Future<Users.SignedIn>> all = new ArrayList<>();
            for (int i = 0; i < 8; i++) {
                all.add(pool.submit(() -> {
                    go.await();
                    return discord("2001", "racer");
                }));
            }
            go.countDown();
            long user = all.getFirst().get(30, TimeUnit.SECONDS).user();
            for (Future<Users.SignedIn> f : all) {
                assertEquals(user, f.get(30, TimeUnit.SECONDS).user());
            }
        } finally {
            pool.shutdownNow();
        }
        assertEquals(List.of("1"), query("SELECT count(*) FROM users"));
    }

    @Test
    void a_name_is_registrations_and_free_of_every_account_and_former_name() throws Exception {
        long u = discord("3001", "namer").user();
        assertTrue(users.nameCheck("Fresh Name").available());
        assertNull(users.nameCheck("Fresh Name").code());
        assertEquals("length", users.nameCheck("a").code(), "too short, as registration's rule");
        assertEquals("not_allowed", users.nameCheck("Mod Steve").code(), "a staff prefix: the reserved names");
        assertEquals("length", users.nameCheck("a".repeat(13)).code(), "too long");
        assertEquals("characters", users.nameCheck("a_b").code());
        assertEquals("characters", users.nameCheck(" ab").code());
        assertFalse(users.nameCheck("a").available());
        users.createAccount(u, "Taken One", "10.0.0.1");
        Users.NameAnswer taken = users.nameCheck("taken one");
        assertFalse(taken.available(), "taken ignoring case");
        assertEquals("taken one is taken", taken.reason());
        assertEquals("taken", taken.code());
        accounts.rename("Taken One", "Renamed One", false, "", "operator");
        Users.NameAnswer former = users.nameCheck("Taken One");
        assertFalse(former.available(), "a former name is kept for its account, whose login by it still finds it");
        assertEquals("Taken One was another account's name, and is kept for it", former.reason());
        assertEquals("kept", former.code());
        assertEquals(Accounts.Refusal.TAKEN, assertThrows(Accounts.Refused.class, () -> users.createAccount(u, "taken ONE", "")).kind());
        assertEquals(Accounts.Refusal.RULES, assertThrows(Accounts.Refused.class, () -> users.createAccount(u, "Mod Steve", "")).kind());
    }

    @Test
    void creating_an_account_needs_a_login_while_the_policy_says_so() {
        long u = users.create("nobody");
        Accounts.Refused r = assertThrows(Accounts.Refused.class, () -> users.createAccount(u, "Loginless", ""));
        assertEquals(Accounts.Refusal.FORBIDDEN, r.kind());
        users.setPolicy(null, false, null, null);
        assertEquals("Loginless", users.createAccount(u, "Loginless", "").name());
    }

    /**
     * The creation bucket: the policy's burst at once, then one back each refill, kept in the user's row so another
     * process (a restart of the website) finds it as it was; a name refused takes nothing from it; the operator's tools
     * make accounts outside it, and nothing caps how many a user owns.
     */
    @Test
    void the_creation_bucket_bursts_refills_and_outlives_a_restart() throws Exception {
        java.util.concurrent.atomic.AtomicLong now = new java.util.concurrent.atomic.AtomicLong(1_800_000_000_000L);
        Users paced = AccountsTest.accounts(deployment, null, dir, now::get).users();
        long u = paced.signIn(new Users.Proved("discord", "4001", "hoarder", "Hoarder", "")).user();
        users.setPolicy(1, null, 3, 600);
        paced.createAccount(u, "Hoard One", "");
        assertEquals(Accounts.Refusal.TAKEN, assertThrows(Accounts.Refused.class, () -> paced.createAccount(u, "hoard one", "")).kind());
        paced.createAccount(u, "Hoard Two", "");
        paced.createAccount(u, "Hoard Three", "");
        Users.TooSoon empty = assertThrows(Users.TooSoon.class, () -> paced.createAccount(u, "Hoard Four", ""));
        assertEquals(Accounts.Refusal.FORBIDDEN, empty.kind());
        assertEquals(now.get() + 600_000, empty.atMs(), "three at once, then one more after a refill");
        assertEquals(now.get() + 600_000, paced.user(u).nextCreateMs());

        Users restarted = AccountsTest.accounts(deployment, null, dir, now::get).users();
        now.addAndGet(599_999);
        assertThrows(Users.TooSoon.class, () -> restarted.createAccount(u, "Hoard Four", ""), "a restart keeps the bucket");
        now.addAndGet(1);
        assertEquals(0, restarted.user(u).nextCreateMs());
        restarted.createAccount(u, "Hoard Four", "");
        assertEquals(now.get() + 600_000, assertThrows(Users.TooSoon.class, () -> restarted.createAccount(u, "Hoard Five", "")).atMs());

        now.addAndGet(3 * 600_000L);
        for (String name : List.of("Hoard Five", "Hoard Six", "Hoard Seven")) {
            restarted.createAccount(u, name, "");
        }
        assertThrows(Users.TooSoon.class, () -> restarted.createAccount(u, "Hoard Eight", ""), "a long wait refills the burst, no more");
        assertEquals("Hoard Eight", accounts.createFor(u, "Hoard Eight", "", false).username(), "the operator's tools are outside it");
        assertEquals(8, paced.user(u).accounts().size(), "however many it owns, past its online limit of one too");
    }

    @Test
    void an_admin_sets_the_online_limit_and_takes_it_back_to_the_default() {
        long u = discord("4501", "limited").user();
        users.setOnlineLimit(null, u, 3);
        assertEquals(new Users.OnlineLimit(Map.of(), 3, 3), users.user(u).onlineLimit());
        users.setOnlineLimit(null, u, null);
        users.setPolicy(7, null, null, null);
        assertEquals(new Users.OnlineLimit(Map.of(), 7, null), users.user(u).onlineLimit(), "back to the policy's default");
        assertEquals(Accounts.Refusal.RULES, assertThrows(Accounts.Refused.class, () -> users.setOnlineLimit(null, u, -1)).kind());
    }

    @Test
    void creates_at_once_never_take_the_buckets_last_together() throws Exception {
        long u = discord("5001", "racer").user();
        users.setPolicy(null, null, 3, 86_400);
        users.createAccount(u, "Race Zero", "");
        int n = 12;
        ExecutorService pool = Executors.newFixedThreadPool(n);
        List<Future<Boolean>> all = new ArrayList<>();
        try {
            CountDownLatch go = new CountDownLatch(1);
            for (int i = 0; i < n; i++) {
                String name = "Race " + (char) ('A' + i);
                all.add(pool.submit(() -> {
                    go.await();
                    try {
                        users.createAccount(u, name, "");
                        return true;
                    } catch (Accounts.Refused e) {
                        assertEquals(Accounts.Refusal.FORBIDDEN, e.kind(), e.getMessage());
                        return false;
                    }
                }));
            }
            go.countDown();
            int made = 0;
            for (Future<Boolean> f : all) {
                made += f.get(60, TimeUnit.SECONDS) ? 1 : 0;
            }
            assertEquals(2, made, "two of twelve at once empty a bucket of three that one was taken from");
        } finally {
            pool.shutdownNow();
        }
        assertEquals(List.of("3"), query("SELECT count(*) FROM accounts a JOIN users u ON u.id = a.user_id WHERE u.id = " + u));
    }

    @Test
    void the_game_password_is_the_users_and_every_accounts() throws Exception {
        long u = discord("6001", "pair").user();
        users.createAccount(u, "Pair One", "");
        users.createAccount(u, "Pair Two", "");
        assertEquals(Accounts.Refusal.RULES, assertThrows(Accounts.Refused.class, () -> accounts.setPassword("Pair One", "abc")).kind());
        assertEquals(Accounts.Refusal.RULES, assertThrows(Accounts.Refused.class, () -> accounts.setPassword("Pair One", " abcd")).kind());
        List<String> before = query("SELECT version FROM accounts WHERE user_id = " + u + " ORDER BY id");
        accounts.setPassword("Pair Two", PASSWORD);
        String hash = query("SELECT password FROM users WHERE id = " + u).getFirst();
        assertTrue(Passwords.check(PASSWORD, "", hash), "the user's, which either account logs in with");
        List<String> after = query("SELECT version FROM accounts WHERE user_id = " + u + " ORDER BY id");
        for (int i = 0; i < 2; i++) {
            assertEquals(Long.parseLong(before.get(i)) + 1, Long.parseLong(after.get(i)), "an account change of each account");
        }
        assertEquals(List.of("2 operator"), query("SELECT count(*), min(issuer) FROM staff_actions WHERE action = 'password' AND user_id = " + u));
    }

    @Test
    void a_rank_or_a_ban_of_any_account_is_the_users_in_every_account() throws Exception {
        long u = discord("7001", "twin").user();
        users.createAccount(u, "Twin One", "");
        users.createAccount(u, "Twin Two", "");
        List<String> before = query("SELECT version FROM accounts WHERE user_id = " + u + " ORDER BY id");
        accounts.setGroup("Twin One", "Moderator", false);
        assertEquals(3, accounts.lookup("Twin Two").group(), "the other account has the user's rank");
        accounts.ban("Twin Two", 60, "operator");
        assertTrue(accounts.lookup("Twin One").bannedUntil() > 0, "and the user's ban");
        List<String> after = query("SELECT version FROM accounts WHERE user_id = " + u + " ORDER BY id");
        for (int i = 0; i < 2; i++) {
            assertEquals(Long.parseLong(before.get(i)) + 2, Long.parseLong(after.get(i)), "each change moved every account's version on");
        }
        assertEquals(List.of("account_made 2", "setgroup 2", "ban 2"), query("SELECT action, count(*) FROM staff_actions WHERE account_id IN (SELECT id FROM"
                + " accounts WHERE user_id = " + u + ") GROUP BY action ORDER BY min(id)"));
        // A banned user still signs in to the website, a player's session; the game's login is refused (UsersOnRunningWorldsTest).
        Users.SignedIn in = discord("7001", "twin");
        Accounts.MapSession s = accounts.userLogin(in.user(), in.login(), "10.0.0.1", "", Accounts.MapPolicy.of(true));
        assertFalse(s.staff(), "a ban takes every staff capability");
        assertEquals(List.of("Twin One", "Twin Two"), s.characters());
        assertEquals("discord", s.via());
    }

    @Test
    void a_user_made_by_registration_owns_one_account_with_its_password_and_rank() throws Exception {
        accounts.create("Solo", PASSWORD, "10.0.0.9");
        Accounts.Account a = accounts.lookup("Solo");
        Users.User u = users.user(a.userId());
        assertEquals("Solo", u.label());
        assertTrue(Passwords.check(PASSWORD, "", query("SELECT password FROM users WHERE id = " + a.userId()).getFirst()));
        assertEquals(List.of("Solo"), u.accounts().stream().map(Users.OwnedAccount::name).toList());
        accounts.setPassword("Solo", "newpass1");
        assertTrue(Passwords.check("newpass1", "", query("SELECT password FROM users WHERE id = " + a.userId()).getFirst()));
    }

    @Test
    void staff_find_and_change_users_each_a_staff_row_and_below_the_capability_nothing() throws Exception {
        accounts.create("Boss", PASSWORD, "0.0.0.0");
        accounts.setGroup("Boss", "Admin", false);
        accounts.create("Kestrel", PASSWORD, "0.0.0.0");
        accounts.setGroup("Kestrel", "Moderator", false);
        StaffActor admin = accounts.staffActor(SignIns.of(accounts, "Boss", "10.0.0.2", "", Accounts.MapPolicy.of(true)).token(),
                "10.0.0.2", Accounts.MapPolicy.of(true));
        StaffActor mod = accounts.staffActor(SignIns.of(accounts, "Kestrel", "10.0.0.3", "", Accounts.MapPolicy.of(true)).token(),
                "10.0.0.3", Accounts.MapPolicy.of(true));
        long u = discord("8001", "lost").user();
        users.createAccount(u, "Lost Soul", "");

        assertEquals(Accounts.Refusal.FORBIDDEN, assertThrows(Accounts.Refused.class, () -> users.find(mod, Users.By.SUBJECT, "8001")).kind());
        assertEquals(Accounts.Refusal.FORBIDDEN, assertThrows(Accounts.Refused.class, () -> users.look(mod, u)).kind());
        assertEquals(Accounts.Refusal.FORBIDDEN, assertThrows(Accounts.Refused.class, () -> users.unlink(mod, u, "discord")).kind());
        String known = users.user(u).handle();
        for (String h : List.of(known, "zzzzzzzz")) {
            Accounts.Refused r = assertThrows(Accounts.Refused.class, () -> users.userOf(mod, StaffRules.Capability.USERS, "user", h));
            assertEquals(Accounts.Refusal.FORBIDDEN + " " + "Kestrel's group (3) may not users", r.kind() + " " + r.getMessage(),
                    "refused before the handle is looked up, alike for one that names a user and one that does not");
        }
        assertEquals(List.of("0"), query("SELECT count(*) FROM staff_actions WHERE issuer = 'Kestrel' AND action LIKE 'user%'"));

        assertEquals(List.of(u), users.find(admin, Users.By.SUBJECT, "8001").stream().map(Users.Found::id).toList());
        assertEquals(List.of(u), users.find(admin, Users.By.ACCOUNT, "lost soul").stream().map(Users.Found::id).toList());
        assertEquals(List.of(u), users.find(admin, Users.By.LOGIN, "LOS").stream().map(Users.Found::id).toList());
        String handle = users.user(u).handle();
        assertTrue(handle.matches("[0-9a-hjkmnp-tv-z]{8}"), handle);
        assertEquals(List.of(handle), users.find(admin, Users.By.HANDLE, handle).stream().map(Users.Found::handle).toList());
        assertEquals(u, users.userOf(admin, StaffRules.Capability.USERS, "user", handle));
        assertEquals(Accounts.Refusal.NOT_FOUND,
                assertThrows(Accounts.Refused.class, () -> users.userOf(admin, StaffRules.Capability.USERS, "user", "zzzzzzzz")).kind());
        assertEquals(List.of("{\"read\": \"user\", \"error\": \"not_found\", \"by_handle\": \"zzzzzzzz\"}"),
                query("SELECT detail - 'session' - 'peer' FROM staff_actions WHERE issuer = 'Boss' AND detail ->> 'by_handle' IS NOT NULL"),
                "an unknown handle asked by staff who may ask is a staff row");
        assertEquals("lost Display", users.look(admin, u).label());
        StaffActor stale = new StaffActor(admin.userId(), admin.name(), admin.group(), admin.session(), admin.peer(), "discord",
                admin.signedInMs() - Users.STEP_UP_MS - 1);
        for (org.junit.jupiter.api.function.Executable e : List.<org.junit.jupiter.api.function.Executable>of(
                () -> users.link(stale, u, "discord", "8003", false), () -> users.unlink(stale, u, "discord"))) {
            assertEquals(Accounts.Refusal.STEP_UP, assertThrows(Accounts.Refused.class, e).kind(), "a sign-in not fresh");
        }
        // The recovery: the person's lost Discord unlinked, their new one linked.
        users.unlink(admin, u, "discord");
        assertNull(users.resolve("discord:8001"));
        users.link(admin, u, "discord", "8002", false);
        users.setOnlineLimit(admin, u, 5);
        assertEquals(u, users.signIn(new Users.Proved("discord", "8002", "found", "Found", "")).user(), "the new login signs in as them");
        long adminUser = admin.userId();
        assertEquals(List.of("user_lookup " + adminUser, "user_lookup " + adminUser, "user_lookup " + adminUser, "user_lookup " + adminUser,
                "user_lookup " + adminUser, "user_lookup " + adminUser,
                "user_login_unlinked " + adminUser, "user_login_linked " + adminUser, "user_online_limit " + adminUser),
                query("SELECT action, issuer_user_id FROM staff_actions WHERE issuer = 'Boss' AND action LIKE 'user%' ORDER BY id"));
    }

    @Test
    void an_admin_never_takes_a_user_as_senior_as_themself_and_the_tools_name_users_unambiguously() throws Exception {
        accounts.create("Boss", PASSWORD, "0.0.0.0");
        accounts.setGroup("Boss", "Admin", false);
        accounts.create("Peer", PASSWORD, "0.0.0.0");
        accounts.setGroup("Peer", "Admin", false);
        accounts.create("Top", PASSWORD, "0.0.0.0");
        accounts.setGroup("Top", "Owner", true);
        accounts.create("Mid", PASSWORD, "0.0.0.0");
        accounts.setGroup("Mid", "Moderator", false);
        StaffActor admin = accounts.staffActor(SignIns.of(accounts, "Boss", "10.0.0.2", "", Accounts.MapPolicy.of(true)).token(),
                "10.0.0.2", Accounts.MapPolicy.of(true));
        for (String senior : List.of("Top", "Peer")) {
            long u = accounts.lookup(senior).userId();
            users.link(null, u, "discord", "sub-" + senior, false);
            for (org.junit.jupiter.api.function.Executable e : List.<org.junit.jupiter.api.function.Executable>of(
                    () -> users.unlink(admin, u, "discord"),
                    () -> users.link(admin, u, "github", "mine", false))) {
                assertEquals(Accounts.Refusal.FORBIDDEN, assertThrows(Accounts.Refused.class, e).kind(), senior);
            }
            SignIns.of(accounts, senior, "10.0.0.1", "", Accounts.MapPolicy.of(true));
        }
        long mid = accounts.lookup("Mid").userId();

        long wolf = discord("8101", "wolf").user();
        users.createAccount(wolf, "Lone Wolf", "");
        long label = users.create("Lone Wolf");
        assertEquals(Accounts.Refusal.RULES, assertThrows(Accounts.Refused.class, () -> users.resolve("Lone Wolf")).kind(),
                "an account's name and another user's label");
        assertEquals(wolf, users.resolve("account:lone wolf"));
        assertEquals(label, users.resolve("label:Lone Wolf"));
        users.create("Mid");
        assertEquals(Accounts.Refusal.RULES, assertThrows(Accounts.Refused.class, () -> users.resolve("label:Mid")).kind(),
                "a registration's user is labelled by its account: a second Mid label is two");
        assertEquals(mid, users.resolve("#" + mid));
        assertEquals(accounts.lookup("Top").userId(), users.resolve("discord:sub-Top"));
        assertNull(users.resolve("nobody here"));
    }

    @Test
    void a_subject_another_user_holds_is_linked_only_from_an_empty_user_and_never_taken_from_one_owning_accounts() throws Exception {
        long owner = discord("9001", "owner").user();
        users.createAccount(owner, "Owned Acc", "");
        long other = users.create("support case");
        Accounts.Refused r = assertThrows(Accounts.Refused.class, () -> users.link(null, other, "discord", "9001", false));
        assertEquals(Accounts.Refusal.TAKEN, r.kind());
        r = assertThrows(Accounts.Refused.class, () -> users.link(null, other, "discord", "9001", true));
        assertEquals(Accounts.Refusal.TAKEN, r.kind(), "the owner of an account keeps its login, even with move");
        assertEquals(owner, users.signIn(new Users.Proved("discord", "9001", "owner", "", "")).user());

        // A person whose new Discord made an empty user by signing in first: the admin moves that login to their user.
        long stray = discord("9002", "newme").user();
        Accounts.MapSession straySession = accounts.userLogin(stray, discord("9002", "newme").login(), "10.0.0.5", "",
                Accounts.MapPolicy.of(true));
        long person = users.create("person");
        users.link(null, person, "discord", "9002", true);
        assertEquals(person, discord("9002", "newme").user());
        assertEquals(List.of("0"), query("SELECT count(*) FROM users WHERE id = " + stray), "the empty user is gone");
        assertNull(accounts.mapResolve(straySession.token(), Accounts.MapPolicy.of(true)), "and its session with it");
        r = assertThrows(Accounts.Refused.class, () -> users.link(null, person, "discord", "9003", false));
        assertEquals(Accounts.Refusal.TAKEN, r.kind(), "one login of a provider a user");
    }

    @Test
    void an_unlinked_login_ends_the_sessions_it_started_and_a_game_password_change_none() throws Exception {
        Users.SignedIn in = discord("9101", "sess");
        users.createAccount(in.user(), "Sess One", "");
        Accounts.MapPolicy policy = Accounts.MapPolicy.of(true);
        Accounts.MapSession viaDiscord = accounts.userLogin(in.user(), in.login(), "10.0.0.1", "", policy);
        assertEquals("discord", viaDiscord.via());
        accounts.setPassword("Sess One", PASSWORD);
        assertEquals(in.user(), accounts.mapResolve(viaDiscord.token(), policy).userId(), "a game password change leaves it");
        users.unlink(null, in.user(), "discord");
        assertNull(accounts.mapResolve(viaDiscord.token(), policy));
        assertEquals(List.of("revoked: login unlinked"), query("SELECT detail ->> 'reason' FROM staff_actions WHERE action = 'map_session'"
                + " AND detail ->> 'session' = '" + viaDiscord.id() + "' AND detail ->> 'event' = 'end'"));
    }

    @Test
    void the_operator_gives_an_account_to_another_user_which_takes_its_password_and_rank() throws Exception {
        accounts.create("Bot001", PASSWORD, "0.0.0.0");
        accounts.create("Bot000", "botpass1", "0.0.0.0");
        long bots = accounts.lookup("Bot000").userId();
        users.give("Bot001", bots);
        Accounts.Account a = accounts.lookup("Bot001");
        assertEquals(bots, a.userId());
        String hash = query("SELECT u.password FROM accounts a JOIN users u ON u.id = a.user_id WHERE a.username = 'Bot001'").getFirst();
        assertFalse(Passwords.check(PASSWORD, "", hash), "its own password no longer");
        assertTrue(Passwords.check("botpass1", "", hash), "the user's");
        assertEquals(List.of("1"), query("SELECT count(*) FROM staff_actions WHERE action = 'user_account_moved' AND account_id = " + a.id()));
        int was = users.setRank(bots, "Moderator", false);
        assertEquals(10, was);
        assertEquals(3, accounts.lookup("Bot001").group());
        assertThrows(Accounts.Refused.class, () -> users.setRank(bots, "Owner", false));
        users.setRank(bots, "Owner", true);
        assertEquals(0, accounts.lookup("Bot001").group());
    }

    @Test
    void a_user_who_signs_in_keeps_their_last_account() throws Exception {
        accounts.create("Keeper", PASSWORD, "0.0.0.0");
        long keeper = accounts.lookup("Keeper").userId();
        users.link(null, keeper, "discord", "sub-keeper", false);
        long other = users.create("other");
        Accounts.Refused last = assertThrows(Accounts.Refused.class, () -> users.give("Keeper", other));
        assertEquals(Accounts.Refusal.RULES, last.kind());
        assertEquals(keeper, accounts.lookup("Keeper").userId(), "refused whole: the account stays");
        accounts.create("Spare", PASSWORD, "0.0.0.0");
        users.give("Spare", keeper);
        users.give("Keeper", other);
        assertEquals(other, accounts.lookup("Keeper").userId(), "one left: the other may go");
        assertTrue(users.hasAccount(keeper));
    }

    /**
     * The operator moves a signed-in user's last account to another user with {@code --last}, then deletes the user it
     * left: refused while they own an account, and for the last Owner; their login, website session and session token go
     * with them, and the staff rows naming them stay, the staff pages showing them as deleted.
     */
    @Test
    void the_operator_moves_a_last_account_and_deletes_the_user_it_left() throws Exception {
        accounts.create("Beep Bop", PASSWORD, "0.0.0.0");
        Users.SignedIn old = discord("sub-old", "old");
        users.give("Beep Bop", old.user());
        long me = discord("sub-me", "me").user();
        assertEquals(Accounts.Refusal.RULES, assertThrows(Accounts.Refused.class, () -> users.give("Beep Bop", me)).kind(),
                "without --last a user who signs in keeps their last account");
        Accounts.Refused owns = assertThrows(Accounts.Refused.class, () -> users.delete(old.user()));
        assertEquals(Accounts.Refusal.RULES, owns.kind());
        assertTrue(owns.getMessage().contains("owns 1 account"), owns.getMessage());

        users.give("Beep Bop", me, true);
        assertEquals(me, accounts.lookup("Beep Bop").userId());
        assertFalse(users.hasAccount(old.user()));
        accounts.userLogin(old.user(), old.login(), "10.0.0.1", "", Accounts.MapPolicy.of(true));
        query("INSERT INTO session_tokens (token_hash, kind, user_id, created_ms, expires_ms, idle_ms) VALUES (decode(repeat('01', 32), 'hex'),"
                + " 'launcher', " + old.user() + ", 0, 9000000000000, 600000) RETURNING user_id");
        String handle = query("SELECT handle FROM users WHERE id = " + old.user()).getFirst();

        users.delete(old.user());
        for (String table : List.of("users WHERE id", "user_logins WHERE user_id", "website_sessions WHERE user_id",
                "session_tokens WHERE user_id")) {
            assertEquals(List.of("0"), query("SELECT count(*) FROM " + table + " = " + old.user()), table);
        }
        assertEquals(List.of("user_deleted", "user_made"), query("SELECT DISTINCT action FROM staff_actions WHERE user_id = "
                + old.user() + " AND action IN ('user_made', 'user_deleted') ORDER BY action"), "the rows naming them stay");
        assertNull(users.resolve("handle:" + handle));

        accounts.create("Boss", PASSWORD, "0.0.0.0");
        accounts.setGroup("Boss", "Admin", false);
        StaffActor admin = accounts.staffActor(SignIns.of(accounts, "Boss", "10.0.0.2", "", Accounts.MapPolicy.of(true)).token(),
                "10.0.0.2", Accounts.MapPolicy.of(true));
        StaffReads.StaffRow deleted = accounts.staffReads().actions(admin, null, null, java.util.List.of("user_deleted"), false, null, null, null, null, null, 10).rows()
                .getFirst();
        assertEquals(StaffReads.DELETED, deleted.user());
        assertEquals("operator", deleted.issuer());
        assertEquals(handle, deleted.detail().get("handle"));
        assertEquals(StaffReads.DELETED, accounts.staffReads().actions(admin, null, null, java.util.List.of("user_made"), false, null, null, null, null, null, 50).rows()
                .stream().filter(r -> Long.valueOf(old.user()).equals(r.userId())).findFirst().orElseThrow().user());
    }

    @Test
    void the_last_owner_is_never_deleted() throws Exception {
        long first = discord("sub-o1", "first").user();
        users.setRank(first, "Owner", true);
        Accounts.Refused last = assertThrows(Accounts.Refused.class, () -> users.delete(first));
        assertEquals(Accounts.Refusal.RULES, last.kind());
        assertTrue(last.getMessage().contains("last Owner"), last.getMessage());
        long second = discord("sub-o2", "second").user();
        users.setRank(second, "Owner", true);
        users.delete(first);
        assertNull(users.resolve("#" + first));
        assertThrows(Accounts.Refused.class, () -> users.delete(second), "the Owner left");
        assertEquals(Accounts.Refusal.NOT_FOUND, assertThrows(Accounts.Refused.class, () -> users.delete(first)).kind());
    }
}
