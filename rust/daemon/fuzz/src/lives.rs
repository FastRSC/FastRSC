//! A world's lives fuzzed (rust/server/fuzz/README.md): players of a lockstep world of the data root, its server whole
//! (its logins, saves and departures) and the translated plugins installed, join as a login admits them and do what a
//! real player's client can: walk, light fires, fight, talk, cast, trade, duel, bank and shop, each a packet of the
//! custom client. Then they leave mid-action as players do: a logout, a dropped connection, a kick, a death, many in
//! one tick, or the realm stopping under them; and join again. A panic, a world failing fast, or a fault out of the
//! server's tick (a live world's crash report) is a crash, and so is a scenario that leaves more events held out of
//! the store than its scripts could still be using ([`LOOSE`]).
//!
//! An input is a scenario (`[conf, seed of 8 bytes, hub]`, then its steps), the choices its steps leave open drawn
//! from a `SplittableRandom` of its seed, so that the input alone replays it. `FASTRSC_SCENARIO=1` prints each step as
//! it is played, which `gh-fuzz fetch` shows of a minimised crash.
//!
//! It needs the data root, named by `FASTRSC_DATA_ROOT`: the nightly's private input (docs/fuzzing.md). Under the
//! fuzzer ([`init`]) each conf's server is booted and installed once, and each input runs in a fork of the process,
//! on a copy of that server.

use crate::snapshot;
use crate::support;
use fastrsc_java::SplittableRandom;
use fastrsc_server::GameServer;
use fastrsc_server::game_server::Host;
use fastrsc_server::model::game_world::NoLog;
use fastrsc_server::model::player::player::Force;
use fastrsc_server::model::player::{Item, Player};
use fastrsc_server::model::{MobRef, PlayerId};
use fastrsc_server::net::Frame;
use fastrsc_server::net::packet_filter::MemoryLists;
use fastrsc_server::persist::login_history::End;
use fastrsc_server::persist::new_character::NewCharacter;
use fastrsc_server::protocol::client_profile::{ClientProfile, Family, LoginLimits};
use fastrsc_server::protocol::codecs::Framing;
use fastrsc_server::protocol::generator::Generator;
use fastrsc_server::protocol::outbound::Outbound;
use fastrsc_server::protocol::outbox::Outbox;
use fastrsc_server::tick::WallClock;
use std::cell::RefCell;
use std::collections::{BTreeMap, HashMap};
use std::mem::ManuallyDrop;
use std::rc::Rc;

/// The confs: custom firemaking and batching (as kimchi's and radium's), and an authentic world.
pub const CONFS: [&str; 2] = ["rsccabbage.conf", "uranium.conf"];
/// Open ground by a bank, shops and NPCs: Varrock's west, Lumbridge, Draynor, Falador.
pub const HUBS: [(i32, i32); 4] = [(120, 648), (220, 440), (130, 504), (215, 300)];
/// Slots a scenario's players take; a step's high nibble names one.
pub const SLOTS: usize = 16;
/// The ticks a scenario may run, its waits and its tail included.
const MAX_TICKS: usize = 1500;
/// The ticks after its last step, for what its steps started to finish.
const TAIL: usize = 8;
/// The most events a scenario may leave out of the store and still held, by scripts and plugin tasks still under
/// way: more is an event whose maker never lets it go, which a player could repeat without end.
const LOOSE: usize = 4 * SLOTS;

/// The custom client's version.
const CUSTOM_CLIENT: i32 = 10010;
const TINDERBOX: i32 = 166;
const LOGS: i32 = 14;
/// What a player joins with, in its pack in this order: a tinderbox first, then logs, food, runes, coins and tools.
const KIT: [(i32, i32); 22] = [
    (TINDERBOX, 1),
    (LOGS, 1),
    (LOGS, 1),
    (LOGS, 1),
    (LOGS, 1),
    (349, 1), // raw shrimp
    (349, 1),
    (350, 1),   // shrimp
    (373, 1),   // lobster
    (138, 1),   // bread
    (66, 1),    // bronze short sword
    (87, 1),    // bronze axe
    (156, 1),   // bronze pickaxe
    (376, 1),   // net
    (10, 5000), // coins
    (33, 500),  // air
    (32, 500),  // water
    (34, 500),  // earth
    (31, 500),  // fire
    (35, 500),  // mind
    (42, 100),  // law
    (41, 100),  // chaos
];

