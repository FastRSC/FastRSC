//! The importer's MySQL path on a real server (design §9): upstream's own MySQL schema, add-ons and patches on
//! MariaDB 11.4 (`support::upstream::UpstreamMysql`), read by `UpstreamSchema::mysql`. The same accounts imported
//! from it and from upstream's SQLite schema make the same rows; the import's rules hold on it; and what only MySQL
//! holds reads as upstream's server reads it. `MysqlImporterTest`'s cases
//! (backbone/src/test/java/fastrsc/backbone/importer/MysqlImporterTest.java), each with its expectations.

mod support;

use fastrsc_backbone::deployment::Deployment;
use fastrsc_backbone::sql::Failure;
use fastrsc_importer::{
    Candidate, Entry, ImportError, ImportPolicy, ImportReport, Importer, NameChooser, Outcome, Source, import_policy,
    name_chooser,
};
use mysql::prelude::Queryable;
use std::collections::{BTreeMap, HashMap};
use std::sync::{Arc, Barrier, Mutex};
use support::TempDir;
use support::common::Postgres;
use support::importer_test::*;
use support::mysql_importer_test::*;
use support::pg::{self, KIMCHI};
use support::upstream::{self, UpstreamDb, UpstreamMysql, account, sql};

/// The deployments a test made, closed when it ends, and the Postgres they are on.
struct Test {
    dir: TempDir,
    deployments: Mutex<Vec<Arc<Deployment>>>,
    pg: Arc<Postgres>,
}

impl Drop for Test {
    fn drop(&mut self) {
        for d in self.deployments.lock().unwrap_or_else(std::sync::PoisonError::into_inner).iter() {
            d.close();
        }
    }
}

fn up() -> Option<Test> {
    upstream::schema_dir()?;
    let pg = pg::server()?;
    Some(Test { dir: TempDir::new(), deployments: Mutex::new(Vec::new()), pg })
}

impl Test {
    fn deployment(&self) -> Arc<Deployment> {
        let d = Arc::new(pg::taken_name(&pg::fresh(&self.pg)));
        self.deployments.lock().unwrap_or_else(std::sync::PoisonError::into_inner).push(d.clone());
        d
    }
}

fn old_names() -> impl FnMut(&Candidate, Option<&str>) -> Option<String> {
    name_chooser::old_name
}

fn import_all(
    d: &Deployment,
    db: &dyn UpstreamDb,
    policy: Arc<dyn ImportPolicy>,
    names: &mut dyn NameChooser,
    server: &str,
) -> Result<ImportReport, ImportError> {
    let mut src = db.open();
    let r = Importer::new(d, policy, realms()).import_all(&mut src, &Source::database(server, EXPORTED), names);
    src.close().expect("the source closes");
    r
}

fn imported(
    d: &Deployment,
    db: &dyn UpstreamDb,
    policy: Arc<dyn ImportPolicy>,
    names: &mut dyn NameChooser,
    server: &str,
) -> ImportReport {
    import_all(d, db, policy, names, server).unwrap_or_else(|e| panic!("{e}"))
}

/// Each account's outcome by name: "imported", or the hook that refused it.
fn outcomes(r: &ImportReport) -> HashMap<String, String> {
    r.entries
        .iter()
        .map(|e| {
            let name = if e.candidate.username.is_empty() {
                format!("#{}", e.candidate.source_account)
            } else {
                e.candidate.username.clone()
            };
            let outcome = if e.outcome == Outcome::Imported {
                "imported".to_string()
            } else {
                e.hook.clone().unwrap_or_default()
            };
            (name, outcome)
        })
        .collect()
}

fn map(pairs: &[(&str, &str)]) -> HashMap<String, String> {
    pairs.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect()
}

/// What MySQL alone holds, made before the accounts: a column of the operator's with a zero date, which no column of
/// upstream's player tables has; and the friends and the contact details in latin1, the character set core.sql gives
/// npckills and droplogs (core.sql:67, :247), their text then held in latin1's bytes.
fn mysql_only(db: &UpstreamMysql) {
    db.exec(&sql(&[
        "ALTER TABLE players ADD `last_vote` DATETIME NOT NULL DEFAULT '0000-00-00 00:00:00'",
        "ALTER TABLE friends CONVERT TO CHARACTER SET latin1",
        "ALTER TABLE player_contact_details CONVERT TO CHARACTER SET latin1",
    ]));
}

