//! The deployment's clans against the Java backbone's own (`ClanStore`, `SharedClans`), on one Postgres the test
//! starts: the Java side (tests/parity/ClansParity.java, compiled beside the server's jar into the backbone's package)
//! runs a script of the record's ops and of books stepped over each bus, each section on a scratch database of its
//! own; the Rust side runs the same script on its own scratch databases.
//!
//! - every line the two print is the same: each verdict, each op's effect, what each book told its world, each
//!   world's clans after each step, the clans the record loads and its rows;
//! - the two sent each section's database the same statements with the same parameters, in the same order.

mod common;

use common::Postgres;
use fastrsc_backbone::bus::memory_bus::MemoryBus;
use fastrsc_backbone::bus::no_bus::NoBus;
use fastrsc_backbone::bus::pg_bus::PgBus;
use fastrsc_backbone::bus::{Bus, Delivery, Endpoint, Mode};
use fastrsc_backbone::database::{self, Config, Database};
use fastrsc_backbone::deployment::Deployment;
use fastrsc_backbone::social::clan_store::{self, Verdict};
use fastrsc_backbone::social::shared_clans::{SharedClans, op_text};
use fastrsc_backbone::social::wire;
use fastrsc_backbone::sql::get;
use fastrsc_server::social::clan_book::{ClanBook, ClanEvent, Note, NoteKind};
use fastrsc_server::social::clan_op::ClanOp;
use fastrsc_server::social::clan_state::{ClanState, Effect};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::rc::Rc;
use std::sync::{Arc, Mutex};
use std::time::Duration;

const NAMES: [&str; 9] = ["Alice", "Bob", "Carol", "Dave", "Erin", "Frank", "Gina", "Hank", "Ivy"];

/// The queries whose rows `rows` prints, each row one text.
const ROWS: [&str; 4] = [
    "SELECT concat_ws(' ', 'clan', id, name, tag, coalesce(leader, '-'), kick_setting, invite_setting, allow_search_join, clan_points, version, deleted, name_key, tag_key) FROM clans ORDER BY id",
    "SELECT concat_ws(' ', 'member', m.clan_id, m.ord, m.username, m.rank, m.kills, m.deaths, m.username_key, a.username) FROM clan_members m JOIN accounts a ON a.id = m.account_id ORDER BY m.clan_id, m.ord",
    "SELECT concat_ws(' ', 'next', next_id) FROM clan_book",
    "SELECT concat_ws(' ', 'world', number, clan_item) FROM worlds ORDER BY number",
];

/// What the script prints, in order; shared with the writers' logs.
#[derive(Clone, Default)]
struct Out(Arc<Mutex<Vec<String>>>);

impl Out {
    fn line(&self, s: impl Into<String>) {
        self.0.lock().expect("the lines").push(s.into());
    }

    fn lines(&self) -> Vec<String> {
        self.0.lock().expect("the lines").clone()
    }
}

/// Every clan, in order: id, name, tag, leader, members with ranks and scores, settings, points, version; then the
/// next id.
fn describe(s: &ClanState) -> String {
    let mut b = String::new();
    for c in s.clans() {
        b.push_str(&format!(
            "{} {} {} led by {} [",
            c.id,
            c.name,
            c.tag,
            c.leader().map_or("-", |l| l.username.as_str())
        ));
        for m in &c.members {
            b.push_str(&format!("{}:{}:{}:{} ", m.username, m.rank, m.kills, m.deaths));
        }
        b.push_str(&format!("] {}{}{} p{} v{} | ", c.settings[0], c.settings[1], c.settings[2], c.points, c.version));
    }
    b.push_str(&format!("next {}", s.next_id()));
    b
}

fn rows(db: &Database) -> String {
    db.tx(|c| {
        let mut b = String::new();
        for q in ROWS {
            for rs in c.query(q, &[])? {
                b.push_str(&get::string(&rs, 1)?);
                b.push_str(" | ");
            }
        }
        Ok(b)
    })
    .expect("the rows read")
}

fn sql(db: &Database, statements: &[&str]) {
    db.tx(|c| {
        for q in statements {
            c.update(q, &[])?;
        }
        Ok(())
    })
    .expect("the statements run");
}