/// The custom client's opcodes (protocol/custom/parser.rs).
mod op {
    pub const WALK_TO_POINT: i32 = 187;
    pub const LOGOUT: i32 = 102;
    pub const ANSWER: i32 = 116;
    pub const NPC_TALK: i32 = 153;
    pub const NPC_COMMAND: i32 = 202;
    pub const NPC_ATTACK: i32 = 190;
    pub const CAST_ON_NPC: i32 = 50;
    pub const NPC_USE_ITEM: i32 = 135;
    pub const PLAYER_USE_ITEM: i32 = 113;
    pub const PLAYER_ATTACK: i32 = 171;
    pub const PLAYER_DUEL: i32 = 103;
    pub const TRADE_REQUEST: i32 = 142;
    pub const FOLLOW: i32 = 165;
    pub const USE_ON_GROUND_ITEM: i32 = 53;
    pub const TAKE: i32 = 247;
    pub const ITEM_ON_ITEM: i32 = 91;
    pub const EQUIP: i32 = 169;
    pub const ITEM_COMMAND: i32 = 90;
    pub const DROP: i32 = 246;
    pub const CAST_ON_SELF: i32 = 137;
    pub const OBJECT_COMMAND: i32 = 136;
    pub const OBJECT_COMMAND2: i32 = 79;
    pub const USE_ON_SCENERY: i32 = 115;
    pub const SHOP_CLOSE: i32 = 166;
    pub const SHOP_BUY: i32 = 236;
    pub const SHOP_SELL: i32 = 221;
    pub const TRADE_ACCEPT_REQUEST: i32 = 55;
    pub const TRADE_DECLINE: i32 = 230;
    pub const TRADE_OFFER: i32 = 46;
    pub const TRADE_ACCEPT: i32 = 104;
    pub const DUEL_ACCEPT: i32 = 176;
    pub const DUEL_ACCEPT2: i32 = 77;
    pub const DUEL_OFFER: i32 = 33;
    pub const PRAYER_ON: i32 = 60;
    pub const PRAYER_OFF: i32 = 254;
    pub const COMBAT_STYLE: i32 = 29;
    pub const BANK_CLOSE: i32 = 212;
    pub const BANK_WITHDRAW: i32 = 22;
    pub const BANK_DEPOSIT: i32 = 23;
}

/// A step's kind, its low nibble.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Join,
    Walk,
    Drop,
    UseOnGround,
    Take,
    Npc,
    Answer,
    Item,
    Spell,
    Other,
    Scenery,
    Interface,
    Leave,
    Crowd,
    Wait,
    Stop,
}

impl Kind {
    pub const ALL: [Kind; 16] = [
        Kind::Join,
        Kind::Walk,
        Kind::Drop,
        Kind::UseOnGround,
        Kind::Take,
        Kind::Npc,
        Kind::Answer,
        Kind::Item,
        Kind::Spell,
        Kind::Other,
        Kind::Scenery,
        Kind::Interface,
        Kind::Leave,
        Kind::Crowd,
        Kind::Wait,
        Kind::Stop,
    ];

    /// The bytes of parameters after its first: a crowd's mask is two more.
    pub fn params(self) -> usize {
        match self {
            Kind::Join | Kind::Stop => 0,
            Kind::Crowd => 3,
            _ => 1,
        }
    }
}

/// How a player leaves (a `Leave` step's parameter, a `Crowd`'s).
const LEAVES: [&str; 5] = ["logout", "disconnect", "kick", "death", "idle"];

/// A client that is sent nothing: what the world sends is not this target's to read.
struct Mute;

impl Generator for Mute {
    fn opcode(&self, _: &Outbound) -> i32 {
        -1
    }

    fn message_writer(&self) -> Family {
        Family::Custom
    }

