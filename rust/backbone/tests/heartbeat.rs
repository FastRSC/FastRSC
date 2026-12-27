//! What a world's heartbeat carries besides its own beat: the store's work after each beat that reached the database
//! (PgCharacterStore.java:216-220), the node on the metrics endpoint while it beats live (WorldNode.java:294-306,
//! :357), and a store lane's programming bug, which fails the world fast and leaves the lane taking work.

mod common;
mod fixtures;

use fastrsc_backbone::bus::Mode;
use fastrsc_backbone::store::{PgCharacterStore, RealmDefaults};
use fastrsc_server::ops::exposition::Exposition;
use fastrsc_server::persist::character_store::{CharacterStore, ToSave};
use fastrsc_server::persist::{NewCharacter, RowRef};
use std::sync::mpsc::channel;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

const LEVELS: [i32; 18] = [1, 1, 1, 10, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1];
const XP: [i32; 18] = [0, 0, 0, 4616, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0];

fn defaults() -> RealmDefaults {
    RealmDefaults { x: 216, y: 744, level: LEVELS.to_vec(), xp: XP.to_vec() }
}

fn made(store: &PgCharacterStore, name: &str) {
    store
        .create(NewCharacter {
            username: name.to_string(),
            password: "pass".to_string(),
            creation_ip: "10.0.0.1".to_string(),
            last_ip: "10.0.0.1".to_string(),
            group_id: 0,
            x: 216,
            y: 744,
            created_at: 1_700_000_000,
            last_login: 0,
            level: LEVELS.to_vec(),
            xp: XP.to_vec(),
        })
        .join()
        .expect("the character is made");
}

/// `name`'s character made and held by `store`'s world.
fn held(store: &PgCharacterStore, name: &str) -> RowRef {
    made(store, name);
    let read = store.load_for_login(name, None).join().expect("the login reads").expect("a character");
    store.claim(&read.row, false).join().expect("the claim answers").expect("the character is held")
}

/// An autosave that commits without waiting for the log learns it is durable from the beats that follow it on a
/// quiet lane: the store's work after each beat reads the log's positions.
#[test]
fn the_beats_after_a_lazy_autosave_make_it_known_durable() {
    let Some(pg) = fixtures::server() else { return };
    let fresh = fixtures::fresh(&pg);
    let deployment = fixtures::pg(fresh.open("heartbeat test"), Mode::Stepped);
    let node = deployment.register(1, "One", fixtures::RADIUM, false).expect("the world registers");
    node.set_log(Arc::new(|_| {}));
    let store = PgCharacterStore::new(node.clone(), Some(defaults()), 1).expect("the store opens");
    let row = held(&store, "alice");
    let mut played = (*row).clone();
    played.x += 1;
    let asked = store.save_all(vec![ToSave::of(Arc::new(played), false, true)]).expect("the save is asked");
    let saved = asked.saves.into_iter().next().expect("one save");
    saved.join().expect("the autosave commits");
    let durable = asked.durable.into_iter().next().expect("its durability");
    assert!(!durable.is_done(), "a lazy commit is not known durable at once");
    let deadline = Instant::now() + Duration::from_secs(30);
    while !durable.is_done() && Instant::now() < deadline {
        node.heartbeat().expect("the beat reaches the database");
        store.lanes_drained();
        std::thread::sleep(Duration::from_millis(50));
    }
    assert!(durable.is_done(), "the beats' readings of the log made it known");
    durable.join().expect("durable");
    store.close();
    node.close();
}

