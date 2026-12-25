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

/// A player as a login and its join leave it, in slot `k`: its row in the store, loaded, its account fenced, in its
/// region and the world list, its timers started as a login's.
fn admitted(server: &mut fastrsc_server::GameServer, name: &str, k: usize) -> fastrsc_server::model::PlayerId {
    let hash = fastrsc_server::protocol::names::username_to_hash(name);
    let skills = server.world.skills.count();
    let store = server.logins.store().clone();
    let row = match store.load(name).take() {
        Some(Ok(Some(row))) => row,
        _ => store
            .create(fastrsc_server::persist::new_character::NewCharacter {
                username: name.to_string(),
                password: String::new(),
                creation_ip: "127.0.0.1".to_string(),
                last_ip: "127.0.0.1".to_string(),
                group_id: 10,
                x: 120 + k as i32,
                y: 648,
                created_at: 0,
                last_login: 0,
                level: vec![10; skills],
                xp: vec![0; skills],
            })
            .take()
            .expect("made at once")
            .expect("a new name"),
    };
    let prayers = server.world.image.definitions.prayers.len();
    let mut q = fastrsc_server::model::Player::new(name.to_string(), hash, skills, prayers);
    q.set_database_id(row.id);
    let now = server.world.game_time();
    q.session_start = now;
    q.last_exchange_time = now;
    q.last_client_activity = now;
    q.last_save_time = now;
    q.last_timed_event = now;
    q.last_moved = now;
    q.password = Some(String::new());
    q.mob.x = 120 + k as i32;
    q.mob.y = 648;
    q.membership.admitted().expect("a loaded player");
    q.logged_in = true;
    q.level.fill(10);
    q.max_level.fill(10);
    let p = server.world.make_player(q);
    server.logins.fence.loaded(&server.world, p).expect("not fenced yet");
    server.world.hold_player(p);
    server.logins.fence.admitted(&server.world, p).expect("fenced");
    server.world.regions.moved_player(&mut server.world.players, p);
    server.world.roster.put(&mut server.world.players, p, k).expect("a free slot");
    fastrsc_server::player::friends::entered(&mut server.world, p).expect("in the friend index");
    p
}

/// Where the store holds `name`: its row's x.
fn stored_x(store: &Arc<dyn fastrsc_server::persist::character_store::CharacterStore>, name: &str) -> Option<i32> {
    match store.load(name).take() {
        Some(Ok(Some(row))) => Some(row.x),
        _ => None,
    }
}

/// The world's store, which outlives its game thread.
fn store_of(world: &WorldThread) -> Arc<dyn fastrsc_server::persist::character_store::CharacterStore> {
    world.call(|server| Ok(server.logins.store().clone())).expect("the game thread answers")
}

/// `name`, online, moved to x 140 in memory, nothing of it saved.
fn moves(server: &mut fastrsc_server::GameServer, name: &str) -> Result<fastrsc_server::model::PlayerId, String> {
    let hash = fastrsc_server::protocol::names::username_to_hash(name);
    let p = server.world.online_player(hash).ok_or("not online")?;
    server.world.player_mut(p).mob.x = 140;
    Ok(p)
}

/// A test plugin of `name`'s that moves it, asks for its save, then panics with `message`, in its first run, in its
/// next turn.
fn panics_in_turn(world: &WorldThread, name: &'static str, message: &'static str) {
    world
        .call(move |server| {
            let hash = fastrsc_server::protocol::names::username_to_hash(name);
            let p = server.world.online_player(hash).ok_or("not online")?;
            let event = fastrsc_server::event::PluginEvent::once(p, hash, "Test.onPanic", move |w| {
                w.player_mut(p).mob.x = 140;
                fastrsc_server::login::saves::queue_save(w, p, false);
                panic!("{message}")
            });
            let e = server.world.events.make(event);
            server.world.add_made_event(e);
            Ok(())
        })
        .expect("the game thread answers");
}

/// A test plugin of `name`'s that leaves a coin at its feet, as a drop does, in its first run, in its next turn.
fn drops_in_turn(world: &WorldThread, name: &'static str) {
    world
        .call(move |server| {
            let hash = fastrsc_server::protocol::names::username_to_hash(name);
            let p = server.world.online_player(hash).ok_or("not online")?;
            let event = fastrsc_server::event::PluginEvent::once(p, hash, "Test.onDrop", move |w| {
                let (x, y) = (w.player(p).mob.x, w.player(p).mob.y);
                let g = w.drop_item(10, 1, false, Some(p), x, y, false, 150);
                w.left(g, p, fastrsc_server::audit::audit_log::LAID);
                Ok(())
            });
            let e = server.world.events.make(event);
            server.world.add_made_event(e);
            Ok(())
        })
        .expect("the game thread answers");
}

