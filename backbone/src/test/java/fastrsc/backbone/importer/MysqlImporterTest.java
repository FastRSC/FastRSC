package fastrsc.backbone.importer;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertThrows;
import static org.junit.jupiter.api.Assertions.assertTrue;

import fastrsc.backbone.Deployment;
import fastrsc.backbone.Fixtures;
import fastrsc.backbone.Pg;
import fastrsc.server.login.Logins;
import java.nio.file.Path;
import java.sql.Connection;
import java.sql.ResultSet;
import java.sql.SQLException;
import java.sql.Statement;
import java.util.ArrayList;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.TreeMap;
import java.util.concurrent.CompletableFuture;
import java.util.concurrent.CyclicBarrier;
import org.junit.jupiter.api.AfterEach;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

/**
 * The importer's MySQL path on a real server (design §9): upstream's own MySQL schema, add-ons and patches on MariaDB
 * 11.4 ({@link UpstreamMysql}), read by {@link UpstreamSchema#mysql}. The same accounts imported from it and from
 * upstream's SQLite schema make the same rows; the import's rules hold on it; and what only MySQL holds reads as
 * upstream's server reads it.
 */
class MysqlImporterTest {

    @TempDir
    Path dir;
    private final List<Deployment> deployments = new ArrayList<>();

    @AfterEach
    void down() {
        deployments.forEach(Deployment::close);
    }

    private Deployment deployment() {
        Deployment d = ImporterTest.takenName(Pg.fresh());
        deployments.add(d);
        return d;
    }

    private static ImportReport importAll(Deployment d, UpstreamDb db, ImportPolicy policy, NameChooser names, String server)
            throws Exception {
        try (UpstreamSchema src = db.open()) {
            return new Importer(d, policy, ImporterTest.realms()).importAll(src, Importer.Source.database(server,
                    ImporterTest.EXPORTED), names);
        }
    }

    /** Each account's outcome by name: "imported", or the hook that refused it. */
    private static Map<String, String> outcomes(ImportReport r) {
        Map<String, String> out = new LinkedHashMap<>();
        for (ImportReport.Entry e : r.entries()) {
            out.put(e.candidate().username().isEmpty() ? "#" + e.candidate().sourceAccount() : e.candidate().username(),
                    e.outcome() == ImportReport.Outcome.IMPORTED ? "imported" : e.hook());
        }
        return out;
    }

    // ---- the accounts ----

    /** The round trip's accounts, seeded alike into either database: ImporterTest's, then the edges below. */
    static void roundTripAccounts(UpstreamDb db) throws Exception {
        ImporterTest.accounts(db);
        nullFields(db, 7);
        UpstreamFixture.account(db, 8, "Null Group", ", group_id", ", NULL");
        bigBank(db, 9);
        unicode(db, 10);
        UpstreamFixture.account(db, 11, "Too Many", "", "",
                "INSERT INTO itemstatuses (itemID, catalogID, amount, noted, wielded) VALUES (9101, 10, 3000000000, 0, 0)",
                "INSERT INTO invitems (playerID, itemID, slot) VALUES (11, 9101, 0)");
    }

