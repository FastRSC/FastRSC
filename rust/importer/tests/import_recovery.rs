//! Upstream's recovery questions, their pending change, contact details, recovery attempts and security change rows
//! into the account's tables (V25), on `ImporterTest`'s upstream-schema SQLite fixture: carried when the realm's
//! `account_recovery` is on, or `import_account_recovery` says so, and never otherwise. `ImportRecoveryTest`'s cases
//! (backbone/src/test/java/fastrsc/backbone/importer/ImportRecoveryTest.java), each with its expectations.

mod support;

use fastrsc_backbone::deployment::Deployment;
use fastrsc_importer::{Candidate, Entry, ImportPolicy, Importer, NameChooser, Outcome, Realm, Source, name_chooser};
use fastrsc_server::persist::CharacterStore;
use fastrsc_server::persist::character_store::{ContactDetails, Recovery};
use std::collections::HashMap;
use std::sync::Arc;
use support::TempDir;
use support::common::Postgres;
use support::importer_test::*;
use support::pg::{self, KIMCHI, RADIUM};
use support::upstream::{self, Sqlite, UpstreamDb, account, sql};

/// Every row of the four tables, one count.
const RECOVERY_ROWS: &str = "SELECT (SELECT count(*) FROM account_recovery) + (SELECT count(*) FROM account_contact_details) \
     + (SELECT count(*) FROM account_recovery_attempts) + (SELECT count(*) FROM account_security_changes)";

struct Test {
    dir: TempDir,
    db: Sqlite,
    deployment: Deployment,
    _pg: Arc<Postgres>,
}

impl Drop for Test {
    fn drop(&mut self) {
        self.deployment.close();
    }
}

fn up() -> Option<Test> {
    let dir = TempDir::new();
    let db = upstream::create(&dir.resolve("uranium.db"), true)?;
    zezima(&db, 1);
    let pg = pg::server()?;
    let deployment = pg::taken_name(&pg::fresh(&pg));
    Some(Test { dir, db, deployment, _pg: pg })
}

fn old_names() -> impl FnMut(&Candidate, Option<&str>) -> Option<String> {
    name_chooser::old_name
}

impl Test {
    fn import_zezima(
        &self,
        from: &dyn UpstreamDb,
        server: &str,
        policy: Arc<dyn ImportPolicy>,
        realms: HashMap<String, Realm>,
        names: &mut dyn NameChooser,
    ) -> Entry {
        self.import_named(from, 1, server, policy, realms, names)
    }

    fn import_named(
        &self,
        from: &dyn UpstreamDb,
        id: i64,
        server: &str,
        policy: Arc<dyn ImportPolicy>,
        realms: HashMap<String, Realm>,
        names: &mut dyn NameChooser,
    ) -> Entry {
        let mut src = from.open();
        let e = Importer::new(&self.deployment, policy, realms)
            .import_named(&mut src, id, &Source::database(server, EXPORTED), names)
            .unwrap_or_else(|e| panic!("{e}"));
        src.close().expect("the source closes");
        e
    }

    fn query(&self, sql: &str) -> Vec<String> {
        pg::query(self.deployment.db(), sql)
    }
}

fn strs(v: &[&str]) -> Vec<String> {
    strings(v)
}