fn online(world: &WorldThread, name: &'static str) -> bool {
    let hash = fastrsc_server::protocol::names::username_to_hash(name);
    world.call(move |server| Ok(server.world.online_player(hash).is_some())).expect("the game thread answers")
}

/// The crash reports written, by directory name, once the process's writer has written every one handed to it.
fn reports(logs: &Path) -> Vec<PathBuf> {
    assert!(
        fastrsc_server::host::crash_reports::flush(std::time::Duration::from_secs(60)),
        "the crash reports written"
    );
    fastrsc_server::host::crash_reports::list(&logs.join("crashes")).unwrap().into_iter().map(|b| b.path).collect()
}

/// A deliberate deviation (design §2, D-fail-fast): on a live world a panic in one player's turn logs that player out
/// unsaved, its account free and its slot free to log into again; a crash report and an alert name it, and everyone
/// else plays on.
#[test]
fn a_panic_in_one_players_turn_logs_that_player_out_unsaved_and_the_rest_play_on() {
    let Some(live) = boot("caught", &[]) else { return };
    let world = &live.world;
    world.call(|server| Ok((admitted(server, "alice", 0), admitted(server, "bob", 1)))).unwrap();
    world.start_live_ticks(-1, 0).unwrap();
    panics_in_turn(world, "alice", "a bug in alice's plugin");
    wait_for("alice logged out", || !online(world, "alice"));
    let from = tick_of(world);
    wait_for("three ticks more", || tick_of(world) >= from + 3);
    assert!(online(world, "bob"), "bob plays on");
    let stored = world.call(|server| Ok(server.logins.store().load("alice").take().map(|r| r.map(|r| r.map(|r| r.x)))));
    assert_eq!(stored, Ok(Some(Ok(Some(120)))), "nothing of alice is written, the save its turn asked for neither");
    let hash = fastrsc_server::protocol::names::username_to_hash("alice");
    assert!(!world.call(move |server| Ok(server.logins.fence.holds(hash))).unwrap(), "alice's account is free");
    world
        .call(|server| {
            admitted(server, "alice", 0);
            Ok(())
        })
        .expect("alice's slot is free");
    assert!(online(world, "alice"));
    assert!(live.exits.lock().unwrap().is_empty(), "the process plays on");
    let log = std::fs::read_to_string(live.logs.join("caught.log")).unwrap();
    assert!(
        log.contains(
            " INFO ALERT logging a player out unsaved for a programming bug in the turn of alice: a bug in alice's \
             plugin\n"
        ),
        "{log}"
    );
    assert!(log.contains(" logout name=alice unsaved online=1\n"), "{log}");
    let written = reports(&live.logs);
    assert_eq!(written.len(), 1, "{written:?}");
    assert!(written[0].to_string_lossy().ends_with("-caught-player-panic"), "{written:?}");
    let crash = std::fs::read_to_string(written[0].join("crash.txt")).unwrap();
    for wanted in ["kind: player-panic\n", "world: caught\n", "a bug in alice's plugin\n", "stack backtrace:\n"] {
        assert!(crash.contains(wanted), "{wanted} in {crash}");
    }
    let state = std::fs::read_to_string(written[0].join("state.txt")).unwrap();
    assert!(state.contains("alice"), "the player's state: {state}");
    world.close();
    std::fs::remove_dir_all(&live.logs).unwrap();
}

/// A second panic in a player's turn within ten minutes of one the process played on past stops the world, as any
/// other panic does.
#[test]
fn a_second_panic_in_a_players_turn_within_ten_minutes_stops_the_world() {
    let Some(live) = boot("caught-twice", &[]) else { return };
    let world = &live.world;
    world.call(|server| Ok((admitted(server, "alice", 0), admitted(server, "bob", 1)))).unwrap();
    world.start_live_ticks(-1, 0).unwrap();
    panics_in_turn(world, "alice", "a first bug");
    wait_for("alice logged out", || !online(world, "alice"));
    assert!(live.exits.lock().unwrap().is_empty());
    panics_in_turn(world, "bob", "a second bug");
    wait_for("the exit", || !live.exits.lock().unwrap().is_empty());
    assert_eq!(vec![FATAL_STATUS], *live.exits.lock().unwrap());
    world.close();
    let log = std::fs::read_to_string(live.logs.join("caught-twice.log")).unwrap();
    assert!(log.contains(" INFO ALERT stopping the world for a programming bug: a second bug\n"), "{log}");
    std::fs::remove_dir_all(&live.logs).unwrap();
}