    /** NULL in every column of upstream's that allows one and the reader reads (core.sql:250-298 and the rest). */
    static void nullFields(UpstreamDb db, int id) throws Exception {
        String columns = ", x, y, fatigue, combatstyle, block_chat, block_private, block_trade, block_duel, cameraauto, onemouse,"
                + " soundoff, haircolour, topcolour, trousercolour, skincolour, headsprite, bodysprite, male, login_date, login_ip, deaths,"
                + " quest_points";
        UpstreamFixture.account(db, id, "Null Fields", columns, ", NULL".repeat(22),
                "INSERT INTO quests (playerID, id, stage) VALUES (" + id + ", 3, NULL), (" + id + ", NULL, 2)",
                "INSERT INTO npckills (npcID, playerID, killCount) VALUES (NULL, " + id + ", 5), (4, " + id + ", NULL)",
                "INSERT INTO player_contact_details (playerID, username, fullname, zipCode, country, email, date_modified, ip) VALUES ("
                        + id + ", 'Null Fields', NULL, NULL, NULL, NULL, 1691000000, NULL)",
                "INSERT INTO player_recovery (playerID, username, question1, answer1, date_set, ip_set, previous_pass, earlier_pass)"
                        + " VALUES (" + id + ", 'Null Fields', 'q1', 'a1', 1690000000, NULL, NULL, NULL)",
                "INSERT INTO player_change_recovery (playerID, username, question1, answer1, date_set, ip_set) VALUES (" + id
                        + ", 'Null Fields', 'n1', 'b1', 1699000000, NULL)",
                "INSERT INTO capped_experience (playerID) VALUES (" + id + ")",
                "INSERT INTO ironman (playerID) VALUES (" + id + ")");
    }

    static final int BANK_SLOTS = 1_200;

    /**
     * A bank of 1,200 slots (add_bank_presets.sql sets bank_size to 2,000), the first stack at the most an int holds,
     * item ids past an int (2023_12_23_change_itemid_to_bigint.sql), written in reverse slot order; equipment ids past a
     * signed int, which equipped's {@code int(10) UNSIGNED} still holds (add_equipment_tab.sql).
     */
    static void bigBank(UpstreamDb db, int id) throws Exception {
        StringBuilder statuses = new StringBuilder("INSERT INTO itemstatuses (itemID, catalogID, amount, noted, wielded) VALUES ");
        StringBuilder bank = new StringBuilder("INSERT INTO bank (playerID, itemID, slot) VALUES ");
        for (int i = BANK_SLOTS - 1; i >= 0; i--) {
            long item = 5_000_000_000L + i;
            int amount = i == 0 ? Integer.MAX_VALUE : 1 + i * 1_000_003;
            statuses.append(i == BANK_SLOTS - 1 ? "" : ", ").append('(').append(item).append(", ").append(1 + i * 7 % 1290).append(", ")
                    .append(amount).append(", ").append(i % 5 == 0 ? 1 : 0).append(", 0)");
            bank.append(i == BANK_SLOTS - 1 ? "" : ", ").append('(').append(id).append(", ").append(item).append(", ").append(i).append(')');
        }
        StringBuilder inv = new StringBuilder("INSERT INTO invitems (playerID, itemID, slot) VALUES ");
        StringBuilder invStatuses = new StringBuilder("INSERT INTO itemstatuses (itemID, catalogID, amount, noted, wielded) VALUES ");
        for (int i = 0; i < 30; i++) {
            long item = 5_000_100_000L + i;
            inv.append(i == 0 ? "" : ", ").append('(').append(id).append(", ").append(item).append(", ").append(i).append(')');
            invStatuses.append(i == 0 ? "" : ", ").append('(').append(item).append(", ").append(i == 0 ? 10 : 20 + i).append(", ")
                    .append(i == 0 ? 1_000_000 : 1).append(", 0, 0)");
        }
        UpstreamFixture.account(db, id, "Big Bank", "", "", statuses.toString(), bank.toString(), invStatuses.toString(), inv.toString(),
                "INSERT INTO itemstatuses (itemID, catalogID, amount, noted, wielded) VALUES (4000000000, 104, 1, 0, 1),"
                        + " (4000000001, 62, 1, 0, 1)",
                "INSERT INTO equipped (playerID, itemID) VALUES (" + id + ", 4000000001), (" + id + ", 4000000000)");
    }

