//! `fastrsc.backbone.Database`: a deployment's Postgres. A pool of connections, transactions that retry on a
//! deadlock or serialization failure, connections of their own for one thread's calls, and the schema's migrations.
//! Every call blocks; callers run it off any game thread.

use crate::migrations::{self, MIGRATIONS};
use crate::sql::{Conn, Failure, P, SqlError, Target, get};
use fastrsc_server::persist::StoreError;
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, Weak};
use std::time::{Duration, Instant};

/// The advisory lock key migrations take, so servers booting together migrate once.
pub const MIGRATION_LOCK: i64 = 0x6661_7374_7273_6331;
/// The advisory lock key the template's making takes, in the server's maintenance database.
const TEMPLATE_LOCK: i64 = 0x6661_7374_7273_6332;
const RETRIES: u32 = 3;
/// How a scratch database is copied from its template: `FILE_COPY` copies the template's files and checkpoints
/// around the copy.
const CLONE_STRATEGY: &str = "FILE_COPY";

/// Where a deployment's database is and how its connections behave: `host` is the server's host and port, as a
/// world's `store_host` names it. A call that waited `connect_timeout` for one of the pool's connections, every one
/// in use, waits again when `pool_wait_retried`, as a lost connection's call runs again.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Config {
    pub host: String,
    pub database: String,
    pub user: String,
    pub password: Option<String>,
    pub application_name: String,
    pub pool_size: usize,
    pub connect_timeout: Duration,
    pub socket_timeout: Duration,
    pub pool_wait_retried: bool,
    /// A URL Postgres's driver takes no connection of (`DriverSource`): every connection to it fails as the driver
    /// leaves it, the pool waiting out its timeout each time as for a server out of reach.
    pub not_postgres: Option<String>,
}

impl Config {
    pub fn of(host: &str, database: &str, user: &str, password: Option<&str>, application_name: &str) -> Config {
        Config {
            host: host.to_string(),
            database: database.to_string(),
            user: user.to_string(),
            password: password.map(str::to_string),
            application_name: application_name.to_string(),
            pool_size: 8,
            connect_timeout: Duration::from_secs(5),
            socket_timeout: Duration::from_secs(30),
            pool_wait_retried: true,
            not_postgres: None,
        }
    }

    /// `Database.Config.of(url, ...)`: a `jdbc:postgresql://host[:port]/database` URL. Its parameters, if any, are
    /// not read: the pool sets what it needs on each connection. Any other URL is taken as Java takes it, and fails
    /// each connection ([`Config::not_postgres`]).
    pub fn of_url(url: &str, user: &str, password: Option<&str>, application_name: &str) -> Result<Config, StoreError> {
        let parsed = url
            .strip_prefix("jdbc:postgresql://")
            .and_then(|rest| rest.split_once('/'))
            .filter(|(host, _)| !host.contains('?'));
        Ok(match parsed {
            Some((host, rest)) => {
                let database = rest.split_once('?').map_or(rest, |(d, _)| d);
                Config::of(host, database, user, password, application_name)
            }
            None => {
                Config { not_postgres: Some(url.to_string()), ..Config::of("", "", user, password, application_name) }
            }
        })
    }

    pub fn with_pool(mut self, size: usize) -> Config {
        self.pool_size = size;
        self
    }

    pub fn with_timeouts(mut self, connect: Duration, socket: Duration) -> Config {
        self.connect_timeout = connect;
        self.socket_timeout = socket;
        self
    }

    /// A call that waited `connect_timeout` for one of the pool's connections fails, not waiting again
    /// (`withPoolWaitOnce`): for a caller that answers at once, as the admin API answers 503.
    pub fn with_pool_wait_once(mut self) -> Config {
        self.pool_wait_retried = false;
        self
    }

    /// This config on another of the server's databases.
    pub fn on_database(&self, database: &str) -> Config {
        Config { database: database.to_string(), ..self.clone() }
    }