/// A panic in the turn of a player that put an item on the ground since its last save stops the world: another
/// player may take the item and be saved with it, so the player is never left unsaved.
#[test]
fn a_panic_in_the_turn_of_a_player_that_dropped_an_item_since_its_save_stops_the_world() {
    let Some(live) = boot("caught-dropped", &[]) else { return };
    let world = &live.world;
    world.call(|server| Ok((admitted(server, "alice", 0), admitted(server, "bob", 1)))).unwrap();
    world.start_live_ticks(-1, 0).unwrap();
    drops_in_turn(world, "alice");
    let from = tick_of(world);
    wait_for("two ticks more", || tick_of(world) >= from + 2);
    assert!(live.exits.lock().unwrap().is_empty());
    panics_in_turn(world, "alice", "a bug after a drop");
    wait_for("the exit", || !live.exits.lock().unwrap().is_empty());
    assert_eq!(vec![FATAL_STATUS], *live.exits.lock().unwrap());
    world.close();
    let log = std::fs::read_to_string(live.logs.join("caught-dropped.log")).unwrap();
    assert!(log.contains(" INFO ALERT stopping the world for a programming bug: a bug after a drop\n"), "{log}");
    assert!(!log.contains("logging a player out unsaved"), "{log}");
    std::fs::remove_dir_all(&live.logs).unwrap();
}

/// Lockstep and the test capability keep every panic a stop: the replays, the fuzzers and the tests see each one.
#[test]
fn a_panic_in_a_players_turn_stops_a_lockstep_world_and_a_test_one() {
    let lockstep = [("test_capability", "true"), ("lockstep", "true"), ("boot_seed", "1"), ("clock_origin", "0")];
    let Some(live) = boot("lockstep-panic", &lockstep) else { return };
    let world = &live.world;
    world
        .call(|server| {
            admitted(server, "alice", 0);
            Ok(())
        })
        .unwrap();
    panics_in_turn(world, "alice", "a bug in lockstep");
    let _ = world.tick(Duration::from_secs(30));
    wait_for("the exit", || !live.exits.lock().unwrap().is_empty());
    assert_eq!(vec![FATAL_STATUS], *live.exits.lock().unwrap());
    world.close();
    std::fs::remove_dir_all(&live.logs).unwrap();

    let Some(live) = boot("test-panic", &[("test_capability", "true")]) else { return };
    let world = &live.world;
    world
        .call(|server| {
            admitted(server, "alice", 0);
            Ok(())
        })
        .unwrap();
    world.start_live_ticks(-1, 0).unwrap();
    panics_in_turn(world, "alice", "a bug under the test capability");
    wait_for("the exit", || !live.exits.lock().unwrap().is_empty());
    assert_eq!(vec![FATAL_STATUS], *live.exits.lock().unwrap());
    world.close();
    std::fs::remove_dir_all(&live.logs).unwrap();
}

/// A world event's body that panics.
struct WorldBug;

impl fastrsc_server::event::Body for WorldBug {
    fn run(
        &mut self,
        _id: fastrsc_server::event::EventId,
        _world: &mut fastrsc_server::model::GameWorld,
    ) -> Result<(), fastrsc_server::Fault> {
        panic!("a bug in a world event")
    }
}

