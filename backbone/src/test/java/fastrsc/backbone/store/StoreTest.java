package fastrsc.backbone.store;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertInstanceOf;
import static org.junit.jupiter.api.Assertions.assertNotEquals;
import static org.junit.jupiter.api.Assertions.assertThrows;
import static org.junit.jupiter.api.Assertions.assertTrue;

import fastrsc.backbone.Deployment;
import fastrsc.backbone.Fixtures;
import fastrsc.backbone.Pg;
import fastrsc.backbone.Rows;
import fastrsc.backbone.WorldNode;
import fastrsc.backbone.bus.Endpoint;
import fastrsc.server.market.AuctionStore;
import fastrsc.server.persist.CharacterRow;
import fastrsc.server.persist.CharacterStore;
import fastrsc.server.social.Backbone;
import java.sql.Connection;
import java.sql.ResultSet;
import java.sql.Statement;
import java.util.ArrayList;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.TreeMap;
import java.util.concurrent.CompletionException;
import org.junit.jupiter.api.AfterEach;
import org.junit.jupiter.api.BeforeEach;
import org.junit.jupiter.api.Test;

class StoreTest {

    private String url;
    private Deployment deployment;
    private WorldNode one;
    private PgCharacterStore store;

    @BeforeEach
    void up() {
        url = Pg.fresh();
        deployment = Fixtures.pg(url, "store test", Endpoint.Mode.STEPPED);
        one = deployment.register(1, "One", Fixtures.AUTHENTIC, false);
        store = new PgCharacterStore(one, Fixtures.defaults(), 4);
    }

    @AfterEach
    void down() {
        store.close();
        one.close();
        deployment.close();
    }

    /** A registration loads as made, a claim as stored, and each save loads back as saved, every field of it. */
    @Test
    void loads_what_was_saved() {
        CharacterRow made = store.create(Fixtures.registration("Alice", "pw")).join();
        assertEquals(Rows.describe(made), Rows.describe(store.load("alice").join().orElseThrow()));
        CharacterRow claimed = store.claim(made).join().orElseThrow();
        assertEquals(Rows.describe(made), Rows.describe(claimed));
        for (int round = 1; round <= 3; round++) {
            CharacterRow saved = Fixtures.played(claimed, round);
            store.save(saved).join();
            assertEquals(Rows.describe(saved), Rows.describe(store.load("alice").join().orElseThrow()));
        }
        assertEquals(List.of("Alice"), store.usernames().join());
        assertEquals(List.of(new Backbone.Account("Alice", "", 10)), store.accounts().join());
        assertEquals(1, store.registeredSince("10.0.0.1", 999).join());
        assertEquals(0, store.registeredSince("10.0.0.1", 1_000).join());
    }

