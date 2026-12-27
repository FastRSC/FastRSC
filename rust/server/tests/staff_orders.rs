//! The staff orders another world or a tool sends, as this world takes them at its tick boundary
//! (`GameServer.staffOrder`): an account change of a player here or not here, a rename parked with this world, and
//! an IP mute's lift of the players online its hold held; and the boundary's other arrivals, a website session's
//! news for the map links among them.

#[path = "../../world/tests/common/mod.rs"]
mod common;

use fastrsc_server::game_server::{self, Host, RENAME_BOUNCE_PAUSE_MS};
use fastrsc_server::model::game_world::NoLog;
use fastrsc_server::model::player::player::Force;
use fastrsc_server::model::{Player, PlayerId};
use fastrsc_server::net::BotWorld;
use fastrsc_server::net::packet_filter::MemoryLists;
use fastrsc_server::not_built::Mode;
use fastrsc_server::persist::character_row::RowRef;
use fastrsc_server::persist::character_store::{
    Account, AccountState, CharacterStore, Rename, Renamed, Renaming, UserFlags,
};
use fastrsc_server::persist::login_history::End;
use fastrsc_server::persist::memory::MemoryStore;
use fastrsc_server::persist::staff_index::Entry;
use fastrsc_server::persist::{Completion, NewCharacter};
use fastrsc_server::social::backbone::{Arrival, Backbone, LocalPlayers};
use fastrsc_server::social::map_session::MapSession;
use fastrsc_server::social::staff_order::{AccountChanged, RenameParked, StaffOrder, Told};
use fastrsc_server::tick::WallClock;
use fastrsc_server::{Fault, GameServer};
use std::collections::{BTreeMap, VecDeque};
use std::sync::{Arc, Mutex};

struct NoClock;

impl WallClock for NoClock {
    fn millis(&self) -> i64 {
        panic!("a world with a clock origin reads no host clock")
    }
}

/// A store that holds alice's session at epoch 7, keeps each rename asked and answers it `answer`.
struct Store {
    rows: MemoryStore,
    renames: Mutex<Vec<(Rename, Renaming)>>,
    answer: Mutex<Renamed>,
}

impl Default for Store {
    fn default() -> Store {
        Store { rows: MemoryStore::default(), renames: Mutex::default(), answer: Mutex::new(Renamed::Parked) }
    }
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

    fn rename(
        &self,
        r: Rename,
        how: Renaming,
        _out_of_reach: Option<fastrsc_server::persist::character_store::OutOfReach>,
    ) -> Completion<Renamed> {
        self.renames.lock().unwrap().push((r, how));
        Completion::done(*self.answer.lock().unwrap())
    }

    fn close(&self) {}
}

/// The deployment's backbone as far as this world's posts go: what it was handed.
#[derive(Default, Clone)]
struct Bus {
    orders: Arc<Mutex<Vec<StaffOrder>>>,
    renamed: Arc<Mutex<Vec<(String, Account)>>>,
}

impl Backbone for Bus {
    fn account(&self, _username: &str) -> Option<Account> {
        None
    }

    fn put(&mut self, _a: Account) {}

    fn renamed(&mut self, former_name: &str, now: Account) {
        self.renamed.lock().unwrap().push((former_name.to_string(), now));
    }

    fn next_private_message(&mut self) -> i32 {
        0
    }

    fn staff_elsewhere(&mut self, o: StaffOrder) {
        self.orders.lock().unwrap().push(o);
    }

    fn staff_everywhere(&mut self, o: StaffOrder) -> Result<(), Fault> {
        self.orders.lock().unwrap().push(o);
        Ok(())
    }
}

fn boot(store: Arc<Store>) -> Option<(GameServer, Bus)> {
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
        stamp: fastrsc_server::host::local_time::stamp(Some("UTC")).expect("UTC"),
        zone: fastrsc_server::host::local_time::zone(Some("UTC")).expect("UTC"),
        session_id_timers: None,
        store: Some(store),
        jag_words: fastrsc_server::protocol::JagWords::of(None, None),
    };
    let mut server =
        GameServer::boot(loaded.config, loaded.settings, loaded.image, loaded.census, host).expect("the world boots");
    let bus = Bus::default();
    server.world.social.backbone = Box::new(bus.clone());
    Some((server, bus))
}

