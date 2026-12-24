//! The staff pages' reads against the Java admin module's own (`fastrsc.backbone.admin.StaffRuleRows`,
//! `LoginHistoryReads`), on one Postgres the test starts: the Java classes run a script of their calls on a scratch
//! database (tests/parity/StaffParity.java), the Rust ones the same script on a scratch database of their own, both
//! filled by tests/parity/staff_setup.sql; each call answers the same, every table's rows end the same, and the two
//! runs sent the database the same statements with the same parameters, in the same order, on connections of the same
//! names.

#[path = "../../backbone/tests/common/mod.rs"]
mod common;
mod statements;

use common::Postgres;
use fastrsc_admin::accounts::{self, Error};
use fastrsc_admin::json::{self, Value};
use fastrsc_admin::login_history_reads::{self, Filter, LoginHistoryReads, Page, Range};
use fastrsc_admin::staff_rule_rows;
use fastrsc_backbone::database::{self, Config, Database};
use fastrsc_backbone::rows;
use fastrsc_backbone::sql::{Conn, P, get};
use fastrsc_server::staff::staff_rules::{self, Capability, StaffRules};
use statements::{Statement, first_difference};
use std::path::Path;
use std::process::Command;

const SETUP: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/parity/staff_setup.sql");
const NAME: &str = "fastrsc staff parity";

fn config(pg: &Postgres, database: &str, name: &str) -> Config {
    Config::of(&pg.host(), database, "postgres", None, name).with_pool(4)
}

/// Runs the Java side (tests/parity/StaffParity.java) on the server's jar; its standard output.
fn java_side(jar: &Path, args: &[&str]) -> Result<String, String> {
    let source = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/parity/StaffParity.java");
    let ran = Command::new(common::java())
        .arg("-Duser.timezone=UTC")
        .arg("-cp")
        .arg(jar)
        .arg(source)
        .args(args)
        .output()
        .map_err(|e| format!("java did not start: {e}"))?;
    let out = String::from_utf8_lossy(&ran.stdout).into_owned();
    if ran.status.success() {
        Ok(out)
    } else {
        Err(format!("StaffParity {args:?} failed:\n{out}\n{}", String::from_utf8_lossy(&ran.stderr)))
    }
}

/// What a Java class's simple name is, of its full name.
fn simple(exception: &str) -> &str {
    exception.rsplit(['.', '$']).next().unwrap_or(exception)
}

/// An answer's text for what a call threw, as the Java script writes it.
fn thrown(e: &Error) -> String {
    match e {
        Error::Refused(r) => format!("! Refused: {}", r.message()),
        Error::Thrown(f) => format!("! {}: {}", simple(f.exception), f.message.as_deref().unwrap_or("null")),
        Error::Sql(_) | Error::Store(_) => format!("! DatabaseException: {e}"),
        Error::Hosted(h) => format!("! HostedRefused: {}", h.message()),
    }
}

fn rules(r: &StaffRules) -> String {
    Capability::VALUES.iter().map(|c| format!("{}={}", c.key(), r.min_group(*c))).collect::<Vec<_>>().join(" ")
}

fn page(p: &Page) -> String {
    let m = Value::map().with("items", Value::List(p.items.clone())).with("next", Value::from(p.next.clone()));
    json::write(&m)
}

fn opt<T: std::fmt::Display>(v: Option<T>) -> String {
    v.map_or_else(|| "null".to_string(), |v| v.to_string())
}

fn range(text: &str) -> Range {
    Range::of(text).expect("a script's range reads")
}

struct Script {
    pg_target: fastrsc_backbone::sql::Target,
    db: Database,
    answers: Vec<String>,
}

impl Script {
    /// `sql` on a connection of the test's own, whose statements are not compared.
    fn exec(&self, sql: &str) {
        let mut c = Conn::connect(&self.pg_target).expect("the test's connection");
        c.set_auto_commit(true).expect("auto-commit");
        c.script(sql).expect("the test's statements run");
    }