// ---- the rows ----

/// Every table of the deployment but its migrations, each row's columns but those the database's clock fills and the
/// random handles, sorted.
fn rows(d: &Deployment) -> BTreeMap<String, Vec<String>> {
    d.db()
        .tx(|c| {
            let mut out = BTreeMap::new();
            let tables = pg::rows(
                c,
                "SELECT table_name FROM information_schema.tables WHERE table_schema = current_schema() \
                 AND table_type = 'BASE TABLE' AND table_name <> 'schema_migrations'",
            )
            .map_err(Failure::Sql)?;
            for t in tables {
                let cols = pg::rows(
                    c,
                    &format!(
                        "SELECT column_name FROM information_schema.columns WHERE table_schema = current_schema() \
                         AND table_name = '{t}' AND data_type NOT LIKE 'timestamp%' AND column_name <> 'handle' \
                         ORDER BY ordinal_position"
                    ),
                )
                .map_err(Failure::Sql)?;
                let select = cols.iter().map(|k| format!("\"{k}\"::text")).collect::<Vec<_>>().join(", ");
                let values = c.query(&format!("SELECT {select} FROM \"{t}\""), &[]).map_err(Failure::Sql)?;
                let mut lines: Vec<String> = values
                    .iter()
                    .map(|r| {
                        cols.iter()
                            .enumerate()
                            .map(|(i, k)| {
                                format!("{k}={}", r.get::<_, Option<String>>(i).unwrap_or_else(|| "null".to_string()))
                            })
                            .collect::<Vec<_>>()
                            .join(" ")
                    })
                    .collect();
                lines.sort();
                out.insert(t, lines);
            }
            Ok(out)
        })
        .unwrap_or_else(|e| panic!("{e:?}"))
}

fn query(d: &Deployment, sql: &str) -> Vec<String> {
    pg::query(d.db(), sql)
}

fn assert_same_rows(a: &Deployment, b: &Deployment) {
    let (ra, rb) = (rows(a), rows(b));
    assert_eq!(ra.keys().collect::<Vec<_>>(), rb.keys().collect::<Vec<_>>());
    for (t, lines) in &ra {
        assert_eq!(lines, &rb[t], "table {t}");
    }
}

// ---- the tests ----

