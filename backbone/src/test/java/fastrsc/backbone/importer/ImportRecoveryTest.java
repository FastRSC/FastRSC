package fastrsc.backbone.importer;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertThrows;
import static org.junit.jupiter.api.Assertions.assertTrue;

import fastrsc.backbone.Deployment;
import fastrsc.backbone.Fixtures;
import fastrsc.backbone.Pg;
import fastrsc.backbone.WorldNode;
import fastrsc.backbone.store.PgCharacterStore;
import fastrsc.server.persist.CharacterStore;
import java.nio.file.Path;
import java.sql.Connection;
import java.sql.ResultSet;
import java.sql.Statement;
import java.util.ArrayList;
import java.util.List;
import java.util.Map;
import java.util.Optional;
import org.junit.jupiter.api.AfterEach;
import org.junit.jupiter.api.BeforeEach;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

/**
 * Upstream's recovery questions, their pending change, contact details, recovery attempts and security change rows into
 * the account's tables (V25), on {@link ImporterTest}'s upstream-schema SQLite fixture: carried when the realm's
 * {@code account_recovery} is on, or {@code import_account_recovery} says so, and never otherwise.
 */
class ImportRecoveryTest {

    /** Every row of the four tables, one count. */
    static final String RECOVERY_ROWS = "SELECT (SELECT count(*) FROM account_recovery) + (SELECT count(*) FROM account_contact_details)"
            + " + (SELECT count(*) FROM account_recovery_attempts) + (SELECT count(*) FROM account_security_changes)";

    @TempDir
    Path dir;
    private UpstreamDb db;
    private Deployment deployment;

    @BeforeEach
    void up() throws Exception {
        db = UpstreamFixture.create(dir.resolve("uranium.db"), true);
        ImporterTest.zezima(db, 1);
        deployment = ImporterTest.takenName(Pg.fresh());
    }

    @AfterEach
    void down() {
        // none when the set-up stopped at a missing input
        if (deployment != null) {
            deployment.close();
        }
    }