fn accounts(db: &Database) {
    let names: Vec<String> = NAMES.iter().map(|n| format!("'{n}'")).collect();
    sql(
        db,
        &[
            &format!(
                "INSERT INTO users (label, password, created_ms) SELECT n, 'x', 0 FROM unnest(ARRAY[{}]) n",
                names.join(", ")
            ),
            "INSERT INTO accounts (username, username_hash, user_id, created_ws, creation_ip) SELECT u.label, -u.id, u.id, 0, '0.0.0.0' FROM users u ORDER BY u.id",
        ],
    );
}

fn verdict(v: &Verdict) -> String {
    format!(
        "{} {} v{} {}",
        if v.accepted { "accepted" } else { "refused" },
        v.clan,
        v.version,
        v.refusal.unwrap_or("null")
    )
}

fn effect(e: &Effect) -> String {
    format!(
        "{} {} v{} members {}{}{}{}",
        op_text(&e.op),
        e.clan.id,
        e.clan.version,
        e.clan.members.len(),
        e.removed.as_ref().map_or(String::new(), |m| format!(" removed {}", m.username)),
        if e.leader_left { " leader left" } else { "" },
        if e.deleted { " deleted" } else { "" }
    )
}

fn kind(k: NoteKind) -> i32 {
    match k {
        NoteKind::Message => 0,
        NoteKind::Box => 1,
        NoteKind::BigBox => 2,
    }
}

fn create(clan: i32, name: &str, tag: &str, leader: &str) -> ClanOp {
    ClanOp::Create { clan, name: name.into(), tag: tag.into(), leader: leader.into() }
}

fn join(clan: i32, username: &str, group: i32, preferred_icon: i32) -> ClanOp {
    ClanOp::Join { clan, username: username.into(), group, preferred_icon }
}

fn leave(clan: i32, username: &str) -> ClanOp {
    ClanOp::Leave { clan, username: username.into() }
}

fn rank(clan: i32, actor: &str, username: &str, rank: i32) -> ClanOp {
    ClanOp::Rank { clan, actor: actor.into(), username: username.into(), rank }
}

fn settings(clan: i32, actor: &str, setting: i32, state: i32) -> ClanOp {
    ClanOp::Settings { clan, actor: actor.into(), setting, state }
}

fn chat(clan: i32, from: &str, from_group: i32, from_preferred_icon: i32, text: &str) -> ClanOp {
    ClanOp::Chat { clan, from: from.into(), from_group, from_preferred_icon, text: text.into() }
}

// ---- the script ----

struct Script {
    out: Out,
    server: Config,
    /// Each section's scratch database, in order.
    databases: Vec<(String, String)>,
}

impl Script {
    fn scratch(&mut self, section: &str) -> Database {
        let scratch = database::scratch(&self.server, "rclans").expect("a scratch database");
        self.out.line(format!("database {section} {}", scratch.database));
        self.databases.push((section.to_string(), scratch.database.clone()));
        Database::open_with(scratch, &fastrsc_backbone::migrations::all(), &mut |_| {}).expect("the database opens")
    }

    fn apply(&self, db: &Database, op: ClanOp) {
        let got = match db.tx(|c| clan_store::apply(c, &op)) {
            Ok(v) => verdict(&v),
            Err(_) => "error".to_string(),
        };
        self.out.line(format!("apply {} => {got}", op_text(&op)));
    }

    fn load(&self, db: &Database) {
        self.out.line(format!("load {}", describe(&clan_store::load(db).expect("the clans load"))));
    }