    fn target(&self, application_name: String) -> Result<Target, SqlError> {
        if let Some(url) = &self.not_postgres {
            return Err(SqlError::new(None, format!("not a Postgres URL: {url}")));
        }
        let (host, port) = self.host.rsplit_once(':').unwrap_or((&self.host, "5432"));
        let port = port.parse().map_err(|_| SqlError::new(None, format!("not a host and port: {}", self.host)))?;
        Ok(Target {
            host: host.to_string(),
            port,
            database: self.database.clone(),
            user: self.user.clone(),
            password: self.password.clone(),
            application_name,
            connect_timeout: self.connect_timeout,
            socket_timeout: self.socket_timeout,
        })
    }
}

/// The database's schema is not one this build can run on (`Database.SchemaMismatch`).
fn schema_mismatch(message: String) -> Failure {
    Failure::Thrown(StoreError::IllegalState(message))
}

struct Pool {
    idle: Vec<Conn>,
    /// The connections made and not given up, idle or in use.
    total: usize,
    /// The calls waiting for one of them (`getThreadsAwaitingConnection`).
    waiting: usize,
}

struct Inner {
    config: Config,
    pool: Mutex<Pool>,
    returned: Condvar,
    /// Set by `close`: no connection is opened or handed out after it.
    closed: AtomicBool,
    /// The process's shared lines by name ([`Database::line`]).
    lines: Mutex<HashMap<String, Weak<Line>>>,
}

/// A pooled connection out of the pool ([`Database::connection`]).
pub struct Pooled<'a>(Lease<'a>);

impl std::ops::Deref for Pooled<'_> {
    type Target = Conn;

    fn deref(&self) -> &Conn {
        self.0.conn.as_ref().expect("a lease holds its connection")
    }
}

impl std::ops::DerefMut for Pooled<'_> {
    fn deref_mut(&mut self) -> &mut Conn {
        self.0.conn.as_mut().expect("a lease holds its connection")
    }
}

impl Drop for Pooled<'_> {
    fn drop(&mut self) {
        if let Some(c) = self.0.conn.as_mut() {
            if c.in_transaction() {
                rollback(c);
            }
            let _ = c.set_read_only(false);
        }
    }
}

/// A deployment's Postgres.
#[derive(Clone)]
pub struct Database {
    inner: Arc<Inner>,
}

/// A pooled connection out of the pool: back to it when dropped, unless the server ended it.
struct Lease<'a> {
    db: &'a Inner,
    conn: Option<Conn>,
}

impl Drop for Lease<'_> {
    fn drop(&mut self) {
        let mut pool = self.db.pool();
        match self.conn.take() {
            Some(conn) if !conn.is_closed() && !self.db.closed.load(Ordering::SeqCst) => pool.idle.push(conn),
            _ => pool.total -= 1,
        }
        drop(pool);
        self.db.returned.notify_one();
    }
}

impl Inner {
    fn pool(&self) -> MutexGuard<'_, Pool> {
        self.pool.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn refuse_closed(&self) -> Result<(), SqlError> {
        if self.closed.load(Ordering::SeqCst) {
            // With no SQL state, so the work that meets it takes the database as out of reach.
            return Err(SqlError::new(
                None,
                format!("{} - the database has been closed", self.config.application_name),
            ));
        }
        Ok(())
    }

