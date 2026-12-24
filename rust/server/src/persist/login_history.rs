//! The world's login history for staff (`fastrsc.server.persist.LoginHistory`; docs/schema.md §2.2, Logs and
//! records): a row a game session, opened at the join and closed at the logout, and a row a refused login. Nothing
//! the game reads or a player sees: the game thread only hands over an event holding what it already has (the
//! login's and the final save's rows, the connection's facts). The host's writer ([`Events`]) keeps them in a queue
//! of [`CAPACITY`], drains them once a second off the game thread, works out each row's figures ([`row`]) and hands
//! the batch to the store ([`Sink`]); a full queue drops the event and counts it, and a batch the store refuses is
//! tried again until the store takes it or the writer closes.

use crate::persist::RowRef;
use std::collections::VecDeque;
use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

/// What the queue holds at most. A session's open and close each hold a character row until the drain (a few kB):
/// at a world's login rate a second's events, and in an outage of the database, when no login is answered, the
/// closes of the players online.
pub const CAPACITY: usize = 20_000;
/// The rows of one write at most.
pub const BATCH: usize = 1_000;
/// A header or name kept at most this long.
pub const MAX_TEXT: usize = 256;

/// How a session ended, as `game_session_log.logout_reason` names it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum End {
    /// The player's logout.
    Logout,
    /// Not moving past the idle limit (the movement time-out).
    Idle,
    /// No packet from the client for 30 s.
    ClientTimeout,
    /// The connection closed.
    ConnectionLost,
    /// A staff kick, here or from another world or the account tools.
    Kicked,
    Banned,
    /// Another world claimed the account's session.
    SessionLost,
    /// The server's handling of the player failed (a packet that throws, the view update, the join).
    Error,
    /// The world stopped, or it went down with the session open: its instance reaped or booted again.
    ServerStop,
    /// The world's restart countdown ran out.
    ServerRestart,
    /// A logout no path above asked for (a plugin's).
    Unknown,
}

impl End {
    pub const VALUES: [End; 11] = [
        End::Logout,
        End::Idle,
        End::ClientTimeout,
        End::ConnectionLost,
        End::Kicked,
        End::Banned,
        End::SessionLost,
        End::Error,
        End::ServerStop,
        End::ServerRestart,
        End::Unknown,
    ];

    /// The column's text.
    pub fn db(self) -> &'static str {
        match self {
            End::Logout => "logout",
            End::Idle => "idle",
            End::ClientTimeout => "client_timeout",
            End::ConnectionLost => "connection_lost",
            End::Kicked => "kicked",
            End::Banned => "banned",
            End::SessionLost => "session_lost",
            End::Error => "error",
            End::ServerStop => "server_stop",
            End::ServerRestart => "server_restart",
            End::Unknown => "unknown",
        }
    }
}

/// The connection a login came on: its address and port as the socket gives them, the transport, what a WebSocket's
/// handshake said (TLS, User-Agent, Origin, and an `X-Forwarded-For` recorded as sent, never trusted), and what the
/// client said of itself.
///
/// `family` is the protocol family the login was served as, none for a version of none. `uid` is a custom client's
/// uid (LoginPacketHandler.java:506), none for an authentic client. `hash` is a custom client's map hash from its
/// limitations, none where it sent none.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Client {
    pub ip: Option<String>,
    pub port: i32,
    pub web_socket: bool,
    pub tls: Option<bool>,
    pub user_agent: Option<String>,
    pub origin: Option<String>,
    pub forwarded_for: Option<String>,
    pub family: Option<String>,
    pub version: i32,
    pub android: bool,
    pub uid: Option<i64>,
    pub hash: Option<String>,
}

/// A session's key: its number in this boot of the world, and its login's wall ms.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Session {
    pub seq: i32,
    pub login_ms: i64,
}

/// What the history keeps of a character at a session's end: from its row, or the player's position and levels
/// alone.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Snapshot {
    pub x: i32,
    pub y: i32,
    pub combat: Option<i32>,
    pub total: i32,
    pub coins: Option<i64>,
    pub wealth: Option<i64>,
    pub played_ms: Option<i64>,
}

