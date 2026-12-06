package fastrsc.backbone.admin;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertNull;
import static org.junit.jupiter.api.Assertions.assertThrows;

import fastrsc.backbone.Deployment;
import fastrsc.backbone.Fixtures;
import fastrsc.backbone.Pg;
import fastrsc.backbone.WorldNode;
import fastrsc.backbone.bus.Endpoint;
import fastrsc.backbone.social.Wire;
import fastrsc.backbone.store.PgCharacterStore;
import fastrsc.server.persist.CharacterRow;
import fastrsc.server.social.StaffOrder;
import fastrsc.server.staff.StaffRules;
import java.nio.file.Path;
import java.sql.Connection;
import java.sql.ResultSet;
import java.sql.Statement;
import java.util.ArrayList;
import java.util.List;
import org.junit.jupiter.api.AfterEach;
import org.junit.jupiter.api.BeforeEach;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.function.Executable;
import org.junit.jupiter.api.io.TempDir;

/**
 * A user banned or muted on the website ({@link Users#ban}, {@link Users#mute}): {@code ::ban}'s and {@code ::mute}'s rules,
 * values and lines, the user's every character online kicked or told where it plays, each change's staff rows by the
 * staff member's user.
 */
class UserSanctionsTest {

    private static final long NOW = AccountsTest.NOW;

    @TempDir
    Path dir;
    private String url;
    private Deployment deployment;
    private Accounts accounts;
    private Users users;
    private final List<AutoCloseable> open = new ArrayList<>();
    /** The world the last {@link #online} logged in on, and its store. */
    private WorldNode node;
    private PgCharacterStore store;

    @BeforeEach
    void up() throws Exception {
        url = Pg.fresh();
        deployment = Fixtures.pg(url, "user sanctions test", Endpoint.Mode.STEPPED);
        accounts = AccountsTest.accounts(deployment, null, dir);
        users = accounts.users();
        accounts.create("Bob", "hunter22", "0.0.0.0");
    }

    @AfterEach
    void down() throws Exception {
        for (AutoCloseable c : open.reversed()) {
            c.close();
        }
        deployment.close();
    }

    private StaffActor staff(String name, int group) {
        accounts.create(name, "hunter22", "0.0.0.0");
        accounts.setGroup(name, Integer.toString(group), group == StaffRules.OWNER);
        return new StaffActor(userOf(name), name, group, "s-" + name, "10.0.0.1", "discord", NOW);
    }

    private long userOf(String account) {
        return Pg.one(url, "SELECT user_id FROM accounts WHERE username = '" + account + "'");
    }

    /** The handle of user {@code user}. */
    private String handle(long user) {
        return Pg.text(url, "SELECT handle FROM users WHERE id = " + user);
    }