/// Each table comes over into the account's: the recovery questions with the two passwords before, as stored, the
/// answers still hashed; the contact details; the recovery attempts in their order, the newest the one
/// `lastRecoveryTryId` named; the security change rows in their order, from world 0, without the hashes their
/// messages held, a deliberate deviation (design §2, U113). A world's store reads them as its own.
#[test]
fn each_table_comes_over_into_the_accounts() {
    let Some(t) = up() else { return };
    let z = t.import_zezima(&t.db, "Uranium", uranium(), realms(), &mut old_names());
    assert_eq!(Outcome::Imported, z.outcome, "{z}");
    let account = "SELECT id FROM accounts WHERE username = 'Zezima'";
    assert_eq!(
        strs(&["false {q1,q2,q3,q4,q5} {a1,a2,a3,a4,a5} 1690000000 1.2.3.4 $2y$10$prev "]),
        t.query(&format!(
            "SELECT pending, questions, answers, set_ws, set_ip, previous_pass, earlier_pass FROM account_recovery \
             WHERE NOT pending AND account_id = ({account})"
        ))
    );
    assert_eq!(
        strs(&["Zez Ima AB1 Land z@example.com 1691000000 1.2.3.6"]),
        t.query(&format!(
            "SELECT full_name, zip_code, country, email, modified_ws, ip FROM account_contact_details \
             WHERE account_id = ({account})"
        ))
    );
    assert_eq!(
        strs(&["Zezima 1692000000 /1.2.3.7:5", "Zezima 1693000000 /1.2.3.7:6"]),
        t.query(&format!(
            "SELECT username, at_ws, ip FROM account_recovery_attempts WHERE account_id = ({account}) ORDER BY id"
        ))
    );
    assert_eq!(
        strs(&[
            "0 pass_change 1689000000 1.2.3.4 Password changed",
            "0 recovery_change 1689500000 1.2.3.4 Added questions/answers {Zezima}",
            "0 recovery_change 1690000000 1.2.3.4 Added questions/answers {Zezima}",
            "0 recovery_change 1690500000 1.2.3.4 Player canceled pending request",
            "0 contact_change 1691000000 1.2.3.6 ",
            "0 pass_change 1693000000 /1.2.3.7:6 (@Recovery) Password changed",
        ]),
        t.query(&format!(
            "SELECT world, event, at_ws, ip, message FROM account_security_changes WHERE account_id = ({account}) ORDER BY id"
        ))
    );
    assert!(
        z.warnings.contains(&"security changes: 3 messages carried without the hashes they held (U113)".to_string()),
        "{:?}",
        z.warnings
    );

    pg::with_store(&t.deployment, 2, "Two", RADIUM, |store| {
        let read = store.for_recovery("zezima").join().expect("a read").expect("the account");
        assert_eq!(
            Some(Recovery {
                questions: strs(&["q1", "q2", "q3", "q4", "q5"]),
                answers: strs(&["a1", "a2", "a3", "a4", "a5"]),
                date_set: 1_690_000_000,
                ip_set: "1.2.3.4".to_string(),
                previous: Some("$2y$10$prev".to_string()),
                earlier: Some(String::new()),
            }),
            read.recovery
        );
        assert_eq!(
            Some(ContactDetails {
                full_name: "Zez Ima".to_string(),
                zip_code: "AB1".to_string(),
                country: "Land".to_string(),
                email: "z@example.com".to_string(),
                date_modified: 1_691_000_000,
                ip: "1.2.3.6".to_string(),
            }),
            store.contact_details("zezima").join().expect("a read")
        );
        assert_eq!(6, store.security_changes("zezima").join().expect("a read").len());
    });
}

/// A security change of an event upstream does not write (`SecurityChangeLog.ChangeEvent`,
/// SecurityChangeLog.java:59-62) has no place in the account's rows, which take those three alone: it is kept aside.
#[test]
fn a_security_change_of_another_event_is_kept_aside() {
    let Some(t) = up() else { return };
    t.db.exec(&sql(&[
        "INSERT INTO player_security_changes (playerID, eventAlias, date, ip, message) VALUES (1, 'name_change', \
                      1694000000, '1.2.3.4', 'by staff')",
    ]));
    let z = t.import_zezima(&t.db, "Uranium", uranium(), realms(), &mut old_names());
    assert_eq!(strs(&["6"]), t.query("SELECT count(*) FROM account_security_changes"));
    assert_eq!(
        strs(&["name_change 1694000000 by staff"]),
        t.query(&format!(
            "SELECT row_data->>'eventAlias', row_data->>'date', row_data->>'message' FROM import_leftovers \
             WHERE source_table = 'player_security_changes' AND import_id = {}",
            z.import_id
        ))
    );
    assert!(
        z.warnings.contains(&"security changes of an event upstream does not write kept aside: 1".to_string()),
        "{:?}",
        z.warnings
    );
}