    fn write(&self, _: &Outbound, _: &mut Outbox) -> Result<bool, fastrsc_server::fault::Fault> {
        Ok(false)
    }

    fn send(&self, _: &Outbound, _: &mut Outbox) -> Result<(), fastrsc_server::fault::Fault> {
        Ok(())
    }
}

struct NoClock;

impl WallClock for NoClock {
    fn millis(&self) -> i64 {
        support::CLOCK_ORIGIN
    }
}

thread_local! {
    /// Each conf's server as booted and installed: what each input's fork starts from. Never dropped, as the
    /// packet target's worlds are not.
    static INSTALLED: ManuallyDrop<RefCell<HashMap<usize, GameServer>>> =
        ManuallyDrop::new(RefCell::new(HashMap::new()));
}

/// A lockstep server of `conf` with the plugins installed, its events' stops checked.
fn boot(conf: usize) -> GameServer {
    let root = support::common::data_root().expect("the data root");
    let overrides: BTreeMap<String, String> = [
        ("test_capability", "true"),
        ("lockstep", "true"),
        ("boot_seed", "7"),
        ("clock_origin", "1750000000000"),
        ("server_port", "0"),
        ("db_type", "sqlite"),
        ("want_feature_websockets", "false"),
    ]
    .iter()
    .map(|(k, v)| (k.to_string(), v.to_string()))
    .collect();
    let loaded = fastrsc_server::boot::load(&root, CONFS[conf], &overrides).expect("the conf loads");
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
        store: None,
        jag_words: fastrsc_server::protocol::JagWords::of(None, None),
    };
    let mut server =
        GameServer::boot(loaded.config, loaded.settings, loaded.image, loaded.census, host).expect("the world boots");
    let plugins = fastrsc_content_api::exec::Listed::of(&server.plugins);
    fastrsc_content_api::exec::install(&mut server.world, &plugins, fastrsc_content::table::make, false)
        .expect("the content installs");
    server.world.events.check_stops(true);
    server
}

/// Boots every conf's server and installs it, and sets up the forks: what the fuzzer calls before the first input.
pub fn init() {
    fastrsc_server::stack::sized(8 << 20, 2 << 20);
    for conf in 0..CONFS.len() {
        let s = boot(conf);
        INSTALLED.with(|i| i.borrow_mut().insert(conf, s));
    }
    snapshot::init();
}

/// The scenario `data` on a fork of its conf's installed server, after [`init`]; else on a server booted for it.
pub fn world_lives(data: &[u8]) {
    if data.len() < 10 {
        return;
    }
    let conf = usize::from(data[0]) % CONFS.len();
    if !snapshot::ready() {
        play(&mut boot(conf), data);
        return;
    }
    let on_installed = || {
        INSTALLED.with(|i| {
            let mut i = i.borrow_mut();
            play(i.get_mut(&conf).expect("every conf installed at init"), data);
        })
    };
    if snapshot::in_fork(on_installed) {
        return;
    }
    on_installed();
    panic!("an input that ended its fork abnormally ran through on the server it was forked from");
}

/// A scenario as it is played.
struct Play<'a> {
    server: &'a mut GameServer,
    random: SplittableRandom,
    hub: (i32, i32),
    players: [Option<PlayerId>; SLOTS],
    joins: [u32; SLOTS],
    ticks: usize,
    say: bool,
}

