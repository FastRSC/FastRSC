//! The store against the Java server's own (`fastrsc.backbone`), on one Postgres the test starts:
//!
//! - the schema the Rust migrator leaves is the one the Java migrator leaves: every catalog row the schema's
//!   definitions read back as, and `schema_migrations`' rows, equal;
//! - the Java store runs a script of its calls on a scratch database (tests/parity/StoreParity.java), the Rust
//!   store reads that database's characters as Java read them, runs the same script on a scratch database of its
//!   own with the same answers, leaves every table's rows the same text, and the Java store reads the characters
//!   the Rust store saved as its own;
//! - the two runs sent the database the same statements with the same parameters, in the same order, on
//!   connections of the same names;
//! - a saved character's digest (record/replay §10.6, SAVED) is the Java server's, through the store both ways, on a
//!   world with the equipment tab and one without: of the characters the Java store saved, as the Rust server loads
//!   them, and of the characters the Rust server saved (`Logins::to_row`, the store's `save_all`), as the Java server
//!   loads them; each character's every category, and the text `GameServer.saved` answers.

mod common;
#[path = "../../world/tests/common/mod.rs"]
mod inputs;

use common::Postgres;
use fastrsc_backbone::database::{self, Config, Database};
use fastrsc_backbone::deployment::{Deployment, Node};
use fastrsc_backbone::hosted_desired::{self, Sweeper, Wanted};
use fastrsc_backbone::rows;
use fastrsc_backbone::social::PgClanTables;
use fastrsc_backbone::sql::{Conn, P, get};
use fastrsc_backbone::store::pg_character_store::{read_character, realm_id};
use fastrsc_backbone::store::{CacheKeys, PgCharacterStore, RealmDefaults};
use fastrsc_prelogin::usernames::username_to_hash;
use fastrsc_server::digest::digest::{
    CATEGORIES, NAMES, PLAYERS_BANK, PLAYERS_INV, PLAYERS_POS, PLAYERS_STATS, PLAYERS_VITALS, PLAYERS_WORN,
};
use fastrsc_server::game_server::{GameServer, Host};
use fastrsc_server::login::skill_table::SkillTable;
use fastrsc_server::market::auction_store::{self as market, AuctionStore};
use fastrsc_server::model::game_world::NoLog;
use fastrsc_server::model::player::player_cache::CacheValue;
use fastrsc_server::net::packet_filter::MemoryLists;
use fastrsc_server::persist::character_store::{
    AccountChange, AccountState, ChangeOutcome, Changed, CharacterStore, Command, ContactDetails, Flag, FlagChange,
    FlagMode, Recovery, Rename, Renaming, SecurityChange, ToSave,
};
use fastrsc_server::persist::clan_tables::{ClanRow, ClanTables, MemberRow};
use fastrsc_server::persist::dump::{dump, parse, unescape};
use fastrsc_server::persist::game_log_row::{GameLogRow, Table, Value};
use fastrsc_server::persist::hosted_memory::{self, Kept, Loaded, User};
use fastrsc_server::persist::login_history as history;
use fastrsc_server::persist::{CharacterRow, Completion, Handover, NewCharacter, RowRef, StaffEditDone, StoreError};
use fastrsc_server::tick::WallClock;
use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

const LEVELS: [i32; 18] = [1, 1, 1, 10, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1];
const XP: [i32; 18] = [0, 0, 0, 4616, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0];

fn config(pg: &Postgres, database: &str, name: &str) -> Config {
    Config::of(&pg.host(), database, "postgres", None, name).with_pool(4)
}

fn text(s: &str) -> String {
    unescape(s).expect("an escaped string").expect("not null")
}

fn escape(s: &str) -> String {
    fastrsc_server::persist::dump::escape(Some(s))
}

fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}

fn unhex(s: &str) -> Vec<u8> {
    (0..s.len() / 2).map(|i| u8::from_str_radix(&s[2 * i..2 * i + 2], 16).expect("hex")).collect()
}

/// A kept store as the script writes it: `base.log` in hex, then what it takes, `-` for none.
fn kept(s: &str) -> Option<Kept> {
    (s != "-").then(|| {
        let f: Vec<&str> = s.split('.').collect();
        let [base, log, kept] = f[..] else { panic!("a base, a log and what it takes: {s}") };
        Kept { base: unhex(base), log: unhex(log), kept: kept.parse().expect("what it takes") }
    })
}

/// A user's memory as the script writes it: `version.bytes`, then what it takes, `-` for none.
fn memory(s: &str) -> Option<User> {
    (s != "-").then(|| {
        let f: Vec<&str> = s.split('.').collect();
        let [version, bytes, kept] = f[..] else { panic!("a version, bytes and what it takes: {s}") };
        User { version: version.parse().expect("a version"), bytes: unhex(bytes), kept: kept.parse().expect("kept") }
    })
}

fn shown_kept(k: &Kept) -> String {
    format!("{}.{}.{}", hex(&k.base), hex(&k.log), k.kept)
}

fn shown_loaded(l: &Loaded) -> String {
    let u = &l.user;
    format!("{} {} {} {}.{}.{}", l.user_id, shown_kept(&l.bot), shown_kept(&l.world), u.version, hex(&u.bytes), u.kept)
}

/// The hub as a test holds it: the worlds it serves, and what each was last handed, none for none.
struct Hub {
    worlds: Vec<i32>,
    wanted: std::sync::Mutex<BTreeMap<i32, Vec<Wanted>>>,
}

impl hosted_desired::Hub for Hub {
    fn world_numbers(&self) -> Vec<i32> {
        self.worlds.clone()
    }

    fn want(&self, world: i32, bots: &[Wanted]) {
        let mut wanted = self.wanted.lock().expect("the hub");
        if bots.is_empty() {
            wanted.remove(&world);
        } else {
            wanted.insert(world, bots.to_vec());
        }
    }

    fn statuses(&self, _to: Arc<dyn Fn(hosted_desired::Status) + Send + Sync>) {}

    /// No engine's link is open, as on the Java side's links, which none opens.
    fn served(&self, _world: i32) -> bool {
        false
    }
}

/// The realm's reader as the script runs it: its reads one at a time, its tokens the Java reader's.
struct Desired {
    hub: Arc<Hub>,
    sweeper: Sweeper,
    tokens: Arc<std::sync::Mutex<std::collections::VecDeque<String>>>,
    generations: hosted_desired::Generations,
}

// ---- the schema ----

/// What the schema's definitions read back as, a line each, by kind.
const CATALOG: [(&str, &str); 11] = [
    (
        "column",
        "SELECT concat_ws(' | ', table_name, ordinal_position, column_name, data_type, udt_name, is_nullable, coalesce(column_default, '-'), is_identity, coalesce(identity_generation, '-'), coalesce(is_generated, '-'), coalesce(generation_expression, '-')) FROM information_schema.columns WHERE table_schema = 'public' ORDER BY table_name COLLATE \"C\", ordinal_position",
    ),
    (
        "constraint",
        "SELECT concat_ws(' | ', conrelid::regclass, conname, contype, pg_get_constraintdef(oid)) FROM pg_constraint WHERE connamespace = 'public'::regnamespace",
    ),
    ("index", "SELECT concat_ws(' | ', tablename, indexname, indexdef) FROM pg_indexes WHERE schemaname = 'public'"),
    (
        "function",
        "SELECT concat_ws(' | ', p.oid::regprocedure, pg_get_functiondef(p.oid)) FROM pg_proc p WHERE p.pronamespace = 'public'::regnamespace AND p.prokind IN ('f', 'p')",
    ),
    (
        "trigger",
        "SELECT concat_ws(' | ', tgrelid::regclass, tgname, pg_get_triggerdef(oid)) FROM pg_trigger WHERE NOT tgisinternal",
    ),
    ("view", "SELECT concat_ws(' | ', viewname, definition) FROM pg_views WHERE schemaname = 'public'"),
    (
        "sequence",
        "SELECT concat_ws(' | ', sequencename, data_type, start_value, min_value, max_value, increment_by, cycle, cache_size, coalesce(last_value::text, '-')) FROM pg_sequences WHERE schemaname = 'public'",
    ),
    (
        "relation",
        "SELECT concat_ws(' | ', c.relname, c.relkind, c.relispartition, c.relpersistence, coalesce(pg_get_expr(c.relpartbound, c.oid), '-'), CASE WHEN c.relkind = 'p' THEN pg_get_partkeydef(c.oid) ELSE '-' END, coalesce(array_to_string(c.reloptions, ','), '-')) FROM pg_class c WHERE c.relnamespace = 'public'::regnamespace",
    ),
    (
        "type",
        "SELECT concat_ws(' | ', t.typname, t.typtype, coalesce((SELECT string_agg(e.enumlabel, ',' ORDER BY e.enumsortorder) FROM pg_enum e WHERE e.enumtypid = t.oid), '-')) FROM pg_type t WHERE t.typnamespace = 'public'::regnamespace AND t.typtype IN ('e', 'd', 'r')",
    ),
    ("extension", "SELECT concat_ws(' | ', extname, extversion) FROM pg_extension"),
    ("migration", "SELECT concat_ws(' | ', name, checksum) FROM schema_migrations"),
];