fn online(server: &mut GameServer, name: &str, index: usize, ip: &str) -> PlayerId {
    let hash = fastrsc_server::protocol::names::username_to_hash(name);
    let mut player = Player::new(name, hash, 18, 14);
    player.membership.admitted().expect("a loaded player");
    player.logged_in = true;
    player.login_ip = Some(ip.to_string());
    player.level.fill(1);
    player.max_level.fill(1);
    let p = server.world.make_player(player);
    server.world.roster.put(&mut server.world.players, p, index).expect("a free slot");
    p
}

fn state(username: &str, rank: i32, version: i64, banned: i64) -> AccountState {
    AccountState {
        id: 1,
        username: username.to_string(),
        former_name: String::new(),
        rank,
        version,
        banned,
        flags: UserFlags::default(),
    }
}

fn changed(s: AccountState, kick: bool, unregister_later: bool) -> AccountChanged {
    AccountChanged {
        state: s,
        previous_name: None,
        held_world: 1,
        held_epoch: 7,
        kick,
        lines: vec!["You have been banned.".to_string()],
        world: 2,
        unregister_later,
        log_out: false,
        also_kicked: Vec::new(),
    }
}

fn entry(id: i64, username: &str) -> Entry {
    Entry {
        id,
        username: username.to_string(),
        group_id: 10,
        banned: 0,
        login_ip: None,
        creation_ip: None,
        login_date: 0,
        total_level: 3,
        mute_expires: None,
        global_mute: None,
    }
}

fn parked(old: &str, new: &str, epoch: i64) -> RenameParked {
    RenameParked {
        rename: Rename {
            character_id: 99,
            old_name: old.to_string(),
            new_name: new.to_string(),
            former_name: old.to_string(),
            former_hash: fastrsc_server::protocol::names::username_to_hash(old),
            change_type: 0,
            time_sec: 1,
            who_changed: "Staff".to_string(),
            reason: String::new(),
        },
        held_world: 1,
        held_epoch: epoch,
        lines: vec!["Your name is changing.".to_string()],
        issuer: "Staff".to_string(),
    }
}

/// An IP mute lifted on another world or the website reaches this world as its key; the players online it lifts are
/// every one the hold held, an IPv6 one's whole /56, each player counted by its /64, so none of them keeps the mute
/// and writes it back at its next save. A deliberate deviation (design §2, D-ipv6-sanction-prefix).
#[test]
fn a_lift_from_elsewhere_reaches_every_player_its_hold_held() {
    let Some((mut server, _)) = boot(Arc::new(Store::default())) else { return };
    let first = online(&mut server, "First", 0, "2a01:4f8:1:2a00:0:0:0:0");
    let other = online(&mut server, "Other", 1, "2a01:4f8:1:2aff:0:0:0:0");
    let next = online(&mut server, "Next", 2, "2a01:4f8:1:2b00:0:0:0:0");
    let v4 = online(&mut server, "Four", 3, "5.6.7.8");
    let v4b = online(&mut server, "Fourb", 4, "5.6.7.9");
    let players = [first, other, next, v4, v4b];
    assert_eq!(
        vec![first, other],
        game_server::held_online(&server.world, "2a01:4f8:1:2a00:0:0:0:0", &players),
        "the /56's every /64"
    );
    assert_eq!(vec![v4], game_server::held_online(&server.world, "5.6.7.8", &players), "an IPv4 address alone");
}

#[test]
fn a_kick_from_elsewhere_unregisters_the_player_here_and_its_play_takes_the_state() {
    let Some((mut server, _)) = boot(Arc::new(Store::default())) else { return };
    let p = online(&mut server, "alice", 0, "5.6.7.8");
    server.staff_order(StaffOrder::AccountChanged(changed(state("alice", 3, 5, -1), true, false))).expect("the order");
    let player = server.world.player(p);
    assert!(player.unregister_requested);
    assert_eq!(Some(Force::Forced), player.unregister_force);
    assert_eq!(Some(End::Banned), player.request_end, "a ban while the state holds one");
    assert_eq!(3, player.group_id, "the state taken into the play");
    assert_eq!(5, player.account_version);
}