    fn store(&mut self) {
        let db = self.scratch("store");
        accounts(&db);
        self.load(&db);
        for op in [
            create(0, "Greens", "GRN", "Alice"),
            create(0, "greens", "X", "Bob"),
            create(0, "Other", "grn", "Bob"),
            create(0, "Reds", "RED", "alice"),
            create(-3, "Reds", "RED", "Bob"),
            join(1, "Carol", 10, -1),
            join(1, "CAROL", 10, 4),
            join(2, "Carol", 10, -1),
            join(9, "Dave", 10, -1),
            join(1, "Dave", 4, 2),
            rank(1, "Alice", "Carol", 2),
            rank(1, "Carol", "Dave", 2),
            rank(1, "Alice", "ALICE", 0),
            rank(1, "Alice", "Erin", 0),
            rank(1, "alice", "carol", 2),
            rank(9, "Alice", "Carol", 0),
            settings(1, "Alice", 0, 2),
            settings(1, "Carol", 1, 0),
            settings(1, "alice", 2, 0),
            settings(1, "Alice", 3, 1),
            chat(1, "Carol", 10, -1, "hello"),
            chat(9, "Carol", 10, -1, "nobody"),
            leave(1, "Erin"),
            join(1, "Ghost", 10, -1),
            rank(1, "Alice", "carol", 1),
            leave(1, "CAROL"),
            create(0, "\u{212A}elvin \u{0130}", "\u{00c5}ng", "Erin"),
            create(0, "kelvin i\u{0307}", "T2", "Frank"),
            create(0, "Kelvin", "\u{00e5}NG", "Frank"),
            create(0, "\u{03a3}\u{03b9}\u{03b3}\u{03bc}\u{03b1}", "\u{03c2}", "Frank"),
            create(0, "Stra\u{00df}e", "\u{03c3}", "Gina"),
        ] {
            self.apply(&db, op);
        }
        self.load(&db);
        self.out.line(format!("rows {}", rows(&db)));
        for op in [leave(4, "frank"), leave(4, "Frank"), join(4, "Gina", 10, -1)] {
            self.apply(&db, op);
        }
        // Rows that rank no member leader, as upstream's boot loads them: its changes refused, a leave thrown.
        sql(&db, &["UPDATE clan_members SET rank = 0 WHERE clan_id = 1"]);
        self.load(&db);
        for op in [
            rank(1, "Dave", "Alice", 2),
            settings(1, "Dave", 0, 0),
            join(1, "Hank", 10, -1),
            leave(1, "Hank"),
            leave(3, "Erin"),
            leave(1, "Dave"),
            leave(1, "Alice"),
        ] {
            self.apply(&db, op);
        }
        self.load(&db);
        self.out.line(format!("rows {}", rows(&db)));
        db.close();
    }