    /// A pooled connection, auto-commit off, as Hikari's `getConnection` hands one out: a connection that fails to
    /// open is tried again, backing off from 10 ms, until the config's `connect_timeout` ran out, and the timeout
    /// then fails the call. A pool timeout ([`pool_timeout`]) when every connection was in use for the whole wait and
    /// no try at a new one failed; otherwise the timeout carries the last failure's SQL state (class 08 where it had
    /// none), as Hikari's carries the failure as its cause.
    fn connection(&self) -> Result<Lease<'_>, SqlError> {
        let started = Instant::now();
        let deadline = started + self.config.connect_timeout.max(Duration::from_millis(250));
        let mut failed: Option<SqlError> = None;
        let mut backoff = Duration::from_millis(10);
        let mut pool = self.pool();
        loop {
            self.refuse_closed()?;
            while let Some(conn) = pool.idle.pop() {
                if !conn.is_closed() {
                    return Ok(Lease { db: self, conn: Some(conn) });
                }
                pool.total -= 1;
            }
            if pool.total < self.config.pool_size {
                pool.total += 1;
                drop(pool);
                match self.config.target(self.config.application_name.clone()).and_then(|t| Conn::connect(&t)) {
                    Ok(conn) => return Ok(Lease { db: self, conn: Some(conn) }),
                    Err(e) => {
                        failed = Some(e);
                        pool = self.pool();
                        pool.total -= 1;
                        self.returned.notify_one();
                    }
                }
                let now = Instant::now();
                if now >= deadline {
                    return Err(self.timed_out(&pool, started, failed));
                }
                // The wait before the next try, which a connection handed back cuts short.
                let wake = (now + backoff).min(deadline);
                backoff = (backoff * 2).min(Duration::from_secs(5));
                pool.waiting += 1;
                pool = self.returned.wait_timeout(pool, wake - now).unwrap_or_else(|e| e.into_inner()).0;
                pool.waiting -= 1;
                continue;
            }
            let now = Instant::now();
            if now >= deadline {
                return Err(self.timed_out(&pool, started, failed));
            }
            pool.waiting += 1;
            pool = self.returned.wait_timeout(pool, deadline - now).unwrap_or_else(|e| e.into_inner()).0;
            pool.waiting -= 1;
        }
    }

    /// Hikari's `createTimeoutException`: the wait since `started` ran out, the pool as it ended, and the last try at a
    /// new connection that failed, if one did.
    fn timed_out(&self, pool: &Pool, started: Instant, failed: Option<SqlError>) -> SqlError {
        let idle = pool.idle.len();
        let message = format!(
            "{}{POOL_TIMEOUT}{}ms (total={}, active={}, idle={idle}, waiting={})",
            self.config.application_name,
            started.elapsed().as_millis(),
            pool.total,
            pool.total - idle,
            pool.waiting
        );
        match failed {
            None => SqlError { state: None, message, pool_timeout: true },
            Some(e) => SqlError::new(Some(e.state.as_deref().unwrap_or(CONNECT_FAILED)), message),
        }
    }

    fn wait_again(&self, e: &SqlError) -> bool {
        e.pool_timeout && self.config.pool_wait_retried
    }
}

fn rollback(c: &mut Conn) {
    // The failure that caused the rollback is the one reported.
    let _ = c.rollback();
}

impl Database {
    fn pooled(config: Config) -> Database {
        Database {
            inner: Arc::new(Inner {
                config,
                pool: Mutex::new(Pool { idle: Vec::new(), total: 0, waiting: 0 }),
                returned: Condvar::new(),
                closed: AtomicBool::new(false),
                lines: Mutex::new(HashMap::new()),
            }),
        }
    }

    /// Opens the pool and brings the schema up to date, each migration it runs and any wait for another's on
    /// standard out.
    pub fn open(config: Config) -> Result<Database, StoreError> {
        Database::open_with(config, &migrations::all(), &mut |line| println!("{line}"))
    }

    /// A pool on `config`'s database that migrates nothing: for reads alone.
    pub fn reader(config: Config) -> Database {
        Database::pooled(config)
    }

    /// [`Database::open`] with `migrations` (each a name and its text) for the schema's and `log` for its lines.
    pub fn open_with(
        config: Config,
        migrations: &[(&str, &str)],
        log: &mut dyn FnMut(&str),
    ) -> Result<Database, StoreError> {
        // HikariConfig.setMaximumPoolSize's check.
        if config.pool_size < 1 {
            return Err(StoreError::IllegalArgument("maxPoolSize cannot be less than 1".to_string()));
        }
        let db = Database::pooled(config);
        // Free of the socket timeout: a migration rewriting a large table, and the wait for another server's, take
        // as long as they take.
        let migrated = db.transaction(&mut |c| migrate(c, migrations, log), false, true);
        if let Err(e) = migrated {
            db.close();
            return Err(e);
        }
        Ok(db)
    }

    pub fn config(&self) -> &Config {
        &self.inner.config
    }