    /**
     * The security rows: a second insert of either kind refused; a ban set, made for good and lifted; contact details
     * inserted once and updated.
     */
    @Test
    void the_store_keeps_the_security_rows() {
        store.create(Fixtures.registration("Alice", "pw")).join();
        fastrsc.server.persist.CharacterStore s = store;
        assertEquals(java.util.Optional.of(new fastrsc.server.persist.CharacterStore.LoginData("pw", "", 0)), s.loginData("alice").join());
        s.changePassword("alice", "h1", "pw", "").join();
        assertEquals(java.util.Optional.empty(), s.recovery("alice", false).join());
        fastrsc.server.persist.CharacterStore.Recovery r = new fastrsc.server.persist.CharacterStore.Recovery(
                List.of("q1", "q2", "q3", "q4", "q5"), List.of("a1", "a2", "a3", "a4", "a5"), 1000, "10.0.0.1", null, null);
        s.addRecovery("alice", r, false).join();
        s.addRecovery("alice", r, true).join();
        assertThrows(CompletionException.class, () -> s.addRecovery("alice", r, true).join());
        s.changePassword("alice", "h2", "h1", "pw").join();
        assertEquals("h2", s.loginData("Alice").join().orElseThrow().password());
        fastrsc.server.persist.CharacterStore.Recovery kept = s.recovery("alice", false).join().orElseThrow();
        assertEquals(List.of(r.questions(), r.answers(), 1000L, "10.0.0.1", "h1", "pw"),
                List.of(kept.questions(), kept.answers(), kept.dateSet(), kept.ipSet(), kept.previous(), kept.earlier()));
        assertEquals(null, s.recovery("alice", true).join().orElseThrow().previous());
        s.cancelRecoveryChange("alice").join();
        assertEquals(java.util.Optional.empty(), s.recovery("alice", true).join());
        assertEquals(1, s.addRecoveryAttempt("alice", 2000, "/10.0.0.1:5").join());
        assertEquals(2, s.addRecoveryAttempt("alice", 2001, "/10.0.0.1:6").join());
        s.setPassword("alice", "h3").join();
        assertEquals("h3", s.loginData("alice").join().orElseThrow().password());
        assertEquals(java.util.Optional.empty(), s.loginData("nobody").join());
        s.ban("alice", 5000).join();
        assertEquals(5000, s.loginData("alice").join().orElseThrow().banned());
        s.ban("alice", -1).join();
        assertEquals(-1, s.loginData("alice").join().orElseThrow().banned());
        s.ban("alice", 0).join();
        assertEquals(0, s.loginData("alice").join().orElseThrow().banned());
        assertEquals(java.util.Optional.empty(), s.contactDetails("alice").join());
        fastrsc.server.persist.CharacterStore.ContactDetails d = new fastrsc.server.persist.CharacterStore.ContactDetails(
                "Alice A", "AB1", "Land", "a@example.com", 3000, "10.0.0.1");
        s.putContactDetails("alice", d, false).join();
        assertEquals(java.util.Optional.empty(), s.contactDetails("alice").join(), "an update with no row touches nothing");
        s.putContactDetails("alice", d, true).join();
        assertThrows(CompletionException.class, () -> s.putContactDetails("alice", d, true).join());
        fastrsc.server.persist.CharacterStore.ContactDetails e = new fastrsc.server.persist.CharacterStore.ContactDetails(
                "Alice B", "AB2", "Land", "b@example.com", 3100, "10.0.0.2");
        s.putContactDetails("Alice", e, false).join();
        assertEquals(java.util.Optional.of(e), s.contactDetails("alice").join());
    }