/// A pending change of the questions comes over as the account's pending row, without the passwords before, which
/// stay with the questions: the welcome box counts its days (ActionSender.java:1111-1123), and a cancel removes it
/// alone.
#[test]
fn a_pending_change_comes_over_pending() {
    let Some(t) = up() else { return };
    t.import_zezima(&t.db, "Uranium", uranium(), realms(), &mut old_names());
    assert_eq!(
        strs(&["true {n1,n2,n3,n4,n5} {b1,b2,b3,b4,b5} 1699000000 1.2.3.5  "]),
        t.query(
            "SELECT pending, questions, answers, set_ws, set_ip, previous_pass, earlier_pass FROM account_recovery WHERE pending"
        )
    );
    pg::with_store(&t.deployment, 2, "Two", RADIUM, |store| {
        assert_eq!(
            Some(Recovery {
                questions: strs(&["n1", "n2", "n3", "n4", "n5"]),
                answers: strs(&["b1", "b2", "b3", "b4", "b5"]),
                date_set: 1_699_000_000,
                ip_set: "1.2.3.5".to_string(),
                previous: None,
                earlier: None,
            }),
            store.recovery("zezima", true).join().expect("a read")
        );
        assert_eq!(
            1_699_000_000,
            store.load("zezima").join().expect("a read").expect("the character").recovery_change_set
        );
        store.cancel_recovery_change("zezima").join().expect("the cancel");
        assert_eq!(None, store.recovery("zezima", true).join().expect("a read"));
        assert_eq!(
            Some("$2y$10$prev".to_string()),
            store.recovery("zezima", false).join().expect("a read").expect("the questions").previous
        );
    });
}

/// Each import makes its own account and user, as it makes them for the password: two sources' players of one name
/// never become one account, so their recovery rows never meet. The second is refused at "name" with its old name
/// held, the first account's rows untouched; named anew, it is an account of its own holding its own rows alone.
#[test]
fn two_sources_players_of_one_name_keep_their_own_recovery_rows() {
    let Some(t) = up() else { return };
    t.import_zezima(&t.db, "Uranium", uranium(), realms(), &mut old_names());
    let cabbage = upstream::create(&t.dir.resolve("cabbage.db"), true).expect("the schema");
    account(
        &cabbage,
        1,
        "Zezima",
        "",
        "",
        &sql(&[
            "INSERT INTO player_recovery (playerID, username, question1, answer1, question2, answer2, question3, answer3, question4, \
             answer4, question5, answer5, date_set, ip_set, previous_pass) VALUES (1, 'Zezima', 'c1', 'x1', 'c2', 'x2', \
             'c3', 'x3', 'c4', 'x4', 'c5', 'x5', 1695000000, '5.6.7.8', '$2y$10$cabbageprev')",
            "INSERT INTO player_contact_details (playerID, username, fullname, zipCode, country, email, date_modified, ip) \
             VALUES (1, 'Zezima', 'Other Zez', 'CD2', 'Elsewhere', 'other@example.com', 1695000001, '5.6.7.8')",
            "INSERT INTO player_security_changes (playerID, eventAlias, date, ip, message) VALUES (1, 'contact_change', \
             1695000001, '5.6.7.8', '')",
        ]),
    );
    let both = mapping(&[("uranium", RADIUM), ("cabbage", KIMCHI)]);
    let before = t.query(RECOVERY_ROWS).join("|");

    let held = t.import_zezima(&cabbage, "Cabbage", both.clone(), realms(), &mut old_names());
    assert_eq!(Some("name"), held.hook.as_deref());
    assert_eq!(Some("Zezima is taken, and no other name was chosen"), held.why.as_deref());
    assert_eq!(before, t.query(RECOVERY_ROWS).join("|"));

    let mut anew = |c: &Candidate, refused: Option<&str>| -> Option<String> {
        Some(if refused.is_none() { c.username.clone() } else { "Zezima C".to_string() })
    };
    let named = t.import_zezima(&cabbage, "Cabbage", both, realms(), &mut anew);
    assert_eq!(Outcome::Imported, named.outcome, "{named}");
    assert_eq!(
        strs(&["Zezima q1 $2y$10$prev Zez Ima 6 2", "Zezima C c1 $2y$10$cabbageprev Other Zez 1 0"]),
        t.query(
            "SELECT a.username, r.questions[1], r.previous_pass, d.full_name, (SELECT count(*) FROM account_security_changes s \
             WHERE s.account_id = a.id), (SELECT count(*) FROM account_recovery_attempts t WHERE t.account_id = a.id) \
             FROM accounts a JOIN account_recovery r ON r.account_id = a.id AND NOT r.pending JOIN account_contact_details d \
             ON d.account_id = a.id ORDER BY a.username"
        )
    );
    assert_eq!(
        strs(&["2"]),
        t.query("SELECT count(DISTINCT user_id) FROM accounts WHERE username IN ('Zezima', 'Zezima C')")
    );
}