    /// `Database.connection()`: one of the pool's connections, auto-commit off, for work that commits and rolls back
    /// its own transactions; back to the pool when dropped, as the pool takes one back: a transaction left open rolled
    /// back, and read-only set back off.
    pub fn connection(&self) -> Result<Pooled<'_>, SqlError> {
        Ok(Pooled(self.inner.connection()?))
    }

    /// A connection of its own, outside the pool and auto-committing, named `name` in `pg_stat_activity`.
    pub fn dedicated(&self, name: &str) -> Result<Conn, SqlError> {
        self.inner.refuse_closed()?;
        let config = &self.inner.config;
        let mut c = Conn::connect(&config.target(format!("{} {name}", config.application_name))?)?;
        c.set_auto_commit(true)?;
        Ok(c)
    }

    /// Runs `work` in a read-committed transaction and commits it; on a deadlock or a serialization failure, or a
    /// connection lost before the commit was sent (so the server rolled it back), the whole transaction runs
    /// again, up to three times. Any other failure rolls back and is returned. Read committed is every
    /// connection's level already, so nothing is sent to set it.
    pub fn tx<T>(&self, mut work: impl FnMut(&mut Conn) -> Result<T, Failure>) -> Result<T, StoreError> {
        self.transaction(&mut work, false, false)
    }

    /// Runs `work` in a read-only repeatable-read transaction: every statement sees one snapshot.
    pub fn snapshot<T>(&self, mut work: impl FnMut(&mut Conn) -> Result<T, Failure>) -> Result<T, StoreError> {
        self.transaction(&mut work, true, false)
    }

    /// Runs `work` with each statement committed as it runs, one round trip each and no commit after: for one
    /// statement, which is a snapshot by itself. `work` must be idempotent: on a deadlock, a serialization failure
    /// or a lost connection it runs again from its start, up to three times, and every statement it ran before is
    /// committed by then.
    pub fn idempotent<T>(&self, mut work: impl FnMut(&mut Conn) -> Result<T, Failure>) -> Result<T, StoreError> {
        let mut attempt = 1;
        loop {
            let ran = (|| {
                let mut lease = self.inner.connection()?;
                let c = lease.conn.as_mut().expect("a lease holds its connection");
                c.set_auto_commit(true)?;
                let out = work(c);
                c.set_auto_commit(false)?;
                out
            })();
            match ran {
                Ok(t) => return Ok(t),
                Err(Failure::Sql(e))
                    if attempt < RETRIES && (e.retryable() || e.connection_lost() || self.inner.wait_again(&e)) =>
                {
                    attempt += 1;
                }
                Err(e) => return Err(e.into()),
            }
        }
    }

    /// `unbounded`: the connection's network timeout lifted for the transaction, its commit included, and put back
    /// before the connection returns to the pool.
    fn transaction<T>(
        &self,
        work: &mut dyn FnMut(&mut Conn) -> Result<T, Failure>,
        snapshot: bool,
        unbounded: bool,
    ) -> Result<T, StoreError> {
        let mut attempt = 1;
        loop {
            let mut committing = false;
            let ran = (|| {
                let mut lease = self.inner.connection()?;
                let c = lease.conn.as_mut().expect("a lease holds its connection");
                let timeout = if unbounded { Some(c.set_socket_timeout(Duration::ZERO)) } else { None };
                let out = (|| {
                    if snapshot {
                        c.update("SET TRANSACTION ISOLATION LEVEL REPEATABLE READ, READ ONLY", &[])?;
                    }
                    let t = work(c)?;
                    committing = true;
                    c.commit()?;
                    Ok(t)
                })();
                if out.is_err() {
                    rollback(c);
                }
                if let Some(timeout) = timeout {
                    c.set_socket_timeout(timeout);
                }
                out
            })();
            match ran {
                Ok(t) => return Ok(t),
                Err(Failure::Sql(e))
                    if attempt < RETRIES
                        && (e.retryable() || !committing && e.connection_lost() || self.inner.wait_again(&e)) =>
                {
                    attempt += 1;
                }
                Err(e) => return Err(e.into()),
            }
        }
    }

    /// A connection of its own for one thread's calls, named `name` in `pg_stat_activity`; each connection it
    /// opens first runs `setting` (`SET …`, the session's).
    pub fn own(&self, name: &str, setting: Option<&str>) -> Own {
        Own {
            db: self.clone(),
            name: name.to_string(),
            setting: setting.map(str::to_string),
            c: None,
            used: Instant::now(),
            opens: 0,
        }
    }

    /// The process's line `name`: one connection of its own ([`Database::own`]) that every caller naming it shares, one
    /// call at a time under its lock, so a role whose calls never wait on a row another caller's work holds takes one
    /// connection a process whatever the number of its worlds. Each call holds the lock for its whole transaction, and
    /// none holds one line's lock while taking another's. Its connection closes when the last holder lets it go, or
    /// with the database.
    pub fn line(&self, name: &str, setting: Option<&str>) -> Arc<Line> {
        let mut lines = self.inner.lines.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(line) = lines.get(name).and_then(Weak::upgrade) {
            assert_eq!(line.setting.as_deref(), setting, "line {name} asked for with another setting");
            return line;
        }
        lines.retain(|_, l| l.strong_count() > 0);
        let line = Arc::new(Line { own: Mutex::new(self.own(name, setting)), setting: setting.map(str::to_string) });
        lines.insert(name.to_string(), Arc::downgrade(&line));
        line
    }

    pub fn is_closed(&self) -> bool {
        self.inner.closed.load(Ordering::SeqCst)
    }

    pub fn close(&self) {
        self.inner.closed.store(true, Ordering::SeqCst);
        let idle = std::mem::take(&mut self.inner.pool().idle);
        self.inner.pool().total -= idle.len();
        drop(idle);
        self.inner.returned.notify_all();
        let lines: Vec<Arc<Line>> =
            self.inner.lines.lock().unwrap_or_else(|e| e.into_inner()).values().filter_map(Weak::upgrade).collect();
        for line in lines {
            line.lock().close();
        }
    }
}