/// The same accounts in upstream's SQLite and MySQL schemas import into the same rows, every table of the deployment
/// compared row by row; and the edges come over as upstream's server would load them.
#[test]
fn mysql_imports_the_same_rows_as_sqlite() {
    let Some(t) = up() else { return };
    let lite = upstream::create(&t.dir.resolve("upstream.db"), true).expect("the schema");
    round_trip_accounts(&lite);
    let Some(my) = UpstreamMysql::create() else { return };
    mysql_only(&my);
    round_trip_accounts(&my);
    let from_lite = t.deployment();
    let from_my = t.deployment();
    let a = imported(&from_lite, &lite, uranium(), &mut old_names(), "Uranium");
    let b = imported(&from_my, &my, uranium(), &mut old_names(), "Uranium");
    let expected = map(&[
        ("Zezima", "imported"),
        ("Banned Guy", "imported"),
        ("Old Admin", "name"),
        ("Seller", "imported"),
        ("Taken Name", "name"),
        ("Was Muted", "imported"),
        ("Null Fields", "imported"),
        ("Null Group", "imported"),
        ("Big Bank", "imported"),
        ("Unicode", "imported"),
        ("#11", "read"),
    ]);
    assert_eq!(expected, outcomes(&a), "{a}");
    assert_eq!(expected, outcomes(&b), "{b}");
    assert_same_rows(&from_lite, &from_my);

    // NULLs as upstream's getInt reads them: 0, and a flag unset; NULL text as the column's default.
    assert_eq!(
        strings(&["0 0 0 0 0 0 0 0 0 false 0 0 0 0 0.0.0.0"]),
        query(
            &from_my,
            "SELECT c.x, c.y, c.fatigue, c.combat_style, c.quest_points, c.hair_colour, c.top_colour, c.head_sprite, \
             c.body_sprite, c.male, c.pk_deaths, c.last_login_ws, c.block_chat, c.block_private, c.last_ip FROM characters c \
             JOIN accounts a ON a.id = c.account_id WHERE a.username = 'Null Fields'"
        )
    );
    assert_eq!(
        strings(&["false false false"]),
        query(
            &from_my,
            "SELECT c.camera_auto, c.one_mouse, c.sound_off FROM characters c JOIN accounts a ON a.id = c.account_id \
             WHERE a.username = 'Null Fields'"
        )
    );
    // Quests (0) and kill counts (1), each in its order: place, id, value.
    assert_eq!(
        strings(&["0 0 3 0", "0 1 0 2", "1 0 0 5", "1 1 4 0"]),
        query(
            &from_my,
            "SELECT 0 AS kind, q.ord - 1, q.id, q.value FROM characters c JOIN accounts a ON a.id = c.account_id, \
             unnest(c.quest_id, c.quest_stage) WITH ORDINALITY q(id, value, ord) WHERE a.username = 'Null Fields' \
             UNION ALL SELECT 1, k.ord - 1, k.id, k.value FROM characters c JOIN accounts a ON a.id = c.account_id, \
             unnest(c.kill_npc, c.kill_count) WITH ORDINALITY k(id, value, ord) WHERE a.username = 'Null Fields' \
             ORDER BY 1, 2, 3"
        )
    );
    assert_eq!(
        strings(&["   null 0.0.0.0"]),
        query(
            &from_my,
            "SELECT d.full_name, d.zip_code, d.country, d.email, d.ip FROM account_contact_details d JOIN accounts a \
             ON a.id = d.account_id WHERE a.username = 'Null Fields'"
        )
    );
    assert_eq!(
        strings(&["false 0.0.0.0  ", "true 0.0.0.0  "]),
        query(
            &from_my,
            "SELECT r.pending, r.set_ip, r.previous_pass, r.earlier_pass FROM account_recovery r JOIN accounts a \
             ON a.id = r.account_id WHERE a.username = 'Null Fields' ORDER BY r.pending"
        )
    );
    assert_eq!(
        Vec::<String>::new(),
        query(
            &from_my,
            "SELECT l.source_table FROM import_leftovers l JOIN imports m ON m.id = l.import_id \
             WHERE m.source_username = 'Null Fields'"
        )
    );
    assert_eq!(
        strings(&["0 1 0"]),
        query(
            &from_my,
            "SELECT c.iron_mode, c.iron_restriction, c.iron_hc_death FROM characters c JOIN accounts a \
             ON a.id = c.account_id WHERE a.username = 'Null Fields'"
        )
    );
    // A NULL group reads as upstream's getInt has it, 0, the owner's (Group.java:8): staff, a player by the default
    // policy.
    assert_eq!(
        strings(&["source group 0 (Owner) imported as 10"]),
        query(&from_my, "SELECT report FROM imports WHERE source_account = 8")
    );
    assert_eq!(
        strings(&["10"]),
        query(
            &from_my,
            "SELECT u.rank FROM characters c JOIN accounts a ON a.id = c.account_id JOIN users u ON u.id = a.user_id \
             WHERE a.username = 'Null Group'"
        )
    );

    // The big bank in slot order, its first stack at the most an int holds; the equipment at its wield positions.
    assert_eq!(
        vec![format!("{BANK_SLOTS} 0 {} {}", BANK_SLOTS - 1, i32::MAX)],
        query(
            &from_my,
            &format!(
                "SELECT count(*), min(t.slot), max(t.slot), max(t.amount) FROM {ITEMS} t WHERE t.username = 'Big Bank' \
                 AND t.container = 2"
            )
        )
    );
    assert_eq!(
        strings(&["0 1 2147483647 true", "1 8 1000004 false", "1199 654 1199003598 false"]),
        query(
            &from_my,
            &format!(
                "SELECT t.slot, t.item_id, t.amount, t.noted FROM {ITEMS} t WHERE t.username = 'Big Bank' \
                 AND t.container = 2 AND t.slot IN (0, 1, 1199) ORDER BY t.slot"
            )
        )
    );
    assert_eq!(
        strings(&["0 104", "4 62"]),
        query(
            &from_my,
            &format!(
                "SELECT t.slot, t.item_id FROM {ITEMS} t WHERE t.username = 'Big Bank' AND t.container = 1 ORDER BY t.slot"
            )
        )
    );

    // Text past ASCII, from utf8 and latin1 columns alike.
    assert_eq!(
        strings(&["Zoë"]),
        query(
            &from_my,
            "SELECT f.former_name FROM account_friends f JOIN accounts a ON a.id = f.account_id WHERE a.username = 'Unicode'"
        )
    );
    assert_eq!(
        strings(&["Zoë Ångström Österreich zoë@example.com"]),
        query(
            &from_my,
            "SELECT d.full_name, d.country, d.email FROM account_contact_details d JOIN accounts a ON a.id = d.account_id \
             WHERE a.username = 'Unicode'"
        )
    );
    assert_eq!(
        strings(&["¿Dónde naciste? 你在哪里出生 Grüße ☕"]),
        query(
            &from_my,
            "SELECT r.questions[1], r.questions[2], r.questions[3] FROM account_recovery r JOIN accounts a \
             ON a.id = r.account_id WHERE a.username = 'Unicode'"
        )
    );
    // Zezima's security changes as MySQL holds them, the hashes in them left out (U113).
    assert_eq!(
        strings(&["6 0"]),
        query(
            &from_my,
            "SELECT count(*), count(*) FILTER (WHERE s.message LIKE '%$2y$%') FROM account_security_changes s \
             JOIN accounts a ON a.id = s.account_id WHERE a.username = 'Zezima'"
        )
    );
    assert_eq!(
        strings(&["renamed: café ☕"]),
        query(
            &from_my,
            "SELECT f.reason FROM account_former_names f JOIN accounts a ON a.id = f.account_id WHERE a.username = 'Unicode'"
        )
    );
    assert_eq!(
        strings(&["Grüße ☕ 你好"]),
        query(
            &from_my,
            "SELECT k.value FROM characters c JOIN accounts a ON a.id = c.account_id, unnest(c.cache_value) k(value) \
             WHERE a.username = 'Unicode'"
        )
    );

    // A stack past an int refuses its account alone, on either source.
    let too_many: &Entry = b.entries.iter().find(|e| e.candidate.source_account == 11).expect("account 11");
    let why = too_many.why.as_deref().unwrap_or("");
    assert!(why.contains("amount 3000000000 is past an int"), "{why}");
}