fn catalog(db: &Database) -> Vec<String> {
    db.tx(|c| {
        let mut out = Vec::new();
        for (kind, query) in CATALOG {
            let mut lines = Vec::new();
            for row in c.query(query, &[])? {
                lines.push(format!("{kind} | {}", get::string(&row, 1)?));
            }
            if kind != "column" {
                lines.sort();
            }
            out.extend(lines);
        }
        Ok(out)
    })
    .expect("the catalog reads")
}

/// The first line that differs between `java` and `rust`, as text for a failure.
fn first_difference(what: &str, java: &[String], rust: &[String]) -> Option<String> {
    for i in 0..java.len().max(rust.len()) {
        let (j, r) = (java.get(i), rust.get(i));
        if j != r {
            return Some(format!(
                "{what}: line {} of {} (java) and {} (rust) differs:\n  java: {}\n  rust: {}",
                i + 1,
                java.len(),
                rust.len(),
                j.map_or("<end>", |s| s.as_str()),
                r.map_or("<end>", |s| s.as_str())
            ));
        }
    }
    None
}

fn rows_of(db: &Database, without: &[(&str, &str)]) -> Vec<String> {
    let mut out = Vec::new();
    for table in rows::tables_text(db, without).expect("the rows read") {
        out.push(format!("{} ({})", table.name, table.columns.join(",")));
        out.extend(table.lines.into_iter().map(|l| format!("{}\t{l}", table.name)));
    }
    out
}

// ---- the script ----

struct World {
    db: Database,
    node: Node,
    store: PgCharacterStore,
    clans: PgClanTables,
    claimed: HashMap<String, RowRef>,
    lazy: Vec<Completion<()>>,
    dir: PathBuf,
    desired: Option<Desired>,
    /// How many `securitychange` ops have run.
    security_changes_made: usize,
}

fn defaults() -> RealmDefaults {
    RealmDefaults { x: 216, y: 744, level: LEVELS.to_vec(), xp: XP.to_vec() }
}

/// A flag change as the script writes it: `key=value:MODE:expected`.
fn flag_change(f: &str) -> FlagChange {
    let value = |v: &str| match v {
        "null" => CacheValue::Null,
        "true" => CacheValue::Bool(true),
        "false" => CacheValue::Bool(false),
        n => CacheValue::Long(n.parse().expect("a flag's value")),
    };
    let (key, rest) = f.split_once('=').expect("a flag");
    let f: Vec<&str> = rest.split(':').collect();
    FlagChange {
        flag: match key {
            "mute_expires" => Flag::MuteExpires,
            "global_mute" => Flag::GlobalMute,
            "shadow_mute" => Flag::ShadowMute,
            "map_hidden" => Flag::MapHidden,
            other => panic!("no flag {other}"),
        },
        value: value(f[0]),
        mode: match f[1] {
            "SET" => FlagMode::Set,
            "UPDATE" => FlagMode::Update,
            "SET_IF" => FlagMode::SetIf,
            other => panic!("no mode {other}"),
        },
        expected: value(f[2]),
    }
}

/// An account change's outcome as the script writes it: what became of it, the state before and after it, the world
/// that held its session and the character it held.
fn outcome(o: &ChangeOutcome) -> String {
    let state = |s: &Option<AccountState>| {
        let text = |v: Option<String>| v.unwrap_or_else(|| "null".to_string());
        s.as_ref().map_or("-".to_string(), |s| {
            format!(
                "{},{},{},{},{},{},{},{},{},{}",
                s.id,
                s.username,
                s.former_name,
                s.rank,
                s.version,
                s.banned,
                text(s.flags.mute_expires.map(|v| v.to_string())),
                text(s.flags.global_mute.map(|v| v.to_string())),
                text(s.flags.shadow_mute.map(|v| v.to_string())),
                s.flags.map_hidden
            )
        })
    };
    let changed = match o.changed {
        Changed::Made => "MADE",
        Changed::Refused => "REFUSED",
        Changed::NotHeld => "NOT_HELD",
        Changed::NoAccount => "NO_ACCOUNT",
    };
    format!("{changed} {} {} {} {}", state(&o.before), state(&o.state), o.held_by, o.held_character)
}

fn error(e: &StoreError) -> String {
    format!("error {}", e.exception())
}

/// The five recovery questions and answers the security ops keep, the answers as hashes.
const SECURITY_QUESTIONS: [&str; 5] = ["first pet", "mother's \u{e9} name", "town", "school", "car"];
const SECURITY_ANSWERS: [&str; 5] = ["$2a$10$a", "$2a$10$b", "$2a$10$c", "$2a$10$d", "$2a$10$e"];

fn shown_recovery(r: &Recovery) -> String {
    let opt = |s: &Option<String>| fastrsc_server::persist::dump::escape(s.as_deref());
    format!(
        "{} {} {} {} {} {}",
        r.questions.iter().map(|q| escape(q)).collect::<Vec<_>>().join(","),
        r.answers.iter().map(|a| escape(a)).collect::<Vec<_>>().join(","),
        r.date_set,
        escape(&r.ip_set),
        opt(&r.previous),
        opt(&r.earlier)
    )
}

fn shown_contact(d: &ContactDetails) -> String {
    format!(
        "{} {} {} {} {} {}",
        escape(&d.full_name),
        escape(&d.zip_code),
        escape(&d.country),
        escape(&d.email),
        d.date_modified,
        escape(&d.ip)
    )
}

fn answered(done: Result<(), StoreError>) -> String {
    match done {
        Ok(()) => "ok".to_string(),
        Err(e) => error(&e),
    }
}

/// A clan's row as the script writes it.
fn shown_clan(r: &ClanRow) -> String {
    let members: Vec<String> =
        r.members.iter().map(|m| format!("{}:{}:{}:{}", escape(&m.username), m.rank, m.kills, m.deaths)).collect();
    format!(
        "{} {} {} {} {} {} {} {} {}",
        r.id,
        escape(&r.name),
        escape(&r.tag),
        fastrsc_server::persist::dump::escape(r.leader.as_deref()),
        r.kick_setting,
        r.invite_setting,
        r.allow_search_join,
        r.clan_points,
        if members.is_empty() { "-".to_string() } else { members.join(";") }
    )
}

/// The auction house's rows as the script writes them.
fn shown(a: &market::Answer) -> String {
    let mut out = "a=".to_string();
    for x in &a.auctions {
        out.push_str(&format!(
            "{}/{}/{}/{}/{}/{}/{}/{}/{}/{}/{}/{},",
            x.id,
            x.item_id,
            x.amount,
            x.amount_left,
            x.price,
            x.seller,
            escape(&x.seller_name),
            escape(&x.buyers),
            x.sold_out,
            x.cancelled,
            x.time,
            x.version
        ));
    }
    out.push_str(" c=");
    for x in &a.claims {
        out.push_str(&format!(
            "{}/{}/{}/{}/{}/{}/{}/{}/{},",
            x.id,
            x.player_id,
            x.item_id,
            x.amount,
            x.time,
            x.claim_time,
            x.claimed,
            escape(&x.explanation),
            x.version
        ));
    }
    out
}

/// What a call answered: a row, with what else the line says, or the line.
enum Answer {
    Row(String, String),
    Line(String),
}

impl World {
    fn open(pg: &Postgres, dir: &Path) -> World {
        let scratch =
            database::scratch(&config(pg, "postgres", "fastrsc parity"), "rparity").expect("a scratch database");
        let db = Database::open_with(scratch, &fastrsc_backbone::migrations::all(), &mut |_| {})
            .expect("the database opens");
        let deployment = Deployment::new(
            db.clone(),
            Arc::new(fastrsc_backbone::bus::no_bus::NoBus::new(fastrsc_backbone::bus::Mode::Stepped)),
            Duration::from_secs(86_400),
            Duration::from_secs(86_400),
        );
        deployment.define_realm("world").expect("the realm");
        let node = deployment.register(1, "parity", "world", true).expect("the world registers");
        node.set_log(Arc::new(|_| {}));
        let store = PgCharacterStore::new(node.clone(), Some(defaults()), 1).expect("the store opens");
        let clans = PgClanTables::new(db.clone(), "parity");
        World {
            db,
            node,
            store,
            clans,
            claimed: HashMap::new(),
            lazy: Vec::new(),
            dir: dir.to_path_buf(),
            desired: None,
            security_changes_made: 0,
        }
    }

    fn row(&self, file: &str) -> CharacterRow {
        parse(&std::fs::read_to_string(self.dir.join(file)).expect("a row's dump")).expect("a row's dump parses")
    }

    fn id(&self, name: &str) -> i64 {
        self.claimed.get(name).map_or(0, |r| r.id)
    }

