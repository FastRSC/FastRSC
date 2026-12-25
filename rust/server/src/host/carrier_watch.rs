//! `fastrsc.server.ops.CarrierWatch`: whether this process's network shards run, watched from a thread of its own:
//! once a second it hands each shard a task, and writes a byte to a loopback socket that a task on each shard reads,
//! so a wake through the shard's I/O driver is seen too. Past [`STALL_SECONDS`] that the oldest of them has waited
//! unrun, or unread, a shard and every connection on it has stalled: an ALERT in each world's log, and a report of its
//! own holding every thread's state, once a stall; and a line when they run again. One per process, whichever world
//! starts it first; each world adds its log while it runs.
//!
//! Java's watches the JVM's virtual-thread carriers and dumps every thread's stack; the shards
//! ([`fastrsc_net::shard`]) are what the Rust server's network runs on, and `threads.json` holds each thread's name
//! and state from `/proc/self/task`. Its report is named for the world `jvm`, `<time>-jvm-carriers-stalled`, as CarrierWatch.java:63 names it.

use super::crash_reports::CrashReports;
use crate::ops::exposition::Exposition;
use std::collections::VecDeque;
use std::io::Write;
use std::net::{Ipv4Addr, TcpListener, TcpStream};
use std::path::Path;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, OnceLock, PoisonError, Weak};
use std::time::{Duration, Instant};

pub const STALL_SECONDS: i64 = 5;
pub const ROUND_NANOS: i64 = 1_000_000_000;
pub const THREADS: &str = "threads.json";
const SECOND: i64 = 1_000_000_000;

/// A round's task: run, or dropped unrun once its carrier has stopped, it counts as run.
pub type Task = Box<dyn FnOnce() + Send>;

/// What the watch hands its rounds to.
pub trait Carriers: Send + Sync {
    /// A task from `task` to each carrier there is now.
    fn each(&self, task: &mut dyn FnMut() -> Task);

    /// How long, in nanoseconds at `now`, the oldest byte written to a loopback and not yet read has waited; 0 for
    /// none.
    fn unread(&self, _now: i64) -> i64 {
        0
    }

    /// A byte to each loopback, written at `now`.
    fn poke(&self, _now: i64) {}
}

fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

struct Rounds {
    last_round: i64,
    rounded: bool,
    stalled: bool,
    stalled_since: i64,
    sent: u64,
}

/// A world's log, as the watch tells it.
type Log = Arc<dyn Fn(&str) + Send + Sync>;

pub struct CarrierWatch {
    logs: Mutex<Vec<(u64, Log)>>,
    logs_added: AtomicU64,
    clock: Box<dyn Fn() -> i64 + Send + Sync>,
    carriers: Box<dyn Carriers>,
    reports: CrashReports,
    dump: Box<dyn Fn() -> String + Send + Sync>,
    /// The tasks handed and not yet run, oldest first: each its number and when it was handed.
    unrun: Arc<Mutex<VecDeque<(u64, i64)>>>,
    rounds: Mutex<Rounds>,
    /// `f64` bits.
    stalled_seconds: AtomicU64,
}

/// Takes a world's log off the watch's when dropped.
pub struct Unwatch {
    watch: Arc<CarrierWatch>,
    id: u64,
}

impl Drop for Unwatch {
    fn drop(&mut self) {
        lock(&self.watch.logs).retain(|(id, _)| *id != self.id);
    }
}

impl CarrierWatch {
    /// Rounds timed by `clock` (nanoseconds) on `carriers`; reports to `dir`, under the cap `cap_bytes`, stamped by
    /// `wall_clock` (milliseconds), `dump` worked out only for a report written.
    pub fn new(
        clock: Box<dyn Fn() -> i64 + Send + Sync>,
        wall_clock: Box<dyn Fn() -> i64 + Send + Sync>,
        carriers: Box<dyn Carriers>,
        dir: &Path,
        cap_bytes: i64,
        realm: &str,
        dump: Box<dyn Fn() -> String + Send + Sync>,
    ) -> Arc<CarrierWatch> {
        Arc::new_cyclic(|me: &Weak<CarrierWatch>| {
            let me = me.clone();
            let log = Arc::new(move |l: &str| {
                if let Some(w) = me.upgrade() {
                    w.line(l);
                }
            });
            CarrierWatch {
                logs: Mutex::new(Vec::new()),
                logs_added: AtomicU64::new(0),
                clock,
                carriers,
                reports: CrashReports::new(dir, cap_bytes, "jvm", realm, log, wall_clock),
                dump,
                unrun: Arc::new(Mutex::new(VecDeque::new())),
                rounds: Mutex::new(Rounds { last_round: 0, rounded: false, stalled: false, stalled_since: 0, sent: 0 }),
                stalled_seconds: AtomicU64::new(0f64.to_bits()),
            }
        })
    }

