//! ScriptFiles and HostedBots against Java's own (`fastrsc.backbone.admin.ScriptFiles`, `HostedBots`), on one Postgres
//! the test starts: the Java classes run a script of their calls on a scratch database (tests/parity/HostedParity.java),
//! the Rust ones the same script on a scratch database of their own, each on a deployment of both realms over
//! Postgres's bus and a clock the script moves; each call answers the same (a record as Java's `toString` spells it),
//! every table's rows end the same, and the two runs sent the database the same statements with the same parameters,
//! in the same order (tests/parity_kit).

#[path = "../../backbone/tests/common/mod.rs"]
mod common;
mod parity_kit;

use common::Postgres;
use fastrsc_admin::accounts::{self, Accounts, Error, RealmRules};
use fastrsc_admin::hosted_bots::{self, Assigned, Behind, Bot, Compiled, Store};
use fastrsc_admin::hosted_refused::HostedRefused;
use fastrsc_admin::json::Value;
use fastrsc_admin::script_files::{File, Text};
use fastrsc_backbone::bus::Mode;
use fastrsc_backbone::bus::pg_bus::PgBus;
use fastrsc_backbone::database::{self, Config, Database};
use fastrsc_backbone::deployment::Deployment;
use fastrsc_backbone::sql::{Conn, get};
use fastrsc_server::fault::Fault;
use parity_kit::{Masks, Statement};
use std::collections::HashSet;
use std::sync::Arc;
use std::sync::atomic::{AtomicI64, Ordering};
use std::time::Duration;

const NOW: i64 = 2_000_000_000_000;

fn config(pg: &Postgres, database: &str, name: &str) -> Config {
    Config::of(&pg.host(), database, "postgres", None, name).with_pool(4)
}

// ---- Java's toString of each answer ----

fn opt<T: ToString>(v: &Option<T>) -> String {
    v.as_ref().map_or("null".to_string(), T::to_string)
}

fn list<T>(items: &[T], each: impl Fn(&T) -> String) -> String {
    format!("[{}]", items.iter().map(each).collect::<Vec<_>>().join(", "))
}

fn map<V: ToString>(entries: &[(String, V)]) -> String {
    format!("{{{}}}", entries.iter().map(|(k, v)| format!("{k}={}", v.to_string())).collect::<Vec<_>>().join(", "))
}

fn file(f: &File) -> String {
    format!(
        "File[path={}, version={}, bytes={}, updatedMs={}, api={}, stuck={}]",
        f.path, f.version, f.bytes, f.updated_ms, f.api, f.stuck
    )
}

fn text(t: &Text) -> String {
    format!(
        "Text[path={}, version={}, text={}, api={}, stuck={}, original={}, originalApi={}]",
        t.path,
        t.version,
        t.text,
        t.api,
        t.stuck,
        opt(&t.original),
        opt(&t.original_api)
    )
}

fn all(v: &[(String, Text)]) -> String {
    format!("{{{}}}", v.iter().map(|(k, t)| format!("{k}={}", text(t))).collect::<Vec<_>>().join(", "))
}

fn bot(b: &Bot) -> String {
    format!(
        "Bot[realm={}, character={}, world={}, entry={}, files={}, program={}, running={}, generation={}, state={}, reason={}, stateMs={}, api={}, updateError={}, lastStatus={}]",
        b.realm,
        b.character,
        b.world,
        b.entry,
        map(&b.files),
        b.program,
        b.running,
        b.generation,
        b.state,
        b.reason,
        b.state_ms,
        b.api,
        b.update_error,
        opt(&b.last_status)
    )
}

fn found(b: &Option<Bot>) -> String {
    b.as_ref().map_or("null".to_string(), bot)
}

fn assigned(a: &Assigned) -> String {
    format!(
        "Assigned[character={}, entry={}, files={}, sources={}, api={}, program={}, tried={}]",
        a.character,
        a.entry,
        map(&a.files),
        map(&a.sources),
        a.api,
        a.program,
        a.tried
    )
}

fn store(s: &Store) -> String {
    format!(
        "Store[kind={}, world={}, character={}, kept={}, savedMs={}]",
        s.kind,
        opt(&s.world),
        opt(&s.character),
        s.kept,
        opt(&s.saved_ms)
    )
}

