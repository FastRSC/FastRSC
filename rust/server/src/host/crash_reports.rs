//! `fastrsc.server.ops.CrashReports`: the world's crash reports: one directory each, under `crash_dir`, made whole
//! under a `.part` name and then renamed, so a report is either all there or not at all. Each holds `crash.txt` (what
//! failed, where and when), `state.txt` (the players and regions involved) and `inbound.txt` (their last packets, from
//! the inbound log's ring). Past `crash_dir_cap_mb` the oldest go. The same failure is reported at most once in
//! [`REPEAT_MS`], and any but a fail-fast at most once in [`ANY_MS`]; one written by [`CrashReports::write_now`] holds
//! `crash.txt` and the files its caller names, and is never held back.
//!
//! `crash.txt`'s `jar:` names the running executable and its SHA-256, and `java:` the Rust server's version; its
//! trace is a fault's `toString` line, or a panic's message, place and backtrace ([`Thrown`]).

use crate::ops::instant;
use fastrsc_java::io as java_io;
use std::cell::RefCell;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock, PoisonError};

/// How long the same failure, by its type and the place it was thrown at, waits before it is reported again.
pub const REPEAT_MS: i64 = 10 * 60_000;
/// How long any report but a fail-fast one waits after the last: a world failing every tick writes one a minute.
pub const ANY_MS: i64 = 60_000;
pub const PART: &str = ".part";

/// A failure as a report holds it, Java's `Throwable`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Thrown {
    /// What a repeat of it is known by: its type and the place it was thrown at, `?` where that is not known
    /// (CrashReports.java:181-187).
    pub signature: String,
    /// Its trace, as `crash.txt` ends with it.
    pub trace: String,
}

impl Thrown {
    /// A fault the engine returned: its `toString`; it carries no frames.
    pub fn fault(f: &crate::fault::Fault) -> Thrown {
        Thrown { signature: format!("{}@?", f.exception), trace: format!("{f}\n") }
    }

    /// A panic of `message`: where it was raised and its backtrace, as [`keep_panic_traces`] kept them on this
    /// thread; `?` and none where it kept none.
    pub fn panic(message: &str) -> Thrown {
        let (at, backtrace) =
            LAST_PANIC.with(|l| l.borrow_mut().take()).unwrap_or_else(|| ("?".to_string(), String::new()));
        let mut trace = format!("panicked at {at}:\n{message}\n");
        if !backtrace.is_empty() {
            trace.push_str("stack backtrace:\n");
            trace.push_str(&backtrace);
            if !backtrace.ends_with('\n') {
                trace.push('\n');
            }
        }
        Thrown { signature: format!("panic@{at}"), trace }
    }
}

thread_local! {
    /// The last panic on this thread: where it was raised and its backtrace.
    static LAST_PANIC: RefCell<Option<(String, String)>> = const { RefCell::new(None) };
}

/// From now on each panic keeps where it was raised and its backtrace for [`Thrown::panic`] on its thread, then goes
/// on to the hook before. Once a process.
pub fn keep_panic_traces() {
    static KEPT: OnceLock<()> = OnceLock::new();
    KEPT.get_or_init(|| {
        let before = std::panic::take_hook();
        std::panic::set_hook(Box::new(move |info| {
            let at = info.location().map_or_else(|| "?".to_string(), ToString::to_string);
            let backtrace = std::backtrace::Backtrace::force_capture().to_string();
            LAST_PANIC.with(|l| *l.borrow_mut() = Some((at, backtrace)));
            before(info);
        }));
    });
}

/// A file of a report: its name, and its text worked out only once the report's directory is made.
pub type File<'a> = (&'a str, Box<dyn FnOnce() -> String + 'a>);

struct Seen {
    by_signature: HashMap<String, i64>,
    last_any: i64,
}

pub struct CrashReports {
    dir: PathBuf,
    cap_bytes: i64,
    world: String,
    realm: String,
    log: Arc<dyn Fn(&str) + Send + Sync>,
    clock: Box<dyn Fn() -> i64 + Send + Sync>,
    /// One report at a time, as Java's are `synchronized`.
    seen: Mutex<Seen>,
}