    /// Watches from now on, `log` told of a stall until the returned [`Unwatch`] is dropped; the watch, when it
    /// starts here, writes its reports to `dir` under the cap `cap_bytes`.
    pub fn watch(log: Log, dir: &Path, cap_bytes: i64, realm: &str) -> Unwatch {
        static RUNNING: OnceLock<Arc<CarrierWatch>> = OnceLock::new();
        let w = RUNNING.get_or_init(|| {
            let from = Instant::now();
            let w = CarrierWatch::new(
                Box::new(move || from.elapsed().as_nanos() as i64),
                Box::new(|| {
                    std::time::SystemTime::now()
                        .duration_since(std::time::UNIX_EPOCH)
                        .map_or(0, |d| d.as_millis() as i64)
                }),
                Box::new(Shards::default()),
                dir,
                cap_bytes,
                realm,
                Box::new(thread_dump),
            );
            w.start();
            w
        });
        w.add(log)
    }

    /// `log` told of a stall until the returned [`Unwatch`] is dropped.
    pub fn add(self: &Arc<Self>, log: Log) -> Unwatch {
        let id = self.logs_added.fetch_add(1, Ordering::SeqCst);
        lock(&self.logs).push((id, log));
        Unwatch { watch: self.clone(), id }
    }

    fn start(self: &Arc<Self>) {
        crate::ops::metrics::add(Arc::new(Gauge(self.clone())));
        let w = self.clone();
        let started = std::thread::Builder::new().name("carrier watch".to_string()).spawn(move || {
            loop {
                std::thread::sleep(Duration::from_nanos(ROUND_NANOS as u64));
                w.round();
            }
        });
        if let Err(e) = started {
            self.line(&format!("carrier watch: no thread of its own, not watching: {e}"));
        }
    }

    /// The seconds the oldest task handed, or byte written, has waited.
    pub fn stalled_seconds(&self) -> f64 {
        f64::from_bits(self.stalled_seconds.load(Ordering::SeqCst))
    }

    /// The tasks and bytes sent so far judged, then one more of each sent. The watch's thread (CarrierWatch.java:129-163).
    pub fn round(&self) {
        let mut r = lock(&self.rounds);
        let now = (self.clock)();
        // A round this late means the watch itself was held (a pause of the whole process, or of this thread): what
        // it sent before may not have had a shard's moment since, so it is judged next round.
        let late = r.rounded && now - r.last_round > 2 * ROUND_NANOS;
        r.last_round = now;
        r.rounded = true;
        let not_run = lock(&self.unrun).front().map_or(0, |(_, at)| now - at);
        let not_read = self.carriers.unread(now);
        let since = not_run.max(not_read);
        self.stalled_seconds.store((since as f64 / 1e9).to_bits(), Ordering::SeqCst);
        let stall = STALL_SECONDS * SECOND;
        if since > stall && !r.stalled && !late {
            r.stalled = true;
            r.stalled_since = now - since;
            self.alert(not_run > stall, since);
        } else if since < 2 * SECOND && r.stalled {
            r.stalled = false;
            self.line(&format!("virtual threads run again after {} s", (now - r.stalled_since) / SECOND));
        }
        let unrun = self.unrun.clone();
        let sent = &mut r.sent;
        self.carriers.each(&mut || {
            *sent += 1;
            let id = *sent;
            lock(&unrun).push_back((id, now));
            let unrun = unrun.clone();
            Box::new(move || lock(&unrun).retain(|(x, _)| *x != id))
        });
        self.carriers.poke(now);
    }

    /// Its lines are Java's (CarrierWatch.java:167-172), which the operator's alerts match (docs/deploy.md): a shard
    /// is what a virtual thread's carrier is there, and its I/O driver the poller.
    fn alert(&self, scheduler: bool, since: i64) {
        let what =
            if scheduler { "virtual threads have not run" } else { "the I/O poller has woken no virtual thread" };
        let why = format!("{what} for {} s: the network, the feeds and the store wait for them", since / SECOND);
        let report = self.reports.write_now("carriers-stalled", &why, vec![(THREADS, Box::new(&self.dump))]);
        self.line(&match report {
            Some(at) => format!("ALERT {why}; every thread's stack in {}", at.join(THREADS).display()),
            None => format!("ALERT {why}; the report could not be written"),
        });
    }