/// `TreeMap.toString` of a refusal's details.
fn details(h: &HostedRefused) -> String {
    let mut d: Vec<(String, String)> = h
        .details()
        .iter()
        .map(|(k, v)| {
            let v = match v {
                Value::Long(n) => n.to_string(),
                Value::Str(s) => s.clone(),
                other => panic!("a detail {other:?}"),
            };
            (k.clone(), v)
        })
        .collect();
    d.sort();
    map(&d)
}

fn failed(e: &Error) -> String {
    match e {
        Error::Hosted(h) => format!("hosted {} {} {} {}", h.status(), h.error(), h.message(), details(h)),
        Error::Sql(e) => format!("thrown DatabaseException {}", e.message),
        Error::Store(fastrsc_server::persist::errors::StoreError::Sql { message, .. }) => {
            format!("thrown DatabaseException {message}")
        }
        Error::Thrown(f) => format!(
            "thrown {} {}",
            f.exception.rsplit(['.', '$']).next().unwrap_or(f.exception),
            f.message.as_deref().unwrap_or("null")
        ),
        other => format!("thrown {other:?}"),
    }
}

fn ok(_: &()) -> String {
    "ok".to_string()
}

fn sha(from: i32) -> Vec<u8> {
    (0..32).map(|i| (from + i * 7) as u8).collect()
}

fn one(k: &str, v: i64) -> Vec<(String, i64)> {
    vec![(k.to_string(), v)]
}

fn source(k: &str, v: &str) -> Vec<(String, String)> {
    vec![(k.to_string(), v.to_string())]
}

struct Script {
    accounts: Arc<Accounts>,
    db: Database,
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