#[test]
fn a_kick_unregistered_again_later_ends_as_a_kick() {
    let Some((mut server, _)) = boot(Arc::new(Store::default())) else { return };
    let p = online(&mut server, "alice", 0, "5.6.7.8");
    server.staff_order(StaffOrder::AccountChanged(changed(state("alice", 0, 5, -1), true, true))).expect("the order");
    assert_eq!(Some(End::Kicked), server.world.player(p).request_end);
}

#[test]
fn a_change_of_an_account_not_here_moves_its_staff_index_entry() {
    let Some((mut server, _)) = boot(Arc::new(Store::default())) else { return };
    server.world.staff_index.put(entry(4, "bob"));
    let mut s = state("robert", 4, 2, 0);
    s.flags.mute_expires = Some(9);
    let mut a = changed(s, false, false);
    a.previous_name = Some("bob".to_string());
    server.staff_order(StaffOrder::AccountChanged(a)).expect("the order");
    assert!(server.world.staff_index.lower_equals("bob").is_none(), "the old name gone");
    let e = server.world.staff_index.lower_equals("robert").expect("the new name");
    assert_eq!((4, 4, Some(9)), (e.id, e.group_id, e.mute_expires));
}

#[test]
fn a_rename_parked_with_the_player_here_is_made_at_its_logout() {
    let store = Arc::new(Store::default());
    let Some((mut server, bus)) = boot(store.clone()) else { return };
    let p = online(&mut server, "alice", 0, "5.6.7.8");
    server.world.staff_index.put(entry(0, "alice"));
    server.staff_order(StaffOrder::RenameParked(parked("alice", "alicia", 7))).expect("the order");
    assert!(store.renames.lock().unwrap().is_empty(), "nothing asked before the logout");
    let pending = server.world.player(p).username_change_pending.clone().expect("the rename waits for the logout");
    pending(&mut server.world).expect("a save while online");
    assert!(store.renames.lock().unwrap().is_empty(), "a save while online renames nothing");
    *store.answer.lock().unwrap() = Renamed::Made;
    server.world.player_mut(p).unregistering = true;
    pending(&mut server.world).expect("the logout's save");
    let asked = store.renames.lock().unwrap().clone();
    assert_eq!(1, asked.len());
    assert_eq!(Renaming::at_logout(7), asked[0].1);
    assert_eq!(0, asked[0].0.character_id, "made against the character held here");
    assert_eq!("alicia", server.world.staff_index.by_id(0).expect("the entry").username);
    let now = Account { username: "alicia".to_string(), former_name: "alice".to_string(), group_id: 10 };
    assert_eq!(vec![("alice".to_string(), now)], bus.renamed.lock().unwrap().clone());
    let told = Told {
        username: "Staff".to_string(),
        lines: vec!["@red@alice@whi@ was successfully renamed to @cya@alicia".to_string()],
    };
    assert_eq!(vec![StaffOrder::Told(told)], bus.orders.lock().unwrap().clone());
}

#[test]
fn a_rename_parked_straight_back_is_asked_again_once_a_pause() {
    let store = Arc::new(Store::default());
    let Some((mut server, _)) = boot(store.clone()) else { return };
    server.staff_order(StaffOrder::RenameParked(parked("bob", "robert", 3))).expect("the order");
    assert_eq!(1, store.renames.lock().unwrap().len(), "a session moved on: asked again");
    assert_eq!(
        Renaming::park(vec!["Your name is changing.".to_string()], "Staff".to_string()),
        store.renames.lock().unwrap()[0].1
    );
    server.staff_order(StaffOrder::RenameParked(parked("bob", "robert", 3))).expect("parked straight back");
    assert_eq!(1, store.renames.lock().unwrap().len(), "not asked at every delivery");
    let until = server.world.game_time() + RENAME_BOUNCE_PAUSE_MS;
    while server.world.game_time() < until {
        server.tick().expect("a tick");
        if server.world.game_time() < until {
            assert_eq!(1, store.renames.lock().unwrap().len(), "the pause holds it");
        }
    }
    server.tick().expect("a tick");
    assert_eq!(2, store.renames.lock().unwrap().len(), "asked again past the pause");
}

/// What the deployment's other worlds sent, handed out one at a time at the tick boundary, and how many boundaries
/// ended.
#[derive(Default, Clone)]
struct Arrivals {
    queue: Arc<Mutex<VecDeque<Arrival>>>,
    ends: Arc<Mutex<usize>>,
}

impl Backbone for Arrivals {
    fn account(&self, _username: &str) -> Option<Account> {
        None
    }