fn play(server: &mut GameServer, data: &[u8]) {
    let seed = i64::from_le_bytes(data[1..9].try_into().expect("8 bytes"));
    let hub = HUBS[usize::from(data[9]) % HUBS.len()];
    let say = std::env::var("FASTRSC_SCENARIO").is_ok_and(|v| v == "1");
    if say {
        eprintln!(
            "scenario conf={} seed={seed:#018x} hub={},{}",
            CONFS[usize::from(data[0]) % CONFS.len()],
            hub.0,
            hub.1
        );
    }
    let mut p = Play {
        server,
        random: SplittableRandom::new(seed),
        hub,
        players: [None; SLOTS],
        joins: [0; SLOTS],
        ticks: 0,
        say,
    };
    let mut at = 10;
    while at < data.len() && p.ticks < MAX_TICKS {
        let b = data[at];
        let kind = Kind::ALL[usize::from(b & 15)];
        let slot = usize::from(b >> 4);
        let n = kind.params();
        if data.len() - at - 1 < n {
            break;
        }
        let params = &data[at + 1..at + 1 + n];
        at += 1 + n;
        if p.say {
            eprintln!("  {kind:?} slot={slot} {params:?}");
        }
        if !p.step(kind, slot, params) {
            return;
        }
    }
    for _ in 0..TAIL {
        p.tick();
    }
    let events = &p.server.world.events;
    let loose = events.live() - events.listed();
    if p.say {
        eprintln!("  events: {} in the store, {loose} out of it", events.listed());
    }
    assert!(loose <= LOOSE, "{loose} events out of the store are still held once the scenario has ended");
}

fn shorts(values: &[i32]) -> Vec<u8> {
    values.iter().flat_map(|v| (*v as i16).to_be_bytes()).collect()
}

