//! A world's own log file.

use crate::model::game_world::Log;
use crate::ops::journal::{self, Level};
use fastrsc_java::string;
use std::collections::VecDeque;
use std::io::{self, BufWriter, Write};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::thread::JoinHandle;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

/// The characters the queue keeps for a disk that holds the writes: about 45,000 lines of 93, the bench's average.
pub const HELD: usize = 4 << 20;
/// How long a stop, or a reader's [`ServerLog::drain`], waits for the writer.
pub const WAIT_MS: u64 = 10_000;

/// An instant as `java.time.Instant.toString` writes it: ISO-8601 in UTC, the fraction of a second in as many
/// groups of three digits as it needs, none for a whole second.
pub fn instant(epoch_seconds: i64, nanos: u32) -> String {
    let days = epoch_seconds.div_euclid(86400);
    let second_of_day = epoch_seconds.rem_euclid(86400);
    // Days to a civil date (the proleptic Gregorian calendar), from the era's 400-year cycles.
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    let mut s = if (0..=9999).contains(&year) {
        format!("{year:04}")
    } else if year < 0 {
        format!("-{:04}", -year)
    } else {
        format!("+{year}")
    };
    let (h, m, sec) = (second_of_day / 3600, second_of_day % 3600 / 60, second_of_day % 60);
    s.push_str(&format!("-{month:02}-{day:02}T{h:02}:{m:02}:{sec:02}"));
    if nanos != 0 {
        if nanos.is_multiple_of(1_000_000) {
            s.push_str(&format!(".{:03}", nanos / 1_000_000));
        } else if nanos.is_multiple_of(1000) {
            s.push_str(&format!(".{:06}", nanos / 1000));
        } else {
            s.push_str(&format!(".{nanos:09}"));
        }
    }
    s.push('Z');
    s
}

fn now() -> String {
    match SystemTime::now().duration_since(UNIX_EPOCH) {
        Ok(d) => instant(d.as_secs() as i64, d.subsec_nanos()),
        Err(_) => instant(0, 0),
    }
}

/// A queued item: text for the file, or the writer's last item, queued by [`ServerLog::close`].
enum Item {
    Text(String),
    End,
}

/// Under the log's lock.
struct State {
    queue: VecDeque<Item>,
    /// The characters queued and not yet written.
    queued_chars: usize,
    /// The lines dropped since the last one kept.
    dropped: u64,
    /// The lines queued and the lines written, both ever.
    queued: u64,
    written: u64,
    /// Whether the log is closed to more.
    closed: bool,
    writer_ended: bool,
}

struct Shared {
    state: Mutex<State>,
    /// An item was queued.
    queued: Condvar,
    /// The writer wrote a batch, or ended.
    wrote: Condvar,
    held: usize,
    stamp: Box<dyn Fn() -> String + Send + Sync>,
}

impl Shared {
    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    fn drop_notice(&self, dropped: u64) -> String {
        format!(
            "{} {} the server log dropped {dropped} lines while the disk held its writes\n",
            (self.stamp)(),
            Level::Warn.name()
        )
    }

    fn hold(&self, state: &mut State, text: String) {
        if state.closed {
            return;
        }
        let s = if state.dropped == 0 { text } else { self.drop_notice(state.dropped) + &text };
        let length = string::length(&s);
        if state.queued_chars + length > self.held {
            state.dropped += 1;
            return;
        }
        state.dropped = 0;
        state.queued_chars += length;
        state.queued += 1;
        state.queue.push_back(Item::Text(s));
        self.queued.notify_one();
    }

    fn write(&self, mut out: BufWriter<Box<dyn Write + Send>>) {
        loop {
            let batch: Vec<Item> = {
                let mut state = self.state();
                while state.queue.is_empty() {
                    state = self.queued.wait(state).unwrap_or_else(std::sync::PoisonError::into_inner);
                }
                state.queue.drain(..).collect()
            };
            let (mut chars, mut lines, mut end) = (0, 0, false);
            for item in batch {
                match item {
                    Item::End => {
                        end = true;
                        break;
                    }
                    Item::Text(s) => {
                        let _ = out.write_all(s.as_bytes());
                        chars += string::length(&s);
                        lines += 1;
                    }
                }
            }
            if end {
                let dropped = self.state().dropped;
                if dropped > 0 {
                    let _ = out.write_all(self.drop_notice(dropped).as_bytes());
                }
            }
            let _ = out.flush();
            let mut state = self.state();
            state.queued_chars -= chars;
            state.written += lines;
            if end {
                state.writer_ended = true;
            }
            self.wrote.notify_all();
            if end {
                return;
            }
        }
    }
}

