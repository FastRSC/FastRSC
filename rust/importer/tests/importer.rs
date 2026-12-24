//! The importer on an upstream-schema SQLite fixture (design §9): `ImporterTest`'s cases
//! (backbone/src/test/java/fastrsc/backbone/importer/ImporterTest.java), each with its expectations.

mod support;

use fastrsc_backbone::database::Config;
use fastrsc_backbone::deployment::Deployment;
use fastrsc_backbone::sql::Failure;
use fastrsc_importer::{
    Candidate, Entry, GroupDecision, ImportPolicy, ImportReport, Importer, MarketDecision, NameChooser, Outcome, Realm,
    Source, UpstreamSchema, import_cli, import_policy, name_chooser,
};
use fastrsc_prelogin::usernames::username_to_hash;
use fastrsc_server::market::auction_store::AuctionStore;
use fastrsc_server::model::player::player_cache::CacheValue;
use fastrsc_server::persist::CharacterStore;
use fastrsc_server::persist::character_row::{Appearance, CacheMap, Counts, Friend, Ignore, IronMan, Settings, Slot};
use std::collections::{BTreeMap, HashMap};
use std::path::PathBuf;
use std::sync::{Arc, Barrier};
use support::common::Postgres;
use support::importer_test::*;
use support::pg::{self, KIMCHI, RADIUM};
use support::upstream::{self, Sqlite, UpstreamDb, account, sql};
use support::{TempDir, inputs};

struct Test {
    dir: TempDir,
    file: PathBuf,
    db: Sqlite,
    config: Config,
    deployment: Deployment,
    _pg: Arc<Postgres>,
}

impl Drop for Test {
    fn drop(&mut self) {
        self.deployment.close();
    }
}

/// `@BeforeEach`: the fixture with every account, and a fresh deployment whose registration holds "taken name".
fn up() -> Option<Test> {
    let dir = TempDir::new();
    let file = dir.resolve("upstream.db");
    let db = upstream::create(&file, true)?;
    accounts(&db);
    let pg = pg::server()?;
    let config = pg::fresh(&pg);
    let deployment = pg::taken_name(&config);
    Some(Test { dir, file, db, config, deployment, _pg: pg })
}

fn old_names() -> impl FnMut(&Candidate, Option<&str>) -> Option<String> {
    name_chooser::old_name
}

impl Test {
    fn run(&self, policy: Arc<dyn ImportPolicy>) -> ImportReport {
        self.run_named(policy, &mut old_names())
    }

    fn run_named(&self, policy: Arc<dyn ImportPolicy>, names: &mut dyn NameChooser) -> ImportReport {
        self.import_all(policy, realms(), "Uranium", names)
    }

    fn import_all(
        &self,
        policy: Arc<dyn ImportPolicy>,
        realms: HashMap<String, Realm>,
        server: &str,
        names: &mut dyn NameChooser,
    ) -> ImportReport {
        let mut src = self.db.open();
        let r = Importer::new(&self.deployment, policy, realms)
            .import_all(&mut src, &Source::database(server, EXPORTED), names)
            .unwrap_or_else(|e| panic!("{e}"));
        src.close().expect("the source closes");
        r
    }

    fn import_one(&self, policy: Arc<dyn ImportPolicy>, id: i64, name: &str) -> Entry {
        let mut src = self.db.open();
        let e = Importer::new(&self.deployment, policy, realms())
            .import_one(&mut src, id, &Source::database("Uranium", EXPORTED), Some(name))
            .unwrap_or_else(|e| panic!("{e}"));
        src.close().expect("the source closes");
        e
    }

    fn query(&self, sql: &str) -> Vec<String> {
        pg::query(self.deployment.db(), sql)
    }

    fn exec(&self, statements: &[&str]) {
        self.db.exec(&sql(statements));
    }
}

fn entry<'r>(r: &'r ImportReport, username: &str) -> &'r Entry {
    r.entries.iter().find(|e| e.candidate.username == username).unwrap_or_else(|| panic!("no {username} in {r}"))
}

fn hook_or_imported(e: &Entry) -> String {
    if e.outcome == Outcome::Imported { "imported".to_string() } else { e.hook.clone().unwrap_or_default() }
}

/// With no source mapped, every account is refused at "realm", and each refusal is recorded.
#[test]
fn an_unmapped_source_refuses_and_reports() {
    let Some(t) = up() else { return };
    let r = t.run(import_policy::unmapped());
    assert_eq!(6, r.refused().len());
    for e in &r.entries {
        assert_eq!(Some("realm"), e.hook.as_deref());
    }
    assert_eq!(
        strings(&[
            "Uranium 1 Zezima 1700000000000 refused realm",
            "Uranium 2 Banned Guy 1700000000000 refused realm",
            "Uranium 3 Old Admin 1700000000000 refused realm",
            "Uranium 4 Seller 1700000000000 refused realm",
            "Uranium 5 Taken Name 1700000000000 refused realm",
            "Uranium 6 Was Muted 1700000000000 refused realm",
        ]),
        t.query(
            "SELECT source_server, source_account, source_username, exported_ms, outcome, hook FROM imports ORDER BY id"
        )
    );
    assert_eq!(strings(&["1"]), t.query("SELECT count(*) FROM accounts"));
}

/// With the realm mapped, the design's rules (§9) hold: a ban and a mute are ignored, a staff account comes over as
/// a player, auction rows go to the realm's auction house, and an old name that is held, or reserved ("Old Admin":
/// "admin" set apart), with no other chosen refuses at "name".
#[test]
fn the_users_rules_hold_by_default() {
    let Some(t) = up() else { return };
    let r = t.run(uranium());
    let hooks: HashMap<String, String> =
        r.entries.iter().map(|e| (e.candidate.username.clone(), hook_or_imported(e))).collect();
    let expected: HashMap<String, String> = [
        ("Zezima", "imported"),
        ("Banned Guy", "imported"),
        ("Old Admin", "name"),
        ("Seller", "imported"),
        ("Taken Name", "name"),
        ("Was Muted", "imported"),
    ]
    .iter()
    .map(|(k, v)| (k.to_string(), v.to_string()))
    .collect();
    assert_eq!(expected, hooks);
    assert_eq!(Some("Taken Name is taken, and no other name was chosen"), entry(&r, "Taken Name").why.as_deref());
    assert_eq!(Some("Old Admin is not allowed, and no other name was chosen"), entry(&r, "Old Admin").why.as_deref());
}

