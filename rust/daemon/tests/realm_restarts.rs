//! A realm of a deployment's process failing fast and booting again ten times in a row: each boot listens on the same
//! ports again, and the process holds no more after the tenth than after the second, by its threads, its open files
//! and what it has allocated, every byte and allocation counted ([`Counted`]). Alone in its test binary, so that the
//! counts are this test's. Needs the test data root (`FASTRSC_DATA_ROOT`) and Postgres's binaries.

#[path = "../../backbone/tests/common/mod.rs"]
mod common;
#[path = "../../world/tests/common/mod.rs"]
mod world_common;

use common::Postgres;
use fastrsc_backbone::database::{self, Config};
use fastrsc_backbone::deployment_config::DeploymentConfig;
use fastrsc_daemon::deployment::{Phase, Restarts, Worlds};
use std::alloc::{GlobalAlloc, Layout, System};
use std::io::{Read, Write};
use std::net::TcpStream;
use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicI64, Ordering};
use std::time::{Duration, Instant};

/// The system's allocator, counting the bytes and the allocations live.
struct Counted;

static BYTES: AtomicI64 = AtomicI64::new(0);
static LIVE: AtomicI64 = AtomicI64::new(0);

// SAFETY: each call is the system allocator's own, with the same layout; the counts touch no memory of its.
unsafe impl GlobalAlloc for Counted {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        // SAFETY: the caller's layout, handed on.
        let p = unsafe { System.alloc(layout) };
        if !p.is_null() {
            BYTES.fetch_add(layout.size() as i64, Ordering::Relaxed);
            LIVE.fetch_add(1, Ordering::Relaxed);
        }
        p
    }

    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        // SAFETY: the caller's layout, handed on.
        let p = unsafe { System.alloc_zeroed(layout) };
        if !p.is_null() {
            BYTES.fetch_add(layout.size() as i64, Ordering::Relaxed);
            LIVE.fetch_add(1, Ordering::Relaxed);
        }
        p
    }

    unsafe fn dealloc(&self, p: *mut u8, layout: Layout) {
        // SAFETY: a block this allocator handed out, with its layout.
        unsafe { System.dealloc(p, layout) };
        BYTES.fetch_sub(layout.size() as i64, Ordering::Relaxed);
        LIVE.fetch_sub(1, Ordering::Relaxed);
    }

    unsafe fn realloc(&self, p: *mut u8, layout: Layout, size: usize) -> *mut u8 {
        // SAFETY: a block this allocator handed out, with its layout, and the caller's new size.
        let q = unsafe { System.realloc(p, layout, size) };
        if !q.is_null() {
            BYTES.fetch_add(size as i64 - layout.size() as i64, Ordering::Relaxed);
        }
        q
    }
}

#[global_allocator]
static COUNTED: Counted = Counted;

/// What the process holds: its threads, its open files, its bytes and allocations live.
#[derive(Clone, Copy, Debug)]
struct Held {
    threads: usize,
    files: usize,
    bytes: i64,
    allocations: i64,
}

fn held() -> Held {
    let count = |dir: &str| std::fs::read_dir(dir).map_or(0, |d| d.count());
    Held {
        threads: count("/proc/self/task"),
        files: count("/proc/self/fd"),
        bytes: BYTES.load(Ordering::Relaxed),
        allocations: LIVE.load(Ordering::Relaxed),
    }
}

/// The process's threads by name, each name's count.
fn threads() -> std::collections::BTreeMap<String, usize> {
    let mut by_name = std::collections::BTreeMap::new();
    for task in std::fs::read_dir("/proc/self/task").into_iter().flatten().flatten() {
        // A thread gone between the listing and the read has no name to count.
        if let Ok(name) = std::fs::read_to_string(task.path().join("comm")) {
            *by_name.entry(name.trim_end().to_string()).or_default() += 1;
        }
    }
    by_name
}

/// The names of which `now` has more threads than `most`, each with both counts.
fn over(
    now: &std::collections::BTreeMap<String, usize>,
    most: &std::collections::BTreeMap<String, usize>,
) -> Vec<String> {
    now.iter()
        .filter(|&(name, &n)| n > most.get(name).copied().unwrap_or(0))
        .map(|(name, n)| format!("{name}: {} then {n}", most.get(name).copied().unwrap_or(0)))
        .collect()
}

