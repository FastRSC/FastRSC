//! The deployment's clans on a Postgres of the test's own (the Java backbone's `ClanStoreTest`,
//! `ClanStoreScaleTest` and `ClanBookTest`, on the record and the book without a backbone):
//!
//! - the record's refusals of rank changes that would leave a clan without a leader, and of changes to a clan that
//!   has none;
//! - each op decides as it would on a read of every clan, reads only the clans it is decided by, and its latency at
//!   10, 1,000 and 10,000 clans;
//! - every op in one order on every clan world, a race refused and settled, ops after a clan made in a race named by
//!   the record's id, a world booting mid-way passing over what its load already held, an op the record fails on
//!   refused, live and in lockstep, an op the live writer gives up, and the record equal to what every world holds.

mod common;

use common::Postgres;
use fastrsc_backbone::bus::memory_bus::MemoryBus;
use fastrsc_backbone::bus::pg_bus::PgBus;
use fastrsc_backbone::bus::{Bus, Delivery, Endpoint, Mode};
use fastrsc_backbone::database::{self, Config, Database};
use fastrsc_backbone::deployment::Deployment;
use fastrsc_backbone::social::clan_store::{self, Verdict};
use fastrsc_backbone::social::shared_clans::{SharedClans, op_text};
use fastrsc_backbone::social::wire;
use fastrsc_backbone::sql::{Conn, get};
use fastrsc_java::random::{Lcg, Random};
use fastrsc_server::social::clan_book::{ClanBook, ClanEvent};
use fastrsc_server::social::clan_op::ClanOp;
use fastrsc_server::social::clan_state::{self, ClanState};
use std::rc::Rc;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// One test's Postgres at a time: each starts its own.
static ALONE: Mutex<()> = Mutex::new(());

fn alone() -> std::sync::MutexGuard<'static, ()> {
    ALONE.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// A fresh scratch database, migrated.
fn fresh(pg: &Postgres, name: &str) -> Database {
    let server = Config::of(&pg.host(), "postgres", "postgres", None, name).with_pool(4);
    let scratch = database::scratch(&server, "clans").expect("a scratch database");
    Database::open_with(scratch, &fastrsc_backbone::migrations::all(), &mut |_| {}).expect("the database opens")
}

fn exec(db: &Database, statements: &[&str]) {
    db.tx(|c| {
        for q in statements {
            c.update(q, &[])?;
        }
        Ok(())
    })
    .expect("the statements run");
}

fn apply(db: &Database, op: &ClanOp) -> Verdict {
    db.tx(|c| clan_store::apply(c, op)).expect("the record decides")
}

/// Every clan, in order: id, name, tag, leader, members with ranks, settings, version (`ClanBookTest.describe`).
fn describe(s: &ClanState) -> String {
    let mut b = String::new();
    for c in s.clans() {
        b.push_str(&format!("{} {} {} led by {} [", c.id, c.name, c.tag, c.leader().expect("a leader").username));
        for m in &c.members {
            b.push_str(&format!("{}:{} ", m.username, m.rank));
        }
        b.push_str(&format!("] {}{}{} v{}\n", c.settings[0], c.settings[1], c.settings[2], c.version));
    }
    b
}

fn create(name: &str, tag: &str, leader: &str) -> ClanOp {
    ClanOp::Create { clan: 0, name: name.into(), tag: tag.into(), leader: leader.into() }
}

