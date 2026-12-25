//! The recorder: each thread that records registers its rings ([`thread`]); a flusher thread copies every thread's
//! always ring once a second into a compressed chunk appended to the repository (`<dir>/<yyyyMMdd-HHmmss>.frec`, a
//! file each ten minutes, the oldest deleted past the age and size kept), and a dump ([`dump`]) writes the repository's
//! recent files and every ring, the detail rings with them, into one file. A process killed outright loses at most the
//! last second of the always tier.

use crate::chunk::{self, Chunk, ThreadWords};
use crate::clock;
use crate::ring::Ring;
use crate::schema::{self, Mark, Tier};
use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicI64, AtomicPtr, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, OnceLock, PoisonError};
use std::time::{Duration, SystemTime};

/// What the recorder keeps, and where.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Settings {
    /// The repository.
    pub dir: PathBuf,
    /// Files older than this go.
    pub max_age: Duration,
    /// The oldest files go while the repository is larger.
    pub max_bytes: u64,
    /// A world's game thread's detail ring.
    pub world_detail_bytes: usize,
    /// Any other thread's detail ring.
    pub detail_bytes: usize,
    /// Each thread's always ring, flushed each second.
    pub always_bytes: usize,
}

impl Settings {
    pub fn new(dir: &Path) -> Settings {
        Settings {
            dir: dir.to_path_buf(),
            max_age: Duration::from_secs(24 * 3600),
            max_bytes: 1 << 30,
            world_detail_bytes: 8 << 20,
            detail_bytes: 256 << 10,
            always_bytes: 1 << 20,
        }
    }
}

/// A thread's rings.
pub struct Thread {
    pub tid: i32,
    pub name: String,
    pub class: String,
    pub always: Ring,
    pub detail: Ring,
    /// Where the flusher's next copy of the always ring starts.
    flushed: AtomicU64,
    /// When the thread ended, monotonic ns; 0 while it runs.
    ended: AtomicI64,
    /// Its schedstat at the flusher's last read.
    sched: Mutex<Option<[i64; 2]>>,
}

/// How many threads the fatal-signal report can reach.
pub(crate) const RAW_SLOTS: usize = 512;

static ENABLED: AtomicBool = AtomicBool::new(false);
static SETTINGS: OnceLock<Settings> = OnceLock::new();
static THREADS: Mutex<Vec<Arc<Thread>>> = Mutex::new(Vec::new());
/// The threads as the fatal-signal handler reads them, without a lock.
pub(crate) static RAW: [AtomicPtr<Thread>; RAW_SLOTS] = [const { AtomicPtr::new(std::ptr::null_mut()) }; RAW_SLOTS];
/// One flush or dump at a time.
static WRITING: Mutex<Option<Repository>> = Mutex::new(None);
static ALLOCATOR: OnceLock<fn() -> Option<[i64; 5]>> = OnceLock::new();
/// Words lost to full always rings, all threads', since the last flush.
static LOST: AtomicU64 = AtomicU64::new(0);

struct Mine(Arc<Thread>);

impl Drop for Mine {
    fn drop(&mut self) {
        self.0.ended.store(clock::mono_ns().max(1), Ordering::SeqCst);
    }
}

thread_local! {
    static ME: RefCell<Option<Mine>> = const { RefCell::new(None) };
}

/// Whether the recorder runs.
#[inline]
pub fn enabled() -> bool {
    ENABLED.load(Ordering::Relaxed)
}

pub fn settings() -> Option<&'static Settings> {
    SETTINGS.get()
}

/// The allocator's figures ([`schema::ALLOCATOR`]) for the flusher to read each second.
pub fn allocator_figures(f: fn() -> Option<[i64; 5]>) {
    let _ = ALLOCATOR.set(f);
}

/// Starts the recorder: its repository made, its flusher's thread started. Once a process.
pub fn start(s: Settings) -> Result<(), String> {
    std::fs::create_dir_all(&s.dir).map_err(|e| format!("{}: {e}", s.dir.display()))?;
    std::fs::create_dir_all(s.dir.join("dumps")).map_err(|e| format!("{}: {e}", s.dir.display()))?;
    if SETTINGS.set(s).is_err() {
        return Err("the recorder runs already".to_string());
    }
    clock::calibrate();
    crate::symbols::modules_text();
    *lock(&WRITING) = Some(Repository::default());
    ENABLED.store(true, Ordering::SeqCst);
    std::thread::Builder::new()
        .name("frec flusher".to_string())
        .spawn(|| {
            thread("frec flusher", "recorder");
            mark(Mark::Start, 0, i64::from(std::process::id()), 0);
            loop {
                std::thread::sleep(Duration::from_secs(1));
                flush();
            }
        })
        .map_err(|e| e.to_string())?;
    Ok(())
}