    /// A `save` line of the script: the row's file, whether it releases, whether it is the interval's, its group,
    /// its joint and the hand-overs it carries.
    fn to_save(&self, save: &str) -> ToSave {
        let s: Vec<&str> = save.split(' ').collect();
        assert_eq!(s[0], "save");
        let handovers = if s[6] == "-" {
            Vec::new()
        } else {
            s[6].split(';')
                .map(|h| {
                    let f: Vec<&str> = h.split(':').collect();
                    Handover {
                        pass: f[0].parse().expect("pass"),
                        pair: f[1].parse().expect("pair"),
                        giver: f[2].parse().expect("giver"),
                        taker: f[3].parse().expect("taker"),
                        item: f[4].parse().expect("item"),
                        noted: f[5] == "true",
                        amount: f[6].parse().expect("amount"),
                        cause: text(f[7]),
                        time_ms: f[8].parse().expect("time"),
                    }
                })
                .collect()
        };
        ToSave {
            row: Arc::new(self.row(s[1])),
            release: s[2] == "true",
            periodic: s[3] == "true",
            group: s[4].parse().expect("group"),
            handovers,
            joint: s[5].parse().expect("joint"),
            staff_edits: s[7..].iter().find(|t| !t.starts_with("hosted=")).map_or(Vec::new(), |edits| {
                edits
                    .split('^')
                    .map(|e| {
                        let f: Vec<&str> = e.split('|').collect();
                        StaffEditDone {
                            request_id: f[0].to_string(),
                            attempt: f[1].parse().expect("attempt"),
                            before: text(f[2]),
                            after: text(f[3]),
                            line: text(f[4]),
                        }
                    })
                    .collect()
            }),
            hosted: s[7..].iter().find_map(|t| t.strip_prefix("hosted=")).map(|h| {
                let f: Vec<&str> = h.split('|').collect();
                hosted_memory::Saved {
                    user_id: f[0].parse().expect("a user"),
                    world: f[1].parse().expect("a world"),
                    bot: kept(f[2]),
                    world_memory: kept(f[3]),
                    user: memory(f[4]),
                    taken: 0,
                }
            }),
        }
    }