    /**
     * The security changes: each row loads back with its event, wall seconds, IP and message, oldest first, under its
     * identity and the world that wrote it; and after a password change, recovery questions and contact details, no
     * column of the table holds a password, a hash or an answer, a deliberate deviation (design §2, U113): upstream's
     * message is the old and new hashes (PasswordChangeRequest.java:105-106).
     */
    @Test
    void the_security_changes_hold_no_hash_or_answer() throws Exception {
        store.create(Fixtures.registration("Alice", "secretpw")).join();
        store.create(Fixtures.registration("Bob", "pw")).join();
        CharacterStore s = store;
        assertEquals(List.of(), s.securityChanges("alice").join());
        List<String> secrets = new ArrayList<>(List.of("secretpw", "$2y$10$oldhash", "$2y$10$newhash", "$2y$10$earlier"));
        List<String> answers = new ArrayList<>();
        for (int i = 1; i <= 5; i++) {
            answers.add("$2y$10$answer" + i);
        }
        secrets.addAll(answers);
        s.changePassword("alice", "$2y$10$oldhash", "secretpw", "$2y$10$earlier").join();
        CharacterStore.Recovery questions = new CharacterStore.Recovery(List.of("q1", "q2", "q3", "q4", "q5"), answers, 1000, "10.0.0.1",
                null, null);
        s.addRecovery("alice", questions, false).join();
        s.changePassword("alice", "$2y$10$newhash", "$2y$10$oldhash", "secretpw").join();
        List<CharacterStore.SecurityChange> made = List.of(
                new CharacterStore.SecurityChange("pass_change", 1000, "10.0.0.1", "Password changed"),
                new CharacterStore.SecurityChange("recovery_change", 1001, "10.0.0.2", "Added questions/answers {Alice}"),
                new CharacterStore.SecurityChange("recovery_change", 1002, "10.0.0.2", "Player canceled pending request"),
                new CharacterStore.SecurityChange("contact_change", 1003, "10.0.0.3", ""));
        for (CharacterStore.SecurityChange change : made) {
            s.addSecurityChange("alice", change).join();
        }
        assertEquals(made, s.securityChanges("Alice").join());
        assertEquals(List.of(), s.securityChanges("bob").join(), "another account's are its own");
        assertThrows(CompletionException.class, () -> s.addSecurityChange("nobody", made.getFirst()).join());
        List<String> rows = new ArrayList<>();
        try (Connection c = deployment.db().connection();
                Statement st = c.createStatement();
                ResultSet rs = st.executeQuery("SELECT c.*, i.username FROM security_events c"
                        + " JOIN accounts i ON i.id = c.account_id ORDER BY c.id")) {
            int columns = rs.getMetaData().getColumnCount();
            List<String> names = new ArrayList<>();
            for (int k = 1; k <= columns; k++) {
                names.add(rs.getMetaData().getColumnName(k));
            }
            assertEquals(List.of("id", "account_id", "world", "event", "at_ws", "ip", "message", "username"), names);
            while (rs.next()) {
                StringBuilder row = new StringBuilder();
                for (int k = 3; k <= columns; k++) {
                    row.append(k == 3 ? "" : "|").append(rs.getString(k));
                }
                rows.add(row.toString());
                for (int k = 1; k <= columns; k++) {
                    String value = String.valueOf(rs.getString(k));
                    for (String secret : secrets) {
                        assertTrue(!value.contains(secret), names.get(k - 1) + " holds " + secret + ": " + value);
                    }
                    assertTrue(!value.contains("$2"), names.get(k - 1) + " holds a bcrypt hash: " + value);
                }
            }
        }
        assertEquals(List.of("1|pass_change|1000|10.0.0.1|Password changed|Alice",
                "1|recovery_change|1001|10.0.0.2|Added questions/answers {Alice}|Alice",
                "1|recovery_change|1002|10.0.0.2|Player canceled pending request|Alice",
                "1|contact_change|1003|10.0.0.3||Alice"), rows);
    }

    /**
     * A save rewrites the character's one row, and of its other rows only those that changed since the last one (here a
     * preset's): the bank's and the others keep the transaction that wrote them.
     */
    @Test
    void a_save_writes_only_what_changed() throws Exception {
        CharacterRow row = store.claim(store.create(Fixtures.registration("Bob", "pw")).join()).join().orElseThrow();
        CharacterRow played = Fixtures.played(row, 1);
        store.save(played).join();
        Map<String, Long> before = writers(row.id());
        List<CharacterRow.Slot> inv = new ArrayList<>(played.inventory());
        inv.set(2, new CharacterRow.Slot(2, 999, 7, false, false));
        Map<String, Object> cache = new TreeMap<>(played.cache());
        cache.put("tutorial", 2);
        Map<Integer, Integer> quests = new LinkedHashMap<>(played.quests());
        quests.put(2, 5);
        List<CharacterRow.Preset> presets = new ArrayList<>(played.presets());
        presets.set(1, new CharacterRow.Preset(List.of(presets.get(1).inventory().get(0), new CharacterRow.Slot(3, 546, 3, true, false)),
                presets.get(1).equipment()));
        CharacterRow next = with(played, inv, cache, quests, presets);
        store.save(next).join();
        assertEquals(List.of("character", "preset:1"), rewritten(before, writers(row.id())));
        assertEquals(Rows.describe(next), Rows.describe(store.load("Bob").join().orElseThrow()));
    }