    /** Text past ASCII: two- and three-byte UTF-8, which a utf8 (utf8mb3) column holds, in every text column it can reach. */
    static void unicode(UpstreamDb db, int id) throws Exception {
        UpstreamFixture.account(db, id, "Unicode", ", former_name", ", 'Unicode Old'",
                "INSERT INTO player_contact_details (playerID, username, fullname, zipCode, country, email, date_modified, ip) VALUES ("
                        + id + ", 'Unicode', 'Zoë Ångström', 'AT-1010', 'Österreich', 'zoë@example.com', 1691000000, '1.2.3.6')",
                "INSERT INTO player_recovery (playerID, username, question1, answer1, question2, answer2, question3, answer3, date_set,"
                        + " ip_set) VALUES (" + id + ", 'Unicode', '¿Dónde naciste?', 'a1', '你在哪里出生', 'a2', 'Grüße ☕', 'a3', 1690000000,"
                        + " '1.2.3.4')",
                "INSERT INTO former_names (dbid, playerId, formerName, changeType, time, whoChanged, reason) VALUES (2, " + id
                        + ", 'Unicode Old', 0, 1650000000, 'Unicode', 'renamed: café ☕')",
                "INSERT INTO player_cache (playerID, type, `key`, value) VALUES (" + id + ", 1, 'note', 'Grüße ☕ 你好')",
                "INSERT INTO friends (playerID, friend, friendName, friendFormerName) VALUES (" + id + ", "
                        + Logins.usernameToHash("Zoe") + ", 'Zoe', 'Zoë')");
    }

    /**
     * What MySQL alone holds, made before the accounts: a column of the operator's with a zero date, which no column of
     * upstream's player tables has; and the friends and the contact details in latin1, the character set core.sql gives
     * npckills and droplogs (core.sql:67, :247), their text then held in latin1's bytes.
     */
    static void mysqlOnly(UpstreamMysql db) throws SQLException {
        db.exec("ALTER TABLE players ADD `last_vote` DATETIME NOT NULL DEFAULT '0000-00-00 00:00:00'",
                "ALTER TABLE friends CONVERT TO CHARACTER SET latin1", "ALTER TABLE player_contact_details CONVERT TO CHARACTER SET latin1");
    }

    // ---- the rows ----

    /**
     * Every table of the deployment but its migrations, each row's columns but those the database's clock fills and the
     * random handles, sorted.
     */
    static Map<String, List<String>> rows(Deployment d) {
        return d.db().tx(c -> {
            Map<String, List<String>> out = new TreeMap<>();
            List<String> tables = new ArrayList<>();
            try (Statement s = c.createStatement(); ResultSet rs = s.executeQuery("SELECT table_name FROM information_schema.tables"
                    + " WHERE table_schema = current_schema() AND table_type = 'BASE TABLE' AND table_name <> 'schema_migrations'")) {
                while (rs.next()) {
                    tables.add(rs.getString(1));
                }
            }
            for (String t : tables) {
                List<String> cols = new ArrayList<>();
                try (Statement s = c.createStatement(); ResultSet rs = s.executeQuery("SELECT column_name FROM information_schema.columns"
                        + " WHERE table_schema = current_schema() AND table_name = '" + t + "' AND data_type NOT LIKE 'timestamp%' AND column_name <> 'handle'"
                        + " ORDER BY ordinal_position")) {
                    while (rs.next()) {
                        cols.add(rs.getString(1));
                    }
                }
                List<String> lines = new ArrayList<>();
                String select = String.join(", ", cols.stream().map(k -> "\"" + k + "\"::text").toList());
                try (Statement s = c.createStatement(); ResultSet rs = s.executeQuery("SELECT " + select + " FROM \"" + t + "\"")) {
                    while (rs.next()) {
                        List<String> v = new ArrayList<>();
                        for (int i = 1; i <= cols.size(); i++) {
                            v.add(cols.get(i - 1) + "=" + rs.getString(i));
                        }
                        lines.add(String.join(" ", v));
                    }
                }
                lines.sort(null);
                out.put(t, lines);
            }
            return out;
        });
    }