/// Upstream staff are not fastrsc staff: a staff account named anew (its old name reserved) imports as a player by
/// default, the report naming the source group; the mapping can keep one group, assign another or refuse one.
#[test]
fn staff_import_as_players_unless_the_mapping_says_otherwise() {
    let Some(t) = up() else { return };
    let mut renamed = |c: &Candidate, refused: Option<&str>| -> Option<String> {
        match refused {
            None => Some(c.username.clone()),
            Some(_) if c.username == "Old Admin" => Some("Old Boss".to_string()),
            Some(_) => None,
        }
    };
    let r = t.run_named(uranium(), &mut renamed);
    let admin = entry(&r, "Old Admin");
    assert_eq!(Outcome::Imported, admin.outcome, "{r}");
    assert!(admin.warnings.contains(&"source group 1 (Admin) imported as 10".to_string()), "{:?}", admin.warnings);
    assert_eq!(
        strings(&["10 Old Admin"]),
        t.query(
            "SELECT u.rank, a.former_name FROM characters c JOIN accounts a ON a.id = c.account_id JOIN users u \
             ON u.id = a.user_id WHERE a.username = 'Old Boss'"
        )
    );

    let mapped = configured(
        &[("uranium", RADIUM)],
        &[("import_group.1", "8"), ("import_group.2", "keep"), ("import_group.3", "refuse")],
    )
    .expect("a policy");
    let c = Candidate::new("Uranium", 1, "x", EXPORTED);
    assert_eq!(GroupDecision::Assign(8), mapped.group(&c, 1));
    assert_eq!(GroupDecision::Keep, mapped.group(&c, 2));
    assert!(matches!(mapped.group(&c, 3), GroupDecision::Refuse(_)));
    assert_eq!(GroupDecision::Demote, mapped.group(&c, 0));
    assert_eq!(MarketDecision::Carry, mapped.market(&c, 1, 1));
    account(&t.db, 9, "Old Mod", ", group_id", ", 3", &[]);
    account(&t.db, 10, "Ex Admin Two", ", group_id", ", 1", &[]);
    let mut boss = |c: &Candidate, refused: Option<&str>| -> Option<String> {
        refused.is_none().then(|| c.username.replace("Admin", "Boss"))
    };
    let again = t.run_named(mapped, &mut boss);
    let old_mod = entry(&again, "Old Mod");
    assert_eq!(
        "refused at group: source group 3: refused by import_group.3",
        format!(
            "refused at {}: {}",
            old_mod.hook.as_deref().unwrap_or("null"),
            old_mod.why.as_deref().unwrap_or("null")
        )
    );
    assert_eq!(
        strings(&["8"]),
        t.query(
            "SELECT u.rank FROM characters c JOIN accounts a ON a.id = c.account_id JOIN users u ON u.id = a.user_id \
             WHERE a.username = 'Ex Boss Two'"
        )
    );
    assert!(configured(&[], &[("import_group.1", "4")]).is_err());
}

/// `import_market = bank`: each listing still on sale's unsold items and each claim not collected go to the bank as
/// `Bank.add` puts them, onto a stack of the item, the report saying so; the source's rows are kept aside, and what
/// does not fit a full bank is kept aside too.
#[test]
fn auction_rows_return_to_the_bank_under_import_market_bank() {
    let Some(t) = up() else { return };
    t.exec(&[
        "INSERT INTO itemstatuses (itemID, catalogID, amount, noted, wielded) VALUES (9100, 546, 5, 0, 0)",
        "INSERT INTO bank (playerID, itemID, slot) VALUES (4, 9100, 0)",
        "INSERT INTO auctions (itemID, amount, amount_left, price, seller, seller_username, buyer_info, `sold-out`, time) \
         VALUES (20, 3, 0, 0, 4, 'Seller', 'x', 1, '1690000002')",
        "INSERT INTO auctions (itemID, amount, amount_left, price, seller, seller_username, buyer_info, `sold-out`, was_cancel, time) \
         VALUES (33, 7, 7, 70, 4, 'Seller', '', 1, 1, '1690000003')",
        "INSERT INTO expired_auctions (playerID, item_id, item_amount, time, claimed, explanation) \
         VALUES (4, 10, 1000, '1690000004', 1, 'Sold already collected')",
    ]);
    let r = t.run(banked());
    let seller = entry(&r, "Seller");
    assert_eq!(Outcome::Imported, seller.outcome, "{r}");
    // The bank's 5 of item 546 take the listing's unsold 10; the uncollected claim's 99 coins make a new stack.
    assert_eq!(
        strings(&["0 546 15", "1 10 99"]),
        t.query(&format!(
            "SELECT t.slot, t.item_id, t.amount FROM {ITEMS} t WHERE t.username = 'Seller' AND t.container = 2 ORDER BY t.slot"
        ))
    );
    assert_eq!(strings(&["0"]), t.query("SELECT count(*) FROM auctions"));
    assert!(
        seller.warnings.iter().any(|w| w.starts_with(
            "auction house: returned to the bank [auction 1: 10 x item 546 unsold, claim 1: 99 x item 10 (expired)]"
        )),
        "{:?}",
        seller.warnings
    );
    assert_eq!(
        strings(&["auctions 3", "expired_auctions 2"]),
        t.query(&format!(
            "SELECT l.source_table, count(*) FROM import_leftovers l WHERE l.import_id = {} GROUP BY 1 ORDER BY 1",
            seller.import_id
        ))
    );

    // A bank already full takes onto a stack it holds, and keeps aside what needs a stack of its own.
    account(&t.db, 12, "Full Bank", "", "", &[]);
    let mut rows = Vec::new();
    for i in 0..BANK_SIZE {
        rows.push(format!(
            "INSERT INTO itemstatuses (itemID, catalogID, amount, noted, wielded) VALUES ({}, {}, 1, 0, 0)",
            20000 + i,
            1000 + i
        ));
        rows.push(format!("INSERT INTO bank (playerID, itemID, slot) VALUES (12, {}, {i})", 20000 + i));
    }
    rows.push(
        "INSERT INTO auctions (itemID, amount, amount_left, price, seller, seller_username, buyer_info, time) \
         VALUES (1000, 4, 4, 40, 12, 'Full Bank', '', '1690000005')"
            .to_string(),
    );
    rows.push(
        "INSERT INTO expired_auctions (playerID, item_id, item_amount, time, explanation) VALUES (12, 10, 50, '1690000006', 'Sold')"
            .to_string(),
    );
    t.db.exec(&rows);
    let full = t.run(banked());
    let f = entry(&full, "Full Bank");
    assert_eq!(Outcome::Imported, f.outcome, "{full}");
    assert_eq!(
        vec![format!("{BANK_SIZE} 5")],
        t.query(&format!(
            "SELECT count(*), max(t.amount) FROM {ITEMS} t WHERE t.username = 'Full Bank' AND t.container = 2"
        ))
    );
    assert_eq!(
        strings(&["claim 3 10 50"]),
        t.query(&format!(
            "SELECT row_data->>'from', row_data->>'item_id', row_data->>'amount' FROM import_leftovers \
             WHERE source_table = 'auction_returns' AND import_id = {}",
            f.import_id
        ))
    );
    assert!(
        f.warnings.iter().any(|w| w.starts_with("auction house: did not fit the bank of 192 stacks")),
        "{:?}",
        f.warnings
    );
}