    fn books(&mut self, section: &str, bus: &dyn Fn(&Database) -> Arc<dyn Bus>, shared: bool) {
        let db = self.scratch(section);
        accounts(&db);
        let d = Deployment::new(db.clone(), bus(&db), Duration::from_secs(86_400), Duration::from_secs(86_400));
        d.define_realm("world").expect("the realm");
        let n1 = d.register(1, "One", "world", true).expect("world one registers");
        let mut one = World::new(n1.number, n1.endpoint.clone(), &db, &[("Erin", 2), ("Frank", 2)], &self.out);
        if !shared {
            one.later(|w| w.submit(create(w.clans.state().next_id(), "Greens", "GRN", "Alice")));
            steps(&mut [&mut one], 2);
            one.later(|w| {
                w.submit(join(-1, "Bob", 10, -1));
                w.submit(settings(-1, "Alice", 0, 2));
                w.submit(chat(-1, "Bob", 10, -1, "hi"));
                let a = w.clans.invite("Alice", 10, "Erin");
                let b = w.clans.invite("Alice", 10, "Hank");
                w.out.line(format!("w1 invite {a} {b}"));
                w.clans.note("Frank", Note { kind: NoteKind::Box, text: "boxed".into() });
                w.clans.note("Hank", Note { kind: NoteKind::Message, text: "nobody".into() });
            });
            steps(&mut [&mut one], 2);
            one.later(|w| w.submit(join(-1, "Ghost", 10, -1)));
            steps(&mut [&mut one], 2);
            self.load(&db);
            self.out.line(format!("rows {}", rows(&db)));
            db.close();
            return;
        }
        let n2 = d.register(2, "Two", "world", true).expect("world two registers");
        let mut two = World::new(n2.number, n2.endpoint.clone(), &db, &[("Alice", 1), ("Dave", 1)], &self.out);

        one.later(|w| w.submit(create(w.clans.state().next_id(), "Greens", "GRN", "Alice")));
        steps(&mut [&mut one, &mut two], 2);
        // The same name made on both worlds in one tick: the bus's order gives it to One, and Two's is refused.
        one.later(|w| w.submit(create(w.clans.state().next_id(), "Reds", "RED", "Bob")));
        two.later(|w| w.submit(create(w.clans.state().next_id(), "REDS", "RD", "Carol")));
        steps(&mut [&mut one, &mut two], 2);
        // Two joins in one tick: One's first on every world.
        one.later(|w| w.submit(join(1, "Dave", 10, -1)));
        two.later(|w| w.submit(join(1, "Erin", 10, 3)));
        steps(&mut [&mut one, &mut two], 2);
        // The leader leaves: the first member left leads, on every world.
        one.later(|w| w.submit(leave(1, "alice")));
        steps(&mut [&mut one, &mut two], 2);
        // Two clans made in one tick; Two's settings change, made under the id it knew its own clan by, follows it.
        one.later(|w| w.submit(create(w.clans.state().next_id(), "Golds", "GLD", "Hank")));
        two.later(|w| {
            let next = w.clans.state().next_id();
            let mine = w.clans.submit(create(next, "Blues", "BLU", "Gina")).expect("the clan made").clan.id;
            w.submit(settings(mine, "Gina", 0, 2));
            w.submit(rank(mine, "Gina", "Gina", 2));
        });
        steps(&mut [&mut one, &mut two], 2);
        two.later(|w| w.submit(chat(1, "Erin", 10, 3, "hello")));
        one.later(|w| {
            let a = w.clans.invite("Dave", 10, "Erin");
            let b = w.clans.invite("Dave", 10, "Ivy");
            w.out.line(format!("w1 invite {a} {b}"));
            w.clans.note("Erin", Note { kind: NoteKind::BigBox, text: "big".into() });
            let (a, b) = (w.clans.online_elsewhere("Frank"), w.clans.online_elsewhere("Ivy"));
            w.out.line(format!("w1 elsewhere {a} {b}"));
        });
        two.later(|w| w.clans.note("Dave", Note { kind: NoteKind::Message, text: "plain".into() }));
        steps(&mut [&mut one, &mut two], 2);
        // A join the record fails on (no identity of that name), and the op after it written.
        one.later(|w| {
            w.submit(join(1, "Ghost", 10, -1));
            w.submit(join(2, "Frank", 10, -1));
        });
        steps(&mut [&mut one, &mut two], 2);

        // A world boots mid-way: it joins the bus, an op is written, then it loads; reading the op again changes
        // nothing.
        let n3 = d.register(3, "Three", "world", true).expect("world three registers");
        one.submit(leave(2, "Frank"));
        one.flush();
        let mut three = World::new(n3.number, n3.endpoint.clone(), &db, &[], &self.out);
        two.catch_up();
        three.catch_up();
        steps(&mut [&mut one, &mut two, &mut three], 2);

        // A create read back before the next op on its clan: the op shows under the record's id, nobody told
        // otherwise.
        let next = one.clans.state().next_id();
        let mine = one.clans.submit(create(next, "Teals", "TEL", "Ivy")).expect("the clan made").clan.id;
        one.flush();
        one.catch_up();
        one.submit(settings(mine, "Ivy", 1, 0));
        one.boundary();
        one.state();
        steps(&mut [&mut one, &mut two, &mut three], 2);
        self.load(&db);
        self.out.line(format!("rows {}", rows(&db)));
        db.close();
    }
}

type Action = Box<dyn FnOnce(&mut World)>;

/// A clan world as the lockstep host steps it, a line for each thing its book tells it.
struct World {
    number: i32,
    endpoint: Arc<dyn Endpoint>,
    clans: SharedClans,
    actions: Vec<Action>,
    out: Out,
}