    fn run(&mut self, op: &str, saves: &[String]) -> Answer {
        let p: Vec<&str> = op.split(' ').collect();
        let line = |s: String| Answer::Line(s);
        match p[0] {
            "create" => {
                let n = NewCharacter {
                    username: text(p[1]),
                    password: text(p[2]),
                    creation_ip: text(p[3]),
                    last_ip: text(p[3]),
                    group_id: 0,
                    x: 216,
                    y: 744,
                    created_at: p[4].parse().expect("a time"),
                    last_login: 0,
                    level: LEVELS.to_vec(),
                    xp: XP.to_vec(),
                };
                match self.store.create(n).join() {
                    Ok(row) => Answer::Row(dump(&row), String::new()),
                    Err(e) => line(error(&e)),
                }
            }
            "load" => match self.store.load(&text(p[1])).join() {
                Ok(Some(row)) => Answer::Row(dump(&row), String::new()),
                Ok(None) => line("none".to_string()),
                Err(e) => line(error(&e)),
            },
            "login" => {
                let name = text(p[1]);
                let token: Option<Vec<u8>> = (p[3] != "-").then(|| {
                    (0..p[3].len() / 2).map(|i| u8::from_str_radix(&p[3][2 * i..2 * i + 2], 16).expect("hex")).collect()
                });
                let read = match self.store.load_for_login(&name, token.as_deref()).join() {
                    Ok(Some(read)) => read,
                    Ok(None) => return line("none".to_string()),
                    Err(e) => return line(error(&e)),
                };
                let data = format!(
                    " {} {} {} {}",
                    escape(&read.data.password),
                    escape(&read.data.salt),
                    read.data.banned,
                    read.token
                );
                match self.store.claim(&read.row, p[2] == "true").join() {
                    Ok(Some(row)) => {
                        self.claimed.insert(name, row.clone());
                        Answer::Row(dump(&row), data)
                    }
                    Ok(None) => line(format!("refused{data}")),
                    Err(e) => line(error(&e)),
                }
            }
            "auction" => {
                let n = |i: usize| p[i].parse::<i64>().expect("a number");
                let int = |i: usize| p[i].parse::<i32>().expect("a number");
                let ints = |i: usize| -> Vec<i32> {
                    p[i].split(',').filter(|v| !v.is_empty()).map(|v| v.parse().expect("a number")).collect()
                };
                let op = match p[2] {
                    "buy" => market::Op::Buy {
                        key: n(3),
                        auction: int(4),
                        buyer: int(5),
                        buyer_name: text(p[6]),
                        amount: int(7),
                        price: int(8),
                        now_sec: n(9),
                        item_name: text(p[10]),
                    },
                    "sell" => market::Op::Sell {
                        key: n(3),
                        item_id: int(4),
                        amount: int(5),
                        price: int(6),
                        seller: int(7),
                        seller_name: text(p[8]),
                        time: n(9),
                    },
                    "cancel" => market::Op::Cancel { key: n(3), auction: int(4), amount_left: int(5) },
                    "collect" => market::Op::Collect { key: n(3), player: int(4), claims: ints(5), claim_time: n(6) },
                    "remove" => market::Op::Remove {
                        key: n(3),
                        auction: int(4),
                        explanation: text(p[5]),
                        now_sec: n(6),
                        version: int(7),
                        staff_request: (p[8] != "-").then(|| p[8].to_string()),
                    },
                    "return" => market::Op::Return {
                        key: n(3),
                        player: int(4),
                        item_ids: ints(5),
                        amounts: ints(6),
                        now_sec: n(7),
                        explanation: text(p[8]),
                    },
                    other => panic!("an auction house operation this test does not run: {other}"),
                };
                let rows = saves.iter().map(|save| self.to_save(save)).collect();
                let submitted = match self.store.auction(op, rows) {
                    Ok(submitted) => submitted,
                    Err(e) => return line(error(&e)),
                };
                let mut out = match submitted.answer.join() {
                    Ok(Ok(a)) => format!("ok {}", shown(&a)),
                    Ok(Err(market::Failed::Refused { why, rows })) => {
                        format!("refused {} {}", why.name(), shown(&rows))
                    }
                    Ok(Err(market::Failed::Store(e))) | Err(e) => error(&e),
                };
                for row in submitted.rows {
                    out.push_str(&format!(" | {}", answered(row.join())));
                }
                line(out)
            }
            "landed" => line(
                match self.store.auction_landed(p[2].parse().expect("an id"), p[3].parse().expect("a key")).join() {
                    Ok(landed) => landed.to_string(),
                    Err(e) => error(&e),
                },
            ),
            "auctions" => {
                let t = self.store.load_auctions().join().expect("the tables");
                line(shown(&market::Answer { auctions: t.auctions, claims: t.claims }))
            }
            "clans" => {
                let loaded = self.clans.load_clans().join().expect("the clans");
                let mut all = format!("next {}", loaded.next_id);
                for r in &loaded.clans {
                    all.push_str(&format!(" | {}", shown_clan(r)));
                }
                line(all)
            }
            "clancreate" | "clansave" => {
                let int = |i: usize| p[i].parse::<i32>().expect("a number");
                let members = if p[9] == "-" {
                    Vec::new()
                } else {
                    p[9].split(';')
                        .map(|m| {
                            let f: Vec<&str> = m.split(':').collect();
                            let n = |i: usize| f[i].parse::<i32>().expect("a number");
                            MemberRow { username: text(f[0]), rank: n(1), kills: n(2), deaths: n(3) }
                        })
                        .collect()
                };
                let row = ClanRow {
                    id: int(1),
                    name: text(p[2]),
                    tag: text(p[3]),
                    leader: unescape(p[4]).expect("an escaped string"),
                    kick_setting: int(5),
                    invite_setting: int(6),
                    allow_search_join: int(7),
                    clan_points: int(8),
                    members,
                };
                let asked = if p[0] == "clancreate" { self.clans.create_clan(row) } else { self.clans.save_clan(row) };
                line(answered(asked.join()))
            }
            "clandelete" => line(answered(self.clans.delete_clan(p[1].parse().expect("an id")).join())),
            "clanrank" => line(answered(self.clans.update_rank(p[1], p[2].parse().expect("a rank")).join())),
            "recovery" => line(match self.store.recovery(&text(p[1]), p[2] == "true").join() {
                Ok(r) => r.as_ref().map_or("none".to_string(), shown_recovery),
                Err(e) => error(&e),
            }),
            "contact" => line(match self.store.contact_details(&text(p[1])).join() {
                Ok(d) => d.as_ref().map_or("none".to_string(), shown_contact),
                Err(e) => error(&e),
            }),
            "forrecovery" => line(match self.store.for_recovery(&text(p[1])).join() {
                Ok(None) => "none".to_string(),
                Ok(Some(f)) => format!(
                    "{} {} {} {} {}",
                    escape(&f.data.password),
                    escape(&f.data.salt),
                    f.data.banned,
                    f.online,
                    f.recovery.as_ref().map_or("none".to_string(), shown_recovery)
                ),
                Err(e) => error(&e),
            }),
            "securitychanges" => line(match self.store.security_changes(&text(p[1])).join() {
                Ok(c) => c
                    .iter()
                    .map(|c| format!("{} {} {} {}", escape(&c.event), c.time_sec, escape(&c.ip), escape(&c.message)))
                    .collect::<Vec<_>>()
                    .join(";"),
                Err(e) => error(&e),
            }),
            "putcontact" => {
                let d = if p[2] == "true" {
                    ContactDetails {
                        full_name: "Erin E".into(),
                        zip_code: "1234 AB".into(),
                        country: "NL".into(),
                        email: "erin@example.org".into(),
                        date_modified: 1_700_100_000,
                        ip: "10.0.0.2".into(),
                    }
                } else {
                    ContactDetails {
                        full_name: "Erin F".into(),
                        zip_code: String::new(),
                        country: "BE".into(),
                        email: String::new(),
                        date_modified: 1_700_100_500,
                        ip: "10.0.0.3".into(),
                    }
                };
                line(answered(self.store.put_contact_details(p[1], d, p[2] == "true").join()))
            }
            "addrecovery" => {
                let r = Recovery {
                    questions: SECURITY_QUESTIONS.iter().map(|q| q.to_string()).collect(),
                    answers: SECURITY_ANSWERS.iter().map(|a| a.to_string()).collect(),
                    date_set: p[3].parse().expect("a time"),
                    ip_set: p[4].to_string(),
                    previous: None,
                    earlier: None,
                };
                line(answered(self.store.add_recovery(p[1], r, p[2] == "true").join()))
            }
            "cancelrecovery" => line(answered(self.store.cancel_recovery_change(p[1]).join())),
            "securitychange" => {
                // The script's two in order: the contact details', then the recovery questions'.
                self.security_changes_made += 1;
                let c = if self.security_changes_made == 1 {
                    SecurityChange {
                        event: SecurityChange::CONTACT.into(),
                        time_sec: 1_700_100_300,
                        ip: "10.0.0.2".into(),
                        message: String::new(),
                    }
                } else {
                    SecurityChange {
                        event: SecurityChange::RECOVERY.into(),
                        time_sec: 1_700_100_301,
                        ip: "10.0.0.2".into(),
                        message: "Added questions/answers {erin}".into(),
                    }
                };
                line(answered(self.store.add_security_change(p[1], c).join()))
            }
            "recoveryattempt" => {
                let (time, ip) = if p[1] == "erin" { (1_700_100_400, "10.0.0.5") } else { (1, "x") };
                line(answered(self.store.add_recovery_attempt(p[1], time, ip).join()))
            }
            "changepassword" => {
                let (hash, previous) = match (p[1], p[2]) {
                    ("erin", "previous") => ("$2a$10$newhash", Some("$2a$10$oldhash")),
                    ("erin", _) => ("$2a$10$newer", None),
                    _ => ("h", None),
                };
                line(answered(self.store.change_password(p[1], hash, previous).join()))
            }
            "staffrefused" => line(answered(self.store.staff_refused(p[1], &text(p[2])).join())),
            "notmade" => {
                let said = (p[3] != "-").then(|| text(p[3]));
                let attempt = p[2].parse().expect("an attempt");
                line(answered(self.store.staff_edit_not_made(p[1], attempt, said.as_deref()).join()))
            }
            "saveall" => {
                let asked = saves.iter().map(|save| self.to_save(save)).collect();
                let answered = match self.store.save_all(asked) {
                    Ok(answered) => answered,
                    Err(e) => return line(error(&e)),
                };
                let mut out = Vec::new();
                for (save, durable) in answered.saves.into_iter().zip(answered.durable) {
                    let done = match save.join() {
                        Ok(()) => "ok".to_string(),
                        Err(e) => error(&e),
                    };
                    let lasting = if done == "ok" && !durable.is_done() {
                        self.lazy.push(durable);
                        "lazy".to_string()
                    } else {
                        match durable.join() {
                            Ok(()) => "ok".to_string(),
                            Err(e) => error(&e),
                        }
                    };
                    out.push(format!("{done} / {lasting}"));
                }
                line(out.join(" | "))
            }
            "durables" => {
                let known: Vec<String> = std::mem::take(&mut self.lazy)
                    .into_iter()
                    .map(|d| if d.is_done() { answered(d.join()) } else { "pending".to_string() })
                    .collect();
                line(known.join(" "))
            }
            "stamp" => {
                line(answered(self.store.stamp_login(self.id(p[1]), p[2].parse().expect("a time"), &text(p[3])).join()))
            }
            "maxskill" => line(answered(
                self.store
                    .save_max_skill(self.id(p[1]), p[2].parse().expect("a skill"), p[3].parse().expect("a level"))
                    .join(),
            )),
            "cache" => line(answered(self.store.save_cache(self.id(p[1]), self.row(p[2]).cache).join())),
            "account" => {
                let change = AccountChange {
                    username: p[1].to_string(),
                    rank: (p[2] != "-").then(|| p[2].parse().expect("a rank")),
                    banned: None,
                    flags: p[3..].iter().map(|f| flag_change(f)).collect(),
                    kick: false,
                    issuer: None,
                    action: "in play".to_string(),
                    password_of: None,
                    command: None,
                };
                line(match self.store.change_account(change, None).join() {
                    Ok(o) => outcome(&o),
                    Err(e) => error(&e),
                })
            }
            "command" => {
                let opt = |v: &str| (v != "-").then(|| text(v));
                let command = (p[8] != "-").then(|| {
                    let c: Vec<&str> = p[8].splitn(3, ':').collect();
                    Command {
                        issuer_group: (c[0] != "-").then(|| c[0].parse().expect("a group")),
                        held_only: c[1] == "true",
                        lines: if c[2].is_empty() { Vec::new() } else { c[2].split('|').map(text).collect() },
                    }
                });
                let change = AccountChange {
                    username: text(p[1]),
                    rank: (p[2] != "-").then(|| p[2].parse().expect("a rank")),
                    banned: (p[3] != "-").then(|| p[3].parse().expect("an end")),
                    flags: p[9..].iter().map(|f| flag_change(f)).collect(),
                    kick: p[4] == "true",
                    issuer: opt(p[5]),
                    action: text(p[6]),
                    password_of: opt(p[7]),
                    command,
                };
                line(match self.store.change_account(change, None).join() {
                    Ok(o) => outcome(&o),
                    Err(e) => error(&e),
                })
            }
            "rename" => {
                let r = Rename {
                    character_id: p[1].parse().expect("an id"),
                    old_name: text(p[2]),
                    new_name: text(p[3]),
                    former_name: text(p[4]),
                    former_hash: p[5].parse().expect("a hash"),
                    change_type: p[6].parse().expect("a type"),
                    time_sec: 1_700_600_000,
                    who_changed: "alice".to_string(),
                    reason: "a reason".to_string(),
                };
                let how = Renaming {
                    park: p[7] == "true",
                    logout_epoch: p[8].parse().expect("an epoch"),
                    issuer: text(p[9]),
                    lines: if p[10] == "-" { Vec::new() } else { p[10].split('|').map(text).collect() },
                };
                line(match self.store.rename(r, how, None).join() {
                    Ok(o) => o.name().to_string(),
                    Err(e) => error(&e),
                })
            }
            "tellother" => {
                let lines = if p[2] == "-" { Vec::new() } else { p[2].split('|').map(text).collect() };
                line(answered(self.store.tell_other_characters(&text(p[1]), lines).join()))
            }
            "move" => line(answered(
                self.store
                    .move_character(
                        &text(p[1]),
                        p[2].parse().expect("an id"),
                        p[3].parse().expect("x"),
                        p[4].parse().expect("y"),
                    )
                    .join(),
            )),
            // A stored item gone or cut only while its slot holds it as loaded,
            // a deliberate deviation (design §2, U177).
            "removeitem" | "setamount" => {
                let slot = fastrsc_server::persist::character_row::Slot {
                    slot: p[4].parse().expect("a slot"),
                    id: p[5].parse().expect("an item"),
                    amount: p[6].parse().expect("an amount"),
                    noted: p[7] == "true",
                    wielded: p[8] == "true",
                };
                let (name, id, container) =
                    (text(p[1]), p[2].parse().expect("an id"), p[3].parse().expect("a container"));
                line(answered(
                    if p[0] == "removeitem" {
                        self.store.remove_item(&name, id, container, slot)
                    } else {
                        self.store.set_item_amount(&name, id, container, slot, p[9].parse().expect("an amount"))
                    }
                    .join(),
                ))
            }
            "release" => line(answered(self.store.release(self.id(p[1])).join())),
            "userof" => {
                let name = text(p[1]);
                let found = self
                    .db
                    .tx(|c| Ok(c.query("SELECT user_id FROM accounts WHERE username = ?", &[P::str(&name)])?))
                    .expect("the user reads");
                line(get::long(&found[0], 1).expect("a user").to_string())
            }
            "hostedmemory" => line(
                match self.store.hosted_memory(p[1].parse().expect("an id"), p[2].parse().expect("a world")).join() {
                    Ok(Some(l)) => shown_loaded(&l),
                    Ok(None) => "none".to_string(),
                    Err(e) => error(&e),
                },
            ),
            "hostedrows" => line(
                match self
                    .store
                    .hosted_memory_rows(
                        p[1].parse().expect("a user"),
                        p[2].parse().expect("a character"),
                        &text(p[3]),
                        p[4].parse().expect("a world"),
                    )
                    .join()
                {
                    Ok(l) => shown_loaded(&l),
                    Err(e) => error(&e),
                },
            ),
            "hostedreplace" => {
                let was = Loaded {
                    user_id: p[5].parse().expect("a user"),
                    bot: kept(p[6]).expect("a store"),
                    world: kept(p[7]).expect("a store"),
                    user: memory(p[8]).expect("a user's"),
                };
                line(
                    match self
                        .store
                        .hosted_memory_replace(
                            p[1].parse().expect("a user"),
                            p[2].parse().expect("a character"),
                            &text(p[3]),
                            p[4].parse().expect("a world"),
                            was,
                            kept(p[9]).expect("a store"),
                            memory(p[10]).expect("a user's"),
                        )
                        .join()
                    {
                        Ok(written) => written.to_string(),
                        Err(e) => error(&e),
                    },
                )
            }
            "keephosted" => line(
                match self
                    .store
                    .keep_hosted_token(&text(p[1]), p[2], p[3].parse().expect("ms"), p[4].parse().expect("ms"))
                    .join()
                {
                    Ok(kept) => kept.to_string(),
                    Err(e) => error(&e),
                },
            ),
            "keeplink" => line(
                match self
                    .store
                    .keep_link_token(&text(p[1]), p[2], p[3].parse().expect("ms"), p[4].parse().expect("ms"))
                    .join()
                {
                    Ok(kept) => kept.to_string(),
                    Err(e) => error(&e),
                },
            ),
            "hostedsweep" => {
                let realm = self.node.realm_id;
                let d = self.desired.get_or_insert_with(|| {
                    let hub = Arc::new(Hub { worlds: vec![1, 2, 17], wanted: std::sync::Mutex::new(BTreeMap::new()) });
                    let tokens: Arc<std::sync::Mutex<std::collections::VecDeque<String>>> = Arc::default();
                    let generations: hosted_desired::Generations = Arc::default();
                    let from = tokens.clone();
                    let mint: hosted_desired::Mint = Box::new(move || {
                        from.lock().expect("the tokens").pop_front().expect("a token the Java reader minted")
                    });
                    let sweeper = Sweeper::new(realm, hub.clone(), generations.clone(), mint);
                    Desired { hub, sweeper, tokens, generations }
                });
                if p[1] != "-" {
                    d.tokens.lock().expect("the tokens").extend(p[1].split(',').map(str::to_string));
                }
                hosted_desired::sweep_once(&self.db, &mut d.sweeper).expect("the read of the bots wanted");
                let mut out = Vec::new();
                for (world, bots) in d.hub.wanted.lock().expect("the hub").iter() {
                    for w in bots {
                        let mine: Vec<String> = w.mine.iter().map(i64::to_string).collect();
                        out.push(format!(
                            "{world}:{}/{}/{}/{}/{}/{}/{}/{}",
                            w.id,
                            escape(&w.user),
                            escape(&w.character),
                            w.token,
                            w.program,
                            escape(&w.ir),
                            if mine.is_empty() { "-".to_string() } else { mine.join(",") },
                            escape(&w.address)
                        ));
                    }
                }
                line(if out.is_empty() { "none".to_string() } else { out.join(" ") })
            }
            "hostedstatus" => {
                let n = |i: usize| p[i].parse::<i32>().expect("a number");
                let s = hosted_desired::Status {
                    world: n(1),
                    id: p[2].parse().expect("an id"),
                    state: n(3),
                    end: n(4),
                    code: n(5),
                    why: text(p[6]),
                    notes: unescape(p[7]).expect("an escaped string"),
                };
                let d = self.desired.as_ref().expect("a reader of the bots wanted");
                line(match hosted_desired::write_status(&self.db, &d.generations, &s, hosted_desired::IDLE_MS) {
                    Ok(written) => written.to_string(),
                    Err(e) => error(&e),
                })
            }
            "epoch" => line(self.store.epoch_of(username_to_hash(&text(p[1]))).to_string()),
            "gamelogs" => {
                let rows: Vec<GameLogRow> = saves
                    .iter()
                    .map(|l| {
                        let f: Vec<&str> = l.split(' ').collect();
                        let table = Table::VALUES.into_iter().find(|t| t.name() == f[0]).expect("a table");
                        let values = f[4..]
                            .iter()
                            .map(|v| match v.split_at(1) {
                                ("n", _) => Value::Null,
                                ("i", n) => Value::Int(n.parse().expect("an int")),
                                ("l", n) => Value::Long(n.parse().expect("a long")),
                                ("b", b) => Value::Bool(b == "true"),
                                ("s", s) => Value::Text(text(s)),
                                _ => panic!("a value of no type: {v}"),
                            })
                            .collect();
                        let n = |s: &str| s.parse::<i64>().expect("a number");
                        GameLogRow::of(table, n(f[1]), n(f[2]), n(f[3]), values).expect("the table's columns")
                    })
                    .collect();
                line(match self.store.game_logs().expect("the store keeps game logs").write(&rows) {
                    Ok(()) => "ok".to_string(),
                    Err(e) => format!("error {e}"),
                })
            }
            "sql" => {
                let statement = op.strip_prefix("sql ").expect("a statement");
                line(format!("updated {}", self.db.tx(|c| Ok(c.update(statement, &[])?)).expect("the statement runs")))
            }
            "beat" => {
                // The store's work after the beat runs as the heartbeat hands it on (StoreParity.java:1241-1246).
                self.node.heartbeat().expect("the beat reaches the database");
                // The beat queues its reading of the log on the save lane, whose statement would otherwise fall
                // anywhere among the script's next ones.
                self.store.lanes_drained();
                // The login lane has run what the beat queued once it answers this.
                self.store.token_kind(&[0; 32]).join().expect("the token's kind");
                line("ok".to_string())
            }
            "reopen" => {
                self.store.close();
                self.store = PgCharacterStore::new(self.node.clone(), Some(defaults()), 1).expect("the store opens");
                line("ok".to_string())
            }
            "close" => {
                self.store.close();
                line("ok".to_string())
            }
            "usernames" => {
                let names = self.store.usernames().join().expect("the usernames");
                line(names.iter().map(|n| escape(n)).collect::<Vec<_>>().join(","))
            }
            "accounts" => {
                let accounts = self.store.accounts().join().expect("the accounts");
                line(
                    accounts
                        .iter()
                        .map(|a| format!("{}/{}/{}", escape(&a.username), escape(&a.former_name), a.group_id))
                        .collect::<Vec<_>>()
                        .join(","),
                )
            }
            "registered" => line(
                self.store.registered_since(p[1], p[2].parse().expect("a time")).join().expect("the count").to_string(),
            ),
            "logindata" => {
                let d = self.store.login_data(&text(p[1])).join().expect("the login data").expect("an account");
                line(format!("{} {} {}", escape(&d.password), escape(&d.salt), d.banned))
            }
            "ban" => line(answered(self.store.ban(p[1], p[2].parse().expect("an end")).join())),
            "banall" => {
                let names = if p[1] == "-" { Vec::new() } else { p[1].split(',').map(text).collect() };
                line(answered(self.store.ban_all(names, p[2].parse().expect("an end"), Vec::new()).join()))
            }
            "insertmute" | "updatemute" => {
                let ids =
                    if p[1] == "-" { Vec::new() } else { p[1].split(',').map(|i| i.parse().expect("an id")).collect() };
                let flag = match p[2] {
                    "mute_expires" => Flag::MuteExpires,
                    "global_mute" => Flag::GlobalMute,
                    other => panic!("no mute {other}"),
                };
                let end = p[3].parse().expect("an end");
                // The username the mute is asked under is the log's alone.
                line(answered(if p[0] == "insertmute" {
                    self.store.insert_mute("", ids, flag, end).join()
                } else {
                    self.store.update_mute("", ids, flag, end).join()
                }))
            }
            "clearmutes" => line(answered(self.store.clear_mutes_by_login_ip(p[1]).join())),
            "playerips" => line(match self.store.player_ips(&text(p[1])).join() {
                Ok(None) => "-".to_string(),
                Ok(Some(i)) => format!("{} {}", escape(&i.login_ip), escape(&i.creation_ip)),
                Err(e) => error(&e),
            }),
            "linked" => {
                let ips = if p[1] == "-" { Vec::new() } else { p[1].split(',').map(str::to_string).collect() };
                let or_null = |v: Option<i64>| v.map_or("null".to_string(), |v| v.to_string());
                line(match self.store.linked_players(ips).join() {
                    Ok(all) => all
                        .iter()
                        .map(|l| {
                            format!(
                                "{}/{}/{}/{}/{}/{}",
                                l.id,
                                escape(&l.username),
                                l.banned,
                                l.group_id,
                                or_null(l.mute_expires),
                                or_null(l.global_mute)
                            )
                        })
                        .collect::<Vec<_>>()
                        .join(","),
                    Err(e) => error(&e),
                })
            }
            "sanctions" => {
                let names = if p[1] == "-" { Vec::new() } else { p[1].split(',').map(text).collect() };
                line(match self.store.sanctions(names).join() {
                    Ok(found) => {
                        let mut keys: Vec<&String> = found.keys().collect();
                        keys.sort_by(|a, b| fastrsc_java::string::compare_to(a, b).cmp(&0));
                        keys.iter()
                            .map(|k| {
                                let s = &found[*k];
                                format!("{}/{}/{}/{}", escape(k), s.banned, s.mute_expires, s.global_mute)
                            })
                            .collect::<Vec<_>>()
                            .join(",")
                    }
                    Err(e) => error(&e),
                })
            }
            "history" => {
                let rows = history_rows(
                    p[1].parse().expect("a batch"),
                    p[2].parse().expect("an id"),
                    p[3].parse().expect("an id"),
                );
                let sink = self.store.login_history().expect("the store keeps a login history");
                line(match sink.write(&rows) {
                    Ok(()) => "ok".to_string(),
                    Err(e) => format!("error {}", e.split_once(':').map_or(e.as_str(), |(class, _)| class)),
                })
            }
            other => panic!("the script has an op this test does not run: {other}"),
        }
    }
}