    /**
     * A save with no presets, a world's without {@code want_bank_presets}, leaves the stored ones as they are, as upstream's
     * save there writes none (GameDatabase.java:895-897); a later save with them changes only what differs.
     */
    @Test
    void a_save_without_presets_leaves_the_stored_ones() throws Exception {
        CharacterRow row = store.claim(store.create(Fixtures.registration("Cid", "pw")).join()).join().orElseThrow();
        CharacterRow played = Fixtures.played(row, 1);
        store.save(played).join();
        Map<String, Long> before = writers(row.id());
        store.save(with(played, played.inventory(), played.cache(), played.quests(), null)).join();
        assertEquals(List.of("character"), rewritten(before, writers(row.id())));
        assertEquals(played.presets().toString(), store.load("cid").join().orElseThrow().presets().toString());
        store.save(with(played, played.inventory(), played.cache(), played.quests(), CharacterRow.noPresets(2))).join();
        assertEquals(CharacterRow.noPresets(2).toString(), store.load("cid").join().orElseThrow().presets().toString());
        assertEquals(List.of(), writers(row.id()).keySet().stream().filter(k -> k.startsWith("preset:")).toList(), "emptied");
    }

    private static CharacterRow with(CharacterRow r, List<CharacterRow.Slot> inv, Map<String, Object> cache, Map<Integer, Integer> quests,
            List<CharacterRow.Preset> presets) {
        return new CharacterRow(r.id(), r.username(), r.password(), r.groupId(), r.x(), r.y(), r.createdAt(), r.lastLogin(), r.lastIp(),
                r.fatigue(), r.combatStyle(), r.questPoints(), r.level(), r.maxLevel(), r.xp(), inv, r.equipment(), r.bank(), cache, quests,
                r.kills(), r.appearance(), r.counts(), r.settings(), r.ironMan(), r.friends(), r.ignores(), presets);
    }

    /** The rows present in both whose writing transaction moved, and those made since, in key order. */
    private static List<String> rewritten(Map<String, Long> before, Map<String, Long> after) {
        List<String> out = new ArrayList<>();
        for (Map.Entry<String, Long> e : after.entrySet()) {
            if (!e.getValue().equals(before.get(e.getKey()))) {
                out.add(e.getKey());
            }
        }
        return out;
    }

    /** Each row's writing transaction, by what the row is. */
    private Map<String, Long> writers(long id) throws Exception {
        Map<String, Long> out = new TreeMap<>();
        try (Connection c = deployment.db().connection(); Statement s = c.createStatement()) {
            String[] queries = {
                "SELECT 'character', xmin::text::bigint FROM characters WHERE id = " + id,
                "SELECT 'bank', xmin::text::bigint FROM character_banks WHERE character_id = " + id,
                "SELECT 'preset:' || preset, xmin::text::bigint FROM character_presets WHERE character_id = " + id,
                "SELECT 'friend:' || f.hash, f.xmin::text::bigint FROM account_friends f JOIN characters c ON c.account_id = f.account_id"
                        + " WHERE c.id = " + id,
                "SELECT 'ignore:' || f.hash, f.xmin::text::bigint FROM account_ignores f JOIN characters c ON c.account_id = f.account_id"
                        + " WHERE c.id = " + id,
            };
            for (String q : queries) {
                try (ResultSet rs = s.executeQuery(q)) {
                    while (rs.next()) {
                        out.put(rs.getString(1), rs.getLong(2));
                    }
                }
            }
            c.commit();
        }
        return out;
    }

    /** A save without a claim, or after the claim was released, is refused and writes nothing. */
    @Test
    void a_save_needs_the_session() {
        CharacterRow made = store.create(Fixtures.registration("Carol", "pw")).join();
        CompletionException e = assertThrows(CompletionException.class, () -> store.save(Fixtures.played(made, 1)).join());
        assertInstanceOf(fastrsc.server.persist.SessionLost.class, e.getCause());
        CharacterRow held = store.claim(made).join().orElseThrow();
        store.saveAndRelease(Fixtures.played(held, 2)).join();
        e = assertThrows(CompletionException.class, () -> store.save(Fixtures.played(held, 3)).join());
        assertInstanceOf(fastrsc.server.persist.SessionLost.class, e.getCause());
        assertEquals(122, store.load("Carol").join().orElseThrow().x());
    }

