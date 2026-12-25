//! What a deployment's host gives a world right after its boot (`WorldHost`): the fence, the realm's count of players
//! per IP, and the deployment's IP sanctions and chat filter lists in place of the data root's.

#[path = "../../world/tests/common/mod.rs"]
mod common;

use fastrsc_server::GameServer;
use fastrsc_server::game_server::{Host, PlayersPerIp};
use fastrsc_server::model::game_world::Log;
use fastrsc_server::net::packet_filter::{Held, MemoryLists, Shared};
use fastrsc_server::persist::{Completion, StoreError};
use fastrsc_server::player::word_filter::{Kind, Stored};
use fastrsc_server::social::staff_order::{IpSanctioned, StaffOrder};
use fastrsc_server::tick::WallClock;
use std::collections::BTreeMap;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

struct NoClock;

impl WallClock for NoClock {
    fn millis(&self) -> i64 {
        panic!("a world with a clock origin reads no host clock")
    }
}

#[derive(Clone, Default)]
struct Lines(Arc<Mutex<Vec<String>>>);

impl Log for Lines {
    fn line(&self, text: &str) {
        self.0.lock().unwrap().push(text.to_string());
    }
}

fn boot() -> Option<(GameServer, Lines)> {
    let data_root = common::data_root()?;
    let mut overrides = BTreeMap::new();
    for (k, v) in [("lockstep", "true"), ("boot_seed", "7"), ("clock_origin", "1750000000000")] {
        overrides.insert(k.to_string(), v.to_string());
    }
    let overrides = fastrsc_server::boot::embedded_overrides(1, &overrides);
    let loaded = fastrsc_server::boot::load(&data_root, "uranium.conf", &overrides).expect("the conf loads");
    let lines = Lines::default();
    let host = Host {
        secret: [0; 16],
        wall: Box::new(NoClock),
        log: Box::new(lines.clone()),
        sanction_lists: Box::new(MemoryLists::default()),
        keys: loaded.keys,
        june: fastrsc_server::host::local_time::june(Some("UTC")).expect("UTC"),
        stamp: fastrsc_server::host::local_time::stamp(Some("UTC")).expect("UTC"),
        zone: fastrsc_server::host::local_time::zone(Some("UTC")).expect("UTC"),
        session_id_timers: None,
        store: None,
        jag_words: fastrsc_server::protocol::JagWords::of(None, None),
    };
    let server =
        GameServer::boot(loaded.config, loaded.settings, loaded.image, loaded.census, host).expect("the world boots");
    Some((server, lines))
}

const FENCED: &str = "fenced: another boot holds this world, or it was declared down; stopping without saving anyone";

#[test]
fn a_fenced_world_ticks_no_more_and_its_host_stops_it_once() {
    let Some((mut server, lines)) = boot() else { return };
    let fence = Arc::new(AtomicBool::new(false));
    let stops = Arc::new(AtomicUsize::new(0));
    let (f, s) = (fence.clone(), stops.clone());
    server.fenced_by(
        Arc::new(move || f.load(Ordering::SeqCst)),
        Box::new(move || {
            s.fetch_add(1, Ordering::SeqCst);
        }),
    );
    assert!(server.live_tick().is_none());
    let ticked = server.world.tick();
    assert_eq!(0, stops.load(Ordering::SeqCst), "not fenced yet");
    fence.store(true, Ordering::SeqCst);
    for _ in 0..3 {
        assert!(server.live_tick().is_none());
    }
    assert_eq!(ticked, server.world.tick(), "a fenced world counts no tick");
    assert_eq!(1, stops.load(Ordering::SeqCst), "its host stops it once");
    assert_eq!(1, lines.0.lock().unwrap().iter().filter(|l| l.as_str() == FENCED).count());
}

#[derive(Clone, Default)]
struct Realm {
    changes: Arc<Mutex<Vec<(String, i32)>>>,
    closed: Arc<AtomicBool>,
}

impl PlayersPerIp for Realm {
    fn changed(&mut self, host: &str, delta: i32) {
        self.changes.lock().unwrap().push((host.to_string(), delta));
    }

    fn count(&self, _host: &str) -> i32 {
        0
    }

    fn close(&mut self) {
        self.closed.store(true, Ordering::SeqCst);
    }
}

#[test]
fn the_realm_count_is_told_each_change_of_the_worlds_players_and_closed_at_its_stop() {
    let Some((mut server, _)) = boot() else { return };
    let realm = Realm::default();
    server.players_per_ip_at(Box::new(realm.clone()));
    {
        let mut filter = server.pre_login.filter();
        filter.add_logged_in_player("1.2.3.4", 5);
        filter.add_logged_in_player("1.2.3.4", 5);
        filter.add_logged_in_player("1.2.3.4", 6);
        filter.remove_logged_in_player("1.2.3.4", 5);
    }
    assert_eq!(
        vec![("1.2.3.4".to_string(), 1), ("1.2.3.4".to_string(), 1), ("1.2.3.4".to_string(), -1)],
        *realm.changes.lock().unwrap()
    );
    server.close_stores();
    assert!(realm.closed.load(Ordering::SeqCst));
}