/// `StoreParity.historyRows`: the login history's batch `n`.
fn history_rows(n: i32, alice: i64, bob: i64) -> Vec<history::Row> {
    use history::{Client, CloseRow, End, OpenRow, Refused, Row, Session, Snapshot};
    let s = |v: &str| Some(v.to_string());
    let full = Client {
        ip: s("10.0.0.1"),
        port: 43594,
        web_socket: true,
        tls: Some(true),
        user_agent: s("Mozilla\0/5.0 \u{e9}"),
        origin: s("https://x"),
        forwarded_for: s("1.2.3.4"),
        family: s("custom"),
        version: 10010,
        android: true,
        uid: Some(77),
        hash: s("abc"),
    };
    let bare = Client {
        ip: s("[::1%2]"),
        port: 0,
        web_socket: false,
        tls: None,
        user_agent: None,
        origin: None,
        forwarded_for: None,
        family: None,
        version: 235,
        android: false,
        uid: None,
        hash: None,
    };
    let odd = Client {
        ip: s("not an ip"),
        port: -1,
        web_socket: false,
        tls: Some(false),
        // The Java's lone high surrogate, as its driver writes it.
        user_agent: s("ua?"),
        origin: s(""),
        forwarded_for: s(""),
        family: s("authentic"),
        version: 0,
        android: false,
        uid: None,
        hash: s(""),
    };
    let at = Snapshot {
        x: 120,
        y: 650,
        combat: Some(3),
        total: 30,
        coins: Some(100),
        wealth: Some(2500),
        played_ms: Some(60_000),
    };
    let bare_at = Snapshot { x: 1, y: 2, combat: None, total: 9, coins: None, wealth: None, played_ms: None };
    let s1 = Session { seq: 1, login_ms: 1_700_000_000_000 };
    let s2 = Session { seq: 2, login_ms: 1_700_000_001_000 };
    let s7 = Session { seq: 7, login_ms: 1_699_000_000_000 };
    let open = |session, character_id, username: &str, client: &Client, reconnect, response, at| {
        Row::Open(OpenRow {
            session,
            character_id,
            username: username.to_string(),
            client: client.clone(),
            reconnect,
            response,
            at,
        })
    };
    let refused = |at_ms, name: &str, character_id, client: &Client, reconnect, response| {
        Row::Refused(Refused {
            at_ms,
            name: name.to_string(),
            character_id,
            client: client.clone(),
            reconnect,
            response,
        })
    };
    match n {
        1 => vec![
            open(s1, alice, "alice", &bare, false, 0, None),
            open(s2, bob, "Bob 2", &bare, true, 64, Some(bare_at)),
            open(s1, alice, "alice\0", &full, false, 64, Some(at)),
            Row::Close(CloseRow {
                session: s2,
                logout_ms: 1_700_000_000_500,
                end: End::Kicked,
                detail: s("kicked by \0 staff"),
                at: Some(at),
            }),
            Row::Close(CloseRow {
                session: s7,
                logout_ms: 1_699_000_100_000,
                end: End::ServerStop,
                detail: None,
                at: None,
            }),
            refused(1_700_000_002_000, "nobody", 0, &odd, false, 3),
            refused(1_700_000_003_000, "ALICE", alice, &full, true, 99),
            refused(1_700_000_004_000, "Bob 2", bob, &bare, false, 12),
        ],
        2 => vec![Row::Close(CloseRow {
            session: s1,
            logout_ms: 1_699_999_999_000,
            end: End::SessionLost,
            detail: s("the logout's save was refused: another world holds the session"),
            at: Some(bare_at),
        })],
        3 => vec![
            refused(1_700_000_005_000, "ghost", 987_654_321, &bare, false, 14),
            refused(1_700_000_006_000, "erin", 0, &bare, false, 24),
        ],
        _ => Vec::new(),
    }
}