    private static List<String> query(Deployment d, String sql) {
        return d.db().tx(c -> {
            List<String> out = new ArrayList<>();
            try (Statement s = c.createStatement(); ResultSet rs = s.executeQuery(sql)) {
                int n = rs.getMetaData().getColumnCount();
                while (rs.next()) {
                    List<String> row = new ArrayList<>();
                    for (int i = 1; i <= n; i++) {
                        row.add(String.valueOf(rs.getObject(i)));
                    }
                    out.add(String.join(" ", row));
                }
            }
            return out;
        });
    }

    private static void assertSameRows(Deployment a, Deployment b) {
        Map<String, List<String>> ra = rows(a);
        Map<String, List<String>> rb = rows(b);
        assertEquals(ra.keySet(), rb.keySet());
        for (String t : ra.keySet()) {
            assertEquals(ra.get(t), rb.get(t), "table " + t);
        }
    }

    // ---- the tests ----

    /**
     * The same accounts in upstream's SQLite and MySQL schemas import into the same rows, every table of the deployment
     * compared row by row; and the edges come over as upstream's server would load them.
     */
    @Test
    void mysql_imports_the_same_rows_as_sqlite() throws Exception {
        UpstreamFixture.Sqlite lite = UpstreamFixture.create(dir.resolve("upstream.db"), true);
        roundTripAccounts(lite);
        UpstreamMysql my = UpstreamMysql.create();
        mysqlOnly(my);
        roundTripAccounts(my);
        Deployment fromLite = deployment();
        Deployment fromMy = deployment();
        ImportReport a = importAll(fromLite, lite, ImporterTest.uranium(), NameChooser.OLD_NAME, "Uranium");
        ImportReport b = importAll(fromMy, my, ImporterTest.uranium(), NameChooser.OLD_NAME, "Uranium");
        Map<String, String> expected = new LinkedHashMap<>();
        for (String[] e : new String[][] {{"Zezima", "imported"}, {"Banned Guy", "imported"}, {"Old Admin", "name"}, {"Seller", "imported"},
            {"Taken Name", "name"}, {"Was Muted", "imported"}, {"Null Fields", "imported"}, {"Null Group", "imported"},
            {"Big Bank", "imported"}, {"Unicode", "imported"}, {"#11", "read"}}) {
            expected.put(e[0], e[1]);
        }
        assertEquals(expected, outcomes(a), a.toString());
        assertEquals(expected, outcomes(b), b.toString());
        assertSameRows(fromLite, fromMy);

        // NULLs as upstream's getInt reads them: 0, and a flag unset; NULL text as the column's default.
        assertEquals(List.of("0 0 0 0 0 0 0 0 0 false 0 0 0 0 0.0.0.0"), query(fromMy, "SELECT c.x, c.y, c.fatigue, c.combat_style,"
                + " c.quest_points, c.hair_colour, c.top_colour, c.head_sprite, c.body_sprite, c.male, c.pk_deaths, c.last_login_ws,"
                + " c.block_chat, c.block_private, c.last_ip FROM characters c JOIN accounts a ON a.id = c.account_id"
                + " WHERE a.username = 'Null Fields'"));
        assertEquals(List.of("false false false"), query(fromMy, "SELECT c.camera_auto, c.one_mouse, c.sound_off FROM characters c"
                + " JOIN accounts a ON a.id = c.account_id WHERE a.username = 'Null Fields'"));
        // Quests (0) and kill counts (1), each in its order: place, id, value.
        assertEquals(List.of("0 0 3 0", "0 1 0 2", "1 0 0 5", "1 1 4 0"), query(fromMy, "SELECT 0 AS kind, q.ord - 1, q.id, q.value"
                + " FROM characters c JOIN accounts a ON a.id = c.account_id, unnest(c.quest_id, c.quest_stage) WITH ORDINALITY q(id, value, ord)"
                + " WHERE a.username = 'Null Fields' UNION ALL SELECT 1, k.ord - 1, k.id, k.value FROM characters c JOIN accounts a"
                + " ON a.id = c.account_id, unnest(c.kill_npc, c.kill_count) WITH ORDINALITY k(id, value, ord) WHERE a.username = 'Null Fields'"
                + " ORDER BY 1, 2, 3"));
        assertEquals(List.of("   null 0.0.0.0"), query(fromMy, "SELECT d.full_name, d.zip_code, d.country, d.email, d.ip"
                + " FROM account_contact_details d JOIN accounts a ON a.id = d.account_id WHERE a.username = 'Null Fields'"));
        assertEquals(List.of("false 0.0.0.0  ", "true 0.0.0.0  "), query(fromMy, "SELECT r.pending, r.set_ip, r.previous_pass,"
                + " r.earlier_pass FROM account_recovery r JOIN accounts a ON a.id = r.account_id WHERE a.username = 'Null Fields'"
                + " ORDER BY r.pending"));
        assertEquals(List.of(), query(fromMy, "SELECT l.source_table FROM import_leftovers l JOIN imports m ON m.id = l.import_id"
                + " WHERE m.source_username = 'Null Fields'"));
        assertEquals(List.of("0 1 0"), query(fromMy, "SELECT c.iron_mode, c.iron_restriction, c.iron_hc_death FROM characters c"
                + " JOIN accounts a ON a.id = c.account_id WHERE a.username = 'Null Fields'"));
        // A NULL group reads as upstream's getInt has it, 0, the owner's (Group.java:8): staff, a player by the default policy.
        assertEquals(List.of("source group 0 (Owner) imported as 10"), query(fromMy, "SELECT report FROM imports WHERE source_account = 8"));
        assertEquals(List.of("10"), query(fromMy, "SELECT u.rank FROM characters c JOIN accounts a ON a.id = c.account_id"
                + " JOIN users u ON u.id = a.user_id WHERE a.username = 'Null Group'"));

        // The big bank in slot order, its first stack at the most an int holds; the equipment at its wield positions.
        assertEquals(List.of(BANK_SLOTS + " 0 " + (BANK_SLOTS - 1) + " " + Integer.MAX_VALUE), query(fromMy, "SELECT count(*), min(t.slot),"
                + " max(t.slot), max(t.amount) FROM " + ImporterTest.ITEMS + " t WHERE t.username = 'Big Bank' AND t.container = 2"));
        assertEquals(List.of("0 1 2147483647 true", "1 8 1000004 false", "1199 654 1199003598 false"), query(fromMy, "SELECT t.slot,"
                + " t.item_id, t.amount, t.noted FROM " + ImporterTest.ITEMS + " t WHERE t.username = 'Big Bank' AND t.container = 2"
                + " AND t.slot IN (0, 1, 1199) ORDER BY t.slot"));
        assertEquals(List.of("0 104", "4 62"), query(fromMy, "SELECT t.slot, t.item_id FROM " + ImporterTest.ITEMS + " t"
                + " WHERE t.username = 'Big Bank' AND t.container = 1 ORDER BY t.slot"));

        // Text past ASCII, from utf8 and latin1 columns alike.
        assertEquals(List.of("Zoë"), query(fromMy, "SELECT f.former_name FROM account_friends f JOIN accounts a"
                + " ON a.id = f.account_id WHERE a.username = 'Unicode'"));
        assertEquals(List.of("Zoë Ångström Österreich zoë@example.com"), query(fromMy, "SELECT d.full_name, d.country, d.email"
                + " FROM account_contact_details d JOIN accounts a ON a.id = d.account_id WHERE a.username = 'Unicode'"));
        assertEquals(List.of("¿Dónde naciste? 你在哪里出生 Grüße ☕"), query(fromMy, "SELECT r.questions[1], r.questions[2], r.questions[3]"
                + " FROM account_recovery r JOIN accounts a ON a.id = r.account_id WHERE a.username = 'Unicode'"));
        // Zezima's security changes as MySQL holds them, the hashes in them left out (U113).
        assertEquals(List.of("6 0"), query(fromMy, "SELECT count(*), count(*) FILTER (WHERE s.message LIKE '%$2y$%')"
                + " FROM account_security_changes s JOIN accounts a ON a.id = s.account_id WHERE a.username = 'Zezima'"));
        assertEquals(List.of("renamed: café ☕"), query(fromMy, "SELECT f.reason FROM account_former_names f JOIN accounts a"
                + " ON a.id = f.account_id WHERE a.username = 'Unicode'"));
        assertEquals(List.of("Grüße ☕ 你好"), query(fromMy, "SELECT k.value FROM characters c JOIN accounts a ON a.id = c.account_id,"
                + " unnest(c.cache_value) k(value) WHERE a.username = 'Unicode'"));

        // A stack past an int refuses its account alone, on either source.
        ImportReport.Entry tooMany = b.entries().stream().filter(e -> e.candidate().sourceAccount() == 11).findFirst().orElseThrow();
        assertTrue(tooMany.why().contains("amount 3000000000 is past an int"), tooMany.why());
    }