/// Whether `w` matches `auction house: carried \[auction \d+ as \d+: 4 x item 373 for 400, claim \d+ as \d+: 600 x
/// item 10, claim \d+ as \d+: 7 x item 33\]; the source's 3 listings and 3 claims kept aside` whole, as Java's
/// `String.matches` takes it.
fn carried_warning(w: &str) -> bool {
    fn number(s: &str) -> Option<&str> {
        let n = s.bytes().take_while(u8::is_ascii_digit).count();
        (n > 0).then(|| &s[n..])
    }
    let shape = |w: &str| -> Option<()> {
        let mut s = w.strip_prefix("auction house: carried [")?;
        for (i, tail) in [": 4 x item 373 for 400, ", ": 600 x item 10, ", ": 7 x item 33]"].iter().enumerate() {
            s = s.strip_prefix(if i == 0 { "auction " } else { "claim " })?;
            s = number(s)?.strip_prefix(" as ")?;
            s = number(s)?.strip_prefix(tail)?;
        }
        (s == "; the source's 3 listings and 3 claims kept aside").then_some(())
    };
    shape(w).is_some()
}

/// Design §9: a Coleslaw character's auction house comes over into its realm's. The listing still on sale is the new
/// character's, with its amount, what is left of it, its price, buyers and time; the uncollected sale's coins and a
/// cancelled listing's items are its claims to collect. What was sold out, cancelled or collected stays with the
/// source's rows, kept aside, and nothing reaches the bank. The realm's worlds load them as their own, and an import
/// while one runs goes into the same house under the next ids, announced to every world of the realm.
#[test]
fn a_coleslaw_characters_auction_house_is_carried_into_its_realms() {
    let Some(t) = up() else { return };
    account(
        &t.db,
        20,
        "Cole Seller",
        "",
        "",
        &sql(&[
            "INSERT INTO auctions (itemID, amount, amount_left, price, seller, seller_username, buyer_info, time) \
             VALUES (373, 10, 4, 400, 20, 'Cole Seller', '[1690000100: Buyer: x6]', '1690000050')",
            "INSERT INTO auctions (itemID, amount, amount_left, price, seller, seller_username, buyer_info, `sold-out`, time) \
             VALUES (20, 3, 0, 0, 20, 'Cole Seller', '[1690000061: Buyer: x3]', 1, '1690000060')",
            "INSERT INTO auctions (itemID, amount, amount_left, price, seller, seller_username, buyer_info, `sold-out`, was_cancel, time) \
             VALUES (33, 7, 7, 70, 20, 'Cole Seller', '', 1, 1, '1690000070')",
            "INSERT INTO expired_auctions (playerID, item_id, item_amount, time, claimed, explanation) \
             VALUES (20, 10, 600, '1690000100', 0, 'Sold Lobster(373) x6 for 600gp')",
            "INSERT INTO expired_auctions (playerID, item_id, item_amount, time, claimed, explanation) \
             VALUES (20, 33, 7, '1690000071', 0, 'Cancelled')",
            "INSERT INTO expired_auctions (playerID, item_id, item_amount, time, claim_time, claimed, explanation) \
             VALUES (20, 10, 1000, '1690000040', '1690000045', 1, 'Sold already collected')",
        ]),
    );
    let coleslaw = mapping(&[("coleslaw", KIMCHI)]);
    let r = t.import_all(coleslaw.clone(), realms(), "Coleslaw", &mut old_names());
    let cole = entry(&r, "Cole Seller");
    assert_eq!(Outcome::Imported, cole.outcome, "{r}");
    let id = cole.character_id;
    assert_eq!(
        vec![format!("kimchi 373 10 4 400 {id} Cole Seller [1690000100: Buyer: x6] false false 1690000050")],
        t.query(
            "SELECT r.name, a.item_id, a.amount, a.amount_left, a.price, a.seller, a.seller_name, a.buyers, a.sold_out, \
             a.cancelled, a.time_ws FROM auctions a JOIN realms r ON r.id = a.realm WHERE a.seller_name = 'Cole Seller'"
        )
    );
    assert_eq!(
        vec![
            format!("kimchi {id} 10 600 1690000100 0 false Sold Lobster(373) x6 for 600gp"),
            format!("kimchi {id} 33 7 1690000071 0 false Cancelled"),
        ],
        t.query(&format!(
            "SELECT r.name, k.character_id, k.item_id, k.amount, k.time_ws, k.claim_ws, k.claimed, k.explanation \
             FROM auction_claims k JOIN realms r ON r.id = k.realm WHERE k.character_id = {id} ORDER BY k.id"
        ))
    );
    assert_eq!(
        strings(&["0"]),
        t.query(&format!("SELECT count(*) FROM {ITEMS} t WHERE t.container = 2 AND t.character_id = {id}"))
    );
    assert_eq!(
        strings(&["auctions 3", "expired_auctions 3"]),
        t.query(&format!(
            "SELECT l.source_table, count(*) FROM import_leftovers l WHERE l.import_id = {} GROUP BY 1 ORDER BY 1",
            cole.import_id
        ))
    );
    assert!(cole.warnings.iter().any(|w| carried_warning(w)), "{:?}", cole.warnings);

    // A world of the realm finds them; the other realm's house has none of them.
    pg::with_store(&t.deployment, 4, "Coleslaw", KIMCHI, |store| {
        let tables = store.load_auctions().join().expect("the auctions");
        assert_eq!(
            1,
            tables.auctions.iter().filter(|a| i64::from(a.seller) == id && !a.sold_out && a.amount_left == 4).count()
        );
        assert_eq!(2, tables.claims.iter().filter(|k| i64::from(k.player_id) == id && !k.claimed).count());
        assert_eq!(
            strings(&["0"]),
            t.query(
                "SELECT count(*) FROM auctions a JOIN realms r ON r.id = a.realm WHERE r.name = 'radium' \
                 AND a.seller_name = 'Cole Seller'"
            )
        );
        let first_id = tables.auctions.iter().map(|a| a.id).max().expect("an auction");

        // While it runs, a later import goes into the same house, under the next id, on the bus to the realm's
        // worlds.
        account(
            &t.db,
            21,
            "Late Seller",
            "",
            "",
            &sql(&[
                "INSERT INTO auctions (itemID, amount, amount_left, price, seller, seller_username, buyer_info, time) \
                    VALUES (546, 2, 2, 20, 21, 'Late Seller', '', '1690000200')",
            ]),
        );
        let late = t.import_all(coleslaw.clone(), realms(), "Coleslaw", &mut old_names());
        let l = entry(&late, "Late Seller");
        assert_eq!(Outcome::Imported, l.outcome, "{late}");
        assert_eq!(
            vec![format!("{} 546 2", first_id + 1)],
            t.query("SELECT id, item_id, amount_left FROM auctions WHERE seller_name = 'Late Seller'")
        );
        assert_eq!(
            strings(&["0"]),
            t.query(&format!(
                "SELECT count(*) FROM {ITEMS} t WHERE t.container = 2 AND t.character_id = {}",
                l.character_id
            ))
        );
        assert_eq!(
            strings(&["1"]),
            t.query(&format!(
                "SELECT count(*) FROM bus_messages WHERE kind = {} AND position(convert_to('Late Seller', 'UTF8') in body) > 0",
                fastrsc_backbone::social::wire::AUCTION
            ))
        );
    });
}