/// With the realm's `account_recovery` off nothing of them is written and nothing kept aside, the report naming what
/// stayed behind, a deliberate deviation (design §2, D-security-details-unkept); `import_account_recovery` carries
/// them or not whatever the realm's setting.
#[test]
fn nothing_is_carried_with_account_recovery_off() {
    let Some(t) = up() else { return };
    let off = t.import_zezima(&t.db, "Uranium", uranium(), realms_recovering(false), &mut old_names());
    assert_eq!(Outcome::Imported, off.outcome, "{off}");
    assert_eq!(strs(&["0"]), t.query(RECOVERY_ROWS));
    assert_eq!(
        Vec::<String>::new(),
        t.query(
            "SELECT source_table FROM import_leftovers WHERE source_table LIKE 'player_%' OR source_table = 'recovery_attempts'"
        )
    );
    assert!(
        off.warnings.contains(
            &"not carried, account_recovery off: recovery questions, a pending change of them, contact details, 2 recovery \
              attempts, 6 security changes"
                .to_string()
        ),
        "{:?}",
        off.warnings
    );

    let never = configured(&[("uranium", RADIUM)], &[("import_account_recovery", "false")]).expect("a policy");
    account(
        &t.db,
        2,
        "Second",
        "",
        "",
        &sql(&[
            "INSERT INTO player_contact_details (playerID, username, fullname, zipCode, country, email, date_modified, ip) \
                VALUES (2, 'Second', 'Sec Ond', 'EF3', 'Land', NULL, 1696000000, '1.1.1.1')",
        ]),
    );
    let e = t.import_named(&t.db, 2, "Uranium", never, realms_recovering(true), &mut old_names());
    assert_eq!(Outcome::Imported, e.outcome, "{e}");
    assert_eq!(strs(&["0"]), t.query(RECOVERY_ROWS));

    let always = configured(&[("uranium", RADIUM)], &[("import_account_recovery", "TRUE")]).expect("a policy");
    account(
        &t.db,
        3,
        "Third",
        "",
        "",
        &sql(&[
            "INSERT INTO player_contact_details (playerID, username, fullname, zipCode, country, email, date_modified, ip) \
                VALUES (3, 'Third', 'Thi Rd', 'GH4', 'Land', NULL, 1697000000, '1.2.3.9')",
        ]),
    );
    t.import_named(&t.db, 3, "Uranium", always, realms_recovering(false), &mut old_names());
    assert_eq!(
        strs(&["Third Thi Rd null"]),
        t.query(
            "SELECT a.username, d.full_name, d.email FROM account_contact_details d JOIN accounts a ON a.id = d.account_id"
        )
    );

    assert_eq!(None, configured(&[], &[]).expect("a policy").account_recovery());
    assert!(configured(&[], &[("import_account_recovery", "yes")]).is_err());
}