impl World {
    fn new(number: i32, endpoint: Arc<dyn Endpoint>, db: &Database, elsewhere: &[(&str, i32)], out: &Out) -> World {
        let elsewhere: Rc<HashMap<String, i32>> = Rc::new(elsewhere.iter().map(|(n, w)| (n.to_string(), *w)).collect());
        let (a, b) = (elsewhere.clone(), elsewhere);
        let mut clans = SharedClans::new(
            endpoint.clone(),
            db.clone(),
            Rc::new(move |n: &str| a.contains_key(n)),
            Rc::new(move |n: &str| b.get(n).copied().unwrap_or(0)),
        )
        .expect("the book loads");
        let logged = out.clone();
        clans.log(Arc::new(move |l: &str| {
            let first = l.find(": ").expect("a line's subject");
            let second = l[first + 2..].find(": ").expect("a line's failure") + first + 2;
            logged.line(format!("w{number} log {}", &l[..second]));
        }));
        World { number, endpoint, clans, actions: Vec::new(), out: out.clone() }
    }

    fn later(&mut self, a: impl FnOnce(&mut World) + 'static) {
        self.actions.push(Box::new(a));
    }

    fn boundary(&mut self) {
        self.clans.begin();
        for d in self.endpoint.arrived() {
            if let Delivery::Received(m) = d
                && matches!(m.kind, wire::CLAN | wire::CLAN_INVITE | wire::CLAN_NOTE)
            {
                for e in self.clans.received(m.kind, m.from, m.instance, &m.body).expect("a clan message applies") {
                    let n = self.number;
                    match e {
                        ClanEvent::Arrived(e) => self.out.line(format!("w{n} arrived {}", effect(&e))),
                        ClanEvent::Invited { inviter, inviter_group, invited } => {
                            self.out.line(format!("w{n} invited {inviter} {inviter_group} {invited}"))
                        }
                        ClanEvent::Noted { to, line } => {
                            self.out.line(format!("w{n} noted {to} {} {}", kind(line.kind), line.text))
                        }
                    }
                }
            }
        }
        if let Some(refused) = self.clans.settle() {
            let mut b = String::new();
            for r in refused {
                b.push_str(&format!(" {} {}", op_text(&r.op), r.reason.unwrap_or("null")));
            }
            self.out.line(format!("w{} reconciled{b}", self.number));
        }
    }

    fn tick(&mut self) {
        for a in std::mem::take(&mut self.actions) {
            a(self);
        }
    }

    fn flush(&mut self) {
        self.endpoint.flush().join().expect("the bus written");
        self.clans.drain().expect("the clans written");
        self.endpoint.flush().join().expect("the bus written");
    }

    fn catch_up(&mut self) {
        self.endpoint.catch_up().join().expect("the bus read");
    }

    fn submit(&mut self, op: ClanOp) {
        let shown = op_text(&op);
        let e = self.clans.submit(op).expect("the op applies");
        self.out.line(format!("w{} submit {shown} => {}", self.number, effect(&e)));
    }

    fn state(&self) {
        self.out.line(format!("w{} state {}", self.number, describe(self.clans.state())));
    }
}

fn steps(worlds: &mut [&mut World], n: usize) {
    for _ in 0..n {
        worlds.iter_mut().for_each(|w| w.boundary());
        worlds.iter_mut().for_each(|w| w.tick());
        worlds.iter_mut().for_each(|w| w.flush());
        worlds.iter_mut().for_each(|w| w.catch_up());
    }
    worlds.iter().for_each(|w| w.state());
}

// ---- the Java side ----