/// A realm whose conf has no auction house (the Radium realm's, `spawn_auction_npcs: false`) takes an imported
/// account's listings and claims into its bank under the default `carry`, the report saying why.
#[test]
fn auction_rows_go_to_the_bank_of_a_realm_with_no_auction_house() {
    let Some(t) = up() else { return };
    account(
        &t.db,
        22,
        "Ura Seller",
        "",
        "",
        &sql(&[
            "INSERT INTO auctions (itemID, amount, amount_left, price, seller, seller_username, buyer_info, time) \
             VALUES (546, 3, 3, 30, 22, 'Ura Seller', '', '1690000300')",
            "INSERT INTO expired_auctions (playerID, item_id, item_amount, time, explanation) VALUES (22, 10, 40, '1690000301', 'Sold')",
        ]),
    );
    let r = t.import_all(mapping(&[("uranium", RADIUM)]), realms(), "Uranium", &mut old_names());
    let u = entry(&r, "Ura Seller");
    assert_eq!(Outcome::Imported, u.outcome, "{r}");
    assert!(
        u.warnings.contains(
            &"auction house: realm radium has none (spawn_auction_npcs off), so returned to the bank".to_string()
        ),
        "{:?}",
        u.warnings
    );
    assert_eq!(strings(&["0"]), t.query("SELECT count(*) FROM auctions WHERE seller_name = 'Ura Seller'"));
    assert_eq!(
        strings(&["0"]),
        t.query(&format!("SELECT count(*) FROM auction_claims WHERE character_id = {}", u.character_id))
    );
    assert_eq!(
        strings(&["546 3", "10 40"]),
        t.query(&format!(
            "SELECT t.item_id, t.amount FROM {ITEMS} t WHERE t.container = 2 AND t.character_id = {} ORDER BY t.slot",
            u.character_id
        ))
    );
}

/// Imported clans start empty: the source's membership is kept aside and named in the report, the character in no
/// clan.
#[test]
fn imported_clans_start_empty() {
    let Some(t) = up() else { return };
    t.exec(&[
        "INSERT INTO clan (id, name, tag, leader) VALUES (1, 'Old Clan', 'OLD', 'Zezima')",
        "INSERT INTO clan_players (clan_id, username, rank) VALUES (1, 'Zezima', 1)",
    ]);
    let r = t.run(uranium());
    let z = entry(&r, "Zezima");
    assert!(
        z.warnings.iter().any(|w| w.starts_with("clans start empty: the source's clan membership [clan 1 rank 1]")),
        "{:?}",
        z.warnings
    );
    assert_eq!(
        strings(&["0", "0"]),
        vec![t.query("SELECT count(*) FROM clans")[0].clone(), t.query("SELECT count(*) FROM clan_members")[0].clone()]
    );
    assert_eq!(
        strings(&["clan_players"]),
        t.query(&format!(
            "SELECT source_table FROM import_leftovers WHERE source_table = 'clan_players' AND import_id = {}",
            z.import_id
        ))
    );
}

/// The source's bans, mutes and offences are recorded with the import and otherwise ignored, the cache's mutes too:
/// an account banned for good, and one whose timed ban was still in force when the source was read, import as any
/// other, no sanction made and no ban at their login.
#[test]
fn source_bans_and_mutes_are_ignored() {
    let Some(t) = up() else { return };
    account(&t.db, 7, "Timed Ban", ", banned, offences", ", '1800000000000', 2", &[]);
    let r = t.run(uranium());
    assert_eq!(Outcome::Imported, entry(&r, "Banned Guy").outcome, "{r}");
    assert_eq!(Outcome::Imported, entry(&r, "Timed Ban").outcome, "{r}");
    assert_eq!(strings(&["0"]), t.query(SANCTIONED));
    assert_eq!(
        strings(&["Banned Guy -1 0 0", "Was Muted 0 1800000000000 3", "Timed Ban 1800000000000 0 2"]),
        t.query(
            "SELECT source_username, source_banned, source_muted, source_offences FROM imports WHERE source_account IN (2, 6, 7) \
             ORDER BY source_account"
        )
    );
    assert_eq!(strings(&["ignored: banned 1800000000000, muted 0, offences 2"]), entry(&r, "Timed Ban").warnings);
    assert_eq!(strings(&["ignored: banned -1, muted 0, offences 0"]), entry(&r, "Banned Guy").warnings);
    pg::with_store(&t.deployment, 2, "Two", RADIUM, |store| {
        for name in ["banned guy", "timed ban"] {
            assert_eq!(0, store.login_data(name).join().expect("a read").expect("the account").banned, "{name}");
        }
    });
    assert_eq!(
        strings(&["tutorial"]),
        t.query(
            "SELECT k.name FROM characters c JOIN accounts a ON a.id = c.account_id, unnest(c.cache_key) u(id) \
             JOIN cache_keys k ON k.id = u.id WHERE a.username = 'Was Muted'"
        )
    );
    let muted = entry(&r, "Was Muted");
    assert!(muted.warnings.iter().any(|w| w.starts_with("ignored: the source's mutes")), "{muted}");
}