fn join(clan: i32, username: &str) -> ClanOp {
    ClanOp::Join { clan, username: username.into(), group: 10, preferred_icon: -1 }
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

fn chat(clan: i32, from: &str, text: &str) -> ClanOp {
    ClanOp::Chat { clan, from: from.into(), from_group: 10, from_preferred_icon: -1, text: text.into() }
}

// ---- the record (ClanStoreTest, ClanStoreScaleTest) ----

/// Members a seeded clan has, and identities beyond them that are in no clan.
const MEMBERS: i32 = 3;
const FREE: i32 = 200;

/// `count` accounts named `name` with hash `hash` of `g` in 1..count, each with a user of its own.
fn accounts(c: &mut Conn, name: &str, hash: &str, count: i32) -> Result<(), fastrsc_backbone::sql::SqlError> {
    c.update(
        &format!(
            "INSERT INTO users (label, password, created_ms) SELECT {name}, 'x', 0 FROM generate_series(1, {count}) g"
        ),
        &[],
    )?;
    c.update(
        &format!(
            "INSERT INTO accounts (username, username_hash, user_id, created_ws, creation_ip) SELECT {name}, {hash}, u.id, 0, '0.0.0.0' FROM generate_series(1, {count}) g JOIN users u ON u.label = {name}"
        ),
        &[],
    )?;
    Ok(())
}

/// `clans` clans made straight into the record: clan i is "Clan i", tagged "T" and i, led by m(3i-2) with m(3i-1)
/// and m(3i); and [`FREE`] identities f1... in no clan.
fn seed(db: &Database, clans: i32) {
    db.tx(|c| {
        accounts(c, "'m' || g", "-g", clans * MEMBERS)?;
        accounts(c, "'f' || g", "-1000000 - g", FREE)?;
        // Keyed as ClanStore.key folds an ASCII name: its lower case.
        c.update(
            &format!(
                "INSERT INTO clans (id, name, tag, leader, kick_setting, invite_setting, allow_search_join, clan_points, version, name_key, tag_key) SELECT g, 'Clan ' || g, 'T' || g, 'm' || ({MEMBERS} * g - {}), 1, 1, 2, 0, 1, 'clan ' || g, 't' || g FROM generate_series(1, {clans}) g",
                MEMBERS - 1
            ),
            &[],
        )?;
        c.update(
            &format!(
                "INSERT INTO clan_members (clan_id, ord, account_id, username, rank, kills, deaths, username_key) SELECT (g - 1) / {MEMBERS} + 1, (g - 1) % {MEMBERS}, i.id, i.username, CASE WHEN (g - 1) % {MEMBERS} = 0 THEN 1 ELSE 0 END, 0, 0, i.username FROM generate_series(1, {}) g JOIN accounts i ON i.username = 'm' || g",
                clans * MEMBERS
            ),
            &[],
        )?;
        c.update(&format!("UPDATE clan_book SET next_id = {}", clans + 1), &[])?;
        Ok(())
    })
    .expect("the clans seeded");
    exec(db, &["ANALYZE accounts, clans, clan_members"]);
}

/// Clan 1 is led by m1 with m2 and m3 ([`seed`]). A rank change naming m1 in any case is refused as the leader's
/// own (design §2), so m1 still leads; a rank change of a member still applies.
#[test]
fn a_rank_change_of_the_leader_in_any_case_is_refused() {
    let Some(bin) = common::pg_bin() else { return };
    let _alone = alone();
    let pg = Postgres::start(&bin);
    let db = fresh(&pg, "clan leader rank");
    seed(&db, 2);
    for op in [rank(1, "m1", "m1", 0), rank(1, "m1", "M1", 0), rank(1, "m1", "M1", 2), rank(1, "M1", "m1", 1)] {
        let v = apply(&db, &op);
        assert_eq!(Some(clan_state::ALREADY_THE_LEADER), v.refusal, "{}", op_text(&op));
    }
    let promoted = apply(&db, &rank(1, "m1", "M2", 2));
    assert!(promoted.accepted);
    assert_eq!(None, promoted.refusal);
    let clan = clan_store::load(&db).expect("the clans load").clan(1).expect("clan 1");
    assert_eq!("m1", clan.leader().expect("a leader").username);
    assert_eq!(clan_state::LEADER, clan.member("m1").expect("m1").rank);
    assert_eq!(2, clan.member("m2").expect("m2").rank);
    db.close();
}

/// A clan whose rows rank no member leader, as upstream's boot loads one (ClanManager.java:144-146): its rank and
/// settings changes are refused as a non-leader's, and the record does not throw.
#[test]
fn a_clan_with_no_leader_refuses_rank_and_settings_changes() {
    let Some(bin) = common::pg_bin() else { return };
    let _alone = alone();
    let pg = Postgres::start(&bin);
    let db = fresh(&pg, "clan no leader");
    seed(&db, 2);
    exec(&db, &["UPDATE clan_members SET rank = 0 WHERE clan_id = 2"]);
    assert!(clan_store::load(&db).expect("the clans load").clan(2).expect("clan 2").leader.is_none());
    for op in [rank(2, "m4", "m5", 2), rank(2, "m4", "m5", 1), settings(2, "m4", 0, 2)] {
        let v = apply(&db, &op);
        assert_eq!(Some(clan_state::NOT_THE_LEADER), v.refusal, "{}", op_text(&op));
    }
    assert_eq!(Some(clan_state::ALREADY_THE_LEADER), apply(&db, &rank(1, "m1", "M1", 0)).refusal);
    db.close();
}

/// ClanStore's decision as a read of every clan makes it: the op checked and applied against the whole record, a
/// made clan taking the book's next id. The reference the record must agree with.
struct Reference {
    s: ClanState,
    next: i32,
}

impl Reference {
    fn new(s: ClanState) -> Reference {
        let next = s.next_id();
        Reference { s, next }
    }

    fn apply(&mut self, op: &ClanOp) -> Verdict {
        if let ClanOp::Chat { .. } = op {
            return if self.s.clan(op.clan()).is_none() {
                Verdict { accepted: false, clan: op.clan(), version: 0, refusal: Some("no such clan") }
            } else {
                Verdict { accepted: true, clan: op.clan(), version: 0, refusal: None }
            };
        }
        if let Some(refusal) = self.s.refusal(op) {
            return Verdict { accepted: false, clan: op.clan(), version: 0, refusal: Some(refusal) };
        }
        let id = if matches!(op, ClanOp::Create { .. }) {
            self.next += 1;
            self.next - 1
        } else {
            op.clan()
        };
        let clan = self.s.apply(op.clone(), id).expect("an op the reference accepts applies").clan;
        Verdict { accepted: true, clan: id, version: clan.version, refusal: None }
    }
}

/// Four hundred ops drawn at random, many racing the record's rules: names and tags taken in another case, and in
/// cases only Java's `equalsIgnoreCase` folds together (the Kelvin sign and k, dotted capital I and i, final and
/// plain sigma); leaders already in a clan, joins to full or gone clans, leaves of non-members and of last members.
/// Every verdict, and the record after, is what the reference makes of the same ops on the whole record.
#[test]
fn each_op_decides_as_a_read_of_every_clan_would() {
    let Some(bin) = common::pg_bin() else { return };
    let _alone = alone();
    let pg = Postgres::start(&bin);
    let db = fresh(&pg, "clan decisions");
    seed(&db, 40);
    db.tx(|c| Ok(accounts(c, "'big' || g", "-2000000 - g", clan_state::MAX_SIZE as i32)?)).expect("the accounts");
    let mut reference = Reference::new(clan_store::load(&db).expect("the clans load"));
    let mut names: Vec<String> = [
        "Clan 3",
        "CLAN 3",
        "clan 7",
        "T5",
        "t9",
        "Kelvin",
        "\u{212a}elvin",
        "KELVIN",
        "\u{0130}stanbul",
        "istanbul",
        "ISTANBUL",
        "\u{03a3}\u{03b9}\u{03b3}\u{03bc}\u{03b1}",
        "\u{03c3}\u{03b9}\u{03b3}\u{03bc}\u{03b1}",
        "\u{03c2}\u{03b9}\u{03b3}\u{03bc}\u{03b1}",
        "Stra\u{00df}e",
        "STRASSE",
        "\u{00c5}ngstr\u{00f6}m",
        "\u{00e5}NGSTR\u{00d6}M",
        "Fresh",
        "FRESH",
    ]
    .iter()
    .map(|s| s.to_string())
    .collect();
    for i in 0..30 {
        names.push(format!("New {i}"));
    }
    let mut people: Vec<String> = Vec::new();
    for i in 1..=40 * MEMBERS {
        people.push(if i % 7 == 0 { format!("M{i}") } else { format!("m{i}") });
    }
    for i in 1..=30 {
        people.push(if i % 3 == 0 { format!("F{i}") } else { format!("f{i}") });
    }
    let mut r = Lcg::new(20261114);
    // A clan filled to the most it holds, then one more join.
    let make = ClanOp::Create { clan: 0, name: "Full".into(), tag: "FULL".into(), leader: "big1".into() };
    assert_eq!(reference.apply(&make), apply(&db, &make));
    let full = reference.s.by_name_or_tag("Full").expect("the full clan").id;
    for i in 2..=clan_state::MAX_SIZE + 1 {
        let op = join(full, &format!("big{i}"));
        assert_eq!(reference.apply(&op), apply(&db, &op), "{}", op_text(&op));
    }
    for n in 0..400 {
        let live = reference.s.clans().to_vec();
        let some = live[r.next_int_bound(live.len() as i32) as usize].clone();
        let clan_id = if r.next_int_bound(10) == 0 { reference.next + r.next_int_bound(3) - 2 } else { some.id };
        let someone = people[r.next_int_bound(people.len() as i32) as usize].clone();
        let member = some.members[r.next_int_bound(some.members.len() as i32) as usize].username.clone();
        let leader = some.leader().expect("a leader").username.clone();
        // The game refuses the leader's own rank (Clans' RANK_PLAYER, InterfaceOptionHandler.java:459-462).
        let led: Vec<&str> = some
            .members
            .iter()
            .enumerate()
            .filter(|(i, _)| Some(*i) != some.leader)
            .map(|(_, m)| m.username.as_str())
            .collect();
        let op = match r.next_int_bound(7) {
            0 | 1 => {
                let name = names[r.next_int_bound(names.len() as i32) as usize].clone();
                let tag = names[r.next_int_bound(names.len() as i32) as usize].clone();
                let leader = if r.next_boolean() { someone } else { member };
                ClanOp::Create { clan: 0, name, tag, leader }
            }
            2 => join(clan_id, &someone),
            3 => {
                let clan = if r.next_boolean() { some.id } else { clan_id };
                let username = if r.next_int_bound(3) == 0 {
                    someone
                } else if r.next_boolean() {
                    fastrsc_java::string::to_upper_case(&member)
                } else {
                    member
                };
                leave(clan, &username)
            }
            4 => {
                if led.is_empty() {
                    chat(some.id, &someone, &format!("alone {n}"))
                } else {
                    let actor = if r.next_int_bound(4) == 0 { someone } else { leader };
                    let username = led[r.next_int_bound(led.len() as i32) as usize];
                    rank(some.id, &actor, username, r.next_int_bound(3))
                }
            }
            5 => {
                let actor = if r.next_int_bound(4) == 0 { member } else { leader };
                let setting = r.next_int_bound(4);
                settings(some.id, &actor, setting, r.next_int_bound(4))
            }
            _ => chat(clan_id, &someone, &format!("hello {n}")),
        };
        assert_eq!(reference.apply(&op), apply(&db, &op), "op {n}: {}", op_text(&op));
    }
    assert_eq!(describe(&reference.s), describe(&clan_store::load(&db).expect("the clans load")));
    db.close();
}

/// What one op's transaction read of clans and clan_members, by its scans: rows fetched and rows scanned.
fn read(c: &mut Conn) -> Result<[i64; 2], fastrsc_backbone::sql::SqlError> {
    let mut out = [0; 2];
    for rs in c.query(
        "SELECT relname, coalesce(seq_tup_read, 0) + coalesce(idx_tup_fetch, 0) FROM pg_stat_xact_user_tables WHERE relname IN ('clans', 'clan_members')",
        &[],
    )? {
        out[if get::string(&rs, 1)? == "clans" { 0 } else { 1 }] = get::long(&rs, 2)?;
    }
    Ok(out)
}

/// One round of every kind of op against a record of `clans` seeded clans; `k` keeps names and members apart.
fn ops(clans: i32, k: i32) -> Vec<ClanOp> {
    let target = 1 + (k * 7919) % clans;
    let leader = format!("m{}", MEMBERS * target - (MEMBERS - 1));
    let free = format!("f{}", 1 + k % FREE);
    vec![
        create(&format!("Made {k}"), &format!("M{k}"), &format!("f{}", 1 + (k + FREE / 2) % FREE)),
        create(&format!("CLAN {target}"), &format!("X{k}"), &free),
        join(target, &free),
        leave(target, &free),
        rank(
            target,
            &leader,
            &format!("m{}", MEMBERS * target),
            if k % 2 == 0 { clan_state::GENERAL } else { clan_state::NORMAL },
        ),
        settings(target, &leader, 0, k % 3),
        chat(target, &leader, &format!("hello {k}")),
    ]
}

/// At 10,000 clans, each op reads a handful of rows of each table: its clan, the ones its names could match.
#[test]
fn each_op_reads_only_the_clans_it_needs() {
    let Some(bin) = common::pg_bin() else { return };
    let _alone = alone();
    let pg = Postgres::start(&bin);
    let db = fresh(&pg, "clan reads");
    seed(&db, 10_000);
    for op in ops(10_000, 0) {
        // Read within the op's transaction, before and after it: the counts also hold earlier ones not yet reported.
        let rows = db
            .tx(|c| {
                let before = read(c)?;
                clan_store::apply(c, &op)?;
                let after = read(c)?;
                Ok([after[0] - before[0], after[1] - before[1]])
            })
            .expect("the op decides");
        assert!(rows[0] <= 10 && rows[1] <= 3 * MEMBERS as i64 + 10, "{} read {rows:?}", op_text(&op));
    }
    db.close();
}

const KINDS: [&str; 7] = ["create", "create refused", "join", "leave", "rank", "settings", "chat"];

/// Each kind of op, thirty times, against 10, 1,000 and 10,000 clans of three members: the median and the 90th
/// percentile of its transaction, in milliseconds. Printed, and kept in `FASTRSC_CLAN_LATENCY_OUT` when set.
#[test]
fn latency_at_ten_a_thousand_and_ten_thousand_clans() {
    let Some(bin) = common::pg_bin() else { return };
    let _alone = alone();
    let pg = Postgres::start(&bin);
    let mut report =
        vec![format!("{:<16} {:>16} {:>16} {:>16}", "op (ms, p50/p90)", "10 clans", "1,000 clans", "10,000 clans")];
    let sizes = [10, 1_000, 10_000];
    let rounds = 30;
    let mut times = vec![vec![vec![0u128; rounds]; KINDS.len()]; sizes.len()];
    for (z, &size) in sizes.iter().enumerate() {
        let db = fresh(&pg, &format!("clan latency {size}"));
        seed(&db, size);
        for k in -5..rounds as i32 {
            for (o, op) in ops(size, k + 5).iter().enumerate() {
                let t0 = Instant::now();
                apply(&db, op);
                let t = t0.elapsed().as_nanos();
                // The first five rounds warm the connection's statements and the server's caches.
                if k >= 0 {
                    times[z][o][k as usize] = t;
                }
            }
        }
        db.close();
    }
    for (o, kind) in KINDS.iter().enumerate() {
        let mut line = format!("{kind:<16}");
        for per in &times {
            let mut t = per[o].clone();
            t.sort_unstable();
            let ms = |v: u128| v as f64 / 1e6;
            line.push_str(&format!(" {:>16}", format!("{:.2} / {:.2}", ms(t[t.len() / 2]), ms(t[t.len() * 9 / 10]))));
        }
        report.push(line);
    }
    for l in &report {
        println!("{l}");
    }
    if let Ok(out) = std::env::var("FASTRSC_CLAN_LATENCY_OUT") {
        std::fs::write(out, report.join("\n") + "\n").expect("the report written");
    }
}

// ---- the book (ClanBookTest) ----

const RADIUM: &str = "radium";
const KIMCHI: &str = "kimchi";
const EXPIRY: Duration = Duration::from_secs(30);

/// A deployment on `db` with both realms declared (`Fixtures.pg`, `Fixtures.memory`).
fn deploy(db: &Database, bus: Arc<dyn Bus>) -> Deployment {
    let d = Deployment::new(db.clone(), bus, EXPIRY, Duration::from_secs(600));
    d.define_realm(RADIUM).expect("a realm");
    d.define_realm(KIMCHI).expect("a realm");
    d
}

fn pg_bus(db: &Database, mode: Mode) -> Arc<dyn Bus> {
    Arc::new(PgBus::new(db.clone(), mode, Duration::from_millis(200)))
}

/// Identities of these names, each with a user of its own.
fn identities(db: &Database, names: &[&str]) {
    db.tx(|c| {
        for name in names {
            let quoted = format!("'{name}'");
            accounts(c, &quoted, "-1000 - u.id", 1)?;
        }
        Ok(())
    })
    .expect("the identities made");
}

type Action = Box<dyn FnOnce(&mut ClanWorld)>;

/// A clan world as the host steps it: its book over its endpoint, and what its book told it.
struct ClanWorld {
    number: i32,
    endpoint: Arc<dyn Endpoint>,
    book: SharedClans,
    heard: Vec<String>,
    actions: Vec<Action>,
}

impl ClanWorld {
    fn new(node: &fastrsc_backbone::world_node::Node) -> ClanWorld {
        let book = SharedClans::new(node.endpoint.clone(), node.db().clone(), Rc::new(|_| false), Rc::new(|_| 0))
            .expect("the book loads");
        ClanWorld { number: node.number, endpoint: node.endpoint.clone(), book, heard: Vec::new(), actions: Vec::new() }
    }

    fn later(&mut self, a: impl FnOnce(&mut ClanWorld) + 'static) {
        self.actions.push(Box::new(a));
    }

    /// `SharedBackbone.tickBoundary`'s clans: begun, each clan message, settled.
    fn boundary(&mut self) {
        self.book.begin();
        for d in self.endpoint.arrived() {
            if let Delivery::Received(m) = d
                && matches!(m.kind, wire::CLAN | wire::CLAN_INVITE | wire::CLAN_NOTE)
            {
                for e in self.book.received(m.kind, m.from, m.instance, &m.body).expect("a clan message applies") {
                    if let ClanEvent::Arrived(e) = e {
                        self.heard.push(format!(
                            "arrived {}{}{}",
                            op_text(&e.op),
                            if e.leader_left { " leader left" } else { "" },
                            if e.deleted { " deleted" } else { "" }
                        ));
                    }
                }
            }
        }
        if let Some(refused) = self.book.settle()
            && !refused.is_empty()
        {
            let ops: Vec<String> = refused.iter().map(|r| op_text(&r.op)).collect();
            self.heard.push(format!("refused [{}]", ops.join(", ")));
        }
    }

    fn tick(&mut self) {
        for a in std::mem::take(&mut self.actions) {
            a(self);
        }
    }

    /// `SharedBackbone.flush`'s: what was posted before the clans' writes goes first.
    fn flush(&mut self) {
        self.endpoint.flush().join().expect("the bus written");
        self.book.drain().expect("the clans written");
        self.endpoint.flush().join().expect("the bus written");
    }

    fn catch_up(&mut self) {
        self.endpoint.catch_up().join().expect("the bus read");
    }

    fn submit(&mut self, op: ClanOp) -> i32 {
        self.book.submit(op).expect("the op applies").clan.id
    }

    fn next(&self) -> i32 {
        self.book.state().next_id()
    }

    fn heard(&self) -> String {
        format!("[{}]", self.heard.join(", "))
    }
}

/// Every world in lockstep (`Lockstep.step`): each world's boundary, then tick, then writes, then reads.
fn steps(worlds: &mut [&mut ClanWorld], n: usize) {
    for _ in 0..n {
        worlds.iter_mut().for_each(|w| w.boundary());
        worlds.iter_mut().for_each(|w| w.tick());
        worlds.iter_mut().for_each(|w| w.flush());
        worlds.iter_mut().for_each(|w| w.catch_up());
    }
}

fn rows(db: &Database) -> String {
    db.tx(|c| {
        let mut b = String::new();
        for rs in c.query("SELECT id, name, leader, kick_setting, version, deleted FROM clans ORDER BY id", &[])? {
            b.push_str(&format!(
                "{} {} {} {} v{}{}\n",
                get::int(&rs, 1)?,
                get::string(&rs, 2)?,
                get::opt_string(&rs, 3)?.unwrap_or_else(|| "null".into()),
                get::int(&rs, 4)?,
                get::int(&rs, 5)?,
                if get::bool(&rs, 6)? { " deleted" } else { "" }
            ));
        }
        for rs in c.query(
            "SELECT m.clan_id, m.ord, m.username, m.rank, i.username FROM clan_members m JOIN accounts i ON i.id = m.account_id ORDER BY 1, 2",
            &[],
        )? {
            b.push_str(&format!(
                "{}.{} {}:{} ({})\n",
                get::int(&rs, 1)?,
                get::int(&rs, 2)?,
                get::string(&rs, 3)?,
                get::int(&rs, 4)?,
                get::string(&rs, 5)?
            ));
        }
        Ok(b)
    })
    .expect("the rows read")
}

fn state(w: &ClanWorld) -> String {
    describe(w.book.state())
}

fn scenario(pg: &Postgres, name: &str, bus: &dyn Fn(&Database) -> Arc<dyn Bus>) -> String {
    let db = fresh(pg, name);
    let d = deploy(&db, bus(&db));
    let n1 = d.register(1, "One", KIMCHI, false).expect("world one");
    let n2 = d.register(2, "Two", RADIUM, false).expect("world two");
    identities(&db, &["Alice", "Bob", "Carol", "Dave", "Erin", "Frank", "Gina", "Hank"]);
    let mut one = ClanWorld::new(&n1);
    let mut two = ClanWorld::new(&n2);
    let mut log = String::new();

    one.later(|w| {
        let next = w.next();
        w.submit(ClanOp::Create { clan: next, name: "Greens".into(), tag: "GRN".into(), leader: "Alice".into() });
    });
    steps(&mut [&mut one, &mut two], 2);
    // The same name made on both worlds in one tick: the bus's order gives it to One, and Two's is refused.
    one.later(|w| {
        w.submit(create("Reds", "RED", "Bob"));
    });
    two.later(|w| {
        w.submit(create("REDS", "RD", "Carol"));
    });
    steps(&mut [&mut one, &mut two], 2);
    assert_eq!(state(&one), state(&two));
    // Until the record numbers it, a clan is known on its own world by a negative id.
    assert!(
        two.heard.contains(&"refused [Create[clan=-1, name=REDS, tag=RD, leader=Carol]]".to_string()),
        "{}",
        two.heard()
    );
    // Two joins in one tick: One's first on every world.
    one.later(|w| {
        w.submit(join(1, "Dave"));
    });
    two.later(|w| {
        w.submit(join(1, "Erin"));
    });
    steps(&mut [&mut one, &mut two], 2);
    // The leader leaves: the first member left leads, on every world.
    one.later(|w| {
        w.submit(leave(1, "alice"));
    });
    steps(&mut [&mut one, &mut two], 2);
    // Two clans made in one tick get 3 and 4; Two's settings change, made under the id it knew its own clan by,
    // reaches 4.
    one.later(|w| {
        w.submit(create("Golds", "GLD", "Hank"));
    });
    two.later(|w| {
        let mine = w.submit(create("Blues", "BLU", "Gina"));
        w.submit(settings(mine, "Gina", 0, 2));
    });
    steps(&mut [&mut one, &mut two], 2);
    two.later(|w| {
        w.submit(chat(1, "Erin", "hello"));
    });
    steps(&mut [&mut one, &mut two], 2);
    assert_eq!(state(&one), state(&two));
    log.push_str(&state(&one));

    // A world boots mid-way: it joins the bus, an op is written, then it loads; reading the op again changes nothing.
    let n3 = d.register(3, "Three", KIMCHI, false).expect("world three");
    one.submit(join(2, "Frank"));
    one.flush();
    let mut three = ClanWorld::new(&n3);
    two.catch_up();
    three.catch_up();
    steps(&mut [&mut one, &mut two, &mut three], 2);
    assert_eq!(state(&one), state(&three));
    assert_eq!(state(&one), state(&two));
    assert_eq!(state(&one), describe(&clan_store::load(&db).expect("the clans load")));
    log.push_str(&state(&three));
    for w in [&one, &two, &three] {
        log.push_str(&format!("w{} {}\n", w.number, w.heard()));
    }
    log.push_str(&rows(&db));
    n1.close();
    n2.close();
    n3.close();
    db.close();
    log
}

#[test]
fn one_order_on_every_clan_world() {
    let Some(bin) = common::pg_bin() else { return };
    let _alone = alone();
    let pg = Postgres::start(&bin);
    let log = scenario(&pg, "clans", &|db| pg_bus(db, Mode::Stepped));
    let clans = [
        "1 Greens GRN led by Dave [Dave:1 Erin:0 ] 111 v4",
        "2 Reds RED led by Bob [Bob:1 ] 111 v1",
        "3 Golds GLD led by Hank [Hank:1 ] 111 v1",
        "4 Blues BLU led by Gina [Gina:1 ] 211 v2",
        "",
    ]
    .join("\n");
    assert!(log.starts_with(&clans), "{log}");
    assert!(log.contains("2 Reds RED led by Bob [Bob:1 Frank:0 ] 111 v2"), "{log}");
    assert!(log.contains("w1 [arrived Join[clan=1, username=Erin, group=10, preferredIcon=-1]"), "{log}");
    assert!(log.contains("arrived Leave[clan=1, username=alice] leader left"), "{log}");
    assert!(log.contains("arrived Chat[clan=1, from=Erin, fromGroup=10, fromPreferredIcon=-1, text=hello]"), "{log}");
    assert!(log.contains("1.0 Dave:1 (Dave)"), "{log}");
}

/// The same ops give the same clans, lines and rows on every run and on either transport.
#[test]
fn deterministic_on_either_transport() {
    let Some(bin) = common::pg_bin() else { return };
    let _alone = alone();
    let pg = Postgres::start(&bin);
    let first = scenario(&pg, "clans pg", &|db| pg_bus(db, Mode::Stepped));
    assert_eq!(first, scenario(&pg, "clans pg again", &|db| pg_bus(db, Mode::Stepped)));
    assert_eq!(first, scenario(&pg, "clans memory", &|_| Arc::new(MemoryBus::new(Mode::Stepped))));
}

/// A world's create read back before its next op on that clan, as a live reader can: the op still shows, under the
/// id the record gave the clan, and nobody is told otherwise.
#[test]
fn an_op_on_its_way_follows_its_clan_to_the_record_id() {
    let Some(bin) = common::pg_bin() else { return };
    let _alone = alone();
    let pg = Postgres::start(&bin);
    let db = fresh(&pg, "clans split");
    let d = deploy(&db, pg_bus(&db, Mode::Stepped));
    let n1 = d.register(1, "One", KIMCHI, false).expect("world one");
    identities(&db, &["Gina"]);
    let mut one = ClanWorld::new(&n1);
    let mine = one.submit(create("Blues", "BLU", "Gina"));
    one.flush();
    one.catch_up();
    one.submit(settings(mine, "Gina", 0, 2));
    one.boundary();
    assert_eq!("1 Blues BLU led by Gina [Gina:1 ] 211 v2\n", state(&one));
    assert!(one.heard.is_empty(), "{}", one.heard());
    one.flush();
    one.catch_up();
    one.boundary();
    assert_eq!("1 Blues BLU led by Gina [Gina:1 ] 211 v2\n", state(&one));
    assert_eq!(state(&one), describe(&clan_store::load(&db).expect("the clans load")));
    n1.close();
    db.close();
}

const GHOST_FAILED: &str =
    "clans of world 1: the record failed on op Join[clan=1, username=Ghost, group=10, preferredIcon=-1], refused: ";

fn logged_to(world: &mut ClanWorld) -> Arc<Mutex<Vec<String>>> {
    let logged = Arc::new(Mutex::new(Vec::new()));
    let to = logged.clone();
    world.book.log(Arc::new(move |l: &str| to.lock().expect("the lines").push(l.to_string())));
    logged
}

/// An op the record fails on, a join of a name that is no identity of the deployment ([`clan_store::apply`]), goes
/// on the bus refused: the failure is logged once, the world that made it settles its view, the other passes over
/// it, and the op after it is written.
#[test]
fn an_op_the_record_fails_on_is_refused_and_the_writer_goes_on() {
    let Some(bin) = common::pg_bin() else { return };
    let _alone = alone();
    let pg = Postgres::start(&bin);
    let db = fresh(&pg, "clans failing");
    let d = deploy(&db, pg_bus(&db, Mode::Stepped));
    let n1 = d.register(1, "One", KIMCHI, false).expect("world one");
    let n2 = d.register(2, "Two", RADIUM, false).expect("world two");
    identities(&db, &["Alice", "Bob"]);
    let mut one = ClanWorld::new(&n1);
    let mut two = ClanWorld::new(&n2);
    let logged = logged_to(&mut one);
    one.later(|w| {
        w.submit(create("Greens", "GRN", "Alice"));
    });
    steps(&mut [&mut one, &mut two], 2);
    one.later(|w| {
        w.submit(join(1, "Ghost"));
        w.submit(join(1, "Bob"));
    });
    steps(&mut [&mut one, &mut two], 2);
    assert!(
        one.heard.contains(&"refused [Join[clan=1, username=Ghost, group=10, preferredIcon=-1]]".to_string()),
        "{}",
        one.heard()
    );
    assert_eq!("1 Greens GRN led by Alice [Alice:1 Bob:0 ] 111 v2\n", state(&one));
    assert_eq!(state(&one), state(&two));
    assert_eq!(state(&one), describe(&clan_store::load(&db).expect("the clans load")));
    let logged = logged.lock().expect("the lines").clone();
    assert_eq!(1, logged.len(), "{logged:?}");
    assert!(logged[0].starts_with(GHOST_FAILED), "{}", logged[0]);
    n1.close();
    n2.close();
    db.close();
}

/// As [`an_op_the_record_fails_on_is_refused_and_the_writer_goes_on`], on a live world's writer thread, Bob's
/// commit slow: the world shows his join at once, so it has settled only once the record holds it too.
#[test]
fn a_live_writer_refuses_an_op_the_record_fails_on_and_goes_on() {
    let Some(bin) = common::pg_bin() else { return };
    let _alone = alone();
    let pg = Postgres::start(&bin);
    let db = fresh(&pg, "clans failing live");
    let d = deploy(&db, pg_bus(&db, Mode::Live));
    let n1 = d.register(1, "One", KIMCHI, false).expect("world one");
    identities(&db, &["Alice", "Bob"]);
    let mut one = ClanWorld::new(&n1);
    let logged = logged_to(&mut one);
    exec(
        &db,
        &[
            "CREATE FUNCTION stall() RETURNS trigger LANGUAGE plpgsql AS $$ BEGIN PERFORM pg_sleep(2); RETURN NULL; END $$",
            "CREATE CONSTRAINT TRIGGER stall AFTER INSERT ON clan_members DEFERRABLE INITIALLY DEFERRED FOR EACH ROW WHEN (NEW.username = 'Bob') EXECUTE FUNCTION stall()",
        ],
    );
    let mine = one.submit(create("Greens", "GRN", "Alice"));
    one.submit(join(mine, "Ghost"));
    one.submit(join(mine, "Bob"));
    let settled = "1 Greens GRN led by Alice [Alice:1 Bob:0 ] 111 v2\n";
    let deadline = Instant::now() + Duration::from_secs(20);
    while Instant::now() < deadline
        && !(state(&one) == settled
            && one.heard.iter().any(|h| h.starts_with("refused"))
            && describe(&clan_store::load(&db).expect("the clans load")) == settled)
    {
        std::thread::sleep(Duration::from_millis(20));
        one.boundary();
    }
    assert_eq!(settled, state(&one));
    assert!(
        one.heard.contains(&"refused [Join[clan=1, username=Ghost, group=10, preferredIcon=-1]]".to_string()),
        "{}",
        one.heard()
    );
    assert_eq!(settled, describe(&clan_store::load(&db).expect("the clans load")));
    let logged = logged.lock().expect("the lines").clone();
    assert_eq!(1, logged.len(), "{logged:?}");
    assert!(logged[0].starts_with(GHOST_FAILED), "{}", logged[0]);
    n1.close();
}

/// Live worlds' tick boundaries every 100 ms until `done` holds, within 20 s; with no `what`, for 2 s whatever
/// holds.
fn live(worlds: &mut [&mut ClanWorld], done: &dyn Fn(&[&mut ClanWorld]) -> bool, what: Option<&str>) {
    let deadline = Instant::now() + if what.is_none() { Duration::from_secs(2) } else { Duration::from_secs(20) };
    while Instant::now() < deadline {
        worlds.iter_mut().for_each(|w| w.boundary());
        if what.is_some() && done(worlds) {
            return;
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    assert!(what.is_none(), "not within 20 s: {}", what.unwrap_or_default());
}

/// An op the live writer gives up, its refusal unwritable too, posts no echo: here a chat line past `writeUTF`'s
/// 65,535 bytes. The world's next echo is its next op's own, so no op of the world stays pending. Bob leaves after
/// it, and another world takes him back in: this world shows him in, as the record holds him.
#[test]
fn an_op_given_up_leaves_none_of_its_worlds_ops_pending() {
    let Some(bin) = common::pg_bin() else { return };
    let _alone = alone();
    let pg = Postgres::start(&bin);
    let db = fresh(&pg, "clans given up");
    let d = deploy(&db, pg_bus(&db, Mode::Live));
    let n1 = d.register(1, "One", KIMCHI, false).expect("world one");
    let n2 = d.register(2, "Two", RADIUM, false).expect("world two");
    identities(&db, &["Alice", "Bob"]);
    let mut one = ClanWorld::new(&n1);
    let mut two = ClanWorld::new(&n2);
    let logged = logged_to(&mut one);
    let mine = one.submit(create("Greens", "GRN", "Alice"));
    one.submit(join(mine, "Bob"));
    live(&mut [&mut one, &mut two], &|w| state(w[1]).contains("Bob:"), Some("Bob in, on world two"));

    one.submit(chat(1, "Alice", &"x".repeat(70_000)));
    one.submit(leave(1, "Bob"));
    live(&mut [&mut one, &mut two], &|w| !state(w[1]).contains("Bob:"), Some("Bob out, on world two"));
    two.submit(join(1, "Bob"));
    let record = || describe(&clan_store::load(&db).expect("the clans load"));
    live(
        &mut [&mut one, &mut two],
        &|w| record().contains("Bob:") && state(w[1]) == record(),
        Some("Bob back in, on world two"),
    );
    live(&mut [&mut one, &mut two], &|_| false, None);

    let logged = logged.lock().expect("the lines").clone();
    assert!(logged.iter().any(|l| l.contains("given up")), "{logged:?}");
    assert_eq!(record(), state(&one), "world one shows the record");
    n1.close();
    n2.close();
}