/// The name a running thread registered under, where it did (a world's game thread: its server's name).
pub fn registered_name(tid: i32) -> Option<String> {
    lock(&THREADS).iter().rev().find(|t| t.tid == tid && t.ended.load(Ordering::Relaxed) == 0).map(|t| t.name.clone())
}

/// The calling thread registered as `name` of `class` ("world" for a world's game thread, whose detail ring is the
/// largest), its rings new.
pub fn thread(name: &str, class: &str) {
    if !enabled() {
        return;
    }
    let Some(s) = SETTINGS.get() else { return };
    let detail = if class == "world" { s.world_detail_bytes } else { s.detail_bytes };
    // SAFETY: gettid has no preconditions.
    let tid = unsafe { libc::gettid() };
    let t = Arc::new(Thread {
        tid,
        name: name.to_string(),
        class: class.to_string(),
        always: Ring::new(s.always_bytes / 8),
        detail: Ring::new(detail / 8),
        flushed: AtomicU64::new(0),
        ended: AtomicI64::new(0),
        sched: Mutex::new(None),
    });
    {
        let mut all = lock(&THREADS);
        all.push(t.clone());
        for slot in &RAW {
            if slot.load(Ordering::Acquire).is_null() {
                slot.store(Arc::as_ptr(&t).cast_mut(), Ordering::Release);
                break;
            }
        }
    }
    let _ = ME.try_with(|m| *m.borrow_mut() = Some(Mine(t)));
}

/// An event of `kind` stamped now, from the calling thread.
#[inline]
pub fn event(kind: u16, fields: &[i64]) {
    if enabled() {
        event_at(kind, clock::stamp(), fields);
    }
}

/// An event of `kind` stamped `stamp`.
pub fn event_at(kind: u16, stamp: u64, fields: &[i64]) {
    if !enabled() {
        return;
    }
    let detail = schema::kind(kind).is_some_and(|k| k.tier == Tier::Detail);
    if !ME.try_with(|m| m.borrow().is_some()).unwrap_or(true) {
        thread(std::thread::current().name().unwrap_or("?"), "other");
    }
    let _ = ME.try_with(|m| {
        if let Some(Mine(t)) = &*m.borrow() {
            if detail { &t.detail } else { &t.always }.push(kind, stamp, fields);
        }
    });
}

/// A [`schema::MARK`].
pub fn mark(what: Mark, world: i64, a: i64, b: i64) {
    event(schema::MARK, &[what as i64, world, a, b]);
}

/// A [`schema::TEXT`] of `s`, after a mark it explains.
pub fn text(s: &str) {
    if !enabled() {
        return;
    }
    let b = s.as_bytes();
    let mut fields = vec![b.len() as i64];
    for c in b.chunks(8).take(crate::ring::MAX_EVENT - 3) {
        let mut w = [0u8; 8];
        w[..c.len()].copy_from_slice(c);
        fields.push(i64::from_le_bytes(w));
    }
    event(schema::TEXT, &fields);
}

/// A stamp to time something by, 0 with the recorder off.
#[inline]
pub fn now() -> u64 {
    if enabled() { clock::stamp() } else { 0 }
}

/// Nanoseconds since `start`, a [`now`].
#[inline]
pub fn since(start: u64) -> i64 {
    let per_ns = clock::calibration_now().per_ns;
    ((clock::stamp().wrapping_sub(start)) as f64 / per_ns) as i64
}

fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

/// The repository's file being appended to.
#[derive(Default)]
struct Repository {
    file: Option<(PathBuf, std::fs::File, i64)>,
    written: u64,
}

const ROLL_SECONDS: i64 = 600;

fn stamp_name(real_ns: i64) -> String {
    let secs = real_ns.div_euclid(1_000_000_000);
    let days = secs.div_euclid(86_400);
    let rem = secs.rem_euclid(86_400);
    let (y, m, d) = civil(days);
    format!("{y:04}{m:02}{d:02}-{:02}{:02}{:02}", rem / 3600, rem % 3600 / 60, rem % 60)
}