    fn run(&mut self) {
        self.sql(
            "UPDATE realms SET new_x = 216, new_y = 451, new_level = '{1,1,1,10,1,1,1,1,1,1,1,1,1,1,1,1,1,1}', new_xp = '{0,0,0,4000,0,0,0,0,0,0,0,0,0,0,0,0,0,0}' WHERE name = 'radium'",
        );
        self.sql(
            "INSERT INTO worlds (number, realm, name, instance, up, heartbeat, booted_at) SELECT 1, id, 'World 1', 1, true, now() + interval '1 day', now() FROM realms WHERE name = 'radium'",
        );
        self.sql(
            "INSERT INTO worlds (number, realm, name, instance, up, heartbeat, booted_at) SELECT 2, id, 'World 2', 2, true, now() + interval '1 day', now() FROM realms WHERE name = 'kimchi'",
        );
        let accounts = self.accounts.clone();
        let f = accounts.scripts();
        let h = accounts.hosted();
        accounts.create("Hoster", "hunter22", "10.0.0.1").expect("the account");
        accounts.create("Other", "hunter22", "10.0.0.2").expect("the account");
        let user = accounts.lookup("Hoster").expect("the account").user_id;
        let other = accounts.lookup("Other").expect("the account").user_id;
        accounts.create_for(user, "Hoster Two", "10.0.0.1", false).expect("the account");
        accounts.create_for(user, "Hoster Six", "10.0.0.1", false).expect("the account");
        let s = Some;

        // Script files.
        self.say("list empty", f.list(user), |v| list(v, file));
        self.say("write new", f.write(user, s("scripts/main.ts"), s("main()"), 0, 9), file);
        self.say("write stale new", f.write(user, s("scripts/main.ts"), s("main(2)"), 0, 9), file);
        self.say("write stale", f.write(user, s("scripts/main.ts"), s("main(2)"), 7, 9), file);
        self.say("write", f.write(user, s("scripts/main.ts"), s("main(2)"), 1, 9), file);
        self.say("write lib", f.write(user, s("lib/util.ts"), s("util()"), 0, 8), file);
        self.say("write other user", f.write(other, s("scripts/main.ts"), s("theirs"), 0, 9), file);
        self.say("write no user", f.write(9999, s("scripts/main.ts"), s("nobody"), 0, 9), file);
        self.say("write bad path", f.write(user, s("a//b"), s("x"), 0, 9), file);
        self.say("write nul", f.write(user, s("a"), s("x\0y"), 0, 9), file);
        self.say("write api", f.write(user, s("a"), s("x"), 0, 10), file);
        let big = "x".repeat(128 * 1024 + 1);
        self.say("write too big", f.write(user, s("big"), Some(&big), 0, 9), file);
        self.say("list", f.list(user), |v| list(v, file));
        self.say("read", f.read(user, s("scripts/main.ts")), text);
        self.say("read missing", f.read(user, s("scripts/none.ts")), text);
        self.say("read bad path", f.read(user, None), text);
        self.say("all", f.all(user), |v| all(v));
        self.say("all no user", f.all(9999), |v| all(v));
        self.say("rename onto a file", f.rename(user, s("lib/util.ts"), s("scripts/main.ts"), 3), file);
        self.say("rename stale", f.rename(user, s("lib/util.ts"), s("lib/u.ts"), 1), file);
        self.say("rename missing", f.rename(user, s("lib/none.ts"), s("lib/u.ts"), 0), file);
        self.say("rename same", f.rename(user, s("lib/util.ts"), s("lib/util.ts"), 3), file);
        self.say("rename", f.rename(user, s("lib/util.ts"), s("lib/u.ts"), 3), file);
        self.say("delete stale", f.delete(user, s("lib/u.ts"), 3), ok);
        self.say("delete missing", f.delete(user, s("lib/none.ts"), 0), ok);
        self.say("write lib again", f.write(user, s("lib/x.ts"), s("x()"), 0, 7), file);
        self.say("behind", f.behind(), |v| list(v, i64::to_string));
        let x = f.read(user, s("lib/x.ts")).expect("the file");
        let u = f.read(user, s("lib/u.ts")).expect("the file");
        self.say("migrated unchanged", f.migrated(user, &x, None), ok);
        self.say("migrated", f.migrated(user, &u, s("util(9)")), ok);
        self.say("migrated stale", f.migrated(user, &u, s("util(10)")), ok);
        self.say("write lib old", f.write(user, s("lib/old.ts"), s("old()"), 0, 3), file);
        let old = f.read(user, s("lib/old.ts")).expect("the file");
        self.say("stuck", f.stuck(user, &old, "no rule for it"), ok);
        self.say("all after", f.all(user), |v| all(v));
        self.say("behind after", f.behind(), |v| list(v, i64::to_string));
        self.say("delete", f.delete(user, s("lib/old.ts"), old.version), ok);
        let full = "y".repeat(128 * 1024);
        for n in 0..16 {
            self.say(&format!("write big {n}"), f.write(user, Some(&format!("big/{n}")), Some(&full), 0, 9), file);
        }
        self.say("list bytes", f.list(user), |v| v.len().to_string());

        // Hosted bots.
        let c1 = Compiled::new(
            "ir one".to_string(),
            sha(1),
            3,
            one("scripts/main.ts", 2),
            source("scripts/main.ts", "main(2)"),
        )
        .expect("compiled");
        let c2 = Compiled::new("ir two".to_string(), sha(2), 5, one("lib/u.ts", 4), source("lib/u.ts", "util(9)"))
            .expect("compiled");
        self.say("compiled short sha", Compiled::new("ir".to_string(), vec![0; 31], 0, vec![], vec![]), |c| {
            format!("{c:?}")
        });
        self.say("running", h.running(user), i64::to_string);
        self.say("running no user", h.running(9999), i64::to_string);
        self.say("list empty", h.list(user), |v| list(v, bot));
        self.say("check", h.check(user, "radium", "hoster", 1), ok);
        self.say("check other realm's world", h.check(user, "radium", "Hoster", 2), ok);
        self.say("check no character", h.check(user, "radium", "Other", 1), ok);
        self.say("check no realm's character", h.check(user, "kimchi", "Hoster", 2), ok);
        self.say("get none", h.get(user, "radium", "Hoster"), bot);
        self.say("assign", h.assign(user, "radium", "Hoster", 1, "scripts/main.ts", &c1, "10.0.0.1"), found);
        self.say("assign same", h.assign(user, "radium", "Hoster", 1, "scripts/main.ts", &c1, "10.0.0.1"), found);
        self.say("assign new program", h.assign(user, "radium", "hoster", 1, "lib/u.ts", &c2, "10.0.0.1"), found);
        self.say("assign no user", h.assign(9999, "radium", "Hoster", 1, "scripts/main.ts", &c1, "10.0.0.1"), found);
        self.say("assign no world", h.assign(user, "radium", "Hoster", 3, "scripts/main.ts", &c1, "10.0.0.1"), found);
        self.say("assign two", h.assign(user, "radium", "Hoster Two", 1, "scripts/main.ts", &c1, "10.0.0.1"), found);
        self.say("get", h.get(user, "radium", "HOSTER"), bot);
        self.say("list", h.list(user), |v| list(v, bot));
        self.say("start", h.start(user, "radium", "Hoster", "10.0.0.1"), found);
        self.say("start again", h.start(user, "radium", "Hoster", "10.0.0.1"), found);
        self.say("start none", h.start(user, "radium", "Nobody", "10.0.0.1"), found);
        self.say("running after", h.running(user), i64::to_string);
        self.sql(&format!("UPDATE users SET online_limit = 1 WHERE id = {user}"));
        self.say("start past the limit", h.start(user, "radium", "Hoster Two", "10.0.0.1"), found);
        self.sql(&format!("UPDATE users SET rank = 1 WHERE id = {user}"));
        self.say("start staff", h.start(user, "radium", "Hoster Two", "10.0.0.1"), found);
        self.sql(&format!("UPDATE users SET rank = 10, online_limit = 2 WHERE id = {user}"));
        self.say("stop", h.stop(user, "radium", "Hoster Two"), found);
        self.say("stop again", h.stop(user, "radium", "Hoster Two"), found);
        self.say("stop none", h.stop(user, "radium", "Hoster Six"), found);
        self.say("stop no character", h.stop(user, "radium", "Other"), found);
        self.say("stale", h.stale(), |v| list(v, i64::to_string));
        self.sql("UPDATE hosted_bots SET api = 8");
        self.say("stale old", h.stale(), |v| list(v, i64::to_string));
        self.say("assigned", h.assigned(user), |v| list(v, assigned));
        self.say("assigned other", h.assigned(other), |v| list(v, assigned));
        let lagging: Vec<Behind> = h.assigned(user).expect("the bots").iter().map(Assigned::behind).collect();
        let c3 = Compiled::new("ir three".to_string(), sha(3), 7, one("lib/u.ts", 4), source("lib/u.ts", "util(10)"))
            .expect("compiled");
        let first = lagging.first().expect("a bot behind");
        let last = lagging.last().expect("a bot behind");
        self.say("migrated", h.migrated(first, &c3), ok);
        self.say("migrated again", h.migrated(first, &c3), ok);
        self.say("stuck", h.stuck(last, "cannot rewrite it"), ok);
        self.say("stuck again", h.stuck(last, "cannot rewrite it"), ok);
        let read = h.assigned(user).expect("the bots");
        let c4 = Compiled::new("ir four".to_string(), sha(4), 9, one("lib/u.ts", 5), source("lib/u.ts", "util(11)"))
            .expect("compiled");
        self.say("notUpdated", h.not_updated(&read[0], "does not compile", 9), ok);
        self.say("assigned tried", h.assigned(user), |v| list(v, assigned));
        self.say("updated", h.updated(&read[0], &c4), ok);
        self.say("updated stale", h.updated(&read[0], &c3), ok);
        self.say("notUpdated stale", h.not_updated(&read[0], "stale", 10), ok);
        self.say("stale after", h.stale(), |v| list(v, i64::to_string));
        self.say("list after", h.list(user), |v| list(v, bot));
        self.sql(&format!(
            "INSERT INTO hosted_user_memory (user_id, version, memory, kept) VALUES ({user}, 1, '\\x0102', 12)"
        ));
        self.sql(&format!(
            "INSERT INTO hosted_world_memory (user_id, world, base, log, kept) VALUES ({user}, 1, '\\x01', '\\x0203', 140)"
        ));
        self.sql(
            "INSERT INTO hosted_memory (character_id, base, log, kept) SELECT ch.id, '\\x01', '', 0 FROM characters ch JOIN accounts a ON a.id = ch.account_id WHERE a.username = 'Hoster Six'",
        );
        self.say("memory", h.memory(user, "radium"), |v| {
            list(v, |s| {
                format!(
                    "{} {} {} {} {}",
                    s.kind,
                    opt(&s.world),
                    opt(&s.character),
                    s.kept,
                    if s.saved_ms.is_none() { "null" } else { "saved" }
                )
            })
        });
        self.say("memory other", h.memory(other, "radium"), |v| list(v, store));
        self.say("memory no realm", h.memory(user, "nowhere"), |v| list(v, store));
        self.say("characterId", h.character_id(user, "radium", "hoster two"), i64::to_string);
        self.say("characterId none", h.character_id(user, "radium", "Other"), i64::to_string);
        self.say("worldOf", h.world_of("radium", 1), bool::to_string);
        self.say("worldOf other", h.world_of("radium", 2), bool::to_string);
        self.say("worldOf no realm", h.world_of("nowhere", 1), bool::to_string);
        self.say("remove", h.remove(user, "radium", "Hoster"), ok);
        self.say("remove again", h.remove(user, "radium", "Hoster"), ok);
        self.say("remove no character", h.remove(user, "radium", "Other"), ok);
        self.say("list end", h.list(user), |v| list(v, bot));

        // The bot's seat's address, a bot behind its owner's files, and the reads a realm's JVM makes for the owner's
        // pages.
        let rows = self.test.query("SELECT id FROM realms WHERE name = 'radium'", &[]).expect("the realm");
        let radium = get::short(&rows[0], 1).expect("its id");
        self.say(
            "assign addressed",
            h.assign(user, "radium", "Hoster Six", 1, "scripts/main.ts", &c1, "2001:db8::6"),
            found,
        );
        self.say("start addressed", h.start(user, "radium", "Hoster Six", "10.0.0.66"), found);
        self.say(
            "assign readdressed",
            h.assign(user, "radium", "Hoster Six", 1, "scripts/main.ts", &c1, "10.0.0.67"),
            found,
        );
        self.say(
            "write behind",
            f.read(user, s("scripts/main.ts"))
                .and_then(|t| f.write(user, s("scripts/main.ts"), s("main(3)"), t.version, 10)),
            file,
        );
        self.say("get behind", h.get(user, "radium", "Hoster Six"), bot);
        let names = |v: &[&str]| v.iter().map(|n| n.to_string()).collect::<HashSet<String>>();
        let db = self.db.clone();
        let owned = names(&["hoster six", "hoster two", "nobody"]);
        self.say("static list", accounts::snapshot(&db, |c| Ok(hosted_bots::list(c, user, radium, &owned)?)), |v| {
            list(v, bot)
        });
        let upper = names(&["Hoster Six"]);
        self.say(
            "static list by lowercase names",
            accounts::snapshot(&db, |c| Ok(hosted_bots::list(c, user, radium, &upper)?)),
            |v| list(v, bot),
        );
        let six = names(&["hoster six"]);
        self.say(
            "static list other realm",
            accounts::snapshot(&db, |c| Ok(hosted_bots::list(c, user, radium + 1, &six)?)),
            |v| list(v, bot),
        );
        self.say("static running", accounts::snapshot(&db, |c| Ok(hosted_bots::running(c, user)?)), i64::to_string);
        self.say(
            "static running no user",
            accounts::snapshot(&db, |c| Ok(hosted_bots::running(c, 9999)?)),
            i64::to_string,
        );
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
fn script_files_and_hosted_bots_are_javas() {
    let (Some(bin), Some(jar)) = (common::pg_bin(), common::server_jar()) else {
        return;
    };
    let jar = parity_kit::deployment_jar(&jar);
    let pg = Postgres::start(&bin);
    let host = pg.host();
    let mut failures: Vec<String> = Vec::new();
    let dir = std::env::temp_dir().join(format!("fastrsc-hosted-parity-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("the script's directory");

    let seeded = parity_kit::java_side(
        &common::java(),
        &jar,
        "HostedParity.java",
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
        database::scratch(&config(&pg, "postgres", "fastrsc hosted parity"), "rhost").expect("a scratch database");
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
    let mut script = Script { accounts, db: db.clone(), test, answers: Vec::new() };
    script.run();
    deployment.close();
    println!("script: {} answers by the Java classes, {} by the Rust ones", java_answers.len(), script.answers.len());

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
    let clock = [
        ("bus_messages", "posted_at"),
        ("staff_actions", "at"),
        ("worlds", "heartbeat"),
        ("worlds", "booted_at"),
        ("script_files", "updated_at"),
        ("hosted_bots", "updated_at"),
        ("hosted_bots", "state_at"),
        ("hosted_user_memory", "saved_at"),
        ("hosted_world_memory", "saved_at"),
        ("hosted_memory", "saved_at"),
    ];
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
    println!("statements: {} by the Java classes, {} by the Rust ones", java_statements.len(), rust_statements.len());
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
