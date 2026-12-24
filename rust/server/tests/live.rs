//! A live world up to where a player would log in: it listens, hands a connection its session id, ticks at its
//! tick's length, counts `::update` down to its end for its host to stop it, and fails fast on a programming bug.
//! Needs the test data root (`FASTRSC_DATA_ROOT`).
#![cfg(feature = "host")]

#[path = "../../world/tests/common/mod.rs"]
mod common;

use fastrsc_server::countdown;
use fastrsc_server::host::server_log::ServerLog;
use fastrsc_server::host::world_thread::{Boot, FATAL_STATUS, WorldThread};
use std::collections::BTreeMap;
use std::io::{Read, Write};
use std::net::TcpStream;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicI32, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

struct Live {
    world: WorldThread,
    process: Arc<countdown::Process>,
    exits: Arc<Mutex<Vec<i32>>>,
    logs: PathBuf,
}

static WORLDS: AtomicI32 = AtomicI32::new(0);

fn boot(name: &str, overrides: &[(&str, &str)]) -> Option<Live> {
    let data_root = common::data_root()?;
    let n = WORLDS.fetch_add(1, Ordering::SeqCst);
    let logs = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("live-{name}-{}-{n}", std::process::id()));
    let _ = std::fs::remove_dir_all(&logs);
    let mut set: BTreeMap<String, String> = [("server_port", "0"), ("server_name", name), ("game_tick", "50")]
        .iter()
        .map(|(k, v)| (k.to_string(), v.to_string()))
        .collect();
    set.extend(overrides.iter().map(|(k, v)| (k.to_string(), v.to_string())));
    if !set.contains_key("test_capability") {
        // A live world's every sleep word is a picture on disk: one word, kept once.
        let kept = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("live-sleep-{}-{n}", std::process::id()));
        let _ = std::fs::remove_dir_all(&kept);
        std::fs::create_dir_all(kept.join("cache").join("colourful")).expect("the cache");
        std::fs::write(kept.join("words"), "asleep\n").expect("the words");
        let picture = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/vectors/sleep-pictures/binary.png");
        std::fs::copy(picture, kept.join("cache").join("colourful").join("sleep_asleep_0.png")).expect("the picture");
        set.insert("sleepword_words".to_string(), kept.join("words").display().to_string());
        set.insert("sleepword_cache".to_string(), kept.join("cache").display().to_string());
        set.insert("sleepword_cache_variants".to_string(), "1".to_string());
    }
    let process = Arc::new(countdown::Process::default());
    let exits: Arc<Mutex<Vec<i32>>> = Arc::default();
    let exited = exits.clone();
    let world = WorldThread::start(Boot {
        data_root,
        conf: "default.conf".to_string(),
        overrides: set,
        log: Arc::new(ServerLog::open(&logs, name).expect("the log")),
        process: process.clone(),
        exit: Some(Arc::new(move |status| exited.lock().unwrap().push(status))),
        zone: None,
        content: None,
        engines: None,
        engine_hub: None,
        hosted_owners: None,
        bot_host: None,
    })
    .expect("the world boots");
    Some(Live { world, process, exits, logs })
}

fn wait_for(what: &str, mut holds: impl FnMut() -> bool) {
    let deadline = Instant::now() + Duration::from_secs(30);
    while !holds() {
        assert!(Instant::now() < deadline, "timed out waiting: {what}");
        std::thread::sleep(Duration::from_millis(10));
    }
}

fn tick_of(world: &WorldThread) -> i64 {
    world.call(|server| Ok(server.world.tick())).expect("the game thread answers")
}

