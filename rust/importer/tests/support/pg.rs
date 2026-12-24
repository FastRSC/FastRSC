//! The deployment the tests import into, as the Java tests' `Pg` and `Fixtures` give it: one Postgres of the test
//! binary's own (backbone's common harness), a fresh database on it for each test, a deployment with both realms
//! declared, and its rows read back as `String.valueOf(rs.getObject(i))` shows them.

use super::common::{self, Postgres};
use fastrsc_backbone::bus::Mode;
use fastrsc_backbone::bus::pg_bus::PgBus;
use fastrsc_backbone::database::{self, Config, Database};
use fastrsc_backbone::deployment::Deployment;
use fastrsc_backbone::sql::{Conn, Failure};
use fastrsc_backbone::store::pg_character_store::{PgCharacterStore, RealmDefaults};
use fastrsc_server::persist::CharacterStore;
use fastrsc_server::persist::NewCharacter;
use std::sync::{Arc, Mutex, Weak};
use std::time::Duration;
use tokio_postgres::Row;
use tokio_postgres::types::Type;

pub const RADIUM: &str = "radium";
pub const KIMCHI: &str = "kimchi";
pub const EXPIRY: Duration = Duration::from_secs(30);

static SERVER: Mutex<Weak<Postgres>> = Mutex::new(Weak::new());

/// The binary's Postgres while any test holds it: started by the first, stopped after the last lets it go. None in
/// the public mode without its binaries.
pub fn server() -> Option<Arc<Postgres>> {
    let bin = common::pg_bin()?;
    let mut held = SERVER.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    if let Some(pg) = held.upgrade() {
        return Some(pg);
    }
    let pg = Arc::new(Postgres::start(&bin));
    *held = Arc::downgrade(&pg);
    Some(pg)
}

/// A fresh database on `pg`, the schema in it (`Pg.fresh` and `Database.open`'s migration): its config.
pub fn fresh(pg: &Postgres) -> Config {
    let server = Config::of(&pg.host(), "postgres", "postgres", None, "fastrsc test");
    database::scratch(&server, "rimport").expect("a scratch database")
}

/// `Pg.open`: a small pool that gives up on a lost server within seconds.
pub fn open(config: &Config, name: &str) -> Database {
    let config = Config { application_name: name.to_string(), ..config.clone() }
        .with_pool(4)
        .with_timeouts(Duration::from_secs(2), Duration::from_secs(10));
    Database::open_with(config, &fastrsc_backbone::migrations::all(), &mut |_| {}).expect("the database opens")
}

/// `Fixtures.pg`: a deployment on `config` with both realms declared, its bus in the database.
pub fn deployment(config: &Config, name: &str, mode: Mode) -> Deployment {
    let db = open(config, name);
    let bus = Arc::new(PgBus::new(db.clone(), mode, Duration::from_millis(200)));
    let d = Deployment::new(db, bus, EXPIRY, Duration::from_secs(600));
    d.define_realm(RADIUM).expect("radium");
    d.define_realm(KIMCHI).expect("kimchi");
    d
}

/// `Fixtures.defaults`: the authentic eighteen skills at their starting levels, hits 10 with upstream's 4,000
/// experience.
pub fn defaults() -> RealmDefaults {
    let level = (0..18).map(|i| if i == 3 { 10 } else { 1 }).collect();
    let xp = (0..18).map(|i| if i == 3 { 4000 } else { 0 }).collect();
    RealmDefaults { x: 216, y: 451, level, xp }
}

/// `Fixtures.registration`.
pub fn registration(username: &str, password: &str) -> NewCharacter {
    let d = defaults();
    NewCharacter {
        username: username.to_string(),
        password: password.to_string(),
        creation_ip: "10.0.0.1".to_string(),
        last_ip: "0.0.0.0".to_string(),
        group_id: 10,
        x: 216,
        y: 451,
        created_at: 1_000,
        last_login: 0,
        level: d.level,
        xp: d.xp,
    }
}