/// A deliberate deviation (design §2, D-fail-fast): a panic outside a player's turn, in a world event, stops a live
/// world, only a player's own turn being caught, and its stop writes every player before the process exits, as a
/// world failing fast stops (GameServer.java:3747-3752).
#[test]
fn a_panic_in_a_world_event_stops_a_live_world() {
    let Some(live) = boot("world-panic", &[]) else { return };
    let world = &live.world;
    let store = store_of(world);
    world
        .call(|server| {
            admitted(server, "alice", 0);
            moves(server, "alice")?;
            Ok(())
        })
        .unwrap();
    assert_eq!(Some(120), stored_x(&store, "alice"));
    world
        .call(|server| {
            use fastrsc_server::event::{Dedup, GameEvent};
            let e = server.world.events.make(GameEvent::new(None, "Test", Dedup::AllowMultiple, 0, Box::new(WorldBug)));
            server.world.add_made_event(e);
            Ok(())
        })
        .unwrap();
    world.start_live_ticks(-1, 0).unwrap();
    wait_for("the exit", || !live.exits.lock().unwrap().is_empty());
    assert_eq!(vec![FATAL_STATUS], *live.exits.lock().unwrap());
    assert_eq!(Some(140), stored_x(&store, "alice"), "alice written before the exit");
    world.close();
    let log = std::fs::read_to_string(live.logs.join("world-panic.log")).unwrap();
    assert!(log.contains(" INFO ALERT stopping the world for a programming bug: a bug in a world event\n"), "{log}");
    assert!(reports(&live.logs).iter().all(|r| !r.to_string_lossy().ends_with("player-panic")));
    std::fs::remove_dir_all(&live.logs).unwrap();
}

/// A connection the test drives: its writes and closes go nowhere, and its close reaches the world only when the test
/// hands it on.
struct Quiet(u32);

impl fastrsc_server::net::Connection for Quiet {
    fn ordinal(&self) -> u32 {
        self.0
    }

    fn host_address(&self) -> String {
        "127.0.0.1".to_string()
    }

    fn write(&self, _bytes: Vec<u8>) {}

    fn close(&self) {}

    fn close_after_writes(&self) {}

    fn joined(&self, _joined: bool) {}

    fn authentic(
        &self,
        _isaac: fastrsc_prelogin::isaac::Isaac,
        _check: Option<fastrsc_prelogin::families::OpcodeCheck>,
    ) {
    }

    fn plain(&self, _framing: fastrsc_prelogin::frame_reader::Framing) {}

    fn client(&self) -> fastrsc_prelogin::frame_reader::Client {
        fastrsc_prelogin::frame_reader::Client::Custom
    }
}

/// A player's session closed and its player gone, in either order: before the player left (a lost connection), or
/// only after the player left and its object was taken back, as a close the network hands on late is. The session
/// goes, as a closed session goes once its player has left (Roster.java:67-78, PreLogin.java:114-128), and the world
/// plays on.
fn closed_and_gone(name: &str, close_first: bool) {
    use fastrsc_server::net::NetEvent;
    let Some(live) = boot(name, &[]) else { return };
    let world = &live.world;
    const SEAT: u32 = 7;
    let p = world
        .call(|server| {
            let p = admitted(server, "alice", 0);
            server.received(NetEvent::Accepted(Box::new(Quiet(SEAT)))).map_err(|e| e.to_string())?;
            let s = server.pre_login.session_mut(SEAT).ok_or("accepted")?;
            s.admitted = true;
            s.player = Some(p);
            server.pre_login.session_of.insert(p, SEAT);
            Ok(p)
        })
        .unwrap();
    world.start_live_ticks(-1, 0).unwrap();
    let close = || world.call(|server| server.received(NetEvent::Closed(SEAT)).map_err(|e| e.to_string()));
    if close_first {
        close().expect("the close");
    }
    world
        .call(move |server| {
            server.world.player_mut(p).unregister_with(
                fastrsc_server::model::player::player::Force::Forced,
                Some(fastrsc_server::persist::login_history::End::Logout),
                None,
            );
            Ok(())
        })
        .unwrap();
    wait_for("alice's object taken back", || !world.call(move |server| Ok(server.world.has_player(p))).unwrap());
    if !close_first {
        close().expect("the close");
    }
    let from = tick_of(world);
    wait_for("three ticks more", || tick_of(world) >= from + 3);
    let (session, first) = world
        .call(move |server| {
            Ok((server.pre_login.session(SEAT).is_some(), server.pre_login.session_of.contains_key(&p)))
        })
        .unwrap();
    assert!(!session, "the session is let go");
    assert!(!first, "nor is it the player's first any more");
    assert!(live.exits.lock().unwrap().is_empty(), "the process plays on");
    world.close();
    std::fs::remove_dir_all(&live.logs).unwrap();
}

#[test]
fn a_close_that_comes_after_its_player_is_gone_lets_the_session_go() {
    closed_and_gone("late-close", false);
}

#[test]
fn a_closed_session_goes_once_its_player_is_gone() {
    closed_and_gone("lost-connection", true);
}