/// The first line of two rows' dumps that differs.
fn dump_difference(java: &str, rust: &str) -> String {
    let (a, b): (Vec<&str>, Vec<&str>) = (java.lines().collect(), rust.lines().collect());
    for i in 0..a.len().max(b.len()) {
        let (x, y) = (a.get(i).copied().unwrap_or("<end>"), b.get(i).copied().unwrap_or("<end>"));
        if x != y {
            return format!("line {}: java [{x}] rust [{y}]", i + 1);
        }
    }
    "no line".to_string()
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
            out.push(Statement {
                application: common::role(&application),
                text: text.to_string(),
                parameters: Vec::new(),
            });
        } else if let Some(detail) = message.strip_prefix("DETAIL:  ")
            && let Some(bound) = detail.strip_prefix("Parameters: ").or_else(|| detail.strip_prefix("parameters: "))
            && let Some(last) = out.last_mut()
        {
            last.parameters = parameters(bound);
        }
    }
    for s in &mut out {
        unordered(s);
    }
    out
}

/// The unserved worlds' update (`HostedDesired.unserved`) takes its worlds from a `Set.copyOf`, whose order is the
/// JVM's own and not the same from one run to the next: its array is compared as a set, its elements sorted.
fn unordered(s: &mut Statement) {
    if !s.text.starts_with("UPDATE hosted_bots SET state = 'starting'") {
        return;
    }
    if let Some(worlds) = s.parameters.get_mut(2)
        && let Some(inner) = worlds.strip_prefix('{').and_then(|w| w.strip_suffix('}'))
    {
        // Each element is in its canonical form already (`canonical`: a 1 reads as `t|1`): compared as text.
        let mut each: Vec<String> = inner.split(',').filter(|e| !e.is_empty()).map(str::to_string).collect();
        each.sort_unstable();
        *worlds = format!("{{{}}}", each.join(","));
    }
}

/// Held by each test here while it runs: the statements' order across a store's connections is compared, which a
/// machine busy with another test's servers can change.
static ALONE: std::sync::Mutex<()> = std::sync::Mutex::new(());

