//! `fastrsc.server.persist.GameLogWriter`: upstream's game logger (MySqlGameLogger.java), which a full queue makes
//! throw into the game: here a queue bounded in rows and in bytes whose [`GameLogWriter::add`] never fails or
//! waits, drained once a second by one thread in batches into the store, a deliberate deviation (design §2, U23).
//! A row added while the queue is full is dropped and counted, and the next batch written after drops carries one
//! generic row saying how many rows and bytes were dropped; a batch the store refuses is tried again until the
//! store takes it or the writer closes.

use super::game_log_row::{GameLogRow, Table, Value};
use std::collections::VecDeque;
use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::thread::JoinHandle;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

/// Upstream's queue holds 10,000 (MySqlGameLogger.java:37); this one a few seconds of a full world's chat.
pub const CAPACITY: usize = 100_000;
/// What the queued rows may hold, by [`bytes`]: a flood of the longest lines stops here, not at the row count.
pub const MAX_BYTES: i64 = 64 << 20;
const BATCH: usize = 1_000;
/// Upstream's logger runs every 50 ms (MySqlGameLogger.java:59); this one drains a second's rows at a time, a
/// transaction a second a world. A backlog past one batch is written without waiting.
const PERIOD: Duration = Duration::from_secs(1);
const CLOSE_WAIT: Duration = Duration::from_secs(10);

/// Where the rows go: the store, which writes a batch in one transaction.
pub trait Sink: Send + Sync {
    fn write(&self, rows: &[GameLogRow]) -> Result<(), String>;
}

/// The world's log line.
pub type Log = Arc<dyn Fn(&str) + Send + Sync>;

#[derive(Default)]
struct State {
    queue: VecDeque<GameLogRow>,
    queued_bytes: i64,
    /// Rows added and not yet written or dropped.
    pending: i64,
    /// Callers of [`GameLogWriter::flush`] waiting: while any is, the writer drains without waiting for the second.
    flushing: i32,
    closing: bool,
    dropped: i64,
    /// Rows and bytes dropped since the last marker row was written.
    dropped_rows: i64,
    dropped_bytes: i64,
    done: bool,
}

struct Shared {
    state: Mutex<State>,
    wake: Condvar,
    /// Told of every change of `pending`, for a flush waiting.
    idle: Condvar,
}

impl Shared {
    fn lock(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
    }
}

pub struct GameLogWriter {
    /// The tables `game_logs` keeps; a row of any other is dropped as it is added.
    kept: Vec<Table>,
    log: Log,
    shared: Arc<Shared>,
    thread: Option<JoinHandle<()>>,
}

impl GameLogWriter {
    /// A writer that keeps nothing, for a store without the log tables.
    pub fn none() -> GameLogWriter {
        GameLogWriter::new(None, Vec::new(), Arc::new(|_| {}))
    }

    pub fn new(sink: Option<Arc<dyn Sink>>, kept: Vec<Table>, log: Log) -> GameLogWriter {
        let shared =
            Arc::new(Shared { state: Mutex::new(State::default()), wake: Condvar::new(), idle: Condvar::new() });
        let thread = match sink {
            Some(sink) if !kept.is_empty() => {
                let (shared, log, generic) = (shared.clone(), log.clone(), kept.contains(&Table::GenericLogs));
                let run = move || run(&shared, sink.as_ref(), &log, generic);
                Some(std::thread::Builder::new().name("game logs".to_string()).spawn(run).expect("a thread"))
            }
            _ => None,
        };
        GameLogWriter { kept, log, shared, thread }
    }

    /// The row for the store; dropped when its table is not kept, and dropped and counted in the log when the queue
    /// is full or the writer closed.
    pub fn add(&self, row: GameLogRow) {
        if self.thread.is_none() || !self.kept.contains(&row.table) {
            return;
        }
        let size = bytes(&row);
        let mut s = self.shared.lock();
        if s.closing {
            return;
        }
        if s.queued_bytes + size > MAX_BYTES || s.queue.len() >= CAPACITY {
            s.dropped += 1;
            s.dropped_rows += 1;
            s.dropped_bytes += size;
            let n = s.dropped;
            drop(s);
            if n == 1 || n % 10_000 == 0 {
                (self.log)(&format!("game logs: the queue is full, {n} rows dropped"));
            }
            return;
        }
        s.queued_bytes += size;
        s.pending += 1;
        s.queue.push_back(row);
    }

    /// Waits until every row added so far is written or dropped, the writer draining at once; for tests and the
    /// final save.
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

    /// Writes what is queued, waiting up to ten seconds, then stops.
    pub fn close(&mut self) {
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

impl Drop for GameLogWriter {
    fn drop(&mut self) {
        self.close();
    }
}

impl crate::social::GameLogs for GameLogWriter {
    fn add(&mut self, row: GameLogRow) {
        GameLogWriter::add(self, row);
    }

    fn flush(&mut self) {
        GameLogWriter::flush(self);
    }

    fn close(&mut self) {
        GameLogWriter::close(self);
    }
}

fn run(shared: &Shared, sink: &dyn Sink, log: &Log, generic: bool) {
    let mut batch: Vec<GameLogRow> = Vec::with_capacity(BATCH);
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
            batch.extend(s.queue.drain(..take));
            s.queued_bytes -= batch.iter().map(bytes).sum::<i64>();
            // After drops, a generic row saying how many rows and bytes, when the generic table is kept.
            if s.dropped_rows > 0 && generic {
                let (rows, dropped) = (std::mem::take(&mut s.dropped_rows), std::mem::take(&mut s.dropped_bytes));
                s.pending += 1;
                let now = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64);
                let line = format!("game logs: the queue was full, {rows} rows of {dropped} bytes dropped");
                batch.push(GameLogRow {
                    table: Table::GenericLogs,
                    time: now,
                    actor: 0,
                    target: 0,
                    values: vec![Value::Text(line)],
                });
            }
            if batch.is_empty() {
                if s.closing {
                    s.done = true;
                    shared.idle.notify_all();
                    return;
                }
                next = Instant::now() + PERIOD;
                // A flush still waiting wakes this every few milliseconds.
                drop(shared.wake.wait_timeout(s, PERIOD).unwrap_or_else(|e| e.into_inner()));
                continue;
            }
            if s.queue.is_empty() {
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
                    log(&format!("game logs: {} rows not written at close: {e}", batch.len() + s.queue.len()));
                    s.pending -= (batch.len() + s.queue.len()) as i64;
                    s.queue.clear();
                    s.queued_bytes = 0;
                    shared.idle.notify_all();
                    batch.clear();
                    continue;
                }
                log(&format!(
                    "game logs: the store refused {} rows, trying again in {} ms: {e}",
                    batch.len(),
                    backoff.as_millis()
                ));
                // Closing wakes it: one more try, then the rows go.
                drop(shared.wake.wait_timeout(s, backoff).unwrap_or_else(|e| e.into_inner()));
                backoff = (backoff * 2).min(Duration::from_secs(30));
            }
        }
    }
}

/// A row's size as the queue counts it: its strings' characters (UTF-16 units) at two bytes, and 16 for any other
/// value or field.
pub fn bytes(row: &GameLogRow) -> i64 {
    let mut n = 48;
    for v in &row.values {
        n += match v {
            Value::Text(s) => 2 * s.encode_utf16().count() as i64,
            _ => 16,
        };
    }
    n
}