impl CrashReports {
    /// Reports under `dir` within `cap_bytes`, of `world` in `realm`, stamped by `clock` (milliseconds).
    pub fn new(
        dir: &Path,
        cap_bytes: i64,
        world: &str,
        realm: &str,
        log: Arc<dyn Fn(&str) + Send + Sync>,
        clock: Box<dyn Fn() -> i64 + Send + Sync>,
    ) -> CrashReports {
        // The executable's digest worked out once now, off the game thread, so a report does not wait for it.
        let _ = std::thread::Builder::new().name("crash-reports-jar".to_string()).spawn(|| {
            executable();
        });
        CrashReports {
            dir: dir.to_path_buf(),
            cap_bytes,
            world: world.to_string(),
            realm: realm.to_string(),
            log,
            clock,
            seen: Mutex::new(Seen { by_signature: HashMap::new(), last_any: i64::MIN / 2 }),
        }
    }

    pub fn dir(&self) -> &Path {
        &self.dir
    }

    /// A report of `why`, thrown as `thrown` (or none), at `tick`, with the `state` and `inbound` texts; its path, or
    /// none where the same failure was reported within [`REPEAT_MS`] or the report could not be written (which is
    /// logged).
    pub fn write(
        &self,
        kind: &str,
        why: &str,
        thrown: Option<&Thrown>,
        tick: i64,
        state: &str,
        inbound: &str,
    ) -> Option<PathBuf> {
        let mut seen = self.seen.lock().unwrap_or_else(PoisonError::into_inner);
        let now = (self.clock)();
        let signature = thrown.map_or_else(|| why.to_string(), |t| t.signature.clone());
        let repeated = seen.by_signature.get(&signature).is_some_and(|last| now - last < REPEAT_MS);
        if repeated || kind != "fail-fast" && now - seen.last_any < ANY_MS {
            return None;
        }
        seen.by_signature.insert(signature, now);
        seen.last_any = now;
        let files: Vec<File> =
            vec![("state.txt", Box::new(|| state.to_string())), ("inbound.txt", Box::new(|| inbound.to_string()))];
        self.report(now, kind, why, thrown, tick, files)
    }

    /// A report of `why` however recent the last, its caller's to space out: `files` by name. Its path, or none where
    /// it could not be written (which is logged).
    pub fn write_now(&self, kind: &str, why: &str, files: Vec<File>) -> Option<PathBuf> {
        let _one = self.seen.lock().unwrap_or_else(PoisonError::into_inner);
        self.report((self.clock)(), kind, why, None, -1, files)
    }

    fn report(
        &self,
        now: i64,
        kind: &str,
        why: &str,
        thrown: Option<&Thrown>,
        tick: i64,
        files: Vec<File>,
    ) -> Option<PathBuf> {
        let name = format!("{}-{}-{kind}", instant::milli_stamp(now), safe(&self.world));
        let part = self.dir.join(format!("{name}{PART}"));
        let done = self.dir.join(&name);
        // Each step's failure as `Files` throws it (CrashReports.java:89-110).
        let written = (|| -> Result<(), String> {
            std::fs::create_dir_all(&part).map_err(|e| java_io::file_exception(&e, &part, None))?;
            let mut crash = String::new();
            crash.push_str(&format!("kind: {kind}\n"));
            crash.push_str(&format!("why: {why}\n"));
            crash.push_str(&format!("world: {}\n", self.world));
            crash.push_str(&format!("realm: {}\n", self.realm));
            crash.push_str(&format!("tick: {tick}\n"));
            crash.push_str(&format!("time: {}\n", instant::to_string(now)));
            crash.push_str(&format!("jar: {}\n", executable()));
            crash.push_str(&format!("java: rust {}\n", env!("CARGO_PKG_VERSION")));
            if let Some(t) = thrown {
                crash.push('\n');
                crash.push_str(&t.trace);
            }
            write_string(&part.join("crash.txt"), &crash)?;
            for (file, text) in files {
                write_string(&part.join(file), &text())?;
            }
            std::fs::rename(&part, &done).map_err(|e| java_io::file_exception(&e, &part, Some(&done)))
        })();
        if let Err(x) = written {
            (self.log)(&format!("ALERT could not write the crash report {}: {x}", part.display()));
            return None;
        }
        self.prune(&done);
        Some(done)
    }