    private ImportReport.Entry importZezima(UpstreamDb from, String server, ImportPolicy policy, Map<String, Importer.Realm> realms,
            NameChooser names) throws Exception {
        try (UpstreamSchema src = from.open()) {
            return new Importer(deployment, policy, realms).importNamed(src, 1, Importer.Source.database(server, ImporterTest.EXPORTED),
                    names);
        }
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

    /**
     * Each table comes over into the account's: the recovery questions with the two passwords before, as stored, the
     * answers still hashed; the contact details; the recovery attempts in their order, the newest the one
     * {@code lastRecoveryTryId} named; the security change rows in their order, from world 0, without the hashes their
     * messages held, a deliberate deviation (design §2, U113). A world's store reads them as its own.
     */
    @Test
    void each_table_comes_over_into_the_accounts() throws Exception {
        ImportReport.Entry z = importZezima(db, "Uranium", ImporterTest.uranium(), ImporterTest.realms(), NameChooser.OLD_NAME);
        assertEquals(ImportReport.Outcome.IMPORTED, z.outcome(), z.toString());
        String account = "SELECT id FROM accounts WHERE username = 'Zezima'";
        assertEquals(List.of("false {q1,q2,q3,q4,q5} {a1,a2,a3,a4,a5} 1690000000 1.2.3.4 $2y$10$prev "),
                query("SELECT pending, questions, answers, set_ws, set_ip, previous_pass, earlier_pass FROM account_recovery"
                        + " WHERE NOT pending AND account_id = (" + account + ")"));
        assertEquals(List.of("Zez Ima AB1 Land z@example.com 1691000000 1.2.3.6"), query("SELECT full_name, zip_code, country, email,"
                + " modified_ws, ip FROM account_contact_details WHERE account_id = (" + account + ")"));
        assertEquals(List.of("Zezima 1692000000 /1.2.3.7:5", "Zezima 1693000000 /1.2.3.7:6"), query("SELECT username, at_ws, ip"
                + " FROM account_recovery_attempts WHERE account_id = (" + account + ") ORDER BY id"));
        assertEquals(List.of("0 pass_change 1689000000 1.2.3.4 Password changed",
                "0 recovery_change 1689500000 1.2.3.4 Added questions/answers {Zezima}",
                "0 recovery_change 1690000000 1.2.3.4 Added questions/answers {Zezima}",
                "0 recovery_change 1690500000 1.2.3.4 Player canceled pending request",
                "0 contact_change 1691000000 1.2.3.6 ",
                "0 pass_change 1693000000 /1.2.3.7:6 (@Recovery) Password changed"), query("SELECT world, event, at_ws, ip, message"
                + " FROM account_security_changes WHERE account_id = (" + account + ") ORDER BY id"));
        assertTrue(z.warnings().contains("security changes: 3 messages carried without the hashes they held (U113)"),
                z.warnings().toString());

        WorldNode node = deployment.register(2, "Two", Fixtures.RADIUM, false);
        try (PgCharacterStore store = new PgCharacterStore(node, Fixtures.defaults(), 1)) {
            CharacterStore.ForRecovery read = store.forRecovery("zezima").join().orElseThrow();
            assertEquals(new CharacterStore.Recovery(List.of("q1", "q2", "q3", "q4", "q5"), List.of("a1", "a2", "a3", "a4", "a5"),
                    1_690_000_000L, "1.2.3.4", "$2y$10$prev", ""), read.recovery().orElseThrow());
            assertEquals(Optional.of(new CharacterStore.ContactDetails("Zez Ima", "AB1", "Land", "z@example.com", 1_691_000_000L,
                    "1.2.3.6")), store.contactDetails("zezima").join());
            assertEquals(6, store.securityChanges("zezima").join().size());
        } finally {
            node.close();
        }
    }

    /**
     * A security change of an event upstream does not write ({@code SecurityChangeLog.ChangeEvent}, SecurityChangeLog.java:59-62)
     * has no place in the account's rows, which take those three alone: it is kept aside.
     */
    @Test
    void a_security_change_of_another_event_is_kept_aside() throws Exception {
        db.exec("INSERT INTO player_security_changes (playerID, eventAlias, date, ip, message) VALUES (1, 'name_change', 1694000000,"
                + " '1.2.3.4', 'by staff')");
        ImportReport.Entry z = importZezima(db, "Uranium", ImporterTest.uranium(), ImporterTest.realms(), NameChooser.OLD_NAME);
        assertEquals(List.of("6"), query("SELECT count(*) FROM account_security_changes"));
        assertEquals(List.of("name_change 1694000000 by staff"), query("SELECT row_data->>'eventAlias', row_data->>'date',"
                + " row_data->>'message' FROM import_leftovers WHERE source_table = 'player_security_changes' AND import_id = " + z.importId()));
        assertTrue(z.warnings().contains("security changes of an event upstream does not write kept aside: 1"), z.warnings().toString());
    }

    /**
     * A pending change of the questions comes over as the account's pending row, without the passwords before, which
     * stay with the questions: the welcome box counts its days (ActionSender.java:1111-1123), and a cancel removes it
     * alone.
     */
    @Test
    void a_pending_change_comes_over_pending() throws Exception {
        importZezima(db, "Uranium", ImporterTest.uranium(), ImporterTest.realms(), NameChooser.OLD_NAME);
        assertEquals(List.of("true {n1,n2,n3,n4,n5} {b1,b2,b3,b4,b5} 1699000000 1.2.3.5  "), query("SELECT pending, questions, answers,"
                + " set_ws, set_ip, previous_pass, earlier_pass FROM account_recovery WHERE pending"));
        WorldNode node = deployment.register(2, "Two", Fixtures.RADIUM, false);
        try (PgCharacterStore store = new PgCharacterStore(node, Fixtures.defaults(), 1)) {
            assertEquals(Optional.of(new CharacterStore.Recovery(List.of("n1", "n2", "n3", "n4", "n5"), List.of("b1", "b2", "b3", "b4", "b5"),
                    1_699_000_000L, "1.2.3.5", null, null)), store.recovery("zezima", true).join());
            assertEquals(1_699_000_000L, store.load("zezima").join().orElseThrow().recoveryChangeSet());
            store.cancelRecoveryChange("zezima").join();
            assertEquals(Optional.empty(), store.recovery("zezima", true).join());
            assertEquals("$2y$10$prev", store.recovery("zezima", false).join().orElseThrow().previous());
        } finally {
            node.close();
        }
    }

    /**
     * Each import makes its own account and user, as it makes them for the password: two sources' players of one name
     * never become one account, so their recovery rows never meet. The second is refused at "name" with its old name
     * held, the first account's rows untouched; named anew, it is an account of its own holding its own rows alone.
     */
    @Test
    void two_sources_players_of_one_name_keep_their_own_recovery_rows() throws Exception {
        importZezima(db, "Uranium", ImporterTest.uranium(), ImporterTest.realms(), NameChooser.OLD_NAME);
        UpstreamDb cabbage = UpstreamFixture.create(dir.resolve("cabbage.db"), true);
        UpstreamFixture.account(cabbage, 1, "Zezima", "", "",
                "INSERT INTO player_recovery (playerID, username, question1, answer1, question2, answer2, question3, answer3, question4,"
                        + " answer4, question5, answer5, date_set, ip_set, previous_pass) VALUES (1, 'Zezima', 'c1', 'x1', 'c2', 'x2',"
                        + " 'c3', 'x3', 'c4', 'x4', 'c5', 'x5', 1695000000, '5.6.7.8', '$2y$10$cabbageprev')",
                "INSERT INTO player_contact_details (playerID, username, fullname, zipCode, country, email, date_modified, ip)"
                        + " VALUES (1, 'Zezima', 'Other Zez', 'CD2', 'Elsewhere', 'other@example.com', 1695000001, '5.6.7.8')",
                "INSERT INTO player_security_changes (playerID, eventAlias, date, ip, message) VALUES (1, 'contact_change',"
                        + " 1695000001, '5.6.7.8', '')");
        ImportPolicy both = ImportPolicy.builder().realms(Map.of("uranium", Fixtures.RADIUM, "cabbage", Fixtures.KIMCHI)).build();
        String before = String.join("|", query(RECOVERY_ROWS));

        ImportReport.Entry held = importZezima(cabbage, "Cabbage", both, ImporterTest.realms(), NameChooser.OLD_NAME);
        assertEquals("name", held.hook());
        assertEquals("Zezima is taken, and no other name was chosen", held.why());
        assertEquals(before, String.join("|", query(RECOVERY_ROWS)));

        ImportReport.Entry named = importZezima(cabbage, "Cabbage", both, ImporterTest.realms(),
                (c, refused) -> refused == null ? c.username() : "Zezima C");
        assertEquals(ImportReport.Outcome.IMPORTED, named.outcome(), named.toString());
        assertEquals(List.of("Zezima q1 $2y$10$prev Zez Ima 6 2", "Zezima C c1 $2y$10$cabbageprev Other Zez 1 0"), query("SELECT a.username,"
                + " r.questions[1], r.previous_pass, d.full_name, (SELECT count(*) FROM account_security_changes s WHERE s.account_id = a.id),"
                + " (SELECT count(*) FROM account_recovery_attempts t WHERE t.account_id = a.id) FROM accounts a JOIN account_recovery r"
                + " ON r.account_id = a.id AND NOT r.pending JOIN account_contact_details d ON d.account_id = a.id ORDER BY a.username"));
        assertEquals(List.of("2"), query("SELECT count(DISTINCT user_id) FROM accounts WHERE username IN ('Zezima', 'Zezima C')"));
    }

    /**
     * With the realm's {@code account_recovery} off nothing of them is written and nothing kept aside, the report naming
     * what stayed behind, a deliberate deviation (design §2, D-security-details-unkept); {@code import_account_recovery}
     * carries them or not whatever the realm's setting.
     */
    @Test
    void nothing_is_carried_with_account_recovery_off() throws Exception {
        ImportReport.Entry off = importZezima(db, "Uranium", ImporterTest.uranium(), ImporterTest.realms(false), NameChooser.OLD_NAME);
        assertEquals(ImportReport.Outcome.IMPORTED, off.outcome(), off.toString());
        assertEquals(List.of("0"), query(RECOVERY_ROWS));
        assertEquals(List.of(), query("SELECT source_table FROM import_leftovers WHERE source_table LIKE 'player_%' OR source_table"
                + " = 'recovery_attempts'"));
        assertTrue(off.warnings().contains("not carried, account_recovery off: recovery questions, a pending change of them, contact"
                + " details, 2 recovery attempts, 6 security changes"), off.warnings().toString());

        java.util.Properties p = new java.util.Properties();
        p.setProperty("import_account_recovery", "false");
        ImportPolicy never = ImportPolicy.configured(Map.of("uranium", Fixtures.RADIUM), p);
        UpstreamFixture.account(db, 2, "Second", "", "",
                "INSERT INTO player_contact_details (playerID, username, fullname, zipCode, country, email, date_modified, ip)"
                        + " VALUES (2, 'Second', 'Sec Ond', 'EF3', 'Land', NULL, 1696000000, '1.1.1.1')");
        try (UpstreamSchema src = db.open()) {
            ImportReport.Entry e = new Importer(deployment, never, ImporterTest.realms(true)).importNamed(src, 2,
                    Importer.Source.database("Uranium", ImporterTest.EXPORTED), NameChooser.OLD_NAME);
            assertEquals(ImportReport.Outcome.IMPORTED, e.outcome(), e.toString());
        }
        assertEquals(List.of("0"), query(RECOVERY_ROWS));

        p.setProperty("import_account_recovery", "TRUE");
        ImportPolicy always = ImportPolicy.configured(Map.of("uranium", Fixtures.RADIUM), p);
        UpstreamFixture.account(db, 3, "Third", "", "",
                "INSERT INTO player_contact_details (playerID, username, fullname, zipCode, country, email, date_modified, ip)"
                        + " VALUES (3, 'Third', 'Thi Rd', 'GH4', 'Land', NULL, 1697000000, '1.2.3.9')");
        try (UpstreamSchema src = db.open()) {
            new Importer(deployment, always, ImporterTest.realms(false)).importNamed(src, 3,
                    Importer.Source.database("Uranium", ImporterTest.EXPORTED), NameChooser.OLD_NAME);
        }
        assertEquals(List.of("Third Thi Rd null"), query("SELECT a.username, d.full_name, d.email FROM account_contact_details d"
                + " JOIN accounts a ON a.id = d.account_id"));

        assertEquals(Optional.empty(), ImportPolicy.configured(Map.of(), new java.util.Properties()).accountRecovery());
        p.setProperty("import_account_recovery", "yes");
        assertThrows(IllegalArgumentException.class, () -> ImportPolicy.configured(Map.of(), p));
    }
}