fn wait_for(what: &str, mut holds: impl FnMut() -> bool) {
    let until = Instant::now() + Duration::from_secs(60);
    while !holds() {
        assert!(Instant::now() < until, "{what}: not within 60 s");
        std::thread::sleep(Duration::from_millis(50));
    }
}

/// A connection to `port` handed its session id, as the world's pre-login hands one to any connection.
fn session_id(port: u16) {
    let mut c = TcpStream::connect(("127.0.0.1", port)).expect("the world listens");
    c.set_read_timeout(Some(Duration::from_secs(15))).unwrap();
    let mut id = [0u8; 4];
    c.read_exact(&mut id).expect("a session id");
}

/// The status line of a WebSocket upgrade of `path` on `port`.
fn upgraded(port: u16, path: &str) -> String {
    let mut s = TcpStream::connect(("127.0.0.1", port)).unwrap();
    s.set_read_timeout(Some(Duration::from_secs(15))).unwrap();
    write!(
        s,
        "GET {path} HTTP/1.1\r\nHost: x\r\nUpgrade: websocket\r\nConnection: Upgrade\r\n\
         Sec-WebSocket-Key: dGhlIHNhbXBsZSBub25jZQ==\r\nSec-WebSocket-Version: 13\r\n\
         Sec-WebSocket-Protocol: fastrsc-bot.1\r\n\r\n"
    )
    .unwrap();
    let mut head = Vec::new();
    let mut b = [0u8; 1];
    while !head.ends_with(b"\r\n\r\n") && s.read(&mut b).unwrap_or(0) == 1 {
        head.push(b[0]);
    }
    String::from_utf8(head).unwrap().lines().next().unwrap_or_default().to_string()
}