    /// The oldest reports out until the rest are within the cap; the newest, `keep`, always stays.
    fn prune(&self, keep: &Path) {
        let pruned = (|| -> std::io::Result<()> {
            let all = list(&self.dir)?;
            let mut total: i64 = all.iter().map(|b| b.bytes).sum();
            for b in &all {
                if total <= self.cap_bytes || b.path == keep {
                    continue;
                }
                std::fs::remove_dir_all(&b.path)?;
                total -= b.bytes;
                (self.log)(&format!("crash report {} pruned: the reports are past crash_dir_cap_mb", b.path.display()));
            }
            Ok(())
        })();
        if let Err(e) = pruned {
            (self.log)(&format!("could not prune the crash reports in {}: {e}", self.dir.display()));
        }
    }
}

/// `Files.writeString(file, text, UTF_8)`: its open's failure by the file, its write's as an `IOException`.
fn write_string(file: &Path, text: &str) -> Result<(), String> {
    let mut f = std::fs::File::create(file).map_err(|e| java_io::file_exception(&e, file, None))?;
    std::io::Write::write_all(&mut f, text.as_bytes()).map_err(|e| java_io::io_exception(&e))
}

/// What a world without the test capability keeps of its failures ([`keep_reports`]).
pub struct Kept {
    pub reports: Arc<CrashReports>,
    /// The world's log on the carrier watch's, off lockstep; dropped as the world stops.
    pub unwatch: Option<super::carrier_watch::Unwatch>,
}

/// `GameServer.keepReports` (GameServer.java:1288-1312), as a world without the test capability boots: its crash
/// reports in `crash_dir`, `crashes` beside its log by default; the carrier watch off lockstep; and its inbound log,
/// on disk when `inbound_log_dir` names a directory. From now on a panic keeps its place and backtrace.
pub fn keep_reports(
    server: &mut crate::GameServer,
    settings: &super::host_settings::HostSettings,
    log: &Arc<super::server_log::ServerLog>,
) -> Result<Kept, String> {
    let server_name = server.config.game.server_name.clone();
    let realm = server.world.metrics.realm().to_string();
    let cap = i64::from(settings.crash_dir_cap_mb) * 1024 * 1024;
    let dir = settings.crash_dir.as_ref().map_or_else(|| log.path().with_file_name("crashes"), PathBuf::from);
    let line = log.clone();
    let to_log: Arc<dyn Fn(&str) + Send + Sync> = Arc::new(move |l: &str| line.line(l));
    let reports = Arc::new(CrashReports::new(
        &dir,
        cap,
        &server_name,
        &realm,
        to_log.clone(),
        Box::new(|| {
            std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis() as i64)
        }),
    ));
    keep_panic_traces();
    let unwatch = (!server.settings.lockstep)
        .then(|| super::carrier_watch::CarrierWatch::watch(to_log.clone(), reports.dir(), cap, &realm));
    let writer = match &settings.inbound_log_dir {
        None => None,
        Some(at) => {
            let header = crate::ops::inbound_records::segment(
                server.config.game.world_number,
                server.inbound_config(),
                &server_name,
                &realm,
            );
            let writer = super::inbound_log_writer::InboundLogWriter::new(
                Path::new(at),
                settings.inbound_log_mb * 1024 * 1024,
                &server_name,
                crate::game_server::INBOUND_CHUNKS,
                header,
                to_log,
            )
            .map_err(|e| format!("the inbound log's directory {at}: {e}"))?;
            Some(writer as Arc<dyn crate::ops::inbound_log::InboundWriter>)
        }
    };
    let ring = settings.inbound_ring_mb as usize * 1024 * 1024;
    server.world.inbound = Some(crate::ops::inbound_log::InboundLog::new(ring, writer));
    Ok(Kept { reports, unwatch })
}

/// `GameServer.writeCrashReport` (GameServer.java:3737-3759): on the game thread as the failure leaves the world,
/// the state of `involved` (every player for none) and of their regions, and their last packets; an alert names its
/// path. A text that cannot be worked out says why in its place.
pub fn report(
    reports: &CrashReports,
    server: &crate::GameServer,
    kind: &str,
    why: &str,
    thrown: Option<&Thrown>,
    involved: Option<&[crate::model::PlayerId]>,
    log: &dyn Fn(&str),
) {
    if let Some(inbound) = &server.world.inbound {
        inbound.flush();
    }
    let unwound = |p: Box<dyn std::any::Any + Send>| {
        p.downcast_ref::<String>()
            .cloned()
            .or_else(|| p.downcast_ref::<&str>().map(|s| s.to_string()))
            .unwrap_or_else(|| "a panic".to_string())
    };
    let state = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| server.crash_state(involved)))
        .unwrap_or_else(|p| format!("the state could not be read: {}\n", unwound(p)));
    let inbound = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| server.crash_inbound(involved)))
        .unwrap_or_else(|p| format!("the packets could not be read: {}\n", unwound(p)));
    if let Some(at) = reports.write(kind, why, thrown, server.world.tick(), &state, &inbound) {
        log(&format!("ALERT crash report written: {}", at.display()));
    }
}

