package fastrsc.backbone.importer;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertThrows;
import static org.junit.jupiter.api.Assertions.assertTrue;

import fastrsc.backbone.Deployment;
import fastrsc.backbone.Fixtures;
import fastrsc.backbone.Pg;
import fastrsc.backbone.WorldNode;
import fastrsc.backbone.bus.Endpoint;
import fastrsc.backbone.store.PgCharacterStore;
import fastrsc.server.login.Logins;
import fastrsc.server.persist.CharacterRow;
import fastrsc.testing.TestInputs;
import java.nio.file.Path;
import java.sql.Connection;
import java.sql.ResultSet;
import java.sql.Statement;
import java.util.ArrayList;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.function.IntPredicate;
import java.util.function.IntUnaryOperator;
import org.junit.jupiter.api.AfterEach;
import org.junit.jupiter.api.BeforeEach;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

/** The importer on an upstream-schema SQLite fixture (design §9). */
class ImporterTest {

    static final List<String> AUTHENTIC_SKILLS = List.of("attack", "defense", "strength", "hits", "ranged", "prayer", "magic",
            "cooking", "woodcut", "fletching", "fishing", "firemaking", "crafting", "smithing", "mining", "herblaw", "agility",
            "thieving");
    /** A stand-in for the item definitions' wield positions: a bronze helmet on the head, a dagger in the weapon hand. */
    static final IntUnaryOperator WIELD = id -> switch (id) {
        case 104 -> 0;
        case 62 -> 4;
        default -> -1;
    };
    /** A stand-in for the item definitions: ids below 1,500 defined, coins (10) and air runes (33) stacking. */
    static final IntPredicate DEFINED = id -> id >= 0 && id < 1500;
    static final IntPredicate STACKS = id -> id == 10 || id == 33;
    static final long EXPORTED = 1_700_000_000_000L;
    /** A members world's bank without custom banks (World.java:147). */
    static final int BANK_SIZE = 192;

    /**
     * Every character's items, a row each, for a FROM clause: username, character_id, container (0 inventory, 1
     * equipment, 2 bank), slot, item_id, amount, noted.
     */
    static final String ITEMS = "(SELECT a.username, c.id AS character_id, 0 AS container, s.ord - 1 AS slot, s.item_id, s.amount, s.noted"
            + " FROM characters c JOIN accounts a ON a.id = c.account_id,"
            + " unnest(c.inv_item, c.inv_amount, c.inv_noted) WITH ORDINALITY s(item_id, amount, noted, ord)"
            + " UNION ALL SELECT a.username, c.id, 1, s.slot, s.item_id, s.amount, s.noted FROM characters c JOIN accounts a ON a.id = c.account_id,"
            + " unnest(c.eq_slot, c.eq_item, c.eq_amount, c.eq_noted) s(slot, item_id, amount, noted)"
            + " UNION ALL SELECT a.username, c.id, 2, s.ord - 1, s.item_id, s.amount, s.noted FROM characters c JOIN accounts a ON a.id = c.account_id"
            + " JOIN character_banks b ON b.character_id = c.id, unnest(b.item, b.amount, b.noted) WITH ORDINALITY s(item_id, amount, noted, ord))";

    /** Every preset's filled slots, a row each, for a FROM clause: character_id, preset, container, slot, item_id, amount, noted. */
    static final String PRESETS = "(SELECT p.character_id, p.preset, 0 AS container, s.slot, s.item_id, s.amount, s.noted FROM character_presets p,"
            + " unnest(p.inv_slot, p.inv_item, p.inv_amount, p.inv_noted) s(slot, item_id, amount, noted)"
            + " UNION ALL SELECT p.character_id, p.preset, 1, s.slot, s.item_id, s.amount, s.noted FROM character_presets p,"
            + " unnest(p.eq_slot, p.eq_item, p.eq_amount, p.eq_noted) s(slot, item_id, amount, noted))";

    /** How many accounts hold a ban or a mute: a ban's end and the mutes are on its user's row. */
    static final String SANCTIONED = "SELECT count(*) FROM accounts a JOIN users u ON u.id = a.user_id"
            + " WHERE u.banned_until_ms <> 0 OR u.mute_until_ms IS NOT NULL OR u.global_mute_until_ms IS NOT NULL OR u.shadow_mute IS NOT NULL"
            + " OR u.map_hidden";

    @TempDir
    Path dir;
    private Path file;
    private UpstreamDb db;
    private String url;
    private Deployment deployment;

    static Map<String, Importer.Realm> realms() {
        return realms(true);
    }

    /** @param accountRecovery both realms' {@code account_recovery} */
    static Map<String, Importer.Realm> realms(boolean accountRecovery) {
        List<String> cabbage = new ArrayList<>(AUTHENTIC_SKILLS);
        cabbage.add("runecraft");
        cabbage.add("harvesting");
        return Map.of(Fixtures.RADIUM, realm(AUTHENTIC_SKILLS, false, false, accountRecovery), Fixtures.KIMCHI,
                realm(cabbage, true, true, accountRecovery));
    }

    /**
     * @param presets whether the realm keeps bank presets: Cabbage's conf does, Uranium's does not
     * @param auctionHouse whether it has an auction house: Cabbage's conf does, the Radium realm's does not
     * @param accountRecovery whether its worlds keep recovery questions and contact details, upstream's unless set
     */
    private static Importer.Realm realm(List<String> skills, boolean presets, boolean auctionHouse, boolean accountRecovery) {
        int[] level = new int[skills.size()];
        int[] xp = new int[skills.size()];
        for (int i = 0; i < level.length; i++) {
            level[i] = i == 3 ? 10 : 1;
            xp[i] = i == 3 ? 4000 : 0;
        }
        return new Importer.Realm(skills, level, xp, WIELD, false, false, BANK_SIZE, presets, DEFINED, STACKS, auctionHouse,
                accountRecovery);
    }