/// A session opened at the join; `row` is the character as the login loaded it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Opened {
    pub session: Session,
    pub character_id: i64,
    pub username: String,
    pub client: Client,
    pub reconnect: bool,
    pub response: i32,
    pub row: Option<RowRef>,
}

/// A session closed at `logout_ms`; `row` is the final save's character, or none when none was made (a lost
/// session), when `x`, `y` and `max_level` stand for it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Closed {
    pub session: Session,
    pub logout_ms: i64,
    pub end: End,
    pub detail: Option<String>,
    pub row: Option<RowRef>,
    pub x: i32,
    pub y: i32,
    pub max_level: Vec<i32>,
}

/// A login refused at `at_ms`: the name as typed, the character the login read where it read one (else 0).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Refused {
    pub at_ms: i64,
    pub name: String,
    pub character_id: i64,
    pub client: Client,
    pub reconnect: bool,
    pub response: i32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Event {
    Opened(Opened),
    Closed(Closed),
    Refused(Refused),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OpenRow {
    pub session: Session,
    pub character_id: i64,
    pub username: String,
    pub client: Client,
    pub reconnect: bool,
    pub response: i32,
    pub at: Option<Snapshot>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CloseRow {
    pub session: Session,
    pub logout_ms: i64,
    pub end: End,
    pub detail: Option<String>,
    pub at: Option<Snapshot>,
}

/// An event as the store writes it, its figures worked out.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Row {
    Open(OpenRow),
    Close(CloseRow),
    Refused(Refused),
}

/// Where the rows go: the store, which writes a batch in one transaction.
pub trait Sink: Send + Sync {
    fn write(&self, rows: &[Row]) -> Result<(), String>;
}

/// The host's writer, which takes an event from the game thread: dropped and counted in the log when its queue is
/// full or the writer closed.
pub trait Events: Send {
    fn add(&mut self, e: Event);

    /// Writes what is queued, waiting up to ten seconds, then stops.
    fn close(&mut self) {}
}

/// The history as the game thread holds it: the session numbers, and the writer when events are kept.
pub struct LoginHistory {
    events: Option<Box<dyn Events>>,
    /// The next session's number, less one.
    sessions: i32,
}

impl LoginHistory {
    /// A history that keeps nothing, for a store without its tables.
    pub fn none() -> LoginHistory {
        LoginHistory { events: None, sessions: 0 }
    }

    pub fn new(events: Box<dyn Events>) -> LoginHistory {
        LoginHistory { events: Some(events), sessions: 0 }
    }

    /// Whether events are kept.
    pub fn keeps(&self) -> bool {
        self.events.is_some()
    }

    /// The next session's key, logged in at `login_ms`. Game thread.
    pub fn next(&mut self, login_ms: i64) -> Session {
        self.sessions = self.sessions.wrapping_add(1);
        Session { seq: self.sessions, login_ms }
    }

    /// The event for the store.
    pub fn add(&mut self, e: Event) {
        if let Some(events) = &mut self.events {
            events.add(e);
        }
    }

    /// What a stop closes (GameServer.java:3330).
    pub fn close(&mut self) {
        if let Some(events) = &mut self.events {
            events.close();
        }
    }
}

/// `e` with its figures worked out, its character rows let go. `snapshot` gives a character row's position, levels,
/// coins, wealth and play time, worked out on the writer's thread.
pub fn row(e: Event, snapshot: &dyn Fn(&RowRef) -> Option<Snapshot>) -> Row {
    try_row(e, &|r| Ok(snapshot(r))).unwrap_or_else(|never: String| unreachable!("{never}"))
}

/// [`row`] with a snapshot that may throw: what it throws is the event's, which the writer drops.
pub fn try_row(e: Event, snapshot: &dyn Fn(&RowRef) -> Result<Option<Snapshot>, String>) -> Result<Row, String> {
    Ok(match e {
        Event::Opened(o) => Row::Open(OpenRow {
            session: o.session,
            character_id: o.character_id,
            username: o.username,
            client: o.client,
            reconnect: o.reconnect,
            response: o.response,
            at: match &o.row {
                Some(r) => snapshot(r)?,
                None => None,
            },
        }),
        Event::Closed(c) => Row::Close(CloseRow {
            session: c.session,
            logout_ms: c.logout_ms,
            end: c.end,
            detail: c.detail,
            at: match &c.row {
                Some(r) => snapshot(r)?,
                None => Some(Snapshot {
                    x: c.x,
                    y: c.y,
                    combat: None,
                    total: total(&c.max_level),
                    coins: None,
                    wealth: None,
                    played_ms: None,
                }),
            },
        }),
        Event::Refused(r) => Row::Refused(r),
    })
}

/// How the writer works out a character row's figures: `GameServer.historySnapshot`, on the writer's thread.
pub type SnapshotOf = Arc<dyn Fn(&RowRef) -> Result<Option<Snapshot>, String> + Send + Sync>;

/// The world's log line, from the writer's thread.
pub type Log = Arc<dyn Fn(&str) + Send + Sync>;

const PERIOD: Duration = Duration::from_secs(1);
const CLOSE_WAIT: Duration = Duration::from_secs(10);

#[derive(Default)]
struct State {
    queue: VecDeque<Event>,
    /// Events added and not yet written or dropped.
    pending: i64,
    flushing: i32,
    closing: bool,
    dropped: i64,
    done: bool,
}

struct Shared {
    state: Mutex<State>,
    wake: Condvar,
    idle: Condvar,
}

impl Shared {
    fn lock(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
    }
}

/// `LoginHistory`'s queue and thread: one thread drains the queue once a second, in batches of [`BATCH`], into the
/// store; a full queue drops the event and counts it; a batch the store refuses is tried again after a backoff of
/// one second, doubling to thirty, until the store takes it or the writer closes.
pub struct Writer {
    log: Log,
    shared: Arc<Shared>,
    thread: Option<JoinHandle<()>>,
}

impl Writer {
    pub fn new(sink: Arc<dyn Sink>, snapshot: SnapshotOf, log: Log) -> Writer {
        let shared =
            Arc::new(Shared { state: Mutex::new(State::default()), wake: Condvar::new(), idle: Condvar::new() });
        let (s, l) = (shared.clone(), log.clone());
        let run = move || run(&s, sink.as_ref(), snapshot.as_ref(), &l);
        let thread = std::thread::Builder::new().name("login history".to_string()).spawn(run).expect("a thread");
        Writer { log, shared, thread: Some(thread) }
    }

    /// Waits until every event added so far is written or dropped, the writer draining at once.
    pub fn flush(&self) {
        if self.thread.is_none() {
            return;
        }
        let mut s = self.shared.lock();
        s.flushing += 1;
        while s.pending > 0 && !s.done {
            self.shared.wake.notify_all();
            s = self.shared.idle.wait_timeout(s, Duration::from_millis(5)).unwrap_or_else(|e| e.into_inner()).0;
        }
        s.flushing -= 1;
    }
}

impl Events for Writer {
    fn add(&mut self, e: Event) {
        if self.thread.is_none() {
            return;
        }
        let mut s = self.shared.lock();
        if s.closing {
            return;
        }
        if s.queue.len() >= CAPACITY {
            s.dropped += 1;
            let n = s.dropped;
            drop(s);
            if n == 1 || n % 1_000 == 0 {
                (self.log)(&format!("login history: the queue is full, {n} events dropped"));
            }
            return;
        }
        s.pending += 1;
        s.queue.push_back(e);
    }

    fn close(&mut self) {
        let Some(thread) = self.thread.take() else { return };
        self.shared.lock().closing = true;
        self.shared.wake.notify_all();
        let until = Instant::now() + CLOSE_WAIT;
        let mut s = self.shared.lock();
        while !s.done && Instant::now() < until {
            s = self.shared.idle.wait_timeout(s, Duration::from_millis(5)).unwrap_or_else(|e| e.into_inner()).0;
        }
        let done = s.done;
        drop(s);
        if done {
            let _ = thread.join();
        }
    }
}

impl Drop for Writer {
    fn drop(&mut self) {
        Events::close(self);
    }
}

fn run(shared: &Shared, sink: &dyn Sink, snapshot: &dyn Fn(&RowRef) -> Result<Option<Snapshot>, String>, log: &Log) {
    let mut batch: Vec<Row> = Vec::with_capacity(BATCH);
    let mut backoff = Duration::from_secs(1);
    let mut next = Instant::now() + PERIOD;
    loop {
        if batch.is_empty() {
            let mut s = shared.lock();
            let now = Instant::now();
            if now < next && !s.closing && s.flushing == 0 {
                drop(shared.wake.wait_timeout(s, next - now).unwrap_or_else(|e| e.into_inner()));
                continue;
            }
            let take = s.queue.len().min(BATCH);
            let taken: Vec<Event> = s.queue.drain(..take).collect();
            let closing = s.closing;
            let empty = s.queue.is_empty();
            drop(s);
            for e in taken {
                match try_row(e, snapshot) {
                    Ok(r) => batch.push(r),
                    Err(ex) => {
                        shared.lock().pending -= 1;
                        shared.idle.notify_all();
                        log(&format!("login history: an event could not be read, dropped: {ex}"));
                    }
                }
            }
            if batch.is_empty() {
                let mut s = shared.lock();
                if closing {
                    s.done = true;
                    shared.idle.notify_all();
                    return;
                }
                next = Instant::now() + PERIOD;
                drop(shared.wake.wait_timeout(s, PERIOD).unwrap_or_else(|e| e.into_inner()));
                continue;
            }
            if empty {
                next = Instant::now() + PERIOD;
            }
        }
        match sink.write(&batch) {
            Ok(()) => {
                let mut s = shared.lock();
                s.pending -= batch.len() as i64;
                shared.idle.notify_all();
                batch.clear();
                backoff = Duration::from_secs(1);
            }
            Err(e) => {
                let mut s = shared.lock();
                if s.closing {
                    log(&format!("login history: {} events not written at close: {e}", batch.len() + s.queue.len()));
                    s.pending -= (batch.len() + s.queue.len()) as i64;
                    s.queue.clear();
                    shared.idle.notify_all();
                    batch.clear();
                    continue;
                }
                log(&format!(
                    "login history: the store refused {} events, trying again in {} ms: {e}",
                    batch.len(),
                    backoff.as_millis()
                ));
                // Closing wakes it: one more try, then the events go.
                drop(shared.wake.wait_timeout(s, backoff).unwrap_or_else(|e| e.into_inner()));
                backoff = (backoff * 2).min(Duration::from_secs(30));
            }
        }
    }
}

/// The sum of `max_level`, the total level.
pub fn total(max_level: &[i32]) -> i32 {
    max_level.iter().fold(0i32, |t, m| t.wrapping_add(*m))
}

/// `units` cut to [`MAX_TEXT`] UTF-16 units.
pub fn cut_utf16(units: &[u16]) -> &[u16] {
    &units[..units.len().min(MAX_TEXT)]
}

/// `s` cut to [`MAX_TEXT`] UTF-16 units, as the store gets it: where the cut falls inside a code point outside the
/// BMP the Java keeps its first half alone, which the driver's UTF-8 encoding writes as `?`.
pub fn cut(s: &str) -> std::borrow::Cow<'_, str> {
    let mut units = 0;
    for (at, c) in s.char_indices() {
        units += c.len_utf16();
        if units > MAX_TEXT {
            return if units - c.len_utf16() < MAX_TEXT { format!("{}?", &s[..at]).into() } else { s[..at].into() };
        }
    }
    s.into()
}