/// One report on disk.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Bundle {
    pub path: PathBuf,
    pub bytes: i64,
}

/// The finished reports in `dir`, oldest first: a `.part` one, not yet whole, is none.
pub fn list(dir: &Path) -> std::io::Result<Vec<Bundle>> {
    let mut out = Vec::new();
    if !dir.is_dir() {
        return Ok(out);
    }
    let mut paths: Vec<PathBuf> = Vec::new();
    for e in std::fs::read_dir(dir)? {
        paths.push(e?.path());
    }
    // `Path`'s order on Unix, which `Stream.sorted` sorts by: the bytes of the path.
    paths.sort_by(|a, b| a.as_os_str().as_encoded_bytes().cmp(b.as_os_str().as_encoded_bytes()));
    for p in paths {
        if p.is_dir() && !p.file_name().is_some_and(|n| n.to_string_lossy().ends_with(PART)) {
            let bytes = size(&p)?;
            out.push(Bundle { path: p, bytes });
        }
    }
    Ok(out)
}

/// The bytes of the regular files under `p`, as `Files.walk` finds them.
fn size(p: &Path) -> std::io::Result<i64> {
    let meta = std::fs::symlink_metadata(p)?;
    if meta.is_file() {
        return Ok(meta.len() as i64);
    }
    if !meta.is_dir() {
        return Ok(0);
    }
    let mut n = 0;
    for e in std::fs::read_dir(p)? {
        n += size(&e?.path())?;
    }
    Ok(n)
}

/// `replaceAll("[^A-Za-z0-9_.-]", "_")`.
fn safe(s: &str) -> String {
    s.chars().map(|c| if c.is_ascii_alphanumeric() || matches!(c, '_' | '.' | '-') { c } else { '_' }).collect()
}