    /**
     * The join's login stamp (World.java:678) and a cache write (PlayerService.java:440) each change only their own columns,
     * and a later save, compared with the image, writes neither again.
     */
    @Test
    void the_login_stamp_and_a_cache_write_change_only_their_rows() throws Exception {
        CharacterRow held = store.claim(store.create(Fixtures.registration("Gina", "pw")).join()).join().orElseThrow();
        store.stampLogin(held.id(), 1_234_567L, "10.0.0.7").join();
        CharacterRow stamped = store.load("Gina").join().orElseThrow();
        assertEquals(1_234_567L, stamped.lastLogin());
        assertEquals("10.0.0.7", stamped.lastIp());
        assertEquals(held.x(), stamped.x());
        Map<String, Object> cache = new TreeMap<>(stamped.cache());
        cache.put("pair_token", "abc");
        store.saveCache(held.id(), cache).join();
        CharacterRow cached = store.load("Gina").join().orElseThrow();
        assertEquals("abc", cached.cache().get("pair_token"));
        assertEquals(stamped.questPoints(), cached.questPoints());
        assertEquals(1_234_567L, cached.lastLogin());
    }

    /**
     * A login's former-name lookups (LoginRequest.java:176-199): the account an inappropriate or released change took a
     * name from, by its latest such change, ignoring case; and the account whose former name is a released one's.
     */
    @Test
    void former_names_lead_to_their_accounts() throws Exception {
        store.create(Fixtures.registration("Henry", "pw")).join();
        store.create(Fixtures.registration("Ivy", "pw")).join();
        assertTrue(store.involuntaryChange("Rude Name").join().isEmpty());
        assertTrue(store.loginDataByFormerName("$Old Name").join().isEmpty());
        try (Connection c = deployment.db().connection(); Statement s = c.createStatement()) {
            s.executeUpdate("INSERT INTO account_former_names (account_id, ord, former_name, change_type, changed_ws, changed_by, reason)"
                    + " SELECT id, 0, 'Rude Name', 1, 100, 'mod', 'rude' FROM accounts WHERE username = 'Henry'");
            s.executeUpdate("INSERT INTO account_former_names (account_id, ord, former_name, change_type, changed_ws, changed_by, reason)"
                    + " SELECT id, 0, 'Rude Name', 3, 200, 'mod', 'released' FROM accounts WHERE username = 'Ivy'");
            s.executeUpdate("INSERT INTO account_former_names (account_id, ord, former_name, change_type, changed_ws, changed_by, reason)"
                    + " SELECT id, 1, 'Chosen', 0, 300, 'Ivy', 'voluntary' FROM accounts WHERE username = 'Ivy'");
            s.executeUpdate("UPDATE accounts SET former_name = '$Old Name' WHERE username = 'Ivy'");
            c.commit();
        }
        assertEquals(new fastrsc.server.persist.CharacterStore.FormerNameChange("Ivy", 3), store.involuntaryChange("rude name").join().orElseThrow());
        assertTrue(store.involuntaryChange("Chosen").join().isEmpty(), "a voluntary change leads nowhere");
        fastrsc.server.persist.CharacterStore.FormerNameLogin released = store.loginDataByFormerName("$old name").join().orElseThrow();
        assertEquals("Ivy", released.username());
        assertEquals(store.loginData("Ivy").join().orElseThrow(), released.data());
    }

    /** One username across the deployment: taken whatever its case, and taken by any name with the same hash. */
    @Test
    void usernames_are_unique_across_the_deployment() {
        store.create(Fixtures.registration("Dave Smith", "pw")).join();
        WorldNode two = deployment.register(2, "Two", Fixtures.CABBAGE, false);
        try (PgCharacterStore cabbage = new PgCharacterStore(two, Fixtures.defaults(), 2)) {
            for (String name : List.of("dave smith", "DAVE SMITH", "dave_smith")) {
                CompletionException e = assertThrows(CompletionException.class,
                        () -> cabbage.create(Fixtures.registration(name, "pw")).join());
                assertInstanceOf(PgCharacterStore.NameTaken.class, e.getCause());
            }
        } finally {
            two.close();
        }
    }