/// A connection of its own that a process's callers share ([`Database::line`]).
pub struct Line {
    own: Mutex<Own>,
    setting: Option<String>,
}

impl Line {
    /// The connection, for one call or a run of calls that must see one connection.
    pub fn lock(&self) -> MutexGuard<'_, Own> {
        self.own.lock().unwrap_or_else(|e| e.into_inner())
    }
}

/// A connection of its own for one thread's calls, outside the pool, so no other work waits for it or takes it:
/// opened at its first use and again once the server ended it or it was lost, and checked before use after it has
/// been idle a while, as the pool checks its connections.
pub struct Own {
    db: Database,
    name: String,
    setting: Option<String>,
    c: Option<Conn>,
    used: Instant,
    opens: u64,
}

const IDLE: Duration = Duration::from_secs(10);

impl Own {
    /// `work` in one read-committed transaction, as [`Database::tx`] runs it.
    pub fn tx<T>(&mut self, mut work: impl FnMut(&mut Conn) -> Result<T, Failure>) -> Result<T, StoreError> {
        self.run(&mut work, false)
    }

    /// `work` with each statement committed as it runs, one round trip each. On a deadlock or a serialization
    /// failure it runs again from its start, so work of more than one statement must be idempotent; a lost
    /// connection is returned, never run again.
    pub fn auto_commit<T>(&mut self, mut work: impl FnMut(&mut Conn) -> Result<T, Failure>) -> Result<T, StoreError> {
        self.run(&mut work, true)
    }

    fn open(&mut self) -> Result<&mut Conn, SqlError> {
        if self.db.is_closed() {
            self.c = None;
            self.db.inner.refuse_closed()?;
        }
        let stale = match &mut self.c {
            Some(c) => c.is_closed() || self.used.elapsed() > IDLE && !c.is_valid(5),
            None => false,
        };
        if stale {
            self.c = None;
        }
        if self.c.is_none() {
            self.opens += 1;
            let mut c = self.db.dedicated(&self.name)?;
            if let Some(setting) = &self.setting {
                c.update(setting, &[])?;
            }
            c.set_auto_commit(false)?;
            self.c = Some(c);
        }
        Ok(self.c.as_mut().expect("opened above"))
    }