impl Play<'_> {
    /// One tick of the server, as the live driver runs it: a fault the tick does not take, or a world failing fast,
    /// is a crash.
    fn tick(&mut self) {
        // A live world writes a crash report of what its tick throws; under the test capability a failing fast is
        // one.
        if let Some(e) = self.server.live_tick_reporting(&mut |_, _| {}) {
            panic!("the tick threw: {e}");
        }
        assert!(!self.server.failed_fast(), "the world failed fast");
        self.ticks += 1;
        // A player its server let go is gone from its slot.
        for s in &mut self.players {
            if let Some(p) = *s
                && (!self.server.world.has_player(p) || !self.server.world.roster.has(&self.server.world.players, p))
            {
                *s = None;
            }
        }
    }

    fn send(&mut self, p: PlayerId, opcode: i32, payload: Vec<u8>) {
        let n = payload.len() as i32;
        self.server.world.player_mut(p).incoming.push_back(Frame::read(opcode, payload, n, true));
    }

    fn at(&self, p: PlayerId) -> (i32, i32) {
        let q = self.server.world.player(p);
        (q.mob.x, q.mob.y)
    }

    fn pack(&self, p: PlayerId) -> usize {
        self.server.world.player(p).inventory.len()
    }

    /// The NPCs within 6 tiles of `p`, by index.
    fn npcs_near(&self, p: PlayerId) -> Vec<(i32, i32, i32)> {
        let (x, y) = self.at(p);
        let w = &self.server.world;
        w.npcs
            .iter()
            .flatten()
            .map(|&n| w.npc(n))
            .filter(|n| !n.mob.removed && (n.mob.x - x).abs() <= 6 && (n.mob.y - y).abs() <= 6)
            .map(|n| (n.index, n.mob.x, n.mob.y))
            .collect()
    }

    /// The scenery within 2 tiles of `p`, nearest first.
    fn scenery_near(&self, p: PlayerId) -> Vec<(i32, i32)> {
        let (x, y) = self.at(p);
        let w = &self.server.world;
        let mut found = Vec::new();
        for d in 0i32..=2 {
            for dx in -d..=d {
                for dy in -d..=d {
                    if dx.abs().max(dy.abs()) == d && w.scenery_changes.scenery_at(&w.regions, x + dx, y + dy).is_some()
                    {
                        found.push((x + dx, y + dy));
                    }
                }
            }
        }
        found
    }

    /// The ground items within 2 tiles of `p`, nearest first: tile and id.
    fn ground_near(&self, p: PlayerId) -> Vec<(i32, i32, i32)> {
        let (x, y) = self.at(p);
        let w = &self.server.world;
        let mut found = Vec::new();
        for d in 0i32..=2 {
            for dx in -d..=d {
                for dy in -d..=d {
                    if dx.abs().max(dy.abs()) == d {
                        for g in w.ground.at(x + dx, y + dy) {
                            found.push((x + dx, y + dy, w.ground.get(*g).id));
                        }
                    }
                }
            }
        }
        found
    }

    /// The step; false once the realm has stopped.
    fn step(&mut self, kind: Kind, slot: usize, params: &[u8]) -> bool {
        let b = params.first().copied().unwrap_or(0);
        match kind {
            Kind::Join => self.join(slot),
            Kind::Wait => {
                let n = (1 + usize::from(b & 63)) * if b & 64 != 0 { 8 } else { 1 };
                for _ in 0..n.min(MAX_TICKS - self.ticks) {
                    self.tick();
                }
            }
            Kind::Stop => {
                self.server.stop(true);
                return false;
            }
            Kind::Crowd => {
                let mask = u16::from_be_bytes([params[1], params[2]]);
                let slots: Vec<usize> = (0..SLOTS).filter(|s| mask & (1 << s) != 0).collect();
                // Its low two bits 3: the slots join; else they leave as its high bits say.
                for s in slots {
                    if b & 3 == 3 {
                        self.join(s);
                    } else if let Some(p) = self.players[s] {
                        self.leave(p, usize::from(b >> 2));
                    }
                }
                self.tick();
            }
            _ => {
                let Some(p) = self.players[slot] else { return true };
                self.act(p, slot, kind, b);
            }
        }
        true
    }

    /// A player in `slot` as a login and its join leave one: its row in the store, its account fenced, in its region
    /// and the world list, with the kit; none while the slot's character is still fenced, as a login is refused.
    fn join(&mut self, slot: usize) {
        if self.players[slot].is_some() {
            return;
        }
        let name = format!("lives{slot}");
        let hash = fastrsc_server::protocol::names::username_to_hash(&name);
        let server = &mut *self.server;
        let skills = server.world.skills.count();
        let store = server.logins.store().clone();
        let (x, y) = (self.hub.0 + (slot % 4) as i32, self.hub.1 + (slot / 4) as i32);
        let row = match store.load(&name).take() {
            Some(Ok(Some(row))) => row,
            _ => match store
                .create(NewCharacter {
                    username: name.clone(),
                    password: String::new(),
                    creation_ip: "127.0.0.1".to_string(),
                    last_ip: "127.0.0.1".to_string(),
                    group_id: 10,
                    x,
                    y,
                    created_at: 0,
                    last_login: 0,
                    level: vec![10; skills],
                    xp: vec![0; skills],
                })
                .take()
            {
                Some(Ok(row)) => row,
                _ => return,
            },
        };
        let prayers = server.world.image.definitions.prayers.len();
        let mut q = Player::new(name, hash, skills, prayers);
        q.set_database_id(row.id);
        let now = server.world.game_time();
        q.session_start = now;
        q.last_exchange_time = now;
        q.last_client_activity = now;
        q.last_save_time = now;
        q.last_timed_event = now;
        q.last_moved = now;
        q.password = Some(String::new());
        if q.membership.admitted().is_err() {
            return;
        }
        q.logged_in = true;
        q.level.fill(60);
        q.max_level.fill(60);
        q.mob.x = x;
        q.mob.y = y;
        for (id, amount) in KIT {
            q.inventory.push(Item::new(id, amount, false, false));
        }
        // The custom client's version with the limits the launcher's client sends at login.
        let limits = LoginLimits {
            max_item_id: 1400,
            max_npc_id: 800,
            max_scenery_id: 1200,
            max_boundary_id: 220,
            max_animation_id: 300,
            max_skin_color: 10,
            android_client: false,
        };
        q.profile = Rc::new(ClientProfile::of(CUSTOM_CLIENT, limits, false).expect("the custom client's profile"));
        q.out.plain(Framing::U16, Rc::new(Mute));
        let p = server.world.make_player(q);
        // Fenced still (its final save unanswered): the login is refused, and the object nothing holds is taken back.
        if server.logins.fence.loaded(&server.world, p).is_err() {
            return;
        }
        server.world.hold_player(p);
        server.logins.fence.admitted(&server.world, p).expect("fenced as loaded");
        let w = &mut server.world;
        w.regions.moved_player(&mut w.players, p);
        if w.roster.put(&mut w.players, p, slot).is_err() {
            return;
        }
        fastrsc_server::player::friends::entered(w, p).expect("in the friend index");
        if let Err(e) = fastrsc_server::player::player_events::joined(w, p) {
            assert!(e.is_runtime(), "the join stopped the world: {e}");
        }
        self.players[slot] = Some(p);
        self.joins[slot] += 1;
    }

    /// `p` leaves as `how` (of [`LEAVES`]) says.
    fn leave(&mut self, p: PlayerId, how: usize) {
        if self.say {
            eprintln!("    {} leaves: {}", self.server.world.player(p).username, LEAVES[how % LEAVES.len()]);
        }
        match how % LEAVES.len() {
            0 => self.send(p, op::LOGOUT, Vec::new()),
            1 => {
                let q = self.server.world.player_mut(p);
                q.connection_closed = true;
                q.unregister_with(Force::WaitUntilCombatEnds, Some(End::ConnectionLost), None);
            }
            2 => self.server.world.player_mut(p).unregister_with(Force::Forced, Some(End::Kicked), None),
            3 => {
                let killer = self.npcs_near(p).first().and_then(|&(index, ..)| {
                    self.server.world.npcs.get(index as usize).copied().flatten().map(MobRef::Npc)
                });
                if let Err(e) = fastrsc_server::player::death::killed_by(&mut self.server.world, p, killer) {
                    assert!(e.is_runtime(), "a death stopped the world: {e}");
                }
            }
            _ => self.server.world.player_mut(p).unregister_with(Force::Forced, Some(End::Idle), None),
        }
    }

    /// What `p`'s client sends for `kind`, `b` its parameter; the choices it leaves open drawn from the seed's stream.
    fn act(&mut self, p: PlayerId, slot: usize, kind: Kind, b: u8) {
        let b32 = i32::from(b);
        let pack = self.pack(p).max(1) as i32;
        match kind {
            Kind::Walk => {
                let (x, y) = self.at(p);
                self.send(p, op::WALK_TO_POINT, shorts(&[x + (b32 & 7) - 3, y + ((b32 >> 3) & 7) - 3]));
            }
            Kind::Drop => {
                let mut payload = shorts(&[b32 % pack]);
                payload.extend_from_slice(&1i32.to_be_bytes());
                self.send(p, op::DROP, payload);
            }
            Kind::UseOnGround => {
                let near = self.ground_near(p);
                if let Some(&(x, y, id)) = near.get((b32 >> 5) as usize % near.len().max(1)) {
                    if self.say {
                        eprintln!("    on {id} at {x},{y}");
                    }
                    self.send(p, op::USE_ON_GROUND_ITEM, shorts(&[x, y, (b32 & 31) % pack, id]));
                }
            }
            Kind::Take => {
                let near = self.ground_near(p);
                if let Some(&(x, y, id)) = near.get(b as usize % near.len().max(1)) {
                    self.send(p, op::TAKE, shorts(&[x, y, id]));
                }
            }
            Kind::Npc => {
                let near = self.npcs_near(p);
                let Some(&(index, ..)) = near.get((b32 >> 3) as usize % near.len().max(1)) else { return };
                match b & 7 {
                    0 | 1 => self.send(p, op::NPC_ATTACK, shorts(&[index])),
                    2 | 3 => self.send(p, op::NPC_TALK, shorts(&[index])),
                    4 => self.send(p, op::NPC_COMMAND, shorts(&[index])),
                    5 => {
                        let item = self.random.next_int_bound(pack);
                        self.send(p, op::NPC_USE_ITEM, shorts(&[index, item]));
                    }
                    _ => {
                        let spell = self.random.next_int_bound(self.spells());
                        self.send(p, op::CAST_ON_NPC, shorts(&[spell, index]));
                    }
                }
            }
            Kind::Answer => self.send(p, op::ANSWER, vec![b % 5]),
            Kind::Item => {
                let slot_index = (b32 >> 2) % pack;
                match b & 3 {
                    0 => {
                        let mut payload = shorts(&[slot_index]);
                        payload.extend_from_slice(&1i32.to_be_bytes());
                        payload.push(0);
                        self.send(p, op::ITEM_COMMAND, payload);
                    }
                    1 => {
                        let other = self.random.next_int_bound(pack);
                        self.send(p, op::ITEM_ON_ITEM, shorts(&[slot_index, other]));
                    }
                    _ => self.send(p, op::EQUIP, shorts(&[slot_index])),
                }
            }
            Kind::Spell => {
                let spell = b32 % self.spells();
                self.send(p, op::CAST_ON_SELF, shorts(&[spell]));
            }
            Kind::Other => {
                let Some(other) = self.players[(b >> 3) as usize % SLOTS].filter(|&o| o != p) else { return };
                let index = self.server.world.player(other).index;
                match b & 7 {
                    0 => self.send(p, op::TRADE_REQUEST, shorts(&[index])),
                    1 => self.send(p, op::TRADE_ACCEPT_REQUEST, Vec::new()),
                    2 => {
                        let id = self.server.world.player(p).inventory.get(0).map_or(10, |i| i.id());
                        let mut payload = vec![1];
                        payload.extend(shorts(&[id]));
                        payload.extend_from_slice(&1i32.to_be_bytes());
                        payload.extend(shorts(&[0]));
                        let offer = if self.random.next_int_bound(2) == 0 { op::TRADE_OFFER } else { op::DUEL_OFFER };
                        self.send(p, offer, payload);
                    }
                    3 => {
                        let accept = [op::TRADE_ACCEPT, op::DUEL_ACCEPT, op::DUEL_ACCEPT2, op::TRADE_DECLINE]
                            [self.random.next_int_bound(4) as usize];
                        self.send(p, accept, Vec::new());
                    }
                    4 => self.send(p, op::PLAYER_DUEL, shorts(&[index])),
                    5 => self.send(p, op::FOLLOW, shorts(&[index])),
                    6 => self.send(p, op::PLAYER_ATTACK, shorts(&[index])),
                    _ => {
                        let item = self.random.next_int_bound(pack);
                        self.send(p, op::PLAYER_USE_ITEM, shorts(&[index, item]));
                    }
                }
            }
            Kind::Scenery => {
                let near = self.scenery_near(p);
                let Some(&(x, y)) = near.get((b32 >> 2) as usize % near.len().max(1)) else { return };
                match b & 3 {
                    0 => self.send(p, op::OBJECT_COMMAND, shorts(&[x, y])),
                    1 => self.send(p, op::OBJECT_COMMAND2, shorts(&[x, y])),
                    _ => {
                        let item = self.random.next_int_bound(pack);
                        self.send(p, op::USE_ON_SCENERY, shorts(&[x, y, item]));
                    }
                }
            }
            Kind::Interface => {
                let id = self.server.world.player(p).inventory.get((b32 >> 3) as usize).map_or(10, |i| i.id());
                match b & 7 {
                    0 => {
                        let mut payload = shorts(&[id]);
                        payload.extend_from_slice(&1i32.to_be_bytes());
                        self.send(p, op::BANK_DEPOSIT, payload);
                    }
                    1 => {
                        let mut payload = shorts(&[id]);
                        payload.extend_from_slice(&1i32.to_be_bytes());
                        payload.push(0);
                        self.send(p, op::BANK_WITHDRAW, payload);
                    }
                    2 => self.send(p, op::BANK_CLOSE, Vec::new()),
                    3 => {
                        let bought = self.random.next_int_bound(1300);
                        self.send(p, op::SHOP_BUY, shorts(&[bought, 0, 1]));
                    }
                    4 => self.send(p, op::SHOP_SELL, shorts(&[id, 0, 1])),
                    5 => self.send(p, op::SHOP_CLOSE, Vec::new()),
                    6 => {
                        let prayer = self.random.next_int_bound(14) as u8;
                        let toggle = if b & 8 != 0 { op::PRAYER_OFF } else { op::PRAYER_ON };
                        self.send(p, toggle, vec![prayer]);
                    }
                    _ => self.send(p, op::COMBAT_STYLE, vec![b >> 6]),
                }
            }
            Kind::Leave => self.leave(p, usize::from(b)),
            Kind::Join | Kind::Crowd | Kind::Wait | Kind::Stop => unreachable!("not a player's step: {slot}"),
        }
    }

    fn spells(&self) -> i32 {
        (self.server.world.image.definitions.spells.len() as i32).max(1)
    }
}