    /**
     * The import's rules on the MySQL path: the realm map from the deployment config, the name chosen at import and
     * asked again, and one import per source character ever, whichever database it is read from and with two importers
     * at once.
     */
    @Test
    void the_policies_hold_on_mysql() throws Exception {
        UpstreamMysql my = UpstreamMysql.create();
        ImporterTest.accounts(my);
        Deployment d = deployment();

        // No realm mapped: every account refused at "realm", each refusal recorded.
        ImportReport none = importAll(d, my, ImportPolicy.UNMAPPED, NameChooser.OLD_NAME, "Uranium");
        assertEquals(6, none.refused().size());
        assertTrue(none.entries().stream().allMatch(e -> "realm".equals(e.hook())), none.toString());
        // The realm map of this project's deployment config: Uranium to radium; OpenPK, unmapped, refused.
        fastrsc.backbone.DeploymentConfig config = fastrsc.backbone.DeploymentConfig.read(Path.of("deployment.example.properties"));
        ImportPolicy mapped = ImportPolicy.builder().realms(config.imports()).build();
        assertTrue(importAll(d, my, mapped, NameChooser.OLD_NAME, "OpenPK").entries().stream().allMatch(e -> "realm".equals(e.hook())));

        // The name is chosen at import: refused while held or against the rules, asked again each time.
        List<String> asked = new ArrayList<>();
        java.util.Iterator<String> answers = List.of("Taken Name", "Mod Bob", "Fresh Name").iterator();
        NameChooser names = (c, refused) -> {
            if (c.username().equals("Old Admin")) {
                return refused == null ? c.username() : "Old Boss";
            }
            if (!c.username().equals("Taken Name")) {
                return refused == null ? c.username() : null;
            }
            asked.add(String.valueOf(refused));
            return answers.next();
        };
        ImportReport first = importAll(d, my, mapped, names, "Uranium");
        assertEquals(List.of("null", "Taken Name is taken", "Mod Bob is not allowed"), asked);
        assertEquals(Map.of("Zezima", "imported", "Banned Guy", "imported", "Old Admin", "imported", "Seller", "imported", "Taken Name",
                "imported", "Was Muted", "imported"), outcomes(first));
        assertEquals(List.of("Fresh Name Taken Name"), query(d, "SELECT username, former_name FROM accounts WHERE username = 'Fresh Name'"));
        assertEquals(List.of("radium"), query(d, "SELECT DISTINCT r.name FROM imports i JOIN realms r ON r.id = i.realm"
                + " WHERE i.outcome = 'imported'"));

        // Once ever: again from MySQL, and from the same accounts in SQLite under the same server, all refused at "repeat".
        List<String> accounts = query(d, "SELECT count(*) FROM accounts");
        ImportReport again = importAll(d, my, mapped, (c, refused) -> refused == null ? c.username() + "x" : null, "uranium");
        UpstreamFixture.Sqlite lite = UpstreamFixture.create(dir.resolve("upstream.db"), true);
        ImporterTest.accounts(lite);
        ImportReport fromLite = importAll(d, lite, mapped, (c, refused) -> refused == null ? c.username() + "y" : null, "URANIUM");
        for (ImportReport r : List.of(again, fromLite)) {
            for (ImportReport.Entry e : r.entries()) {
                if (List.of("Zezima", "Banned Guy", "Old Admin", "Seller", "Taken Name", "Was Muted").contains(e.candidate().username())) {
                    assertEquals("repeat", e.hook(), r.toString());
                }
            }
        }
        assertEquals(accounts, query(d, "SELECT count(*) FROM accounts"), "no account made");

        // Two importers at once on one MySQL account, each on its own connection: one imports, the other is refused.
        UpstreamFixture.account(my, 7, "Twice", "", "");
        CyclicBarrier together = new CyclicBarrier(2);
        List<CompletableFuture<ImportReport.Entry>> both = new ArrayList<>();
        for (String name : List.of("Twice One", "Twice Two")) {
            both.add(CompletableFuture.supplyAsync(() -> {
                try (UpstreamSchema src = my.open()) {
                    together.await();
                    return new Importer(d, mapped, ImporterTest.realms()).importOne(src, 7,
                            Importer.Source.database("Uranium", ImporterTest.EXPORTED), name);
                } catch (Exception e) {
                    throw new IllegalStateException(e);
                }
            }));
        }
        List<String> outcomes = new ArrayList<>();
        for (var f : both) {
            ImportReport.Entry e = f.join();
            outcomes.add(e.outcome() == ImportReport.Outcome.IMPORTED ? "imported" : e.hook());
        }
        outcomes.sort(null);
        assertEquals(List.of("imported", "repeat"), outcomes);
    }

