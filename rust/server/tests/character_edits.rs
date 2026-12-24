//! The website's staff edit of a character as the world holding it takes it (`GameServer.characterEdit`,
//! docs/staff-edits.md §4): made once to the player of the session it was posted to, its mark carried by the
//! player's saves; refused or missed, answered to the store. And a stop's end of each session, as the login history
//! keeps it (GameServer.java:3266-3274).

#[path = "../../world/tests/common/mod.rs"]
mod common;

use fastrsc_server::GameServer;
use fastrsc_server::game_server::Host;
use fastrsc_server::model::game_world::NoLog;
use fastrsc_server::model::{Player, PlayerId};
use fastrsc_server::net::packet_filter::MemoryLists;
use fastrsc_server::persist::character_row::RowRef;
use fastrsc_server::persist::character_store::{Account, CharacterStore};
use fastrsc_server::persist::login_history::{End, Event, Events, LoginHistory, Session};
use fastrsc_server::persist::memory::MemoryStore;
use fastrsc_server::persist::{Completion, NewCharacter, StaffEditDone};
use fastrsc_server::social::staff_order::CharacterEdit;
use fastrsc_server::staff::staff_edit::StaffEdit;
use fastrsc_server::tick::WallClock;
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};

struct NoClock;

impl WallClock for NoClock {
    fn millis(&self) -> i64 {
        panic!("a world with a clock origin reads no host clock")
    }
}

/// A store that holds alice's session at epoch 7 and keeps what it is told of the edits not made.
#[derive(Default)]
struct Store {
    rows: MemoryStore,
    not_made: Mutex<Vec<(String, i32, Option<String>)>>,
}

impl CharacterStore for Store {
    fn load(&self, username: &str) -> Completion<Option<RowRef>> {
        self.rows.load(username)
    }

    fn create(&self, n: NewCharacter) -> Completion<RowRef> {
        self.rows.create(n)
    }

    fn registered_since(&self, ip: &str, since_sec: i64) -> Completion<i32> {
        self.rows.registered_since(ip, since_sec)
    }

    fn usernames(&self) -> Completion<Vec<String>> {
        self.rows.usernames()
    }

    fn accounts(&self) -> Completion<Vec<Account>> {
        self.rows.accounts()
    }

    fn save(&self, row: RowRef) -> Completion<()> {
        self.rows.save(row)
    }

    fn save_max_skill(&self, id: i64, skill: i32, max: i32) -> Completion<()> {
        self.rows.save_max_skill(id, skill, max)
    }

    fn epoch_of(&self, username_hash: i64) -> i64 {
        if username_hash == fastrsc_server::protocol::names::username_to_hash("alice") { 7 } else { 0 }
    }

    fn staff_edit_not_made(&self, request_id: &str, attempt: i32, line: Option<&str>) -> Completion<()> {
        self.not_made.lock().unwrap().push((request_id.to_string(), attempt, line.map(str::to_string)));
        Completion::done(())
    }

    fn close(&self) {}
}

fn boot(store: Arc<Store>) -> Option<GameServer> {
    let data_root = common::data_root()?;
    let mut overrides = BTreeMap::new();
    for (k, v) in [("lockstep", "true"), ("boot_seed", "7"), ("clock_origin", "1750000000000")] {
        overrides.insert(k.to_string(), v.to_string());
    }
    let overrides = fastrsc_server::boot::embedded_overrides(1, &overrides);
    let loaded = fastrsc_server::boot::load(&data_root, "uranium.conf", &overrides).expect("the conf loads");
    let host = Host {
        secret: [0; 16],
        wall: Box::new(NoClock),
        log: Box::new(NoLog),
        sanction_lists: Box::new(MemoryLists::default()),
        keys: loaded.keys,
        june: fastrsc_server::host::local_time::june(Some("UTC")).expect("UTC"),
        zone: fastrsc_server::host::local_time::zone(Some("UTC")).expect("UTC"),
        stamp: fastrsc_server::host::local_time::stamp(Some("UTC")).expect("UTC"),
        session_id_timers: None,
        store: Some(store),
        jag_words: fastrsc_server::protocol::JagWords::of(None, None),
    };
    Some(GameServer::boot(loaded.config, loaded.settings, loaded.image, loaded.census, host).expect("the world boots"))
}

fn alice(server: &mut GameServer) -> PlayerId {
    let hash = fastrsc_server::protocol::names::username_to_hash("alice");
    let mut player = Player::new("alice", hash, 18, 14);
    player.membership.admitted().expect("a loaded player");
    player.logged_in = true;
    player.level.fill(1);
    player.max_level.fill(1);
    let p = server.world.make_player(player);
    server.world.roster.put(&mut server.world.players, p, 0).expect("a free slot");
    p
}

fn order(request: &str, attempt: i32, epoch: i64, group: i32, percent: i32) -> CharacterEdit {
    CharacterEdit {
        request_id: request.to_string(),
        attempt,
        world: 1,
        epoch,
        character_id: 0,
        username: "alice".to_string(),
        issuer_name: "Staff".to_string(),
        issuer_group: group,
        own: false,
        edit: StaffEdit::fatigue(percent).expect("a fatigue"),
    }
}