    fn put(&mut self, _a: Account) {}

    fn renamed(&mut self, _former_name: &str, _now: Account) {}

    fn next_private_message(&mut self) -> i32 {
        0
    }

    fn boundary_next(&mut self, _local: &dyn LocalPlayers) -> Option<Arrival> {
        self.queue.lock().unwrap().pop_front()
    }

    fn boundary_end(&mut self, _local: &dyn LocalPlayers) -> Result<(), Fault> {
        *self.ends.lock().unwrap() += 1;
        Ok(())
    }
}

/// A bot transport whose map links keep each session's news handed to them.
struct MapLinks(Arc<Mutex<Vec<MapSession>>>);

impl BotWorld for MapLinks {
    fn tick_started(&self) {}

    fn flush_point(&self, _seats: &mut dyn fastrsc_server::net::hosted_engine::TickHooks) {}

    fn joined(&self, _hash: i64) {}

    fn left(&self, _hash: i64) {}

    fn taken_over(&self, _hash: i64, _elsewhere: bool) {}

    fn map_session(&self, s: MapSession) {
        self.0.lock().unwrap().push(s);
    }
}

/// bob's staff index entry moved to robert: an arrival after the one under test, which the boundary still applies.
fn bob_renamed(server: &mut GameServer) -> Arrival {
    server.world.staff_index.put(entry(4, "bob"));
    let mut a = changed(state("robert", 4, 2, 0), false, false);
    a.previous_name = Some("bob".to_string());
    Arrival::Staff(StaffOrder::AccountChanged(a))
}

/// A website sign-out reaches the world's map links (GameServer.java:722), and the boundary's other arrivals and its
/// end still run.
#[test]
fn a_website_sign_out_ends_its_map_links_and_the_boundary_goes_on() {
    let Some((mut server, _)) = boot(Arc::new(Store::default())) else { return };
    let signed_out = MapSession { key: "s-one".to_string(), ended: true, at_ms: 1_750_000_000_000 };
    let arrivals = Arrivals::default();
    let after = bob_renamed(&mut server);
    arrivals.queue.lock().unwrap().extend([Arrival::MapSession(signed_out.clone()), after]);
    server.world.social.backbone = Box::new(arrivals.clone());
    let sessions = Arc::new(Mutex::new(Vec::new()));
    server.world.bot_transport = Some(Box::new(MapLinks(sessions.clone())));
    server.tick().expect("the tick");
    assert_eq!(vec![signed_out], *sessions.lock().unwrap());
    assert!(server.world.staff_index.lower_equals("robert").is_some(), "the arrival after it applied");
    assert_eq!(1, *arrivals.ends.lock().unwrap(), "the boundary's end ran");
}

/// A world without a bot transport has no map links: the news does nothing there (SharedBackbone.java:81).
#[test]
fn a_website_sign_out_does_nothing_on_a_world_without_map_links() {
    let Some((mut server, _)) = boot(Arc::new(Store::default())) else { return };
    let arrivals = Arrivals::default();
    let rescoped = MapSession { key: "s-two".to_string(), ended: false, at_ms: 1_750_000_000_000 };
    arrivals.queue.lock().unwrap().push_back(Arrival::MapSession(rescoped));
    server.world.social.backbone = Box::new(arrivals.clone());
    server.tick().expect("the tick");
    assert_eq!(1, *arrivals.ends.lock().unwrap());
}

/// Live, an arrival whose path is not built is contained alone: the next arrival and the boundary's end still run.
#[test]
fn a_live_world_contains_an_arrival_not_built_and_goes_on() {
    let Some((mut server, _)) = boot(Arc::new(Store::default())) else { return };
    server.world.not_built = Mode::Contain;
    let arrivals = Arrivals::default();
    let after = bob_renamed(&mut server);
    arrivals.queue.lock().unwrap().extend([Arrival::Fault(Fault::not_built("an arrival")), after]);
    server.world.social.backbone = Box::new(arrivals.clone());
    server.tick().expect("the tick");
    assert!(server.world.staff_index.lower_equals("robert").is_some(), "the arrival after it applied");
    assert_eq!(1, *arrivals.ends.lock().unwrap(), "the boundary's end ran");
    assert_eq!(1, server.world.metrics.not_built_count(), "counted as contained");
}