    /**
     * Bank presets from a MySQL server, its BLOBs, come over as the same presets do from a SQLite server's hex text, into a
     * realm that keeps them: the same rows, the row no load can read kept aside on both.
     */
    @Test
    void bank_presets_come_over_from_mysql_as_from_sqlite() throws Exception {
        UpstreamFixture.Sqlite lite = UpstreamFixture.create(dir.resolve("presets.db"), true);
        ImporterTest.presetter(lite, 1, "Presetter", false);
        UpstreamMysql my = UpstreamMysql.create();
        ImporterTest.presetter(my, 1, "Presetter", true);
        ImportPolicy cabbage = ImportPolicy.builder().realms(Map.of("uranium", fastrsc.backbone.Fixtures.KIMCHI)).build();
        Deployment fromLite = deployment();
        Deployment fromMy = deployment();
        assertEquals(Map.of("Presetter", "imported"), outcomes(importAll(fromLite, lite, cabbage, NameChooser.OLD_NAME, "Uranium")));
        assertEquals(Map.of("Presetter", "imported"), outcomes(importAll(fromMy, my, cabbage, NameChooser.OLD_NAME, "Uranium")));
        for (Deployment d : List.of(fromLite, fromMy)) {
            assertEquals(ImporterTest.PRESETTER_ROWS, query(d, "SELECT preset, container, slot, item_id, amount, noted FROM "
                    + ImporterTest.PRESETS + " p ORDER BY preset, container, slot"));
            assertEquals(List.of("bankpresets 5"), query(d, "SELECT source_table, row_data->>'slot' FROM import_leftovers"));
        }
    }

