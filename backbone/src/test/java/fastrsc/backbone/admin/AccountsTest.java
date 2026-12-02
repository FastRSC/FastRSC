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
import fastrsc.backbone.WorldNode;
import fastrsc.backbone.bus.Endpoint;
import fastrsc.backbone.importer.Exports;
import fastrsc.backbone.importer.ImportPolicy;
import fastrsc.backbone.importer.Importer;
import fastrsc.backbone.social.Wire;
import fastrsc.backbone.store.PgCharacterStore;
import fastrsc.server.login.Logins;
import fastrsc.server.login.Passwords;
import fastrsc.server.persist.CharacterRow;
import fastrsc.server.persist.CharacterStore;
import fastrsc.server.social.StaffOrder;
import java.nio.file.Path;
import java.sql.Connection;
import java.sql.ResultSet;
import java.sql.Statement;
import java.util.ArrayList;
import java.util.List;
import java.util.Map;
import org.bouncycastle.openpgp.PGPKeyPair;
import org.junit.jupiter.api.AfterEach;
import org.junit.jupiter.api.BeforeEach;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.function.Executable;
import org.junit.jupiter.api.io.TempDir;

/** The operator's account changes on a deployment's database, as the command line and the admin API make them. */
class AccountsTest {

    static final long NOW = 1_794_618_000_000L;

    @TempDir
    Path dir;
    private String url;
    private Deployment deployment;
    private Accounts accounts;
    private PGPKeyPair key;

    static Accounts accounts(Deployment d, PGPKeyPair key, Path scratch) {
        return accounts(d, key, scratch, () -> NOW);
    }

    static Accounts accounts(Deployment d, PGPKeyPair key, Path scratch, java.util.function.LongSupplier clock) {
        Map<String, Accounts.RealmRules> rules = Map.of(Fixtures.AUTHENTIC, Accounts.RealmRules.DEFAULT, Fixtures.CABBAGE,
                Accounts.RealmRules.DEFAULT);
        ImportPolicy policy = ImportPolicy.builder().realms(Map.of("cabbage", Fixtures.CABBAGE, "uranium", Fixtures.AUTHENTIC)).build();
        return new Accounts(d, rules, () -> new Importer(d, policy, Exports.realms()),
                id -> key != null && id == key.getKeyID() ? key.getPublicKey() : null, scratch, clock);
    }