    fn run<T>(
        &mut self,
        work: &mut dyn FnMut(&mut Conn) -> Result<T, Failure>,
        auto_commit: bool,
    ) -> Result<T, StoreError> {
        let mut attempt = 1;
        loop {
            let mut committing = false;
            let ran = (|| {
                let at = self.open()?;
                at.set_auto_commit(auto_commit)?;
                let out = (|| {
                    let t = work(at)?;
                    if !auto_commit {
                        committing = true;
                        at.commit()?;
                    }
                    Ok(t)
                })();
                if out.is_err() && !auto_commit && !at.is_closed() {
                    rollback(at);
                }
                out
            })();
            self.used = Instant::now();
            if self.c.as_ref().is_some_and(Conn::is_closed) {
                self.c = None;
            }
            match ran {
                Ok(t) => return Ok(t),
                Err(Failure::Sql(e))
                    if attempt < RETRIES && (e.retryable() || !auto_commit && !committing && e.connection_lost()) =>
                {
                    attempt += 1;
                }
                Err(e) => return Err(e.into()),
            }
        }
    }

    /// How many connections this has opened. Unchanged across two calls, they ran on one connection, so on one run
    /// of the server, which a crash of it would have ended.
    pub fn opened(&self) -> u64 {
        self.opens
    }

    pub fn close(&mut self) {
        self.c = None;
    }
}

// ---- migrations ----

/// The SHA-256 of `script` in hex, its line ends read as line feeds so a checkout's line ends do not change it.
/// What a pool timeout's message holds after the pool's name, Hikari's words: a [`StoreError`] carries no flag of its
/// own, and a timeout without a SQL state is one.
const POOL_TIMEOUT: &str = " - Connection is not available, request timed out after ";

/// The SQL state a timeout takes from a failed try at a connection that had none: class 08, the connection failing.
const CONNECT_FAILED: &str = "08001";

/// `Database.poolTimeout`: whether `e` is a wait for one of the pool's connections that ran out.
pub fn pool_timeout(e: &StoreError) -> bool {
    matches!(e, StoreError::Sql { state: None, message } if message.contains(POOL_TIMEOUT))
}

/// `Database.PoolTimeout`: a call that waited `waited` for one of the pool's connections, `in_use` of its `size` in
/// use and `waiting` others waiting, as the wait ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PoolTimeout {
    pub in_use: usize,
    pub size: usize,
    pub waiting: usize,
    pub waited: Duration,
}

/// The pool's timeout `e` is, read back from its message, `waited` the time it waited; none for any other failure.
pub fn pool_timeout_of(e: &StoreError) -> Option<PoolTimeout> {
    let StoreError::Sql { state: None, message } = e else {
        return None;
    };
    let (_, rest) = message.split_once(POOL_TIMEOUT)?;
    let (waited, rest) = rest.split_once("ms (total=")?;
    let (size, rest) = rest.split_once(", active=")?;
    let (in_use, rest) = rest.split_once(", idle=")?;
    let (_, rest) = rest.split_once(", waiting=")?;
    let waiting = rest.strip_suffix(')')?;
    Some(PoolTimeout {
        in_use: in_use.parse().ok()?,
        size: size.parse().ok()?,
        waiting: waiting.parse().ok()?,
        waited: Duration::from_millis(waited.parse().ok()?),
    })
}

/// `Database.connectionLost`: whether `e` is the connection failing rather than the statement: SQL state class 08,
/// or no state; never a pool timeout.
pub fn connection_lost(e: &StoreError) -> bool {
    match e {
        StoreError::Sql { state, .. } => !pool_timeout(e) && state.as_deref().is_none_or(|s| s.starts_with("08")),
        _ => false,
    }
}