/// `ImporterTest.takenName`: a deployment on `config` whose registration already holds "taken name".
pub fn taken_name(config: &Config) -> Deployment {
    let d = deployment(config, "importer test", Mode::Stepped);
    let node = d.register(1, "One", RADIUM, false).expect("world 1 registers");
    let store = PgCharacterStore::new(node.clone(), Some(defaults()), 1).expect("the store opens");
    store.create(registration("taken name", "pw")).join().expect("taken name registers");
    store.close();
    node.close();
    d
}

/// A store of a world registered on `d` for the test's reads, as the Java tests open one: run `read` on it, then
/// close both.
pub fn with_store<T>(
    d: &Deployment,
    number: i32,
    name: &str,
    realm: &str,
    read: impl FnOnce(&PgCharacterStore) -> T,
) -> T {
    let node = d.register(number, name, realm, false).expect("the world registers");
    let store = PgCharacterStore::new(node.clone(), Some(defaults()), 1).expect("the store opens");
    let out = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| read(&store)));
    store.close();
    node.close();
    out.unwrap_or_else(|p| std::panic::resume_unwind(p))
}

/// Each row of `sql` on `db`, its columns as `String.valueOf(rs.getObject(i))` shows them, joined by spaces.
pub fn query(db: &Database, sql: &str) -> Vec<String> {
    db.tx(|c| rows(c, sql).map_err(Failure::Sql)).unwrap_or_else(|e| panic!("{sql}: {e:?}"))
}

/// [`query`] on `c`.
pub fn rows(c: &mut Conn, sql: &str) -> Result<Vec<String>, fastrsc_backbone::sql::SqlError> {
    let rows = c.query(sql, &[])?;
    Ok(rows.iter().map(|r| (0..r.len()).map(|i| shown(r, i)).collect::<Vec<_>>().join(" ")).collect())
}

/// The column as pgjdbc's `getObject` gives it and its `toString` shows it: an array as the server writes one.
fn shown(r: &Row, i: usize) -> String {
    let t = r.columns()[i].type_().clone();
    let or_null = |v: Option<String>| v.unwrap_or_else(|| "null".to_string());
    match t {
        Type::BOOL => or_null(r.get::<_, Option<bool>>(i).map(|b| b.to_string())),
        Type::INT2 => or_null(r.get::<_, Option<i16>>(i).map(|v| v.to_string())),
        Type::INT4 => or_null(r.get::<_, Option<i32>>(i).map(|v| v.to_string())),
        Type::INT8 => or_null(r.get::<_, Option<i64>>(i).map(|v| v.to_string())),
        Type::TEXT | Type::VARCHAR | Type::NAME | Type::BPCHAR => or_null(r.get::<_, Option<String>>(i)),
        Type::TEXT_ARRAY | Type::VARCHAR_ARRAY => {
            or_null(r.get::<_, Option<Vec<Option<String>>>>(i).map(|v| array(v.into_iter().map(|e| e.map(quoted)))))
        }
        Type::INT4_ARRAY => or_null(
            r.get::<_, Option<Vec<Option<i32>>>>(i).map(|v| array(v.into_iter().map(|e| e.map(|n| n.to_string())))),
        ),
        Type::INT8_ARRAY => or_null(
            r.get::<_, Option<Vec<Option<i64>>>>(i).map(|v| array(v.into_iter().map(|e| e.map(|n| n.to_string())))),
        ),
        Type::BOOL_ARRAY => or_null(
            r.get::<_, Option<Vec<Option<bool>>>>(i)
                .map(|v| array(v.into_iter().map(|e| e.map(|b| if b { "t" } else { "f" }.to_string())))),
        ),
        other => panic!("column {} of type {other}: the tests read none", r.columns()[i].name()),
    }
}

fn array(elements: impl Iterator<Item = Option<String>>) -> String {
    let inner: Vec<String> = elements.map(|e| e.unwrap_or_else(|| "NULL".to_string())).collect();
    format!("{{{}}}", inner.join(","))
}

/// An element of a text array as the server's output writes it: quoted where it must be.
fn quoted(s: String) -> String {
    let plain = !s.is_empty()
        && !s.eq_ignore_ascii_case("null")
        && !s.chars().any(|c| matches!(c, '{' | '}' | ',' | '"' | '\\') || c.is_whitespace());
    if plain {
        return s;
    }
    format!("\"{}\"", s.replace('\\', "\\\\").replace('"', "\\\""))
}
