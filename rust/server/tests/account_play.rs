//! The play's account state against the store (`AccountPlay.java`): what a command changes in play, a group or a
//! mute key, is written as an account change at the boundary, so a login after the play reads it; the store's
//! answer and a later state are taken once nothing of the play's is being written.

#[path = "../../world/tests/common/mod.rs"]
mod common;

use fastrsc_server::GameServer;
use fastrsc_server::account_play;
use fastrsc_server::game_server::Host;
use fastrsc_server::model::game_world::NoLog;
use fastrsc_server::model::player::player_cache::CacheValue;
use fastrsc_server::model::{Player, PlayerId};
use fastrsc_server::net::packet_filter::MemoryLists;
use fastrsc_server::persist::character_row::RowRef;
use fastrsc_server::persist::character_store::{
    Account, AccountChange, AccountState, ChangeOutcome, Changed, CharacterStore, Flag, FlagChange, FlagMode, UserFlags,
};
use fastrsc_server::persist::memory::MemoryStore;
use fastrsc_server::persist::{Completion, NewCharacter, StoreError};
use fastrsc_server::tick::WallClock;
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};

struct NoClock;

impl WallClock for NoClock {
    fn millis(&self) -> i64 {
        panic!("a world with a clock origin reads no host clock")
    }
}

/// A store that keeps accounts: each change asked, answered as made at the next version, or failed while `down`.
#[derive(Default)]
struct Store {
    rows: MemoryStore,
    asked: Mutex<Vec<AccountChange>>,
    version: Mutex<i64>,
    down: Mutex<bool>,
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

    fn change_account(
        &self,
        change: AccountChange,
        _out_of_reach: Option<fastrsc_server::persist::character_store::OutOfReach>,
    ) -> Completion<ChangeOutcome> {
        self.asked.lock().unwrap().push(change.clone());
        if *self.down.lock().unwrap() {
            return Completion::failed(StoreError::sql("08006", "the database is out of reach"));
        }
        let mut version = self.version.lock().unwrap();
        *version += 1;
        let state = AccountState {
            id: 1,
            username: change.username,
            former_name: String::new(),
            rank: change.rank.unwrap_or(7),
            version: *version,
            banned: 0,
            flags: UserFlags::NONE,
        };
        Completion::done(ChangeOutcome {
            changed: Changed::Made,
            before: None,
            state: Some(state),
            held_by: 0,
            held_character: 0,
        })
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

/// A player as a login leaves its account state (Logins.java:3470, :3522): an admin whose stored rank is its group.
fn admin(server: &mut GameServer) -> PlayerId {
    let mut player = Player::new("alice", 1, 18, 14);
    player.group_id = 1;
    player.account_rank = 1;
    let p = server.world.make_player(player);
    server.world.roster.put(&mut server.world.players, p, 0).expect("a free slot");
    p
}

/// A group set in play (`::testreset`'s `"group"`, `::setgroup`) is written at the boundary, once: the login after
/// a kick reads the group the play had, as the replay `hostile/uranium/Hostile#magic` has it at tick 23.
#[test]
fn a_group_set_in_play_is_written_as_an_account_change() {
    let store = Arc::new(Store::default());
    let Some(mut server) = boot(store.clone()) else { return };
    let p = admin(&mut server);
    account_play::change(&mut server, p);
    assert!(store.asked.lock().unwrap().is_empty(), "a play that holds what is stored writes nothing");

    server.world.player_mut(p).group_id = 10;
    account_play::change(&mut server, p);
    account_play::change(&mut server, p);
    let asked = store.asked.lock().unwrap().clone();
    assert_eq!(
        asked,
        [AccountChange {
            username: "alice".to_string(),
            rank: Some(10),
            banned: None,
            flags: Vec::new(),
            kick: false,
            issuer: None,
            action: "in play".to_string(),
            password_of: None,
            command: None,
        }]
    );
    let player = server.world.player(p);
    assert_eq!((player.group_id, player.account_rank, player.account_version, player.account_pending), (10, 10, 1, 0));
    assert!(player.account_later.is_none());
}

/// The user's keys that differ are written each with its value, the rank left as it is.
#[test]
fn a_mute_set_in_play_is_written_key_by_key() {
    let store = Arc::new(Store::default());
    let Some(mut server) = boot(store.clone()) else { return };
    let p = admin(&mut server);
    let player = server.world.player_mut(p);
    player.flags.mute_expires = Some(-1);
    player.flags.map_hidden = true;
    account_play::change(&mut server, p);
    let asked = store.asked.lock().unwrap().clone();
    assert_eq!(asked.len(), 1);
    assert_eq!(asked[0].rank, None);
    assert_eq!(
        asked[0].flags,
        [
            FlagChange {
                flag: Flag::MuteExpires,
                value: CacheValue::Long(-1),
                mode: FlagMode::Set,
                expected: CacheValue::Null
            },
            FlagChange {
                flag: Flag::MapHidden,
                value: CacheValue::Bool(true),
                mode: FlagMode::Set,
                expected: CacheValue::Null
            },
        ]
    );
}

/// A change the store fails is not asked again: the play keeps what it holds, and nothing waits.
#[test]
fn a_change_the_store_fails_leaves_the_play_as_it_is() {
    let store = Arc::new(Store::default());
    let Some(mut server) = boot(store.clone()) else { return };
    let p = admin(&mut server);
    *store.down.lock().unwrap() = true;
    server.world.player_mut(p).group_id = 10;
    account_play::change(&mut server, p);
    account_play::change(&mut server, p);
    assert_eq!(store.asked.lock().unwrap().len(), 1);
    let player = server.world.player(p);
    assert_eq!((player.group_id, player.account_rank, player.account_version, player.account_pending), (10, 10, 0, 0));
}

/// A later state from elsewhere is taken into the play, its group with the appearance's flag; an earlier one is
/// not.
#[test]
fn a_later_state_is_taken_and_an_earlier_one_is_not() {
    let store = Arc::new(Store::default());
    let Some(mut server) = boot(store.clone()) else { return };
    let p = admin(&mut server);
    let state = |rank, version| AccountState {
        id: 1,
        username: "alice".to_string(),
        former_name: String::new(),
        rank,
        version,
        banned: 0,
        flags: UserFlags { mute_expires: Some(5), ..UserFlags::NONE },
    };
    server.world.player_mut(p).appearance_changed = false;
    account_play::taken(&mut server, p, state(3, 4));
    let player = server.world.player(p);
    assert_eq!((player.group_id, player.account_rank, player.account_version), (3, 3, 4));
    assert_eq!((player.flags.mute_expires, player.account_flags.mute_expires), (Some(5), Some(5)));
    assert!(player.appearance_changed);
    account_play::taken(&mut server, p, state(8, 2));
    assert_eq!(server.world.player(p).group_id, 3);
    assert!(store.asked.lock().unwrap().is_empty());
}
