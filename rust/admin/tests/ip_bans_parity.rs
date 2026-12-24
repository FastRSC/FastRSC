//! IpBans against Java's own (`fastrsc.backbone.admin.IpBans`), on one Postgres the test starts: the Java class runs a
//! script of its calls on a scratch database (tests/parity/IpBansParity.java), the Rust one the same script on a
//! scratch database of its own, each on a deployment of both realms over Postgres's bus and a clock the script moves;
//! each call answers the same (a record as Java's `toString` spells it), every table's rows end the same, and the two
//! runs sent the database the same statements with the same parameters, in the same order (tests/parity_kit).

#[path = "../../backbone/tests/common/mod.rs"]
mod common;
mod parity_kit;

use common::Postgres;
use fastrsc_admin::accounts::{Accounts, Error, Mute, RealmRules};
use fastrsc_admin::ip_bans::{Held, Lists, Sanctioned};
use fastrsc_admin::staff_actor::{StaffActor, test_actors};
use fastrsc_admin::users::{FOR_GOOD_PAST, STEP_UP_MS};
use fastrsc_backbone::bus::Mode;
use fastrsc_backbone::bus::pg_bus::PgBus;
use fastrsc_backbone::database::{self, Config, Database};
use fastrsc_backbone::deployment::Deployment;
use fastrsc_backbone::sql::{Conn, get};
use fastrsc_server::fault::Fault;
use fastrsc_server::staff::staff_rules::{ADMIN, MOD, OWNER, SUPER_MOD};
use parity_kit::{Masks, Statement};
use std::sync::Arc;
use std::sync::atomic::{AtomicI64, Ordering};
use std::time::Duration;

const NOW: i64 = 2_000_000_000_000;

fn config(pg: &Postgres, database: &str, name: &str) -> Config {
    Config::of(&pg.host(), database, "postgres", None, name).with_pool(4)
}

// ---- Java's toString of each answer ----

fn opt(s: Option<&str>) -> String {
    s.unwrap_or("null").to_string()
}

fn sanctioned(s: &Sanctioned) -> String {
    format!("Sanctioned[host={}, until={}, account={}, shown={}]", s.host, s.until, opt(s.account.as_deref()), s.shown)
}

fn held(h: &Held) -> String {
    format!("Held[host={}, until={}]", opt(h.host.as_deref()), h.until)
}

fn lists(l: &Lists) -> String {
    let each = |v: &[Held]| format!("[{}]", v.iter().map(held).collect::<Vec<_>>().join(", "));
    format!("Lists[bans={}, mutes={}]", each(&l.bans), each(&l.mutes))
}

fn mute(m: &Mute) -> String {
    format!("Mute[until={}, globalOnly={}]", m.until, m.global_only)
}

fn failed(e: &Error) -> String {
    match e {
        Error::Refused(r) => format!("refused {} {}", r.kind().name(), r.message()),
        Error::Thrown(f) => format!(
            "thrown {} {}",
            f.exception.rsplit(['.', '$']).next().unwrap_or(f.exception),
            f.message.as_deref().unwrap_or("null")
        ),
        other => format!("thrown {other:?}"),
    }
}

struct Script {
    accounts: Arc<Accounts>,
    now: Arc<AtomicI64>,
    test: Conn,
    answers: Vec<String>,
}

impl Script {
    fn say<T>(&mut self, what: &str, r: Result<T, Error>, text: impl Fn(&T) -> String) {
        let answer = match r {
            Ok(v) => text(&v),
            Err(e) => failed(&e),
        };
        self.answers.push(format!("{what}: {answer}"));
    }

    fn sql(&mut self, statement: &str) {
        self.test.update(statement, &[]).expect("the script's statement runs");
    }

    fn staff(&mut self, name: &str, group: i32) -> StaffActor {
        self.accounts.create(name, "hunter22", "0.0.0.0").expect("the account");
        self.accounts.set_group(name, &group.to_string(), group == OWNER).expect("the group");
        let user = self.accounts.lookup(name).expect("the account").user_id;
        test_actors::signed_in(user, name, group, NOW)
    }

    fn ip(&mut self, account: &str, login: &str, creation: &str) {
        self.sql(&format!(
            "UPDATE characters c SET last_ip = '{login}' FROM accounts a WHERE a.id = c.account_id AND a.username = '{account}'"
        ));
        self.sql(&format!("UPDATE accounts SET creation_ip = '{creation}' WHERE username = '{account}'"));
    }