#[test]
fn an_edit_is_made_once_and_its_mark_rides_the_players_saves() {
    let store = Arc::new(Store::default());
    let Some(mut server) = boot(store.clone()) else { return };
    let p = alice(&mut server);
    server.character_edit(order("a", 1, 7, 1, 40)).expect("the edit");
    let player = server.world.player(p);
    assert_eq!(player.fatigue, 60_000);
    assert_eq!(
        player.staff_edits,
        [StaffEditDone {
            request_id: "a".to_string(),
            attempt: 1,
            before: "{\"fatigue\":0}".to_string(),
            after: "{\"fatigue\":60000}".to_string(),
            line: "set fatigue to 40%".to_string(),
        }]
    );
    assert!(player.durable_save && player.saving, "a durable save is asked at once");
    assert_eq!(server.world.saves.iter().map(|s| (s.player, s.logout)).collect::<Vec<_>>(), [(p, false)]);

    // Delivered again, and posted again at a later attempt: made once, and nothing answered.
    server.character_edit(order("a", 1, 7, 1, 40)).expect("the edit again");
    server.character_edit(order("a", 2, 7, 1, 80)).expect("the edit at a later attempt");
    let player = server.world.player(p);
    assert_eq!((player.fatigue, player.staff_edits.len()), (60_000, 1));
    assert!(store.not_made.lock().unwrap().is_empty());
}

#[test]
fn a_refusal_is_answered_at_each_attempt_and_a_session_elsewhere_is_missed() {
    let store = Arc::new(Store::default());
    let Some(mut server) = boot(store.clone()) else { return };
    let p = alice(&mut server);
    let refusal = Some("Staff's group (10) may not edit_fatigue".to_string());
    server.character_edit(order("b", 1, 7, 10, 40)).expect("the edit");
    server.character_edit(order("b", 2, 7, 10, 40)).expect("the edit again");
    // The session the edit was posted to is not the one this world holds; nor is the character.
    server.character_edit(order("c", 1, 6, 1, 40)).expect("another session's edit");
    let mut other = order("d", 1, 7, 1, 40);
    other.character_id = 9;
    server.character_edit(other).expect("another character's edit");
    assert_eq!(
        *store.not_made.lock().unwrap(),
        [
            ("b".to_string(), 1, refusal.clone()),
            ("b".to_string(), 2, refusal),
            ("c".to_string(), 1, None),
            ("d".to_string(), 1, None),
        ]
    );
    let player = server.world.player(p);
    assert_eq!((player.fatigue, player.staff_edits.len()), (0, 0));
}

#[test]
fn an_edit_whose_player_has_not_joined_waits() {
    let store = Arc::new(Store::default());
    let Some(mut server) = boot(store.clone()) else { return };
    // The claim is here at the edit's epoch, its player not yet in the world: kept, and nothing answered.
    server.character_edit(order("e", 1, 7, 1, 40)).expect("the edit");
    assert!(store.not_made.lock().unwrap().is_empty());
    // Looked at again once the player is here.
    let p = alice(&mut server);
    server.character_edit(order("e", 1, 7, 1, 40)).expect("the edit, its player here");
    assert_eq!(server.world.player(p).fatigue, 60_000);
    assert!(store.not_made.lock().unwrap().is_empty());
}

struct Kept(Arc<Mutex<Vec<Event>>>);

impl Events for Kept {
    fn add(&mut self, e: Event) {
        self.0.lock().unwrap().push(e);
    }
}

/// A stop logs everyone out as the server's stop, or its restart where the countdown that ran out was one's; the
/// session's close in the login history, which the final save makes with its row, carries that end. The player here
/// is no login's, so the stop's save has no row of it: the close is made as one that leaves without a row.
#[test]
fn a_stop_ends_each_session_as_the_servers_stop() {
    let store = Arc::new(Store::default());
    let Some(mut server) = boot(store) else { return };
    let kept = Arc::new(Mutex::new(Vec::new()));
    server.world.login_history = LoginHistory::new(Box::new(Kept(kept.clone())));
    let p = alice(&mut server);
    let session = server.world.login_history.next(5);
    let player = server.world.player_mut(p);
    player.history = Some(session);
    player.logout_detail = Some("a detail of before".to_string());
    // A save of a player still online closes nothing.
    fastrsc_server::login::saves::history_closed(&mut server.world, p, None);
    assert!(kept.lock().unwrap().is_empty());
    server.stop(true);
    let player = server.world.player(p);
    assert_eq!((player.logout_end(), player.logout_detail.clone()), (Some(End::ServerStop), None));
    assert_ne!(player.logout_ms, 0);
    fastrsc_server::login::saves::history_closed(&mut server.world, p, None);
    fastrsc_server::login::saves::history_closed(&mut server.world, p, None);
    let player = server.world.player(p);
    assert_eq!((player.history, player.closed_history), (None, Some(Session { seq: 1, login_ms: 5 })));
    let kept = kept.lock().unwrap();
    let [Event::Closed(closed)] = kept.as_slice() else { panic!("one close, not {kept:?}") };
    assert_eq!((closed.session, closed.end, closed.detail.clone()), (session, End::ServerStop, None));
    assert_eq!((closed.logout_ms, closed.row.is_none()), (player.logout_ms, true));
    assert_eq!(closed.max_level, player.max_level);
}