    /**
     * A realm's first boot makes its new character for every account made before it, as a registration there makes it:
     * stored, never logged in, made when the account was, with the identity's own socials; a later boot makes none, and
     * from then on the two characters are apart.
     */
    @Test
    void a_realms_boot_makes_its_character_for_every_account_without_one() {
        CharacterRow home = store.claim(store.create(Fixtures.registration("Erin", "secret")).join()).join().orElseThrow();
        store.saveAndRelease(Fixtures.played(home, 4)).join();
        assertEquals(1, Pg.one(url, "SELECT count(*) FROM characters"));
        WorldNode two = deployment.register(2, "Two", Fixtures.CABBAGE, false);
        try (PgCharacterStore cabbage = new PgCharacterStore(two, Fixtures.defaults(), 2)) {
            CharacterRow first = cabbage.load("erin").join().orElseThrow();
            assertNotEquals(0, first.id());
            assertNotEquals(home.id(), first.id());
            assertEquals("secret", first.password());
            assertEquals(216, first.x());
            assertEquals(0, first.lastLogin());
            assertEquals(1_000, first.createdAt());
            assertEquals(CharacterRows.NEW_APPEARANCE, first.appearance());
            assertEquals(List.of(), first.inventory());
            assertEquals(home.username(), first.username());
            assertEquals(Fixtures.played(home, 4).friends(), first.friends());
            assertEquals("10.0.0.1", Pg.text(url, "SELECT creation_ip FROM characters WHERE id = " + first.id()));
            CharacterRow made = cabbage.claim(first).join().orElseThrow();
            assertEquals(first.id(), made.id());
            assertEquals(List.of("Erin"), cabbage.usernames().join());
            cabbage.saveAndRelease(Fixtures.played(made, 9)).join();
            assertEquals(124, store.load("Erin").join().orElseThrow().x());
            assertEquals(129, cabbage.load("Erin").join().orElseThrow().x());
        } finally {
            two.close();
        }
        WorldNode again = deployment.register(3, "Three", Fixtures.CABBAGE, false);
        try (PgCharacterStore cabbage = new PgCharacterStore(again, Fixtures.defaults(), 2)) {
            assertEquals(129, cabbage.load("Erin").join().orElseThrow().x());
            assertEquals(1, Pg.one(url, "SELECT count(*) FROM accounts"));
            assertEquals(2, Pg.one(url, "SELECT count(*) FROM characters"));
        } finally {
            again.close();
        }
    }

    /**
     * Once every realm has booted, a registration in one makes the account's character in each: the other realm's as a
     * registration there makes it, and its worlds are told of it for their staff index.
     */
    @Test
    void a_registration_makes_the_accounts_character_in_every_realm() {
        WorldNode two = deployment.register(2, "Two", Fixtures.CABBAGE, false);
        try (PgCharacterStore cabbage = new PgCharacterStore(two, Fixtures.defaults(), 2)) {
            CharacterRow home = store.create(Fixtures.registration("Gil", "pw")).join();
            CharacterRow there = cabbage.load("Gil").join().orElseThrow();
            assertNotEquals(home.id(), there.id());
            assertEquals(Rows.describe(home), Rows.describe(there));
            assertEquals(Pg.text(url, "SELECT creation_ip FROM characters WHERE id = " + home.id()),
                    Pg.text(url, "SELECT creation_ip FROM characters WHERE id = " + there.id()));
            assertEquals(2, Pg.one(url, "SELECT count(*) FROM characters"));
        } finally {
            two.close();
        }
    }

    /** A realm without a first login's defaults does not load an identity that has no character there. */
    @Test
    void without_defaults_another_realms_identity_does_not_load() {
        store.create(Fixtures.registration("Frank", "pw")).join();
        WorldNode two = deployment.register(2, "Two", Fixtures.CABBAGE, false);
        try (PgCharacterStore cabbage = new PgCharacterStore(two, null, 2)) {
            assertTrue(cabbage.load("Frank").join().isEmpty());
            List<Backbone.Account> accounts = cabbage.accounts().join();
            assertEquals(List.of(new Backbone.Account("Frank", "", 10)), accounts);
        } finally {
            two.close();
        }
    }
}