/// The deployment's IP sanctions, whose store fails each write when `fails`.
#[derive(Clone, Default)]
struct Told {
    fails: bool,
}

impl Told {
    fn written(&self) -> Completion<()> {
        if self.fails {
            Completion::failed(StoreError::sql("08006", "the store is down"))
        } else {
            Completion::done(())
        }
    }
}

impl Shared for Told {
    fn changed(&mut self, _o: IpSanctioned) -> Completion<()> {
        self.written()
    }

    fn told(&mut self, _o: StaffOrder) -> Completion<()> {
        self.written()
    }

    fn stored(&mut self, _mute: bool, _host: &str, then: Box<dyn FnOnce(i64) + Send>) {
        then(0);
    }
}

#[test]
fn the_deployments_ip_sanctions_take_the_place_of_the_data_roots() {
    let Some((mut server, lines)) = boot() else { return };
    let counted = Arc::new(AtomicUsize::new(0));
    let c = counted.clone();
    server.pre_login.filter().logged_in_counted = Box::new(move |_, _| {
        c.fetch_add(1, Ordering::SeqCst);
    });
    let bans = Held { held: vec![("9.9.9.9".to_string(), -1)], list: vec!["9.9.9.9".to_string()], version: 3 };
    let mutes = Held { held: Vec::new(), list: Vec::new(), version: 4 };
    server.ip_sanctions_at(bans, mutes, Box::new(Told::default()));
    assert!(server.pre_login.filter().is_host_ip_banned(&server.world, "9.9.9.9"));
    server.pre_login.filter().add_logged_in_player("1.2.3.4", 5);
    assert_eq!(1, counted.load(Ordering::SeqCst), "the count the host gave is kept");
    assert!(lines.0.lock().unwrap().iter().any(|l| l == "Loaded 1 banned IPs."));
}

/// The deployment's chat filter lists, whose store fails each write when `fails`.
struct Synced {
    fails: bool,
}

impl fastrsc_server::player::word_filter::Shared for Synced {
    fn synced(
        &mut self,
        _kind: Kind,
        _removed: Vec<String>,
        _added: Vec<String>,
        _issuer: Option<&str>,
    ) -> Completion<()> {
        if self.fails {
            Completion::failed(StoreError::sql("08006", "the store is down"))
        } else {
            Completion::done(())
        }
    }
}

fn lists() -> BTreeMap<Kind, Stored> {
    let mut lists = BTreeMap::new();
    lists.insert(Kind::Bad, Stored { words: vec!["zorblax".to_string()], version: 2 });
    lists.insert(Kind::Good, Stored { words: Vec::new(), version: 2 });
    lists.insert(Kind::Alert, Stored { words: Vec::new(), version: 2 });
    lists
}

#[test]
fn the_deployments_word_lists_take_the_place_of_the_data_roots() {
    let Some((mut server, _)) = boot() else { return };
    server.word_lists_at(lists(), Box::new(Synced { fails: false }));
    assert_eq!(vec!["zorblax".to_string()], server.world.social.word_filter.words(Kind::Bad));
}

#[test]
fn a_sanctions_write_the_store_failed_is_logged() {
    let Some((mut server, lines)) = boot() else { return };
    let none = || Held { held: Vec::new(), list: Vec::new(), version: 0 };
    server.ip_sanctions_at(none(), none(), Box::new(Told { fails: true }));
    server.pre_login.filter().clear_all_ip_mutes();
    let lines = lines.0.lock().unwrap();
    assert!(lines.iter().any(|l| l.starts_with("could not write an IP sanction: ")), "the failure logged: {lines:?}");
}

#[test]
fn a_sync_the_store_failed_is_logged_and_put_back_from_the_worlds_copy() {
    let Some((mut server, lines)) = boot() else { return };
    server.word_lists_at(lists(), Box::new(Synced { fails: true }));
    let filter = &mut server.world.social.word_filter;
    assert!(filter.add(Kind::Bad, "quux"));
    filter.sync(Kind::Bad, None, &|_| {});
    assert_eq!(vec!["zorblax".to_string()], filter.stored_words(Kind::Bad), "the store's copy as it was");
    assert_eq!(vec!["zorblax".to_string(), "quux".to_string()], filter.words(Kind::Bad));
    let lines = lines.0.lock().unwrap();
    assert!(
        lines.iter().any(|l| l.starts_with("could not write a chat filter list's change: ")),
        "the failure logged: {lines:?}"
    );
}

/// The session the server keeps for a player goes with the player: the tick's end that takes the player back
/// forgets it.
#[test]
fn a_players_session_goes_with_the_player() {
    let Some((mut server, _)) = boot() else { return };
    let kept = server.world.make_player(fastrsc_server::model::Player::new("kept".to_string(), 1000, 18, 14));
    server.world.hold_player(kept);
    let gone = server.world.make_player(fastrsc_server::model::Player::new("gone".to_string(), 1001, 18, 14));
    server.pre_login.session_of.insert(kept, 8);
    server.pre_login.session_of.insert(gone, 9);
    assert!(server.live_tick().is_none());
    assert_eq!(server.pre_login.session_of.get(&kept), Some(&8));
    assert!(!server.pre_login.session_of.contains_key(&gone));
}