/// Bank presets come over into a realm that keeps them, read as upstream's load reads their bytes, from hex text as
/// from a BLOB; a row no load can read is kept aside and named, and a realm without presets keeps them all aside.
#[test]
fn bank_presets_come_over_where_the_realm_keeps_them() {
    let Some(t) = up() else { return };
    presetter(&t.db, 20, "Presetter", false);
    let cabbage = mapping(&[("uranium", KIMCHI)]);
    let e = t.import_one(cabbage.clone(), 20, "Presetter");
    assert_eq!(Outcome::Imported, e.outcome, "{e}");
    assert_eq!(
        strings(&[
            "bank presets that do not read kept aside: [preset 5: past the 2 presets]",
            "kept aside: [bankpresets]"
        ]),
        e.warnings
    );
    assert_eq!(
        strings(&PRESETTER_ROWS),
        t.query(&format!(
            "SELECT preset, container, slot, item_id, amount, noted FROM {PRESETS} p ORDER BY preset, container, slot"
        ))
    );
    assert_eq!(strings(&["bankpresets 5"]), t.query("SELECT source_table, row_data->>'slot' FROM import_leftovers"));
    assert_eq!(
        vec![Entry::text(&e.warnings)],
        t.query(&format!("SELECT report FROM imports WHERE id = {}", e.import_id)),
        "the row keeps the report as printed"
    );
    assert!(e.to_string().ends_with(&format!(" [{}]", Entry::text(&e.warnings))), "{e}");
    pg::with_store(&t.deployment, 2, "Two", KIMCHI, |store| {
        let row = store.load("presetter").join().expect("a read").expect("the character");
        let presets = row.presets.as_ref().expect("presets");
        assert_eq!(vec![slot(29, 33, 250, false, false)], presets[1].inventory);
        assert_eq!(Vec::<Slot>::new(), presets[1].equipment);
    });

    account(
        &t.db,
        21,
        "Bad Bytes",
        "",
        "",
        &sql(&[
            "INSERT INTO bankpresets (playerID, slot, inventory, equipment) VALUES (21, 0, X'07D000', X''), (21, 1, X'000A00', X'')",
        ]),
    );
    let e = t.import_one(cabbage, 21, "Bad Bytes");
    assert_eq!(
        strings(&[
            "bank presets that do not read kept aside: [preset 0: item 2000 has no definition in the realm, preset 1: its bytes end early]",
            "kept aside: [bankpresets]",
        ]),
        e.warnings
    );

    presetter(&t.db, 22, "Elsewhere", false);
    let e = t.import_one(uranium(), 22, "Elsewhere");
    assert_eq!(
        strings(&["bank presets kept aside: the realm has none (want_bank_presets)", "kept aside: [bankpresets]"]),
        e.warnings
    );
    assert_eq!(
        strings(&["3"]),
        t.query(&format!("SELECT count(*) FROM import_leftovers WHERE import_id = {}", e.import_id))
    );
    assert_eq!(
        strings(&["0"]),
        t.query(
            "SELECT count(*) FROM character_presets p JOIN characters c ON c.id = p.character_id JOIN realms r \
             ON r.id = c.realm WHERE r.name = 'radium'"
        )
    );
}

/// The name is the importer's choice: asked again with each refusal (held by name or by hash, against the name
/// rules), taken up once free, the old name kept as the former name a rename leaves.
#[test]
fn the_chosen_name_is_checked_and_asked_again() {
    let Some(t) = up() else { return };
    let mut asked: Vec<String> = Vec::new();
    let mut answers = ["Taken Name", "Taken=Name", "a", "Mod Bob", "x@y", "Fresh Name"].into_iter();
    let mut names = |c: &Candidate, refused: Option<&str>| -> Option<String> {
        if c.username != "Taken Name" {
            return refused.is_none().then(|| c.username.clone());
        }
        asked.push(refused.unwrap_or("null").to_string());
        answers.next().map(str::to_string)
    };
    let r = t.run_named(uranium(), &mut names);
    let taken = entry(&r, "Taken Name");
    assert_eq!(Outcome::Imported, taken.outcome, "{r}");
    assert_eq!(
        strings(&[
            "null",
            "Taken Name is taken",
            "Taken=Name is taken",
            "a name is two to twelve characters",
            "Mod Bob is not allowed",
            "a name holds letters, digits and single spaces, with none at either end",
        ]),
        asked
    );
    assert_eq!(
        strings(&["Fresh Name Taken Name"]),
        t.query("SELECT username, former_name FROM accounts WHERE username = 'Fresh Name'")
    );
    assert_eq!(
        strings(&["Taken Name 0 import"]),
        t.query(
            "SELECT f.former_name, f.change_type, f.changed_by FROM account_former_names f JOIN accounts a \
             ON a.id = f.account_id WHERE a.username = 'Fresh Name'"
        )
    );
    // Only the refusal made inside an import would leave a row; these were all answered before.
    assert_eq!(strings(&["1"]), t.query("SELECT count(*) FROM imports WHERE source_account = 5"));
    assert_eq!(
        Some("TAKEN NAME is taken".to_string()),
        Importer::new(&t.deployment, uranium(), realms()).name_refusal("TAKEN NAME", RADIUM).expect("an answer")
    );
}

/// An old name only an Admin gives forces a new one, as a reserved name does, in any case: refused at "name" with no
/// other chosen, else asked again until one passes, the old name kept as the former name.
/// A deliberate deviation (design §2, D-admin-only-names).
#[test]
fn an_old_name_only_an_admin_gives_forces_a_new_one() {
    let Some(t) = up() else { return };
    account(&t.db, 7, "Shar", "", "", &[]);
    let mut asked: Vec<String> = Vec::new();
    let mut answers = ["SHAR", "sHaR", "Sharon"].into_iter();
    let mut names = |c: &Candidate, refused: Option<&str>| -> Option<String> {
        if c.username != "Shar" {
            return refused.is_none().then(|| c.username.clone());
        }
        asked.push(refused.unwrap_or("null").to_string());
        if refused.is_none() { Some(c.username.clone()) } else { answers.next().map(str::to_string) }
    };
    let r = t.run_named(uranium(), &mut names);
    assert_eq!(Outcome::Imported, entry(&r, "Shar").outcome, "{r}");
    assert_eq!(strings(&["null", "Shar is not allowed", "SHAR is not allowed", "sHaR is not allowed"]), asked);
    assert_eq!(
        strings(&["Sharon Shar"]),
        t.query("SELECT username, former_name FROM accounts WHERE lower(username) LIKE 'shar%'")
    );
    assert_eq!(
        Some("Shar is not allowed".to_string()),
        Importer::new(&t.deployment, uranium(), realms()).name_refusal("Shar", RADIUM).expect("an answer")
    );
}