    fn say(&mut self, what: &str, answer: Result<String, Error>) {
        let out = answer.unwrap_or_else(|e| thrown(&e));
        self.answers.push(format!("{what} {out}"));
    }

    fn user_of(&self, account: &str) -> i64 {
        accounts::snapshot(&self.db, |c| {
            let rows = c.query("SELECT user_id FROM accounts WHERE username = ?", &[P::str(account)])?;
            Ok(get::long(&rows[0], 1)?)
        })
        .expect("the user reads")
    }

    fn run(&mut self) {
        let db = self.db.clone();

        // ---- StaffRuleRows ----
        self.say("rules", staff_rule_rows::read(&db).map(|r| rules(&r)));
        let set = |c: Capability, g: i32| staff_rule_rows::set(&db, c, g).and_then(|()| staff_rule_rows::read(&db));
        self.say("set see_private 2", set(Capability::SeePrivate, staff_rules::SUPER_MOD).map(|r| rules(&r)));
        self.say(
            "set see_private 5",
            staff_rule_rows::set(&db, Capability::SeePrivate, staff_rules::DEV).map(|()| "set".to_string()),
        );
        self.say("set audit_all 1", set(Capability::AuditAll, staff_rules::ADMIN).map(|r| rules(&r)));
        self.say("set see_private 1", set(Capability::SeePrivate, staff_rules::ADMIN).map(|r| rules(&r)));
        self.exec("INSERT INTO staff_rules VALUES ('see_ips', 2)");
        self.say("rules with an unknown capability", staff_rule_rows::read(&db).map(|r| rules(&r)));
        self.exec(
            "DELETE FROM staff_rules WHERE capability = 'see_ips'; UPDATE staff_rules SET min_group = 3 WHERE capability = 'audit_all'",
        );
        self.say("rules with a row written by hand", staff_rule_rows::read(&db).map(|r| rules(&r)));
        self.exec("DELETE FROM staff_rules");
        self.say("rules", staff_rule_rows::read(&db).map(|r| rules(&r)));

        // ---- LoginHistoryReads ----
        let h = LoginHistoryReads::new(db.clone());
        let pat = self.user_of("Pat");
        let zed = self.user_of("Zed");
        let f = |character: Option<i64>,
                 account: Option<&str>,
                 ip: Option<&str>,
                 world: Option<i32>,
                 from: Option<i64>,
                 to: Option<i64>,
                 user: Option<i64>| Filter {
            character,
            account: account.map(str::to_string),
            ip: ip.map(range),
            world,
            from,
            to,
            user,
        };
        let filters: Vec<(&str, Filter)> = vec![
            ("none", f(None, None, None, None, None, None, None)),
            ("account Pat", f(None, Some("Pat"), None, None, None, None, None)),
            ("account PAT", f(None, Some("PAT"), None, None, None, None, None)),
            ("account nobody", f(None, Some("nobody"), None, None, None, None, None)),
            ("character 12", f(Some(12), None, None, None, None, None, None)),
            ("user Zed", f(None, None, None, None, None, None, Some(zed))),
            ("ip 10.0.0.5", f(None, None, Some("10.0.0.5"), None, None, None, None)),
            ("ip 10.0.0.50", f(None, None, Some("10.0.0.50"), None, None, None, None)),
            ("ip 10.0.0.0/24", f(None, None, Some("10.0.0.0/24"), None, None, None, None)),
            ("ip 10.0.0.99/24", f(None, None, Some("10.0.0.99/24"), None, None, None, None)),
            ("ip 2001:db8:1:2::/64", f(None, None, Some("2001:db8:1:2::/64"), None, None, None, None)),
            ("ip 2001:db8:1::/48", f(None, None, Some("2001:db8:1::/48"), None, None, None, None)),
            ("ip ::ffff:10.0.0.9", f(None, None, Some("::ffff:10.0.0.9"), None, None, None, None)),
            ("account Pat world 2", f(None, Some("Pat"), None, Some(2), None, None, None)),
            ("account Pat 2000 to 7000", f(None, Some("Pat"), None, None, Some(2000), Some(7000), None)),
            ("every filter", f(Some(11), Some("pat"), Some("10.0.0.0/8"), Some(2), Some(0), Some(10_000), Some(pat))),
        ];
        for (name, filter) in &filters {
            for admin in [true, false] {
                self.say(&format!("sessions {name} {admin}"), h.sessions(filter, None, 50, admin).map(|p| page(&p)));
            }
        }
        let all = Filter::default();
        let mut next: Option<String> = None;
        loop {
            let before = next.clone();
            let p = h.sessions(&all, before.as_deref(), 2, true).expect("a page");
            self.answers.push(format!("sessions page {} {}", opt(before), page(&p)));
            next = p.next;
            if next.is_none() {
                break;
            }
        }
        for bad in ["x", "1:2", "1:2:3:4", "1:2:x", "", ":::", "1:2:3 ", "+1:-2:3", "99999999999999999999:1:1"] {
            self.say(&format!("sessions before {bad}"), h.sessions(&all, Some(bad), 2, true).map(|p| page(&p)));
        }
        for limit in [1, 7, 8, 9] {
            self.say(&format!("sessions limit {limit}"), h.sessions(&all, None, limit, false).map(|p| page(&p)));
        }

        for at in [0, 1000, 3000, 3500, 4000, 7000, 9000, 20_000] {
            for world in [None, Some(1), Some(2)] {
                self.say(
                    &format!("online {at} {}", opt(world)),
                    h.online(at, world, None, 50, false).map(|p| page(&p)),
                );
            }
        }
        next = None;
        loop {
            let before = next.clone();
            let p = h.online(3000, None, before.as_deref(), 1, true).expect("a page");
            self.answers.push(format!("online page {} {}", opt(before), page(&p)));
            next = p.next;
            if next.is_none() {
                break;
            }
        }
        self.say("online before x", h.online(3000, None, Some("x"), 1, true).map(|p| page(&p)));

        type Refusals<'a> = (&'a str, Option<&'a str>, Option<Range>, Option<i64>, Option<i64>);
        let refused: Vec<Refusals> = vec![
            ("all", None, None, None, None),
            ("name pat", Some("pat"), None, None, None),
            ("name PAT", Some("PAT"), None, None, None),
            ("name nobody", Some("nobody"), None, None, None),
            ("ip 10.9.9.10", None, Some(range("10.9.9.10")), None, None),
            ("ip 10.9.9.0/24", None, Some(range("10.9.9.0/24")), None, None),
            ("ip 2001:db8::/32", None, Some(range("2001:db8::/32")), None, None),
            ("from 8500", None, None, Some(8500), None),
            ("to 8500", None, None, None, Some(8500)),
            ("everything", Some("pat"), Some(range("::/16")), Some(0), Some(100_000)),
        ];
        for (name, who, ip, from, to) in &refused {
            for admin in [true, false] {
                self.say(
                    &format!("refusals {name} {admin}"),
                    h.refusals(*who, ip.as_ref(), *from, *to, None, 50, admin).map(|p| page(&p)),
                );
            }
        }
        next = None;
        loop {
            let before = next.clone();
            let p = h.refusals(None, None, None, None, before.as_deref(), 1, true).expect("a page");
            self.answers.push(format!("refusals page {} {}", opt(before), page(&p)));
            next = p.next;
            if next.is_none() {
                break;
            }
        }
        for bad in ["x", "1:2:3", "8500", "8500:x"] {
            self.say(
                &format!("refusals before {bad}"),
                h.refusals(None, None, None, None, Some(bad), 1, true).map(|p| page(&p)),
            );
        }

        for (account, from, to, limit) in [
            ("Pat", None, None, 50),
            ("pat", Some(2000), Some(7000), 50),
            ("Pat", None, None, 1),
            ("Mo", None, None, 50),
            ("Ada", None, None, 50),
            ("nobody", None, None, 50),
        ] {
            self.say(
                &format!("addresses {account} {} {} {limit}", opt(from), opt(to)),
                h.addresses_of(account, from, to, limit).map(|l| json::write(&Value::List(l))),
            );
        }
        for (ip, from, to, limit) in [
            ("10.0.0.0/24", None, None, 50),
            ("10.0.0.0/24", Some(1000), Some(2000), 50),
            ("10.0.0.0/24", None, None, 1),
            ("2001:db8::/32", None, None, 50),
            ("10.0.0.5", None, None, 50),
            ("::ffff:10.0.0.9", None, None, 50),
            ("::/16", None, None, 50),
        ] {
            self.say(
                &format!("accounts on {ip} {} {} {limit}", opt(from), opt(to)),
                h.accounts_on(&range(ip), from, to, limit).map(|l| json::write(&Value::List(l))),
            );
        }

        // Every order of a user's and of a character's sessions, each way, every page of two.
        let mut names: Vec<Option<String>> =
            login_history_reads::USER_SESSIONS.names().into_iter().map(|n| Some(n.to_string())).collect();
        names.sort();
        names.insert(0, None);
        for name in &names {
            for desc in [None, Some(true), Some(false)] {
                let sort = login_history_reads::USER_SESSIONS.pick(name.as_deref(), desc).expect("a column");
                for (of, id) in [("user", pat), ("user", zed), ("character", 11), ("character", 13)] {
                    for admin in [true, false] {
                        let mut c: Option<String> = None;
                        loop {
                            let cursor = c.clone();
                            let p = if of == "user" {
                                h.user_sessions(id, &sort, cursor.as_deref(), 2, admin)
                            } else {
                                h.character_sessions(id, &sort, cursor.as_deref(), 2, admin)
                            }
                            .expect("a page");
                            self.answers.push(format!(
                                "{of} sessions {id} {} {} {admin} {} {}",
                                opt(name.as_deref()),
                                opt(desc),
                                opt(cursor),
                                page(&p)
                            ));
                            c = p.next;
                            if c.is_none() {
                                break;
                            }
                        }
                    }
                }
            }
        }
        let login = login_history_reads::USER_SESSIONS.pick(None, None).expect("the first column");
        for bad in [
            "x",
            "{}",
            "{\"sort\":\"world\",\"desc\":true,\"after\":[1,2,3,4]}",
            "{\"sort\":\"login\",\"desc\":true,\"after\":[1,2]}",
        ] {
            self.say(
                &format!("user sessions cursor {bad}"),
                h.user_sessions(pat, &login, Some(bad), 2, true).map(|p| page(&p)),
            );
        }
    }
}