pub fn checksum(script: &str) -> String {
    hex(&Sha256::digest(script.replace("\r\n", "\n").as_bytes()))
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn seconds(start: Instant) -> String {
    format!("{:.1} s", start.elapsed().as_secs_f64())
}

/// Brings the schema in `c`'s database up to date, inside `c`'s transaction. Each migration is recorded with the
/// SHA-256 of its text; one recorded without takes this build's. A schema that holds a migration this build does
/// not have, or one whose text differs from this build's, is refused and nothing is changed.
fn migrate(c: &mut Conn, migrations: &[(&str, &str)], log: &mut dyn FnMut(&str)) -> Result<(), Failure> {
    lock(c, log)?;
    c.update(
        "CREATE TABLE IF NOT EXISTS schema_migrations (name text PRIMARY KEY, applied_at timestamptz NOT NULL DEFAULT now(), checksum text)",
        &[],
    )?;
    c.update("ALTER TABLE schema_migrations ADD COLUMN IF NOT EXISTS checksum text", &[])?;
    let mut applied: HashMap<String, Option<String>> = HashMap::new();
    for row in c.query("SELECT name, checksum FROM schema_migrations", &[])? {
        applied.insert(get::string(&row, 1)?, get::opt_string(&row, 2)?);
    }
    let mut unknown: Vec<&String> = applied.keys().filter(|name| !migrations.iter().any(|m| m.0 == *name)).collect();
    unknown.sort_by(|a, b| fastrsc_java::string::compare_to(a, b).cmp(&0));
    if !unknown.is_empty() {
        let names: Vec<&str> = unknown.iter().map(|s| s.as_str()).collect();
        return Err(schema_mismatch(format!(
            "the database's schema holds {}, which this jar does not have (its last is {}): a newer jar migrated this database, and this one would read and write its rows wrongly. Run the newer jar, or restore the database from before it.",
            names.join(", "),
            migrations.last().map_or("none", |m| m.0)
        )));
    }
    for (name, script) in migrations {
        let checksum = checksum(script);
        match applied.get(*name) {
            None => {
                log(&format!("migrating {name}"));
                let start = Instant::now();
                c.script(script)?;
                c.update(
                    "INSERT INTO schema_migrations (name, checksum) VALUES (?, ?)",
                    &[P::str(name), P::str(&checksum)],
                )?;
                log(&format!("migrated {name} in {}", seconds(start)));
            }
            Some(None) => {
                c.update(
                    "UPDATE schema_migrations SET checksum = ? WHERE name = ?",
                    &[P::str(&checksum), P::str(name)],
                )?;
            }
            Some(Some(there)) if *there != checksum => {
                return Err(schema_mismatch(format!(
                    "migration {name} was applied to the database with another text than this jar's (SHA-256 {there} there, {checksum} here): the schema is not the one this jar expects. A migration that has run is never edited; a change is a new migration."
                )));
            }
            Some(Some(_)) => {}
        }
    }
    Ok(())
}

/// Takes the migration lock for `c`'s transaction, saying so when another session holds it.
fn lock(c: &mut Conn, log: &mut dyn FnMut(&str)) -> Result<(), SqlError> {
    let rows = c.query(&format!("SELECT pg_try_advisory_xact_lock({MIGRATION_LOCK})"), &[])?;
    if get::bool(&rows[0], 1)? {
        return Ok(());
    }
    // A bigint advisory key is in pg_locks as its high half in classid, its low half in objid and objsubid 1.
    let mut holder = String::new();
    let rows = c.query(
        &format!(
            "SELECT a.application_name, a.pid FROM pg_locks l JOIN pg_stat_activity a ON a.pid = l.pid WHERE l.locktype = 'advisory' AND l.granted AND l.database = (SELECT oid FROM pg_database WHERE datname = current_database()) AND l.classid = {} AND l.objid = {} AND l.objsubid = 1",
            (MIGRATION_LOCK as u64) >> 32,
            MIGRATION_LOCK & 0xFFFF_FFFF
        ),
        &[],
    )?;
    if let Some(row) = rows.first() {
        holder = format!(", which {} (pid {}) holds", get::string(row, 1)?, get::int(row, 2)?);
    }
    log(&format!("waiting for the schema migration lock{holder}"));
    let start = Instant::now();
    c.query(&format!("SELECT pg_advisory_xact_lock({MIGRATION_LOCK})"), &[])?;
    log(&format!("took the schema migration lock after {}", seconds(start)));
    Ok(())
}

// ---- scratch databases: tests and replays ----

/// The schema's template: named by the migrations' text, so a schema with other migrations has a template of its
/// own.
pub fn template_name() -> String {
    let mut sha = Sha256::new();
    for name in MIGRATIONS {
        sha.update(name.as_bytes());
        sha.update([0]);
        sha.update(migrations::script(name).as_bytes());
        sha.update([0]);
    }
    format!("fastrsc_template_{}", hex(&sha.finalize()[..6]))
}

/// 48 bits no other process draws with this one's id: the scratch database's name ends with them.
fn scratch_bits() -> u64 {
    use std::hash::{BuildHasher, Hasher};
    let mut h = std::collections::hash_map::RandomState::new().build_hasher();
    h.write_u128(std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_nanos()));
    h.finish() & 0xFFFF_FFFF_FFFF
}