/// An old name only an Admin gives, with no other chosen, refuses at "name".
/// A deliberate deviation (design §2, D-admin-only-names).
#[test]
fn an_old_name_only_an_admin_gives_refuses_with_no_other_chosen() {
    let Some(t) = up() else { return };
    account(&t.db, 7, "Shar", "", "", &[]);
    let r = t.run(uranium());
    let e = entry(&r, "Shar");
    assert_eq!(Some("name"), e.hook.as_deref());
    assert_eq!(Some("Shar is not allowed, and no other name was chosen"), e.why.as_deref());
    assert_eq!(Vec::<String>::new(), t.query("SELECT username FROM accounts WHERE lower(username) LIKE 'shar%'"));
}

/// A name chosen in another case is the same name: imported so, with a capitalization change recorded.
#[test]
fn a_new_capitalization_is_a_capitalization_change() {
    let Some(t) = up() else { return };
    let mut lower = |c: &Candidate, refused: Option<&str>| -> Option<String> {
        refused.is_none().then(|| fastrsc_java::string::to_lower_case(&c.username))
    };
    t.run_named(uranium(), &mut lower);
    assert_eq!(
        strings(&["zezima Zezima"]),
        t.query("SELECT username, former_name FROM accounts WHERE username = 'zezima'")
    );
    assert_eq!(
        strings(&["Zez 1", "Zezima 2"]),
        t.query(
            "SELECT f.former_name, f.change_type FROM account_former_names f JOIN accounts a ON a.id = f.account_id \
             WHERE a.username = 'zezima' ORDER BY f.ord"
        )
    );
}

/// The console's prompt: an empty line takes the old name, a refusal is said before asking again, the end gives up.
#[test]
fn the_console_prompt_defaults_to_the_old_name() {
    let c = Candidate::new("Uranium", 1, "Zezima", EXPORTED);
    let mut prompt = name_chooser::prompt(std::io::Cursor::new("\n  Lynx  \n".as_bytes()), Vec::<u8>::new());
    assert_eq!(Some("Zezima".to_string()), prompt.choose(&c, None));
    assert_eq!(Some("Lynx".to_string()), prompt.choose(&c, Some("Zezima is taken")));
    assert_eq!(None, prompt.choose(&c, Some("Lynx is taken")));
    assert_eq!(
        "Uranium #1 Zezima, name [Zezima]: ".to_string()
            + "  Zezima is taken. Choose another.\n"
            + "Uranium #1 Zezima, name [Zezima]: "
            + "  Lynx is taken. Choose another.\n"
            + "Uranium #1 Zezima, name [Zezima]: \n",
        String::from_utf8(prompt.into_out()).expect("UTF-8")
    );
}

/// The realm map is the deployment config's: the example file is this project's deployment.
#[test]
fn the_realm_map_is_configuration() {
    let file = concat!(env!("CARGO_MANIFEST_DIR"), "/../../backbone/deployment.example.properties");
    let config = fastrsc_backbone::deployment_config::DeploymentConfig::read(std::path::Path::new(file))
        .unwrap_or_else(|e| panic!("{file}: {e}"));
    let expected: BTreeMap<String, String> =
        [("preservation", "radium"), ("uranium", "radium"), ("cabbage", "kimchi"), ("coleslaw", "kimchi")]
            .iter()
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .collect();
    assert_eq!(expected, config.imports);
    let policy = import_policy::builder().realms(&config.imports).build();
    for (server, realm) in
        [("Preservation", "radium"), ("URANIUM", "radium"), ("Cabbage", "kimchi"), ("coleslaw", "kimchi")]
    {
        assert_eq!(Some(realm.to_string()), policy.realm_for(&Candidate::new(server, 1, "x", 0)));
    }
    assert_eq!(None, policy.realm_for(&Candidate::new("OpenPK", 1, "x", 0)));
}

/// The command line on a deployment config: each realm shaped by its world's conf and item definitions, the source
/// mapped by the config, each name asked on the console, an empty line keeping the old one. Needs the data root.
#[test]
fn the_command_line_imports_into_the_configured_realm() {
    let Some(root) = inputs::data_root() else { return };
    let Some(t) = up() else { return };
    let root = root.display().to_string();
    let props = t.dir.resolve("deployment.properties");
    let url = format!("jdbc:postgresql://{}/{}", t.config.host, t.config.database);
    std::fs::write(
        &props,
        [
            format!("database.url = {url}"),
            "database.user = postgres".to_string(),
            "realms = radium, kimchi".to_string(),
            "world.1.name = Uranium".to_string(),
            "world.1.realm = radium".to_string(),
            format!("world.1.data_root = {root}"),
            "world.1.conf = uranium.conf".to_string(),
            "world.4.name = Coleslaw".to_string(),
            "world.4.realm = kimchi".to_string(),
            format!("world.4.data_root = {root}"),
            "world.4.conf = uranium.conf".to_string(),
            "world.4.overrides = want_runecraft=true, want_harvesting=true, account_recovery=false".to_string(),
            "import.uranium = radium".to_string(),
            "import.coleslaw = kimchi".to_string(),
            String::new(),
        ]
        .join("\n"),
    )
    .expect("the config");
    let config = fastrsc_backbone::deployment_config::DeploymentConfig::read(&props).unwrap_or_else(|e| panic!("{e}"));
    let shapes = import_cli::realms(&config).unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(authentic(), shapes[RADIUM].skills);
    assert_eq!(strings(&["runecraft", "harvesting"]), shapes[KIMCHI].skills[18..20].to_vec());
    assert_eq!(5, (shapes[RADIUM].wield_position)(104));
    assert_eq!(192, shapes[RADIUM].max_bank_size);
    assert_eq!(4, (shapes[RADIUM].wield_position)(62));
    assert_eq!(-1, (shapes[RADIUM].wield_position)(10));
    // account_recovery as each realm's world reads it, its overrides included: upstream's unless set.
    assert!(shapes[RADIUM].account_recovery);
    assert!(!shapes[KIMCHI].account_recovery);

    // Zezima and Banned Guy keep their names; Old Admin's is reserved, so it is asked again; Seller keeps its name;
    // Taken Name's is held, so it is asked again; Was Muted keeps its name.
    let mut cli = std::process::Command::new(env!("CARGO_BIN_EXE_fastrsc-import"))
        .args([props.to_str().expect("a path"), "sqlite", t.file.to_str().expect("a path"), "Coleslaw"])
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .expect("the command line starts");
    {
        use std::io::Write;
        let mut stdin = cli.stdin.take().expect("its input");
        stdin.write_all(b"\n\n\nOld Boss\n\n\nFresh Name\n\n").expect("the answers");
    }
    let done = cli.wait_with_output().expect("the command line ends");
    let report = String::from_utf8_lossy(&done.stdout).into_owned();
    assert!(done.status.success(), "{report}{}", String::from_utf8_lossy(&done.stderr));
    assert!(report.contains("Coleslaw#5 Taken Name: imported into kimchi"), "{report}");
    assert!(report.contains("Coleslaw#3 Old Admin: imported into kimchi"), "{report}");
    assert!(report.contains("Old Admin is not allowed. Choose another."), "{report}");
    assert_eq!(
        strings(&[
            "Banned Guy kimchi",
            "Fresh Name kimchi",
            "Old Boss kimchi",
            "Seller kimchi",
            "Was Muted kimchi",
            "Zezima kimchi",
        ]),
        t.query(
            "SELECT a.username, r.name FROM characters c JOIN accounts a ON a.id = c.account_id JOIN realms r \
             ON r.id = c.realm WHERE r.name = 'kimchi' ORDER BY 1"
        )
    );
    assert_eq!(
        strings(&["10"]),
        t.query("SELECT u.rank FROM accounts a JOIN users u ON u.id = a.user_id WHERE a.username = 'Old Boss'")
    );
    // Into a realm with account_recovery off, Zezima's recovery rows stay behind, the report saying so.
    assert_eq!(
        strings(&["0"]),
        t.query(
            "SELECT (SELECT count(*) FROM account_recovery) + (SELECT count(*) FROM account_contact_details) \
             + (SELECT count(*) FROM account_recovery_attempts) + (SELECT count(*) FROM account_security_changes)"
        )
    );
    assert!(report.contains("not carried, account_recovery off: recovery questions"), "{report}");
}