/// Days since the epoch as a proleptic Gregorian date (Howard Hinnant's `civil_from_days`).
pub fn civil(z: i64) -> (i64, i64, i64) {
    let z = z + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    (if m <= 2 { y + 1 } else { y }, m, d)
}

/// Each thread's schedstat: nanoseconds on a CPU, nanoseconds runnable on a run queue.
fn schedstat(tid: i32) -> Option<[i64; 2]> {
    let text = std::fs::read_to_string(format!("/proc/self/task/{tid}/schedstat")).ok()?;
    let mut f = text.split_ascii_whitespace().map(|v| v.parse::<i64>().unwrap_or(0));
    Some([f.next()?, f.next()?])
}

/// The rings' words since the last flush, each thread's; with `detail`, every detail ring whole too. With `advance`,
/// the next flush starts after them; threads ended a minute ago are let go.
fn collect(advance: bool, detail: bool) -> Vec<ThreadWords> {
    let all: Vec<Arc<Thread>> = lock(&THREADS).clone();
    let mut out = Vec::new();
    for t in &all {
        let c = t.always.copy_from(t.flushed.load(Ordering::Relaxed));
        if advance {
            t.flushed.store(c.from + c.words.len() as u64, Ordering::Relaxed);
            LOST.fetch_add(c.lost, Ordering::Relaxed);
        }
        if !c.words.is_empty() || c.lost > 0 {
            out.push(ThreadWords {
                tid: t.tid,
                name: t.name.clone(),
                class: t.class.clone(),
                detail: false,
                lost: c.lost,
                words: c.words,
            });
        }
        if detail {
            let d = t.detail.copy_from(0);
            if !d.words.is_empty() {
                out.push(ThreadWords {
                    tid: t.tid,
                    name: t.name.clone(),
                    class: t.class.clone(),
                    detail: true,
                    lost: d.lost,
                    words: d.words,
                });
            }
        }
    }
    if advance {
        let now = clock::mono_ns();
        let mut threads = lock(&THREADS);
        threads.retain(|t| {
            let ended = t.ended.load(Ordering::SeqCst);
            let keep = ended == 0 || now - ended < 60_000_000_000;
            if !keep {
                for slot in &RAW {
                    if slot.load(Ordering::Acquire) == Arc::as_ptr(t).cast_mut() {
                        slot.store(std::ptr::null_mut(), Ordering::Release);
                    }
                }
            }
            keep
        });
    }
    out
}

fn chunk_of(note: &str, threads: Vec<ThreadWords>) -> Chunk {
    Chunk {
        calibration: clock::calibrate(),
        pid: std::process::id(),
        note: note.to_string(),
        schema: schema::text(),
        modules: crate::symbols::modules_text().to_string(),
        threads,
    }
}

/// The figures the flusher records of the last second: each thread's CPU, the allocator's, the recorder's own.
fn figures(repository_bytes: u64, written: u64) {
    let all: Vec<Arc<Thread>> = lock(&THREADS).clone();
    for t in &all {
        if t.ended.load(Ordering::SeqCst) != 0 {
            continue;
        }
        let Some(now) = schedstat(t.tid) else { continue };
        let mut last = lock(&t.sched);
        if let Some(before) = *last {
            event(schema::THREAD_CPU, &[i64::from(t.tid), now[0] - before[0], now[1] - before[1]]);
        }
        *last = Some(now);
    }
    if let Some(f) = ALLOCATOR.get().and_then(|f| f()) {
        event(schema::ALLOCATOR, &f);
    }
    event(schema::RECORDER, &[LOST.swap(0, Ordering::Relaxed) as i64, written as i64, repository_bytes as i64]);
}

/// One second's chunk appended to the repository.
pub fn flush() {
    let Some(s) = SETTINGS.get() else { return };
    let mut w = lock(&WRITING);
    let Some(repo) = w.as_mut() else { return };
    figures(repository_bytes(&s.dir), repo.written);
    let threads = collect(true, false);
    let c = chunk_of("flush", threads);
    let real = c.calibration.real_ns / 1_000_000_000;
    let rolled = repo.file.as_ref().is_none_or(|(_, _, opened)| real - opened >= ROLL_SECONDS);
    if rolled {
        let path = s.dir.join(format!("{}.frec", stamp_name(c.calibration.real_ns)));
        match std::fs::OpenOptions::new().create(true).append(true).open(&path) {
            Ok(f) => repo.file = Some((path, f, real)),
            Err(e) => {
                eprintln!("frec: {}: {e}", path.display());
                return;
            }
        }
        retain(s, repo.file.as_ref().map(|(p, _, _)| p.as_path()));
    }
    let Ok(frame) = c.frame() else { return };
    if let Some((path, f, _)) = repo.file.as_mut() {
        match chunk::append(f, &frame) {
            Ok(()) => repo.written = frame.len() as u64,
            Err(e) => eprintln!("frec: {}: {e}", path.display()),
        }
    }
}

