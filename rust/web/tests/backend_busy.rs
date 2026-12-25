//! BackendBusyTest: the website's calls with every connection of its pool in use (`Backend.Busy`): each fails alone,
//! after one wait on the pool, and the next call runs, while a busy pool is logged at most a line a second with the
//! pool's state and its longest call. A database out of reach still fails the calls after it at once for
//! `RETRY_NANOS`.

#[path = "../../backbone/tests/common/mod.rs"]
mod common;
#[path = "../../backbone/tests/fixtures/mod.rs"]
mod fixtures;

use std::path::PathBuf;
use std::sync::atomic::{AtomicI64, Ordering};
use std::sync::mpsc;
use std::sync::{Arc, Condvar, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use fastrsc_admin::operator::Operator;
use fastrsc_server::persist::StoreError;
use fastrsc_web::backend::{self, Backend, CallError};
use fastrsc_web::timer::Timer;

const WAIT: Duration = Duration::from_millis(300);

struct Test {
    _fresh: fixtures::Fresh,
    dir: PathBuf,
    timer: Timer,
    backend: Arc<Backend>,
    busy: Arc<Mutex<Vec<String>>>,
    clock: Arc<AtomicI64>,
    holders: Vec<JoinHandle<()>>,
    release: Arc<(Mutex<bool>, Condvar)>,
    _alone: std::sync::MutexGuard<'static, ()>,
}

impl Drop for Test {
    fn drop(&mut self) {
        self.let_go();
        self.timer.shutdown_now();
        self.backend.close();
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

impl Test {
    fn let_go(&mut self) {
        *self.release.0.lock().unwrap() = true;
        self.release.1.notify_all();
        for t in self.holders.drain(..) {
            t.join().expect("a holder");
        }
    }

    /// Holds one of the pool's connections on a thread named `name` until the test ends.
    fn hold(&mut self, name: &str, held: mpsc::Sender<()>) {
        let (b, release) = (self.backend.clone(), self.release.clone());
        self.holders.push(
            std::thread::Builder::new()
                .name(name.to_string())
                .spawn(move || {
                    let _ = b.call(|o| {
                        o.deployment().db().tx(|_| {
                            held.send(()).expect("told");
                            let mut done = release.0.lock().unwrap();
                            while !*done {
                                done = release.1.wait(done).unwrap();
                            }
                            Ok(())
                        })
                    });
                })
                .expect("a holder"),
        );
    }

    fn one(&self) -> Result<i32, CallError<StoreError>> {
        self.backend.call(|o| o.deployment().db().tx(|_| Ok(1)))
    }
}

/// A backend over a fresh database (a pool of 2), a pool's wait thrown after [`WAIT`].
fn up() -> Option<Test> {
    let alone = fixtures::alone();
    let pg = fixtures::server()?;
    let fresh = fixtures::fresh(&pg);
    fresh.open("backend busy test").close();
    let dir =
        std::env::temp_dir().join(format!("fastrsc-backend-busy-{}-{}", std::process::id(), fresh.config.database));
    let root = dir.join("root");
    std::fs::create_dir_all(&root).expect("the data root");
    std::fs::write(root.join("connections.conf"), "").expect("written");
    std::fs::write(root.join("empty.conf"), "").expect("written");
    let config = dir.join("tools.properties");
    let url = format!("jdbc:postgresql://{}/{}", pg.host(), fresh.config.database);
    std::fs::write(
        &config,
        [
            format!("database.url = {url}").as_str(),
            "database.user = postgres",
            "database.pool = 2",
            "realms = radium",
            "world.1.name = Authentic 1",
            "world.1.realm = radium",
            "world.1.data_root = root",
            "world.1.conf = empty.conf",
            "",
        ]
        .join("\n"),
    )
    .expect("written");
    let scratch = dir.join("backend-scratch");
    std::fs::create_dir_all(&scratch).expect("the scratch");
    let busy = Arc::new(Mutex::new(Vec::new()));
    let clock = Arc::new(AtomicI64::new(0));
    let (lines, now) = (busy.clone(), clock.clone());
    let backend = Arc::new(Backend::new(
        Box::new(move || Operator::open_waiting(&config, &scratch, WAIT)),
        Box::new(|_| {}),
        Box::new(|_| {}),
        Box::new(move |line| lines.lock().unwrap().push(line.to_string())),
        Arc::new(move || now.load(Ordering::SeqCst)),
    ));
    let timer = Timer::new("backend busy test timer");
    backend.start(&timer).expect("the deployment opens");
    Some(Test {
        _fresh: fresh,
        dir,
        timer,
        backend,
        busy,
        clock,
        holders: Vec::new(),
        release: Arc::new((Mutex::new(false), Condvar::new())),
        _alone: alone,
    })
}

fn busy(e: Result<i32, CallError<StoreError>>) -> backend::Unavailable {
    match e {
        Err(CallError::Unavailable(u)) if u.busy => u,
        other => panic!("not busy: {other:?}"),
    }
}

#[test]
fn a_call_on_a_busy_pool_fails_alone_after_one_wait_and_is_logged_at_most_once_a_second() {
    let Some(mut t) = up() else { return };
    let (held, told) = mpsc::channel();
    t.hold("holder-1", held.clone());
    t.hold("holder-2", held);
    for _ in 0..2 {
        told.recv_timeout(Duration::from_secs(10)).expect("held");
    }

    let t0 = Instant::now();
    busy(t.one());
    let took_ms = t0.elapsed().as_millis();
    assert!(took_ms < 2 * WAIT.as_millis(), "one wait on the pool, no retries: {took_ms} ms");
    assert!(t.backend.available(), "no window of calls failing at once");
    let lines = t.busy.lock().unwrap().clone();
    assert_eq!(1, lines.len(), "{lines:?}");
    let me = std::thread::current().name().expect("a test thread's name").to_string();
    let line = regex::Regex::new(&format!(
        r"^database pool busy: 2 of 2 in use, \d+ waiting; {} gave up after 300 ms; longest call \d+ ms, holder-[12]$",
        regex::escape(&me)
    ))
    .expect("a pattern");
    assert!(line.is_match(&lines[0]), "{}", lines[0]);

    busy(t.one());
    assert_eq!(1, t.busy.lock().unwrap().len(), "within the second: not logged");
    t.clock.fetch_add(backend::BUSY_LINE_NANOS, Ordering::SeqCst);
    busy(t.one());
    let lines = t.busy.lock().unwrap().clone();
    assert_eq!(2, lines.len(), "{lines:?}");
    assert!(lines[1].ends_with("; 1 more since the last line"), "{}", lines[1]);

    t.let_go();
    assert_eq!(Ok(1), t.one(), "the next call runs at once");
}

#[test]
fn a_lost_connection_still_fails_the_calls_after_it_at_once() {
    let Some(t) = up() else { return };
    let lost = t.backend.call(|_| -> Result<i32, StoreError> {
        Err(StoreError::Sql {
            state: Some("08006".to_string()),
            message: "the server closed the connection".to_string(),
        })
    });
    match lost {
        Err(CallError::Unavailable(u)) => assert!(!u.busy),
        other => panic!("not unavailable: {other:?}"),
    }
    assert!(!t.backend.available(), "calls fail at once for a while");
    assert!(matches!(t.backend.call(|_| Ok::<i32, StoreError>(1)), Err(CallError::Unavailable(_))));
    t.clock.fetch_add(backend::RETRY_NANOS, Ordering::SeqCst);
    assert_eq!(Ok(1), t.one(), "tried again after the window");
    assert!(t.busy.lock().unwrap().is_empty());
}