/// The cache as Java's `TreeMap.toString` shows it.
fn cache_text(cache: &CacheMap) -> String {
    let shown: Vec<String> = cache
        .iter()
        .map(|(k, v)| {
            let v = match v {
                CacheValue::Int(n) => n.to_string(),
                CacheValue::Long(n) => n.to_string(),
                CacheValue::Bool(b) => b.to_string(),
                CacheValue::Str(s) | CacheValue::Other(s) => s.clone(),
                CacheValue::Null => "null".to_string(),
            };
            format!("{}={v}", k.0)
        })
        .collect();
    format!("{{{}}}", shown.join(", "))
}

fn slot(slot: i32, id: i32, amount: i32, noted: bool, wielded: bool) -> Slot {
    Slot { slot, id, amount, noted, wielded }
}

/// Zezima comes over whole: every table into its place, what has none kept aside, the provenance recorded.
#[test]
fn an_account_comes_over_whole() {
    let Some(t) = up() else { return };
    let r = t.run(uranium());
    let z = r.imported()[0].clone();
    assert_eq!("Zezima", z.candidate.username);
    pg::with_store(&t.deployment, 2, "Two", RADIUM, |store| {
        let row = store.load("zezima").join().expect("a read").expect("the character");
        assert_eq!(z.character_id, row.id);
        assert_eq!(10, row.group_id);
        assert_eq!(120, row.x);
        assert_eq!(640, row.y);
        assert_eq!(1_600_000_000, row.created_at);
        assert_eq!(1_700_000_000, row.last_login);
        assert_eq!("1.2.3.4", row.last_ip);
        assert_eq!(7500, row.fatigue);
        assert_eq!(2, row.combat_style);
        assert_eq!(12, row.quest_points);
        assert_eq!(40, row.level[0]);
        assert_eq!(41, row.max_level[0]);
        assert_eq!(150_000, row.xp[0]);
        assert_eq!(33, row.level[3]);
        assert_eq!(18, row.level.len());
        assert_eq!(vec![slot(0, 10, 25_000, false, false), slot(1, 546, 7, true, false)], row.inventory);
        assert_eq!(vec![slot(0, 104, 1, false, true), slot(4, 62, 1, false, true)], row.equipment);
        assert_eq!(vec![slot(0, 20, 1, false, false), slot(1, 33, 400, false, false)], row.bank);
        assert_eq!(
            "{death_location=lumbridge, last_spell_cast=123456789, setting_block_global_friend=false, tutorial=1}",
            cache_text(&row.cache)
        );
        let spell = row.cache.iter().find(|(k, _)| k.0 == "last_spell_cast").map(|(_, v)| v.clone());
        assert!(matches!(spell, Some(CacheValue::Long(_))), "{spell:?}");
        assert_eq!(vec![7, 2, 15], row.quests.iter().map(|q| q.0).collect::<Vec<_>>());
        let mut kills = row.kills.clone();
        kills.sort_unstable();
        assert_eq!(vec![(3, 20), (11, 4)], kills);
        assert_eq!(Counts { pk_kills: 3, pk_deaths: 4, npc_kills: 55 }, row.counts);
        assert_eq!(
            Settings {
                block_chat: 0,
                block_private: 1,
                block_trade: 0,
                block_duel: 0,
                camera_auto: false,
                one_mouse: false,
                sound_off: false,
            },
            row.settings
        );
        assert_eq!(
            Appearance {
                hair_colour: 5,
                top_colour: 8,
                trouser_colour: 14,
                skin_colour: 0,
                head_sprite: 1,
                body_sprite: 2,
                male: false,
            },
            row.appearance
        );
        assert_eq!(Some(IronMan { mode: 1, restriction: 0, hc_death: 0 }), row.iron_man);
        assert_eq!(
            vec![Friend {
                hash: username_to_hash("Lynx Titan"),
                name: "Lynx Titan".to_string(),
                former_name: Some(String::new())
            }],
            row.friends
        );
        assert_eq!(vec![Ignore { hash: username_to_hash("spammer"), former_hash: 0 }], row.ignores);
        assert!(row.password.starts_with("$2y$10$"));
    });
    assert_eq!(strings(&["Zez"]), t.query("SELECT former_name FROM accounts WHERE username = 'Zezima'"));
    assert_eq!(
        strings(&["0 Zez 1 1650000000 Zezima wanted a new one"]),
        t.query("SELECT ord, former_name, change_type, changed_ws, changed_by, reason FROM account_former_names")
    );
    assert_eq!(
        strings(&["database Uranium 1 Zezima 1700000000000 false radium imported"]),
        t.query(
            "SELECT i.source_kind, i.source_server, i.source_account, i.source_username, i.exported_ms, i.signed, r.name, \
             i.outcome FROM imports i JOIN realms r ON r.id = i.realm WHERE i.source_account = 1"
        )
    );
    assert_eq!(
        strings(&["capped_experience", "skills"]),
        t.query(&format!(
            "SELECT DISTINCT source_table FROM import_leftovers WHERE import_id = {} ORDER BY 1",
            z.import_id
        ))
    );
    assert_eq!(
        strings(&["harvesting 9 1200"]),
        t.query(&format!(
            "SELECT row_data->>'skill', row_data->>'current', row_data->>'xp' FROM import_leftovers \
             WHERE source_table = 'skills' AND import_id = {}",
            z.import_id
        ))
    );
    // The recovery rows come over too (import_recovery.rs), none of them kept aside.
    assert_eq!(
        strings(&["2 1 2 6"]),
        t.query(
            "SELECT (SELECT count(*) FROM account_recovery), (SELECT count(*) FROM account_contact_details), \
             (SELECT count(*) FROM account_recovery_attempts), (SELECT count(*) FROM account_security_changes)"
        )
    );
}