/// A deliberate deviation (design §2, D-fail-fast): a save row that cannot be built stops the world as
/// `SessionLifecycleLiveTest`'s `UnbuildableRow` has it: an alert and a crash report name it, the report holding its
/// player and those whose saves go with its; the process exits with its fatal status; and the stop writes everyone
/// else.
#[test]
fn an_unbuildable_row_stops_the_world_writing_everyone_but_its_joint() {
    let Some(live) = boot("unbuildable", &[]) else { return };
    let world = &live.world;
    let store = store_of(world);
    world
        .call(|server| {
            let a = admitted(server, "broken", 0);
            let b = admitted(server, "partner", 1);
            admitted(server, "bystander", 2);
            server.world.together(a, b);
            Ok(())
        })
        .unwrap();
    world.start_live_ticks(-1, 0).unwrap();
    world
        .call(|server| {
            server.logins.lifecycle_fault = Box::new(|step: &str| {
                if step.ends_with(" broken") {
                    Err(fastrsc_server::Fault::illegal_state("a row that cannot be built"))
                } else {
                    Ok(())
                }
            });
            for name in ["broken", "partner"] {
                let p = moves(server, name)?;
                fastrsc_server::login::saves::queue_save(&mut server.world, p, false);
            }
            moves(server, "bystander")?;
            Ok(())
        })
        .unwrap();
    wait_for("the exit", || !live.exits.lock().unwrap().is_empty());
    assert_eq!(vec![FATAL_STATUS], *live.exits.lock().unwrap());
    assert!(world.call(|server| Ok(server.failed_fast())).unwrap());
    // The process's stop.
    world.close();
    assert_eq!(Some(140), stored_x(&store, "bystander"), "the others written");
    assert_eq!(Some(120), stored_x(&store, "broken"), "the broken one not written");
    assert_eq!(Some(121), stored_x(&store, "partner"), "nor the one whose saves go with its");
    let log = std::fs::read_to_string(live.logs.join("unbuildable.log")).unwrap();
    assert!(
        log.contains(
            " INFO ALERT stopping the world for a programming bug: the save row of broken cannot be built: \
             java.lang.IllegalStateException: a row that cannot be built\n"
        ),
        "{log}"
    );
    let written = reports(&live.logs);
    assert_eq!(written.len(), 1, "{written:?}");
    let crash = std::fs::read_to_string(written[0].join("crash.txt")).unwrap();
    assert!(crash.contains("kind: fail-fast\n") && crash.contains("the save row of broken cannot be built"), "{crash}");
    let state = std::fs::read_to_string(written[0].join("state.txt")).unwrap();
    let held = state.contains("player broken") && state.contains("player partner");
    assert!(held && !state.contains("player bystander"), "the players involved: {state}");
    std::fs::remove_dir_all(&live.logs).unwrap();
}

/// A deliberate deviation (design §2, D-fail-fast): the world's structures disagreeing at a tick's end on who is in
/// it stop the world, an alert naming where (GameServer.java:2867-2895); the stop writes its players.
#[test]
fn the_worlds_structures_disagreeing_on_who_is_in_it_stop_the_world() {
    let Some(live) = boot("disagreeing", &[]) else { return };
    let world = &live.world;
    let store = store_of(world);
    world
        .call(|server| {
            admitted(server, "alice", 0);
            Ok(())
        })
        .unwrap();
    world.start_live_ticks(-1, 0).unwrap();
    let from = tick_of(world);
    wait_for("three ticks", || tick_of(world) >= from + 3);
    assert!(live.exits.lock().unwrap().is_empty(), "the structures agree");
    world
        .call(|server| {
            let p = moves(server, "alice")?;
            fastrsc_server::player::friends::left(&mut server.world, p).map_err(|e| e.to_string())
        })
        .unwrap();
    wait_for("the exit", || !live.exits.lock().unwrap().is_empty());
    assert_eq!(vec![FATAL_STATUS], *live.exits.lock().unwrap());
    world.close();
    assert_eq!(Some(140), stored_x(&store, "alice"), "alice written");
    let log = std::fs::read_to_string(live.logs.join("disagreeing.log")).unwrap();
    assert!(
        log.contains(
            " INFO ALERT stopping the world for a programming bug: the world's structures disagree on who is in it: \
             [0 in the friend index, 1 in the world list, alice not in the friend index at its index]\n"
        ),
        "{log}"
    );
    std::fs::remove_dir_all(&live.logs).unwrap();
}