/// A world's own log file, `<logDir>/<server name>.log`: each line its instant, its level ([`journal`]) and its
/// text. Under systemd each line also goes to the journal at its priority. Host and diagnostics only: nothing in it
/// decides anything.
///
/// A thread of the log's own writes the file, so no caller, the game thread among them, waits on the disk. A line is
/// stamped and queued at its call, under the log's lock, and the writer writes the queue in that order, handing each
/// batch to the operating system as it goes: the file holds the lines in the calls' order, as one written at each
/// call did. The journal's copy is written at the call, so it keeps its place among the world's other lines on
/// standard error.
///
/// While the disk holds the writes, the queue keeps lines up to [`HELD`] characters and drops the ones past it,
/// counted; the first line kept after a drop is preceded by a line saying how many went. A stop writes every line
/// queued, waiting up to [`WAIT_MS`] for a disk that holds them. A kill of the process loses the lines queued and
/// not yet written. Neither syncs the file.
pub struct ServerLog {
    shared: Arc<Shared>,
    path: PathBuf,
    server_name: String,
    /// Whether lines go to the journal too.
    journal: bool,
    writer: Mutex<Option<JoinHandle<()>>>,
}

/// Whether lines go to the journal: under systemd, unless `FASTRSC_JOURNAL=false`.
pub fn journal_on() -> bool {
    std::env::var_os("JOURNAL_STREAM").is_some() && std::env::var("FASTRSC_JOURNAL").as_deref() != Ok("false")
}

/// The log's file for a world named `server_name`, in `log_dir`.
pub fn file(log_dir: &Path, server_name: &str) -> PathBuf {
    log_dir.join(format!("{}.log", string::trim(&string::to_lower_case(server_name)).replace(' ', "_")))
}

impl ServerLog {
    pub fn open(log_dir: &Path, server_name: &str) -> io::Result<ServerLog> {
        std::fs::create_dir_all(log_dir)?;
        let path = file(log_dir, server_name);
        let sink = std::fs::OpenOptions::new().create(true).append(true).open(&path)?;
        ServerLog::to(path, Box::new(sink), server_name, HELD, Box::new(now), journal_on())
    }

    /// A log written to `sink`, which stands for the file at `path`, keeping up to `held` characters, each line
    /// stamped by `stamp`.
    pub fn to(
        path: PathBuf,
        sink: Box<dyn Write + Send>,
        server_name: &str,
        held: usize,
        stamp: Box<dyn Fn() -> String + Send + Sync>,
        journal: bool,
    ) -> io::Result<ServerLog> {
        let shared = Arc::new(Shared {
            state: Mutex::new(State {
                queue: VecDeque::new(),
                queued_chars: 0,
                dropped: 0,
                queued: 0,
                written: 0,
                closed: false,
                writer_ended: false,
            }),
            queued: Condvar::new(),
            wrote: Condvar::new(),
            held,
            stamp,
        });
        let writing = shared.clone();
        let writer = std::thread::Builder::new()
            .name(format!("{server_name} : server log"))
            .spawn(move || writing.write(BufWriter::with_capacity(1 << 16, sink)))?;
        Ok(ServerLog { shared, path, server_name: server_name.to_string(), journal, writer: Mutex::new(Some(writer)) })
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn line(&self, text: &str) {
        let mut state = self.shared.state();
        let line = format!("{} {} {text}\n", (self.shared.stamp)(), journal::level(text).name());
        self.shared.hold(&mut state, line);
        if self.journal {
            eprintln!("{}", journal::line(&self.server_name, text));
        }
    }

    /// Text as it is, with no stamp: a failure's trace.
    pub fn trace(&self, text: &str) {
        let mut state = self.shared.state();
        self.shared.hold(&mut state, text.to_string());
    }

    /// Waits, up to [`WAIT_MS`], until every line logged so far is with the operating system, for a reader of the
    /// file. Never the game thread's: it waits on the disk.
    pub fn drain(&self) {
        let mut state = self.shared.state();
        let target = state.queued;
        let deadline = Instant::now() + Duration::from_millis(WAIT_MS);
        while state.written < target && !state.writer_ended {
            let left = deadline.saturating_duration_since(Instant::now());
            if left.is_zero() {
                break;
            }
            state = self.shared.wrote.wait_timeout(state, left).unwrap_or_else(std::sync::PoisonError::into_inner).0;
        }
    }

    /// Writes every line queued and closes the file; left open, to the process's end, by a writer the disk still
    /// holds.
    pub fn close(&self) {
        let mut state = self.shared.state();
        if state.closed {
            return;
        }
        state.closed = true;
        state.queue.push_back(Item::End);
        self.shared.queued.notify_one();
        let deadline = Instant::now() + Duration::from_millis(WAIT_MS);
        while !state.writer_ended {
            let left = deadline.saturating_duration_since(Instant::now());
            if left.is_zero() {
                return;
            }
            state = self.shared.wrote.wait_timeout(state, left).unwrap_or_else(std::sync::PoisonError::into_inner).0;
        }
        drop(state);
        if let Some(writer) = self.writer.lock().unwrap_or_else(std::sync::PoisonError::into_inner).take() {
            let _ = writer.join();
        }
    }
}

/// The world's log.
impl Log for Arc<ServerLog> {
    fn line(&self, text: &str) {
        ServerLog::line(self, text);
    }
}
