//! `Backend`: the admin module as the website reaches it: the deployment the operator's tools open ([`Operator`]),
//! opened once the database answers and asked again every [`RETRY_NANOS`] until it does, so the website serves its
//! map with the database down from its start on. Once a call finds the database out of reach, calls fail at once for
//! [`RETRY_NANOS`], and then one call at a time tries it again until one gets through, so an outage costs a viewer no
//! wait on the pool's timeout but the first. A call that times out waiting for one of the pool's connections, every
//! one in use, fails alone and at once ([`Unavailable::busy`]), and is logged, at most a line a [`BUSY_LINE_NANOS`]:
//!
//! ```text
//! database pool busy: 4 of 4 in use, 3 waiting; GET /api/site gave up after 2000 ms; longest call 8412 ms,
//! GET /api/hiscores/{realm} on http-nio-…-exec-3; 5 more since the last line
//! ```
//!
//! Its longest call is the oldest other call in progress, a request's by its route ([`slow_requests::route`]),
//! another's by its thread alone. Thread-safe.

use std::collections::HashMap;
use std::fmt;
use std::sync::atomic::{AtomicBool, AtomicI64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, PoisonError, RwLock};
use std::thread::ThreadId;
use std::time::{Duration, Instant};

use fastrsc_admin::accounts;
use fastrsc_admin::operator::{OpenError, Operator};
use fastrsc_backbone::database::{self, PoolTimeout};
use fastrsc_server::persist::StoreError;

use crate::slow_requests;
use crate::timer::Timer;

/// How long calls fail at once after one found the database out of reach, and between tries to open it.
pub const RETRY_NANOS: i64 = 5_000_000_000;

/// The most often a busy pool is logged.
pub const BUSY_LINE_NANOS: i64 = 1_000_000_000;

/// Opens the deployment; fails as [`Operator::open`] does.
pub type Opener = Box<dyn Fn() -> Result<Operator, OpenError> + Send + Sync>;
/// Told the deployment once it opens, on the thread that opened it.
pub type Opened = Box<dyn Fn(&Operator) + Send + Sync>;
pub type Log = Box<dyn Fn(&str) + Send + Sync>;
/// `LongSupplier` of nanoseconds.
pub type Nanos = Arc<dyn Fn() -> i64 + Send + Sync>;

/// `Backend.Unavailable`: the database cannot be reached now: not yet, or not since a call found it out of reach;
/// `busy` for `Backend.Busy`: the database answers, and the call timed out waiting for one of the pool's
/// connections, all in use.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Unavailable {
    pub message: &'static str,
    pub busy: bool,
    pub cause: Option<StoreError>,
}

impl Unavailable {
    pub fn new(message: &'static str, cause: Option<StoreError>) -> Unavailable {
        Unavailable { message, busy: false, cause }
    }

    fn busy(cause: StoreError) -> Unavailable {
        Unavailable { message: "the database's connections are all in use", busy: true, cause: Some(cause) }
    }
}

impl fmt::Display for Unavailable {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.message)
    }
}

/// What [`Backend::call`] fails with: the database unavailable, or the work's own failure.
#[derive(Clone, Debug, PartialEq)]
pub enum CallError<E> {
    Unavailable(Unavailable),
    Failed(E),
}

impl<E> From<Unavailable> for CallError<E> {
    fn from(u: Unavailable) -> CallError<E> {
        CallError::Unavailable(u)
    }
}

/// A work's failure that may be the store's `Database.DatabaseException`, which [`Backend::call`] reads.
pub trait DatabaseFailure {
    /// The `DatabaseException` this is; none for any other failure.
    fn database(&self) -> Option<StoreError>;
}

impl DatabaseFailure for StoreError {
    fn database(&self) -> Option<StoreError> {
        matches!(self, StoreError::Sql { .. }).then(|| self.clone())
    }
}

impl DatabaseFailure for accounts::Error {
    fn database(&self) -> Option<StoreError> {
        match self {
            accounts::Error::Store(e) => e.database(),
            // A `SQLException` the transaction let out is the `DatabaseException` it throws.
            accounts::Error::Sql(e) => Some(e.clone().into()),
            _ => None,
        }
    }
}

/// `Backend.Refused`: the database answered, and refused the deployment: a wrong password, a schema newer than this
/// build.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Refused(pub OpenError);

impl fmt::Display for Refused {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&message(&self.0))
    }
}

/// A call in progress: its request's route, or its thread's name, its thread's name, and when it began.
struct Call {
    by: String,
    thread: String,
    since: Instant,
}