/// Each open question, once decided, is a line in the policy: a demotion, the market carried.
#[test]
fn decided_policies_carry_what_they_say() {
    let Some(t) = up() else { return };
    let uranium: BTreeMap<String, String> = [("uranium".to_string(), RADIUM.to_string())].into_iter().collect();
    let policy =
        import_policy::builder().realms(&uranium).groups(GroupDecision::Demote).market(MarketDecision::Carry).build();
    // The realm with an auction house to carry into, as Cabbage's conf has one.
    let mut houses = realms();
    houses.insert(RADIUM.to_string(), realm(authentic(), false, true, true));
    let mut named = |c: &Candidate, refused: Option<&str>| -> Option<String> {
        Some(if refused.is_none() { c.username.clone() } else { format!("Imported{}", c.source_account) })
    };
    let r = t.import_all(policy, houses, "Uranium", &mut named);
    assert_eq!(6, r.imported().len(), "{r}");
    // Old Admin's name breaks the name rules ("admin" set apart, CharacterCreateRequest.java:317-394), so it was asked
    // again.
    assert_eq!(
        strings(&["10 Old Admin"]),
        t.query(
            "SELECT u.rank, a.former_name FROM characters c JOIN accounts a ON a.id = c.account_id JOIN users u \
             ON u.id = a.user_id WHERE a.username = 'Imported3'"
        )
    );
    assert_eq!(
        strings(&["radium 1 546 10 500 Seller"]),
        t.query(
            "SELECT r.name, a.id, a.item_id, a.amount, a.price, a.seller_name FROM auctions a JOIN realms r ON r.id = a.realm"
        )
    );
    assert_eq!(
        strings(&["true"]),
        t.query(
            "SELECT a.seller = c.id FROM auctions a, characters c JOIN accounts i ON i.id = c.account_id \
             WHERE i.username = 'Seller'"
        )
    );
    assert_eq!(
        strings(&["radium 1 10 99 expired"]),
        t.query(
            "SELECT r.name, k.id, k.item_id, k.amount, k.explanation FROM auction_claims k JOIN realms r ON r.id = k.realm"
        )
    );
    assert_eq!(
        strings(&["Imported5 Taken Name"]),
        t.query("SELECT username, former_name FROM accounts WHERE username = 'Imported5'")
    );
}

/// One import per source character, ever: a second is refused whatever name is chosen, whichever importer runs it,
/// and two at once import once; a refused import does not count.
#[test]
fn each_source_character_imports_once_ever() {
    let Some(t) = up() else { return };
    let taken = Candidate::new("Uranium", 5, "Taken Name", EXPORTED);
    t.run(uranium());
    assert_eq!(strings(&["refused name"]), t.query("SELECT outcome, hook FROM imports WHERE source_account = 5"));
    let first: i64 = t
        .query("SELECT c.id FROM characters c JOIN accounts a ON a.id = c.account_id WHERE a.username = 'Zezima'")[0]
        .parse()
        .expect("an id");
    t.exec(&["UPDATE players SET x = 300 WHERE id = 1"]);
    let mut suffixed = |c: &Candidate, refused: Option<&str>| -> Option<String> {
        refused.is_none().then(|| format!("{}x", c.username))
    };
    let again = t.run_named(uranium(), &mut suffixed);
    for e in &again.entries {
        if ["Zezima", "Banned Guy", "Was Muted"].contains(&e.candidate.username.as_str()) {
            assert_eq!(Some("repeat"), e.hook.as_deref(), "{again}");
        }
    }
    assert_eq!(
        Outcome::Imported,
        again.entries.iter().find(|e| e.candidate == taken).expect("Taken Name").outcome,
        "{again}"
    );
    assert_eq!(
        vec![format!("{first} 120")],
        t.query(
            "SELECT c.id, c.x FROM characters c JOIN accounts a ON a.id = c.account_id WHERE a.username = 'Zezima'"
        )
    );
    assert_eq!(strings(&["0"]), t.query("SELECT count(*) FROM accounts WHERE username = 'Zezimax'"));
    // Two importers at once, each with its own name for the account: one imports, the other is refused.
    account(&t.db, 7, "Twice", "", "", &[]);
    let together = Barrier::new(2);
    let mut outcomes: Vec<String> = std::thread::scope(|s| {
        let both: Vec<_> = ["Twice One", "Twice Two"]
            .into_iter()
            .map(|name| {
                let (t, together) = (&t, &together);
                s.spawn(move || {
                    let mut src: UpstreamSchema = t.db.open();
                    together.wait();
                    let e = Importer::new(&t.deployment, uranium(), realms())
                        .import_one(&mut src, 7, &Source::database("URANIUM", EXPORTED), Some(name))
                        .unwrap_or_else(|e| panic!("{e}"));
                    src.close().expect("the source closes");
                    e
                })
            })
            .collect();
        both.into_iter().map(|h| hook_or_imported(&h.join().expect("an importer"))).collect()
    });
    outcomes.sort();
    assert_eq!(strings(&["imported", "repeat"]), outcomes);
    assert_eq!(
        strings(&["1"]),
        t.query("SELECT count(*) FROM imports WHERE source_account = 7 AND outcome = 'imported'")
    );
    let refused = t.deployment.db().tx(|c| {
        pg::rows(
            c,
            "INSERT INTO imports (source_kind, source_server, source_account, source_username, exported_ms, signed, outcome, \
             report, source_banned, source_muted, source_offences) VALUES ('database', 'uranium', 7, 'Twice', 0, false, \
             'imported', '', '0', '0', 0) RETURNING id",
        )
        .map_err(Failure::Sql)
    });
    assert!(refused.is_err(), "{refused:?}");
}
