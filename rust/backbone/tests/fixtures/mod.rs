//! What the bus, outage and partitions tests share, as the Java tests' `Pg` and `Fixtures` give it: one Postgres of
//! the test binary's own (common's), a fresh database on it for each test, its statements run as the test outside
//! any world, and a deployment on it with both realms declared.

#![allow(dead_code)]

use crate::common::{self, Postgres};
use fastrsc_backbone::bus::Mode;
use fastrsc_backbone::bus::memory_bus::MemoryBus;
use fastrsc_backbone::bus::pg_bus::PgBus;
use fastrsc_backbone::database::{self, Config, Database};
use fastrsc_backbone::deployment::Deployment;
use fastrsc_backbone::sql::{Conn, get};
use std::sync::{Arc, Mutex, MutexGuard, Weak};
use std::time::Duration;

pub const RADIUM: &str = "radium";
pub const KIMCHI: &str = "kimchi";
pub const EXPIRY: Duration = Duration::from_secs(30);

static SERVER: Mutex<Weak<Postgres>> = Mutex::new(Weak::new());

/// The tests of a binary that measure time or count statements run one at a time.
pub static ALONE: Mutex<()> = Mutex::new(());

pub fn alone() -> MutexGuard<'static, ()> {
    ALONE.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
}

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

/// A fresh database on the server, the schema in it (`Pg.fresh` and `Database.open`'s migration).
pub struct Fresh {
    pub pg: Arc<Postgres>,
    pub config: Config,
}

pub fn fresh(pg: &Arc<Postgres>) -> Fresh {
    let server = Config::of(&pg.host(), "postgres", "postgres", None, "fastrsc test");
    let config = database::scratch(&server, "rtest").expect("a scratch database");
    Fresh { pg: pg.clone(), config }
}

impl Fresh {
    /// The database, its pool named `name`: a small pool that gives up on a lost server within seconds (`Pg.open`).
    pub fn open(&self, name: &str) -> Database {
        let config = Config { application_name: name.to_string(), ..self.config.clone() }
            .with_pool(4)
            .with_timeouts(Duration::from_secs(2), Duration::from_secs(10));
        Database::open_with(config, &fastrsc_backbone::migrations::all(), &mut |_| {}).expect("the database opens")
    }

    fn connection(&self) -> Conn {
        let mut c = Conn::connect(&self.pg.target(&self.config.database, "fastrsc test")).expect("a connection");
        c.set_auto_commit(true).expect("auto-commit");
        c
    }

    /// Runs `sql` as the test, outside any world (`Pg.exec`).
    pub fn exec(&self, sql: &str) {
        self.connection().script(sql).unwrap_or_else(|e| panic!("{sql}: {e:?}"));
    }

    /// The first column of the first row of `sql`, as a long (`Pg.one`).
    pub fn one(&self, sql: &str) -> i64 {
        let rows = self.connection().query(sql, &[]).unwrap_or_else(|e| panic!("{sql}: {e:?}"));
        get::long(rows.first().unwrap_or_else(|| panic!("no row: {sql}")), 1).expect("a number")
    }

    /// The first column of the first row of `sql`, as text; none for SQL's null or no row.
    pub fn text(&self, sql: &str) -> Option<String> {
        let rows = self.connection().query(sql, &[]).unwrap_or_else(|e| panic!("{sql}: {e:?}"));
        rows.first().and_then(|r| get::opt_string(r, 1).expect("text"))
    }
}

/// A deployment on `db` with both realms declared, its bus in the database (`Fixtures.pg`).
pub fn pg(db: Database, mode: Mode) -> Deployment {
    let bus = Arc::new(PgBus::new(db.clone(), mode, Duration::from_millis(200)));
    realms(Deployment::new(db, bus, EXPIRY, Duration::from_secs(600)))
}

/// A deployment on `db` whose worlds share `bus`, in this process (`Fixtures.memory`).
pub fn memory(db: Database, bus: Arc<MemoryBus>) -> Deployment {
    realms(Deployment::new(db, bus, EXPIRY, Duration::from_secs(600)))
}

fn realms(d: Deployment) -> Deployment {
    d.define_realm(RADIUM).expect("radium");
    d.define_realm(KIMCHI).expect("kimchi");
    d
}