/// The running code: its executable's name and SHA-256, worked out once (CrashReports.java:194-224).
pub fn executable() -> String {
    static DESCRIBED: OnceLock<String> = OnceLock::new();
    DESCRIBED
        .get_or_init(|| {
            let described = (|| -> std::io::Result<String> {
                let p = std::env::current_exe()?;
                let bytes = std::fs::read(&p)?;
                let hex: String = super::sha256::digest(&bytes).iter().map(|b| format!("{b:02x}")).collect();
                let name = p.file_name().map_or_else(|| p.display().to_string(), |n| n.to_string_lossy().into_owned());
                Ok(format!("{name} sha256 {hex}"))
            })();
            described.unwrap_or_else(|e| format!("unknown: {e}"))
        })
        .clone()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicI64, Ordering};

    struct Fixture {
        dir: PathBuf,
        now: Arc<AtomicI64>,
        lines: Arc<Mutex<Vec<String>>>,
    }

    impl Fixture {
        fn new(name: &str) -> Fixture {
            let dir = std::env::temp_dir().join(format!("crash-reports-{name}-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&dir);
            Fixture { dir, now: Arc::new(AtomicI64::new(1_700_000_000_000)), lines: Arc::new(Mutex::new(Vec::new())) }
        }

        fn reports(&self, cap: i64) -> CrashReports {
            let (now, lines) = (self.now.clone(), self.lines.clone());
            CrashReports::new(
                &self.dir,
                cap,
                "kimchi",
                "coleslaw",
                Arc::new(move |l: &str| lines.lock().unwrap().push(l.to_string())),
                Box::new(move || now.load(Ordering::SeqCst)),
            )
        }
    }

    impl Drop for Fixture {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.dir);
        }
    }

    fn boom() -> Thrown {
        Thrown::fault(&crate::fault::Fault::illegal_state("boom"))
    }

    #[test]
    fn a_report_is_written_whole_under_its_own_name() {
        let f = Fixture::new("whole");
        let at = f.reports(1 << 20).write("fail-fast", "a bug", Some(&boom()), 42, "the state\n", "the packets\n");
        let at = at.expect("written");
        assert!(!at.file_name().unwrap().to_string_lossy().ends_with(PART));
        let crash = std::fs::read_to_string(at.join("crash.txt")).unwrap();
        for wanted in
            ["why: a bug", "world: kimchi", "realm: coleslaw", "tick: 42", "jar: ", "IllegalStateException: boom"]
        {
            assert!(crash.contains(wanted), "{wanted} in {crash}");
        }
        assert_eq!(std::fs::read_to_string(at.join("state.txt")).unwrap(), "the state\n");
        assert_eq!(std::fs::read_to_string(at.join("inbound.txt")).unwrap(), "the packets\n");
        let left: Vec<PathBuf> = std::fs::read_dir(&f.dir).unwrap().map(|e| e.unwrap().path()).collect();
        assert_eq!(left, vec![at], "nothing left part made");
    }

    /// CrashReports.java:109-110: a report that cannot be written is told as `Files` threw.
    #[test]
    fn a_report_that_cannot_be_written_is_told_as_java_throws() {
        let f = Fixture::new("unwritable");
        std::fs::write(&f.dir, "a file where the reports go").unwrap();
        assert!(f.reports(1 << 20).write("fail-fast", "a bug", None, 1, "", "").is_none());
        let part = f.dir.join(format!("20231114-221320-000-kimchi-fail-fast{PART}"));
        assert_eq!(
            *f.lines.lock().unwrap(),
            [format!(
                "ALERT could not write the crash report {}: java.nio.file.FileSystemException: {}: Not a directory",
                part.display(),
                part.display()
            )]
        );
        let _ = std::fs::remove_file(&f.dir);
    }

    #[test]
    fn the_same_failure_is_reported_once_in_ten_minutes() {
        let f = Fixture::new("repeat");
        let r = f.reports(1 << 20);
        let e = boom();
        let other = Thrown::fault(&crate::fault::Fault::illegal_argument("other"));
        assert!(r.write("tick-exception", "a tick", Some(&e), 1, "", "").is_some());
        f.now.fetch_add(1_000, Ordering::SeqCst);
        assert!(r.write("tick-exception", "a tick", Some(&e), 2, "", "").is_none());
        assert!(r.write("tick-exception", "another", Some(&other), 2, "", "").is_none(), "one a minute");
        assert!(r.write("fail-fast", "a bug", Some(&other), 2, "", "").is_some(), "a fail-fast always");
        f.now.fetch_add(REPEAT_MS, Ordering::SeqCst);
        assert!(r.write("tick-exception", "a tick", Some(&e), 3, "", "").is_some());
        assert_eq!(list(&f.dir).unwrap().len(), 3);
    }

    #[test]
    fn past_the_cap_the_oldest_go_and_the_newest_stays() {
        let f = Fixture::new("cap");
        let big = "x".repeat(4_000);
        let r = f.reports(10_000);
        let mut written = Vec::new();
        for i in 0..5 {
            f.now.fetch_add(1_000, Ordering::SeqCst);
            written.push(r.write("fail-fast", &format!("bug {i}"), None, i, &big, "").unwrap());
        }
        let left = list(&f.dir).unwrap();
        let total: i64 = left.iter().map(|b| b.bytes).sum();
        assert!(total <= 10_000, "within the cap: {total}");
        assert_eq!(&left.last().unwrap().path, written.last().unwrap(), "the newest kept");
        assert!(!written[0].exists(), "the oldest pruned");
        assert!(f.lines.lock().unwrap().iter().any(|l| l.contains("pruned")));
    }

    #[test]
    fn a_part_made_report_is_not_listed() {
        let f = Fixture::new("part");
        std::fs::create_dir_all(f.dir.join(format!("20260101-000000-000-kimchi-fail-fast{PART}"))).unwrap();
        assert_eq!(list(&f.dir).unwrap(), vec![]);
    }

    #[test]
    fn a_panic_keeps_where_it_was_raised() {
        keep_panic_traces();
        let caught = std::panic::catch_unwind(|| panic!("a bug"));
        assert!(caught.is_err());
        let t = Thrown::panic("a bug");
        assert!(t.signature.starts_with("panic@") && t.signature.contains("crash_reports.rs"), "{}", t.signature);
        assert!(t.trace.starts_with("panicked at ") && t.trace.contains("\na bug\n"), "{}", t.trace);
    }
}