#[test]
fn the_store_is_the_java_stores() {
    let (Some(bin), Some(jar)) = (common::pg_bin(), common::server_jar()) else {
        return;
    };
    let _alone = ALONE.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let pg = Postgres::start(&bin);
    let host = pg.host();
    let mut failures: Vec<String> = Vec::new();

    // (a) The schema.
    {
        let mut c = Conn::connect(&pg.target("postgres", "fastrsc test")).expect("a connection");
        c.set_auto_commit(true).expect("auto-commit");
        c.update("CREATE DATABASE schema_java", &[]).expect("a database");
        c.update("CREATE DATABASE schema_rust", &[]).expect("a database");
    }
    common::store_parity(&jar, &["migrate", &host, "postgres", "schema_java"]).unwrap_or_else(|e| panic!("{e}"));
    let rust = Database::open_with(
        config(&pg, "schema_rust", "fastrsc migrate"),
        &fastrsc_backbone::migrations::all(),
        &mut |_| {},
    )
    .expect("the Rust migrator migrates");
    let java = Database::reader(config(&pg, "schema_java", "fastrsc test"));
    let (java_catalog, rust_catalog) = (catalog(&java), catalog(&rust));
    println!(
        "schema: {} catalog lines by the Java migrator, {} by the Rust one",
        java_catalog.len(),
        rust_catalog.len()
    );
    failures.extend(first_difference("the schema", &java_catalog, &rust_catalog));
    let (java_rows, rust_rows) = (rows_of(&java, &[]), rows_of(&rust, &[]));
    println!("schema: {} lines of the migrations' rows by Java, {} by Rust", java_rows.len(), rust_rows.len());
    failures.extend(first_difference("the migrations' rows", &java_rows, &rust_rows));
    // Opened again, each on the other's: nothing to migrate, no text that differs.
    Database::open_with(
        config(&pg, "schema_java", "fastrsc migrate"),
        &fastrsc_backbone::migrations::all(),
        &mut |line| panic!("the Rust migrator found work on the Java migrator's schema: {line}"),
    )
    .expect("the Rust migrator takes the Java migrator's schema")
    .close();
    common::store_parity(&jar, &["migrate", &host, "postgres", "schema_rust"]).unwrap_or_else(|e| panic!("{e}"));
    failures.extend(first_difference("the schema after each opened the other's", &catalog(&java), &catalog(&rust)));
    java.close();
    rust.close();

    // (b) The script, by the Java store and then by the Rust one.
    let dir = std::env::temp_dir().join(format!("fastrsc-store-parity-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let seeded = common::store_parity(&jar, &["seed", &host, "postgres", dir.to_str().expect("a path")])
        .unwrap_or_else(|e| panic!("{e}"));
    let java_database = seeded
        .lines()
        .find_map(|l| l.strip_prefix("database "))
        .unwrap_or_else(|| panic!("the Java script named no database:\n{seeded}"))
        .to_string();
    let ops: Vec<String> =
        std::fs::read_to_string(dir.join("ops.txt")).expect("the script").lines().map(str::to_string).collect();

    let mut world = World::open(&pg, &dir);
    let rust_database = world.db.config().database.clone();
    let templates = {
        let mut c = Conn::connect(&pg.target("postgres", "fastrsc test")).expect("a connection");
        c.set_auto_commit(true).expect("auto-commit");
        let found = c
            .query("SELECT datname FROM pg_database WHERE datname LIKE 'fastrsc_template_%' ORDER BY 1", &[])
            .expect("the databases");
        found.iter().map(|r| get::string(r, 1).expect("a name")).collect::<Vec<_>>()
    };
    if templates != [database::template_name()] {
        failures.push(format!(
            "the scratch databases' templates: {templates:?}, where both stores' is {}",
            database::template_name()
        ));
    }

    let (mut at, mut calls, mut differing) = (0, 0, 0);
    let mut finals: Vec<(String, String)> = Vec::new();
    while at < ops.len() {
        let op = ops[at].clone();
        at += 1;
        if let Some(named) = op.strip_prefix("final ") {
            let (name, file) = named.split_once(' ').expect("a name and a file");
            finals.push((text(name), file.to_string()));
            continue;
        }
        let mut saves = Vec::new();
        let counted = op
            .strip_prefix("saveall ")
            .or_else(|| op.strip_prefix("gamelogs "))
            .or_else(|| op.strip_prefix("auction ").map(|rest| rest.split(' ').next().unwrap_or("")));
        if let Some(count) = counted {
            for _ in 0..count.parse::<usize>().expect("a count") {
                saves.push(ops[at].clone());
                at += 1;
            }
        }
        let expected = ops[at].strip_prefix("=> ").unwrap_or_else(|| panic!("no answer after {op}")).to_string();
        at += 1;
        calls += 1;
        let difference = match world.run(&op, &saves) {
            Answer::Line(got) => (got != expected).then(|| format!("java answered [{expected}], rust [{got}]")),
            Answer::Row(got, rest) => match expected.strip_prefix("row ") {
                Some(named) => {
                    let (file, java_rest) = named.split_at(named.find(' ').unwrap_or(named.len()));
                    let java_row = std::fs::read_to_string(dir.join(file)).expect("a row's dump");
                    if java_row != got {
                        Some(format!("the rows differ at {}", dump_difference(&java_row, &got)))
                    } else if java_rest != rest {
                        Some(format!("java answered [{java_rest}] with the row, rust [{rest}]"))
                    } else {
                        None
                    }
                }
                None => Some(format!("java answered [{expected}], rust a row")),
            },
        };
        if let Some(difference) = difference {
            differing += 1;
            if differing == 1 {
                failures.push(format!("call {calls} of the script ({op} {saves:?}): {difference}"));
            }
        }
    }
    println!("script: {calls} calls, {differing} answered otherwise by the Rust store");

    // Each character the script ended with, as the Rust store's database has it and as Rust reads the Java store's;
    // then the Java store's read of the Rust store's saves.
    let read_finals = |which: &str, db: &Database, failures: &mut Vec<String>| {
        let keys = CacheKeys::new(db.clone());
        let mut differing = 0;
        for (name, file) in &finals {
            let expected = std::fs::read_to_string(dir.join(file)).expect("a row's dump");
            let read = db
                .tx(|c| {
                    let realm = realm_id(c, "world")?;
                    read_character(c, realm, name, &keys)
                })
                .expect("the character reads");
            let got = read.map_or("none\n".to_string(), |r| dump(&r));
            if got != expected {
                differing += 1;
                if differing == 1 {
                    failures.push(format!(
                        "{name} read by Rust from {which} differs from Java's read at {}",
                        dump_difference(&expected, &got)
                    ));
                }
            }
        }
        println!("rows: {} characters read by the Rust store from {which}, {differing} differing", finals.len());
    };
    read_finals("rust's database", &world.db, &mut failures);
    world.clans.close();
    world.node.close();
    world.db.close();
    let java_db = Database::reader(config(&pg, &java_database, "fastrsc test"));
    let rust_db = Database::reader(config(&pg, &rust_database, "fastrsc test"));
    read_finals("java's database", &java_db, &mut failures);
    match common::store_parity(&jar, &["verify", &host, "postgres", &rust_database, dir.to_str().expect("a path")]) {
        Ok(out) => println!("rows: by the Java store from rust's database: {}", out.trim()),
        Err(e) => failures.push(format!("the Java store reading the Rust store's saves: {e}")),
    }

    // Every table's rows as text, and their digests as a replay's SAVED record carries them.
    // Left out: when a session token was made and last used and until when it is open, the database's clock.
    let clock =
        [("session_tokens", "created_ms"), ("session_tokens", "last_used_ms"), ("session_tokens", "expires_ms")];
    let (java_rows, rust_rows) = (rows_of(&java_db, &clock), rows_of(&rust_db, &clock));
    println!("rows: {} lines of every table's rows in java's database, {} in rust's", java_rows.len(), rust_rows.len());
    failures.extend(first_difference("the tables' rows", &java_rows, &rust_rows));
    let (java_digest, rust_digest) =
        (rows::digest(&java_db).expect("the digest"), rows::digest(&rust_db).expect("the digest"));
    if java_digest != rust_digest {
        let (j, r): (Vec<&str>, Vec<&str>) = (java_digest.split("},").collect(), rust_digest.split("},").collect());
        // The session tokens' rows hold the clock's two columns.
        let other =
            |i: &usize| j.get(*i) != r.get(*i) && !j.get(*i).is_some_and(|t| t.starts_with("\"session_tokens\""));
        if let Some(at) = (0..j.len().max(r.len())).find(other) {
            failures.push(format!("the rows' digests differ: java {:?}, rust {:?}", j.get(at), r.get(at)));
        }
    }
    java_db.close();
    rust_db.close();

    // (c) The statements.
    let log = pg.statements();
    // Left out: the JDBC driver's and its pool's own at a connection's start and when one is lent (its settings, the
    // isolation level read, the empty query that tests it), and the Java world's heartbeat, which the Rust world's
    // host does not run yet.
    let ours = |s: &Statement| {
        !s.text.is_empty()
            && s.text != "SHOW TRANSACTION ISOLATION LEVEL"
            && !s.text.starts_with("SET extra_float_digits")
            && !s.text.starts_with("SET application_name")
            && !s.application.ends_with(" heartbeat")
            && s.application != "fastrsc test"
            && s.application != "fastrsc verify"
    };
    let java_statements: Vec<Statement> = statements(&log, &java_database).into_iter().filter(ours).collect();
    let rust_statements: Vec<Statement> = statements(&log, &rust_database).into_iter().filter(ours).collect();
    println!("statements: {} by the Java store, {} by the Rust store", java_statements.len(), rust_statements.len());
    let mut first = None;
    for i in 0..java_statements.len().max(rust_statements.len()) {
        if java_statements.get(i) != rust_statements.get(i) {
            first = Some(i);
            break;
        }
    }
    let keep = std::env::var("FASTRSC_KEEP_STATEMENTS").is_ok();
    if keep {
        let show = |all: &[Statement]| all.iter().map(|s| format!("{s:?}")).collect::<Vec<_>>().join("\n");
        std::fs::write(dir.join("java.statements"), show(&java_statements)).expect("written");
        std::fs::write(dir.join("rust.statements"), show(&rust_statements)).expect("written");
    }
    if let Some(i) = first {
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

// ---- the saved digests ----

struct NoClock;

impl WallClock for NoClock {
    fn millis(&self) -> i64 {
        panic!("a world with a clock origin reads no host clock")
    }
}

/// A conf's world booted on a database's characters, through a store of its own there.
struct Booted {
    server: GameServer,
    store: Arc<PgCharacterStore>,
    node: Node,
    db: Database,
    defaults: RealmDefaults,
}

impl Booted {
    fn boot(database: Config, data_root: &Path, conf: &str) -> Booted {
        let mut overrides = BTreeMap::new();
        for (k, v) in [("lockstep", "true"), ("boot_seed", "7"), ("clock_origin", "1750000000000")] {
            overrides.insert(k.to_string(), v.to_string());
        }
        let overrides = fastrsc_server::boot::embedded_overrides(1, &overrides);
        let loaded = fastrsc_server::boot::load(data_root, conf, &overrides).expect("the conf loads");
        let skills = SkillTable::of(&loaded.config);
        let defaults = || RealmDefaults { x: 216, y: 744, level: skills.min_levels.clone(), xp: skills.new_xp() };
        let db = Database::open_with(database, &fastrsc_backbone::migrations::all(), &mut |_| {})
            .expect("the database opens");
        let deployment = Deployment::new(
            db.clone(),
            Arc::new(fastrsc_backbone::bus::no_bus::NoBus::new(fastrsc_backbone::bus::Mode::Stepped)),
            Duration::from_secs(86_400),
            Duration::from_secs(86_400),
        );
        deployment.define_realm("world").expect("the realm");
        let node = deployment.register(1, "parity", "world", true).expect("the world registers");
        node.set_log(Arc::new(|_| {}));
        let store = Arc::new(PgCharacterStore::new(node.clone(), Some(defaults()), 1).expect("the store opens"));
        let host = Host {
            secret: [0; 16],
            wall: Box::new(NoClock),
            log: Box::new(NoLog),
            sanction_lists: Box::new(MemoryLists::default()),
            keys: loaded.keys,
            june: fastrsc_server::host::local_time::june(Some("UTC")).expect("UTC"),
            zone: fastrsc_server::host::local_time::zone(Some("UTC")).expect("UTC"),
            stamp: fastrsc_server::host::local_time::stamp(Some("UTC")).expect("UTC"),
            session_id_timers: None,
            store: Some(store.clone()),
            jag_words: fastrsc_server::protocol::JagWords::of(None, None),
        };
        let server = GameServer::boot(loaded.config, loaded.settings, loaded.image, loaded.census, host)
            .expect("the world boots");
        Booted { server, store, node, db, defaults: defaults() }
    }

    fn close(self) {
        self.store.close();
        self.node.close();
        self.db.close();
    }
}

/// Each stored character's digest in the order the server read them, and the text `GameServer.saved` answers.
struct Saved {
    characters: Vec<(String, [u64; CATEGORIES])>,
    json: String,
}

impl Saved {
    /// What tests/parity/StoreParity.java's `digests` wrote.
    fn read(file: &Path) -> Saved {
        let written = std::fs::read_to_string(file).expect("the Java server's digests");
        let mut saved = Saved { characters: Vec::new(), json: String::new() };
        for line in written.lines() {
            if let Some(json) = line.strip_prefix("json ") {
                saved.json = json.to_string();
                continue;
            }
            let fields: Vec<&str> = line.split(' ').collect();
            assert_eq!(fields.len(), 1 + CATEGORIES, "a character's line: {line}");
            let mut hashes = [0u64; CATEGORIES];
            for (hash, field) in hashes.iter_mut().zip(&fields[1..]) {
                *hash = u64::from_str_radix(field, 16).expect("a hash");
            }
            saved.characters.push((text(fields[0]), hashes));
        }
        saved
    }

    fn of(server: &mut GameServer) -> Saved {
        Saved {
            characters: server.saved_digests().expect("the saved digests"),
            json: server.saved().expect("the saved digests' text"),
        }
    }

    /// How many of the characters' categories hold a hash.
    fn hashed(&self) -> usize {
        self.characters.iter().map(|(_, h)| h.iter().filter(|v| **v != 0).count()).sum()
    }
}

/// Compares `rust` with `java` character by character over `categories`, a failure for each that differs, by its
/// category's name; how many differed.
fn saved_differences(
    what: &str,
    java: &Saved,
    rust: &Saved,
    categories: &[usize],
    failures: &mut Vec<String>,
) -> usize {
    let names = |s: &Saved| s.characters.iter().map(|(n, _)| n.clone()).collect::<Vec<_>>();
    if names(java) != names(rust) {
        failures.push(format!("{what}: java read the characters {:?}, rust {:?}", names(java), names(rust)));
        return 1;
    }
    let mut differing = 0;
    for ((name, j), (_, r)) in java.characters.iter().zip(&rust.characters) {
        for &c in categories {
            if j[c] != r[c] {
                differing += 1;
                failures
                    .push(format!("{what}: {name} differs in {}: java {:016x}, rust {:016x}", NAMES[c], j[c], r[c]));
            }
        }
    }
    differing
}

/// One conf's world: the Java store's saves digested by both servers, then the Rust server's.
fn saved_digests_of(pg: &Postgres, jar: &Path, data_root: &Path, conf: &str, dir: &Path, failures: &mut Vec<String>) {
    let host = pg.host();
    let root = data_root.to_str().expect("a path");
    let all: Vec<usize> = (0..CATEGORIES).collect();

    // Saved by the Java store, read by the Rust server.
    let seeded =
        common::store_parity(jar, &["digests-seed", &host, "postgres", root, conf, dir.to_str().expect("a path")])
            .unwrap_or_else(|e| panic!("{e}"));
    let java_database = seeded
        .lines()
        .find_map(|l| l.strip_prefix("database "))
        .unwrap_or_else(|| panic!("the Java seed named no database:\n{seeded}"))
        .to_string();
    let java = Saved::read(&dir.join("java.digests"));
    let mut on_java = Booted::boot(config(pg, &java_database, "fastrsc parity"), data_root, conf);
    let tab = on_java.server.config.custom.want_equipment_tab;
    let rust = Saved::of(&mut on_java.server);
    let what = format!("{conf}, saved by java");
    let differing = saved_differences(&what, &java, &rust, &all, failures);
    if java.json != rust.json {
        failures.push(format!("{what}: java answers SAVED\n  {}\nrust\n  {}", java.json, rust.json));
    }
    println!(
        "{what}: {} characters, {} categories each ({} hashed by java, equipment tab {tab}), {differing} differing; the \
         text {}",
        java.characters.len(),
        CATEGORIES,
        java.hashed(),
        if java.json == rust.json { "the same" } else { "differs" }
    );
    assert!(java.hashed() > 0, "{what}: java hashed nothing");

    // The same characters logged in to a Rust world on a database of its own, and saved from there.
    let rows: Vec<RowRef> = java
        .characters
        .iter()
        .map(|(name, _)| on_java.store.load(name).join().expect("the character loads").expect("a character"))
        .collect();
    on_java.close();
    let scratch = database::scratch(&config(pg, "postgres", "fastrsc parity"), "rdigest").expect("a scratch database");
    let rust_database = scratch.database.clone();
    let mut on_rust = Booted::boot(scratch, data_root, conf);
    let mut players = Vec::new();
    for (i, row) in rows.iter().enumerate() {
        let made = NewCharacter {
            username: row.username.clone(),
            password: row.password.clone(),
            creation_ip: format!("10.0.0.{i}"),
            last_ip: format!("10.0.0.{i}"),
            group_id: 0,
            x: 216,
            y: 744,
            created_at: row.created_at,
            last_login: 0,
            level: on_rust.defaults.level.clone(),
            xp: on_rust.defaults.xp.clone(),
        };
        on_rust.store.create(made).join().expect("the character is made");
        let read = on_rust.store.load_for_login(&row.username, None).join().expect("the login reads").expect("a row");
        let claimed = on_rust.store.claim(&read.row, false).join().expect("the claim").expect("a claim");
        let played = CharacterRow { id: claimed.id, account_version: claimed.account_version, ..(**row).clone() };
        let player = on_rust.server.logins.from_row(&on_rust.server.world, &played, true).expect("the row loads");
        players.push(on_rust.server.world.make_player(player));
    }
    // Two passes, the first of several players.
    let (first, rest) = players.split_at(players.len() / 2);
    for pass in [first, rest] {
        on_rust.server.logins.save_now(&mut on_rust.server.world, pass).expect("the players are saved");
    }
    let rust = Saved::of(&mut on_rust.server);
    on_rust.close();
    let file = dir.join("java-of-rust.digests");
    common::store_parity(
        jar,
        &["digests", &host, "postgres", &rust_database, root, conf, file.to_str().expect("a path")],
    )
    .unwrap_or_else(|e| panic!("{e}"));
    let java_of_rust = Saved::read(&file);
    let what = format!("{conf}, saved by rust");
    let differing = saved_differences(&what, &java_of_rust, &rust, &all, failures);
    if java_of_rust.json != rust.json {
        failures.push(format!("{what}: java answers SAVED\n  {}\nrust\n  {}", java_of_rust.json, rust.json));
    }
    println!(
        "{what}: {} characters, {} categories each ({} hashed by java), {differing} differing; the text {}",
        java_of_rust.characters.len(),
        CATEGORIES,
        java_of_rust.hashed(),
        if java_of_rust.json == rust.json { "the same" } else { "differs" }
    );
    assert!(java_of_rust.hashed() > 0, "{what}: java hashed nothing");

    // What a login and a save leave as they found it: the place, the stats, the vitals and the containers. The
    // progress is saved with the quest points counted again, the cache with the login's language and the spell timer.
    let kept = [PLAYERS_POS, PLAYERS_STATS, PLAYERS_VITALS, PLAYERS_INV, PLAYERS_WORN, PLAYERS_BANK];
    let what = format!("{conf}, java's saves against rust's saves of them");
    let differing = saved_differences(&what, &java, &java_of_rust, &kept, failures);
    println!("{what}: {} categories each, {differing} differing", kept.len());
}

#[test]
fn a_saved_characters_digest_is_the_java_servers() {
    let (Some(bin), Some(jar), Some(data_root)) = (common::pg_bin(), common::server_jar(), inputs::data_root()) else {
        return;
    };
    let _alone = ALONE.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let pg = Postgres::start(&bin);
    let mut failures: Vec<String> = Vec::new();
    let dir = std::env::temp_dir().join(format!("fastrsc-saved-parity-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    for conf in ["uranium.conf", "rsccabbage.conf"] {
        saved_digests_of(&pg, &jar, &data_root, conf, &dir.join(conf), &mut failures);
    }
    if failures.is_empty() {
        let _ = std::fs::remove_dir_all(&dir);
    }
    assert!(
        failures.is_empty(),
        "{} differences (the digests' files are in {}):\n{}",
        failures.len(),
        dir.display(),
        failures.join("\n")
    );
}