/// Each world's heartbeat series, labelled with its world and realm, while its heartbeat beats live; none once the
/// world has closed.
#[test]
fn a_live_heartbeat_is_on_the_metrics_endpoint() {
    let Some(pg) = fixtures::server() else { return };
    let fresh = fixtures::fresh(&pg);
    let deployment = fixtures::pg(fresh.open("heartbeat metrics test"), Mode::Live);
    let node = deployment.register(41, "Metrics", fixtures::KIMCHI, false).expect("the world registers");
    node.set_log(Arc::new(|_| {}));
    let scrape = || {
        let mut out = Exposition::new();
        fastrsc_server::ops::metrics::scrape_into(&mut out);
        out.text()
    };
    let label = r#"{world="41",realm="kimchi"}"#;
    assert!(!scrape().contains(label), "nothing before the heartbeat starts");
    node.start_heartbeat(Duration::from_secs(3600));
    let text = scrape();
    for series in [
        "fastrsc_database_up",
        "fastrsc_heartbeat_age_seconds",
        "fastrsc_fenced",
        "fastrsc_worlds_reaped_total",
        "fastrsc_bus_lag_messages",
        "fastrsc_bus_lag_seconds",
        "fastrsc_bus_backlog_bytes",
    ] {
        assert!(text.contains(&format!("{series}{label} ")), "{series} in\n{text}");
    }
    assert!(text.contains(&format!("fastrsc_fenced{label} 0\n")), "not fenced:\n{text}");
    assert!(text.contains("# TYPE fastrsc_worlds_reaped_total counter"));
    node.close();
    assert!(!scrape().contains(label), "nothing once the world has closed");
}

/// A panic in a task on a store lane is a programming bug: the call it ran is answered as failed, the world fails
/// fast, and the lane answers what comes after it.
#[test]
fn a_panic_on_a_store_lane_fails_the_world_fast_and_the_lane_goes_on() {
    let Some(pg) = fixtures::server() else { return };
    let fresh = fixtures::fresh(&pg);
    let deployment = fixtures::pg(fresh.open("lane panic test"), Mode::Stepped);
    let node = deployment.register(1, "One", fixtures::RADIUM, false).expect("the world registers");
    node.set_log(Arc::new(|_| {}));
    let (bugs, found) = channel::<String>();
    let bugs = Mutex::new(bugs);
    node.fails_fast_by(Arc::new(move |why| bugs.lock().unwrap().send(why).expect("the test waits")));
    let store = PgCharacterStore::new(node.clone(), Some(defaults()), 1).expect("the store opens");
    store.on_epoch_moved(Arc::new(|_| panic!("a programming bug on the login lane")));
    made(&store, "alice");
    let read = store.load_for_login("alice", None).join().expect("the login reads").expect("a character");
    assert!(store.claim(&read.row, false).join().is_err(), "the claim answered as failed");
    assert_eq!(
        Ok("a panic on store 1 logins: a programming bug on the login lane".to_string()),
        found.recv_timeout(Duration::from_secs(30))
    );
    store.token_kind(&[0; 32]).join().expect("the login lane answers after it");
    store.close();
    node.close();
}

/// A live beat waits for nothing that follows it: while the work after a beat waits, on a lock or a slow database,
/// the beats go on, and the work runs again once it is free, for the beats since.
#[test]
fn a_live_heartbeat_beats_on_while_the_work_after_a_beat_waits() {
    let Some(pg) = fixtures::server() else { return };
    let fresh = fixtures::fresh(&pg);
    let db = fresh.open("heartbeat follow-up test");
    let deployment = fixtures::pg(db.clone(), Mode::Live);
    let node = deployment.register(42, "Follow", fixtures::KIMCHI, false).expect("the world registers");
    node.set_log(Arc::new(|_| {}));
    let (release, gate) = channel::<()>();
    let gate = Mutex::new(gate);
    let (called, calls) = channel::<()>();
    let stop = node.after_each_beat(Arc::new(move || {
        let _ = called.send(());
        let _ = gate.lock().unwrap().recv_timeout(Duration::from_secs(30));
    }));
    let stamp = || {
        db.tx(|c| {
            let rows =
                c.query("SELECT (extract(epoch FROM heartbeat) * 1000)::bigint FROM worlds WHERE number = 42", &[])?;
            Ok(fastrsc_backbone::sql::get::long(&rows[0], 1)?)
        })
        .expect("the heartbeat read")
    };
    node.start_heartbeat(Duration::from_millis(100));
    calls.recv_timeout(Duration::from_secs(10)).expect("the work after the first beat runs");
    let first = stamp();
    let deadline = Instant::now() + Duration::from_secs(10);
    while stamp() < first + 500 {
        assert!(Instant::now() < deadline, "the beats go on while the work after one waits");
        std::thread::sleep(Duration::from_millis(50));
    }
    release.send(()).expect("the work released");
    calls.recv_timeout(Duration::from_secs(10)).expect("the work runs again for the beats since");
    stop();
    drop(release);
    node.close();
}