pub struct Backend {
    opener: Opener,
    opened: Opened,
    log: Log,
    busy_log: Log,
    nanos: Nanos,
    calls: Mutex<HashMap<ThreadId, Call>>,
    next_busy_line: AtomicI64,
    busy_unlogged: AtomicUsize,
    operator: RwLock<Option<Arc<Operator>>>,
    /// `open` and `close`'s monitor.
    monitor: Mutex<()>,
    down: AtomicBool,
    retry_at: AtomicI64,
    tripped_at: AtomicI64,
    trying: AtomicBool,
    closed: AtomicBool,
}

/// `getMessage()` of what `Operator.open` threw: a database failure's own message.
fn message(e: &OpenError) -> String {
    match &e.1 {
        Some(db) => db.message(),
        None => e.0.clone(),
    }
}

/// The current thread's name, as `Thread.getName` gives it.
fn thread_name() -> String {
    std::thread::current().name().unwrap_or("<unnamed>").to_string()
}

impl Backend {
    /// `opened` is told the deployment once it opens, on the thread that opened it; `busy_log` each line of a busy
    /// pool.
    pub fn new(opener: Opener, opened: Opened, log: Log, busy_log: Log, nanos: Nanos) -> Backend {
        let now = nanos();
        Backend {
            opener,
            opened,
            log,
            busy_log,
            nanos,
            calls: Mutex::new(HashMap::new()),
            next_busy_line: AtomicI64::new(now),
            busy_unlogged: AtomicUsize::new(0),
            operator: RwLock::new(None),
            monitor: Mutex::new(()),
            down: AtomicBool::new(false),
            retry_at: AtomicI64::new(0),
            tripped_at: AtomicI64::new(0),
            trying: AtomicBool::new(false),
            closed: AtomicBool::new(false),
        }
    }

    fn now(&self) -> i64 {
        (self.nanos)()
    }

    fn operator(&self) -> Option<Arc<Operator>> {
        self.operator.read().unwrap_or_else(PoisonError::into_inner).clone()
    }

    /// Opens the deployment now; when the database cannot be reached, or cannot serve yet, again every
    /// [`RETRY_NANOS`] on `timer` until it opens. Refused when the first try's database refused the deployment.
    pub fn start(self: &Arc<Self>, timer: &Timer) -> Result<(), Refused> {
        if let Err(e) = self.open() {
            if !passing_open(&e) {
                return Err(Refused(e));
            }
            (self.log)(&format!(
                "the database is out of reach ({}): the map is served without it, and the database asked again every {} s",
                message(&e),
                RETRY_NANOS / 1_000_000_000
            ));
            self.schedule_retry(timer);
        }
        Ok(())
    }

    fn schedule_retry(self: &Arc<Self>, timer: &Timer) {
        let (me, t) = (self.clone(), timer.clone());
        timer.schedule(Duration::from_nanos(RETRY_NANOS as u64), move || me.retry(&t));
    }

    fn retry(self: &Arc<Self>, timer: &Timer) {
        if self.closed.load(Ordering::SeqCst) {
            return;
        }
        match self.open() {
            Ok(()) => (self.log)("the database answers: accounts and logins are served"),
            Err(e) => {
                if !passing_open(&e) {
                    (self.log)(&format!("the deployment could not be opened, and is tried again: {}", e.java_string()));
                }
                self.schedule_retry(timer);
            }
        }
    }

    fn open(&self) -> Result<(), OpenError> {
        let _monitor = self.monitor.lock().unwrap_or_else(PoisonError::into_inner);
        if self.operator().is_some() || self.closed.load(Ordering::SeqCst) {
            return Ok(());
        }
        let op = Arc::new((self.opener)()?);
        *self.operator.write().unwrap_or_else(PoisonError::into_inner) = Some(op.clone());
        (self.opened)(&op);
        Ok(())
    }

    /// Whether a call would be made now: the deployment is open, and no call found the database out of reach in the
    /// last [`RETRY_NANOS`].
    pub fn available(&self) -> bool {
        self.operator().is_some()
            && (!self.down.load(Ordering::SeqCst) || self.now() - self.retry_at.load(Ordering::SeqCst) >= 0)
    }