#[test]
fn a_live_world_hands_out_session_ids_ticks_and_counts_an_update_down() {
    let Some(live) = boot("counting", &[]) else { return };
    let world = &live.world;
    world.start_live_ticks(-1, 0).unwrap();
    assert!(world.port() != 0, "the port the system chose");

    // A connection that says nothing is sent its session id by the timer; one that asks is answered with the
    // id's eight bytes (RSCConnectionHandler.java:76-93). Neither comes before a tick has run.
    let mut silent = TcpStream::connect(("127.0.0.1", world.port())).unwrap();
    silent.set_read_timeout(Some(Duration::from_secs(15))).unwrap();
    let mut id = [0u8; 4];
    silent.read_exact(&mut id).expect("the session id");
    let mut asking = TcpStream::connect(("127.0.0.1", world.port())).unwrap();
    asking.set_read_timeout(Some(Duration::from_secs(15))).unwrap();
    asking.write_all(&[2, 5, 32]).unwrap();
    let mut answer = [0u8; 8];
    asking.read_exact(&mut answer).expect("the session request's answer");
    assert_eq!([0u8; 4], answer[..4], "the id's high half");
    assert_ne!(id, answer[4..], "each connection its own id");

    // A tick each 50 ms: 40 of them take 2 s at the least, give or take a tick's start. A loaded machine runs them
    // later, never sooner; `wait_for`'s deadline catches a world that stops ticking.
    let (from, at) = (tick_of(world), Instant::now());
    wait_for("40 ticks", || tick_of(world) >= from + 40);
    let took = at.elapsed().as_millis();
    assert!(took >= 1_900, "40 ticks of 50 ms took {took} ms");

    assert!(!world.shutting_down());
    assert_eq!(Ok(true), world.update(1, "a test"));
    assert_eq!(Ok(false), world.update(1, "a second"), "one countdown at a time");
    assert_eq!(Ok(false), world.restart(1), "nor a restart while it runs");
    let counted = Instant::now();
    wait_for("the countdown's end", || world.shutting_down());
    let took = counted.elapsed().as_millis();
    assert!(took >= 900, "a second's countdown took {took} ms");
    assert!(!world.restarting(), "an update stops the world");
    assert_eq!(0, live.process.exit_status());
    world.close();
    world.close();
    assert!(world.call(|_| Ok(())).is_err(), "the game thread has ended");
    assert!(silent.read(&mut id).map_or(true, |n| n == 0), "the stop closed its connections");

    let log = std::fs::read_to_string(live.logs.join("counting.log")).unwrap();
    assert!(log.contains(" INFO Server update requested from outside the game: 1 s\n"), "{log}");
    assert!(!log.contains("exception"), "{log}");
    assert!(live.exits.lock().unwrap().is_empty());
    std::fs::remove_dir_all(&live.logs).unwrap();
}

#[test]
fn a_restarts_countdown_says_so_and_a_stop_of_the_process_waits_for_its_own() {
    let Some(live) = boot("restarting", &[("stop_countdown_seconds", "1")]) else { return };
    let world = &live.world;
    assert!(!world.count_down_to_stop(), "no countdown without live ticks to run it");
    world.start_live_ticks(0, 2).unwrap();
    assert_eq!(Ok(true), world.restart(0));
    wait_for("the countdown's end", || world.shutting_down());
    assert!(world.restarting());
    world.close();
    std::fs::remove_dir_all(&live.logs).unwrap();

    let Some(live) = boot("stopping", &[("stop_countdown_seconds", "1")]) else { return };
    let world = &live.world;
    world.start_live_ticks(-1, 0).unwrap();
    let at = Instant::now();
    assert!(world.count_down_to_stop());
    let took = at.elapsed().as_millis();
    assert!(world.shutting_down() && took >= 900, "the stop's countdown took {took} ms");
    world.close();
    assert!(!world.count_down_to_stop(), "a stopped world counts nothing down");
    std::fs::remove_dir_all(&live.logs).unwrap();
}

#[test]
fn a_lockstep_world_ticks_only_when_asked() {
    let overrides = [("test_capability", "true"), ("lockstep", "true"), ("boot_seed", "1"), ("clock_origin", "0")];
    let Some(live) = boot("lockstep", &overrides) else { return };
    let world = &live.world;
    assert_eq!(Ok(()), world.require_test_capability());
    assert!(world.start_live_ticks(-1, 0).is_err());
    let from = tick_of(world);
    assert_eq!(Ok(true), world.tick(Duration::from_secs(30)));
    assert_eq!(from + 1, tick_of(world));
    world.close();
    std::fs::remove_dir_all(&live.logs).unwrap();
}

/// A deliberate deviation (design §2, D-fail-fast): a programming bug on the game thread stops the world, its line
/// in the log, and hands its host the status the process exits with.
#[test]
fn a_programming_bug_on_the_game_thread_fails_fast() {
    let Some(live) = boot("failing", &[]) else { return };
    let world = &live.world;
    world.start_live_ticks(-1, 0).unwrap();
    let asked = world.call(|_| -> Result<(), String> { panic!("an invariant broken") });
    assert!(asked.is_err());
    wait_for("the exit", || !live.exits.lock().unwrap().is_empty());
    assert_eq!(vec![FATAL_STATUS], *live.exits.lock().unwrap());
    assert_eq!(70, FATAL_STATUS);
    assert!(world.call(|_| Ok(())).is_err(), "the game thread has ended");
    world.close();
    let log = std::fs::read_to_string(live.logs.join("failing.log")).unwrap();
    assert!(log.contains(" INFO ALERT stopping the world for a programming bug: an invariant broken\n"), "{log}");
    std::fs::remove_dir_all(&live.logs).unwrap();
}