fn rows_of(db: &Database, without: &[(&str, &str)]) -> Vec<String> {
    let mut out = Vec::new();
    for table in rows::tables_text(db, without).expect("the rows read") {
        out.push(format!("{} ({})", table.name, table.columns.join(",")));
        out.extend(table.lines.into_iter().map(|l| format!("{}\t{l}", table.name)));
    }
    out
}

#[test]
fn the_staff_reads_are_the_java_admin_modules() {
    let (Some(bin), Some(jar)) = (common::pg_bin(), common::server_jar()) else {
        return;
    };
    let pg = Postgres::start(&bin);
    let host = pg.host();
    let mut failures: Vec<String> = Vec::new();
    let dir = std::env::temp_dir().join(format!("fastrsc-staff-parity-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);

    let seeded = java_side(&jar, &["seed", &host, "postgres", SETUP, dir.to_str().expect("a path")])
        .unwrap_or_else(|e| panic!("{e}"));
    let java_database = seeded
        .lines()
        .find_map(|l| l.strip_prefix("database "))
        .unwrap_or_else(|| panic!("the Java script named no database:\n{seeded}"))
        .to_string();
    let java_answers: Vec<String> = std::fs::read_to_string(dir.join("java.answers"))
        .expect("the Java answers")
        .lines()
        .map(str::to_string)
        .collect();

    let scratch = database::scratch(&config(&pg, "postgres", NAME), "rstaff").expect("a scratch database");
    let rust_database = scratch.database.clone();
    let db =
        Database::open_with(scratch, &fastrsc_backbone::migrations::all(), &mut |_| {}).expect("the database opens");
    let mut script =
        Script { pg_target: pg.target(&rust_database, "fastrsc test"), db: db.clone(), answers: Vec::new() };
    script.exec(&std::fs::read_to_string(SETUP).expect("the setup"));
    script.run();
    db.close();
    println!("script: {} answers by the Java classes, {} by the Rust ones", java_answers.len(), script.answers.len());
    failures.extend(first_difference("the answers", &java_answers, &script.answers));

    // Every table's rows as text. Left out: when a row was written, the database's clock.
    let clock = [("staff_actions", "at")];
    let java_db = Database::reader(config(&pg, &java_database, "fastrsc test"));
    let rust_db = Database::reader(config(&pg, &rust_database, "fastrsc test"));
    let (java_rows, rust_rows) = (rows_of(&java_db, &clock), rows_of(&rust_db, &clock));
    println!("rows: {} lines of every table's rows in java's database, {} in rust's", java_rows.len(), rust_rows.len());
    failures.extend(first_difference("the tables' rows", &java_rows, &rust_rows));
    java_db.close();
    rust_db.close();

    // The statements. Left out: the JDBC driver's and its pool's own at a connection's start and when one is lent,
    // and the test's own connection.
    let log = pg.statements();
    let ours = |s: &Statement| {
        !s.text.is_empty()
            && s.text != "SHOW TRANSACTION ISOLATION LEVEL"
            && !s.text.starts_with("SET extra_float_digits")
            && !s.text.starts_with("SET application_name")
            && !driver_catalog(&s.text)
            && s.application != "fastrsc test"
    };
    let java_statements: Vec<Statement> =
        statements::statements(&log, &java_database).into_iter().filter(ours).collect();
    let rust_statements: Vec<Statement> =
        statements::statements(&log, &rust_database).into_iter().filter(ours).collect();
    println!("statements: {} by the Java classes, {} by the Rust ones", java_statements.len(), rust_statements.len());
    if std::env::var("FASTRSC_KEEP_STATEMENTS").is_ok() {
        let show = |all: &[Statement]| all.iter().map(|s| format!("{s:?}")).collect::<Vec<_>>().join("\n");
        std::fs::write(dir.join("java.statements"), show(&java_statements)).expect("written");
        std::fs::write(dir.join("rust.statements"), show(&rust_statements)).expect("written");
        std::fs::write(dir.join("rust.answers"), script.answers.join("\n")).expect("written");
    } else {
        let _ = std::fs::remove_dir_all(&dir);
    }
    if let Some(i) = (0..java_statements.len().max(rust_statements.len()))
        .find(|&i| java_statements.get(i) != rust_statements.get(i))
    {
        failures.push(format!(
            "statement {} differs:\n  java: {:?}\n  rust: {:?}",
            i + 1,
            java_statements.get(i),
            rust_statements.get(i)
        ));
    }
    assert!(failures.is_empty(), "{}", failures.join("\n\n"));
}

/// The catalog reads tokio-postgres makes to learn a type it has not met (an enum's, a domain's), once a connection:
/// the driver's, as pgjdbc's own reads are.
fn driver_catalog(text: &str) -> bool {
    text.contains("FROM pg_catalog.pg_type t")
        || text.contains("FROM pg_catalog.pg_enum")
        || text.contains("FROM pg_catalog.pg_attribute")
}