    /** {@code name} logged in on world {@code world}: its session's epoch. */
    private long online(int world, String name) {
        WorldNode node = deployment.register(world, "World " + world, Fixtures.RADIUM, false);
        PgCharacterStore s = new PgCharacterStore(node, Fixtures.defaults(), 1);
        CharacterRow row = s.claim(s.load(name).join().orElseThrow()).join().orElseThrow();
        open.add(node);
        open.add(s);
        open.add(() -> s.release(row.id()).join());
        store = s;
        this.node = node;
        return Pg.one(url, "SELECT s.epoch FROM game_sessions s JOIN accounts a ON a.id = s.account_id WHERE a.username = '" + name + "'");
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

    /** The account changes the bus holds: the account, its ban, the kick's world and epoch, and the lines its player is told. */
    private List<String> changes() throws Exception {
        List<String> out = new ArrayList<>();
        try (Connection c = deployment.db().connection(); Statement s = c.createStatement();
                ResultSet rs = s.executeQuery("SELECT body FROM bus_messages WHERE kind = " + Wire.STAFF + " ORDER BY id")) {
            while (rs.next()) {
                if (Wire.staff(rs.getBytes(1)).order() instanceof StaffOrder.AccountChanged a) {
                    out.add(a.state().username() + " ban " + a.state().banned() + " kick " + (a.kick() ? a.heldWorld() + "@" + a.heldEpoch() : "0@0")
                            + " to " + a.heldWorld() + " " + a.lines());
                }
            }
            c.commit();
        }
        return out;
    }

    /** {@code line} told to the other characters of {@code account}'s user, the bus flushed. */
    private void tell(String account, String line) {
        store.tellOtherCharacters(account, List.of(line)).join();
        node.endpoint().flush().join();
    }

    /** The lines the bus holds for players by name ({@code StaffOrder.Told}): the player and its lines. */
    private List<String> told() throws Exception {
        List<String> out = new ArrayList<>();
        try (Connection c = deployment.db().connection(); Statement s = c.createStatement();
                ResultSet rs = s.executeQuery("SELECT body FROM bus_messages WHERE kind = " + Wire.STAFF + " ORDER BY id")) {
            while (rs.next()) {
                if (Wire.staff(rs.getBytes(1)).order() instanceof StaffOrder.Told t) {
                    out.add(t.username() + " " + t.lines());
                }
            }
            c.commit();
        }
        return out;
    }

    /**
     * A mute's lines reach the user's other characters online, the account named aside, wherever they play: the mute is
     * the user's, a deliberate deviation (design §2, D-user-state).
     */
    @Test
    void a_mutes_lines_reach_the_users_other_characters_online() throws Exception {
        long bob = userOf("Bob");
        for (String alt : List.of("Bobby", "Bobbie")) {
            accounts.create(alt, "hunter22", "0.0.0.0");
            users.give(alt, bob);
        }
        accounts.create("Carl", "hunter22", "0.0.0.0");
        online(1, "Bob");
        online(2, "Bobby");
        online(3, "Carl");
        tell("Bob", "muted");
        assertEquals(List.of("Bobby [muted]"), told(), "Bobbie is offline, and Carl another user's");
        tell("Bobbie", "lifted");
        assertEquals(List.of("Bobby [muted]", "Bob [lifted]", "Bobby [lifted]"), told());
        tell("Carl", "alone");
        assertEquals(3, told().size(), "a user of one account has no other character");
    }

    /**
     * An account given to a user brings its sanctions: the user keeps the stricter of each,
     * a deliberate deviation (design §2, D-user-state),
     * every account of theirs changed and one online kicked by a ban that holds anew; a sanction past or milder changes
     * nothing.
     */
    @Test
    void an_account_given_to_a_user_brings_the_stricter_sanctions() throws Exception {
        StaffActor mod = staff("Kestrel", StaffRules.MOD);
        long bob = userOf("Bob");
        accounts.mute("Bob", 30, false);
        accounts.create("Rex", "hunter22", "0.0.0.0");
        long e2 = online(2, "Rex");
        users.mute(mod, userOf("Rex"), 10, true, true, "", false);
        accounts.ban("Rex", -1, "test");
        long e1 = online(1, "Bob");
        int before = changes().size();

        users.give("Rex", bob);
        assertEquals(List.of("-1"), query("SELECT banned_until_ms FROM users WHERE id = " + bob), "for good outlasts any end");
        assertEquals(String.valueOf(NOW + 30 * 60_000L), key("Bob", "mute_expires").split(" ")[0], "Bob's longer mute kept");
        assertEquals(String.valueOf(NOW + 30 * 60_000L), key("Bob", "global_mute").split(" ")[0]);
        assertEquals("true", key("Bob", "shadow_mute").split(" ")[0]);
        assertEquals(List.of("Bob ban -1 kick 1@" + e1 + " to 1 []", "Rex ban -1 kick 2@" + e2 + " to 2 []"),
                changes().subList(before, before + 2), "Bob's online character kicked by the ban Rex brought");
        assertEquals(List.of("1"), query("SELECT count(*) FROM staff_actions WHERE action = 'user_sanctions_merged'"));

        accounts.create("Wolf", "hunter22", "0.0.0.0");
        accounts.mute("Wolf", 5, false);
        users.give("Wolf", bob);
        assertEquals(List.of("1"), query("SELECT count(*) FROM staff_actions WHERE action = 'user_sanctions_merged'"),
                "a milder mute changes nothing");
        assertEquals(String.valueOf(NOW + 30 * 60_000L), key("Bob", "mute_expires").split(" ")[0]);

        accounts.create("Ann", "hunter22", "0.0.0.0");
        accounts.create("Fox", "hunter22", "0.0.0.0");
        online(3, "Fox");
        users.mute(mod, userOf("Fox"), 10, false, true, "", false);
        accounts.mute("Fox", 0, false);
        assertEquals("true", key("Fox", "shadow_mute").split(" ")[0], "the shadow key outlives the mute's lift");
        users.give("Fox", userOf("Ann"));
        assertEquals("none", key("Ann", "shadow_mute"), "a shadow mute with no mute in force stays behind");
    }

    /**
     * A related lift below Moderator passes over a user whose mute they could not give, as {@code ::unmute} is refused
     * it, a deliberate deviation (design §2, D-sanction-reach); a confirmation acts only on the users its preview
     * named, reporting those related no longer and those related since, neither changed.
     */
    @Test
    void a_related_lift_passes_over_a_longer_mute_and_a_confirmation_keeps_to_its_preview() throws Exception {
        StaffActor mod = staff("Kestrel", StaffRules.MOD);
        StaffActor pmod = staff("Wren", StaffRules.PLAYER_MOD);
        for (String n : List.of("Rex", "Owl", "Fox")) {
            accounts.create(n, "hunter22", "0.0.0.0");
        }
        online(1, "Rex");
        ips("Bob", "10.0.0.5", "10.0.0.5");
        ips("Rex", "10.0.0.5", "10.0.0.5");
        ips("Owl", "10.0.0.5", "10.0.0.5");
        ips("Fox", "10.8.8.8", "10.8.8.8");
        long bob = userOf("Bob");
        users.mute(mod, userOf("Rex"), -1, false, false, "", false);
        users.mute(mod, userOf("Owl"), 30, false, false, "", false);
        Users.Related lift = muteRelated(pmod, bob, 0, "");
        assertEquals(List.of(List.of("Owl"), List.of("Bob"), List.of(), List.of("Rex")), lists(lift),
                "the mute for good passed over, the one of 30 minutes lifted");
        assertEquals("-1", key("Rex", "mute_expires").split(" ")[0]);

        Users.Related preview = users.muteRelated(mod, bob, 60, false, "", true, true, null);
        assertEquals(List.of("Bob", "Owl"), preview.affected());
        ips("Owl", "10.7.7.7", "10.7.7.7");
        ips("Fox", "10.0.0.5", "10.0.0.5");
        Users.Related confirmed = users.muteRelated(mod, bob, 60, false, "", true, false, java.util.Set.copyOf(preview.users()));
        assertEquals(List.of("Bob"), confirmed.affected());
        assertEquals(List.of(handle(userOf("Owl"))), confirmed.gone(), "named by handle alone, not by label");
        assertEquals(List.of("Fox"), confirmed.unpreviewed());
        assertEquals("none", key("Fox", "mute_expires"), "a user the preview did not name is left alone");
        assertEquals(String.valueOf(NOW + 60 * 60_000L), key("Bob", "mute_expires").split(" ")[0]);

        long stranger = userOf("Fox");
        ips("Fox", "10.9.9.9", "10.9.9.9");
        Users.Related crafted = users.muteRelated(mod, bob, 60, false, "", true, false, List.of(handle(bob), handle(stranger), "nobody00"));
        assertEquals(List.of(handle(stranger), "nobody00").stream().sorted().toList(), crafted.gone(),
                "a handle never related, or of no user, is answered as it was sent, its label unread");

        List<String> many = new java.util.ArrayList<>();
        for (long i = 0; i <= Users.MAX_CONFIRMED; i++) {
            many.add("h" + i);
        }
        assertEquals("users is at most 1000 handles",
                refused(Accounts.Refusal.RULES, () -> users.muteRelated(mod, bob, 60, false, "", true, false, many)));
    }

    /**
     * A ban of an account that has no session row yet makes one before it reads the sessions: a first login's claim,
     * which makes the row too, waits on the ban's and reads the account after the ban, instead of reading it before and
     * being held where the ban saw nothing to kick.
     */
    @Test
    void a_first_login_waits_on_a_ban_being_written() throws Exception {
        StaffActor mod = staff("Kestrel", StaffRules.MOD);
        long bob = userOf("Bob");
        long account = Pg.one(url, "SELECT id FROM accounts WHERE username = 'Bob'");
        // A login's read on a realm's world makes Bob his character there, which a session is of.
        fastrsc.backbone.WorldNode node = deployment.register(1, "One", Fixtures.RADIUM, false);
        open.add(node);
        fastrsc.backbone.store.PgCharacterStore store = new fastrsc.backbone.store.PgCharacterStore(node, Fixtures.defaults(), 1);
        open.add(store);
        store.load("Bob").join().orElseThrow();
        assertEquals(1L, Pg.one(url, "SELECT count(*) FROM characters WHERE account_id = " + account));
        Pg.exec(url, "DELETE FROM game_sessions WHERE account_id = " + account);
        java.util.Properties pg = new java.util.Properties();
        pg.setProperty("user", "postgres");
        try (Connection hold = new org.postgresql.Driver().connect(url, pg); Connection claim = new org.postgresql.Driver().connect(url, pg)) {
            hold.setAutoCommit(false);
            try (Statement st = hold.createStatement()) {
                st.execute("SELECT 1 FROM users WHERE id = " + bob + " FOR UPDATE");
            }
            java.util.concurrent.CompletableFuture<Users.Sanctioned> ban = java.util.concurrent.CompletableFuture.supplyAsync(
                    () -> users.ban(mod, bob, 60, ""));
            long deadline = System.nanoTime() + 15_000_000_000L;
            while (Pg.one(url, "SELECT count(*) FROM pg_locks WHERE NOT granted") == 0) {
                if (ban.isDone()) {
                    ban.join();
                }
                assertEquals(true, System.nanoTime() < deadline, "the ban waits on the user's row");
                Thread.sleep(20);
            }
            try (Statement st = claim.createStatement()) {
                st.execute("SET statement_timeout = 500");
                java.sql.SQLException waited = assertThrows(java.sql.SQLException.class,
                        () -> st.executeUpdate("INSERT INTO game_sessions (account_id, realm) SELECT account_id, realm FROM characters WHERE account_id = " + account
                                + " ON CONFLICT DO NOTHING"));
                assertEquals("57014", waited.getSQLState(), "the claim's insert waits on the ban's row");
            }
            hold.commit();
            assertEquals(NOW + 3_600_000L, ban.join().until());
            try (Statement st = claim.createStatement()) {
                assertEquals(0, st.executeUpdate("INSERT INTO game_sessions (account_id, realm) SELECT account_id, realm FROM characters WHERE account_id = " + account
                                + " ON CONFLICT DO NOTHING"));
            }
        }
    }

    /**
     * The user's mute named as upstream's cache key {@code key}: its value and the type upstream's cache holds it as (3 a
     * Long, 2 a Boolean), or none.
     */
    private String key(String account, String key) throws Exception {
        String column = switch (key) {
            case "mute_expires" -> "u.mute_until_ms";
            case "global_mute" -> "u.global_mute_until_ms";
            case "shadow_mute" -> "u.shadow_mute";
            default -> throw new IllegalArgumentException(key);
        };
        List<String> v = query("SELECT " + column + ", " + (key.equals("shadow_mute") ? 2 : 3) + " FROM accounts a JOIN users u"
                + " ON u.id = a.user_id WHERE " + column + " IS NOT NULL AND a.username = '" + account + "'");
        return v.isEmpty() ? "none" : v.getFirst();
    }

    private static String refused(Accounts.Refusal kind, Executable e) {
        Accounts.Refused r = assertThrows(Accounts.Refused.class, e);
        assertEquals(kind, r.kind(), r.getMessage());
        return r.getMessage();
    }

    /**
     * A ban by a Moderator: the user's end, every character of theirs online kicked where it plays (a user of two accounts
     * here, a deliberate deviation (design §2, D-user-state)), a staff row each by the Moderator's user about the user; a
     * lift kicks no one.
     */
    @Test
    void a_ban_kicks_every_character_online_and_a_lift_none() throws Exception {
        StaffActor mod = staff("Kestrel", StaffRules.MOD);
        accounts.create("Bobby", "hunter22", "0.0.0.0");
        long bob = userOf("Bob");
        users.give("Bobby", bob);
        long e1 = online(1, "Bob");
        long e2 = online(2, "Bobby");
        int before = changes().size();

        assertEquals(new Users.Sanctioned(bob, "Bob", NOW + 3_600_000L, 2), users.ban(mod, bob, 60, "spam"));
        assertEquals(List.of(String.valueOf(NOW + 3_600_000L)), query("SELECT banned_until_ms FROM users WHERE id = " + bob));
        assertEquals(List.of("Bob ban " + (NOW + 3_600_000L) + " kick 1@" + e1 + " to 1 []", "Bobby ban " + (NOW + 3_600_000L) + " kick 2@" + e2
                + " to 2 []"), changes().subList(before, before + 2));
        assertEquals(List.of("ban Kestrel " + mod.userId() + " " + bob + " 60 spam s-Kestrel", "ban Kestrel " + mod.userId() + " " + bob
                + " 60 spam s-Kestrel"), query("SELECT action, issuer, issuer_user_id, user_id, detail ->> 'minutes', detail ->> 'reason',"
                        + " detail ->> 'session' FROM staff_actions WHERE action = 'ban' ORDER BY id"));

        assertEquals(new Users.Sanctioned(bob, "Bob", 0, 2), users.ban(mod, bob, 0, ""));
        assertEquals(List.of("0"), query("SELECT banned_until_ms FROM users WHERE id = " + bob));
        assertEquals(List.of("Bob ban 0 kick 0@0 to 0 []", "Bobby ban 0 kick 0@0 to 0 []"), changes().subList(before + 2, before + 4));
        assertEquals(List.of("2"), query("SELECT count(*) FROM staff_actions WHERE action = 'unban' AND issuer_user_id = " + mod.userId()));

        assertEquals("a permanent ban needs a reason", refused(Accounts.Refusal.RULES, () -> users.ban(mod, bob, -1, " ")));
        assertEquals(new Users.Sanctioned(bob, "Bob", -1, 2), users.ban(mod, bob, -1, "botting"));
    }

    /**
     * A kick by a Moderator: every character of the user's online kicked where it plays, each unregistered again a second
     * later as {@code ::kick}'s is (Moderator.java:1057-1068); no rank test, as {@code ::kick} has none; a staff row each.
     * Below Moderator, refused.
     */
    @Test
    void a_kick_kicks_every_character_of_the_user_online() throws Exception {
        StaffActor mod = staff("Kestrel", StaffRules.MOD);
        StaffActor pmod = staff("Wren", StaffRules.PLAYER_MOD);
        accounts.create("Bobby", "hunter22", "0.0.0.0");
        long bob = userOf("Bob");
        users.give("Bobby", bob);
        accounts.setGroup("Bob", Integer.toString(StaffRules.ADMIN), false);
        long e1 = online(1, "Bob");
        int before = changes().size();
        refused(Accounts.Refusal.FORBIDDEN, () -> users.kick(pmod, bob));

        assertEquals(new Users.Sanctioned(bob, "Bob", 0, 1), users.kick(mod, bob));
        assertEquals(List.of("Bob ban 0 kick 1@" + e1 + " to 1 []", "Bobby ban 0 kick 0@0 to 0 []"), changes().subList(before, before + 2));
        List<Boolean> later = new ArrayList<>();
        try (Connection c = deployment.db().connection(); Statement st = c.createStatement();
                ResultSet rs = st.executeQuery("SELECT body FROM bus_messages WHERE kind = " + Wire.STAFF + " ORDER BY id")) {
            while (rs.next()) {
                if (Wire.staff(rs.getBytes(1)).order() instanceof StaffOrder.AccountChanged ch && ch.kick()) {
                    later.add(ch.unregisterLater());
                }
            }
            c.commit();
        }
        assertEquals(true, later.getLast(), "unregistered again a second later");
        assertEquals(List.of("2"), query("SELECT count(*) FROM staff_actions WHERE action = 'kick' AND issuer_user_id = " + mod.userId()));
    }

    /** A related ban previewed, then confirmed with the handles the preview answered. */
    private Users.Related banRelated(StaffActor staff, long user, long minutes, String reason) {
        return users.banRelated(staff, user, minutes, reason, false,
                java.util.Set.copyOf(users.banRelated(staff, user, minutes, reason, true, null).users()));
    }

    /** A related mute previewed, then confirmed with the handles the preview answered. */
    private Users.Related muteRelated(StaffActor staff, long user, long minutes, String reason) {
        return users.muteRelated(staff, user, minutes, false, reason, false, false,
                java.util.Set.copyOf(users.muteRelated(staff, user, minutes, false, reason, false, true, null).users()));
    }

    /** The labels changed, passed over as already so, as staff, and as held longer. */
    private static List<List<String>> lists(Users.Related r) {
        return List.of(r.affected(), r.skipped(), r.staff(), r.longer());
    }

    /** {@code account}'s character's login and creation IPs set. */
    private void ips(String account, String login, String creation) {
        Pg.exec(url, "UPDATE characters c SET last_ip = '" + login + "' FROM accounts a WHERE a.id = c.account_id AND a.username = '"
                + account + "'");
        Pg.exec(url, "UPDATE accounts SET creation_ip = '" + creation + "' WHERE username = '" + account + "'");
    }

    /**
     * {@code ::banall}'s and {@code ::muteall}'s on the website: the users one of whose characters shares an address with
     * one of the user's, exactly (D-related-addresses: never Rex's 10.0.0.55; Rex is related by its creation IP), the
     * user named among them, a local creation IP standing for the login's; staff above the staff member passed over, as
     * is a ban or mute already as long; a lift; a user online kicked or told; a webclient-only user banned with no one,
     * and muted alone.
     */
    @Test
    void related_users_are_banned_and_muted_as_banall_and_muteall() throws Exception {
        StaffActor smod = staff("Kestrel", StaffRules.SUPER_MOD);
        StaffActor mod = staff("Heron", StaffRules.MOD);
        for (String n : List.of("Rex", "Wolf", "Owl", "Boss", "Far")) {
            accounts.create(n, "hunter22", "0.0.0.0");
        }
        accounts.setGroup("Boss", Integer.toString(StaffRules.ADMIN), false);
        long e = online(1, "Rex");
        ips("Bob", "10.0.0.5", "127.0.0.1");
        ips("Rex", "10.0.0.55", "10.0.0.5");
        ips("Wolf", "10.8.8.8", "10.0.0.5");
        ips("Owl", "10.7.7.7", "10.7.7.7");
        ips("Boss", "10.0.0.5", "10.0.0.5");
        ips("Far", "0.0.0.0", "127.0.0.1");
        accounts.ban("Wolf", -1, "test");
        long bob = userOf("Bob");

        assertEquals("Heron's group (3) may not ban_related", refused(Accounts.Refusal.FORBIDDEN, () -> users.banRelated(mod, bob, 60, "", true, null)));
        int before = changes().size();
        assertEquals(List.of(List.of("Bob", "Rex"), List.of("Wolf"), List.of("Boss"), List.of()), lists(banRelated(smod, bob, 60, "spam")));
        assertEquals(List.of(String.valueOf(NOW + 3_600_000L)), query("SELECT banned_until_ms FROM users WHERE id = " + userOf("Rex")));
        assertEquals(List.of("0"), query("SELECT banned_until_ms FROM users WHERE id = " + userOf("Owl")));
        assertEquals(List.of("Rex ban " + (NOW + 3_600_000L) + " kick 1@" + e + " to 1 []"),
                changes().subList(before, changes().size()).stream().filter(x -> x.startsWith("Rex")).toList());
        assertEquals(List.of("Bob", "Rex"), query("SELECT a.username FROM staff_actions s JOIN accounts a ON a.id = s.account_id"
                + " WHERE s.action = 'ban' AND s.detail ->> 'related_to' = 'Bob' ORDER BY s.id"));
        assertEquals(List.of(List.of("Bob", "Rex", "Wolf"), List.of(), List.of("Boss"), List.of()), lists(banRelated(smod, bob, 0, "")),
                "a lift lifts a ban for good too");
        assertEquals(List.of("0"), query("SELECT banned_until_ms FROM users WHERE id = " + userOf("Wolf")));

        accounts.mute("Wolf", 120, false);
        before = changes().size();
        assertEquals(List.of(List.of("Bob", "Rex"), List.of("Wolf"), List.of("Boss"), List.of()), lists(muteRelated(mod, bob, 30, "caps")));
        assertEquals(String.valueOf(NOW + 30 * 60_000L), key("Rex", "mute_expires").split(" ")[0]);
        assertEquals(String.valueOf(NOW + 30 * 60_000L), key("Bob", "mute_expires").split(" ")[0]);
        assertEquals(List.of("Rex ban 0 kick 0@0 to 1 [@gre@System message:@whi@ You have received a 30 minute mute.]"),
                changes().subList(before, changes().size()).stream().filter(x -> x.startsWith("Rex")).toList());

        long far = userOf("Far");
        Users.Related farBanned = banRelated(smod, far, 60, "");
        assertEquals(true, farBanned.webclientOnly());
        assertEquals(List.of(List.of(), List.of(), List.of(), List.of()), lists(farBanned));
        assertEquals(List.of("0"), query("SELECT banned_until_ms FROM users WHERE id = " + far), "no one banned");
        assertEquals(List.of(List.of("Far"), List.of(), List.of(), List.of()), lists(muteRelated(mod, far, 30, "")));
        assertEquals(String.valueOf(NOW + 30 * 60_000L), key("Far", "mute_expires").split(" ")[0], "muted alone");
    }

    /**
     * A ban for good needs a provider's sign-in within {@link Users#STEP_UP_MS}: an older one is refused; a ban for a time
     * needs none.
     */
    @Test
    void a_ban_for_good_needs_a_fresh_sign_in() throws Exception {
        StaffActor mod = staff("Kestrel", StaffRules.MOD);
        long bob = userOf("Bob");
        StaffActor stale = new StaffActor(mod.userId(), "Kestrel", StaffRules.MOD, "s-Kestrel", "10.0.0.1", "discord",
                NOW - Users.STEP_UP_MS - 1);
        StaffActor fresh = new StaffActor(mod.userId(), "Kestrel", StaffRules.MOD, "s-Kestrel", "10.0.0.1", "discord",
                NOW - Users.STEP_UP_MS);
        refused(Accounts.Refusal.STEP_UP, () -> users.ban(stale, bob, -1, "botting"));
        assertEquals(List.of("0"), query("SELECT banned_until_ms FROM users WHERE id = " + bob));
        assertEquals(NOW + 3_600_000L, users.ban(stale, bob, 60, "").until());
        assertEquals(-1, users.ban(fresh, bob, -1, "botting").until());
    }

    /** The user's page shows the reason of the ban in force; none once it is lifted, and none for one given without. */
    @Test
    void the_user_sees_the_reason_of_the_ban_in_force() throws Exception {
        StaffActor mod = staff("Kestrel", StaffRules.MOD);
        long bob = userOf("Bob");
        assertNull(users.user(bob).banReason());
        users.ban(mod, bob, 60, "spam");
        assertEquals(NOW + 3_600_000L, users.user(bob).bannedUntil());
        assertEquals("spam", users.user(bob).banReason());
        users.ban(mod, bob, -1, "botting");
        assertEquals("botting", users.user(bob).banReason());
        users.ban(mod, bob, 0, "");
        assertNull(users.user(bob).banReason());
        users.ban(mod, bob, 30, "");
        assertNull(users.user(bob).banReason());
    }

    /**
     * {@code ::ban}'s rules: the capability (Moderator's by default), never one's own user, a staff rank at or above one's
     * own refused on its stored rank, a deliberate deviation (design §2, U165); below Moderator, where the rules give it
     * the capability, no lift, none for good and none past a week.
     */
    @Test
    void a_ban_follows_the_commands_rules() throws Exception {
        StaffActor mod = staff("Kestrel", StaffRules.MOD);
        StaffActor pmod = staff("Wren", StaffRules.PLAYER_MOD);
        StaffActor superMod = staff("Heron", StaffRules.SUPER_MOD);
        long bob = userOf("Bob");
        refused(Accounts.Refusal.FORBIDDEN, () -> users.ban(pmod, bob, 60, ""));
        assertEquals("You can't ban or unban yourself", refused(Accounts.Refusal.FORBIDDEN, () -> users.ban(mod, mod.userId(), 60, "")));
        assertEquals("You can not ban a staff member of equal or greater rank.",
                refused(Accounts.Refusal.FORBIDDEN, () -> users.ban(mod, superMod.userId(), 60, "")));
        StaffActor otherMod = staff("Finch", StaffRules.MOD);
        refused(Accounts.Refusal.FORBIDDEN, () -> users.ban(mod, otherMod.userId(), 60, ""));
        refused(Accounts.Refusal.RULES, () -> users.ban(mod, bob, -2, ""));
        refused(Accounts.Refusal.NOT_FOUND, () -> users.ban(mod, 999_999, 60, ""));
        assertEquals(List.of("0"), query("SELECT banned_until_ms FROM users WHERE id = " + bob), "no refusal wrote it");
        assertEquals(List.of("0"), query("SELECT count(*) FROM staff_actions WHERE action IN ('ban', 'unban')"));

        users.ban(superMod, pmod.userId(), 60, "");
        users.ban(mod, pmod.userId(), 0, "");

        Pg.exec(url, "INSERT INTO staff_rules (capability, min_group) VALUES ('ban', 8)");
        assertEquals("You are not allowed to unban users.", refused(Accounts.Refusal.FORBIDDEN, () -> users.ban(pmod, bob, 0, "")));
        assertEquals("You are not allowed to permanently ban users.", refused(Accounts.Refusal.FORBIDDEN, () -> users.ban(pmod, bob, -1, "")));
        assertEquals("You are not allowed to ban for more than a week (10,080 minutes).",
                refused(Accounts.Refusal.FORBIDDEN, () -> users.ban(pmod, bob, 10_081, "")));
        assertEquals(NOW + 10_080 * 60_000L, users.ban(pmod, bob, 10_080, "").until());
    }

    /**
     * A mute of a user online takes {@code ::mute}'s online path (PlayerModerator.java:317-343): the keys set, the shadow
     * key, and the player told upstream's line where it plays; a lift ends it now and says so; a global mute sets the
     * global key alone; a shadow mute tells no one.
     */
    @Test
    void a_mute_of_a_user_online_is_told_where_it_plays() throws Exception {
        StaffActor pmod = staff("Wren", StaffRules.PLAYER_MOD);
        long bob = userOf("Bob");
        long e1 = online(1, "Bob");
        int before = changes().size();
        long end = NOW + 3_600_000L;

        assertEquals(new Users.Sanctioned(bob, "Bob", end, 1), users.mute(pmod, bob, 60, false, false, "", false));
        assertEquals(end + " 3", key("Bob", "mute_expires"));
        assertEquals(end + " 3", key("Bob", "global_mute"));
        assertEquals("false 2", key("Bob", "shadow_mute"));
        assertEquals("Bob ban 0 kick 0@0 to 1 [@gre@System message:@whi@ You have received a 60 minute mute.]", changes().get(before));
        assertEquals(List.of("mute Wren " + pmod.userId() + " " + bob + " false"), query("SELECT action, issuer, issuer_user_id, user_id,"
                + " detail ->> 'global' FROM staff_actions WHERE action = 'mute'"));

        assertEquals(new Users.Sanctioned(bob, "Bob", NOW, 1), users.mute(pmod, bob, 0, false, false, "", false));
        assertEquals(NOW + " 3", key("Bob", "mute_expires"));
        assertEquals("Bob ban 0 kick 0@0 to 1 [Your  mute has been lifted. Happy Classic Scaping!]", changes().get(before + 1));

        users.mute(pmod, bob, 30, true, false, "", false);
        assertEquals(NOW + " 3", key("Bob", "mute_expires"));
        assertEquals((NOW + 1_800_000L) + " 3", key("Bob", "global_mute"));
        assertEquals("Bob ban 0 kick 0@0 to 1 [@gre@System message:@whi@ You have received a 30 minute global chat mute.]", changes().get(before + 2));

        users.mute(pmod, bob, 60, false, true, "", false);
        assertEquals("true 2", key("Bob", "shadow_mute"));
        assertEquals("Bob ban 0 kick 0@0 to 0 []", changes().get(before + 3), "a shadow mute is told to no one");
    }

    /**
     * A mute of a user offline takes the offline path (PlayerModerator.java:299-316): the keys upserted as Longs, a
     * regular mute's into the global key too, no shadow key, a lift's 0; no one told.
     */
    @Test
    void a_mute_of_a_user_offline_is_stored() throws Exception {
        StaffActor mod = staff("Kestrel", StaffRules.MOD);
        long bob = userOf("Bob");
        assertEquals(new Users.Sanctioned(bob, "Bob", -1, 0), users.mute(mod, bob, -1, false, false, "", false));
        assertEquals("-1 3", key("Bob", "mute_expires"));
        assertEquals("-1 3", key("Bob", "global_mute"));
        assertEquals("none", key("Bob", "shadow_mute"));
        users.mute(mod, bob, 0, false, false, "", false);
        assertEquals("0 3", key("Bob", "mute_expires"));
        assertEquals("0 3", key("Bob", "global_mute"));
        users.mute(mod, bob, 0, false, false, "", false);
        assertEquals("Bob ban 0 kick 0@0 to 0 []", changes().getLast());
    }

    /**
     * {@code ::mute}'s rules: never one's own user, a staff rank at or above one's own refused,
     * a deliberate deviation (design §2, U165);
     * below Moderator none for good and none past a week; a shorter mute than the stored global mute refused with
     * upstream's line unless forced (PlayerModerator.java:474-501).
     */
    @Test
    void a_mute_follows_the_commands_rules() throws Exception {
        StaffActor pmod = staff("Wren", StaffRules.PLAYER_MOD);
        StaffActor event = staff("Lark", StaffRules.EVENT);
        long bob = userOf("Bob");
        assertEquals("You can't mute or unmute yourself", refused(Accounts.Refusal.FORBIDDEN, () -> users.mute(pmod, pmod.userId(), 60, false,
                false, "", false)));
        assertEquals("You can not mute a staff member of equal or greater rank.",
                refused(Accounts.Refusal.FORBIDDEN, () -> users.mute(pmod, event.userId(), 60, false, false, "", false)));
        refused(Accounts.Refusal.FORBIDDEN, () -> users.mute(event, bob, 60, false, false, "", false));
        assertEquals("You are not allowed to mute indefinitely.",
                refused(Accounts.Refusal.FORBIDDEN, () -> users.mute(pmod, bob, -1, false, false, "", false)));
        assertEquals("You are not allowed to mute that user for more than a week (10,080 minutes).",
                refused(Accounts.Refusal.FORBIDDEN, () -> users.mute(pmod, bob, 10_081, false, false, "", false)));

        users.mute(pmod, bob, 60, false, false, "", false);
        assertEquals("Bob has already been muted and has 60 minutes remaining",
                refused(Accounts.Refusal.IN_FORCE, () -> users.mute(pmod, bob, 30, false, false, "", false)));
        assertEquals((NOW + 3_600_000L) + " 3", key("Bob", "mute_expires"), "a refusal wrote nothing");
        users.mute(pmod, bob, 30, false, false, "", true);
        assertEquals((NOW + 1_800_000L) + " 3", key("Bob", "mute_expires"));
        users.mute(pmod, bob, 90, false, false, "", false);

        StaffActor mod = staff("Kestrel", StaffRules.MOD);
        users.mute(mod, bob, -1, true, false, "", false);
        assertEquals("Bob has already been permanently muted",
                refused(Accounts.Refusal.IN_FORCE, () -> users.mute(pmod, bob, 60, false, false, "", false)));
        assertEquals("Bob has a longer mute in force.", refused(Accounts.Refusal.IN_FORCE, () -> users.mute(pmod, bob, 60, false, false, "", true)),
                "a mute for good, which a Player Moderator never gives, is not shortened by one");
        refused(Accounts.Refusal.IN_FORCE, () -> users.mute(pmod, bob, 0, false, false, "", false));
        assertEquals("-1 3", key("Bob", "global_mute"));
        users.mute(mod, bob, 20_000, false, false, "", true);
        refused(Accounts.Refusal.IN_FORCE, () -> users.mute(pmod, bob, 0, false, false, "", false));
        users.mute(mod, bob, 0, false, false, "", false);
        users.mute(pmod, bob, 0, false, false, "", false);
    }

    /**
     * Below Moderator a ban they could not give is never shortened (lifts being refused already):
     * a Player Moderator given the capability does not turn a Moderator's ban for good, or one past a week, into one of a
     * minute, a deliberate deviation (design §2, D-sanction-reach); one within a week they shorten as {@code ::ban} lets them.
     */
    @Test
    void a_ban_out_of_reach_is_never_shortened() throws Exception {
        StaffActor mod = staff("Kestrel", StaffRules.MOD);
        StaffActor pmod = staff("Wren", StaffRules.PLAYER_MOD);
        Pg.exec(url, "INSERT INTO staff_rules (capability, min_group) VALUES ('ban', 8)");
        long bob = userOf("Bob");
        users.ban(mod, bob, -1, "botting");
        assertEquals("Bob has a longer ban in force.", refused(Accounts.Refusal.IN_FORCE, () -> users.ban(pmod, bob, 1, "")));
        assertEquals(List.of("-1"), query("SELECT banned_until_ms FROM users WHERE id = " + bob));
        users.ban(mod, bob, 20_000, "");
        refused(Accounts.Refusal.IN_FORCE, () -> users.ban(pmod, bob, 60, ""));
        assertEquals(NOW + 60_000L, users.ban(mod, bob, 1, "").until(), "a Moderator shortens it");
        users.ban(mod, bob, 120, "");
        assertEquals(NOW + 60 * 60_000L, users.ban(pmod, bob, 60, "").until(), "one they could give, shortened as ::ban lets it");
    }

    /**
     * A length past ten years is for good, needing a reason and a fresh sign-in as one for good does; one whose end
     * overflows is refused; the capability is tested before the user named and the length.
     */
    @Test
    void a_length_past_ten_years_is_for_good() throws Exception {
        StaffActor mod = staff("Kestrel", StaffRules.MOD);
        StaffActor stale = new StaffActor(mod.userId(), "Kestrel", StaffRules.MOD, "s-Kestrel", "10.0.0.1", "discord",
                NOW - Users.STEP_UP_MS - 1);
        StaffActor player = new StaffActor(userOf("Bob"), "Bob", StaffRules.USER, "s-Bob", "10.0.0.1", "discord", NOW);
        long bob = userOf("Bob");
        assertEquals("a permanent ban needs a reason", refused(Accounts.Refusal.RULES, () -> users.ban(mod, bob, Users.FOR_GOOD_PAST + 1, "")));
        refused(Accounts.Refusal.STEP_UP, () -> users.ban(stale, bob, Long.MAX_VALUE, "botting"));
        assertEquals(List.of("0"), query("SELECT banned_until_ms FROM users WHERE id = " + bob));
        assertEquals(NOW + Users.FOR_GOOD_PAST * 60_000L, users.ban(stale, bob, Users.FOR_GOOD_PAST, "").until());
        assertEquals(-1, users.ban(mod, bob, Long.MAX_VALUE, "botting").until());
        assertEquals(-1, users.mute(mod, bob, Long.MAX_VALUE, false, false, "", true).until());
        assertEquals("a length too long", refused(Accounts.Refusal.RULES, () -> Users.plus(NOW, Users.FOR_GOOD_PAST * 1_000_000_000L)));

        assertEquals("Bob's group (10) may not ban", refused(Accounts.Refusal.FORBIDDEN, () -> users.ban(player, bob, -2, "")),
                "the capability first, before the user (one's own) and the length");
        refused(Accounts.Refusal.FORBIDDEN, () -> users.mute(player, bob, -2, false, false, "", false));
        refused(Accounts.Refusal.FORBIDDEN, () -> users.banRelated(player, bob, -2, "", true, null));
        refused(Accounts.Refusal.FORBIDDEN, () -> users.muteRelated(player, bob, -2, false, "", false, true, null));
    }

    /**
     * Related bans and mutes on the website pass over the staff member's own user and staff of their rank or above, where
     * {@code ::banall} and {@code ::muteall} pass over only a rank above; a preview names who would change and writes nothing.
     */
    @Test
    void related_sanctions_pass_over_the_issuer_and_equal_staff_and_a_preview_writes_nothing() throws Exception {
        StaffActor smod = staff("Kestrel", StaffRules.SUPER_MOD);
        StaffActor peer = staff("Kite", StaffRules.SUPER_MOD);
        StaffActor mod = staff("Heron", StaffRules.MOD);
        accounts.create("Rex", "hunter22", "0.0.0.0");
        online(1, "Rex");
        ips("Bob", "10.0.0.5", "10.0.0.5");
        ips("Rex", "10.0.0.5", "10.9.9.9");
        ips("Kestrel", "10.0.0.5", "10.0.0.5");
        ips("Kite", "10.0.0.5", "10.0.0.5");
        ips("Heron", "10.0.0.5", "10.0.0.5");
        long bob = userOf("Bob");
        int before = changes().size();
        Users.Related preview = users.banRelated(smod, bob, 60, "spam", true, null);
        assertEquals(List.of(List.of("Bob", "Heron", "Rex"), List.of(), List.of("Kestrel", "Kite"), List.of()), lists(preview));
        assertEquals(java.util.stream.Stream.of(bob, smod.userId(), peer.userId(), mod.userId(), userOf("Rex")).map(this::handle).toList(),
                preview.users(), "every user related, in the preview");
        assertEquals(List.of("0"), query("SELECT count(*) FROM users WHERE banned_until_ms <> 0"), "a preview bans no one");
        assertEquals(before, changes().size());
        assertEquals(List.of("0"), query("SELECT count(*) FROM staff_actions WHERE action = 'ban'"));
        assertEquals(preview, users.banRelated(smod, bob, 60, "spam", false, java.util.Set.copyOf(preview.users())));
        assertEquals(List.of("0 0"), query("SELECT banned_until_ms, (SELECT banned_until_ms FROM users WHERE id = " + peer.userId() + ")"
                + " FROM users WHERE id = " + smod.userId()));

        Users.Related muted = users.muteRelated(mod, bob, 30, false, "", false, true, null);
        assertEquals(List.of(List.of("Bob", "Rex"), List.of(), List.of("Kestrel", "Kite", "Heron"), List.of()), lists(muted));
        assertEquals("none", key("Bob", "mute_expires"), "a preview mutes no one");
        assertEquals(muted, users.muteRelated(mod, bob, 30, false, "", false, false, java.util.Set.copyOf(muted.users())));
        assertEquals("none", key("Heron", "mute_expires"), "the issuer is never muted");
    }

    /**
     * An address that names no host (0.0.0.0, the tools' creation IP, and a login's before the first) relates no one, on
     * the website and for {@code ::banall} and {@code ::muteall} alike; and an address relates the characters with that
     * address alone, 10.1.1.1 never 110.1.1.10: a deliberate deviation (design §2, D-related-addresses).
     */
    @Test
    void a_placeholder_address_relates_no_one() throws Exception {
        StaffActor smod = staff("Kestrel", StaffRules.SUPER_MOD);
        for (String n : List.of("Rex", "Ten", "Owl", "Kim", "Six")) {
            accounts.create(n, "hunter22", "0.0.0.0");
        }
        online(1, "Bob");
        ips("Bob", "10.1.1.1", "0.0.0.0");
        ips("Rex", "0.0.0.0", "0.0.0.0");
        ips("Ten", "10.0.0.0", "0.0.0.0");
        ips("Owl", "10.1.1.1", "0.0.0.0");
        ips("Kim", "110.1.1.10", "0.0.0.0");
        ips("Six", "2a01:4f8:1:2:0:0:0:0", "10.1.1.1");
        assertEquals(List.of("Bob", "Owl", "Six"), users.banRelated(smod, userOf("Bob"), 60, "", true, null).affected());
        Users.Related never = users.banRelated(smod, userOf("Rex"), 60, "", true, null);
        assertEquals(true, never.webclientOnly(), "never logged in and made at 0.0.0.0: no address");
        assertEquals(List.of("Bob", "Owl", "Six"), store.linkedPlayers(List.of("10.1.1.1")).join().stream()
                .map(fastrsc.server.persist.CharacterStore.LinkedPlayer::username).toList(), "exactly; not Kim at 110.1.1.10");
        assertEquals(List.of(), store.linkedPlayers(List.of()).join());
        accounts.publicClientsOnly();
        assertEquals(true, users.banRelated(smod, userOf("Owl"), 60, "", true, null).webclientOnly(),
                "under public_clients_only a LAN address relates no one, as on the worlds");
        assertEquals(List.of("Six"), users.banRelated(smod, userOf("Six"), 60, "", true, null).affected(), "a public one does");
    }
}