    /** Zezima, a well-played account touching every table the importer reads. */
    static void zezima(UpstreamDb db, int id) throws Exception {
        UpstreamFixture.account(db, id, "Zezima", ", former_name, group_id, x, y, fatigue, combatstyle, block_private, cameraauto,"
                + " haircolour, male, login_date, login_ip, kills, deaths, npc_kills, quest_points",
                ", 'Zez', 10, 120, 640, 7500, 2, 1, 0, 5, 0, 1700000000, '1.2.3.4', 3, 4, 55, 12",
                "UPDATE curstats SET attack = 40, hits = 33, harvesting = 9 WHERE playerID = " + id,
                "UPDATE maxstats SET attack = 41, hits = 35, harvesting = 9 WHERE playerID = " + id,
                "UPDATE experience SET attack = 150000, hits = 90000, harvesting = 1200 WHERE playerID = " + id,
                "INSERT INTO itemstatuses (itemID, catalogID, amount, noted, wielded) VALUES (9001, 10, 25000, 0, 0), (9002, 546, 7, 1, 0),"
                        + " (9003, 104, 1, 0, 1), (9004, 62, 1, 0, 1), (9005, 20, 1, 0, 0), (9006, 33, 400, 0, 0)",
                "INSERT INTO invitems (playerID, itemID, slot) VALUES (" + id + ", 9002, 1), (" + id + ", 9001, 0)",
                "INSERT INTO equipped (playerID, itemID) VALUES (" + id + ", 9003), (" + id + ", 9004)",
                "INSERT INTO bank (playerID, itemID, slot) VALUES (" + id + ", 9006, 1), (" + id + ", 9005, 0)",
                "INSERT INTO player_cache (playerID, type, `key`, value) VALUES (" + id + ", 0, 'tutorial', '1'), (" + id
                        + ", 3, 'last_spell_cast', '123456789'), (" + id + ", 2, 'setting_block_global_friend', 'false'), (" + id
                        + ", 1, 'death_location', 'lumbridge')",
                "INSERT INTO quests (playerID, id, stage) VALUES (" + id + ", 7, 3), (" + id + ", 2, -1), (" + id + ", 15, 1)",
                "INSERT INTO npckills (npcID, playerID, killCount) VALUES (11, " + id + ", 4), (3, " + id + ", 20)",
                "INSERT INTO friends (playerID, friend, friendName, friendFormerName) VALUES (" + id + ", "
                        + Logins.usernameToHash("Lynx Titan") + ", 'Lynx Titan', '')",
                "INSERT INTO ignores (playerID, `ignore`, ignoreFormer) VALUES (" + id + ", " + Logins.usernameToHash("spammer") + ", 0)",
                "INSERT INTO ironman (playerID, iron_man, iron_man_restriction, hc_ironman_death) VALUES (" + id + ", 1, 0, 0)",
                "INSERT INTO former_names (dbid, playerId, formerName, changeType, time, whoChanged, reason) VALUES (1, " + id
                        + ", 'Zez', 1, 1650000000, 'Zezima', 'wanted a new one')",
                "INSERT INTO capped_experience (playerID, attack) VALUES (" + id + ", 1650000001)",
                "INSERT INTO player_recovery (playerID, username, question1, answer1, question2, answer2, question3, answer3, question4,"
                        + " answer4, question5, answer5, date_set, ip_set, previous_pass) VALUES (" + id + ", 'Zezima', 'q1', 'a1', 'q2',"
                        + " 'a2', 'q3', 'a3', 'q4', 'a4', 'q5', 'a5', 1690000000, '1.2.3.4', '$2y$10$prev')",
                "INSERT INTO player_change_recovery (playerID, username, question1, answer1, question2, answer2, question3, answer3,"
                        + " question4, answer4, question5, answer5, date_set, ip_set) VALUES (" + id + ", 'Zezima', 'n1', 'b1', 'n2', 'b2',"
                        + " 'n3', 'b3', 'n4', 'b4', 'n5', 'b5', 1699000000, '1.2.3.5')",
                "INSERT INTO player_contact_details (playerID, username, fullname, zipCode, country, email, date_modified, ip) VALUES ("
                        + id + ", 'Zezima', 'Zez Ima', 'AB1', 'Land', 'z@example.com', 1691000000, '1.2.3.6')",
                "INSERT INTO recovery_attempts (playerID, username, time, ip, dbid) VALUES (" + id + ", 'Zezima', 1692000000,"
                        + " '/1.2.3.7:5', 40), (" + id + ", 'Zezima', 1693000000, '/1.2.3.7:6', 41)",
                "UPDATE players SET lastRecoveryTryId = 41 WHERE id = " + id,
                "INSERT INTO player_security_changes (playerID, eventAlias, date, ip, message) VALUES (" + id + ", 'pass_change',"
                        + " 1689000000, '1.2.3.4', 'From: $2y$10$earlier, To: $2y$10$prev'), (" + id + ", 'recovery_change', 1689500000,"
                        + " '1.2.3.4', 'Added questions/answers {(q1,$2y$10$h1), (q2,$2y$10$h2), (q3,$2y$10$h3), (q4,$2y$10$h4), (q5,$2y$10$h5), }'),"
                        + " (" + id + ", 'recovery_change', 1690000000, '1.2.3.4', 'Added questions/answers {Zezima}'), (" + id
                        + ", 'recovery_change', 1690500000, '1.2.3.4', 'Player canceled pending request'), (" + id + ", 'contact_change',"
                        + " 1691000000, '1.2.3.6', ''), (" + id + ", 'pass_change', 1693000000, '/1.2.3.7:6',"
                        + " '(@Recovery) From: $2y$10$prev, To: $2y$10$recovered')");
    }

    /**
     * The accounts every importer test reads: Zezima; a ban, a staff group, auction rows and a mute, each refused or
     * ignored by its rule; and one whose name a registration holds ({@link #takenName}).
     */
    static void accounts(UpstreamDb db) throws Exception {
        zezima(db, 1);
        UpstreamFixture.account(db, 2, "Banned Guy", ", banned", ", '-1'");
        UpstreamFixture.account(db, 3, "Old Admin", ", group_id", ", 1");
        UpstreamFixture.account(db, 4, "Seller", "", "",
                "INSERT INTO auctions (itemID, amount, amount_left, price, seller, seller_username, buyer_info, time)"
                        + " VALUES (546, 10, 10, 500, 4, 'Seller', '', '1690000000')",
                "INSERT INTO expired_auctions (playerID, item_id, item_amount, time, explanation) VALUES (4, 10, 99, '1690000001', 'expired')");
        UpstreamFixture.account(db, 5, "Taken Name", "", "");
        UpstreamFixture.account(db, 6, "Was Muted", ", muted, offences", ", '1800000000000', 3",
                "INSERT INTO player_cache (playerID, type, `key`, value) VALUES (6, 3, 'mute_expires', '1800000000000'),"
                        + " (6, 3, 'global_mute', '-1'), (6, 2, 'shadow_mute', 'true'), (6, 0, 'tutorial', '1')");
    }

    /** A deployment on {@code url} whose registration already holds "taken name". */
    static Deployment takenName(String url) {
        Deployment d = Fixtures.pg(url, "importer test", Endpoint.Mode.STEPPED);
        WorldNode node = d.register(1, "One", Fixtures.RADIUM, false);
        try (PgCharacterStore store = new PgCharacterStore(node, Fixtures.defaults(), 1)) {
            store.create(Fixtures.registration("taken name", "pw")).join();
        }
        node.close();
        return d;
    }

    @BeforeEach
    void up() throws Exception {
        file = dir.resolve("upstream.db");
        db = UpstreamFixture.create(file, true);
        accounts(db);
        url = Pg.fresh();
        deployment = takenName(url);
    }

    @AfterEach
    void down() {
        if (deployment != null) {
            deployment.close();
        }
    }

    private ImportReport run(ImportPolicy policy) throws Exception {
        return run(policy, NameChooser.OLD_NAME);
    }

    private ImportReport run(ImportPolicy policy, NameChooser names) throws Exception {
        try (UpstreamSchema src = db.open()) {
            return new Importer(deployment, policy, realms()).importAll(src, Importer.Source.database("Uranium", EXPORTED), names);
        }
    }

    static ImportPolicy uranium() {
        return ImportPolicy.builder().realms(Map.of("uranium", Fixtures.RADIUM)).build();
    }