    fn line(&self, text: &str) {
        let logs: Vec<_> = lock(&self.logs).iter().map(|(_, l)| l.clone()).collect();
        for l in logs {
            l(text);
        }
    }
}

/// `fastrsc_virtual_threads_stalled_seconds`, the name Java's watch exposes.
struct Gauge(Arc<CarrierWatch>);

impl crate::ops::metrics::Source for Gauge {
    fn write(&self, out: &mut Exposition) {
        out.gauge(
            "fastrsc_virtual_threads_stalled_seconds",
            "Seconds the oldest virtual thread the carrier watch started, or loopback byte it wrote, has waited to run or be read.",
            &[],
            self.0.stalled_seconds(),
        );
    }
}

/// Runs its task when dropped: run on its shard, or dropped unrun as the shard stops.
struct OnDrop(Option<Task>);

impl Drop for OnDrop {
    fn drop(&mut self) {
        if let Some(t) = self.0.take() {
            t();
        }
    }
}

/// One shard's loopback: the shard it reads on, the end the watch writes, the bytes written and not yet read.
struct Probe {
    shard: Weak<fastrsc_net::shard::Shard>,
    write: TcpStream,
    unread: Arc<Mutex<VecDeque<i64>>>,
    polling: Arc<AtomicBool>,
}

/// The network's shards, while a transport holds them.
#[derive(Default)]
struct Shards {
    probes: Mutex<Vec<Option<Probe>>>,
}

impl Shards {
    /// Each shard once: the next `count` in turn, which leaves the turn where it was.
    fn all() -> Vec<Arc<fastrsc_net::shard::Shard>> {
        if fastrsc_net::shard::holders() == 0 {
            return Vec::new();
        }
        (0..fastrsc_net::shard::count()).filter_map(|_| fastrsc_net::shard::next().ok()).collect()
    }

    fn probe(shard: &Arc<fastrsc_net::shard::Shard>) -> std::io::Result<Probe> {
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0))?;
        let write = TcpStream::connect(listener.local_addr()?)?;
        let (read, _) = listener.accept()?;
        read.set_nonblocking(true)?;
        write.set_nodelay(true)?;
        let unread = Arc::new(Mutex::new(VecDeque::new()));
        let polling = Arc::new(AtomicBool::new(true));
        let (queue, reading) = (unread.clone(), polling.clone());
        struct Ends(Arc<AtomicBool>);
        impl Drop for Ends {
            fn drop(&mut self) {
                self.0.store(false, Ordering::SeqCst);
            }
        }
        shard.spawn(async move {
            let _ends = Ends(reading);
            let Ok(read) = tokio::net::TcpStream::from_std(read) else { return };
            let mut buf = [0u8; 64];
            loop {
                if read.readable().await.is_err() {
                    return;
                }
                match read.try_read(&mut buf) {
                    Ok(0) => return,
                    Ok(n) => {
                        let mut q = lock(&queue);
                        for _ in 0..n {
                            q.pop_front();
                        }
                    }
                    Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {}
                    Err(_) => return,
                }
            }
        });
        Ok(Probe { shard: Arc::downgrade(shard), write, unread, polling })
    }
}

impl Carriers for Shards {
    fn each(&self, task: &mut dyn FnMut() -> Task) {
        for shard in Shards::all() {
            let ran = OnDrop(Some(task()));
            shard.spawn(async move { drop(ran) });
        }
    }

    fn unread(&self, now: i64) -> i64 {
        lock(&self.probes)
            .iter()
            .flatten()
            .filter(|p| p.polling.load(Ordering::SeqCst))
            .filter_map(|p| lock(&p.unread).front().map(|at| now - at))
            .max()
            .unwrap_or(0)
    }

    fn poke(&self, now: i64) {
        let mut probes = lock(&self.probes);
        for shard in Shards::all() {
            let i = shard.index;
            if probes.len() <= i {
                probes.resize_with(i + 1, || None);
            }
            let current =
                probes[i].as_ref().is_some_and(|p| p.shard.upgrade().is_some_and(|s| Arc::ptr_eq(&s, &shard)));
            if !current {
                // A new shard, or the first look at this one: a loopback of its own; none leaves it to the tasks.
                probes[i] = Shards::probe(&shard).ok();
            }
            let Some(p) = probes[i].as_mut() else { continue };
            if !p.polling.load(Ordering::SeqCst) {
                continue;
            }
            lock(&p.unread).push_back(now);
            if p.write.write_all(&[1]).is_err() {
                p.polling.store(false, Ordering::SeqCst);
            }
        }
    }
}