    /** A server whose {@code db_table_prefix} names its tables reads as one without: the same rows. */
    @Test
    void a_table_prefix_reads_the_same() throws Exception {
        UpstreamMysql plain = UpstreamMysql.create();
        ImporterTest.accounts(plain);
        UpstreamMysql prefixed = UpstreamMysql.create();
        ImporterTest.accounts(prefixed);
        prefixed = prefixed.prefixed("rsc_");
        Deployment a = deployment();
        Deployment b = deployment();
        Map<String, String> oa = outcomes(importAll(a, plain, ImporterTest.uranium(), NameChooser.OLD_NAME, "Uranium"));
        Map<String, String> ob = outcomes(importAll(b, prefixed, ImporterTest.uranium(), NameChooser.OLD_NAME, "Uranium"));
        assertEquals(oa, ob);
        assertEquals(4, oa.values().stream().filter("imported"::equals).count(), oa.toString());
        assertSameRows(a, b);
    }

    /**
     * Schemas upstream shipped before {@code 273e630b6}: one from before its 5.0.0 upgrade, whose skills columns are
     * named {@code cur_attack} and {@code exp_attack}, is refused whole; one that never ran the iron man patch keeps the
     * mode in {@code players}, and it comes over from there.
     */
    @Test
    void older_schemas_are_refused_or_read_where_they_keep_it() throws Exception {
        UpstreamMysql old = UpstreamMysql.create();
        ImporterTest.zezima(old, 1);
        old.exec("ALTER TABLE curstats CHANGE `attack` `cur_attack` tinyint(3) UNSIGNED NOT NULL DEFAULT 1",
                "ALTER TABLE experience CHANGE `attack` `exp_attack` int(9) NOT NULL DEFAULT 0");
        Deployment d = deployment();
        IllegalStateException e = assertThrows(IllegalStateException.class,
                () -> importAll(d, old, ImporterTest.uranium(), NameChooser.OLD_NAME, "Uranium"));
        assertTrue(e.getMessage().contains("before upstream's 5.0.0 upgrade"), e.getMessage());
        assertEquals(List.of("0"), query(d, "SELECT count(*) FROM imports"));

        UpstreamMysql unpatched = UpstreamMysql.create();
        unpatched.exec("DROP TABLE ironman", "ALTER TABLE players ADD `iron_man` tinyint(2) NOT NULL DEFAULT 0,"
                + " ADD `iron_man_restriction` tinyint(2) NOT NULL DEFAULT 1, ADD `hc_ironman_death` tinyint(2) NOT NULL DEFAULT 0");
        UpstreamFixture.account(unpatched, 1, "Iron Lad", ", iron_man, iron_man_restriction, hc_ironman_death", ", 2, 0, 1");
        importAll(d, unpatched, ImporterTest.uranium(), NameChooser.OLD_NAME, "Uranium");
        assertEquals(List.of("2 0 1"), query(d, "SELECT c.iron_mode, c.iron_restriction, c.iron_hc_death FROM characters c"
                + " JOIN accounts a ON a.id = c.account_id WHERE a.username = 'Iron Lad'"));
    }

    /**
     * A failure of the source database is not an account's: it stops the import, recording nothing, where an account
     * that does not read is refused alone at "read".
     */
    @Test
    void a_lost_source_stops_the_import() throws Exception {
        UpstreamMysql my = UpstreamMysql.create();
        ImporterTest.zezima(my, 1);
        Deployment d = deployment();
        UpstreamSchema src = my.open();
        src.close();
        Importer importer = new Importer(d, ImporterTest.uranium(), ImporterTest.realms());
        assertThrows(SQLException.class, () -> importer.importNamed(src, 1, Importer.Source.database("Uranium", ImporterTest.EXPORTED),
                NameChooser.OLD_NAME));
        assertEquals(List.of("0"), query(d, "SELECT count(*) FROM imports"));
        try (Connection c = fastrsc.backbone.MariaDb.connect(my.database); Statement s = c.createStatement();
                ResultSet rs = s.executeQuery("SELECT count(*) FROM db_patches")) {
            rs.next();
            assertEquals(9, rs.getInt(1), "every patch upstream's boot ran is recorded");
        }
    }
}