/// The repository's files, oldest first.
fn repository_files(dir: &Path) -> Vec<(PathBuf, u64, SystemTime)> {
    let mut out: Vec<(PathBuf, u64, SystemTime)> = std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|e| e.file_name().to_string_lossy().ends_with(".frec"))
        .filter_map(|e| {
            let m = e.metadata().ok()?;
            Some((e.path(), m.len(), m.modified().ok()?))
        })
        .collect();
    out.sort();
    out
}

fn repository_bytes(dir: &Path) -> u64 {
    repository_files(dir).iter().map(|f| f.1).sum()
}

/// The oldest files deleted while past the age or the size kept; never `current`.
fn retain(s: &Settings, current: Option<&Path>) {
    let files = repository_files(&s.dir);
    let mut total: u64 = files.iter().map(|f| f.1).sum();
    let now = SystemTime::now();
    for (path, bytes, modified) in files {
        if Some(path.as_path()) == current {
            continue;
        }
        let old = now.duration_since(modified).unwrap_or_default() > s.max_age;
        if old || total > s.max_bytes {
            if std::fs::remove_file(&path).is_ok() {
                total -= bytes;
            }
        } else {
            break;
        }
    }
    let mut dumps = repository_files(&s.dir.join("dumps"));
    while dumps.len() > 20 {
        let _ = std::fs::remove_file(dumps.remove(0).0);
    }
}

/// What a dump wrote.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Dumped {
    pub path: PathBuf,
    pub bytes: u64,
}

/// A dump to `path`: the repository's files written to in the last `window`, then every thread's always ring since
/// the last flush and its detail ring whole.
pub fn dump(path: &Path, window: Duration) -> Result<Dumped, String> {
    let Some(s) = SETTINGS.get() else { return Err("the recorder is off".to_string()) };
    let _one = lock(&WRITING);
    mark(Mark::Dump, 0, window.as_secs() as i64, 0);
    let mut out = Vec::new();
    let since = SystemTime::now() - window;
    for (file, _, modified) in repository_files(&s.dir) {
        if modified >= since
            && let Ok(b) = std::fs::read(&file)
        {
            out.extend_from_slice(&b);
        }
    }
    let c = chunk_of("dump", collect(false, true));
    out.extend_from_slice(&c.frame().map_err(|e| e.to_string())?);
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    }
    std::fs::write(path, &out).map_err(|e| format!("{}: {e}", path.display()))?;
    Ok(Dumped { path: path.to_path_buf(), bytes: out.len() as u64 })
}

/// A dump of the last minute into the repository's `dumps`, named for now and `why`.
pub fn dump_named(why: &str) -> Result<Dumped, String> {
    dump_named_for(why, Duration::from_secs(60))
}

/// [`dump_named`] of the last `window`; a second dump within the same second gets `-2`, `-3`, … after its stamp.
pub fn dump_named_for(why: &str, window: Duration) -> Result<Dumped, String> {
    let Some(s) = SETTINGS.get() else { return Err("the recorder is off".to_string()) };
    let stamp = stamp_name(clock::real_ns());
    let dumps = s.dir.join("dumps");
    let mut path = dumps.join(format!("{stamp}-{why}.frec"));
    let mut n = 2;
    while path.exists() {
        path = dumps.join(format!("{stamp}-{n}-{why}.frec"));
        n += 1;
    }
    dump(&path, window)
}

/// The process's stop: the last chunk flushed.
pub fn stop() {
    if enabled() {
        flush();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_date_is_named_as_the_calendar_has_it() {
        assert_eq!(stamp_name(0), "19700101-000000");
        assert_eq!(stamp_name(1_766_670_000_123_000_000), "20251225-134000");
        assert_eq!(civil(19_723), (2024, 1, 1));
    }
}