fn connect(config: &Config) -> Result<Conn, SqlError> {
    Conn::connect(&config.target(config.application_name.clone())?)
}

/// Runs `sql`, again while it fails because its database has a connection (55006): a backend whose client has
/// closed takes a moment to exit.
fn while_in_use(c: &mut Conn, sql: &str) -> Result<(), SqlError> {
    let mut attempt = 1;
    loop {
        match c.update(sql, &[]) {
            Ok(_) => return Ok(()),
            Err(e) if e.state.as_deref() == Some("55006") && attempt < 100 => attempt += 1,
            Err(e) => return Err(e),
        }
        std::thread::sleep(Duration::from_millis(50));
    }
}

/// Makes the template under another name and renames it once migrated, so a template that exists is whole; it then
/// takes no connections, which would stop a clone.
fn make_template(c: &mut Conn, server: &Config, template: &str) -> Result<(), Failure> {
    let building = format!("{template}_building");
    c.update(&format!("DROP DATABASE IF EXISTS {building} WITH (FORCE)"), &[])?;
    c.update(&format!("CREATE DATABASE {building}"), &[])?;
    let mut b = server.on_database(&building);
    b.pool_size = 1;
    b.socket_timeout = Duration::ZERO;
    {
        let mut m = connect(&b)?;
        let made = migrate(&mut m, &migrations::all(), &mut |_| {});
        match made {
            Ok(()) => m.commit()?,
            Err(e) => {
                rollback(&mut m);
                return Err(e);
            }
        }
    }
    while_in_use(c, &format!("ALTER DATABASE {building} RENAME TO {template}"))?;
    c.update(&format!("ALTER DATABASE {template} WITH IS_TEMPLATE true ALLOW_CONNECTIONS false"), &[])?;
    Ok(())
}

fn is_prefix(prefix: &str) -> bool {
    let mut chars = prefix.chars();
    chars.next().is_some_and(|c| c.is_ascii_lowercase())
        && prefix.len() <= 31
        && chars.all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_')
}

/// A new database on `server` (a config for any of its databases, usually `postgres`) holding the schema as it
/// stands and nothing else: a clone of the schema's template, which the first call on that server makes and later
/// calls share. Every sequence starts afresh, so a scratch database gives ids as a new deployment does. The new
/// database's name begins with `prefix`: lower-case letters, digits and underscores.
pub fn scratch(server: &Config, prefix: &str) -> Result<Config, StoreError> {
    if !is_prefix(prefix) {
        return Err(StoreError::IllegalState(format!("not a database name prefix: {prefix}")));
    }
    let template = template_name();
    let name = format!("{prefix}_{}_{:x}", std::process::id(), scratch_bits());
    let made = (|| -> Result<(), Failure> {
        let mut c = connect(server)?;
        c.set_auto_commit(true)?;
        c.query(&format!("SELECT pg_advisory_lock({TEMPLATE_LOCK})"), &[])?;
        let templated = (|| -> Result<(), Failure> {
            if c.query("SELECT 1 FROM pg_database WHERE datname = ?", &[P::str(&template)])?.is_empty() {
                make_template(&mut c, server, &template)?;
            }
            Ok(())
        })();
        c.query(&format!("SELECT pg_advisory_unlock({TEMPLATE_LOCK})"), &[])?;
        templated?;
        while_in_use(&mut c, &format!("CREATE DATABASE {name} TEMPLATE {template} STRATEGY {CLONE_STRATEGY}"))?;
        Ok(())
    })();
    made.map_err(StoreError::from)?;
    Ok(server.on_database(&name))
}

/// Drops `scratch`, a database [`scratch`] made on `server`, ending any connection it still has.
pub fn drop_scratch(server: &Config, scratch: &Config) -> Result<(), StoreError> {
    let dropped = (|| -> Result<(), SqlError> {
        let mut c = connect(server)?;
        c.set_auto_commit(true)?;
        c.update(&format!("DROP DATABASE IF EXISTS {} WITH (FORCE)", scratch.database), &[])?;
        Ok(())
    })();
    dropped.map_err(StoreError::from)
}