/// Every thread of the process, its name and state as `/proc/self/task` has them, as JSON.
pub fn thread_dump() -> String {
    let dumped = (|| -> std::io::Result<String> {
        let mut threads = Vec::new();
        let mut tids: Vec<(u64, std::path::PathBuf)> = std::fs::read_dir("/proc/self/task")?
            .flatten()
            .filter_map(|e| e.file_name().to_string_lossy().parse::<u64>().ok().map(|t| (t, e.path())))
            .collect();
        tids.sort();
        for (tid, dir) in tids {
            let Ok(status) = std::fs::read_to_string(dir.join("status")) else { continue };
            let field = |key: &str| {
                status.lines().find_map(|l| l.strip_prefix(key)).map_or_else(String::new, |v| v.trim().to_string())
            };
            let wchan = std::fs::read_to_string(dir.join("wchan")).unwrap_or_default();
            threads.push(serde_json::json!({
                "tid": tid.to_string(),
                "name": field("Name:"),
                "state": field("State:"),
                "wchan": wchan.trim(),
            }));
        }
        let now =
            std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis() as i64);
        let dump = serde_json::json!({
            "threadDump": {
                "processId": std::process::id().to_string(),
                "time": crate::ops::instant::to_string(now),
                "runtimeVersion": format!("rust {}", env!("CARGO_PKG_VERSION")),
                "threads": threads,
            }
        });
        Ok(serde_json::to_string_pretty(&dump).unwrap_or_default())
    })();
    dumped.unwrap_or_else(|e| format!("the thread dump failed: {e}"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicI64, AtomicUsize};

    /// Tasks the test runs when it says.
    #[derive(Default, Clone)]
    struct Held(Arc<Mutex<Vec<Task>>>);

    impl Carriers for Held {
        fn each(&self, task: &mut dyn FnMut() -> Task) {
            lock(&self.0).push(task());
        }
    }

    impl Held {
        fn run(&self) {
            for t in std::mem::take(&mut *lock(&self.0)) {
                t();
            }
        }
    }

    struct Fixture {
        dir: std::path::PathBuf,
        now: Arc<AtomicI64>,
        lines: Arc<Mutex<Vec<String>>>,
        dumps: Arc<AtomicUsize>,
        held: Held,
    }

    impl Fixture {
        fn new(name: &str) -> Fixture {
            let dir = std::env::temp_dir().join(format!("carrier-watch-{name}-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&dir);
            Fixture {
                dir,
                now: Arc::new(AtomicI64::new(1_000 * SECOND)),
                lines: Arc::new(Mutex::new(Vec::new())),
                dumps: Arc::new(AtomicUsize::new(0)),
                held: Held::default(),
            }
        }

        fn watch(&self) -> (Arc<CarrierWatch>, Unwatch) {
            let (now, wall, dumps) = (self.now.clone(), self.now.clone(), self.dumps.clone());
            let w = CarrierWatch::new(
                Box::new(move || now.load(Ordering::SeqCst)),
                Box::new(move || wall.load(Ordering::SeqCst) / 1_000_000),
                Box::new(self.held.clone()),
                &self.dir,
                1 << 20,
                "kimchi",
                Box::new(move || {
                    dumps.fetch_add(1, Ordering::SeqCst);
                    "{\"threads\": []}".to_string()
                }),
            );
            let lines = self.lines.clone();
            let unwatch = w.add(Arc::new(move |l: &str| lock(&lines).push(l.to_string())));
            (w, unwatch)
        }

        fn pass(&self, nanos: i64) {
            self.now.fetch_add(nanos, Ordering::SeqCst);
        }
    }

    impl Drop for Fixture {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.dir);
        }
    }

    #[test]
    fn a_watch_held_itself_does_not_alert() {
        let f = Fixture::new("held");
        let (w, _unwatch) = f.watch();
        w.round();
        f.held.run();
        f.pass(10 * SECOND);
        w.round();
        f.pass(SECOND);
        f.held.run();
        w.round();
        f.pass(10 * SECOND);
        w.round();
        f.held.run();
        f.pass(SECOND);
        w.round();
        f.held.run();
        f.pass(SECOND);
        w.round();
        assert_eq!(*lock(&f.lines), Vec::<String>::new());
        assert_eq!(f.dumps.load(Ordering::SeqCst), 0, "no thread dump made");
        assert!(super::super::crash_reports::list(&f.dir).unwrap().is_empty());
    }

    #[test]
    fn a_stall_alerts_once_naming_its_report_and_every_stall_has_one() {
        let f = Fixture::new("stall");
        let (w, _unwatch) = f.watch();
        for incident in 1..=2 {
            for _ in 0..8 {
                w.round();
                f.pass(SECOND);
            }
            let alerts: Vec<String> = lock(&f.lines).iter().filter(|l| l.starts_with("ALERT")).cloned().collect();
            assert_eq!(alerts.len(), incident, "one alert a stall: {:?}", lock(&f.lines));
            let alert = alerts.last().unwrap();
            assert!(
                alert.starts_with(
                    "ALERT virtual threads have not run for 6 s: the network, the feeds and the store wait for them"
                ),
                "{alert}"
            );
            let marker = "every thread's stack in ";
            let threads = std::path::PathBuf::from(&alert[alert.find(marker).unwrap() + marker.len()..]);
            assert_eq!(threads.file_name().unwrap(), THREADS);
            assert_eq!(std::fs::read_to_string(&threads).unwrap(), "{\"threads\": []}");
            let crash = std::fs::read_to_string(threads.with_file_name("crash.txt")).unwrap();
            assert!(crash.contains("realm: kimchi") && crash.contains("kind: carriers-stalled"), "{crash}");
            assert_eq!(
                f.dumps.load(Ordering::SeqCst),
                incident,
                "a dump for each report, none for a round that writes none"
            );
            f.held.run();
            w.round();
            assert_eq!(lock(&f.lines).last().unwrap(), "virtual threads run again after 8 s");
            f.held.run();
            f.pass(SECOND);
        }
        assert_eq!(
            super::super::crash_reports::list(&f.dir).unwrap().len(),
            2,
            "two stalls within a minute, two reports"
        );
    }

    #[test]
    fn a_shard_held_stalls_and_its_loopback_byte_waits() {
        fastrsc_net::shard::hold();
        let shards = Shards::default();
        let ran = Arc::new(AtomicUsize::new(0));
        let count = fastrsc_net::shard::count();
        let wait = |what: &dyn Fn() -> bool| {
            let until = Instant::now() + Duration::from_secs(10);
            while !what() && Instant::now() < until {
                std::thread::sleep(Duration::from_millis(5));
            }
            what()
        };
        // The loopbacks made and drained before the shards are held.
        shards.poke(0);
        assert!(wait(&|| shards.unread(SECOND) == 0), "each loopback read");
        let (release, released) = std::sync::mpsc::channel::<()>();
        let released = Arc::new(Mutex::new(released));
        let (began, holding) = std::sync::mpsc::channel::<()>();
        for shard in Shards::all() {
            let released = released.clone();
            let began = began.clone();
            shard.spawn(async move {
                let _ = began.send(());
                let _ = lock(&released).recv_timeout(Duration::from_secs(10));
            });
        }
        // A spawn only queues its task: each shard is held once its task has begun.
        for _ in 0..count {
            holding.recv_timeout(Duration::from_secs(10)).expect("each shard's holding task begun");
        }
        let counted = ran.clone();
        shards.each(&mut || {
            let counted = counted.clone();
            Box::new(move || {
                counted.fetch_add(1, Ordering::SeqCst);
            })
        });
        shards.poke(SECOND);
        std::thread::sleep(Duration::from_millis(50));
        assert_eq!(ran.load(Ordering::SeqCst), 0, "no task run on a held shard");
        assert_eq!(shards.unread(7 * SECOND), 6 * SECOND, "the byte waits unread");
        for _ in 0..count {
            let _ = release.send(());
        }
        assert!(wait(&|| ran.load(Ordering::SeqCst) == count), "every shard's task run once released");
        assert!(wait(&|| shards.unread(8 * SECOND) == 0), "every byte read once released");
        fastrsc_net::shard::release();
    }

    #[test]
    fn the_thread_dump_names_this_thread() {
        let dump = thread_dump();
        let json: serde_json::Value = serde_json::from_str(&dump).expect(&dump);
        let threads = json["threadDump"]["threads"].as_array().unwrap();
        assert!(
            !threads.is_empty() && threads.iter().all(|t| t["state"].as_str().is_some_and(|s| !s.is_empty())),
            "{dump}"
        );
    }
}