    fn online(&mut self, name: &str, ip: &str) {
        self.sql(&format!(
            "INSERT INTO game_sessions (account_id, realm, world, instance) SELECT ch.account_id, ch.realm, 1, 1 FROM characters ch JOIN accounts a ON a.id = ch.account_id JOIN realms r ON r.id = ch.realm WHERE a.username = '{name}' AND r.name = 'radium'"
        ));
        self.ip(name, ip, "10.9.9.9");
    }

    fn run(&mut self) {
        self.sql(
            "UPDATE realms SET new_x = 216, new_y = 451, new_level = '{1,1,1,10,1,1,1,1,1,1,1,1,1,1,1,1,1,1}', new_xp = '{0,0,0,4000,0,0,0,0,0,0,0,0,0,0,0,0,0,0}' WHERE name = 'radium'",
        );
        self.sql(
            "INSERT INTO worlds (number, realm, name, instance, up, heartbeat, booted_at) SELECT 1, id, 'World 1', 1, true, now() + interval '1 day', now() FROM realms WHERE name = 'radium'",
        );
        let accounts = self.accounts.clone();
        let ips = accounts.ip_bans();
        let m = self.staff("Heron", MOD);
        let smod = self.staff("Kestrel", SUPER_MOD);
        let admin = self.staff("Owl", ADMIN);
        let t = Some;
        let r = Some("");

        // The commands' rules.
        self.say("set mod", ips.set(&m, false, t("10.1.1.1"), 60, r), sanctioned);
        self.say("lists mod", ips.lists(&m), lists);
        self.say("set unban smod", ips.set(&smod, false, t("10.1.1.1"), 0, r), sanctioned);
        self.say("set permanent mute smod", ips.set(&smod, true, t("10.1.1.1"), -1, r), sanctioned);
        self.say("set past a day smod", ips.set(&smod, false, t("10.1.1.1"), 1441, r), sanctioned);
        self.say("set localhost", ips.set(&smod, false, t("127.0.0.1"), 60, r), sanctioned);
        self.say("set blank", ips.set(&admin, false, t("  "), 60, r), sanctioned);
        self.say("set null", ips.set(&admin, true, None, 60, r), sanctioned);
        self.say("set below -1", ips.set(&admin, false, t("10.1.1.1"), -2, r), sanctioned);
        let long = "x".repeat(129);
        self.say("set long reason", ips.set(&admin, false, t("10.1.1.1"), 60, Some(&long)), sanctioned);
        self.say("set ban smod", ips.set(&smod, false, t("10.1.1.1"), 60, Some("spam")), sanctioned);
        self.say("set ban for good", ips.set(&admin, false, t("10.2.2.2"), -1, r), sanctioned);
        self.say("set mute smod", ips.set(&smod, true, t("10.4.4.4"), 10, Some(" why ")), sanctioned);
        self.say("lists admin", ips.lists(&admin), lists);
        self.say("lists smod", ips.lists(&smod), lists);
        self.say("set lift", ips.set(&admin, false, t("10.2.2.2"), 0, r), sanctioned);
        self.say("set ban for good again", ips.set(&admin, false, t("10.1.1.1"), -1, r), sanctioned);

        // An account's name.
        for n in ["Rex", "Wolf", "Far", "Boss", "Kite"] {
            accounts.create(n, "hunter22", "0.0.0.0").expect("the account");
        }
        accounts.set_group("Boss", &SUPER_MOD.to_string(), false).expect("the group");
        accounts.set_group("Kite", &SUPER_MOD.to_string(), false).expect("the group");
        self.online("Rex", "10.20.2.2");
        self.online("Boss", "10.5.5.5");
        self.ip("Wolf", "0.0.0.0", "10.3.3.3");
        self.ip("Far", "0.0.0.0", "127.0.0.1");
        self.ip("Kite", "10.6.6.6", "10.6.6.6");
        self.say("set by name", ips.set(&smod, false, t("rex"), 60, r), sanctioned);
        self.say("set by creation ip", ips.set(&smod, true, t("Wolf"), 60, r), sanctioned);
        self.say("set webclient-only", ips.set(&smod, false, t("Far"), 60, r), sanctioned);
        self.say("set nobody", ips.set(&smod, false, t("Nobody"), 60, r), sanctioned);
        self.say("set staff online", ips.set(&smod, false, t("Boss"), 60, r), sanctioned);
        self.say("set staff offline", ips.set(&smod, true, t("Kite"), 60, r), sanctioned);
        self.say("set staff admin", ips.set(&admin, true, t("Kite"), 60, r), sanctioned);
        self.say("set dotted name", ips.set(&admin, true, t("Kite."), 60, r), sanctioned);
        self.say("mute Rex", accounts.mute("Rex", 60, false), mute);
        self.say("set lift mute", ips.set(&admin, true, t("10.20.2.2"), 0, r), sanctioned);

        // Reach and step-up.
        let stale = test_actors::signed_in(admin.user_id(), "Owl", ADMIN, NOW - STEP_UP_MS - 1);
        self.say("set stale ban for good", ips.set(&stale, false, t("10.7.7.7"), -1, r), sanctioned);
        self.say("set stale mute for good", ips.set(&stale, true, t("10.7.7.7"), i64::MAX, r), sanctioned);
        self.say("set stale past ten years", ips.set(&stale, false, t("10.7.7.7"), FOR_GOOD_PAST + 1, r), sanctioned);
        self.say("set admin ban for good", ips.set(&admin, false, t("10.7.7.7"), -1, r), sanctioned);
        self.say("set smod shorter ban", ips.set(&smod, false, t("10.7.7.7"), 1, r), sanctioned);
        self.say("set smod shorter mute", ips.set(&smod, true, t("10.7.7.7"), 1, r), sanctioned);
        self.say("set admin 3000", ips.set(&admin, false, t("10.8.8.8"), 3000, r), sanctioned);
        self.say("set smod a day", ips.set(&smod, false, t("10.8.8.8"), 1440, r), sanctioned);
        self.say("set admin 600", ips.set(&admin, false, t("10.8.8.8"), 600, r), sanctioned);
        self.say("set smod 60", ips.set(&smod, false, t("10.8.8.8"), 60, r), sanctioned);
        self.say("set admin 1", ips.set(&admin, false, t("10.8.8.8"), 1, r), sanctioned);
        self.say("set smod hidden reach", ips.set(&smod, false, t("Wolf"), 1, r), sanctioned);

        // Hosts by their keys.
        self.say("set ipv6", ips.set(&admin, false, t("2a01:4f8:1:2a17::99"), 60, r), sanctioned);
        self.say("set ipv6 /64", ips.set(&admin, false, t("2a01:04f8:0001:2a42::/64"), 60, r), sanctioned);
        self.say("set ipv6 /56", ips.set(&admin, false, t("2a01:4f8:1:2a00::/56"), 60, r), sanctioned);
        self.say("set ipv6 port", ips.set(&admin, false, t("[2a01:4f8:1:2a00::1]:443"), 60, r), sanctioned);
        self.say("set ipv6 /48", ips.set(&admin, false, t("2a01:4f8:1::/48"), 60, r), sanctioned);
        self.say("set ipv6 /x", ips.set(&admin, false, t("2a01:4f8:1::/x"), 60, r), sanctioned);
        self.say("set ipv4 /24", ips.set(&admin, false, t("10.0.0.0/24"), 60, r), sanctioned);
        self.say("set unreadable", ips.set(&admin, false, t("2a01:zz::1"), 60, r), sanctioned);
        self.say("set no host", ips.set(&admin, false, t("0.0.0.0"), 60, r), sanctioned);
        self.say("set no host v6", ips.set(&admin, true, t("::"), 60, r), sanctioned);
        accounts.create("Rex Six", "hunter22", "0.0.0.0").expect("the account");
        self.online("Rex Six", "2a01:4f8:1:2aff:0:0:0:0");
        self.say("mute Rex Six", accounts.mute("Rex Six", 60, false), mute);
        self.say("set lift /56", ips.set(&admin, true, t("2a01:4f8:1:2a00::"), 0, r), sanctioned);
        self.say("set private", ips.set(&admin, false, t("10.1.1.3"), 60, r), sanctioned);
        accounts.public_clients_only();
        self.say("set private public only", ips.set(&admin, false, t("10.1.1.2"), 60, r), sanctioned);
        self.ip("Rex", "10.7.7.7", "0.0.0.0");
        self.say("set name no public address", ips.set(&admin, false, t("Rex"), 60, r), sanctioned);
        self.say("set public", ips.set(&admin, false, t("5.6.7.9"), 60, r), sanctioned);
        self.now.fetch_add(2 * 60 * 60_000, Ordering::SeqCst);
        self.say("lists later", ips.lists(&admin), lists);
    }
}