/// The import's rules on the MySQL path: the realm map from the deployment config, the name chosen at import and
/// asked again, and one import per source character ever, whichever database it is read from and with two importers
/// at once.
#[test]
fn the_policies_hold_on_mysql() {
    let Some(t) = up() else { return };
    let Some(my) = UpstreamMysql::create() else { return };
    accounts(&my);
    let d = t.deployment();

    // No realm mapped: every account refused at "realm", each refusal recorded.
    let none = imported(&d, &my, import_policy::unmapped(), &mut old_names(), "Uranium");
    assert_eq!(6, none.refused().len());
    assert!(none.entries.iter().all(|e| e.hook.as_deref() == Some("realm")), "{none}");
    // The realm map of this project's deployment config: Uranium to radium; OpenPK, unmapped, refused.
    let file = concat!(env!("CARGO_MANIFEST_DIR"), "/../../backbone/deployment.example.properties");
    let config = fastrsc_backbone::deployment_config::DeploymentConfig::read(std::path::Path::new(file))
        .unwrap_or_else(|e| panic!("{file}: {e}"));
    let mapped = import_policy::builder().realms(&config.imports).build();
    assert!(
        imported(&d, &my, mapped.clone(), &mut old_names(), "OpenPK")
            .entries
            .iter()
            .all(|e| e.hook.as_deref() == Some("realm"))
    );

    // The name is chosen at import: refused while held or against the rules, asked again each time.
    let mut asked: Vec<String> = Vec::new();
    let mut answers = ["Taken Name", "Mod Bob", "Fresh Name"].into_iter();
    let mut names = |c: &Candidate, refused: Option<&str>| -> Option<String> {
        if c.username == "Old Admin" {
            return Some(if refused.is_none() { c.username.clone() } else { "Old Boss".to_string() });
        }
        if c.username != "Taken Name" {
            return refused.is_none().then(|| c.username.clone());
        }
        asked.push(refused.unwrap_or("null").to_string());
        answers.next().map(str::to_string)
    };
    let first = imported(&d, &my, mapped.clone(), &mut names, "Uranium");
    assert_eq!(strings(&["null", "Taken Name is taken", "Mod Bob is not allowed"]), asked);
    assert_eq!(
        map(&[
            ("Zezima", "imported"),
            ("Banned Guy", "imported"),
            ("Old Admin", "imported"),
            ("Seller", "imported"),
            ("Taken Name", "imported"),
            ("Was Muted", "imported"),
        ]),
        outcomes(&first)
    );
    assert_eq!(
        strings(&["Fresh Name Taken Name"]),
        query(&d, "SELECT username, former_name FROM accounts WHERE username = 'Fresh Name'")
    );
    assert_eq!(
        strings(&["radium"]),
        query(&d, "SELECT DISTINCT r.name FROM imports i JOIN realms r ON r.id = i.realm WHERE i.outcome = 'imported'")
    );

    // Once ever: again from MySQL, and from the same accounts in SQLite under the same server, all refused at
    // "repeat".
    let count = query(&d, "SELECT count(*) FROM accounts");
    let mut x = |c: &Candidate, refused: Option<&str>| -> Option<String> {
        refused.is_none().then(|| format!("{}x", c.username))
    };
    let again = imported(&d, &my, mapped.clone(), &mut x, "uranium");
    let lite = upstream::create(&t.dir.resolve("upstream.db"), true).expect("the schema");
    accounts(&lite);
    let mut y = |c: &Candidate, refused: Option<&str>| -> Option<String> {
        refused.is_none().then(|| format!("{}y", c.username))
    };
    let from_lite = imported(&d, &lite, mapped.clone(), &mut y, "URANIUM");
    for r in [&again, &from_lite] {
        for e in &r.entries {
            if ["Zezima", "Banned Guy", "Old Admin", "Seller", "Taken Name", "Was Muted"]
                .contains(&e.candidate.username.as_str())
            {
                assert_eq!(Some("repeat"), e.hook.as_deref(), "{r}");
            }
        }
    }
    assert_eq!(count, query(&d, "SELECT count(*) FROM accounts"), "no account made");

    // Two importers at once on one MySQL account, each on its own connection: one imports, the other is refused.
    account(&my, 7, "Twice", "", "", &[]);
    let together = Barrier::new(2);
    let mut both: Vec<String> = std::thread::scope(|s| {
        let runs: Vec<_> = ["Twice One", "Twice Two"]
            .into_iter()
            .map(|name| {
                let (my, d, mapped, together) = (&my, &d, mapped.clone(), &together);
                s.spawn(move || {
                    let mut src = my.open();
                    together.wait();
                    let e = Importer::new(d, mapped, realms())
                        .import_one(&mut src, 7, &Source::database("Uranium", EXPORTED), Some(name))
                        .unwrap_or_else(|e| panic!("{e}"));
                    src.close().expect("the source closes");
                    e
                })
            })
            .collect();
        runs.into_iter()
            .map(|h| {
                let e = h.join().expect("an importer");
                if e.outcome == Outcome::Imported { "imported".to_string() } else { e.hook.unwrap_or_default() }
            })
            .collect()
    });
    both.sort();
    assert_eq!(strings(&["imported", "repeat"]), both);
}