    /** {@link #uranium} with the auction house returned to the bank. */
    static ImportPolicy banked() {
        return ImportPolicy.builder().realms(Map.of("uranium", Fixtures.RADIUM)).market(new ImportPolicy.MarketDecision.Bank()).build();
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

    /** With no source mapped, every account is refused at "realm", and each refusal is recorded. */
    @Test
    void an_unmapped_source_refuses_and_reports() throws Exception {
        ImportReport r = run(ImportPolicy.UNMAPPED);
        assertEquals(6, r.refused().size());
        for (ImportReport.Entry e : r.entries()) {
            assertEquals("realm", e.hook());
        }
        assertEquals(List.of("Uranium 1 Zezima 1700000000000 refused realm", "Uranium 2 Banned Guy 1700000000000 refused realm",
                "Uranium 3 Old Admin 1700000000000 refused realm", "Uranium 4 Seller 1700000000000 refused realm",
                "Uranium 5 Taken Name 1700000000000 refused realm", "Uranium 6 Was Muted 1700000000000 refused realm"),
                query("SELECT source_server, source_account, source_username, exported_ms, outcome, hook FROM imports ORDER BY id"));
        assertEquals(List.of("1"), query("SELECT count(*) FROM accounts"));
    }

    /**
     * With the realm mapped, the design's rules (§9) hold: a ban and a mute are ignored, a staff account comes over as a
     * player, auction rows go to the realm's auction house, and an old name that is held, or reserved ("Old Admin": "admin" set apart),
     * with no other chosen refuses at "name".
     */
    @Test
    void the_users_rules_hold_by_default() throws Exception {
        ImportReport r = run(uranium());
        Map<String, String> hooks = new LinkedHashMap<>();
        for (ImportReport.Entry e : r.entries()) {
            hooks.put(e.candidate().username(), e.outcome() == ImportReport.Outcome.IMPORTED ? "imported" : e.hook());
        }
        assertEquals(Map.of("Zezima", "imported", "Banned Guy", "imported", "Old Admin", "name", "Seller", "imported",
                "Taken Name", "name", "Was Muted", "imported"), hooks);
        assertEquals("Taken Name is taken, and no other name was chosen", entry(r, "Taken Name").why());
        assertEquals("Old Admin is not allowed, and no other name was chosen", entry(r, "Old Admin").why());
    }

    private static ImportReport.Entry entry(ImportReport r, String username) {
        return r.entries().stream().filter(e -> e.candidate().username().equals(username)).findFirst().orElseThrow();
    }

    /**
     * Upstream staff are not fastrsc staff: a staff account named anew (its old name reserved) imports as a player by
     * default, the report naming the source group; the mapping can keep one group, assign another or refuse one.
     */
    @Test
    void staff_import_as_players_unless_the_mapping_says_otherwise() throws Exception {
        NameChooser renamed = (c, refused) -> refused == null ? c.username() : c.username().equals("Old Admin") ? "Old Boss" : null;
        ImportReport r = run(uranium(), renamed);
        ImportReport.Entry admin = entry(r, "Old Admin");
        assertEquals(ImportReport.Outcome.IMPORTED, admin.outcome(), r.toString());
        assertTrue(admin.warnings().contains("source group 1 (Admin) imported as 10"), admin.warnings().toString());
        assertEquals(List.of("10 Old Admin"), query("SELECT u.rank, a.former_name FROM characters c JOIN accounts a"
                + " ON a.id = c.account_id JOIN users u ON u.id = a.user_id WHERE a.username = 'Old Boss'"));

        java.util.Properties p = new java.util.Properties();
        p.setProperty("import_group.1", "8");
        p.setProperty("import_group.2", "keep");
        p.setProperty("import_group.3", "refuse");
        ImportPolicy mapped = ImportPolicy.configured(Map.of("uranium", Fixtures.RADIUM), p);
        ImportPolicy.Candidate c = new ImportPolicy.Candidate("Uranium", 1, "x", EXPORTED);
        assertEquals(new ImportPolicy.GroupDecision.Assign(8), mapped.group(c, 1));
        assertEquals(new ImportPolicy.GroupDecision.Keep(), mapped.group(c, 2));
        assertTrue(mapped.group(c, 3) instanceof ImportPolicy.GroupDecision.Refuse);
        assertEquals(new ImportPolicy.GroupDecision.Demote(), mapped.group(c, 0));
        assertEquals(new ImportPolicy.MarketDecision.Carry(), mapped.market(c, 1, 1));
        UpstreamFixture.account(db, 9, "Old Mod", ", group_id", ", 3");
        UpstreamFixture.account(db, 10, "Ex Admin Two", ", group_id", ", 1");
        ImportReport again = run(mapped, (cand, refused) -> refused == null ? cand.username().replace("Admin", "Boss") : null);
        assertEquals("refused at group: source group 3: refused by import_group.3", "refused at " + entry(again, "Old Mod").hook() + ": "
                + entry(again, "Old Mod").why());
        assertEquals(List.of("8"), query("SELECT u.rank FROM characters c JOIN accounts a ON a.id = c.account_id"
                + " JOIN users u ON u.id = a.user_id WHERE a.username = 'Ex Boss Two'"));
        assertThrows(IllegalArgumentException.class, () -> {
            java.util.Properties bad = new java.util.Properties();
            bad.setProperty("import_group.1", "4");
            ImportPolicy.configured(Map.of(), bad);
        });
    }

    /**
     * {@code import_market = bank}: each listing still on sale's unsold items and each claim not collected go to the
     * bank as {@code Bank.add} puts them, onto a stack of the item, the report saying so; the source's rows are kept
     * aside, and what does not fit a full bank is kept aside too.
     */
    @Test
    void auction_rows_return_to_the_bank_under_import_market_bank() throws Exception {
        db.exec("INSERT INTO itemstatuses (itemID, catalogID, amount, noted, wielded) VALUES (9100, 546, 5, 0, 0)",
                "INSERT INTO bank (playerID, itemID, slot) VALUES (4, 9100, 0)",
                "INSERT INTO auctions (itemID, amount, amount_left, price, seller, seller_username, buyer_info, `sold-out`, time)"
                        + " VALUES (20, 3, 0, 0, 4, 'Seller', 'x', 1, '1690000002')",
                "INSERT INTO auctions (itemID, amount, amount_left, price, seller, seller_username, buyer_info, `sold-out`, was_cancel, time)"
                        + " VALUES (33, 7, 7, 70, 4, 'Seller', '', 1, 1, '1690000003')",
                "INSERT INTO expired_auctions (playerID, item_id, item_amount, time, claimed, explanation)"
                        + " VALUES (4, 10, 1000, '1690000004', 1, 'Sold already collected')");
        ImportReport r = run(banked());
        ImportReport.Entry seller = entry(r, "Seller");
        assertEquals(ImportReport.Outcome.IMPORTED, seller.outcome(), r.toString());
        // The bank's 5 of item 546 take the listing's unsold 10; the uncollected claim's 99 coins make a new stack.
        assertEquals(List.of("0 546 15", "1 10 99"), query("SELECT t.slot, t.item_id, t.amount FROM " + ITEMS + " t"
                + " WHERE t.username = 'Seller' AND t.container = 2 ORDER BY t.slot"));
        assertEquals(List.of("0"), query("SELECT count(*) FROM auctions"));
        assertTrue(seller.warnings().stream().anyMatch(w -> w.startsWith("auction house: returned to the bank [auction 1: 10 x item 546"
                + " unsold, claim 1: 99 x item 10 (expired)]")), seller.warnings().toString());
        assertEquals(List.of("auctions 3", "expired_auctions 2"), query("SELECT l.source_table, count(*) FROM import_leftovers l"
                + " WHERE l.import_id = " + seller.importId() + " GROUP BY 1 ORDER BY 1"));

        // A bank already full takes onto a stack it holds, and keeps aside what needs a stack of its own.
        UpstreamFixture.account(db, 12, "Full Bank", "", "");
        List<String> rows = new ArrayList<>();
        for (int i = 0; i < BANK_SIZE; i++) {
            rows.add("INSERT INTO itemstatuses (itemID, catalogID, amount, noted, wielded) VALUES (" + (20000 + i) + ", " + (1000 + i)
                    + ", 1, 0, 0)");
            rows.add("INSERT INTO bank (playerID, itemID, slot) VALUES (12, " + (20000 + i) + ", " + i + ")");
        }
        rows.add("INSERT INTO auctions (itemID, amount, amount_left, price, seller, seller_username, buyer_info, time)"
                + " VALUES (1000, 4, 4, 40, 12, 'Full Bank', '', '1690000005')");
        rows.add("INSERT INTO expired_auctions (playerID, item_id, item_amount, time, explanation) VALUES (12, 10, 50, '1690000006', 'Sold')");
        db.exec(rows.toArray(String[]::new));
        ImportReport full = run(banked());
        ImportReport.Entry f = entry(full, "Full Bank");
        assertEquals(ImportReport.Outcome.IMPORTED, f.outcome(), full.toString());
        assertEquals(List.of(BANK_SIZE + " 5"), query("SELECT count(*), max(t.amount) FROM " + ITEMS + " t"
                + " WHERE t.username = 'Full Bank' AND t.container = 2"));
        assertEquals(List.of("claim 3 10 50"), query("SELECT row_data->>'from', row_data->>'item_id', row_data->>'amount' FROM import_leftovers"
                + " WHERE source_table = 'auction_returns' AND import_id = " + f.importId()));
        assertTrue(f.warnings().stream().anyMatch(w -> w.startsWith("auction house: did not fit the bank of 192 stacks")), f.warnings().toString());
    }

    /**
     * Design §9: a Coleslaw character's auction house comes over into its realm's. The listing still on
     * sale is the new character's, with its amount, what is left of it, its price, buyers and time; the uncollected sale's
     * coins and a cancelled listing's items are its claims to collect. What was sold out, cancelled or collected stays with
     * the source's rows, kept aside, and nothing reaches the bank. The realm's worlds load them as their own, and an import
     * while one runs goes into the same house under the next ids, announced to every world of the realm.
     */
    @Test
    void a_coleslaw_characters_auction_house_is_carried_into_its_realms() throws Exception {
        UpstreamFixture.account(db, 20, "Cole Seller", "", "",
                "INSERT INTO auctions (itemID, amount, amount_left, price, seller, seller_username, buyer_info, time)"
                        + " VALUES (373, 10, 4, 400, 20, 'Cole Seller', '[1690000100: Buyer: x6]', '1690000050')",
                "INSERT INTO auctions (itemID, amount, amount_left, price, seller, seller_username, buyer_info, `sold-out`, time)"
                        + " VALUES (20, 3, 0, 0, 20, 'Cole Seller', '[1690000061: Buyer: x3]', 1, '1690000060')",
                "INSERT INTO auctions (itemID, amount, amount_left, price, seller, seller_username, buyer_info, `sold-out`, was_cancel, time)"
                        + " VALUES (33, 7, 7, 70, 20, 'Cole Seller', '', 1, 1, '1690000070')",
                "INSERT INTO expired_auctions (playerID, item_id, item_amount, time, claimed, explanation)"
                        + " VALUES (20, 10, 600, '1690000100', 0, 'Sold Lobster(373) x6 for 600gp')",
                "INSERT INTO expired_auctions (playerID, item_id, item_amount, time, claimed, explanation)"
                        + " VALUES (20, 33, 7, '1690000071', 0, 'Cancelled')",
                "INSERT INTO expired_auctions (playerID, item_id, item_amount, time, claim_time, claimed, explanation)"
                        + " VALUES (20, 10, 1000, '1690000040', '1690000045', 1, 'Sold already collected')");
        ImportPolicy coleslaw = ImportPolicy.builder().realms(Map.of("coleslaw", Fixtures.KIMCHI)).build();
        ImportReport r;
        try (UpstreamSchema src = db.open()) {
            r = new Importer(deployment, coleslaw, realms()).importAll(src, Importer.Source.database("Coleslaw", EXPORTED),
                    NameChooser.OLD_NAME);
        }
        ImportReport.Entry cole = entry(r, "Cole Seller");
        assertEquals(ImportReport.Outcome.IMPORTED, cole.outcome(), r.toString());
        long id = cole.characterId();
        assertEquals(List.of("kimchi 373 10 4 400 " + id + " Cole Seller [1690000100: Buyer: x6] false false 1690000050"),
                query("SELECT r.name, a.item_id, a.amount, a.amount_left, a.price, a.seller, a.seller_name, a.buyers, a.sold_out,"
                        + " a.cancelled, a.time_ws FROM auctions a JOIN realms r ON r.id = a.realm WHERE a.seller_name = 'Cole Seller'"));
        assertEquals(List.of("kimchi " + id + " 10 600 1690000100 0 false Sold Lobster(373) x6 for 600gp",
                "kimchi " + id + " 33 7 1690000071 0 false Cancelled"), query("SELECT r.name, k.character_id, k.item_id, k.amount,"
                + " k.time_ws, k.claim_ws, k.claimed, k.explanation FROM auction_claims k JOIN realms r ON r.id = k.realm"
                + " WHERE k.character_id = " + id + " ORDER BY k.id"));
        assertEquals(List.of("0"), query("SELECT count(*) FROM " + ITEMS + " t WHERE t.container = 2 AND t.character_id = " + id));
        assertEquals(List.of("auctions 3", "expired_auctions 3"), query("SELECT l.source_table, count(*) FROM import_leftovers l"
                + " WHERE l.import_id = " + cole.importId() + " GROUP BY 1 ORDER BY 1"));
        assertTrue(cole.warnings().stream().anyMatch(w -> w.matches("auction house: carried \\[auction \\d+ as \\d+: 4 x item 373 for 400,"
                + " claim \\d+ as \\d+: 600 x item 10, claim \\d+ as \\d+: 7 x item 33\\]; the source's 3 listings and 3 claims kept aside")),
                cole.warnings().toString());

        // A world of the realm finds them; the other realm's house has none of them.
        WorldNode auctionWorld = deployment.register(4, "Coleslaw", Fixtures.KIMCHI, false);
        try (PgCharacterStore store = new PgCharacterStore(auctionWorld, Fixtures.defaults(), 1)) {
            var tables = store.loadAuctions().join();
            assertEquals(1, tables.auctions().stream().filter(a -> a.seller() == id && !a.soldOut() && a.amountLeft() == 4).count());
            assertEquals(2, tables.claims().stream().filter(k -> k.playerId() == id && !k.claimed()).count());
            assertEquals(List.of("0"), query("SELECT count(*) FROM auctions a JOIN realms r ON r.id = a.realm WHERE r.name = 'radium'"
                    + " AND a.seller_name = 'Cole Seller'"));
            int firstId = tables.auctions().stream().mapToInt(a -> a.id()).max().orElseThrow();

            // While it runs, a later import goes into the same house, under the next id, on the bus to the realm's worlds.
            UpstreamFixture.account(db, 21, "Late Seller", "", "",
                    "INSERT INTO auctions (itemID, amount, amount_left, price, seller, seller_username, buyer_info, time)"
                            + " VALUES (546, 2, 2, 20, 21, 'Late Seller', '', '1690000200')");
            ImportReport late;
            try (UpstreamSchema src = db.open()) {
                late = new Importer(deployment, coleslaw, realms()).importAll(src, Importer.Source.database("Coleslaw", EXPORTED),
                        NameChooser.OLD_NAME);
            }
            ImportReport.Entry l = entry(late, "Late Seller");
            assertEquals(ImportReport.Outcome.IMPORTED, l.outcome(), late.toString());
            assertEquals(List.of((firstId + 1) + " 546 2"), query("SELECT id, item_id, amount_left FROM auctions WHERE seller_name = 'Late Seller'"));
            assertEquals(List.of("0"), query("SELECT count(*) FROM " + ITEMS + " t WHERE t.container = 2 AND t.character_id = " + l.characterId()));
            assertEquals(List.of("1"), query("SELECT count(*) FROM bus_messages WHERE kind = " + fastrsc.backbone.social.Wire.AUCTION
                    + " AND position(convert_to('Late Seller', 'UTF8') in body) > 0"));
        }
    }

    /**
     * A realm whose conf has no auction house (the Radium realm's, {@code spawn_auction_npcs: false}) takes an imported
     * account's listings and claims into its bank under the default {@code carry}, the report saying why.
     */
    @Test
    void auction_rows_go_to_the_bank_of_a_realm_with_no_auction_house() throws Exception {
        UpstreamFixture.account(db, 22, "Ura Seller", "", "",
                "INSERT INTO auctions (itemID, amount, amount_left, price, seller, seller_username, buyer_info, time)"
                        + " VALUES (546, 3, 3, 30, 22, 'Ura Seller', '', '1690000300')",
                "INSERT INTO expired_auctions (playerID, item_id, item_amount, time, explanation) VALUES (22, 10, 40, '1690000301', 'Sold')");
        ImportPolicy carry = ImportPolicy.builder().realms(Map.of("uranium", Fixtures.RADIUM)).build();
        ImportReport r;
        try (UpstreamSchema src = db.open()) {
            r = new Importer(deployment, carry, realms()).importAll(src, Importer.Source.database("Uranium", EXPORTED), NameChooser.OLD_NAME);
        }
        ImportReport.Entry u = entry(r, "Ura Seller");
        assertEquals(ImportReport.Outcome.IMPORTED, u.outcome(), r.toString());
        assertTrue(u.warnings().contains("auction house: realm radium has none (spawn_auction_npcs off), so returned to the bank"),
                u.warnings().toString());
        assertEquals(List.of("0"), query("SELECT count(*) FROM auctions WHERE seller_name = 'Ura Seller'"));
        assertEquals(List.of("0"), query("SELECT count(*) FROM auction_claims WHERE character_id = " + u.characterId()));
        assertEquals(List.of("546 3", "10 40"), query("SELECT t.item_id, t.amount FROM " + ITEMS + " t WHERE t.container = 2"
                + " AND t.character_id = " + u.characterId() + " ORDER BY t.slot"));
    }

    /** Imported clans start empty: the source's membership is kept aside and named in the report, the character in no clan. */
    @Test
    void imported_clans_start_empty() throws Exception {
        db.exec("INSERT INTO clan (id, name, tag, leader) VALUES (1, 'Old Clan', 'OLD', 'Zezima')",
                "INSERT INTO clan_players (clan_id, username, rank) VALUES (1, 'Zezima', 1)");
        ImportReport r = run(uranium());
        ImportReport.Entry z = entry(r, "Zezima");
        assertTrue(z.warnings().stream().anyMatch(w -> w.startsWith("clans start empty: the source's clan membership [clan 1 rank 1]")),
                z.warnings().toString());
        assertEquals(List.of("0", "0"), List.of(query("SELECT count(*) FROM clans").getFirst(), query("SELECT count(*) FROM clan_members")
                .getFirst()));
        assertEquals(List.of("clan_players"), query("SELECT source_table FROM import_leftovers WHERE source_table = 'clan_players'"
                + " AND import_id = " + z.importId()));
    }

    /**
     * The source's bans, mutes and offences are recorded with the import and otherwise ignored, the cache's mutes too: an
     * account banned for good, and one whose timed ban was still in force when the source was read, import as any other,
     * no sanction made and no ban at their login.
     */
    @Test
    void source_bans_and_mutes_are_ignored() throws Exception {
        UpstreamFixture.account(db, 7, "Timed Ban", ", banned, offences", ", '1800000000000', 2");
        ImportReport r = run(uranium());
        assertEquals(ImportReport.Outcome.IMPORTED, entry(r, "Banned Guy").outcome(), r.toString());
        assertEquals(ImportReport.Outcome.IMPORTED, entry(r, "Timed Ban").outcome(), r.toString());
        assertEquals(List.of("0"), query(SANCTIONED));
        assertEquals(List.of("Banned Guy -1 0 0", "Was Muted 0 1800000000000 3", "Timed Ban 1800000000000 0 2"), query("SELECT"
                + " source_username, source_banned, source_muted, source_offences FROM imports WHERE source_account IN (2, 6, 7)"
                + " ORDER BY source_account"));
        assertEquals(List.of("ignored: banned 1800000000000, muted 0, offences 2"), entry(r, "Timed Ban").warnings());
        assertEquals(List.of("ignored: banned -1, muted 0, offences 0"), entry(r, "Banned Guy").warnings());
        WorldNode node = deployment.register(2, "Two", Fixtures.RADIUM, false);
        try (PgCharacterStore store = new PgCharacterStore(node, Fixtures.defaults(), 1)) {
            for (String name : List.of("banned guy", "timed ban")) {
                assertEquals(0, store.loginData(name).join().orElseThrow().banned(), name);
            }
        } finally {
            node.close();
        }
        assertEquals(List.of("tutorial"), query("SELECT k.name FROM characters c JOIN accounts a ON a.id = c.account_id,"
                + " unnest(c.cache_key) u(id) JOIN cache_keys k ON k.id = u.id WHERE a.username = 'Was Muted'"));
        ImportReport.Entry muted = r.entries().stream().filter(e -> e.candidate().username().equals("Was Muted")).findFirst().orElseThrow();
        assertTrue(muted.warnings().stream().anyMatch(w -> w.startsWith("ignored: the source's mutes")), muted.toString());
    }

    /** Presets written as upstream's save writes them (GameDatabase.java:895-948), with the realm's stand-in definitions. */
    static String presetHex(List<int[]> inventory, List<int[]> equipment) {
        return java.util.HexFormat.of().formatHex(presetBytes(inventory, 30, true)) + "/"
                + java.util.HexFormat.of().formatHex(presetBytes(equipment, 14, false));
    }

    /** Per slot -1, or the id in two bytes, the noted byte (the inventory's alone) and the amount of a stack or a note. */
    private static byte[] presetBytes(List<int[]> items, int slots, boolean inventory) {
        java.io.ByteArrayOutputStream b = new java.io.ByteArrayOutputStream();
        java.io.DataOutputStream d = new java.io.DataOutputStream(b);
        try {
            for (int i = 0; i < slots; i++) {
                int at = i;
                int[] it = items.stream().filter(x -> x[0] == at).findFirst().orElse(null);
                if (it == null) {
                    d.writeByte(-1);
                    continue;
                }
                d.writeShort(it[1]);
                boolean noted = inventory && it[3] == 1;
                if (inventory) {
                    d.writeByte(noted ? 1 : 0);
                }
                if (STACKS.test(it[1]) || noted) {
                    d.writeInt(it[2]);
                }
            }
        } catch (java.io.IOException e) {
            throw new IllegalStateException(e);
        }
        return b.toByteArray();
    }

    /**
     * An account with bank presets as upstream's servers leave them: slot 0's as a SQLite server writes it, hex text in
     * apostrophes, by upstream's own statement (bank_presets.xml:7-8, NamedParameterQuery.java:84-85), unless
     * {@code blobs}; slot 1's as a MySQL server does, a BLOB; and a row of a slot past the two presets, which no load can
     * read. Slot 0 loads coins, three noted swordfish and a dagger, and wears a helmet and the dagger; slot 1 loads air
     * runes.
     */
    static void presetter(UpstreamDb db, int id, String username, boolean blobs) throws Exception {
        String[] zero = presetHex(List.of(new int[] {0, 10, 5000, 0}, new int[] {2, 546, 3, 1}, new int[] {5, 62, 1, 0}),
                List.of(new int[] {0, 104, 1, 0}, new int[] {4, 62, 1, 0})).split("/");
        String[] one = presetHex(List.of(new int[] {29, 33, 250, 0}), List.of()).split("/");
        String[] past = presetHex(List.of(), List.of()).split("/");
        String first = blobs ? "X'" + zero[0] + "', X'" + zero[1] + "'" : "\"'" + zero[0] + "'\", \"'" + zero[1] + "'\"";
        UpstreamFixture.account(db, id, username, "", "",
                "INSERT INTO bankpresets (playerID, slot, inventory, equipment) VALUES (" + id + ", 0, " + first + "),"
                        + " (" + id + ", 1, X'" + one[0] + "', X'" + one[1] + "'), (" + id + ", 5, X'" + past[0] + "', X'" + past[1] + "')");
    }

    /** The presets {@link #presetter} carries, as character_presets rows: preset, container, slot, item, amount, noted. */
    static final List<String> PRESETTER_ROWS = List.of("0 0 0 10 5000 false", "0 0 2 546 3 true", "0 0 5 62 1 false", "0 1 0 104 1 false",
            "0 1 4 62 1 false", "1 0 29 33 250 false");

    /**
     * Bank presets come over into a realm that keeps them, read as upstream's load reads their bytes, from hex text as from
     * a BLOB; a row no load can read is kept aside and named, and a realm without presets keeps them all aside.
     */
    @Test
    void bank_presets_come_over_where_the_realm_keeps_them() throws Exception {
        presetter(db, 20, "Presetter", false);
        ImportPolicy cabbage = ImportPolicy.builder().realms(Map.of("uranium", Fixtures.KIMCHI)).build();
        ImportReport.Entry e;
        try (UpstreamSchema src = db.open()) {
            e = new Importer(deployment, cabbage, realms()).importOne(src, 20, Importer.Source.database("Uranium", EXPORTED), "Presetter");
        }
        assertEquals(ImportReport.Outcome.IMPORTED, e.outcome(), e.toString());
        assertEquals(List.of("bank presets that do not read kept aside: [preset 5: past the 2 presets]", "kept aside: [bankpresets]"),
                e.warnings());
        assertEquals(PRESETTER_ROWS, query("SELECT preset, container, slot, item_id, amount, noted FROM " + PRESETS + " p"
                + " ORDER BY preset, container, slot"));
        assertEquals(List.of("bankpresets 5"), query("SELECT source_table, row_data->>'slot' FROM import_leftovers"));
        assertEquals(List.of(ImportReport.Entry.text(e.warnings())), query("SELECT report FROM imports WHERE id = " + e.importId()),
                "the row keeps the report as printed");
        assertTrue(e.toString().endsWith(" [" + ImportReport.Entry.text(e.warnings()) + "]"), e.toString());
        WorldNode node = deployment.register(2, "Two", Fixtures.KIMCHI, false);
        try (PgCharacterStore store = new PgCharacterStore(node, Fixtures.defaults(), 1)) {
            CharacterRow row = store.load("presetter").join().orElseThrow();
            assertEquals(List.of(new CharacterRow.Slot(29, 33, 250, false, false)), row.presets().get(1).inventory());
            assertEquals(List.of(), row.presets().get(1).equipment());
        } finally {
            node.close();
        }

        UpstreamFixture.account(db, 21, "Bad Bytes", "", "",
                "INSERT INTO bankpresets (playerID, slot, inventory, equipment) VALUES (21, 0, X'07D000', X''), (21, 1, X'000A00', X'')");
        try (UpstreamSchema src = db.open()) {
            e = new Importer(deployment, cabbage, realms()).importOne(src, 21, Importer.Source.database("Uranium", EXPORTED), "Bad Bytes");
        }
        assertEquals(List.of("bank presets that do not read kept aside: [preset 0: item 2000 has no definition in the realm, preset 1: its"
                + " bytes end early]", "kept aside: [bankpresets]"), e.warnings());

        presetter(db, 22, "Elsewhere", false);
        try (UpstreamSchema src = db.open()) {
            e = new Importer(deployment, uranium(), realms()).importOne(src, 22, Importer.Source.database("Uranium", EXPORTED), "Elsewhere");
        }
        assertEquals(List.of("bank presets kept aside: the realm has none (want_bank_presets)", "kept aside: [bankpresets]"), e.warnings());
        assertEquals(List.of("3"), query("SELECT count(*) FROM import_leftovers WHERE import_id = " + e.importId()));
        assertEquals(List.of("0"), query("SELECT count(*) FROM character_presets p JOIN characters c ON c.id = p.character_id"
                + " JOIN realms r ON r.id = c.realm WHERE r.name = 'radium'"));
    }

    /**
     * The name is the importer's choice: asked again with each refusal (held by name or by hash, against the name
     * rules), taken up once free, the old name kept as the former name a rename leaves.
     */
    @Test
    void the_chosen_name_is_checked_and_asked_again() throws Exception {
        List<String> asked = new ArrayList<>();
        java.util.Iterator<String> answers = List.of("Taken Name", "Taken=Name", "a", "Mod Bob", "x@y", "Fresh Name").iterator();
        NameChooser names = (c, refused) -> {
            if (!c.username().equals("Taken Name")) {
                return refused == null ? c.username() : null;
            }
            asked.add(String.valueOf(refused));
            return answers.next();
        };
        ImportReport r = run(uranium(), names);
        ImportReport.Entry taken = r.entries().stream().filter(e -> e.candidate().username().equals("Taken Name")).findFirst().orElseThrow();
        assertEquals(ImportReport.Outcome.IMPORTED, taken.outcome(), r.toString());
        assertEquals(List.of("null", "Taken Name is taken", "Taken=Name is taken", "a name is two to twelve characters",
                "Mod Bob is not allowed", "a name holds letters, digits and single spaces, with none at either end"), asked);
        assertEquals(List.of("Fresh Name Taken Name"), query("SELECT username, former_name FROM accounts WHERE username = 'Fresh Name'"));
        assertEquals(List.of("Taken Name 0 import"), query("SELECT f.former_name, f.change_type, f.changed_by FROM account_former_names f"
                + " JOIN accounts a ON a.id = f.account_id WHERE a.username = 'Fresh Name'"));
        // Only the refusal made inside an import would leave a row; these were all answered before.
        assertEquals(List.of("1"), query("SELECT count(*) FROM imports WHERE source_account = 5"));
        assertEquals(List.of("TAKEN NAME is taken"), List.of(new Importer(deployment, uranium(), realms())
                .nameRefusal("TAKEN NAME", Fixtures.RADIUM)));
    }

    /**
     * An old name only an Admin gives forces a new one, as a reserved name does, in any case: refused at "name" with no
     * other chosen, else asked again until one passes, the old name kept as the former name.
     * A deliberate deviation (design §2, D-admin-only-names).
     */
    @Test
    void an_old_name_only_an_admin_gives_forces_a_new_one() throws Exception {
        UpstreamFixture.account(db, 7, "Shar", "", "");
        List<String> asked = new ArrayList<>();
        java.util.Iterator<String> answers = List.of("SHAR", "sHaR", "Sharon").iterator();
        NameChooser names = (c, refused) -> {
            if (!c.username().equals("Shar")) {
                return refused == null ? c.username() : null;
            }
            asked.add(String.valueOf(refused));
            return refused == null ? c.username() : answers.next();
        };
        ImportReport r = run(uranium(), names);
        assertEquals(ImportReport.Outcome.IMPORTED, entry(r, "Shar").outcome(), r.toString());
        assertEquals(List.of("null", "Shar is not allowed", "SHAR is not allowed", "sHaR is not allowed"), asked);
        assertEquals(List.of("Sharon Shar"), query("SELECT username, former_name FROM accounts WHERE lower(username) LIKE 'shar%'"));
        assertEquals("Shar is not allowed", new Importer(deployment, uranium(), realms()).nameRefusal("Shar", Fixtures.RADIUM));
    }

    /**
     * An old name only an Admin gives, with no other chosen, refuses at "name".
     * A deliberate deviation (design §2, D-admin-only-names).
     */
    @Test
    void an_old_name_only_an_admin_gives_refuses_with_no_other_chosen() throws Exception {
        UpstreamFixture.account(db, 7, "Shar", "", "");
        ImportReport.Entry e = entry(run(uranium()), "Shar");
        assertEquals("name", e.hook());
        assertEquals("Shar is not allowed, and no other name was chosen", e.why());
        assertEquals(List.of(), query("SELECT username FROM accounts WHERE lower(username) LIKE 'shar%'"));
    }

    /** A name chosen in another case is the same name: imported so, with a capitalization change recorded. */
    @Test
    void a_new_capitalization_is_a_capitalization_change() throws Exception {
        run(uranium(), (c, refused) -> refused == null ? c.username().toLowerCase(java.util.Locale.ROOT) : null);
        assertEquals(List.of("zezima Zezima"), query("SELECT username, former_name FROM accounts WHERE username = 'zezima'"));
        assertEquals(List.of("Zez 1", "Zezima 2"), query("SELECT f.former_name, f.change_type FROM account_former_names f"
                + " JOIN accounts a ON a.id = f.account_id WHERE a.username = 'zezima' ORDER BY f.ord"));
    }

    /** The console's prompt: an empty line takes the old name, a refusal is said before asking again, the end gives up. */
    @Test
    void the_console_prompt_defaults_to_the_old_name() {
        ImportPolicy.Candidate c = new ImportPolicy.Candidate("Uranium", 1, "Zezima", EXPORTED);
        java.io.ByteArrayOutputStream shown = new java.io.ByteArrayOutputStream();
        java.io.PrintStream out = new java.io.PrintStream(shown, true, java.nio.charset.StandardCharsets.UTF_8);
        NameChooser prompt = NameChooser.prompt(new java.io.BufferedReader(new java.io.StringReader("\n  Lynx  \n")), out);
        assertEquals("Zezima", prompt.choose(c, null));
        assertEquals("Lynx", prompt.choose(c, "Zezima is taken"));
        assertEquals(null, prompt.choose(c, "Lynx is taken"));
        assertEquals("Uranium #1 Zezima, name [Zezima]: " + "  Zezima is taken. Choose another.\n"
                + "Uranium #1 Zezima, name [Zezima]: " + "  Lynx is taken. Choose another.\n" + "Uranium #1 Zezima, name [Zezima]: \n",
                shown.toString(java.nio.charset.StandardCharsets.UTF_8));
    }

    /** The realm map is the deployment config's: the example file is this project's deployment. */
    @Test
    void the_realm_map_is_configuration() throws Exception {
        fastrsc.backbone.DeploymentConfig config = fastrsc.backbone.DeploymentConfig.read(Path.of("deployment.example.properties"));
        assertEquals(Map.of("preservation", "radium", "uranium", "radium", "cabbage", "kimchi", "coleslaw", "kimchi"),
                config.imports());
        ImportPolicy policy = ImportPolicy.builder().realms(config.imports()).build();
        for (String[] k : new String[][] {{"Preservation", "radium"}, {"URANIUM", "radium"}, {"Cabbage", "kimchi"},
            {"coleslaw", "kimchi"}}) {
            assertEquals(java.util.Optional.of(k[1]), policy.realmFor(new ImportPolicy.Candidate(k[0], 1, "x", 0)));
        }
        assertEquals(java.util.Optional.empty(), policy.realmFor(new ImportPolicy.Candidate("OpenPK", 1, "x", 0)));
    }

    /**
     * The command line on a deployment config: each realm shaped by its world's conf and item definitions, the source
     * mapped by the config, each name asked on the console, an empty line keeping the old one. Needs
     * {@code -Dfastrsc.dataRoot}.
     */
    @Test
    void the_command_line_imports_into_the_configured_realm() throws Exception {
        String root = TestInputs.dataRoot().toString();
        Path props = dir.resolve("deployment.properties");
        java.nio.file.Files.writeString(props, String.join("\n", "database.url = " + url, "database.user = postgres",
                "realms = radium, kimchi", "world.1.name = Uranium", "world.1.realm = radium", "world.1.data_root = " + root,
                "world.1.conf = uranium.conf", "world.4.name = Coleslaw", "world.4.realm = kimchi", "world.4.data_root = " + root,
                "world.4.conf = uranium.conf", "world.4.overrides = want_runecraft=true, want_harvesting=true, account_recovery=false", "import.uranium = radium",
                "import.coleslaw = kimchi", ""));
        fastrsc.backbone.DeploymentConfig config = fastrsc.backbone.DeploymentConfig.read(props);
        Map<String, Importer.Realm> shapes = ImportCli.realms(config);
        assertEquals(AUTHENTIC_SKILLS, shapes.get("radium").skills());
        assertEquals(List.of("runecraft", "harvesting"), shapes.get("kimchi").skills().subList(18, 20));
        assertEquals(5, shapes.get("radium").wieldPosition().applyAsInt(104));
        assertEquals(192, shapes.get("radium").maxBankSize());
        assertEquals(4, shapes.get("radium").wieldPosition().applyAsInt(62));
        assertEquals(-1, shapes.get("radium").wieldPosition().applyAsInt(10));
        // account_recovery as each realm's world reads it, its overrides included: upstream's unless set.
        assertTrue(shapes.get("radium").accountRecovery());
        assertTrue(!shapes.get("kimchi").accountRecovery());
        java.io.InputStream in = System.in;
        java.io.PrintStream out = System.out;
        java.io.ByteArrayOutputStream shown = new java.io.ByteArrayOutputStream();
        try {
            // Zezima and Banned Guy keep their names; Old Admin's is reserved, so it is asked again; Seller keeps its name; Taken
            // Name's is held, so it is asked again; Was Muted keeps its name.
            System.setIn(new java.io.ByteArrayInputStream("\n\n\nOld Boss\n\n\nFresh Name\n\n".getBytes(
                    java.nio.charset.StandardCharsets.UTF_8)));
            System.setOut(new java.io.PrintStream(shown, true, java.nio.charset.StandardCharsets.UTF_8));
            ImportCli.main(new String[] {props.toString(), "sqlite", file.toString(), "Coleslaw"});
        } finally {
            System.setIn(in);
            System.setOut(out);
        }
        String report = shown.toString(java.nio.charset.StandardCharsets.UTF_8);
        assertTrue(report.contains("Coleslaw#5 Taken Name: imported into kimchi"), report);
        assertTrue(report.contains("Coleslaw#3 Old Admin: imported into kimchi"), report);
        assertTrue(report.contains("Old Admin is not allowed. Choose another."), report);
        assertEquals(List.of("Banned Guy kimchi", "Fresh Name kimchi", "Old Boss kimchi", "Seller kimchi", "Was Muted kimchi",
                "Zezima kimchi"), query("SELECT a.username, r.name FROM characters c JOIN accounts a ON a.id = c.account_id"
                + " JOIN realms r ON r.id = c.realm WHERE r.name = 'kimchi' ORDER BY 1"));
        assertEquals(List.of("10"), query("SELECT u.rank FROM accounts a JOIN users u ON u.id = a.user_id WHERE a.username = 'Old Boss'"));
        // Into a realm with account_recovery off, Zezima's recovery rows stay behind, the report saying so.
        assertEquals(List.of("0"), query("SELECT (SELECT count(*) FROM account_recovery) + (SELECT count(*) FROM account_contact_details)"
                + " + (SELECT count(*) FROM account_recovery_attempts) + (SELECT count(*) FROM account_security_changes)"));
        assertTrue(report.contains("not carried, account_recovery off: recovery questions"), report);
    }

    /** Zezima comes over whole: every table into its place, what has none kept aside, the provenance recorded. */
    @Test
    void an_account_comes_over_whole() throws Exception {
        ImportReport r = run(uranium());
        ImportReport.Entry z = r.imported().getFirst();
        assertEquals("Zezima", z.candidate().username());
        WorldNode node = deployment.register(2, "Two", Fixtures.RADIUM, false);
        try (PgCharacterStore store = new PgCharacterStore(node, Fixtures.defaults(), 1)) {
            CharacterRow row = store.load("zezima").join().orElseThrow();
            assertEquals(z.characterId(), row.id());
            assertEquals(10, row.groupId());
            assertEquals(120, row.x());
            assertEquals(640, row.y());
            assertEquals(1_600_000_000L, row.createdAt());
            assertEquals(1_700_000_000L, row.lastLogin());
            assertEquals("1.2.3.4", row.lastIp());
            assertEquals(7500, row.fatigue());
            assertEquals(2, row.combatStyle());
            assertEquals(12, row.questPoints());
            assertEquals(40, row.level()[0]);
            assertEquals(41, row.maxLevel()[0]);
            assertEquals(150_000, row.xp()[0]);
            assertEquals(33, row.level()[3]);
            assertEquals(18, row.level().length);
            assertEquals(List.of(new CharacterRow.Slot(0, 10, 25_000, false, false), new CharacterRow.Slot(1, 546, 7, true, false)),
                    row.inventory());
            assertEquals(List.of(new CharacterRow.Slot(0, 104, 1, false, true), new CharacterRow.Slot(4, 62, 1, false, true)),
                    row.equipment());
            assertEquals(List.of(new CharacterRow.Slot(0, 20, 1, false, false), new CharacterRow.Slot(1, 33, 400, false, false)),
                    row.bank());
            assertEquals("{death_location=lumbridge, last_spell_cast=123456789, setting_block_global_friend=false, tutorial=1}",
                    row.cache().toString());
            assertEquals(Long.class, row.cache().get("last_spell_cast").getClass());
            assertEquals(List.of(7, 2, 15), List.copyOf(row.quests().keySet()));
            assertEquals(Map.of(3, 20, 11, 4), row.kills());
            assertEquals(new CharacterRow.Counts(3, 4, 55), row.counts());
            assertEquals(new CharacterRow.Settings(0, 1, 0, 0, false, false, false), row.settings());
            assertEquals(new CharacterRow.Appearance(5, 8, 14, 0, 1, 2, false), row.appearance());
            assertEquals(new CharacterRow.IronMan(1, 0, 0), row.ironMan());
            assertEquals(List.of(new CharacterRow.Friend(Logins.usernameToHash("Lynx Titan"), "Lynx Titan", "")), row.friends());
            assertEquals(List.of(new CharacterRow.Ignore(Logins.usernameToHash("spammer"), 0)), row.ignores());
            assertTrue(row.password().startsWith("$2y$10$"));
        } finally {
            node.close();
        }
        assertEquals(List.of("Zez"), query("SELECT former_name FROM accounts WHERE username = 'Zezima'"));
        assertEquals(List.of("0 Zez 1 1650000000 Zezima wanted a new one"),
                query("SELECT ord, former_name, change_type, changed_ws, changed_by, reason FROM account_former_names"));
        assertEquals(List.of("database Uranium 1 Zezima 1700000000000 false radium imported"),
                query("SELECT i.source_kind, i.source_server, i.source_account, i.source_username, i.exported_ms, i.signed, r.name,"
                        + " i.outcome FROM imports i JOIN realms r ON r.id = i.realm WHERE i.source_account = 1"));
        assertEquals(List.of("capped_experience", "skills"),
                query("SELECT DISTINCT source_table FROM import_leftovers WHERE import_id = " + z.importId() + " ORDER BY 1"));
        List<String> skills = query("SELECT row_data->>'skill', row_data->>'current', row_data->>'xp' FROM import_leftovers"
                + " WHERE source_table = 'skills' AND import_id = " + z.importId());
        assertEquals(List.of("harvesting 9 1200"), skills);
        // The recovery rows come over too (ImportRecoveryTest), none of them kept aside.
        assertEquals(List.of("2 1 2 6"), query("SELECT (SELECT count(*) FROM account_recovery), (SELECT count(*) FROM"
                + " account_contact_details), (SELECT count(*) FROM account_recovery_attempts), (SELECT count(*) FROM account_security_changes)"));
    }

    /** Each open question, once decided, is a line in the policy: a demotion, the market carried. */
    @Test
    void decided_policies_carry_what_they_say() throws Exception {
        ImportPolicy policy = ImportPolicy.builder()
                .realms(Map.of("uranium", Fixtures.RADIUM))
                .groups(new ImportPolicy.GroupDecision.Demote())
                .market(new ImportPolicy.MarketDecision.Carry())
                .build();
        // The realm with an auction house to carry into, as Cabbage's conf has one.
        Map<String, Importer.Realm> houses = new java.util.HashMap<>(realms());
        houses.put(Fixtures.RADIUM, realm(AUTHENTIC_SKILLS, false, true, true));
        ImportReport r;
        try (UpstreamSchema src = db.open()) {
            r = new Importer(deployment, policy, houses).importAll(src, Importer.Source.database("Uranium", EXPORTED),
                    (c, refused) -> refused == null ? c.username() : "Imported" + c.sourceAccount());
        }
        assertEquals(6, r.imported().size(), r.toString());
        // Old Admin's name breaks the name rules ("admin" set apart, CharacterCreateRequest.java:317-394), so it was asked again.
        assertEquals(List.of("10 Old Admin"), query("SELECT u.rank, a.former_name FROM characters c JOIN accounts a"
                + " ON a.id = c.account_id JOIN users u ON u.id = a.user_id WHERE a.username = 'Imported3'"));
        assertEquals(List.of("radium 1 546 10 500 Seller"), query("SELECT r.name, a.id, a.item_id, a.amount, a.price, a.seller_name"
                + " FROM auctions a JOIN realms r ON r.id = a.realm"));
        assertEquals(List.of("true"), query("SELECT a.seller = c.id FROM auctions a, characters c JOIN accounts i ON i.id = c.account_id"
                + " WHERE i.username = 'Seller'"));
        assertEquals(List.of("radium 1 10 99 expired"), query("SELECT r.name, k.id, k.item_id, k.amount, k.explanation"
                + " FROM auction_claims k JOIN realms r ON r.id = k.realm"));
        assertEquals(List.of("Imported5 Taken Name"), query("SELECT username, former_name FROM accounts WHERE username = 'Imported5'"));
    }

    /**
     * One import per source character, ever: a second is refused whatever name is chosen, whichever importer runs it,
     * and two at once import once; a refused import does not count.
     */
    @Test
    void each_source_character_imports_once_ever() throws Exception {
        ImportPolicy.Candidate taken = new ImportPolicy.Candidate("Uranium", 5, "Taken Name", EXPORTED);
        run(uranium());
        assertEquals(List.of("refused name"), query("SELECT outcome, hook FROM imports WHERE source_account = 5"));
        long first = Long.parseLong(query("SELECT c.id FROM characters c JOIN accounts a ON a.id = c.account_id"
                + " WHERE a.username = 'Zezima'").getFirst());
        db.exec("UPDATE players SET x = 300 WHERE id = 1");
        ImportReport again = run(uranium(), (c, refused) -> refused == null ? c.username() + "x" : null);
        for (ImportReport.Entry e : again.entries()) {
            if (List.of("Zezima", "Banned Guy", "Was Muted").contains(e.candidate().username())) {
                assertEquals("repeat", e.hook(), again.toString());
            }
        }
        assertEquals(ImportReport.Outcome.IMPORTED, again.entries().stream().filter(e -> e.candidate().equals(taken)).findFirst()
                .orElseThrow().outcome(), again.toString());
        assertEquals(List.of(first + " 120"), query("SELECT c.id, c.x FROM characters c JOIN accounts a ON a.id = c.account_id"
                + " WHERE a.username = 'Zezima'"));
        assertEquals(List.of("0"), query("SELECT count(*) FROM accounts WHERE username = 'Zezimax'"));
        // Two importers at once, each with its own name for the account: one imports, the other is refused.
        UpstreamFixture.account(db, 7, "Twice", "", "");
        java.util.concurrent.CyclicBarrier together = new java.util.concurrent.CyclicBarrier(2);
        List<java.util.concurrent.CompletableFuture<ImportReport.Entry>> both = new ArrayList<>();
        for (String name : List.of("Twice One", "Twice Two")) {
            both.add(java.util.concurrent.CompletableFuture.supplyAsync(() -> {
                try (UpstreamSchema src = db.open()) {
                    together.await();
                    return new Importer(deployment, uranium(), realms()).importOne(src, 7,
                            Importer.Source.database("URANIUM", EXPORTED), name);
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
        assertEquals(List.of("1"), query("SELECT count(*) FROM imports WHERE source_account = 7 AND outcome = 'imported'"));
        assertThrows(Exception.class, () -> query("INSERT INTO imports (source_kind, source_server, source_account, source_username,"
                + " exported_ms, signed, outcome, report, source_banned, source_muted, source_offences)"
                + " VALUES ('database', 'uranium', 7, 'Twice', 0, false, 'imported', '', '0', '0', 0) RETURNING id"));
    }
}