/// Radium's world on a game port, a bot transport port and the WebSocket port it shares with kimchi's, each named:
/// after each of ten fail-fasts radium boots again on the same three, and the process's threads, open files, bytes and
/// allocations after the tenth are at most the most they were over boots 2 to 6, within what a boot's own caches and
/// the Postgres connections' buffers vary by: what the process makes once (the pool's connections, opened as they are
/// first wanted) is made by then, and what a restart kept would grow by five restarts more.
#[test]
fn ten_restarts_of_a_realm_rebind_its_ports_and_leak_nothing() {
    let Some(root) = world_common::data_root() else { return };
    let Some(bin) = common::pg_bin() else { return };
    let pg = Postgres::start(&bin);
    let made = database::scratch(&Config::of(&pg.host(), "postgres", "postgres", None, "fastrsc restarts"), "rleaks")
        .expect("a scratch database");
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("realm-restarts-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("sleep").join("cache").join("colourful")).unwrap();
    std::fs::write(dir.join("sleep").join("words"), "asleep\n").unwrap();
    let picture = Path::new(env!("CARGO_MANIFEST_DIR")).join("../server/tests/vectors/sleep-pictures/binary.png");
    std::fs::copy(picture, dir.join("sleep").join("cache").join("colourful").join("sleep_asleep_0.png")).unwrap();
    let sleep = format!(
        "sleepword_words={}, sleepword_cache={}, sleepword_cache_variants=1",
        dir.join("sleep").join("words").display(),
        dir.join("sleep").join("cache").display()
    );
    let taken = [common::HeldPort::take(), common::HeldPort::take(), common::HeldPort::take()];
    let (game, bots, shared) = (taken[0].number, taken[1].number, taken[2].number);
    let mut props = vec![
        format!("database.url=jdbc:postgresql://{}/{}", pg.host(), made.database),
        "database.user=postgres".to_string(),
        "database.pool=6".to_string(),
        "bus=postgres".to_string(),
        "heartbeat_seconds=1".to_string(),
        "realms=radium, kimchi".to_string(),
    ];
    for (n, realm, ports) in [
        (
            1,
            "radium",
            format!(
                "server_port={game}, bot_transport_port={bots}, \
                 fastrsc_websocket_port={shared}, fastrsc_websocket_name=radium-1"
            ),
        ),
        (1001, "kimchi", format!("server_port=0, fastrsc_websocket_port={shared}, fastrsc_websocket_name=kimchi-1")),
    ] {
        props.push(format!("world.{n}.name={n}"));
        props.push(format!("world.{n}.realm={realm}"));
        props.push(format!("world.{n}.data_root={}", root.display()));
        props.push(format!("world.{n}.conf=uranium.conf"));
        props.push(format!(
            "world.{n}.overrides=session_id_sender_timer=0, bind_address=127.0.0.1, fastrsc_websocket=true, {ports}, \
             {sleep}"
        ));
        props.push(format!("world.{n}.store_lanes=1"));
        props.push(format!("world.{n}.log_dir={}", dir.join("logs").display()));
    }
    let file = dir.join("deployment.properties");
    std::fs::write(&file, props.join("\n") + "\n").unwrap();
    let config = DeploymentConfig::read(&file).expect("the deployment's config");
    let restarts = Restarts {
        delay: Duration::from_millis(500),
        burst: 20,
        interval: Duration::from_secs(600),
        ..Default::default()
    };
    let exits = Arc::new(std::sync::Mutex::new(Vec::new()));
    let exited = exits.clone();
    let worlds = Arc::new(
        Worlds::boot_with(config, restarts, Arc::new(move |status| exited.lock().unwrap().push(status)))
            .expect("the worlds boot"),
    );
    let radium = || worlds.realms().into_iter().find(|r| r.name == "radium").unwrap();
    let up = |boots: u64| {
        let r = radium();
        r.starts == boots && r.phase == Phase::Up && worlds.worlds().iter().any(|w| w.config.number == 1)
    };
    // What the process holds once a boot's stop has let go of all it will: its counts still for a second.
    let settled = || {
        let mut last = held();
        let until = Instant::now() + Duration::from_secs(30);
        loop {
            std::thread::sleep(Duration::from_secs(1));
            let now = held();
            if (now.threads == last.threads && now.files == last.files) || Instant::now() >= until {
                return now;
            }
            last = now;
        }
    };
    let mut warm: Option<Held> = None;
    // Each name's most threads over boots 2 to 6: a boot's thread left behind adds to its name's at every boot.
    let mut warm_threads = std::collections::BTreeMap::<String, usize>::new();
    for boot in 1..=10u64 {
        wait_for("radium up", || up(boot));
        let w = worlds.worlds().into_iter().find(|w| w.config.number == 1).unwrap();
        assert_eq!(game, w.server.port(), "boot {boot}: the game port again");
        session_id(game);
        assert!(TcpStream::connect(("127.0.0.1", bots)).is_ok(), "boot {boot}: the bot transport's port again");
        assert_eq!("HTTP/1.1 101 Switching Protocols", upgraded(shared, "/ws/radium-1"), "boot {boot}");
        assert_eq!("HTTP/1.1 101 Switching Protocols", upgraded(shared, "/ws/kimchi-1"), "boot {boot}");
        if (2..=6).contains(&boot) {
            let now = settled();
            for (name, n) in threads() {
                let most = warm_threads.entry(name).or_default();
                *most = (*most).max(n);
            }
            warm = Some(warm.map_or(now, |w| Held {
                threads: w.threads.max(now.threads),
                files: w.files.max(now.files),
                bytes: w.bytes.max(now.bytes),
                allocations: w.allocations.max(now.allocations),
            }));
        }
        (w.server.fails_fast())(format!("a test's programming bug {boot}"));
        drop(w);
        wait_for("radium's stop", || !up(boot));
    }
    wait_for("radium up", || up(11));
    let last = settled();
    let warm = warm.unwrap();
    eprintln!("the most over boots 2 to 6 {warm:?}, after the eleventh {last:?}");
    // A thread of a short task (a heartbeat's follow-up, a listener's reconnect) ends within the bound; a boot's
    // thread left behind does not.
    let until = Instant::now() + Duration::from_secs(30);
    loop {
        let left = over(&threads(), &warm_threads);
        if left.is_empty() {
            break;
        }
        assert!(Instant::now() < until, "threads past boots 2 to 6's after the eleventh, by name: {left:?}");
        std::thread::sleep(Duration::from_millis(200));
    }
    assert!(last.files <= warm.files, "open files: {} then {}", warm.files, last.files);
    assert!(
        last.allocations - warm.allocations < 20_000,
        "allocations: {} then {}",
        warm.allocations,
        last.allocations
    );
    assert!(last.bytes - warm.bytes < 16 << 20, "bytes: {} then {}", warm.bytes, last.bytes);
    assert_eq!(vec![70; 10], radium().exits);
    assert!(exits.lock().unwrap().is_empty(), "the process exited for nothing");
    worlds.close();
    worlds.watch();
    let _ = std::fs::remove_dir_all(&dir);
}
