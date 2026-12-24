//! The deployment's staff rules as the admin module and the worlds read them from `staff_rules`
//! (backbone/src/test/java/fastrsc/backbone/admin/StaffRuleRowsTest.java), on a Postgres of the test's own.

#[path = "../../backbone/tests/common/mod.rs"]
mod common;

use common::Postgres;
use fastrsc_admin::accounts::Error;
use fastrsc_admin::staff_rule_rows;
use fastrsc_backbone::database::{self, Config, Database};
use fastrsc_backbone::sql::{Conn, get};
use fastrsc_backbone::store::account_rows;
use fastrsc_server::staff::staff_rules::{self, Capability, StaffRules};

struct Fresh {
    pg: Postgres,
    database: String,
    db: Database,
}

impl Fresh {
    fn new() -> Option<Fresh> {
        let pg = Postgres::start(&common::pg_bin()?);
        let server = Config::of(&pg.host(), "postgres", "postgres", None, "staff rules test").with_pool(4);
        let scratch = database::scratch(&server, "rules").expect("a scratch database");
        let database = scratch.database.clone();
        let db = Database::open_with(scratch, &fastrsc_backbone::migrations::all(), &mut |_| {})
            .expect("the database opens");
        Some(Fresh { pg, database, db })
    }

    fn test(&self) -> Conn {
        let mut c = Conn::connect(&self.pg.target(&self.database, "fastrsc test")).expect("the test's connection");
        c.set_auto_commit(true).expect("auto-commit");
        c
    }

    fn exec(&self, sql: &str) -> Result<(), String> {
        self.test().script(sql).map_err(|e| e.message)
    }

    fn one(&self, sql: &str) -> i64 {
        let rows = self.test().query(sql, &[]).expect("the test's query");
        get::long(&rows[0], 1).expect("a number")
    }
}

impl Drop for Fresh {
    fn drop(&mut self) {
        self.db.close();
    }
}

fn exception(e: Error) -> &'static str {
    match e {
        Error::Thrown(f) => f.exception,
        other => panic!("not a thrown exception: {other}"),
    }
}

#[test]
fn no_rows_are_the_defaults_a_row_moves_one_capability_and_groups_off_the_chain_are_refused() {
    let Some(t) = Fresh::new() else {
        return;
    };

    // noRowsAreTheDefaults
    assert_eq!(StaffRules::default(), staff_rule_rows::read(&t.db).expect("the rules"));

    // aRowMovesOneCapability
    staff_rule_rows::set(&t.db, Capability::SeePrivate, staff_rules::SUPER_MOD).expect("set");
    let r = staff_rule_rows::read(&t.db).expect("the rules");
    assert!(r.allows(staff_rules::SUPER_MOD, Capability::SeePrivate));
    assert!(!r.allows(staff_rules::SUPER_MOD, Capability::AuditAll));
    staff_rule_rows::set(&t.db, Capability::SeePrivate, staff_rules::ADMIN).expect("set");
    assert_eq!(StaffRules::default(), staff_rule_rows::read(&t.db).expect("the rules"));
    assert_eq!(1, t.one("SELECT count(*) FROM staff_rules"));

    // aWorldsStaffRowNamesItsIssuersAccount: a world's staff row names its issuer's account by the issuer's name; the
    // operator's tools (world 0) name none.
    t.exec(
        "WITH u AS (INSERT INTO users (label, password, created_ms) VALUES ('Kestrel', 'x', 0) RETURNING id) \
         INSERT INTO accounts (username, username_hash, user_id, created_ws, creation_ip) SELECT 'Kestrel', 1, id, 1, '' FROM u",
    )
    .expect("the account");
    t.db.tx(|c| {
        account_rows::staff_row(c, 3, None, None, Some("kestrel"), Some("ban"), "{}")?;
        account_rows::staff_row(c, 0, None, None, Some("kestrel"), Some("unban"), "{}")?;
        Ok(())
    })
    .expect("the staff rows");
    let id = t.one("SELECT id FROM accounts WHERE username = 'Kestrel'");
    assert_eq!(id, t.one("SELECT issuer_id FROM staff_actions WHERE action = 'ban'"));
    assert_eq!(1, t.one("SELECT count(*) FROM staff_actions WHERE action = 'unban' AND issuer_id IS NULL"));

    // groupsOffTheChainAreRefused
    assert_eq!(
        "java.lang.IllegalArgumentException",
        exception(staff_rule_rows::set(&t.db, Capability::SeePrivate, staff_rules::DEV).expect_err("refused"))
    );
    assert!(t.exec("INSERT INTO staff_rules VALUES ('see_private', 5)").is_err(), "the table's check refuses it");
    t.exec("INSERT INTO staff_rules VALUES ('see_ips', 2)").expect("an unknown capability's row");
    assert_eq!("java.lang.IllegalArgumentException", exception(staff_rule_rows::read(&t.db).expect_err("refused")));
}