/// Bank presets from a MySQL server, its BLOBs, come over as the same presets do from a SQLite server's hex text,
/// into a realm that keeps them: the same rows, the row no load can read kept aside on both.
#[test]
fn bank_presets_come_over_from_mysql_as_from_sqlite() {
    let Some(t) = up() else { return };
    let lite = upstream::create(&t.dir.resolve("presets.db"), true).expect("the schema");
    presetter(&lite, 1, "Presetter", false);
    let Some(my) = UpstreamMysql::create() else { return };
    presetter(&my, 1, "Presetter", true);
    let cabbage = mapping(&[("uranium", KIMCHI)]);
    let from_lite = t.deployment();
    let from_my = t.deployment();
    assert_eq!(
        map(&[("Presetter", "imported")]),
        outcomes(&imported(&from_lite, &lite, cabbage.clone(), &mut old_names(), "Uranium"))
    );
    assert_eq!(
        map(&[("Presetter", "imported")]),
        outcomes(&imported(&from_my, &my, cabbage, &mut old_names(), "Uranium"))
    );
    for d in [&from_lite, &from_my] {
        assert_eq!(
            strings(&PRESETTER_ROWS),
            query(
                d,
                &format!(
                    "SELECT preset, container, slot, item_id, amount, noted FROM {PRESETS} p ORDER BY preset, container, slot"
                )
            )
        );
        assert_eq!(
            strings(&["bankpresets 5"]),
            query(d, "SELECT source_table, row_data->>'slot' FROM import_leftovers")
        );
    }
}