    @BeforeEach
    void up() throws Exception {
        url = Pg.fresh();
        deployment = Fixtures.pg(url, "accounts test", Endpoint.Mode.STEPPED);
        key = Exports.key();
        accounts = accounts(deployment, key, dir);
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

    /** The account messages the bus holds, as every running world reads them. */
    private List<String> announced() throws Exception {
        List<String> out = new ArrayList<>();
        try (Connection c = deployment.db().connection(); Statement s = c.createStatement();
                ResultSet rs = s.executeQuery("SELECT from_world, to_world, body FROM bus_messages WHERE kind = " + Wire.ACCOUNT + " ORDER BY id")) {
            while (rs.next()) {
                Wire.Account a = Wire.account(rs.getBytes(3));
                out.add(rs.getInt(1) + ">" + rs.getInt(2) + " " + a.realm() + "/" + a.username() + "/" + a.formerName() + "/" + a.groupId());
            }
            c.commit();
        }
        return out;
    }

    /**
     * The account changes the bus holds, as every running world reads them: sender and addressee, the account's name,
     * former name, rank, version and ban after the change, the name it had before a rename, and the kick's world and epoch.
     */
    private List<String> changes() throws Exception {
        List<String> out = new ArrayList<>();
        try (Connection c = deployment.db().connection(); Statement s = c.createStatement();
                ResultSet rs = s.executeQuery("SELECT from_world, to_world, body FROM bus_messages WHERE kind = " + Wire.STAFF + " ORDER BY id")) {
            while (rs.next()) {
                Wire.Staff o = Wire.staff(rs.getBytes(3));
                if (!(o.order() instanceof StaffOrder.AccountChanged a)) {
                    continue;
                }
                CharacterStore.AccountState st = a.state();
                out.add(rs.getInt(1) + ">" + rs.getInt(2) + " " + o.realm() + "/" + st.username() + "/" + st.formerName() + "/" + st.rank()
                        + "/v" + st.version() + "/ban " + st.banned() + "/was " + a.previousName() + "/kick " + (a.kick() ? a.heldWorld() + "@" + a.heldEpoch() : "0@0"));
            }
            c.commit();
        }
        return out;
    }

    private static Accounts.Refusal refusal(Executable e) {
        return assertThrows(Accounts.Refused.class, e).kind();
    }

    private static String why(Executable e) {
        return assertThrows(Accounts.Refused.class, e).getMessage();
    }

    /** A world of the realm, and the account logged in on it: its session held, its character made. */
    private record Online(WorldNode node, PgCharacterStore store, CharacterRow row) implements AutoCloseable {
        @Override
        public void close() {
            store.release(row.id()).join();
            store.close();
            node.close();
        }
    }

    private Online online(int world, String name) {
        WorldNode node = deployment.register(world, "World " + world, Fixtures.AUTHENTIC, false);
        PgCharacterStore store = new PgCharacterStore(node, Fixtures.defaults(), 1);
        CharacterRow row = store.claim(store.load(name).join().orElseThrow()).join().orElseThrow();
        return new Online(node, store, row);
    }

    /**
     * An account is made as a registration makes one: the name by the rules in every realm and free, the password hashed
     * as a login checks it, the session free, every running world told; with no realm's world booted yet it has no
     * character, and the first world's boot makes it there, never logged in.
     */
    @Test
    void an_account_is_made_that_a_login_takes() throws Exception {
        Accounts.Account a = accounts.create("Iron Lynx", "hunter22", "10.1.2.3");
        assertEquals("Iron Lynx", a.username());
        assertEquals(NOW / 1000, a.createdAt());
        assertEquals("10.1.2.3", a.creationIp());
        assertEquals(List.of(), a.characters());
        assertNull(a.session());
        assertEquals(List.of(Logins.usernameToHash("Iron Lynx") + " 0 10"), query("SELECT username_hash, s.epoch, u.rank FROM accounts a"
                + " JOIN users u ON u.id = a.user_id JOIN sessions s ON s.account_id = a.id"));
        assertEquals(List.of("0>0 /Iron Lynx//10"), announced());

        WorldNode node = deployment.register(1, "One", Fixtures.AUTHENTIC, false);
        try (PgCharacterStore store = new PgCharacterStore(node, Fixtures.defaults(), 1)) {
            CharacterStore.LoginData login = store.loginData("iron lynx").join().orElseThrow();
            assertTrue(login.password().startsWith("$2y$10$"), login.password());
            assertTrue(Passwords.check("hunter22", login.salt(), login.password()));
            assertFalse(Passwords.check("hunter23", login.salt(), login.password()));
            CharacterRow first = store.load("Iron Lynx").join().orElseThrow();
            assertEquals(0, first.lastLogin(), "a first login opens the appearance screen");
            assertTrue(store.claim(first).join().isPresent());
        } finally {
            node.close();
        }

        assertEquals(Accounts.Refusal.TAKEN, refusal(() -> accounts.create("IRON LYNX", "hunter22", "0.0.0.0")));
        assertEquals("Mod Bob is not allowed", why(() -> accounts.create("Mod Bob", "hunter22", "0.0.0.0")));
        assertEquals("Global is not allowed", why(() -> accounts.create("Global", "hunter22", "0.0.0.0")));
        assertEquals("a name is two to twelve characters", why(() -> accounts.create("x", "hunter22", "0.0.0.0")));
        assertEquals("a name holds letters, digits and single spaces, with none at either end",
                why(() -> accounts.create("a_b", "hunter22", "0.0.0.0")));
        assertEquals("a password is 4 to 20 characters", why(() -> accounts.create("Fine Name", "abc", "0.0.0.0")));
        assertEquals("a password is 4 to 20 characters", why(() -> accounts.create("Fine Name", "a".repeat(21), "0.0.0.0")));
        assertEquals("a password has no space at either end", why(() -> accounts.create("Fine Name", " abcd", "0.0.0.0")));
        assertEquals(new Accounts.NameCheck("Fine Name", true, null), accounts.nameCheck("Fine Name"));
        assertEquals(new Accounts.NameCheck("iron lynx", false, "iron lynx is taken"), accounts.nameCheck("iron lynx"));
        assertEquals(new Accounts.NameCheck("Admin", false, "Admin is not allowed"), accounts.nameCheck("Admin"));
    }

    /**
     * A name only an Admin gives is refused to a create and a name check unless the operator says it gives it, whatever
     * its case; told so, the account is made and a login takes it.
     * A deliberate deviation (design §2, D-admin-only-names).
     */
    @Test
    void a_name_only_an_admin_gives_is_made_only_when_the_operator_says_so() throws Exception {
        String why = " is given only by an Admin or the operator: --admin-only (adminOnly in the admin API)";
        for (String name : List.of("shar", "Shar", "SHAR", "sHaR")) {
            assertEquals(name + why, why(() -> accounts.create(name, "hunter22", "0.0.0.0")));
            assertEquals(new Accounts.NameCheck(name, false, name + why), accounts.nameCheck(name));
        }
        assertEquals(List.of(), query("SELECT username FROM accounts"));
        assertEquals(new Accounts.NameCheck("Shar", true, null), accounts.nameCheck("Shar", true));
        assertEquals(new Accounts.NameCheck("Sharp", true, null), accounts.nameCheck("Sharp"));
        assertEquals("Mod Bob is not allowed", why(() -> accounts.create("Mod Bob", "hunter22", "0.0.0.0", true)));

        Accounts.Account a = accounts.create("Shar", "hunter22", "10.1.2.3", true);
        assertEquals("Shar", a.username());
        WorldNode node = deployment.register(1, "One", Fixtures.AUTHENTIC, false);
        try (PgCharacterStore store = new PgCharacterStore(node, Fixtures.defaults(), 1)) {
            CharacterStore.LoginData login = store.loginData("shar").join().orElseThrow();
            assertTrue(Passwords.check("hunter22", login.salt(), login.password()));
            CharacterRow first = store.load("Shar").join().orElseThrow();
            assertTrue(store.claim(first).join().isPresent());
            store.release(first.id()).join();
        } finally {
            node.close();
        }
        assertEquals(Accounts.Refusal.TAKEN, refusal(() -> accounts.create("SHAR", "hunter22", "0.0.0.0", true)));
    }

    /**
     * A rename to a name only an Admin gives is refused unless the operator says it gives it, whatever its case.
     * A deliberate deviation (design §2, D-admin-only-names).
     */
    @Test
    void a_rename_to_a_name_only_an_admin_gives_is_made_only_when_the_operator_says_so() throws Exception {
        String why = " is given only by an Admin or the operator: --admin-only (adminOnly in the admin API)";
        accounts.create("Bob", "hunter22", "0.0.0.0");
        for (String name : List.of("shar", "Shar", "SHAR")) {
            assertEquals(name + why, why(() -> accounts.rename("Bob", name, false, "", "operator")));
            assertEquals(name + why, why(() -> accounts.rename("Bob", name, true, "", "a moderator")));
        }
        assertEquals(List.of("Bob"), query("SELECT username FROM accounts"));
        assertEquals(new Accounts.Rename("Bob", "Shar", 0, "Bob", false), accounts.rename("Bob", "Shar", false, "", "operator", true));
        assertEquals(List.of("Shar Bob"), query("SELECT username, former_name FROM accounts"));
    }

    /** The renames the bus holds parked with the world holding the player: sender and addressee, the names, the holder. */
    private List<String> parked() throws Exception {
        List<String> out = new ArrayList<>();
        try (Connection c = deployment.db().connection(); Statement s = c.createStatement();
                ResultSet rs = s.executeQuery("SELECT from_world, to_world, body FROM bus_messages WHERE kind = " + Wire.STAFF + " ORDER BY id")) {
            while (rs.next()) {
                if (Wire.staff(rs.getBytes(3)).order() instanceof StaffOrder.RenameParked p) {
                    out.add(rs.getInt(1) + ">" + rs.getInt(2) + " " + p.rename().oldName() + ">" + p.rename().newName() + " type "
                            + p.rename().changeType() + " at " + p.heldWorld() + "@" + p.heldEpoch() + ": " + p.lines().size() + " lines");
                }
            }
            c.commit();
        }
        return out;
    }

    /**
     * A password and a rename of an account a world holds the session of are made, not refused: the password at once,
     * as only a login reads it and no world writes it back; the rename parked with the holder, which runs it after the
     * player's final save and tells it upstream's online lines (Moderator.java:603-618). The group and a mute are the
     * account's, made whoever is online, the world holding the player told. The held session's epoch stays, so its
     * world's saves go on; a rename of a free session moves it on, so a login that read the character first reads it
     * again.
     */
    @Test
    void a_password_and_a_rename_of_an_online_account_are_made_where_it_is_held() throws Exception {
        accounts.create("Bob", "hunter22", "0.0.0.0");
        try (Online _ = online(1, "Bob")) {
            long held = Long.parseLong(query("SELECT epoch FROM sessions").getFirst());
            accounts.setPassword("Bob", "newpass1");
            assertEquals(new Accounts.Rename("Bob", "Robert", 0, "Bob", true), accounts.rename("Bob", "Robert", false, "", "operator"));
            assertEquals(List.of("0>-1 Bob>Robert type 0 at 1@" + held + ": 2 lines"), parked());
            assertEquals(List.of("Bob"), query("SELECT username FROM accounts"), "renamed only once the holder has saved");
            assertEquals(new Accounts.GroupChange("Bob", 10, 3), accounts.setGroup("bob", "3", false));
            assertEquals(new Accounts.Mute(NOW + 3_600_000L, false), accounts.mute("Bob", 60, false));
            assertEquals(List.of(String.valueOf(held)), query("SELECT epoch FROM sessions"));
            assertEquals(List.of("0>-1 /Bob//10/v1/ban 0/was null/kick 0@0", "0>-1 /Bob//3/v2/ban 0/was null/kick 0@0",
                    "0>-1 /Bob//3/v3/ban 0/was null/kick 0@0"), changes());
            Accounts.Account seen = accounts.lookup("BOB");
            assertEquals(new Accounts.Session(1, "World 1", true), seen.session());
            assertEquals(3, seen.group());
            assertEquals(NOW + 3_600_000L, seen.muteExpires());
        }
        WorldNode node = deployment.register(2, "Two", Fixtures.AUTHENTIC, false);
        try (PgCharacterStore store = new PgCharacterStore(node, Fixtures.defaults(), 1)) {
            CharacterStore.LoginData login = store.loginData("Bob").join().orElseThrow();
            assertTrue(Passwords.check("newpass1", login.salt(), login.password()));
        } finally {
            node.close();
        }
        long epoch = Long.parseLong(query("SELECT epoch FROM sessions").getFirst());
        assertEquals(new Accounts.Rename("Bob", "Robert", 0, "Bob", false), accounts.rename("Bob", "Robert", false, "", "operator"));
        assertEquals(List.of(String.valueOf(epoch + 1)), query("SELECT epoch FROM sessions"));
        assertEquals("no account is named Nobody", why(() -> accounts.setPassword("Nobody", "newpass1")));
        assertEquals(Accounts.Refusal.NOT_FOUND, refusal(() -> accounts.lookup("Nobody")));
    }

    /**
     * A login that read the character before a change goes on with the change: the claim takes the account's state as
     * it stands then.
     */
    @Test
    void a_login_that_read_before_a_change_claims_the_changed_character() throws Exception {
        accounts.create("Bob", "hunter22", "0.0.0.0");
        try (Online first = online(1, "Bob")) {
            assertEquals(10, first.row().groupId());
        }
        WorldNode node = deployment.register(2, "Two", Fixtures.AUTHENTIC, false);
        try (PgCharacterStore store = new PgCharacterStore(node, Fixtures.defaults(), 1)) {
            CharacterRow read = store.loadForLogin("Bob").join().orElseThrow().row();
            Accounts.GroupChange g = accounts.setGroup("Bob", "3", false);
            CharacterRow claimed = store.claim(read).join().orElseThrow();
            assertEquals(g.after(), claimed.groupId());
            store.release(claimed.id()).join();

            read = store.loadForLogin("Bob").join().orElseThrow().row();
            assertFalse(read.cache().containsKey("mute_expires"));
            accounts.mute("Bob", 60, false);
            claimed = store.claim(read).join().orElseThrow();
            assertTrue(claimed.cache().containsKey("mute_expires"), String.valueOf(claimed.cache()));
            store.release(claimed.id()).join();
        } finally {
            node.close();
        }
    }

    /**
     * A rename of an account whose session a world with a stale heartbeat holds is refused: that world may never run it.
     */
    @Test
    void a_rename_held_by_a_stale_world_is_refused() throws Exception {
        accounts.create("Stale", "hunter22", "0.0.0.0");
        try (Online _ = online(3, "Stale")) {
            Pg.exec(url, "UPDATE worlds SET heartbeat = now() - interval '1 hour' WHERE number = 3");
            assertEquals("Stale's session is still held by world 3 (World 3), whose heartbeat is stale or which is down: try again once"
                    + " the deployment frees it (expiry_seconds)", why(() -> accounts.rename("Stale", "Stalwart", false, "", "operator")));
        }
    }

    /**
     * A ban of an account online is made, and the worlds are told with it to log the player out where its session is
     * held (GameDatabase.java:467-469); the held session's epoch stays, so its world's saves go on. A lift is made too and
     * kicks no one, nor does a ban of an account offline; every world is told each change.
     */
    @Test
    void a_ban_of_an_online_account_is_made_and_its_world_told_to_log_it_out() throws Exception {
        accounts.create("Bob", "hunter22", "0.0.0.0");
        accounts.create("Carol", "hunter22", "0.0.0.0");
        accounts.ban("Carol", -1, "operator");
        long epoch;
        try (Online _ = online(1, "Bob")) {
            epoch = Long.parseLong(query("SELECT epoch FROM sessions WHERE world = 1").getFirst());
            accounts.ban("Bob", -1, "operator");
            accounts.ban("Bob", 60, "operator");
            assertEquals(1, accounts.unban("Bob"));
            assertEquals(List.of(String.valueOf(epoch)), query("SELECT epoch FROM sessions WHERE world = 1"));
        }
        assertEquals(List.of("Bob 0", "Carol -1"), query("SELECT a.username, u.banned_until_ms FROM accounts a"
                + " JOIN users u ON u.id = a.user_id ORDER BY a.username"));
        assertEquals(List.of("0>-1 /Carol//10/v1/ban -1/was null/kick 0@0", "0>-1 /Bob//10/v1/ban -1/was null/kick 1@" + epoch,
                "0>-1 /Bob//10/v2/ban " + (NOW + 3_600_000L) + "/was null/kick 1@" + epoch, "0>-1 /Bob//10/v3/ban 0/was null/kick 0@0"),
                changes());
    }

    /**
     * {@code ::setgroup}'s limits with the operator as the Owner: a group by id or name among upstream's, none made an
     * Owner and no Owner changed without saying so; the account's rank, in every realm, with or without a character, the
     * running worlds told and the staff log written.
     */
    @Test
    void a_group_follows_setgroups_limits() throws Exception {
        accounts.create("Bob", "hunter22", "0.0.0.0");
        assertEquals(new Accounts.GroupChange("Bob", 10, 8), accounts.setGroup("bob", "player moderator", false));
        online(1, "Bob").close();
        assertEquals(new Accounts.GroupChange("Bob", 8, 1), accounts.setGroup("Bob", "1", false));
        assertTrue(why(() -> accounts.setGroup("Bob", "0", false)).startsWith("no one is made an Owner without --owner"));
        assertTrue(why(() -> accounts.setGroup("Bob", "Owner", false)).startsWith("no one is made an Owner"));
        assertEquals(new Accounts.GroupChange("Bob", 1, 0), accounts.setGroup("Bob", "0", true));
        assertTrue(why(() -> accounts.setGroup("Bob", "10", false)).startsWith("Bob is an Owner: their group changes only with --owner"));
        assertEquals(new Accounts.GroupChange("Bob", 0, 10), accounts.setGroup("Bob", "10", true));
        assertTrue(why(() -> accounts.setGroup("Bob", "4", false)).startsWith("Invalid group_id or group_name: 4"));
        assertEquals(Accounts.Refusal.NOT_FOUND, refusal(() -> accounts.setGroup("Nobody", "1", false)));
        assertEquals(List.of("10 4"), query("SELECT u.rank, a.version FROM accounts a JOIN users u ON u.id = a.user_id"));
        assertEquals(List.of("0>0 /Bob//10"), announced());
        assertEquals(List.of("0>-1 /Bob//8/v1/ban 0/was null/kick 0@0", "0>-1 /Bob//1/v2/ban 0/was null/kick 0@0",
                "0>-1 /Bob//0/v3/ban 0/was null/kick 0@0", "0>-1 /Bob//10/v4/ban 0/was null/kick 0@0"), changes());
        assertEquals(List.of("0 setgroup operator 1 {\"rank\": 8}", "0 setgroup operator 2 {\"rank\": 1}", "0 setgroup operator 3 {\"rank\": 0}",
                "0 setgroup operator 4 {\"rank\": 10}"), query("SELECT world, action, issuer, version, detail FROM staff_actions ORDER BY id"));
        WorldNode node = deployment.register(2, "Two", Fixtures.AUTHENTIC, false);
        try (PgCharacterStore store = new PgCharacterStore(node, Fixtures.defaults(), 1)) {
            accounts.setGroup("Bob", "3", false);
            assertEquals(3, store.load("Bob").join().orElseThrow().groupId());
        } finally {
            node.close();
        }
    }

    /**
     * A ban is the account's, in every realm, as a login reads it, each replacing the one before; unban lifts it. The
     * staff log keeps who made each.
     */
    @Test
    void bans_are_read_by_a_login() throws Exception {
        accounts.create("Bob", "hunter22", "0.0.0.0");
        Accounts.Ban forGood = accounts.ban("Bob", -1, "operator");
        assertEquals(-1, forGood.until());
        assertEquals(Accounts.Refusal.RULES, refusal(() -> accounts.ban("Bob", 0, "operator")));
        assertEquals(Accounts.Refusal.NOT_FOUND, refusal(() -> accounts.ban("Nobody", 5, "operator")));
        WorldNode node = deployment.register(1, "One", Fixtures.AUTHENTIC, false);
        try (PgCharacterStore store = new PgCharacterStore(node, Fixtures.defaults(), 1)) {
            assertEquals(-1, store.loginData("Bob").join().orElseThrow().banned());
            Accounts.Ban hour = accounts.ban("Bob", 60, "website");
            assertEquals(NOW + 3_600_000L, hour.until());
            assertEquals(NOW + 3_600_000L, store.loginData("Bob").join().orElseThrow().banned());
            assertEquals(1, accounts.unban("Bob"));
            assertEquals(0, store.loginData("Bob").join().orElseThrow().banned());
        } finally {
            node.close();
        }
        assertEquals(0, accounts.unban("Bob"), "it holds none");
        assertEquals(List.of("0"), query("SELECT u.banned_until_ms FROM accounts a JOIN users u ON u.id = a.user_id"));
        // jsonb keeps an object's keys shorter first.
        assertEquals(List.of("ban operator {\"kick_world\": 0, \"banned_until_ms\": -1}",
                "ban website {\"kick_world\": 0, \"banned_until_ms\": " + (NOW + 3_600_000L) + "}", "unban operator {\"banned_until_ms\": 0}",
                "unban operator {\"banned_until_ms\": 0}"), query("SELECT action, issuer, detail FROM staff_actions ORDER BY id"));
    }

    /** The account's mute keys, as its row holds them: key, type, value. */
    private List<String> muteKeys() throws Exception {
        return query("SELECT n.name, k.t, k.v FROM accounts a JOIN users u ON u.id = a.user_id"
                + " CROSS JOIN LATERAL unnest(u.cache_key, u.cache_type, u.cache_value) k(k, t, v) JOIN cache_keys n ON n.id = k.k ORDER BY n.name");
    }

    /**
     * An offline mute: both keys of the account, in every realm, or global chat's alone, as Long cache values; 0 lifts
     * it. A load of its character takes them.
     */
    @Test
    void a_mute_is_the_accounts_cache() throws Exception {
        accounts.create("Bob", "hunter22", "0.0.0.0");
        assertEquals(new Accounts.Mute(NOW + 600_000L, false), accounts.mute("Bob", 10, false));
        assertEquals(List.of("global_mute 3 " + (NOW + 600_000L), "mute_expires 3 " + (NOW + 600_000L)), muteKeys());
        online(1, "Bob").close();
        accounts.mute("Bob", -1, true);
        assertEquals(List.of("global_mute 3 -1", "mute_expires 3 " + (NOW + 600_000L)), muteKeys());
        accounts.mute("Bob", 0, false);
        assertEquals(List.of("global_mute 3 0", "mute_expires 3 0"), muteKeys());
        assertEquals(Accounts.Refusal.NOT_FOUND, refusal(() -> accounts.mute("Nobody", 10, false)));
        assertEquals(Accounts.Refusal.RULES, refusal(() -> accounts.mute("Bob", -2, false)));
        WorldNode node = deployment.register(2, "Two", Fixtures.AUTHENTIC, false);
        try (PgCharacterStore store = new PgCharacterStore(node, Fixtures.defaults(), 1)) {
            CharacterRow row = store.load("Bob").join().orElseThrow();
            assertEquals(0L, row.cache().get("mute_expires"));
            assertEquals(Long.class, row.cache().get("global_mute").getClass());
        } finally {
            node.close();
        }
    }

    /**
     * {@code ::rename} of an offline account: the account, its friends entries and ignores elsewhere, its former names;
     * the former name a voluntary change leaves, an inappropriate one keeping the earlier; refused for a reserved or held
     * name and for a clan member. A lister online is no bar: its world follows in memory, and its session's epoch stays,
     * so its saves go on, while a free lister's moves on.
     */
    @Test
    void a_rename_moves_the_name_everywhere_it_is_listed() throws Exception {
        accounts.create("Bob", "hunter22", "0.0.0.0");
        accounts.create("Alice", "hunter22", "0.0.0.0");
        accounts.create("Carol", "hunter22", "0.0.0.0");
        long bob = Logins.usernameToHash("Bob");
        Pg.exec(url, "INSERT INTO account_friends (account_id, ord, hash, name, former_name) SELECT id, 0, " + bob + ", 'Bob', ''"
                + " FROM accounts WHERE username = 'Alice'");
        Pg.exec(url, "INSERT INTO account_ignores (account_id, hash, nth, ord, former_hash) SELECT id, " + bob + ", 0, 0, 0 FROM accounts"
                + " WHERE username = 'Carol'");
        assertEquals("Mod Bob is not allowed", why(() -> accounts.rename("Bob", "Mod Bob", false, "", "operator")));
        assertEquals("The name \"carol\" is already in use.", why(() -> accounts.rename("Bob", "carol", false, "", "operator")));
        long robert = Logins.usernameToHash("Robert");
        String epochs = "SELECT s.epoch, (SELECT epoch FROM sessions t JOIN accounts j ON j.id = t.account_id WHERE j.username = 'Carol')"
                + " FROM sessions s JOIN accounts a ON a.id = s.account_id WHERE a.username = 'Alice'";
        try (Online _ = online(1, "Alice")) {
            String[] before = query(epochs).getFirst().split(" ");
            assertEquals(new Accounts.Rename("Bob", "Robert", 0, "Bob", false), accounts.rename("Bob", "Robert", false, "asked", "operator"));
            assertEquals(List.of(before[0] + " " + (Long.parseLong(before[1]) + 1)), query(epochs));
        }
        assertEquals(List.of(robert + " Robert Bob"), query("SELECT f.hash, f.name, f.former_name FROM account_friends f"));
        assertEquals(List.of(robert + " " + bob), query("SELECT hash, former_hash FROM account_ignores"));
        assertEquals(List.of("Robert Bob " + robert), query("SELECT username, former_name, username_hash FROM accounts WHERE username = 'Robert'"));
        assertEquals(List.of("Bob 0 " + NOW / 1000 + " operator asked"),
                query("SELECT former_name, change_type, changed_ws, changed_by, reason FROM account_former_names"));
        assertEquals(new Accounts.Rename("Robert", "ROBERT", 2, "Bob", false), accounts.rename("robert", "ROBERT", false, "", "operator"));
        assertEquals(new Accounts.Rename("ROBERT", "Rob", 1, "Bob", false), accounts.rename("ROBERT", "Rob", true, "offensive", "operator"));
        assertEquals(List.of("Rob Bob"), query("SELECT name, former_name FROM account_friends"));
        assertEquals(List.of("Bob 0", "Robert 2", "ROBERT 1"), query("SELECT former_name, change_type FROM account_former_names ORDER BY ord"));
        assertEquals(new Accounts.NameCheck("Bob", true, null), accounts.nameCheck("Bob"));
        assertEquals("0>-1 /Rob/Bob/10/v3/ban 0/was ROBERT/kick 0@0", changes().getLast());

        Pg.exec(url, "INSERT INTO clans (id, name, tag, leader, kick_setting, invite_setting, allow_search_join, version)"
                + " VALUES (1, 'Knights', 'KN', 'Carol', 1, 1, 2, 1)");
        Pg.exec(url, "INSERT INTO clan_members (clan_id, ord, account_id, username, rank) SELECT 1, 0, id, username, 1 FROM accounts"
                + " WHERE username = 'Carol'");
        assertEquals("Carol is in the clan Knights, which every clan world holds by name: they leave it before a rename",
                why(() -> accounts.rename("Carol", "Caroline", false, "", "operator")));
    }

    /** A lookup reads the account, its group, ban and mutes, its characters, former names and imports. */
    @Test
    void a_lookup_shows_the_account() throws Exception {
        accounts.create("Bob", "hunter22", "1.2.3.4");
        online(1, "Bob").close();
        accounts.setGroup("Bob", "3", false);
        accounts.mute("Bob", -1, true);
        accounts.ban("Bob", 30, "website");
        accounts.rename("Bob", "Robert", false, "", "operator");
        Accounts.Account a = accounts.lookup("robert");
        assertEquals("Robert", a.username());
        assertEquals("Bob", a.formerName());
        assertEquals(NOW / 1000, a.createdAt());
        assertEquals("1.2.3.4", a.creationIp());
        assertNull(a.session());
        assertEquals(3, a.group());
        assertEquals("Moderator", a.groupName());
        assertEquals(0, a.muteExpires());
        assertEquals(-1, a.globalMute());
        assertEquals(NOW + 1_800_000L, a.bannedUntil());
        assertEquals(1, a.characters().size());
        Accounts.Character c = a.characters().getFirst();
        assertEquals(Fixtures.AUTHENTIC, c.realm());
        assertEquals(List.of(String.valueOf(c.id())), query("SELECT id FROM characters"));
        assertEquals("Bob", a.formerNames().getFirst().name());
        assertFalse(a.recoveryQuestions());
        assertEquals(List.of(), a.imports());
    }

    /**
     * A website export through the importer's rules: imported under the old name or a chosen one, once ever; a reserved
     * or held name refused for the website to ask again; an export that does not verify refused.
     */
    @Test
    void an_export_imports_once_under_the_rules() throws Exception {
        byte[] zezima = Exports.export(dir, key, "Cabbage", Exports.zezima(77));
        Accounts.Imported in = accounts.importExport(zezima, null);
        assertEquals("Zezima", in.username());
        assertEquals(Fixtures.CABBAGE, in.entry().realm());
        Accounts.Refused again = assertThrows(Accounts.Refused.class, () -> accounts.importExport(zezima, "Zezima Two"));
        assertEquals(Accounts.Refusal.REPEAT, again.kind());
        assertTrue(again.getMessage().startsWith("refused at repeat: imported before"), again.getMessage());

        byte[] mod = Exports.export(dir, key, "Uranium", Exports.account(5, "Mod Steve", ", group_id", ", 3"));
        Accounts.Refused reserved = assertThrows(Accounts.Refused.class, () -> accounts.importExport(mod, null));
        assertEquals(Accounts.Refusal.RULES, reserved.kind());
        assertEquals("refused at name: Mod Steve is not allowed, and no other name was chosen", reserved.getMessage());
        assertEquals(Accounts.Refusal.TAKEN, refusal(() -> accounts.importExport(mod, "zezima")));
        Accounts.Imported steve = accounts.importExport(mod, "Steve");
        assertEquals("Steve", steve.username());
        assertTrue(steve.entry().warnings().contains("source group 3 (Moderator) imported as 10"), steve.entry().warnings().toString());
        assertEquals(List.of("Steve 10 Mod Steve"), query("SELECT a.username, u.rank, a.former_name FROM accounts a"
                + " JOIN users u ON u.id = a.user_id JOIN characters c ON c.account_id = a.id WHERE a.username = 'Steve'"));

        Accounts other = accounts(deployment, Exports.key(), dir);
        assertEquals(Accounts.Refusal.BAD_EXPORT, refusal(() -> other.importExport(Exports.export(dir, key, "Cabbage",
                Exports.account(9, "Someone", "", "")), null)));
        assertEquals(Accounts.Refusal.BAD_EXPORT, refusal(() -> accounts.importExport("not a zip".getBytes(), null)));
        assertNotNull(accounts.lookup("Zezima").imports().getFirst());
    }
}