/// The handles the database drew, in the order of their rows: users'.
fn handles(db: &Database) -> Vec<String> {
    db.tx(|c| {
        let mut out = Vec::new();
        for r in c.query("SELECT handle FROM users ORDER BY id", &[])? {
            out.push(get::string(&r, 1)?);
        }
        Ok(out)
    })
    .expect("the handles read")
}

#[test]
fn ip_bans_are_javas() {
    let (Some(bin), Some(jar)) = (common::pg_bin(), common::server_jar()) else {
        return;
    };
    let jar = parity_kit::deployment_jar(&jar);
    let pg = Postgres::start(&bin);
    let host = pg.host();
    let mut failures: Vec<String> = Vec::new();
    let dir = std::env::temp_dir().join(format!("fastrsc-ip-bans-parity-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("the script's directory");

    let seeded = parity_kit::java_side(
        &common::java(),
        &jar,
        "IpBansParity.java",
        &["seed", &host, "postgres", dir.to_str().expect("a path")],
    )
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

    let scratch =
        database::scratch(&config(&pg, "postgres", "fastrsc ip bans parity"), "ripb").expect("a scratch database");
    let rust_database = scratch.database.clone();
    let db =
        Database::open_with(scratch, &fastrsc_backbone::migrations::all(), &mut |_| {}).expect("the database opens");
    let bus = Arc::new(PgBus::new(db.clone(), Mode::Stepped, Duration::from_millis(200)));
    let deployment = Deployment::new(db.clone(), bus, Duration::from_secs(30), Duration::from_secs(600));
    deployment.define_realm("radium").expect("radium");
    deployment.define_realm("kimchi").expect("kimchi");
    let now = Arc::new(AtomicI64::new(NOW));
    let clock = now.clone();
    let accounts = Accounts::new(
        deployment.clone(),
        vec![("radium".to_string(), RealmRules::DEFAULT), ("kimchi".to_string(), RealmRules::DEFAULT)],
        Box::new(|_| Err(Error::Thrown(Fault::illegal_state("no importer in this proof")))),
        Arc::new(|_| None),
        dir.clone(),
        Arc::new(move || clock.load(Ordering::SeqCst)),
    );
    let mut test = Conn::connect(&pg.target(&rust_database, "fastrsc test")).expect("the test's connection");
    test.set_auto_commit(true).expect("auto-commit");
    let mut script = Script { accounts, now, test, answers: Vec::new() };
    script.run();
    deployment.close();
    println!("script: {} answers by the Java class, {} by the Rust one", java_answers.len(), script.answers.len());

    let java_db = Database::reader(config(&pg, &java_database, "fastrsc test"));
    let rust_db = Database::reader(config(&pg, &rust_database, "fastrsc test"));
    let java_masks = Masks::of(&java_answers, &handles(&java_db));
    let rust_masks = Masks::of(&script.answers, &handles(&rust_db));
    let keep = std::env::var("FASTRSC_KEEP_STATEMENTS").is_ok();
    if keep {
        std::fs::write(dir.join("rust.answers"), script.answers.join("\n")).expect("written");
    }
    failures.extend(parity_kit::first_difference(
        "the answers",
        &java_masks.lines(&java_answers, false),
        &rust_masks.lines(&script.answers, false),
    ));

    // Every table's rows as text. Left out: when a row was written, the database's clock.
    let clock =
        [("bus_messages", "posted_at"), ("staff_actions", "at"), ("worlds", "heartbeat"), ("worlds", "booted_at")];
    let java_rows = java_masks.lines(&parity_kit::rows_of(&java_db, &clock), true);
    let rust_rows = rust_masks.lines(&parity_kit::rows_of(&rust_db, &clock), true);
    println!("rows: {} lines of every table's rows in java's database, {} in rust's", java_rows.len(), rust_rows.len());
    failures.extend(parity_kit::first_difference("the tables' rows", &java_rows, &rust_rows));
    java_db.close();
    rust_db.close();

    let log = pg.statements();
    let sent = |database: &str| -> Vec<Statement> {
        parity_kit::statements(&log, database).into_iter().filter(parity_kit::ours).collect()
    };
    let java_statements = java_masks.statements(&sent(&java_database));
    let rust_statements = rust_masks.statements(&sent(&rust_database));
    println!("statements: {} by the Java class, {} by the Rust one", java_statements.len(), rust_statements.len());
    if keep {
        let show = |all: &[Statement]| all.iter().map(|s| format!("{s:?}")).collect::<Vec<_>>().join("\n");
        std::fs::write(dir.join("java.statements"), show(&java_statements)).expect("written");
        std::fs::write(dir.join("rust.statements"), show(&rust_statements)).expect("written");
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

    if failures.is_empty() && !keep {
        let _ = std::fs::remove_dir_all(&dir);
    }
    assert!(
        failures.is_empty(),
        "{} differences (the script's files are in {}):\n{}",
        failures.len(),
        dir.display(),
        failures.join("\n")
    );
}