    /// `work` on the deployment. Fails [`Unavailable`] without running it while the deployment is not open or calls
    /// are failing at once, and in place of the failure of a call that finds the database out of reach; busy in place
    /// of a call's timeout on the pool, which leaves the calls after it to run.
    pub fn call<T, E: DatabaseFailure>(&self, work: impl FnOnce(&Operator) -> Result<T, E>) -> Result<T, CallError<E>> {
        let Some(op) = self.operator() else {
            return Err(Unavailable::new("the database has not answered since the website started", None).into());
        };
        let mut probe = false;
        let started = self.now();
        if self.down.load(Ordering::SeqCst) {
            if self.now() - self.retry_at.load(Ordering::SeqCst) < 0
                || self.trying.compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst).is_err()
            {
                return Err(Unavailable::new("the database was out of reach moments ago", None).into());
            }
            probe = true;
        }
        let called = Instant::now();
        let me = std::thread::current().id();
        let thread = thread_name();
        let by = slow_requests::route().unwrap_or_else(|| thread.clone());
        let outer = self.lock_calls().insert(me, Call { by, thread, since: called });
        let _finally = Finally { backend: self, me, outer: Some(outer), called, probe };
        match work(&op) {
            Ok(t) => {
                // A call begun before the last failure says nothing of the database since.
                if probe || started - self.tripped_at.load(Ordering::SeqCst) > 0 {
                    self.down.store(false, Ordering::SeqCst);
                }
                Ok(t)
            }
            Err(e) => {
                let Some(db) = e.database() else {
                    return Err(CallError::Failed(e));
                };
                if let Some(timeout) = database::pool_timeout_of(&db) {
                    // `PoolTimeout.waited`: the pool's timeout, as configured.
                    let timeout = PoolTimeout { waited: op.config().database.connect_timeout, ..timeout };
                    self.busy(timeout, me);
                    return Err(Unavailable::busy(db).into());
                }
                if passing(&db) {
                    let now = self.now();
                    self.tripped_at.store(now, Ordering::SeqCst);
                    self.retry_at.store(now + RETRY_NANOS, Ordering::SeqCst);
                    self.down.store(true, Ordering::SeqCst);
                    return Err(Unavailable::new("the database is out of reach", Some(db)).into());
                }
                Err(CallError::Failed(e))
            }
        }
    }

    fn lock_calls(&self) -> std::sync::MutexGuard<'_, HashMap<ThreadId, Call>> {
        self.calls.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Logs the pool's timeout of `me`'s call, unless a line went less than [`BUSY_LINE_NANOS`] ago.
    fn busy(&self, timeout: PoolTimeout, me: ThreadId) {
        let now = self.now();
        let next = self.next_busy_line.load(Ordering::SeqCst);
        if now - next < 0
            || self
                .next_busy_line
                .compare_exchange(next, now + BUSY_LINE_NANOS, Ordering::SeqCst, Ordering::SeqCst)
                .is_err()
        {
            self.busy_unlogged.fetch_add(1, Ordering::SeqCst);
            return;
        }
        let calls = self.lock_calls();
        let mut s = format!(
            "database pool busy: {} of {} in use, {} waiting; {} gave up after {} ms",
            timeout.in_use,
            timeout.size,
            timeout.waiting,
            calls.get(&me).map_or("", |c| c.by.as_str()),
            timeout.waited.as_millis()
        );
        let mut longest: Option<&Call> = None;
        for (thread, c) in calls.iter() {
            if *thread != me && longest.is_none_or(|l| c.since < l.since) {
                longest = Some(c);
            }
        }
        if let Some(l) = longest {
            s.push_str(&format!("; longest call {} ms, {}", l.since.elapsed().as_millis(), l.by));
            if l.by != l.thread {
                s.push_str(&format!(" on {}", l.thread));
            }
        }
        drop(calls);
        let more = self.busy_unlogged.swap(0, Ordering::SeqCst);
        if more > 0 {
            s.push_str(&format!("; {more} more since the last line"));
        }
        (self.busy_log)(&s);
    }

    pub fn close(&self) {
        let _monitor = self.monitor.lock().unwrap_or_else(PoisonError::into_inner);
        self.closed.store(true, Ordering::SeqCst);
        let op = self.operator.write().unwrap_or_else(PoisonError::into_inner).take();
        if let Some(op) = op {
            op.close();
        }
    }
}

/// `call`'s `finally`: the call's database time counted, the thread's call put back as it was, the probe let go.
struct Finally<'a> {
    backend: &'a Backend,
    me: ThreadId,
    outer: Option<Option<Call>>,
    called: Instant,
    probe: bool,
}

impl Drop for Finally<'_> {
    fn drop(&mut self) {
        slow_requests::database(self.called.elapsed().as_nanos() as i64);
        let mut calls = self.backend.lock_calls();
        match self.outer.take().flatten() {
            None => {
                calls.remove(&self.me);
            }
            Some(outer) => {
                calls.insert(self.me, outer);
            }
        }
        drop(calls);
        if self.probe {
            self.backend.trying.store(false, Ordering::SeqCst);
        }
    }
}

/// `Backend.passing`: whether `e` is the database out of reach or not serving yet: its connection lost, or a server
/// starting, shutting down or out of connections (SQL state classes 57P and 53).
pub fn passing(e: &StoreError) -> bool {
    if database::connection_lost(e) {
        return true;
    }
    matches!(e.state(), Some(s) if s.starts_with("57P") || s.starts_with("53"))
}

/// [`passing`] of what `Operator.open` threw: a database failure's alone.
fn passing_open(e: &OpenError) -> bool {
    e.1.as_ref().is_some_and(passing)
}