/// A scenario the seed's stream makes: plays of what players do, a few players at a time, then their leaving, many
/// at once or one by one, waits long enough for what they started (a fire burns out after a minute), and joins
/// again. The fuzzer's seeds.
pub fn scenario(seed: i64) -> Vec<u8> {
    let mut r = SplittableRandom::new(seed);
    let mut out = vec![r.next_int_bound(CONFS.len() as i32) as u8];
    out.extend_from_slice(&seed.to_le_bytes());
    out.push(r.next_int_bound(HUBS.len() as i32) as u8);
    let players = 1 + r.next_int_bound(SLOTS as i32) as usize;
    let step = |out: &mut Vec<u8>, kind: Kind, slot: usize, params: &[u8]| {
        out.push((slot as u8) << 4 | Kind::ALL.iter().position(|k| *k == kind).expect("a kind") as u8);
        out.extend_from_slice(params);
    };
    let wait = |out: &mut Vec<u8>, ticks: i32| {
        let b = if ticks > 64 { 64 | ((ticks / 8 - 1).clamp(0, 63) as u8) } else { (ticks - 1).clamp(0, 63) as u8 };
        out.push(Kind::ALL.iter().position(|k| *k == Kind::Wait).expect("a kind") as u8);
        out.push(b);
    };
    for s in 0..players {
        step(&mut out, Kind::Join, s, &[]);
    }
    wait(&mut out, 2);
    for _ in 0..1 + r.next_int_bound(6) {
        let mut fires = Vec::new();
        for s in 0..players {
            match r.next_int_bound(6) {
                // A fire: logs dropped, and once they lie, the tinderbox used on them, its batch running.
                0 | 1 => {
                    step(&mut out, Kind::Drop, s, &[1]);
                    fires.push(s);
                }
                2 => step(&mut out, Kind::Npc, s, &[r.next_int_bound(256) as u8]),
                3 => step(&mut out, Kind::Other, s, &[r.next_int_bound(256) as u8]),
                4 => step(&mut out, Kind::Spell, s, &[r.next_int_bound(256) as u8]),
                _ => step(&mut out, Kind::ALL[1 + r.next_int_bound(11) as usize], s, &[r.next_int_bound(256) as u8]),
            }
        }
        wait(&mut out, 1 + r.next_int_bound(8));
        if !fires.is_empty() {
            for s in fires {
                step(&mut out, Kind::UseOnGround, s, &[0]);
            }
            wait(&mut out, 4 + r.next_int_bound(6));
        }
    }
    // The leaving: all in one tick, or one by one.
    if r.next_int_bound(2) == 0 {
        let mask = ((1u32 << players) - 1) as u16;
        let how = (r.next_int_bound(LEAVES.len() as i32) as u8) << 2;
        out.push(Kind::ALL.iter().position(|k| *k == Kind::Crowd).expect("a kind") as u8);
        out.push(how);
        out.extend_from_slice(&mask.to_be_bytes());
    } else {
        for s in 0..players {
            step(&mut out, Kind::Leave, s, &[r.next_int_bound(LEAVES.len() as i32) as u8]);
            wait(&mut out, 1 + r.next_int_bound(3));
        }
    }
    wait(&mut out, 120 + r.next_int_bound(200));
    // They join again, all in one tick or one by one, while their last sessions may still depart.
    if r.next_int_bound(3) == 0 {
        if r.next_int_bound(2) == 0 {
            let mask = ((1u32 << players) - 1) as u16;
            out.push(Kind::ALL.iter().position(|k| *k == Kind::Crowd).expect("a kind") as u8);
            out.push(3);
            out.extend_from_slice(&mask.to_be_bytes());
        } else {
            for s in 0..players {
                step(&mut out, Kind::Join, s, &[]);
            }
        }
        wait(&mut out, 4);
        if r.next_int_bound(2) == 0 {
            step(&mut out, Kind::Stop, 0, &[]);
        }
    }
    out
}