/// A server whose `db_table_prefix` names its tables reads as one without: the same rows.
#[test]
fn a_table_prefix_reads_the_same() {
    let Some(t) = up() else { return };
    let Some(plain) = UpstreamMysql::create() else { return };
    accounts(&plain);
    let prefixed = UpstreamMysql::create().expect("the schema");
    accounts(&prefixed);
    let prefixed = prefixed.prefixed("rsc_");
    let a = t.deployment();
    let b = t.deployment();
    let oa = outcomes(&imported(&a, &plain, uranium(), &mut old_names(), "Uranium"));
    let ob = outcomes(&imported(&b, &prefixed, uranium(), &mut old_names(), "Uranium"));
    assert_eq!(oa, ob);
    assert_eq!(4, oa.values().filter(|v| *v == "imported").count(), "{oa:?}");
    assert_same_rows(&a, &b);
}

/// Schemas upstream shipped before `273e630b6`: one from before its 5.0.0 upgrade, whose skills columns are named
/// `cur_attack` and `exp_attack`, is refused whole; one that never ran the iron man patch keeps the mode in
/// `players`, and it comes over from there.
#[test]
fn older_schemas_are_refused_or_read_where_they_keep_it() {
    let Some(t) = up() else { return };
    let Some(old) = UpstreamMysql::create() else { return };
    zezima(&old, 1);
    old.exec(&sql(&[
        "ALTER TABLE curstats CHANGE `attack` `cur_attack` tinyint(3) UNSIGNED NOT NULL DEFAULT 1",
        "ALTER TABLE experience CHANGE `attack` `exp_attack` int(9) NOT NULL DEFAULT 0",
    ]));
    let d = t.deployment();
    match import_all(&d, &old, uranium(), &mut old_names(), "Uranium") {
        Err(ImportError::IllegalState(m)) => assert!(m.contains("before upstream's 5.0.0 upgrade"), "{m}"),
        other => panic!("not refused whole: {other:?}"),
    }
    assert_eq!(strings(&["0"]), query(&d, "SELECT count(*) FROM imports"));

    let unpatched = UpstreamMysql::create().expect("the schema");
    unpatched.exec(&sql(&[
        "DROP TABLE ironman",
        "ALTER TABLE players ADD `iron_man` tinyint(2) NOT NULL DEFAULT 0, ADD `iron_man_restriction` tinyint(2) NOT NULL \
         DEFAULT 1, ADD `hc_ironman_death` tinyint(2) NOT NULL DEFAULT 0",
    ]));
    account(&unpatched, 1, "Iron Lad", ", iron_man, iron_man_restriction, hc_ironman_death", ", 2, 0, 1", &[]);
    imported(&d, &unpatched, uranium(), &mut old_names(), "Uranium");
    assert_eq!(
        strings(&["2 0 1"]),
        query(
            &d,
            "SELECT c.iron_mode, c.iron_restriction, c.iron_hc_death FROM characters c JOIN accounts a \
             ON a.id = c.account_id WHERE a.username = 'Iron Lad'"
        )
    );
}

/// A failure of the source database is not an account's: it stops the import, recording nothing, where an account
/// that does not read is refused alone at "read".
#[test]
fn a_lost_source_stops_the_import() {
    let Some(t) = up() else { return };
    let Some(my) = UpstreamMysql::create() else { return };
    zezima(&my, 1);
    let d = t.deployment();
    let mut src = my.open();
    src.close().expect("the source closes");
    let importer = Importer::new(&d, uranium(), realms());
    let lost = importer.import_named(&mut src, 1, &Source::database("Uranium", EXPORTED), &mut old_names());
    assert!(matches!(lost, Err(ImportError::Source(_))), "{lost:?}");
    assert_eq!(strings(&["0"]), query(&d, "SELECT count(*) FROM imports"));
    let patches: Option<i64> = my.connect().query_first("SELECT count(*) FROM db_patches").expect("the count");
    assert_eq!(Some(9), patches, "every patch upstream's boot ran is recorded");
}