/// ClansParity.java compiled beside the jar, so its package's package-private classes are its own, and run.
fn java_side(jar: &Path, host: &str) -> String {
    let java = common::java();
    let javac = if java.parent().is_some_and(|p| !p.as_os_str().is_empty()) {
        java.with_file_name("javac")
    } else {
        PathBuf::from("javac")
    };
    let classes = std::env::temp_dir().join(format!("fastrsc-clans-parity-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&classes);
    let source = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/parity/ClansParity.java");
    let compiled =
        Command::new(&javac).arg("-cp").arg(jar).arg("-d").arg(&classes).arg(source).output().expect("javac runs");
    assert!(compiled.status.success(), "ClansParity.java: {}", String::from_utf8_lossy(&compiled.stderr));
    let classpath = std::env::join_paths([jar, classes.as_path()]).expect("a class path");
    let ran = Command::new(&java)
        .arg("-Duser.timezone=UTC")
        .arg("-cp")
        .arg(classpath)
        .arg("fastrsc.backbone.social.ClansParity")
        .args([host, "postgres"])
        .output()
        .expect("java runs");
    let _ = std::fs::remove_dir_all(&classes);
    let out = String::from_utf8_lossy(&ran.stdout).into_owned();
    assert!(ran.status.success(), "ClansParity failed:\n{out}\n{}", String::from_utf8_lossy(&ran.stderr));
    out
}

// ---- the statements ----

/// A statement the server logged: the connection's application name, the text, and its parameters.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Statement {
    application: String,
    text: String,
    parameters: Vec<String>,
}

/// A logged parameter's text as either driver's sending reads back: a boolean, a number and an array's elements
/// each in one form, whichever of the text and the binary format carried it.
fn canonical(value: &str) -> String {
    if value.starts_with('{') && value.ends_with('}') {
        return format!(
            "{{{}}}",
            elements(&value[1..value.len() - 1]).iter().map(|e| canonical(e)).collect::<Vec<_>>().join(",")
        );
    }
    match value {
        "TRUE" | "true" | "t" | "1" => return "t|1".to_string(),
        "FALSE" | "false" | "f" | "0" => return "f|0".to_string(),
        _ => {}
    }
    if value.contains('.')
        && let Ok(number) = value.parse::<f64>()
    {
        return format!("{number}");
    }
    value.to_string()
}

/// An array literal's elements, their quotes taken off: the JDBC driver quotes where the server's own text does not.
fn elements(inner: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut element = String::new();
    let mut any = false;
    let mut chars = inner.chars();
    while let Some(ch) = chars.next() {
        match ch {
            '"' => {
                any = true;
                while let Some(quoted) = chars.next() {
                    match quoted {
                        '\\' => element.extend(chars.next()),
                        '"' => break,
                        other => element.push(other),
                    }
                }
            }
            ',' => {
                out.push(std::mem::take(&mut element));
                any = false;
            }
            other => {
                any = true;
                element.push(other);
            }
        }
    }
    if any || !out.is_empty() {
        out.push(element);
    }
    out
}

/// `Parameters: $1 = 'a', $2 = NULL` as each parameter's canonical text.
fn parameters(detail: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut rest = detail;
    while let Some(at) = rest.find(" = ") {
        rest = &rest[at + 3..];
        if let Some(quoted) = rest.strip_prefix('\'') {
            let mut value = String::new();
            let mut chars = quoted.char_indices();
            let mut end = quoted.len();
            while let Some((i, ch)) = chars.next() {
                if ch == '\'' {
                    if quoted[i + 1..].starts_with('\'') {
                        value.push('\'');
                        chars.next();
                    } else {
                        end = i + 1;
                        break;
                    }
                } else {
                    value.push(ch);
                }
            }
            out.push(canonical(&value));
            rest = &quoted[end..];
        } else {
            out.push("NULL".to_string());
        }
    }
    out
}

/// The statements the server logged on `database`, in order.
fn statements(log: &str, database: &str) -> Vec<Statement> {
    let mut records: Vec<(String, String, String)> = Vec::new();
    for line in log.lines() {
        let fields: Vec<&str> = line.splitn(5, '|').collect();
        if fields.len() == 5 && fields[0].is_empty() && fields[1].chars().all(|c| c.is_ascii_digit()) {
            records.push((fields[2].to_string(), fields[3].to_string(), fields[4].trim_start().to_string()));
        } else if let Some(last) = records.last_mut() {
            last.2.push('\n');
            last.2.push_str(line.trim_start_matches('\t'));
        }
    }
    let mut out: Vec<Statement> = Vec::new();
    for (db, application, message) in records {
        if db != database {
            continue;
        }
        if let Some(statement) = message.strip_prefix("LOG:  ") {
            let text = if let Some(simple) = statement.strip_prefix("statement: ") {
                simple
            } else if let Some(executed) = statement.strip_prefix("execute ") {
                executed.split_once(": ").map_or("", |named| named.1)
            } else {
                continue;
            };
            out.push(Statement { application, text: text.to_string(), parameters: Vec::new() });
        } else if let Some(detail) = message.strip_prefix("DETAIL:  ")
            && let Some(bound) = detail.strip_prefix("Parameters: ").or_else(|| detail.strip_prefix("parameters: "))
            && let Some(last) = out.last_mut()
        {
            last.parameters = parameters(bound);
        }
    }
    // Left out: the JDBC driver's and its pool's own at a connection's start and when one is lent (its settings, the
    // isolation level read, the empty query that tests it).
    out.retain(|s| {
        !s.text.is_empty()
            && s.text != "SHOW TRANSACTION ISOLATION LEVEL"
            && !s.text.starts_with("SET extra_float_digits")
            && !s.text.starts_with("SET application_name")
    });
    out
}

/// Each section's scratch database as a script's lines name it, and the lines without them.
fn sections(lines: &[String]) -> (Vec<(String, String)>, Vec<String>) {
    let mut databases = Vec::new();
    let mut rest = Vec::new();
    for l in lines {
        match l.strip_prefix("database ") {
            Some(named) => {
                let (section, database) = named.split_once(' ').expect("a section and a database");
                databases.push((section.to_string(), database.to_string()));
                rest.push(format!("database {section}"));
            }
            None => rest.push(l.clone()),
        }
    }
    (databases, rest)
}

#[test]
fn the_clans_are_the_java_backbones() {
    let (Some(bin), Some(jar)) = (common::pg_bin(), common::server_jar()) else {
        return;
    };
    let pg = Postgres::start(&bin);
    let host = pg.host();
    let server = Config::of(&host, "postgres", "postgres", None, "clans parity").with_pool(4);

    let java_out = java_side(&jar, &host);
    let java_lines: Vec<String> = java_out.lines().map(str::to_string).collect();

    let mut script = Script { out: Out::default(), server, databases: Vec::new() };
    script.store();
    let pg_db =
        |db: &Database| -> Arc<dyn Bus> { Arc::new(PgBus::new(db.clone(), Mode::Stepped, Duration::from_millis(200))) };
    script.books("nobus", &|_| Arc::new(NoBus::new(Mode::Stepped)), false);
    script.books("memory", &|_| Arc::new(MemoryBus::new(Mode::Stepped)), true);
    script.books("pg", &pg_db, true);
    let rust_lines = script.out.lines();

    let mut failures = Vec::new();
    let (java_databases, java_rest) = sections(&java_lines);
    let (rust_databases, rust_rest) = sections(&rust_lines);
    println!("lines: {} by the Java script, {} by the Rust one", java_rest.len(), rust_rest.len());
    let mut differing = 0;
    for i in 0..java_rest.len().max(rust_rest.len()) {
        let (j, r) = (java_rest.get(i), rust_rest.get(i));
        if j != r {
            differing += 1;
            if differing <= 5 {
                failures.push(format!(
                    "line {} differs:\n  java: {}\n  rust: {}",
                    i + 1,
                    j.map_or("<end>", String::as_str),
                    r.map_or("<end>", String::as_str)
                ));
            }
        }
    }

    let log = pg.statements();
    assert_eq!(
        java_databases.len(),
        rust_databases.len(),
        "the sections: java {java_databases:?}, rust {rust_databases:?}"
    );
    for ((section, java_database), (_, rust_database)) in java_databases.iter().zip(&rust_databases) {
        let (java, rust) = (statements(&log, java_database), statements(&log, rust_database));
        println!("statements of {section}: {} by the Java side, {} by the Rust side", java.len(), rust.len());
        if let Some(i) = (0..java.len().max(rust.len())).find(|&i| java.get(i) != rust.get(i)) {
            failures.push(format!(
                "{section}: statement {} differs:\n  java: {:?}\n  rust: {:?}",
                i + 1,
                java.get(i),
                rust.get(i)
            ));
        }
    }
    if !failures.is_empty() {
        let dir = std::env::temp_dir().join(format!("fastrsc-clans-parity-out-{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("a directory");
        std::fs::write(dir.join("java.lines"), java_lines.join("\n")).expect("written");
        std::fs::write(dir.join("rust.lines"), rust_lines.join("\n")).expect("written");
        failures.push(format!("the lines are in {}", dir.display()));
    }
    assert!(failures.is_empty(), "{} differences:\n{}", failures.len(), failures.join("\n"));
}
