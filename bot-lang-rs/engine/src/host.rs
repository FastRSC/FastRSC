//! A bot's client as its script reads it (bot_lang::Host): `bot`'s facts and those of what it sees from its view
//! (`bot_view::View`) and its world's tables, a few its view does not carry from what its client follows (`Seat`:
//! fatigue, sleep, shops, messages heard), the defs from the realm's game data, and `bot.route` from the walker's
//! navigators (`walker::Walk`). As the lab's lang/host.ts and game/facts.ts answer, but for what the ruler's notes (its main.rs)
//! leave out.

use crate::clock::now_ns;
use crate::data::{self, Defs, ITEM, NPC, PRAYER, SCENERY, SKILLS, SPELL, STOCK_SKILLS, WALL};
use crate::packet::{On, Open, Packet};
use crate::pvp::{self, Reach};
use crate::realm::{Realm, chebyshev, reach_tiles};
use crate::runner::Client;
use crate::tables::{Mob, Read as Went, Tables, in_grid};
use crate::trading::TradeWindow;
use crate::{FATIGUE_MAX, INV, Seat};
use bot_lang::api::{
    CALL_NODE, Command, CompareOp, HEARD_FRESH, HEARD_LINE, HEARD_SCAN, NEAREST_FRESH, NEAREST_STEPS, Name,
    PLAYER_FRIEND, PLAYER_LINE_WALK, PLAYER_NAME, PLAYER_NAMES_LARGE, PLAYER_NAMES_SMALL, PLAYER_SORTED, PLAYER_TEST,
    ROUTE_PLAN, ROUTES_KEPT, SIGHT_TEST, SIGHT_WALK, TEXT_SHIFT, TICK_FEE, VIEW_AT, VIEW_CELL, VIEW_ITEM, host_cost,
    nearest_units, route_step_units, walker_allowance,
};
use bot_lang::mem::MemStore;
use bot_lang::sets::Set;
use bot_lang::sight::{self, SIGHT_BLOCK};
use bot_lang::walks::{self, Flight};
use bot_lang::{Cx, ELEM_MOST, ELEMS_MOST, Elem, Inputs, Lin, Made, Operand, Other, Test, Value};
use bot_view::{FLAG_BANK, FLAG_FIGHTING, ITEM_NOTED, ITEM_WORN, NONE16, View};
use std::fmt::Write;
use std::hash::{Hash, Hasher};
use crate::walker::act::{GroundAct, in_live_chunks};
pub use crate::walker::act::{LOC_REACH, SCENERY_EXTENT};
use crate::walker::cross::Act;
use crate::walker::engage::Rule;
use crate::walker::live::{self, Npcs};
use crate::walker::sites::{FAR, Site};
use crate::walker::step::{
    Act as StepAct, Click, Commands, Doors, Engage, MAX_NEAREST_TARGETS, MobReach, Out, PLAN_PRICE, ReachedMob,
    Target, in_mob_view,
};
use crate::walker::world::{DX, DY};
use crate::walker::{Nav, Profile, Scratch, Walk};

type V = Value<Packet>;

/// A route step's kinds, as `step.kind` answers them: `Set::Kind`'s ids.
const ROUTE_KINDS: [&str; 13] = [
    "walk",
    "npcBlocking",
    "interact",
    "talk",
    "use",
    "useOnItem",
    "equip",
    "unequip",
    "answer",
    "cast",
    "itemCommand",
    "buy",
    "wait",
];

/// A route step's kind, by its name in `ROUTE_KINDS`.
const fn kind(name: &str) -> V {
    const fn same(a: &[u8], b: &[u8]) -> bool {
        if a.len() != b.len() {
            return false;
        }
        let mut i = 0;
        while i < a.len() && a[i] == b[i] {
            i += 1;
        }
        i == a.len()
    }
    let mut i = 0;
    while !same(name.as_bytes(), ROUTE_KINDS[i].as_bytes()) {
        i += 1;
    }
    Value::Sym { set: Set::Kind, id: i as u16 }
}

mod loadout;
mod shop;
mod trip;
use loadout::banks_of_goal;

/// What a bank command warns while the bank is closed: the server drops it and marks the player suspicious
/// (BankHandler.java:33-38).
const BANK_CLOSED: &str = "The bank is not open";

/// Coins' item id (ItemId.java:24).
const COINS: u16 = 10;

/// The kinds of handle, by number.
/// The combat styles by number, as the lab names them (lang/host.ts `COMBAT_STYLES`): `Set::CombatStyle`'s ids.
pub const COMBAT_STYLES: [&str; 4] = ["Controlled", "Aggressive", "Accurate", "Defensive"];

/// The equipment's bonuses, as the stats tab's "Equipment Status" names them, in the order the world sends them:
/// `Set::EquipmentStat`'s ids.
pub const EQUIPMENT_STATS: [&str; 5] = ["Armour", "WeaponAim", "WeaponPower", "Magic", "Prayer"];

pub const SLOT: u8 = 0;
pub const WORN: u8 = 1;
pub const K_SCENERY: u8 = 2;
pub const K_WALL: u8 = 3;
pub const K_NPC: u8 = 4;
pub const PLAYER: u8 = 5;
pub const GROUND: u8 = 6;
pub const ROUTE: u8 = 7;
/// A tile of a route's walk, its id `x << 16 | y`.
pub const TILE: u8 = 8;
/// A trade request, a trade window and a private message, by their numbers (trading.rs); an item of a trade's offer by
/// its window's number, its side's (0 theirs, 1 ours) and its place in that side's offer, `TRADE_ITEMS` a window.
pub const TRADE_REQUEST: u8 = 9;
pub const TRADE: u8 = 10;
pub const TRADE_ITEM: u8 = 11;
pub const PRIVATE_MESSAGE: u8 = 12;
const TRADE_ITEMS: u64 = 65536;
pub const KINDS: [&str; 13] = [
    "slot",
    "worn",
    "scenery",
    "wall",
    "npc",
    "player",
    "ground",
    "route",
    "tile",
    "tradeRequest",
    "trade",
    "tradeItem",
    "privateMessage",
];

/// Each kind of handle's `kind` as a script reads it (bot.d.ts `readonly kind: "npc"`), by its number: none for a route
/// step, whose `kind` is its step's, and for a route's tile, which has none.
const THING_KINDS: [Option<&str>; KINDS.len()] = [
    Some("inventoryItem"),
    Some("inventoryItem"),
    Some("scenery"),
    Some("wall"),
    Some("npc"),
    Some("player"),
    Some("groundItem"),
    None,
    None,
    Some("tradeRequest"),
    Some("tradeWindow"),
    Some("tradeItem"),
    Some("privateMessage"),
];

/// `THING_KINDS` as `Set::Kind`'s ids.
pub fn thing_kind(kind: u8) -> Option<u16> {
    static IDS: std::sync::LazyLock<Vec<Option<u16>>> =
        std::sync::LazyLock::new(|| THING_KINDS.iter().map(|k| k.and_then(|k| Set::Kind.id(k))).collect());
    IDS.get(kind as usize).copied().flatten()
}

/// The most of an item a trade offers: the client's int.
const MOST_OFFERED: f64 = i32::MAX as f64;
/// The longest name and private message a script sends, in characters: an account's name at most, and a line well
/// within what the chat cipher holds (ChatCipher's `MESSAGE_BUFFER`).
const NAME_MOST: usize = 12;
const PRIVATE_MOST: usize = 80;

/// A step of a route, as `bot.route` hands it to a script and `bot.walkTo` takes it.
#[derive(Clone, Copy)]
pub enum RouteStep {
    /// A walk to its last tile, and the door clicked behind it.
    Walk(u16, u16, Option<Door>),
    /// A click on a boundary (x, y, dir), a scenery (x, y) or an NPC (its index in x), with its def's command.
    Interact {
        kind: u8,
        x: u16,
        y: u16,
        dir: u8,
        command: u8,
    },
    /// A crossing's act (`cross::Act`) of another kind than a click: as the lab's route hands them out.
    Talk(u16),
    Use {
        item: (u8, u8),
        on: Door,
    },
    Answer(u8),
    Equip(u8),
    Unequip((u8, u8)),
    Cast {
        spell: u16,
        on: Option<Door>,
    },
    ItemCommand((u8, u8)),
    /// An item held used on another: a routine's crossing's.
    UseOnItem {
        item: (u8, u8),
        on: (u8, u8),
    },
    /// A buy of `amount` of item `item` from the open shop: a routine's crossing's.
    Buy {
        item: u16,
        amount: u16,
    },
    /// An NPC of this server index and def id holds the walk's next tile, with no way round it: nothing is sent.
    NpcBlocking {
        npc: u16,
        id: u16,
    },
    Wait,
}

/// A door a route's walk clicks: a boundary (x, y, dir) or a scenery (x, y), with its def's first command; or what a
/// crossing's act is on, an NPC too (its index in x).
#[derive(Clone, Copy)]
pub struct Door {
    pub kind: u8,
    pub x: u16,
    pub y: u16,
    pub dir: u8,
}

/// The step the walker's crossing act is to the script (the lab's route.ts `stepOf`), the ride told the seat for the
/// act it is taken by (`Seat::ride`): its click, its item used, its NPC talked to or commanded, its spell. An answer, or
/// an item put on or taken off before it, tells none.
pub fn crossing_step<S: Seat>(seat: &mut S, nav: &Nav, act: Act) -> Option<RouteStep> {
    use crate::walker::cross::Item as It;
    let item = |i: It| match i {
        It::Slot(k) => (SLOT, k),
        It::Worn(k) => (WORN, k),
    };
    let wall = |x, y, dir| Door { kind: K_WALL, x, y, dir };
    let scenery = |x, y| Door { kind: K_SCENERY, x, y, dir: 0 };
    let npc = |n: u16| Door { kind: K_NPC, x: n, y: 0, dir: 0 };
    let (step, on) = match act {
        Act::Wall { x, y, dir, second } => {
            (RouteStep::Interact { kind: K_WALL, x, y, dir, command: 1 + second as u8 }, Some(wall(x, y, dir)))
        }
        Act::Scenery { x, y, second } => {
            (RouteStep::Interact { kind: K_SCENERY, x, y, dir: 0, command: 1 + second as u8 }, Some(scenery(x, y)))
        }
        Act::NpcCommand { npc: n, second } => {
            (RouteStep::Interact { kind: K_NPC, x: n, y: 0, dir: 0, command: 1 + second as u8 }, Some(npc(n)))
        }
        Act::Talk { npc: n } => (RouteStep::Talk(n), Some(npc(n))),
        Act::UseOnWall { item: i, x, y, dir } => {
            (RouteStep::Use { item: item(i), on: wall(x, y, dir) }, Some(wall(x, y, dir)))
        }
        Act::UseOnScenery { item: i, x, y } => {
            (RouteStep::Use { item: item(i), on: scenery(x, y) }, Some(scenery(x, y)))
        }
        Act::UseOnNpc { item: i, npc: n } => (RouteStep::Use { item: item(i), on: npc(n) }, Some(npc(n))),
        Act::CastOnSelf { spell } => {
            (RouteStep::Cast { spell, on: None }, Some(Door { kind: SLOT, x: 0, y: 0, dir: 0 }))
        }
        Act::CastOnScenery { spell, x, y } => (RouteStep::Cast { spell, on: Some(scenery(x, y)) }, Some(scenery(x, y))),
        Act::ItemCommand { item: i } => {
            (RouteStep::ItemCommand(item(i)), Some(Door { kind: SLOT, x: 0, y: 0, dir: 0 }))
        }
        Act::Answer { option } => (RouteStep::Answer(option), None),
        Act::Wear { slot } => (RouteStep::Equip(slot), None),
        Act::Unwear { item: i } => (RouteStep::Unequip(item(i)), None),
        Act::UseOnItem { item: i, on } => (RouteStep::UseOnItem { item: item(i), on: item(on) }, None),
        Act::Buy { id, count } => (RouteStep::Buy { item: id, amount: count }, None),
    };
    if let Some(on) = on {
        let (transport, landing) = nav.crossing().expect("a crossing's act with no crossing under way");
        if !seat.ride(on, transport, landing) {
            return None;
        }
    }
    Some(step)
}

/// A crossing's act on a thing the bot's world does not hold, as its fault says it: a fact the world cannot give, which
/// stops the bot's script, as the lab's route.ts `crossStep` does.
pub fn unheld(act: Act) -> String {
    format!("the route's crossing acts on a thing the bot does not see: {act:?}")
}

/// A plan of `bot.route` (`Walking::plan_trips`): its call's near-walk work too, and the goal's tiles.
#[derive(Clone)]
pub struct PlanTrip {
    pub ns: u32,
    pub cpu_ns: u32,
    pub work: u32,
    /// The plan's own counted work (`NavState::plan_work`).
    pub plan_work: u32,
    pub from: (u16, u16),
    pub to: (u16, u16),
    /// Its profile's key among its thread's (`account::Profiles::get`).
    pub key: u64,
    pub goals: Vec<u32>,
}

/// Whether each `bot.route` step reads its thread's CPU time (`RULER_PLAN_CPU=1`), for its plans' times without a
/// stall of the core: a read is a system call of about a µs on the reference machine, inside the step's timed answer.
/// Otherwise a plan's CPU time is its wall time.
fn plan_cpu() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var("RULER_PLAN_CPU").is_ok_and(|v| v == "1"))
}

/// The calling thread's CPU time in ns, of `clock_gettime`'s `CLOCK_THREAD_CPUTIME_ID` on Linux and Apple's systems.
/// Elsewhere (Windows, whose thread times move in scheduler quanta, and WebAssembly, which has none) the engine's
/// clock's: a plan's CPU time is then its wall time, as with `RULER_PLAN_CPU` off.
#[cfg(any(target_os = "linux", target_os = "android", target_vendor = "apple"))]
pub fn thread_cpu_ns() -> u64 {
    #[repr(C)]
    struct Timespec {
        sec: i64,
        nsec: i64,
    }
    unsafe extern "C" {
        fn clock_gettime(clock: i32, t: *mut Timespec) -> i32;
    }
    #[cfg(not(target_vendor = "apple"))]
    const CLOCK_THREAD_CPUTIME_ID: i32 = 3;
    #[cfg(target_vendor = "apple")]
    const CLOCK_THREAD_CPUTIME_ID: i32 = 16;
    let mut t = Timespec { sec: 0, nsec: 0 };
    // SAFETY: a valid out pointer.
    unsafe { clock_gettime(CLOCK_THREAD_CPUTIME_ID, &mut t) };
    t.sec as u64 * 1_000_000_000 + t.nsec as u64
}

#[cfg(not(any(target_os = "linux", target_os = "android", target_vendor = "apple")))]
pub fn thread_cpu_ns() -> u64 {
    now_ns()
}

/// Of `nearest*`'s searches: those of mobs or items from one of the last two tiles the bot searched them from, and
/// the others; and the scenery asked of, by its place, id and direction.
#[cfg(feature = "measure")]
#[derive(Default)]
pub struct NearCache {
    pub tiles: std::collections::HashMap<usize, [u32; 2]>,
    pub hits: u64,
    pub misses: u64,
    pub sites: std::collections::HashSet<(u16, u16, u16, u8)>,
}

/// What the walker cost and did, over the run.
#[derive(Default)]
pub struct Walking {
    /// Whether each call is recorded (`plan_times`, `plan_trips`, `step_times`, `near_units`, `route_calls`, `plan_calls`): for a
    /// run that reads them, which reserves their room up front, since a list grown in a bot's tick lands in its time.
    pub record: bool,
    /// Time in `bot.route`'s `Walk::step`, and in the steps that planned; plans made, their times.
    pub nav_ns: u64,
    pub plan_ns: u64,
    pub plans: u64,
    pub plan_times: Vec<u32>,
    /// Each plan of `bot.route`: its wall time and its thread's CPU time in ns (which a stall of the core for another
    /// task leaves out), where the bot stood, the tile asked and its profile's key.
    pub plan_trips: Vec<PlanTrip>,
    /// The crossings the walker gave up, by transport and why (`Out::Stuck`), each counted once a goal.
    pub stuck_by: std::collections::HashMap<(u32, String), u64>,
    /// Each step that planned nothing: its time and the walker's work in it (`Local::work`), for `ROUTE_STEP`.
    pub step_times: Vec<(u32, u32)>,
    pub calls: u64,
    /// What the routes said: walks, door clicks, transport clicks, waits, no route; bank stops, which the ruler steps
    /// past, and NPCs blocking the walk.
    pub walks: u64,
    /// `bot.route` answers that were a stretch held, the bot following it: no step.
    pub followed: u64,
    /// Checked (`Host::check`): the followed ticks whose navigator, stepped too, walked on along its stretch; those
    /// of them whose stretch was another by then; and those it did anything else in, the first told.
    pub follow_checked: u64,
    pub follow_revised: u64,
    pub follow_wrong: u64,
    pub follow_wrong_at: Option<String>,
    /// The steps of a stretch held and not followed, by why (`HeldUp`), and those of them whose step was other than
    /// a walk on along a stretch.
    pub held_up: [u64; 4],
    pub acted: [u64; 4],
    pub doors: u64,
    pub takes: u64,
    /// Of the transports taken, those by an act other than a click (a talk, an item used, a spell); and the bots
    /// stopped at a transport no host takes yet (`Body::untaken`), by transport.
    pub acts: u64,
    pub untaken: std::collections::HashMap<u32, u64>,
    /// The no routes a gate decided, by the way whose gate the profile fails: one the cut assumed open, or a dead
    /// end's (`NavState::lacking`).
    pub lacking: std::collections::HashMap<u32, u64>,
    /// The transports taken (a click or another act sent), by transport.
    pub took: std::collections::HashMap<u32, u64>,
    pub waits: u64,
    pub no_route: u64,
    /// Crossings the walker gave up (`Out::Stuck`).
    pub stuck: u64,
    pub banks: u64,
    /// Steps that named an NPC blocking the walk (`Out::NpcBlocking`).
    pub blocked: u64,
    /// The clicks on things sent through `Walk::engage`: in all, those it fired, and those it found no route for.
    pub engages: u64,
    pub fired: u64,
    pub engage_no_route: u64,
    /// `nearest*` asked, and what each search was charged beside the fact's fixed cost (`nearest_units`).
    pub near_asked: u64,
    pub near_units: Vec<u32>,
    /// `nearest*` answered as last found, no search made: the bot on its walk, the targets as they were.
    pub near_kept: u64,
    /// The last navigator step's time, in cycles.
    #[cfg(feature = "measure")]
    pub nav_cycles: u32,
    /// What a cache of `nearest*`'s searches would have held (`Host::nearest`).
    #[cfg(feature = "measure")]
    pub near_cache: NearCache,
    /// What each `bot.route` call that stepped its navigator cost in all, its node and `host_cost` with it: a new
    /// plan's price, or the step's (`route_step_units`); and the most work a step that planned nothing did.
    pub route_calls: Vec<u32>,
    /// Of `route_calls`, those that bought a plan.
    pub plan_calls: Vec<u32>,
    pub route_work_most: u64,
}

/// Time a sampled tick spends in the host's answers, the walker's among them.
#[derive(Default)]
pub struct Clock {
    pub sample: bool,
    pub host_ns: u64,
    pub nav_ns: u64,
    /// The host's answers timed, each a pair of clock reads.
    pub calls: u64,
    depth: u32,
    since: Option<u64>,
}

impl Clock {
    #[inline]
    fn enter(&mut self) {
        if self.sample {
            if self.depth == 0 {
                self.calls += 1;
                self.since = Some(now_ns());
            }
            self.depth += 1;
        }
    }

    #[inline]
    fn leave(&mut self) {
        if self.sample {
            self.depth -= 1;
            if self.depth == 0 {
                self.host_ns += now_ns() - self.since.take().expect("entered");
            }
        }
    }
}

/// The walker's shared parts: the realm's walker and its scratch, the profile the bot routes with and its key, what
/// doors open, the NPCs' facts, what the walk is asked, and the room for a tick's commands.
pub struct Walker<'a> {
    pub walk: &'a dyn Walk,
    pub commands: &'a mut Commands,
    pub scratch: &'a mut Scratch,
    pub profile: &'a Profile,
    /// The bot's name of its profile (`account::ProfileIds`), and the profile's key among its thread's
    /// (`account::Profiles::get`).
    pub key: u64,
    pub made: u64,
    pub doors: &'a Doors,
    pub npcs: &'a Npcs,
    /// What the bot's tick has left for its navigators (budget.rs); none for no bound.
    pub left: Option<u64>,
    /// What a new plan took beside the script's work since the runtime last asked (`Host::aside`).
    pub aside: u32,
    /// The work this bot-tick's navigator calls spent, and their time; whether `bot.route`'s navigator was called.
    pub spent: &'a mut (u64, u64),
    pub called: &'a mut bool,
}

impl Walker<'_> {
    /// Allows `nav` what the bot's tick has left, before a call; less than a new plan's price where `one_bought`, a
    /// plan bought this tick already, so that it plans none and waits where it would (`Routes`).
    pub fn allow(&mut self, nav: &mut Nav, one_bought: bool) {
        let cap = if one_bought { PLAN_PRICE - 1 } else { u64::MAX };
        match self.left {
            Some(left) => nav.allow(walker_allowance(left).min(cap)),
            None => nav.allow(cap),
        }
    }
}

/// Charges what `nav`'s call spent, taking `ns`, to what the bot's tick has `left` and to its `spent`. What it spent:
/// a new plan's flat price, or nothing.
pub fn charge(left: &mut Option<u64>, spent: &mut (u64, u64), walk: &dyn Walk, nav: &Nav, s: &Scratch, ns: u64) -> u64 {
    let work = nearest_units(walk.spent(nav, s)) as u64;
    spent.0 += work;
    spent.1 += ns;
    if let Some(left) = left.as_mut() {
        *left = left.saturating_sub(work);
    }
    work
}

/// `bot.route`'s navigators, one a tile asked, the least recently asked first and `ROUTES_KEPT` at most (the lab's
/// route.ts `Navigator.route`): a kept tile asked again goes on along its plan; what it depends on changed (the
/// profile's key; for "no route", the bot's tile) is a new plan. A tick makes one new plan at most: another tile's
/// step that would plan too is allowed less than its price (`Walker::allow`), and waits.
#[derive(Default)]
pub struct Routes {
    goals: Vec<Goal>,
    /// The last tick a step bought a new plan in.
    bought_at: Option<u32>,
    /// The plans of the navigators dropped.
    dropped: u32,
    /// What the answer just given says (`Host::said`): a no route's lack.
    said: Option<String>,
    /// The new "no route"s to a tile of the map this run answered, `ROUTES_KEPT` at most, for the host to read after
    /// the tick (the lab's route hints); the next run starts them afresh.
    pub missed: Vec<Missed>,
}

/// A new "no route" of `bot.route`'s: the bot's tile, the tile asked, and the profile's key it was planned for.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Missed {
    pub from: (u16, u16),
    pub to: (u16, u16),
    pub key: u64,
}

#[derive(Clone)]
struct Goal {
    tile: (u16, u16),
    nav: Nav,
    /// What its plan was made for: the profile's key, and for no route the bot's tile, with what it lacks, where a
    /// gate decided it (`Host::lacks`).
    key: u64,
    none: Option<(u16, u16)>,
    lacks: Option<String>,
    /// Its answer, by tick.
    memo: Option<(u32, Option<RouteStep>)>,
    /// The transports it has counted stuck on its walk.
    stuck: Vec<u32>,
    /// Where its last step answered a walk along the stretch its walk holds and no more: the stretch, answered again
    /// with no step while the bot follows it (the lab's route.ts `Goal.held`).
    held: Option<Held>,
}

/// What a route's answer was read from: the tick; what its "no route" stands on; or its tile's stretch held.
#[derive(Clone, Copy)]
enum Read {
    Now,
    NoRoute,
    Held,
}

/// A stretch a route's walk holds (`NavState::held_stretch`): its serial, the bot's place on it as it was answered,
/// its tiles (x and y, a pair each), and the tick.
#[derive(Clone)]
struct Held {
    serial: u32,
    at: usize,
    tiles: Vec<i32>,
    tick: u32,
}

/// What a run's answers were read from, for the watch that skips a tick none of it changed in (bot_lang::Inputs). A
/// part of what the bot's client holds is an input, its version a sum of the part: coarser than the lab's inputs
/// (game/facts.ts), which tell one NPC or one kind of scenery from the rest, so the ruler skips no tick the lab would
/// run, and runs some the lab would skip. A fact of the bot's compared with a number is an input of its own, its
/// version the test's answer, as the lab's.
#[derive(Default)]
pub struct Reads {
    /// The inputs of the answer just given, each with its version, until the watch takes them.
    pending: Vec<(u64, u64)>,
    /// The comparisons the last run made, and the `bot.seenBy` questions it asked, each an input by its serial.
    compares: Vec<(u32, Compared)>,
    seen: Vec<(u32, SeenAsk)>,
    /// The next serial: a run begun anew gives them from 0, so its keys are those the last such run gave.
    serial: u32,
}

impl Reads {
    /// A run begins: its comparisons and questions are its own.
    pub fn clear(&mut self) {
        self.pending.clear();
        self.compares.clear();
        self.seen.clear();
        self.serial = 0;
    }

    /// A run begins with the questions the gate asked again (`Machine::recheck`), read from `keys`: those they were
    /// read from kept, the rest dropped.
    pub fn keep(&mut self, keys: impl Iterator<Item = u64> + Clone) {
        self.pending.clear();
        let has = |flag: u64, s: u32| keys.clone().any(|k| k == flag | s as u64);
        self.compares.retain(|c| has(part::COMPARED, c.0));
        self.seen.retain(|c| has(part::SEEN_BY, c.0));
    }

    /// A serial no input held has.
    fn serial(&mut self) -> u32 {
        loop {
            let s = self.serial;
            self.serial = self.serial.wrapping_add(1);
            if !self.compares.iter().any(|c| c.0 == s) && !self.seen.iter().any(|c| c.0 == s) {
                return s;
            }
        }
    }
}

/// A group of `bot.seenBy`'s options: its NPCs by def and by index (None for the filter not given), and its range.
#[derive(Clone, PartialEq)]
struct SeenGroup {
    ids: Option<Vec<i32>>,
    npcs: Option<Vec<u64>>,
    range: f64,
}

impl SeenGroup {
    fn keeps(&self, n: &Mob) -> bool {
        (self.ids.is_none() && self.npcs.is_none())
            || self.ids.as_ref().is_some_and(|l| l.contains(&(n.id as i32)))
            || self.npcs.as_ref().is_some_and(|l| l.contains(&(n.index as u64)))
    }
}

/// A `bot.seenBy` question, as its answer depends on the world: its groups, and the bounds of its tiles (the least x
/// and y, then the most; None for none on the map).
#[derive(Clone, PartialEq)]
struct SeenAsk {
    groups: Vec<SeenGroup>,
    bounds: Option<(i32, i32, i32, i32)>,
}

/// A `bot.players` question of filters: its names, if given, and each filter given (the compiler's order of
/// `players`' options), the lists of names by their hashes, ascending.
#[derive(Default)]
struct PlayersAsk {
    names: Option<Vec<String>>,
    combat: Option<(f64, f64)>,
    name_in: Option<Vec<u64>>,
    name_out: Option<Vec<u64>>,
    distance: Option<(f64, f64)>,
    same_component: Option<bool>,
    can_range: Option<bool>,
    can_mage: Option<bool>,
    range_me: Option<bool>,
    mage_me: Option<bool>,
    radius: Option<f64>,
    mine: Option<bool>,
    attackable: Option<bool>,
    wild: Option<(f64, f64)>,
    skulled: Option<bool>,
    in_combat: Option<bool>,
    max_hits: Option<f64>,
    not_friends: Option<bool>,
    can_reach: Option<bool>,
    max_steps: u32,
    sort: Option<Sort>,
    limit: Option<usize>,
}

/// `bot.players`' order: by `distance`, or by the walk's steps to fight from (`players_reached`).
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
enum Sort {
    Distance,
    Steps,
}

/// A player of a `bot.players` answer under way: its index, tile, and whether it fights and is skulled.
#[derive(Clone, Copy)]
struct Cand {
    index: u16,
    x: u16,
    y: u16,
    fighting: bool,
    skulled: bool,
}

impl Cand {
    fn pack(self) -> u64 {
        (self.index as u64) << 48
            | (self.x as u64) << 32
            | (self.y as u64) << 16
            | (self.fighting as u64) << 1
            | self.skulled as u64
    }

    fn of(k: u64) -> Cand {
        Cand {
            index: (k >> 48) as u16,
            x: (k >> 32) as u16,
            y: (k >> 16) as u16,
            fighting: k & 2 != 0,
            skulled: k & 1 != 0,
        }
    }
}

/// A test of a filter of `bot.players` passes where it is not given, or answers as it asks.
#[inline]
fn wants(given: Option<bool>, is: impl FnOnce() -> bool) -> bool {
    given.is_none_or(|g| is() == g)
}

/// NPC `n` in view added to a `bot.seenBy` question's version, where a group keeps it within whose range of the tiles
/// it stands (`sight::may_see`): its index, def and tile. No other changes the answer: a range test stops at each of
/// its tiles, and the map's sight blocks are the static map's.
fn seen_add<T: Terms>(
    version: &mut T,
    groups: &[SeenGroup],
    bounds: Option<(i32, i32, i32, i32)>,
    n: &Mob,
    defs: &Defs,
) {
    let Some(b) = bounds else { return };
    if groups.iter().any(|g| g.keeps(n) && sight::may_see((n.x as i32, n.y as i32), g.range, b)) {
        version.add((n.index as u64) << 32 | n.id as u64);
        version.add((n.x as u64) << 16 | n.y as u64);
        version.named(|| elem(npc_name(defs, n.id, n.index), at(n.x, n.y)));
    }
}

/// An NPC as the lab names it: "Guard #412".
fn npc_name(defs: &Defs, id: u16, index: u16) -> String {
    format!("{} #{index}", def_name(defs, NPC, id))
}

fn def_name(defs: &Defs, kind: u8, id: u16) -> &str {
    if (id as usize) < defs.count(kind) { defs.name(kind, id as i32) } else { "?" }
}

fn mob_bits(out: &mut String, bits: u8) {
    if bits & bot_view::MOB_FIGHTING != 0 {
        out.push_str(" fighting");
    }
    if bits & bot_view::MOB_SKULLED != 0 {
        out.push_str(" skulled");
    }
}

/// A number fact of the bot's (`own_number`): `skill` its argument, for a level; with the one operation a test did on
/// it.
#[derive(Clone, Copy, PartialEq)]
struct Own {
    name: Name,
    skill: Option<usize>,
    lin: Option<Lin>,
}

/// A test of the bot's number facts: compared with a number (its bits), or with another; or one used as a condition.
#[derive(Clone, Copy, PartialEq)]
enum Compared {
    Num {
        a: Own,
        op: CompareOp,
        rhs: u64,
    },
    /// A scenery's or a boundary's distance compared with a number: its handle's kind and id.
    Far {
        kind: u8,
        id: u64,
        op: CompareOp,
        rhs: u64,
    },
    Two {
        a: Own,
        op: CompareOp,
        b: Own,
    },
    Truthy(Own),
}

/// The parts of what a bot's client holds that are inputs, by number; a comparison's is `COMPARED` and its place.
mod part {
    /// The tick: what each tick answers anew.
    pub const NOW: u32 = 0;
    pub const TILE: u32 = 1;
    /// Its levels, its fight, its sleep and fatigue, its deaths.
    pub const ME: u32 = 2;
    /// Whether it walks, and when it last moved.
    pub const WALK: u32 = 3;
    pub const HEARD: u32 = 4;
    pub const ITEMS: u32 = 5;
    pub const NPCS: u32 = 6;
    pub const PLAYERS: u32 = 7;
    /// The scenery and boundaries in view.
    pub const THINGS: u32 = 8;
    pub const GROUND: u32 = 9;
    /// The menu, the bank and the shop.
    pub const UI: u32 = 10;
    /// What a tile's "no route" stands on.
    pub const NO_ROUTE: u32 = 11;
    /// The trade requests and the trade window.
    pub const TRADE: u32 = 12;
    /// What its client knows of the players in view past their looks: the health bars it was shown, which are of its
    /// party, of its friends and of its user's characters.
    pub const KNOWN: u32 = 13;
    pub const COUNT: usize = 14;
    pub const COMPARED: u64 = 1 << 32;
    /// The stretch `bot.route` answered a tile, while the bot follows it: the tile's input, its x and y below.
    pub const ROUTE_GOAL: u64 = 1 << 33;
    /// A `nearest*` question's answer (`Host::nearest_version`): its key, the question's hash, below.
    pub const NEAREST: u64 = 1 << 34;
    /// A `bot.seenBy` question's answer (`Host::seen_version`): its place among the run's, below.
    pub const SEEN_BY: u64 = 1 << 35;
    /// What a `bot.sceneryAt` or `bot.wallsAt` answer of a tile is read from (`Host::at_version`): `bot.wallsAt`'s
    /// with bit 32, the tile's x and y below.
    pub const AT: u64 = 1 << 36;
    /// `bot.idleLogoutAt`'s answer (`Host::idle_warned`): what the bot hears and how it walks change it only as they
    /// change the warning in force.
    pub const IDLE: u64 = 1 << 37;
    /// A fact of the stats or quest tab (`Host::sheet_version`): its kind (`SHEET_*`) at bit 16, and its skill, quest
    /// or bonus below.
    pub const SHEET: u64 = 1 << 38;
    /// The friend list as the client keeps it, which `bot.privateMessage` reads: its names' hashes, folded.
    pub const FRIENDS: u64 = 1 << 39;
    /// A skill's experience as the client shows it.
    pub const SHEET_XP: u64 = 0;
    /// A quest's stage, by its id.
    pub const SHEET_QUEST: u64 = 1;
    pub const SHEET_QUEST_POINTS: u64 = 2;
    /// An equipment bonus, by its place in `EQUIPMENT_STATS`.
    pub const SHEET_BONUS: u64 = 3;
    pub const SHEET_KILLS: u64 = 4;
    /// The quests the client was sent: what a quest's name not among them waits for.
    pub const SHEET_QUESTS: u64 = 5;
    /// What stands in a scenery's or a boundary's place (`Host::thing_version`): a boundary's with bit 48, its
    /// handle's id below. Above every other input's bits, which a boundary's id overlaps.
    pub const THING: u64 = 1 << 62;
}

/// How many parts there are.
pub const PARTS: usize = part::COUNT;

const fn bit(part: u32) -> u32 {
    1 << part
}

/// The walk in flight of the client's, and whether the bot took a step this tick, its last step's tick `stepped_at`
/// (bot_lang::walks).
#[inline]
pub fn flight(c: &Client, stepped_at: u32, tick: u32) -> (Option<Flight<'_>>, bool) {
    let flight = (!c.flight.is_empty()).then_some(Flight { tiles: &c.flight, from: c.flight_from });
    (flight, tick.checked_sub(1) == Some(stepped_at))
}

/// Why a stretch held is not followed: the walk (none in flight over it, the bot stopped, off it or near its
/// flight's end: `walks::follows`), or what its navigator's step may act on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum HeldUp {
    Walk = 0,
    Fight = 1,
    Door = 2,
    Body = 3,
}

/// The names of `HeldUp`'s.
pub const HELD_UP: [&str; 4] = ["walk", "fight", "door ahead", "body ahead"];

/// Why the bot does not follow the stretch held; none where it does (`walks::follows`) and its navigator's step would
/// walk on along it: the bot does not fight, and nothing it acts on lies ahead (`walks::clear`: a shut door by its next steps, an NPC on the walk it sent; players block no walk).
fn held_up(h: &Held, c: &Client, stepped_at: u32, view: &View, tick: u32, w: &Walker) -> Option<HeldUp> {
    let (flight, walking) = flight(c, stepped_at, tick);
    let pos = (view.x as i32, view.y as i32);
    if !walks::follows(&h.tiles, h.at, pos, flight, walking) {
        return Some(HeldUp::Walk);
    }
    if view.flags & FLAG_FIGHTING != 0 {
        return Some(HeldUp::Fight);
    }
    // Only the doors and bodies by the tiles `clear` reads: the rest cannot change what it gives.
    let Some((near, packet)) = walks::window(&h.tiles, pos) else { return Some(HeldUp::Door) };
    // A door `[x, y, w, h]` is by a tile within x - 1..=x + w and y - 1..=y + h of it.
    let by =
        |x: i32, y: i32, size: i32| x <= near[2] + 1 && x + size >= near[0] && y <= near[3] + 1 && y + size >= near[1];
    let gates = w.doors.gates.iter().map(|g| g.1.max(g.2).max(1) as i32).max().unwrap_or(1);
    let mut doors = Vec::new();
    for b in &view.boundaries {
        if by(b.x as i32, b.y as i32, 1) && w.doors.walls.contains(&b.id) {
            doors.extend([b.x as i32, b.y as i32, 1, 1]);
        }
    }
    for t in &view.scenery {
        if by(t.x as i32, t.y as i32, gates)
            && let Some(&(_, gw, gh)) = w.doors.gates.iter().find(|g| g.0 == t.id)
        {
            let size = gw.max(gh).max(1) as i32;
            doors.extend([t.x as i32, t.y as i32, size, size]);
        }
    }
    if !walks::clear(&h.tiles, pos, &doors, &[]) {
        return Some(HeldUp::Door);
    }
    // The NPCs that block the bot, the walker walking round or naming those alone.
    let on = |x: i32, y: i32| x >= packet[0] && x <= packet[2] && y >= packet[1] && y <= packet[3];
    let mut level = None;
    let mut bodies = Vec::new();
    for m in view.npcs.iter().filter(|m| on(m.x as i32, m.y as i32)) {
        if w.npcs.blocks(m.id, *level.get_or_insert_with(|| live::combat_level(view))) {
            bodies.extend([m.x as i32, m.y as i32]);
        }
    }
    (!walks::clear(&h.tiles, pos, &[], &bodies)).then_some(HeldUp::Body)
}

fn follows(h: &Held, c: &Client, stepped_at: u32, view: &View, tick: u32, w: &Walker) -> bool {
    held_up(h, c, stepped_at, view, tick, w).is_none()
}

/// FNV-1a over the words given.
struct Sum(u64);

/// A 64-bit mix of `x` (splitmix64's finaliser): terms summed in any order.
#[inline]
fn mix(x: u64) -> u64 {
    let x = (x ^ (x >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    let x = (x ^ (x >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    x ^ (x >> 31)
}

/// The tiles within `reach` (Chebyshev) of some tiles round a bot, as a row of bits a tile: of the square of
/// `NEAR_SIDE` round the bot, which holds every tile within `reach` of the live chunks' (`LIVE_REACH`). Made in
/// steps that do not grow with the tiles' number (each row spread by doubling, then the rows), read in one.
struct Near {
    x0: i32,
    y0: i32,
    rows: [u64; NEAR_SIDE],
}

const NEAR_SIDE: usize = 2 * (crate::walker::act::LIVE_REACH + LOC_REACH) as usize + 1;

impl Near {
    fn of(bx: u32, by: u32, tiles: impl Iterator<Item = (u16, u16)>, reach: u32) -> Near {
        let h = (NEAR_SIDE / 2) as i32;
        let (x0, y0) = (bx as i32 - h, by as i32 - h);
        let mut rows = [0u64; NEAR_SIDE];
        for (x, y) in tiles {
            let (c, r) = (x as i32 - x0, y as i32 - y0);
            assert!(
                (0..NEAR_SIDE as i32).contains(&c) && (0..NEAR_SIDE as i32).contains(&r),
                "a target in the live chunks"
            );
            rows[r as usize] |= 1 << c;
        }
        let full = (1u64 << NEAR_SIDE) - 1;
        // Spread by 1, 2, 4, ... until `reach` is covered, then by what is left.
        let mut spread = |by: u32| {
            for v in rows.iter_mut() {
                *v |= (*v << by | *v >> by) & full;
            }
            let prev = rows;
            let by = by as usize;
            for (r, v) in rows.iter_mut().enumerate() {
                if r >= by {
                    *v |= prev[r - by];
                }
                if r + by < NEAR_SIDE {
                    *v |= prev[r + by];
                }
            }
        };
        let mut done = 0;
        while done < reach {
            let by = (done + 1).min(reach - done);
            spread(by);
            done += by;
        }
        Near { x0, y0, rows }
    }

    #[inline]
    fn has(&self, x: u16, y: u16) -> bool {
        let (c, r) = (x as i32 - self.x0, y as i32 - self.y0);
        (0..NEAR_SIDE as i32).contains(&c) && (0..NEAR_SIDE as i32).contains(&r) && self.rows[r as usize] >> c & 1 != 0
    }
}

impl Sum {
    #[inline]
    fn new() -> Sum {
        Sum(0xcbf2_9ce4_8422_2325)
    }

    #[inline]
    fn add(&mut self, x: u64) {
        self.0 = (self.0 ^ x).wrapping_mul(0x0000_0100_0000_01b3);
    }

    #[inline]
    fn text(&mut self, s: &str) {
        for b in s.bytes() {
            self.add(b as u64);
        }
        self.add(0x100);
    }
}

/// What a version is of: `Sum` sums its terms; `Described`, the lab's, names each part of what they are of
/// (`Inputs::described`) and sums nothing.
trait Terms {
    fn add(&mut self, x: u64);
    fn text(&mut self, s: &str);
    /// A part of what the terms are of, as the lab names it.
    #[inline]
    fn named(&mut self, part: impl FnOnce() -> Elem) {
        let _ = part;
    }
}

impl Terms for Sum {
    #[inline]
    fn add(&mut self, x: u64) {
        Sum::add(self, x);
    }

    #[inline]
    fn text(&mut self, s: &str) {
        Sum::text(self, s);
    }
}

struct Described<'a>(&'a mut Vec<Elem>);

impl Terms for Described<'_> {
    fn add(&mut self, _: u64) {}

    fn text(&mut self, _: &str) {}

    fn named(&mut self, part: impl FnOnce() -> Elem) {
        if self.0.len() < ELEMS_MOST {
            self.0.push(part());
        }
    }
}

fn elem(name: impl Into<String>, value: impl std::fmt::Display) -> Elem {
    let mut name = name.into();
    bot_lang::text::cut(&mut name, ELEM_MOST);
    let mut value = value.to_string();
    bot_lang::text::cut(&mut value, ELEM_MOST);
    Elem { name, value, got: None }
}

fn at(x: impl std::fmt::Display, y: impl std::fmt::Display) -> String {
    format!("{x},{y}")
}

impl Routes {
    /// The plans its navigators made.
    #[inline]
    pub fn plans(&self) -> u32 {
        self.dropped + self.goals.iter().map(|g| g.nav.plans()).sum::<u32>()
    }

    /// Whether a navigator's last step left a plan under way.
    #[inline]
    pub fn pending(&self) -> bool {
        self.goals.iter().any(|g| g.nav.pending())
    }

    pub fn bytes(&self) -> usize {
        self.goals.iter().map(|g| g.nav.bytes()).sum()
    }
}

pub struct Host<'a, 'w, S: Seat> {
    /// Whether the turn has yet to pay `TICK_FEE`, which its first call takes.
    pub fee_due: bool,
    pub realm: &'a Realm<'w>,
    pub tables: &'a Tables,
    pub seat: &'a mut S,
    /// The bot's own index among the world's players.
    pub me: u16,
    pub client: &'a mut Client,
    pub view: &'a View,
    pub nav: &'a mut Routes,
    pub walker: Walker<'a>,
    pub walking: &'a mut Walking,
    pub clock: &'a mut Clock,
    pub tick: u32,
    /// This tick's routes handed out (a route handle is its index), and the tiles of the last walk among them: a
    /// stretch held whole, x and y a pair each, which the walk sent is cut from (bot_lang::walks::cut).
    pub routes: &'a mut Vec<RouteStep>,
    pub route_tiles: &'a mut Vec<i32>,
    /// What the run's answers are read from, and each part's version this tick once summed.
    pub reads: &'a mut Reads,
    pub versions: [Option<u64>; part::COUNT],
    /// A tick a route's stretch is followed steps its navigator too, which must walk on along it (`checked`).
    pub check: bool,
    pub scratch: &'a mut String,
    pub ids: &'a mut Vec<i32>,
    pub near: &'a mut Vec<(u32, u64)>,
    pub goals: &'a mut Vec<u32>,
    /// `bot.seenBy`'s NPCs, their tiles, and its tiles.
    pub watchers: &'a mut Vec<(i32, i32, f64)>,
    pub seen_tiles: &'a mut Vec<Option<(i32, i32)>>,
    /// The answers the bots of this thread share on the world this tick (shared.rs).
    pub shared: &'a mut crate::shared::Shared,
    pub nearest: &'a mut Nearest,
    /// The memory the bots share: one user's, on one world.
    pub memory: &'a std::cell::RefCell<MemStore<Packet>>,
}

/// A `nearest*` question: the kind of thing, the ids asked for, the command and, for an NPC, whether in a fight.
#[derive(Clone, Default, PartialEq, Hash)]
pub struct Ask {
    kind: u8,
    ids: Vec<i32>,
    command: Option<String>,
    fighting: Option<bool>,
    /// An NPC's server index among these (`nearestNpc`'s `index`).
    index: Option<Vec<u16>>,
    /// A ground item within `r` of (x, y), the larger axis, each number's bits (`nearestGroundItem`'s `within`).
    within: Option<[u64; 3]>,
    /// A ground item the pack has room for (`nearestGroundItem`'s `fits`).
    fits: bool,
}

/// A `nearest*` question's last answer, kept on the bot's client (`Client::nearest`): the question and its input's key,
/// the handle answered, the walker's walk to it (`NearestScratch::walk`), and a sum of what the answer was found of
/// (`Host::shown`), the bot's tile then; and the tick it was last answered in, with its version then: asked again in
/// that tick, it is the answer, no search made. A scenery's or a wall's answer, found off its site's steps, keeps
/// those too (`site`).
pub struct Answered {
    ask: Ask,
    key: u64,
    answer: Option<u64>,
    walk: Vec<u32>,
    at: u32,
    shown: u64,
    tick: u32,
    version: u64,
    site: Option<SiteAt>,
}

/// A scenery's or a wall's answer, as `Walk::nearest_engaged` finds one off its site's baked steps
/// (`Walk::site_steps`, the static map's shortest walks): its site, and a tile the bot stood on where it was the
/// answer, with its steps from there.
#[derive(Clone, Copy)]
struct SiteAt {
    site: Site,
    tile: u32,
    steps: u8,
}

/// Whether a `nearest*` answer stands for the bot where it is now (`Host::stands`), and of a site's, where its steps
/// were read last.
#[derive(Clone, Copy)]
enum Stands {
    No,
    Yes(Option<SiteAt>),
}

/// The questions a bot keeps the last answers of: past it, the least recently asked is dropped.
const ASKS_KEPT: usize = 16;

/// A question's hash, for its key: each word folded in as rustc's Fx hash does, a text or a list 8 bytes a word, then
/// mixed. Hashing is most of what a question asked again in the tick takes; SipHash costs about 7 ns a def asked of
/// and 0.35 ns a byte of the command.
#[derive(Default)]
struct AskHasher(u64);

impl AskHasher {
    const K: u64 = 0x517c_c1b7_2722_0a95;

    #[inline]
    fn add(&mut self, w: u64) {
        self.0 = (self.0.rotate_left(5) ^ w).wrapping_mul(Self::K);
    }
}

impl Hasher for AskHasher {
    fn write(&mut self, bytes: &[u8]) {
        let (words, rest) = bytes.as_chunks::<8>();
        for w in words {
            self.add(u64::from_le_bytes(*w));
        }
        if !rest.is_empty() {
            let mut w = [0u8; 8];
            w[..rest.len()].copy_from_slice(rest);
            self.add(u64::from_le_bytes(w) ^ (rest.len() as u64) << 56);
        }
    }

    fn write_u8(&mut self, i: u8) {
        self.add(i as u64);
    }

    fn write_u16(&mut self, i: u16) {
        self.add(i as u64);
    }

    fn write_u32(&mut self, i: u32) {
        self.add(i as u64);
    }

    fn write_u64(&mut self, i: u64) {
        self.add(i);
    }

    fn write_usize(&mut self, i: usize) {
        self.add(i as u64);
    }

    fn finish(&self) -> u64 {
        let h = (self.0 ^ self.0 >> 33).wrapping_mul(0xff51_afd7_ed55_8ccd);
        h ^ h >> 33
    }
}

/// `nearest*`'s scratch: the targets of a question, the handle and tie order of each, the walks.
#[derive(Default)]
pub struct Nearest {
    engages: Vec<Engage>,
    handles: Vec<u64>,
    ties: Vec<(u16, u16, u16, u8)>,
    /// A search's walk to what it found, and the best's.
    found: Vec<u32>,
    walk: Vec<u32>,
    /// The ids asked of, a bit each, while the view is read.
    ids: Vec<u64>,
    /// `bot.players`' walk search (`players_reached`): the players asked of, the search's scratch, each one's steps
    /// by each reach, and the players' steps.
    mobs: Vec<ReachedMob>,
    each: Vec<Option<u32>>,
    steps: Vec<Option<u32>>,
}

#[inline]
fn num(v: &V) -> f64 {
    if let Value::Num(n) = v { *n } else { f64::NAN }
}

#[inline]
fn scenery_key(x: u16, y: u16) -> u64 {
    (x as u64) << 16 | y as u64
}

#[inline]
fn wall_key(x: u16, y: u16, dir: u8) -> u64 {
    (x as u64) << 24 | (y as u64) << 8 | dir as u64
}

/// A thing's def, tile and turn, as one word of a version.
#[inline]
fn placed_word(p: &data::Placed) -> u64 {
    (p.id as u64) << 40 | (p.x as u64) << 24 | (p.y as u64) << 8 | p.dir as u64
}

#[inline]
fn ground_key(x: u16, y: u16, id: u16) -> u64 {
    (x as u64) << 32 | (y as u64) << 16 | id as u64
}

/// A thing in view as `Host::locate` finds it: its tile, its def, a wall's direction, a mob's server index and whether
/// it fights.
#[derive(Clone, Copy)]
struct Found {
    x: u16,
    y: u16,
    id: u16,
    dir: u8,
    index: u16,
    fighting: bool,
}

impl<'a, 'w, S: Seat> Host<'a, 'w, S> {
    /// `TICK_FEE`, on the turn's first call of the host.
    fn tick_fee(&mut self, cx: &mut Cx<Packet>) {
        if std::mem::take(&mut self.fee_due) {
            cx.charge(TICK_FEE);
        }
    }

    /// The ids of a def argument, one or many, of the kind, into `self.ids`.
    fn ids_of(&mut self, cx: &Cx<Packet>, v: Option<&V>, kind: u8) {
        self.ids.clear();
        let Some(v) = v else { return };
        let mut one = |x: &V| {
            if let Value::Def { kind: k, id } = x
                && *k == kind
                && *id >= 0
            {
                self.ids.push(*id);
            }
        };
        match cx.len(v) {
            Some(n) => {
                for i in 0..n {
                    one(&cx.item(v, i));
                }
            }
            None => one(v),
        }
    }

    fn skill(&self, cx: &Cx<Packet>, v: Option<&V>) -> Option<usize> {
        let i = match *v? {
            Value::Sym { set: Set::Skill, id } => id as usize,
            ref v => {
                let name = cx.str(v)?;
                SKILLS.iter().position(|s| *s == name)?
            }
        };
        (i < STOCK_SKILLS || self.realm.defs.kimchi).then_some(i)
    }

    fn text(&mut self, cx: &mut Cx<Packet>, f: impl FnOnce(&mut String)) -> V {
        self.scratch.clear();
        f(self.scratch);
        cx.text(self.scratch)
    }

    fn combat_level(&self) -> f64 {
        let lv = |i: usize| self.view.skills.get(i).map_or(1.0, |s| s.1 as f64);
        let melee = (lv(0) + lv(2)) * 0.25 + (lv(1) + lv(3)) * 0.25 + lv(5) * 0.125 + lv(6) * 0.125;
        melee.floor()
    }

    /// A ref's thing now, as the tables have it this tick: looked up by its tile or index. Scenery and a boundary are
    /// what stands on its tile, as the bot sees it in view and as the map places it outside (tables.rs `*_as_shown`); a
    /// mob or a ground item is one in view, seen by the bot's rules (`*_seen`).
    fn locate(&self, kind: u8, id: u64) -> Option<Found> {
        let (v, t, r) = (self.view, self.tables, self.realm);
        let (bx, by) = (v.x, v.y);
        let placed = |p: &data::Placed| Found { x: p.x, y: p.y, id: p.id, dir: p.dir, index: 0, fighting: false };
        let mob = |m: &Mob| Found { x: m.x, y: m.y, id: m.id, dir: 0, index: m.index, fighting: m.fighting };
        // A list of the view is empty where it shows none of its kind: the bot out of the world, or the kind of no
        // interest of its script's.
        match kind {
            K_SCENERY if id >> 32 == 0 => {
                let i = t.scenery_as_shown(&r.fixed, &r.place, bx, by, (id >> 16) as u16, id as u16)?;
                Some(placed(t.scenery_of(&r.place, i)))
            }
            K_WALL if id >> 40 == 0 => {
                let (x, y, dir) = ((id >> 24) as u16, (id >> 8) as u16, id as u8);
                let i = t.wall_as_shown(&r.fixed, &r.place, bx, by, x, y, dir)?;
                Some(placed(t.wall_of(&r.place, i)))
            }
            K_NPC if id >> 16 == 0 && !v.npcs.is_empty() => t.npc_seen(bx, by, &self.seat.sight(), id as u32).map(mob),
            PLAYER if id >> 16 == 0 && !v.players.is_empty() => {
                t.player_seen(bx, by, &self.seat.sight(), id as u32).map(mob)
            }
            GROUND if id >> 48 == 0 && !v.ground.is_empty() => {
                let (x, y, g) = ((id >> 32) as u16, (id >> 16) as u16, id as u16);
                let seen = t.ground_seen(bx, by, &self.seat.sight().looker, x, y, g);
                seen.then_some(Found { x, y, id: g, dir: 0, index: 0, fighting: false })
            }
            _ => None,
        }
    }

    /// What a read of the view's tables went over, charged.
    fn read_charged(cx: &mut Cx<Packet>, r: Went) {
        cx.charge(r.cells * VIEW_CELL + r.read * VIEW_ITEM);
    }

    /// Things in view, as handles, in the tables' order (tables.rs), of the defs given if any. NPCs of a list of
    /// numbers are those of these server indices in view, in its order, and players of a list of names those of these
    /// names (`player_named`).
    fn listed(&mut self, cx: &mut Cx<Packet>, kind: u8, a: &[V]) -> V {
        if kind == PLAYER {
            if a.iter().skip(1).any(|v| !matches!(v, Value::Undef)) {
                return self.players_filtered(cx, a);
            }
            self.note(bit(part::PLAYERS) | bit(part::TILE));
        }
        let given = a.first().filter(|v| !matches!(v, Value::Undef));
        let (bx, by) = (self.view.x, self.view.y);
        if let Some(l) = given
            && (kind == PLAYER || kind == K_NPC)
            && let Some(n) = cx.len(l)
            && (kind == PLAYER || (0..n).any(|i| matches!(cx.item(l, i), Value::Num(_))))
        {
            self.near.clear();
            for i in 0..n {
                let item = cx.item(l, i);
                if let (K_NPC, Value::Num(k)) = (kind, &item)
                    && k.fract() == 0.0
                    && (0.0..65536.0).contains(k)
                    && let Some(m) = self.tables.npc(*k as u32)
                    && crate::tables::in_mob_view(bx, by, m.x, m.y)
                    && self.seat.sight().npc(m.index)
                {
                    self.near.push((0, m.index as u64));
                }
                if kind == PLAYER {
                    cx.charge(VIEW_AT);
                    if let Some(p) = cx.str(&item).and_then(|n| self.player_named(n)) {
                        self.near.push((0, p as u64));
                    }
                }
            }
            let start = cx.list_start();
            for k in 0..self.near.len() {
                let h = cx.handle(kind, self.near[k].1);
                cx.push_item(h);
            }
            return cx.list_from(start);
        }
        let any = given.is_none();
        if !any {
            let def = match kind {
                K_SCENERY => SCENERY,
                K_WALL => WALL,
                K_NPC => NPC,
                _ => ITEM,
            };
            self.ids_of(cx, given, def);
        }
        let (t, realm, place) = (self.tables, self.realm, &self.realm.place);
        let sight = self.seat.sight();
        let ids = &self.ids;
        let of = |id: u16| any || ids.contains(&(id as i32));
        self.near.clear();
        let near = &mut *self.near;
        let r = match kind {
            K_SCENERY => t.scenery(realm, bx, by, |i| {
                let s = t.scenery_of(place, i);
                if of(s.id) {
                    near.push((0, scenery_key(s.x, s.y)));
                }
            }),
            K_WALL => t.walls(realm, bx, by, |i| {
                let w = t.wall_of(place, i);
                if of(w.id) {
                    near.push((0, wall_key(w.x, w.y, w.dir)));
                }
            }),
            K_NPC => t.npcs(bx, by, &sight, |m| {
                if of(m.id) {
                    near.push((0, m.index as u64));
                }
            }),
            PLAYER => t.players(bx, by, &sight, |m| near.push((0, m.index as u64))),
            _ => t.ground(bx, by, &sight.looker, |g| {
                if of(g.id) {
                    near.push((0, ground_key(g.x, g.y, g.id)));
                }
            }),
        };
        Self::read_charged(cx, r);
        let start = cx.list_start();
        for k in 0..self.near.len() {
            let h = cx.handle(kind, self.near[k].1);
            cx.push_item(h);
        }
        cx.list_from(start)
    }

    /// `bot.npcsAt`, `groundItemsAt` and `playersAt`: what of the kind the bot sees on the tile,
    /// of the defs given if any, in the tables' order, as handles. Each thing on the tile is charged.
    fn at(&mut self, cx: &mut Cx<Packet>, name: Name, a: &[V]) -> V {
        if name == Name::SceneryAt || name == Name::WallsAt {
            return self.thing_at(cx, name == Name::WallsAt, a);
        }
        let (x, y) = (num(&a[0]), num(&a[1]));
        let start = cx.list_start();
        if !(x.fract() == 0.0 && y.fract() == 0.0 && (0.0..65536.0).contains(&x) && (0.0..65536.0).contains(&y)) {
            return cx.list_from(start);
        }
        let (x, y) = (x as u16, y as u16);
        let any = a.get(2).is_none_or(|w| matches!(w, Value::Undef)) || name == Name::PlayersAt;
        if !any {
            self.ids_of(cx, a.get(2), if name == Name::NpcsAt { NPC } else { ITEM });
        }
        let t = self.tables;
        let (bx, by) = (self.view.x, self.view.y);
        let sight = self.seat.sight();
        let ids = &self.ids;
        let of = |id: u16| any || ids.contains(&(id as i32));
        self.near.clear();
        let near = &mut *self.near;
        let mut on = 0u32;
        let kind = match name {
            Name::NpcsAt => {
                for m in t.npcs_on(x, y, &sight) {
                    on += 1;
                    if crate::tables::in_mob_view(bx, by, m.x, m.y) && of(m.id) {
                        near.push((0, m.index as u64));
                    }
                }
                K_NPC
            }
            Name::GroundItemsAt => {
                for (g, seen) in t.ground_on(x, y, &sight.looker) {
                    on += 1;
                    if seen && in_grid(bx, by, g.x, g.y) && of(g.id) {
                        near.push((0, ground_key(g.x, g.y, g.id)));
                    }
                }
                GROUND
            }
            _ => {
                for m in t.players_on(x, y, &sight) {
                    on += 1;
                    if crate::tables::in_mob_view(bx, by, m.x, m.y) {
                        near.push((0, m.index as u64));
                    }
                }
                PLAYER
            }
        };
        cx.charge(on * VIEW_ITEM);
        for k in 0..self.near.len() {
            let h = cx.handle(kind, self.near[k].1);
            cx.push_item(h);
        }
        cx.list_from(start)
    }

    /// `bot.sceneryAt` (`walls` false): the scenery that covers the tile, of the defs given if any, undefined for
    /// none; where footprints overlap, the one whose own tile it is, else the first in the tables' order (the server
    /// keeps one a tile). And `bot.wallsAt`: the walls at the tile, of the defs given if any, in the tables' order, as
    /// handles. In view, as the bot sees them; outside, as the map places them (tables.rs `*_shown`). Each thing on the
    /// tile read is charged. The answer is read from an input of its own (`at_version`).
    fn thing_at(&mut self, cx: &mut Cx<Packet>, walls: bool, a: &[V]) -> V {
        let (x, y) = (num(&a[0]), num(&a[1]));
        let start = cx.list_start();
        if !(x.fract() == 0.0 && y.fract() == 0.0 && (0.0..65536.0).contains(&x) && (0.0..65536.0).contains(&y)) {
            return if walls { cx.list_from(start) } else { Value::Undef };
        }
        let (x, y) = (x as u16, y as u16);
        let any = a.get(2).is_none_or(|w| matches!(w, Value::Undef));
        if !any {
            self.ids_of(cx, a.get(2), if walls { WALL } else { SCENERY });
        }
        let (t, realm, place) = (self.tables, self.realm, &self.realm.place);
        let (bx, by) = (self.view.x, self.view.y);
        let ids = &self.ids;
        let of = |id: u16| any || ids.contains(&(id as i32));
        let key = part::AT | (walls as u64) << 32 | (x as u64) << 16 | y as u64;
        let (mut version, mut on) = (Sum::new(), 0u32);
        if !walls {
            let mut first = None;
            for i in t.scenery_shown(realm, bx, by, x, y) {
                on += 1;
                let s = t.scenery_of(place, i);
                version.add(placed_word(s));
                if of(s.id) && (first.is_none() || (s.x, s.y) == (x, y)) {
                    first = Some(scenery_key(s.x, s.y));
                }
            }
            self.reads.pending.push((key, version.0));
            cx.charge(on * VIEW_ITEM);
            return match first {
                Some(k) => cx.handle(K_SCENERY, k),
                None => Value::Undef,
            };
        }
        self.near.clear();
        for i in t.walls_shown(realm, bx, by, x, y) {
            on += 1;
            let w = t.wall_of(place, i);
            version.add(placed_word(w));
            if of(w.id) {
                self.near.push((0, wall_key(w.x, w.y, w.dir)));
            }
        }
        self.reads.pending.push((key, version.0));
        cx.charge(on * VIEW_ITEM);
        for k in 0..self.near.len() {
            let h = cx.handle(K_WALL, self.near[k].1);
            cx.push_item(h);
        }
        cx.list_from(start)
    }

    /// The version of a `bot.sceneryAt` or `bot.wallsAt` answer of the tile of input `key` (`thing_at`), whatever the
    /// defs asked of: what of the kind it shows on the tile, each thing's def, tile and turn, in order.
    fn at_version(&self, key: u64) -> u64 {
        let (t, realm, place) = (self.tables, self.realm, &self.realm.place);
        let (bx, by) = (self.view.x, self.view.y);
        let (x, y) = ((key >> 16) as u16, key as u16);
        let mut version = Sum::new();
        if key >> 32 & 1 != 0 {
            t.walls_shown(realm, bx, by, x, y).for_each(|i| version.add(placed_word(t.wall_of(place, i))));
        } else {
            t.scenery_shown(realm, bx, by, x, y).for_each(|i| version.add(placed_word(t.scenery_of(place, i))));
        }
        version.0
    }

    /// The input of what stands in a scenery's or a boundary's place, `kind` and `id` its handle's (`thing_version`).
    fn thing_key(kind: u8, id: u64) -> u64 {
        part::THING | ((kind == K_WALL) as u64) << 48 | id
    }

    /// What stands in the place of input `key` now (`locate`): its def, turn and tile, or none.
    fn thing_version(&self, key: u64) -> u64 {
        let kind = if key >> 48 & 1 != 0 { K_WALL } else { K_SCENERY };
        let mut version = Sum::new();
        match self.locate(kind, key & ((1 << 48) - 1)) {
            Some(f) => version.add(placed_word(&data::Placed { id: f.id, x: f.x, y: f.y, dir: f.dir, w: 1, h: 1 })),
            None => version.add(u64::MAX),
        }
        version.0
    }

    /// What a fact of a handle is read from: its kind's parts, and for scenery or a boundary what stands in its place.
    fn note_handle(&mut self, kind: u8, id: u64, name: Name) {
        self.note(Self::kind_parts(kind, name));
        if kind == K_SCENERY || kind == K_WALL {
            let key = Self::thing_key(kind, id);
            let version = self.thing_version(key);
            self.reads.pending.push((key, version));
        }
    }

    /// A thing's `distance`: Infinity for one not there.
    fn distance_of(&self, kind: u8, id: u64) -> f64 {
        let v = self.view;
        self.locate(kind, id).map_or(f64::INFINITY, |a| chebyshev(a.x, a.y, v.x, v.y) as f64)
    }

    /// `bot.npc(index)` and `bot.player(name)`: the one the bot sees, undefined for none.
    fn looked_up(&mut self, cx: &mut Cx<Packet>, name: Name, a: &[V]) -> V {
        cx.charge(VIEW_AT);
        let (bx, by) = (self.view.x, self.view.y);
        let found = match (name, a.first()) {
            (Name::Npc, Some(Value::Num(i))) if i.fract() == 0.0 && *i >= 0.0 && *i < 65536.0 => self
                .tables
                .npc(*i as u32)
                .filter(|m| crate::tables::in_mob_view(bx, by, m.x, m.y))
                .map(|m| m.index as u64),
            (Name::Player, Some(n)) => cx.str(n).and_then(|n| self.player_named(n)).map(|i| i as u64),
            _ => None,
        };
        match found {
            Some(h) => cx.handle(if name == Name::Npc { K_NPC } else { PLAYER }, h),
            None => Value::Undef,
        }
    }

    /// The server index of the player named `name` the bot sees (as its look names it), within `MOB_VIEW`: of those
    /// whose names hash as it does, the one so named, or of more than one so named the first in the view's order.
    fn player_named(&self, name: &str) -> Option<u16> {
        let v = self.view;
        let sight = self.seat.sight();
        let (mut found, mut more) = (None, false);
        self.seat.players_hashed(crate::seen::name_hash(name), &mut |i| {
            if self.tables.player_seen(v.x, v.y, &sight, i as u32).is_some()
                && self.seat.player_look(i).is_some_and(|l| l.0 == name)
            {
                more |= found.is_some();
                found = Some(i);
            }
        });
        if !more {
            return found;
        }
        v.players
            .iter()
            .filter(|m| crate::tables::in_mob_view(v.x, v.y, m.x, m.y))
            .find(|m| self.seat.player_look(m.index).is_some_and(|l| l.0 == name))
            .map(|m| m.index)
    }

    /// The question a `nearest*` asks: the def ids of its first argument, its command, and for an NPC whether in a
    /// fight, as the compiler passes its options.
    fn ask_of(&mut self, cx: &Cx<Packet>, kind: u8, a: &[V]) -> Ask {
        let def = match kind {
            K_SCENERY => SCENERY,
            K_WALL => WALL,
            K_NPC => NPC,
            _ => ITEM,
        };
        if kind == PLAYER {
            self.ids.clear();
        } else {
            self.ids_of(cx, a.first(), def);
        }
        let command = if kind == GROUND || kind == PLAYER { None } else { a.get(1).and_then(|c| cx.str(c)) };
        let fighting = match a.get(2) {
            Some(Value::Bool(b)) if kind == K_NPC => Some(*b),
            _ => None,
        };
        let index = match a.get(3) {
            Some(l) if kind == K_NPC => cx.len(l).map(|n| {
                (0..n)
                    .filter_map(|i| match cx.item(l, i) {
                        Value::Num(x) if x.fract() == 0.0 && (0.0..65536.0).contains(&x) => Some(x as u16),
                        _ => None,
                    })
                    .collect()
            }),
            _ => None,
        };
        // `nearestGroundItem`'s options: within's x, y and r, then fits.
        let within = match (kind, a.get(1), a.get(2), a.get(3)) {
            (GROUND, Some(x), Some(y), Some(r)) if !matches!(x, Value::Undef) => {
                Some([num(x).to_bits(), num(y).to_bits(), num(r).to_bits()])
            }
            _ => None,
        };
        let fits = kind == GROUND && matches!(a.get(4), Some(Value::Bool(true)));
        Ask { kind, ids: self.ids.clone(), command: command.map(str::to_owned), fighting, index, within, fits }
    }

    /// The targets of `ask` the view shows the bot, as the walker takes them (`step::nearest_engaged`: a thing in the
    /// live chunks, a mob within `MOB_VIEW`), into `self.nearest`; their count, and a sum of all an answer reads of
    /// them: their places, and for ground items what their goal tiles read beside the map, the locs in view as the
    /// walker stamps them round the bot's chunk (`act::Locs`) and an NPC on an item's tile, which widens a take.
    /// Scenery and walls are found off their sites' steps on the static map (`Walk::site_steps`), which no loc changes.
    fn shown(&mut self, ask: &Ask) -> (usize, u64, Went) {
        let v = self.view;
        let (t, place) = (self.tables, &self.realm.place);
        let (bx, by) = (v.x as u32, v.y as u32);
        let live = |x: u16, y: u16| in_live_chunks(bx, by, x as u32, y as u32);
        let n = &mut *self.nearest;
        n.engages.clear();
        n.handles.clear();
        n.ties.clear();
        let mut s = Sum::new();
        s.add(ask.kind as u64);
        for &id in &ask.ids {
            if let Ok(id) = u16::try_from(id) {
                let w = id as usize / 64;
                if n.ids.len() <= w {
                    n.ids.resize(w + 1, 0);
                }
                n.ids[w] |= 1 << (id % 64);
            }
        }
        let has = |bits: &[u64], id: u16| bits.get(id as usize / 64).is_some_and(|w| w >> (id % 64) & 1 != 0);
        // A full pack takes a stackable item a stack of which it holds, unnoted, and nothing else (Player.java:3870,
        // Inventory.java:720-745); neither realm caps a stack short of the most an int holds (short_max_stacks,
        // uranium.conf:150, rsccoleslaw.conf:152). With `fits`, only those of the ids asked are asked.
        let full = ask.fits && v.inventory.len() >= INV;
        if full {
            let defs = &self.realm.defs.items;
            let mut held = [0u16; INV];
            let mut k = 0;
            for i in &v.inventory {
                let stackable = defs.get(i.id as usize).is_some_and(|d| d.stackable);
                if i.bits & ITEM_NOTED == 0 && stackable && has(&n.ids, i.id) && k < INV {
                    held[k] = i.id;
                    k += 1;
                }
            }
            for &id in &ask.ids {
                if let Ok(id) = u16::try_from(id) {
                    n.ids[id as usize / 64] &= !(1 << (id % 64));
                }
            }
            for &id in &held[..k] {
                n.ids[id as usize / 64] |= 1 << (id % 64);
            }
        }
        let bits = std::mem::take(&mut n.ids);
        let wanted = |id: u16| has(&bits, id);
        let offers = |kind: u8, id: u16| {
            ask.command.as_deref().is_none_or(|c| self.realm.defs.commands(kind, id as i32).iter().any(|x| x == c))
        };
        let melee = StepAct::Mob(Rule::Melee);
        let mut push = |target: Target, act: StepAct, handle: u64, tie: (u16, u16, u16, u8)| {
            n.engages.push(Engage { target, act, breaks_off: false });
            n.handles.push(handle);
            n.ties.push(tie);
            s.add((tie.0 as u64) << 48 | (tie.1 as u64) << 32 | (tie.2 as u64) << 8 | tie.3 as u64);
        };
        // The targets come of the tables' cells round the bot, in their order.
        let (vx, vy) = (v.x, v.y);
        let sight = self.seat.sight();
        let realm = self.realm;
        let read = match ask.kind {
            K_SCENERY => t.scenery(realm, vx, vy, |i| {
                let t = t.scenery_of(place, i);
                if wanted(t.id) && offers(SCENERY, t.id) && live(t.x, t.y) {
                    let target = Target::Scenery { x: t.x, y: t.y, id: t.id, dir: t.dir };
                    push(target, StepAct::Object, scenery_key(t.x, t.y), (t.x, t.y, t.id, t.dir));
                }
            }),
            K_WALL => t.walls(realm, vx, vy, |i| {
                let t = t.wall_of(place, i);
                if wanted(t.id) && offers(WALL, t.id) && live(t.x, t.y) {
                    let target = Target::Wall { x: t.x, y: t.y, id: t.id, dir: t.dir };
                    push(target, StepAct::Object, wall_key(t.x, t.y, t.dir), (t.x, t.y, t.id, t.dir));
                }
            }),
            K_NPC => t.npcs(vx, vy, &sight, |m| {
                if wanted(m.id)
                    && offers(NPC, m.id)
                    && ask.fighting.is_none_or(|f| m.fighting == f)
                    && ask.index.as_ref().is_none_or(|l| l.contains(&m.index))
                    && in_mob_view(bx, by, m.x as u32, m.y as u32)
                {
                    push(Target::Npc(m.index), melee, m.index as u64, (m.x, m.y, m.index, 0));
                }
            }),
            PLAYER => t.players(vx, vy, &sight, |m| {
                if in_mob_view(bx, by, m.x as u32, m.y as u32) {
                    push(Target::Player(m.index), melee, m.index as u64, (m.x, m.y, m.index, 0));
                }
            }),
            _ => {
                let within = ask.within.map(|w| w.map(f64::from_bits));
                let near = |x: u16, y: u16| {
                    within.is_none_or(|[wx, wy, r]| (x as f64 - wx).abs() <= r && (y as f64 - wy).abs() <= r)
                };
                // Items alike on a tile are one target.
                let mut seen: Vec<(u16, u16, u16)> = Vec::new();
                let mut read = t.ground(vx, vy, &sight.looker, |g| {
                    if !wanted(g.id) || !live(g.x, g.y) || !near(g.x, g.y) || seen.contains(&(g.x, g.y, g.id)) {
                        return;
                    }
                    seen.push((g.x, g.y, g.id));
                    let handle = ground_key(g.x, g.y, g.id);
                    let take = StepAct::Ground(GroundAct::Take { widened: false });
                    push(Target::Ground { x: g.x, y: g.y, id: g.id }, take, handle, (g.x, g.y, g.id, 0));
                });
                if full {
                    read.read += v.inventory.len() as u32;
                }
                read
            }
        };
        let mut bits = bits;
        for &id in &ask.ids {
            if let Ok(id) = u16::try_from(id) {
                bits[id as usize / 64] = 0;
            }
        }
        n.ids = bits;
        let count = n.engages.len();
        if count > 0 && ask.kind == GROUND {
            // The locs within `LOC_REACH` of a target, whatever their order; and the bot's chunk where a target lies
            // that near the live chunks' edge, past which the mask is the map's.
            let r = LOC_REACH as i32;
            let near = Near::of(bx, by, n.ties.iter().map(|t| (t.0, t.1)), LOC_REACH);
            let (mut sum, mut locs) = (0u64, 0u64);
            for (k, t) in v.scenery.iter().map(|t| (0, t)).chain(v.boundaries.iter().map(|t| (1, t))) {
                if near.has(t.x, t.y) {
                    let l = k << 63 | (t.id as u64) << 40 | (t.x as u64) << 24 | (t.y as u64) << 8 | t.dir as u64;
                    sum = sum.wrapping_add(mix(l));
                    locs += 1;
                }
            }
            s.add(u64::MAX);
            s.add(locs);
            s.add(sum);
            let off = |x: i32, y: i32| x < 0 || y < 0 || !in_live_chunks(bx, by, x as u32, y as u32);
            let edge = n.ties.iter().any(|t| {
                let (x, y) = (t.0 as i32, t.1 as i32);
                off(x - r, y - r) || off(x + r, y + r)
            });
            if edge {
                s.add((((bx / 8) << 16) | (by / 8)) as u64);
            }
        }
        if count > 0 && ask.kind == GROUND {
            s.add(u64::MAX - 1);
            let mut any = false;
            let on = Near::of(bx, by, n.ties.iter().map(|t| (t.0, t.1)), 0);
            for m in v.npcs.iter().filter(|m| on.has(m.x, m.y)) {
                s.add((m.index as u64) << 16 | m.id as u64);
                any = true;
            }
            if any {
                s.add(self.combat_level() as u64);
            }
        }
        (count, s.0, read)
    }

    /// `bot.nearest*`'s answer to `ask`, as a handle; undefined when none: of the targets the view shows, the one the
    /// walker's `step::nearest_engaged` finds the fewest steps off, within `NEAREST_STEPS`; of those as near, the
    /// question's last answer, else what the bot last acted on, else the least by tile. Past `MAX_NEAREST_TARGETS`
    /// targets, a search a `MAX_NEAREST_TARGETS` of them, the nearest of their answers by the same rule. Asked other
    /// than again in the tick, it charges `NEAREST_FRESH`, and the search's work (`nearest_units`). The answer is an
    /// input of its own (`nearest_version`).
    fn nearest(&mut self, cx: &mut Cx<Packet>, ask: Ask) -> V {
        #[cfg(feature = "measure")]
        let mut clock = walk::prof::Clock::start(1);
        macro_rules! mark {
            ($p:expr) => {
                #[cfg(feature = "measure")]
                clock.mark($p);
            };
        }
        let mut h = AskHasher::default();
        ask.hash(&mut h);
        let key = part::NEAREST | (h.finish() & 0xffff_ffff);
        let kind = ask.kind;
        let b = &mut *self.client;
        // Asked again in the tick: the view is as it was, and the answer the walker's preference among those as near,
        // so a search would find it again (facts.ts `nearest`).
        if let Some(e) = b.nearest.iter().find(|e| e.key == key && e.ask == ask && e.tick == self.tick) {
            let (answer, version) = (e.answer, e.version);
            self.reads.pending.push((key, version));
            return answer.map_or(Value::Undef, |id| cx.handle(kind, id));
        }
        cx.charge(NEAREST_FRESH);
        self.walking.near_asked += 1;
        mark!(0);
        let (count, shown, read) = self.shown(&ask);
        Self::read_charged(cx, read);
        mark!(1);
        let b = &mut *self.client;
        let mut last = b.nearest.iter().position(|e| e.key == key && e.ask == ask).map(|i| b.nearest.remove(i));
        // The last answer standing for the bot where it is (`stands`): a search would find it again
        // (`answered_version`), so none is made (facts.ts `nearest`).
        let tile = self.realm.map.tile(self.view.x as u32, self.view.y as u32);
        let stands = last.as_ref().map_or(Stands::No, |e| self.stands(e, shown, tile));
        if let Stands::Yes(site) = stands
            && let Some(mut e) = last.take()
        {
            self.walking.near_kept += 1;
            e.site = site;
            let version = self.answered_version(&e, count, shown, true);
            let answer = e.answer;
            e.tick = self.tick;
            e.version = version;
            let b = &mut *self.client;
            if b.nearest.len() >= ASKS_KEPT {
                b.nearest.remove(0);
            }
            b.nearest.push(e);
            self.reads.pending.push((key, version));
            mark!(4);
            #[cfg(feature = "measure")]
            clock.end();
            return answer.map_or(Value::Undef, |id| cx.handle(kind, id));
        }
        let b = &mut *self.client;
        let n = &mut *self.nearest;
        let prefer =
            last.as_ref().and_then(|e| e.answer).and_then(|id| n.handles.iter().position(|&h| h == id)).or_else(|| {
                match b.last_target {
                    Some((kind, id)) if kind == ask.kind => n.handles.iter().position(|&h| h == id),
                    _ => None,
                }
            });
        n.walk.clear();
        let mut best: Option<(u32, usize)> = None;
        mark!(2);
        #[cfg(feature = "measure")]
        if count > 0 {
            // Of the searches: a bot's tile among the last two it searched for mobs or items from; the scenery asked of.
            let m = &mut self.walking.near_cache;
            let mobs = n.engages.iter().any(|e| !matches!(e.target, Target::Scenery { .. } | Target::Wall { .. }));
            if mobs {
                let lru = m.tiles.entry(&*self.client as *const Client as usize).or_insert([u32::MAX; 2]);
                if lru.contains(&tile) {
                    m.hits += 1;
                } else {
                    m.misses += 1;
                    *lru = [tile, lru[0]];
                }
            }
            for e in &n.engages {
                if let Target::Scenery { x, y, id, dir } = e.target {
                    m.sites.insert((x, y, id, dir));
                }
            }
        }
        if count > 0 {
            let w = &mut self.walker;
            let before = w.walk.work(w.scratch);
            for (c, chunk) in n.engages.chunks(MAX_NEAREST_TARGETS).enumerate() {
                let base = c * MAX_NEAREST_TARGETS;
                let p = prefer.filter(|p| (base..base + chunk.len()).contains(p)).map(|p| p - base);
                let found = w.walk.nearest_engaged(w.scratch, self.view, chunk, NEAREST_STEPS, p, &mut n.found);
                let Some(f) = found else { continue };
                let k = base + f.target;
                let better = match best {
                    None => true,
                    Some((steps, j)) => {
                        f.steps < steps
                            || (f.steps == steps && Some(j) != prefer && (Some(k) == prefer || n.ties[k] < n.ties[j]))
                    }
                };
                if better {
                    best = Some((f.steps, k));
                    n.walk.clear();
                    n.walk.extend_from_slice(&n.found);
                }
            }
            let units = nearest_units(w.walk.work(w.scratch) - before);
            if self.walking.record {
                self.walking.near_units.push(units);
            }
            cx.charge(units);
        }
        mark!(3);
        let answer = best.map(|(_, k)| n.handles[k]);
        let site = best.and_then(|(steps, k)| {
            let site = match n.engages[k].target {
                Target::Scenery { x, y, id, dir } => Site { x, y, id, dir, wall: false },
                Target::Wall { x, y, id, dir } => Site { x, y, id, dir, wall: true },
                _ => return None,
            };
            let steps = u8::try_from(steps).ok()?;
            Some(SiteAt { site, tile, steps })
        });
        let mut e = last.unwrap_or(Answered {
            ask,
            key,
            answer: None,
            walk: Vec::new(),
            at: 0,
            shown: 0,
            tick: 0,
            version: 0,
            site: None,
        });
        e.answer = answer;
        e.at = tile;
        e.shown = shown;
        e.walk.clear();
        e.walk.extend_from_slice(&n.walk);
        e.site = site;
        let version = self.answered_version(&e, count, shown, true);
        e.tick = self.tick;
        e.version = version;
        let b = &mut *self.client;
        if b.nearest.len() >= ASKS_KEPT {
            b.nearest.remove(0);
        }
        b.nearest.push(e);
        self.reads.pending.push((key, version));
        mark!(4);
        #[cfg(feature = "measure")]
        clock.end();
        answer.map_or(Value::Undef, |id| cx.handle(kind, id))
    }

    /// Whether the answer `e` stands for the bot on `tile`, the view's targets summed `now`: they are as it was found
    /// of, and the bot is where the walker finds it again (or, none found, on the tile it was asked on). Where it
    /// stands, a site's (`SiteAt`) read on `tile`.
    ///
    /// A bot on its walk's tile `k` finds it `steps - k` off, and every other target as near or farther, which the
    /// walker prefers it among (`NearestScratch::walk`). A site's answer stands a step on, too: a step on the static
    /// map from where its steps were read, which it is a step nearer. Every other target was as near or farther
    /// there, and is a step nearer at most, a site's steps being the static map's shortest walk (`Grid::build`); one
    /// not found there, past `NEAREST_STEPS`, is `NEAREST_STEPS` off at least, and the answer nearer.
    fn stands(&self, e: &Answered, now: u64, tile: u32) -> Stands {
        if now != e.shown {
            return Stands::No;
        }
        if e.answer.is_none() {
            return if e.at == tile { Stands::Yes(None) } else { Stands::No };
        }
        let (world, walk) = (&self.realm.map, &*self.realm.walk);
        let site = e.site.and_then(|s| {
            if s.tile == tile {
                return Some(s);
            }
            let ((x0, y0), (x, y)) = (world.xy(s.tile), world.xy(tile));
            let (dx, dy) = (x as i64 - x0 as i64, y as i64 - y0 as i64);
            let d = (0..8).find(|&d| DX[d] as i64 == dx && DY[d] as i64 == dy)?;
            if world.exits(s.tile) >> d & 1 == 0 {
                return None;
            }
            let steps = walk.site_steps(&s.site, x, y)?;
            (steps != FAR && steps < s.steps).then_some(SiteAt { tile, steps, ..s })
        });
        match site {
            Some(s) => Stands::Yes(Some(s)),
            // On its walk: its site's steps read again where it stands, to step on from.
            None if e.walk.contains(&tile) => Stands::Yes(e.site.and_then(|s| {
                let (x, y) = world.xy(tile);
                let steps = walk.site_steps(&s.site, x, y)?;
                (steps != FAR).then_some(SiteAt { tile, steps, ..s })
            })),
            None => Stands::No,
        }
    }

    /// What the answer `e` stands on, the view's targets now `count` and summed `now`, and whether it stands
    /// (`stands`): while it does, the targets and the answer, so its version stays; else the targets and the bot's
    /// tile, where any target is shown.
    fn answered_version(&self, e: &Answered, count: usize, now: u64, stands: bool) -> u64 {
        let mut s = Sum::new();
        self.answered_terms(e, count, now, stands, &mut s);
        s.0
    }

    fn answered_terms<T: Terms>(&self, e: &Answered, count: usize, now: u64, stands: bool, s: &mut T) {
        match e.answer {
            Some(id) if stands => {
                s.add(1);
                s.add(e.shown);
                s.add(id);
                s.named(|| elem("answer", "kept"));
            }
            _ => {
                s.add(2);
                s.add(now);
                s.named(|| elem("targets", format!("{count}, {:08x}", now as u32)));
                if count > 0 {
                    s.add(self.realm.map.tile(self.view.x as u32, self.view.y as u32) as u64);
                    s.named(|| elem("tile", at(self.view.x, self.view.y)));
                }
            }
        }
    }

    /// The version of the `nearest*` question of input `key` now (`answered_version`), its targets read again but
    /// not searched; a question no longer kept, changed. A site's answer that stands is read on from where the bot
    /// stands (`stands`).
    fn nearest_version(&mut self, key: u64) -> u64 {
        let Some(i) = self.client.nearest.iter().position(|e| e.key == key) else { return u64::MAX };
        #[cfg(feature = "measure")]
        let mut clock = walk::prof::Clock::start(2);
        let ask = std::mem::take(&mut self.client.nearest[i].ask);
        let (count, now, _) = self.shown(&ask);
        self.client.nearest[i].ask = ask;
        let tile = self.realm.map.tile(self.view.x as u32, self.view.y as u32);
        let stands = self.stands(&self.client.nearest[i], now, tile);
        if let Stands::Yes(Some(site)) = stands {
            self.client.nearest[i].site = Some(site);
        }
        let v = self.answered_version(&self.client.nearest[i], count, now, matches!(stands, Stands::Yes(_)));
        #[cfg(feature = "measure")]
        {
            clock.mark(0);
            clock.end();
        }
        v
    }

    fn me(&mut self, cx: &mut Cx<Packet>, name: Name, args: Option<&[V]>) -> V {
        let a = args.unwrap_or(&[]);
        let v = self.view;
        let rules = &self.realm.place.rules;
        match name {
            Name::Realm => Value::Sym { set: Set::Realm, id: self.realm.id() },
            Name::TickMs => Value::Num(rules.tick_ms as f64),
            Name::IdleTimeOut => Value::Num(rules.idle_time_out as f64),
            Name::IdleInFights => Value::Bool(rules.idle_in_fights),
            Name::Now => Value::tick(self.tick as f64),
            Name::X => Value::Num(v.x as f64),
            Name::Y => Value::Num(v.y as f64),
            Name::Level | Name::MaxLevel => match self.skill(cx, a.first()) {
                Some(i) => {
                    let (cur, base) = v.skills[i];
                    Value::Num(if name == Name::Level { cur } else { base } as f64)
                }
                None => Value::Num(f64::NAN),
            },
            Name::Xp | Name::QuestStage | Name::QuestPoints | Name::EquipmentStat | Name::Kills => {
                match self.sheet_key(cx, name, a) {
                    Some(key) => Value::Num(self.sheet_value(key)),
                    None => Value::Num(f64::NAN),
                }
            }
            Name::CombatLevel => Value::Num(self.seat.combat_level().map_or_else(|| self.combat_level(), |c| c as f64)),
            Name::Fatigue => {
                if rules.fatigue {
                    Value::Num((self.seat.fatigue() * 100 / FATIGUE_MAX) as f64)
                } else {
                    Value::Num(f64::NAN)
                }
            }
            Name::Sleeping => Value::Bool(self.seat.sleeping()),
            Name::InCombat => Value::Bool(v.flags & FLAG_FIGHTING != 0),
            Name::Opponent => {
                if v.opponent == NONE16 {
                    Value::Undef
                } else {
                    cx.handle(K_NPC, v.opponent as u64)
                }
            }
            Name::PlayerOpponent => match self.seat.player_opponent() {
                Some(i) => cx.handle(PLAYER, i as u64),
                None => Value::Undef,
            },
            Name::CombatRounds => Value::Num(self.seat.combat_rounds().unwrap_or(0) as f64),
            Name::CombatStyle => match self.seat.combat_style() as usize {
                c if c < COMBAT_STYLES.len() => Value::Sym { set: Set::CombatStyle, id: c as u16 },
                _ => Value::Undef,
            },
            Name::Prayer => {
                self.ids_of(cx, a.first(), PRAYER);
                Value::Bool(self.ids.first().is_some_and(|&p| p >= 0 && self.seat.prayer(p as usize)))
            }
            Name::Walking => Value::Bool(self.seat.walking()),
            Name::MovedAt => Value::tick(self.seat.moved_at() as f64),
            // Warned since it last moved: the game logs it out `idleTimeOut` ticks after the warning.
            Name::IdleLogoutAt => {
                let at = self.idle_warned();
                self.reads.pending.push((part::IDLE, at.map_or(u64::MAX, u64::from)));
                at.map_or(Value::Undef, |at| Value::tick((at + rules.idle_time_out) as f64))
            }
            // As the lab's facts answer (facts.ts): never.
            Name::Batching => Value::Bool(false),
            Name::Deaths => Value::Num(self.seat.deaths() as f64),
            // The server's lines alone, as the lab's facts answer.
            Name::Messages => {
                let start = cx.list_start();
                for (_, l) in v.lines().filter(|(player, _)| !player) {
                    let t = cx.text(l);
                    cx.push_item(t);
                }
                cx.list_from(start)
            }
            Name::PrivateMessages => {
                let start = cx.list_start();
                for l in &self.seat.trading().private_now {
                    let h = cx.handle(PRIVATE_MESSAGE, l.serial as u64);
                    cx.push_item(h);
                }
                cx.list_from(start)
            }
            Name::TradeRequests => {
                let start = cx.list_start();
                for r in &self.seat.trading().requests {
                    let h = cx.handle(TRADE_REQUEST, r.serial as u64);
                    cx.push_item(h);
                }
                cx.list_from(start)
            }
            Name::TradeWindow => {
                let t = self.seat.trading();
                if t.window.is_some() { cx.handle(TRADE, t.serial as u64) } else { Value::Undef }
            }
            Name::HeardAt => {
                let want = a.first().and_then(|w| cx.str(w)).unwrap_or("");
                let (at, scan) = self.seat.heard_at(want);
                let scanned = scan.lines as u32 * HEARD_LINE + scan.bytes.div_ceil(1 << TEXT_SHIFT) as u32 * HEARD_SCAN;
                cx.charge(if scan.fresh { HEARD_FRESH } else { 0 } + scanned);
                // A line is kept with the tick of the frame it came in, the server's tick that sent it; the bot reads
                // it in the tick after, `bot.now`, as the server writes a tick's packets only once every player's
                // were handled and moves to the next tick after (Server.java:714-736, :770).
                at.map_or(Value::Undef, |t| Value::tick(t.wrapping_add(1) as f64))
            }
            Name::Inventory => {
                let start = cx.list_start();
                for i in 0..v.inventory.len() {
                    let h = cx.handle(SLOT, i as u64);
                    cx.push_item(h);
                }
                cx.list_from(start)
            }
            Name::FreeSlots => Value::Num((INV - v.inventory.len()) as f64),
            Name::Item => {
                self.ids_of(cx, a.first(), ITEM);
                let worn = match a.get(1) {
                    Some(Value::Bool(b)) => Some(*b),
                    _ => None,
                };
                for &id in self.ids.iter() {
                    if let Some(i) = v
                        .inventory
                        .iter()
                        .position(|x| x.id as i32 == id && worn.is_none_or(|w| (x.bits & ITEM_WORN != 0) == w))
                    {
                        return cx.handle(SLOT, i as u64);
                    }
                }
                if self.realm.place.rules.equipment_tab && worn != Some(false) {
                    for &id in self.ids.iter() {
                        if let Some(w) = v.worn.iter().find(|w| w.id as i32 == id) {
                            return cx.handle(WORN, w.slot as u64);
                        }
                    }
                }
                Value::Undef
            }
            Name::Count => {
                self.ids_of(cx, a.first(), ITEM);
                // Its option as the compiler passes it: `worn`, none for any.
                let worn = match a.get(1) {
                    Some(Value::Bool(b)) => Some(*b),
                    _ => None,
                };
                let ids = &self.ids;
                let n: u32 = v
                    .inventory
                    .iter()
                    .filter(|i| ids.contains(&(i.id as i32)) && worn.is_none_or(|w| (i.bits & ITEM_WORN != 0) == w))
                    .map(|i| i.amount)
                    .sum::<u32>()
                    + if worn == Some(false) {
                        0
                    } else {
                        v.worn.iter().filter(|i| ids.contains(&(i.id as i32))).map(|i| i.amount).sum::<u32>()
                    };
                Value::Num(n as f64)
            }
            Name::Wearing => {
                self.ids_of(cx, a.first(), ITEM);
                let ids = &self.ids;
                Value::Bool(
                    v.inventory.iter().any(|i| i.bits & ITEM_WORN != 0 && ids.contains(&(i.id as i32)))
                        || v.worn.iter().any(|i| ids.contains(&(i.id as i32))),
                )
            }
            Name::Worn => {
                let start = cx.list_start();
                if self.realm.place.rules.equipment_tab {
                    for w in &v.worn {
                        let h = cx.handle(WORN, w.slot as u64);
                        cx.push_item(h);
                    }
                } else {
                    for (s, i) in v.inventory.iter().enumerate() {
                        if i.bits & ITEM_WORN != 0 {
                            let h = cx.handle(SLOT, s as u64);
                            cx.push_item(h);
                        }
                    }
                }
                cx.list_from(start)
            }
            Name::Blocked => {
                let (x, y) = (num(&a[0]), num(&a[1]));
                Value::Bool(!self.standable(x, y))
            }
            Name::Reachable => {
                let (x, y) = (num(&a[0]), num(&a[1]));
                Value::Bool(self.reachable(cx, x, y))
            }
            Name::FreeTileBeside => self.free_tile_beside(cx),
            Name::SeenBy => self.seen_by(cx, a),
            Name::Route => {
                let (x, y) = (num(&a[0]), num(&a[1]));
                self.route(cx, x, y)
            }
            Name::Scenery => self.listed(cx, K_SCENERY, a),
            Name::Walls => self.listed(cx, K_WALL, a),
            Name::Npcs => self.listed(cx, K_NPC, a),
            Name::Players => self.listed(cx, PLAYER, a),
            Name::GroundItems => self.listed(cx, GROUND, a),
            Name::NearestScenery
            | Name::NearestWall
            | Name::NearestNpc
            | Name::NearestPlayer
            | Name::NearestGroundItem => {
                let kind = match name {
                    Name::NearestScenery => K_SCENERY,
                    Name::NearestWall => K_WALL,
                    Name::NearestNpc => K_NPC,
                    Name::NearestPlayer => PLAYER,
                    _ => GROUND,
                };
                let ask = self.ask_of(cx, kind, a);
                self.nearest(cx, ask)
            }
            Name::SceneryAt | Name::WallsAt | Name::NpcsAt | Name::GroundItemsAt | Name::PlayersAt => {
                self.at(cx, name, a)
            }
            Name::Npc | Name::Player => self.looked_up(cx, name, a),
            Name::Menu => {
                let start = cx.list_start();
                for o in v.menu() {
                    let t = cx.text(o);
                    cx.push_item(t);
                }
                cx.list_from(start)
            }
            Name::BankOpen => Value::Bool(v.flags & FLAG_BANK != 0),
            Name::Banked => {
                if !v.bank_seen {
                    return Value::Num(f64::NAN);
                }
                self.ids_of(cx, a.first(), ITEM);
                let ids = &self.ids;
                Value::Num(v.bank.iter().filter(|(i, _)| ids.contains(&(*i as i32))).map(|b| b.1).sum::<u32>() as f64)
            }
            Name::ShopOpen => Value::Bool(matches!(self.seat.open(), Open::Shop(_))),
            Name::ShopStock | Name::ShopPrice => {
                let Open::Shop(_) = self.seat.open() else {
                    return Value::Num(if name == Name::ShopStock { 0.0 } else { f64::NAN });
                };
                self.ids_of(cx, a.first(), ITEM);
                let seat = &*self.seat;
                match self.ids.iter().find_map(|&i| seat.shop_offer(i as u16)) {
                    Some((stock, _)) if name == Name::ShopStock => Value::Num(stock as f64),
                    Some((_, price)) => Value::Num(price as f64),
                    None => Value::Num(if name == Name::ShopStock { 0.0 } else { f64::NAN }),
                }
            }
            _ => panic!("the engine does not answer bot.{}", name.as_str()),
        }
    }

    /// A tile stops sight: its traversal mask's `SIGHT_BLOCK`, every tile off the map.
    fn sight_blocked(&self) -> impl Fn(i32, i32) -> bool + Copy + '_ {
        let w = &self.realm.map;
        move |x, y| w.mask(x, y) & SIGHT_BLOCK != 0
    }

    /// `bot.seenBy(x, y, …)` or `bot.seenBy(tiles, …)`, the options from the third argument on, as the compiler passes
    /// them: groups of three, `npcIds`, `npcs`, `range`, one group or many. A group's NPC either filter names counts;
    /// with neither, any. An NPC watches from the largest range of the groups that keep it. Its work is charged to the
    /// tick: the tables' cells read for the NPCs in view, a unit an NPC and group tested, then `sight::seen_by`'s, as
    /// facts.ts charges it. The answer is an input of its own (`seen_version`): the NPCs in view its groups keep within
    /// their range of its tiles.
    fn seen_by(&mut self, cx: &mut Cx<Packet>, a: &[V]) -> V {
        let mut groups: Vec<SeenGroup> = Vec::new();
        let mut g = 2;
        while g == 2 || g < a.len() {
            let given = |i: usize| a.get(i).is_some_and(|x| !matches!(x, Value::Undef));
            let ids = given(g).then(|| {
                self.ids_of(cx, a.get(g), NPC);
                self.ids.clone()
            });
            let npcs = given(g + 1).then(|| {
                let mut l = Vec::new();
                let mut one = |x: &V| {
                    if let Value::Handle { kind: K_NPC, id, .. } = x {
                        l.push(*id);
                    }
                };
                match cx.len(&a[g + 1]) {
                    Some(n) => (0..n).for_each(|i| one(&cx.item(&a[g + 1], i))),
                    None => one(&a[g + 1]),
                }
                l
            });
            let range = match a.get(g + 2) {
                None | Some(Value::Undef) => f64::INFINITY,
                Some(Value::Num(r)) => *r,
                Some(_) => f64::NAN,
            };
            groups.push(SeenGroup { ids, npcs, range });
            g += 3;
        }
        self.seen_tiles.clear();
        let many = a.first().and_then(|t| cx.len(t));
        match many {
            Some(n) => {
                for i in 0..n {
                    let t = cx.item(&a[0], i);
                    let tile = match cx.len(&t) {
                        Some(2) => sight::tile(num(&cx.item(&t, 0)), num(&cx.item(&t, 1))),
                        _ => None,
                    };
                    self.seen_tiles.push(tile);
                }
            }
            None => self.seen_tiles.push(sight::tile(num(&a[0]), a.get(1).map_or(f64::NAN, num))),
        }
        let bounds = self.seen_tiles.iter().flatten().fold(None, |b: Option<(i32, i32, i32, i32)>, &(x, y)| {
            Some(b.map_or((x, y, x, y), |b| (b.0.min(x), b.1.min(y), b.2.max(x), b.3.max(y))))
        });
        self.watchers.clear();
        let watchers = &mut *self.watchers;
        let (bx, by) = (self.view.x, self.view.y);
        let mut in_view = 0u32;
        let mut version = Sum::new();
        let sight = self.seat.sight();
        let read = self.tables.npcs(bx, by, &sight, |n| {
            in_view += 1;
            let mut range = f64::NAN;
            for g in &groups {
                if g.keeps(n) && !g.range.is_nan() && (range.is_nan() || g.range > range) {
                    range = g.range;
                }
            }
            if !range.is_nan() {
                watchers.push((n.x as i32, n.y as i32, range));
            }
            seen_add(&mut version, &groups, bounds, n, &self.realm.defs);
        });
        Self::read_charged(cx, read);
        let tested = in_view * groups.len() as u32 * SIGHT_TEST;
        let key = self.seen_key(SeenAsk { groups, bounds });
        self.reads.pending.push((key, version.0));
        let start = cx.list_start();
        let left = cx.left();
        let mut first = None;
        let mut answer = |s: bool| {
            if many.is_some() {
                cx.push_item(Value::Bool(s));
            } else {
                first.get_or_insert(s);
            }
        };
        // The walks' answers and units are the watchers' and the tiles' alone, the map's walls the static map's: kept
        // for the tick's other questions the same, each charged them. One that went past `left` stopped short, and
        // would where kept: it is worked out.
        self.shared.at(self.tick);
        self.shared.sight_key(self.watchers, self.seen_tiles);
        let kept = self.shared.sight().filter(|&(_, walks)| tested.saturating_add(walks) <= left).map(|(a, walks)| {
            a.iter().for_each(|&s| answer(s));
            tested + walks
        });
        let units = match kept {
            Some(units) => units,
            None => {
                let blocked = self.sight_blocked();
                let mut answers = Vec::with_capacity(self.seen_tiles.len());
                let units =
                    sight::seen_by(self.watchers, self.seen_tiles.iter().copied(), blocked, tested, left, |s| {
                        answers.push(s);
                        answer(s);
                    });
                if units <= left && answers.len() == self.seen_tiles.len() {
                    self.shared.keep_sight(&answers, units - tested);
                }
                units
            }
        };
        cx.charge(units);
        if many.is_some() { cx.list_from(start) } else { Value::Bool(first.unwrap_or(false)) }
    }

    /// The tick of the game's idle warning in force: heard since the bot last moved. The game logs it out
    /// `idleTimeOut` ticks after.
    /// The input of a stats or quest tab fact asked with `a` (`part::SHEET`'s bits below it): a quest named that the
    /// client was not sent is the quest list's; none for a skill or bonus the realm has not.
    fn sheet_key(&self, cx: &Cx<Packet>, name: Name, a: &[V]) -> Option<u64> {
        use part::*;
        Some(match name {
            Name::Xp => SHEET_XP << 16 | self.skill(cx, a.first())? as u64,
            Name::QuestStage => {
                let want = cx.str(a.first()?)?;
                let names = self.seat.sheet().quest_names;
                match names.binary_search_by(|q| q.1.as_str().cmp(want)) {
                    Ok(i) => SHEET_QUEST << 16 | names[i].0 as u64,
                    Err(_) => SHEET_QUESTS << 16,
                }
            }
            Name::QuestPoints => SHEET_QUEST_POINTS << 16,
            Name::EquipmentStat => match *a.first()? {
                Value::Sym { set: Set::EquipmentStat, id } => SHEET_BONUS << 16 | id as u64,
                ref v => {
                    let want = cx.str(v)?;
                    SHEET_BONUS << 16 | EQUIPMENT_STATS.iter().position(|s| *s == want)? as u64
                }
            },
            Name::Kills => SHEET_KILLS << 16,
            _ => return None,
        })
    }

    /// A stats or quest tab fact's answer, by its key: experience as the client shows it, whole; a quest's stage, -1
    /// complete, 0 not started; NaN for a quest the client was not sent.
    fn sheet_value(&self, key: u64) -> f64 {
        use part::*;
        let (kind, i) = (key >> 16, (key & 0xFFFF) as usize);
        let sheet = self.seat.sheet();
        match kind {
            SHEET_XP => (sheet.xp[i] / 4) as f64,
            SHEET_QUEST => self.seat.account().quests.iter().find(|q| q.0 as usize == i).map_or(0.0, |q| q.1 as f64),
            SHEET_QUEST_POINTS => self.seat.account().quest_points as f64,
            SHEET_BONUS => sheet.bonuses[i] as f64,
            SHEET_KILLS => sheet.kills as f64,
            _ => f64::NAN,
        }
    }

    /// A stats or quest tab fact's version: its answer; the quest list's, how many quests it holds.
    fn sheet_version(&self, key: u64) -> u64 {
        if key >> 16 == part::SHEET_QUESTS {
            return self.seat.sheet().quest_names.len() as u64;
        }
        self.sheet_value(key).to_bits()
    }

    /// What a stats or quest tab input is of, for the lab.
    fn sheet_name(&self, key: u64) -> String {
        use part::*;
        let i = (key & 0xFFFF) as usize;
        match key >> 16 {
            SHEET_XP => format!("{} xp", SKILLS[i]),
            SHEET_QUEST => self.seat.quest_name(i as u16).map_or_else(|| format!("quest {i}"), str::to_owned),
            SHEET_QUEST_POINTS => "quest points".to_owned(),
            SHEET_BONUS => EQUIPMENT_STATS[i].to_owned(),
            SHEET_KILLS => "kills".to_owned(),
            _ => "quests".to_owned(),
        }
    }

    fn sheet_shown(&self, key: u64) -> String {
        if key >> 16 == part::SHEET_QUESTS {
            return self.seat.sheet().quest_names.len().to_string();
        }
        self.sheet_value(key).to_string()
    }

    /// A stats or quest tab fact asked with `a` is an input of its own, its answer the version.
    fn note_sheet(&mut self, cx: &Cx<Packet>, name: Name, a: &[V]) {
        if let Some(key) = self.sheet_key(cx, name, a) {
            let version = self.sheet_version(key);
            self.reads.pending.push((part::SHEET | key, version));
        }
    }

    fn idle_warned(&self) -> Option<u32> {
        self.seat.idle_warned().filter(|&at| at >= self.seat.moved_at())
    }

    /// `bot.players` with filters given: those of the names given, or of all in view, that pass each filter, in the
    /// view's order or, sorted, by distance; at most `limit`. Its inputs are the parts its filters read, on whose
    /// change the gate asks it again, charged, and wakes the script only where it answers otherwise.
    fn players_filtered(&mut self, cx: &mut Cx<Packet>, a: &[V]) -> V {
        use part::*;
        let start = cx.list_start();
        let mut parts = bit(PLAYERS) | bit(TILE);
        let Some(ask) = self.players_ask(cx, a) else {
            self.note(parts);
            return cx.list_from(start);
        };
        if ask.attackable.is_some() {
            parts |= bit(ME) | bit(KNOWN);
        }
        if ask.can_range.is_some() && ask.radius.is_none() {
            parts |= bit(ITEMS);
        }
        if ask.max_hits.is_some() || ask.not_friends.is_some() || ask.mine.is_some() {
            parts |= bit(KNOWN);
        }
        self.note(parts);
        let mut near = std::mem::take(self.near);
        let units = self.players_answer(&ask, &mut near, cx.left());
        cx.charge(units);
        for &(_, k) in &near {
            let h = cx.handle(PLAYER, Cand::of(k).index as u64);
            cx.push_item(h);
        }
        *self.near = near;
        cx.list_from(start)
    }

    /// The question of `bot.players`' arguments, its lists of names hashed and charged; none where they would take
    /// more than the tick has left, which is undone.
    fn players_ask(&mut self, cx: &mut Cx<Packet>, a: &[V]) -> Option<PlayersAsk> {
        let num = |k: usize| match a.get(k) {
            Some(Value::Num(n)) if !n.is_nan() => Some(*n),
            _ => None,
        };
        let flag = |k: usize| match a.get(k) {
            Some(Value::Bool(b)) => Some(*b),
            _ => None,
        };
        let range = |lo: usize, hi: usize| {
            let (lo, hi) = (num(lo), num(hi));
            (lo.is_some() || hi.is_some()).then(|| (lo.unwrap_or(f64::NEG_INFINITY), hi.unwrap_or(f64::INFINITY)))
        };
        let lists = [a.first(), a.get(3), a.get(4)].map(|l| l.filter(|v| !matches!(v, Value::Undef)));
        let units: u64 = [(lists[0], VIEW_AT), (lists[1], PLAYER_NAME), (lists[2], PLAYER_NAME)]
            .iter()
            .map(|&(l, each)| l.and_then(|l| cx.len(l)).unwrap_or(0) as u64 * each as u64)
            .sum();
        if units > cx.left() as u64 {
            cx.charge(units.min(u32::MAX as u64) as u32);
            return None;
        }
        cx.charge(units as u32);
        let strings = |l: Option<&V>| {
            l.and_then(|l| {
                let n = cx.len(l)?;
                Some((0..n).filter_map(|i| cx.str(&cx.item(l, i)).map(str::to_owned)).collect::<Vec<_>>())
            })
        };
        let hashes = |l: Option<&V>| {
            l.and_then(|l| {
                let n = cx.len(l)?;
                let mut h: Vec<u64> =
                    (0..n).filter_map(|i| cx.str(&cx.item(l, i)).map(crate::seen::name_hash)).collect();
                h.sort_unstable();
                h.dedup();
                Some(h)
            })
        };
        Some(PlayersAsk {
            names: strings(lists[0]),
            combat: range(1, 2),
            name_in: hashes(lists[1]),
            name_out: hashes(lists[2]),
            distance: range(5, 6),
            same_component: flag(7),
            can_range: flag(8),
            can_mage: flag(9),
            range_me: flag(10),
            mage_me: flag(11),
            radius: num(12),
            mine: flag(13),
            attackable: flag(14),
            wild: range(15, 16),
            skulled: flag(17),
            in_combat: flag(18),
            max_hits: num(19),
            not_friends: flag(20),
            sort: match a.get(21).and_then(|v| cx.str(v)) {
                Some("distance") => Some(Sort::Distance),
                Some("steps") => Some(Sort::Steps),
                _ => None,
            },
            limit: num(22).map(|n| n.max(0.0).min(usize::MAX as f64) as usize),
            can_reach: flag(23),
            max_steps: num(24).map_or(NEAREST_STEPS, |n| n.clamp(0.0, NEAREST_STEPS as f64) as u32),
        })
    }

    /// Per player of `out`, into `nearest.steps` by its place, the fewest steps the bot walks on the static map to a
    /// tile it fights the player from, within `ask.max_steps`, `None` past them: one walk search for them all
    /// (`Walk::reached_mobs`, `nearest*`'s), the reach `canReach` names: with `canRange` the ranged weapon's
    /// (`reach`, none without one), with `canMage` a spell's, and either way each one's; else melee. Without `sort:
    /// "steps"` a player reached is `Some(0)`. Returns the search's units (`nearest_units`); none is made where its
    /// most (`Walk::reached_mobs_most`) is more than the tick has `left`, which it returns, the script to fault.
    fn players_reached(&mut self, ask: &PlayersAsk, reach: Option<Reach>, out: &[(u32, u64)], left: u32) -> u32 {
        let line = |r: Reach| match r {
            Reach::Within(radius) => MobReach::Line { radius, square: false, both: false },
            Reach::Square(radius) => MobReach::Line { radius, square: true, both: false },
        };
        let mut kinds: Vec<Option<MobReach>> = Vec::new();
        if ask.can_range == Some(true) {
            kinds.push(reach.map(line));
        }
        if ask.can_mage == Some(true) {
            kinds.push(Some(line(pvp::SPELL_REACH)));
        }
        if kinds.is_empty() {
            kinds.push(Some(MobReach::Melee));
        }
        let n = &mut *self.nearest;
        n.mobs.clear();
        for &(_, k) in out {
            let c = Cand::of(k);
            n.mobs.extend(kinds.iter().flatten().map(|&reach| ReachedMob { x: c.x, y: c.y, reach }));
        }
        let steps = ask.sort == Some(Sort::Steps);
        n.steps.clear();
        n.steps.resize(out.len(), None);
        let most = nearest_units(self.walker.walk.reached_mobs_most(&n.mobs, ask.max_steps, steps));
        if most > left {
            return most;
        }
        let from = self.realm.map.tile(self.view.x as u32, self.view.y as u32);
        let w = &mut self.walker;
        let before = w.walk.work(w.scratch);
        w.walk.reached_mobs(w.scratch, from, &n.mobs, ask.max_steps, steps, &mut n.each);
        // A player fought by each reach asked: the farthest of their walks.
        let (per, armed) = (kinds.iter().flatten().count(), kinds.iter().all(Option::is_some));
        n.steps.clear();
        for p in 0..out.len() {
            let all = (0..per).try_fold(0, |most: u32, i| n.each[p * per + i].map(|s| most.max(s)));
            n.steps.push(all.filter(|_| armed));
        }
        nearest_units(w.walk.work(w.scratch) - before)
    }

    /// The answer to `ask` into `out`, each player packed (`Cand`) beside its place in the answer's order, and its
    /// units: the view's read, each filter's test of each player it is asked of, and the sort.
    fn players_answer(&mut self, ask: &PlayersAsk, out: &mut Vec<(u32, u64)>, left: u32) -> u32 {
        let (v, t, realm) = (self.view, self.tables, self.realm);
        let (bx, by) = (v.x, v.y);
        out.clear();
        let mut units = 0u32;
        let sight = self.seat.sight();
        match &ask.names {
            Some(names) => {
                for name in names {
                    if let Some(m) = self.player_named(name).and_then(|i| t.player(i as u32)) {
                        let skulled = sight.skulled(m.index);
                        let c = Cand { index: m.index, x: m.x, y: m.y, fighting: m.fighting, skulled };
                        out.push((out.len() as u32, c.pack()));
                    }
                }
            }
            None => {
                let r = t.players(bx, by, &sight, |m| {
                    let skulled = sight.skulled(m.index);
                    let c = Cand { index: m.index, x: m.x, y: m.y, fighting: m.fighting, skulled };
                    out.push((out.len() as u32, c.pack()));
                });
                units += r.cells * VIEW_CELL + r.read * VIEW_ITEM;
            }
        }
        let w = &realm.map;
        let my_wild = pvp::wild_level(bx, by);
        let my_combat = self.seat.combat_level().map_or_else(|| self.combat_level(), |c| c as f64);
        let reach = match ask.radius {
            Some(r) => Some(Reach::Within(r.clamp(0.0, pvp::FIRE_REACH as f64) as u32)),
            None if ask.can_range.is_some() => {
                let worn = if realm.place.rules.equipment_tab {
                    v.worn.iter().map(|w| w.id).collect::<Vec<_>>()
                } else {
                    v.inventory.iter().filter(|i| i.bits & ITEM_WORN != 0).map(|i| i.id).collect()
                };
                pvp::weapon_reach(worn.into_iter())
            }
            None => None,
        };
        let walked = ask.can_reach.is_some() || ask.sort == Some(Sort::Steps);
        let names_test = |set: &Vec<u64>| if set.len() > PLAYER_NAMES_SMALL { PLAYER_NAMES_LARGE } else { PLAYER_TEST };
        let seat = &*self.seat;
        let mut kept = 0usize;
        let limit = if ask.sort.is_some() || walked { usize::MAX } else { ask.limit.unwrap_or(usize::MAX) };
        out.retain(|&(_, k)| {
            if kept >= limit {
                return false;
            }
            let c = Cand::of(k);
            let mut test = |u: u32| units += u;
            let known = seat.player_known(c.index);
            let fire = |reach: Reach, from: (u16, u16), to: (u16, u16), test: &mut dyn FnMut(u32)| {
                let (hit, walked) = realm.lines().fire(&*realm.walk, reach, from.0, from.1, to.0, to.1);
                test(if walked { PLAYER_LINE_WALK } else { PLAYER_TEST });
                hit
            };
            let distance = chebyshev(c.x, c.y, bx, by) as f64;
            let pass = ask.distance.is_none_or(|(lo, hi)| {
                test(PLAYER_TEST);
                (lo..=hi).contains(&distance)
            }) && ask.combat.is_none_or(|(lo, hi)| {
                test(PLAYER_TEST);
                known.is_some_and(|(_, l)| (lo..=hi).contains(&(l as f64)))
            }) && wants(ask.skulled, || {
                test(PLAYER_TEST);
                c.skulled
            }) && wants(ask.in_combat, || {
                test(PLAYER_TEST);
                c.fighting
            }) && ask.wild.is_none_or(|(lo, hi)| {
                test(PLAYER_TEST);
                (lo..=hi).contains(&(pvp::wild_level(c.x, c.y) as f64))
            }) && ask.max_hits.is_none_or(|most| {
                test(PLAYER_TEST);
                seat.player_hits(c.index).is_some_and(|(hits, max)| max > 0 && hits as f64 * 100.0 <= most * max as f64)
            }) && ask.name_in.as_ref().is_none_or(|set| {
                test(names_test(set));
                known.is_some_and(|(h, _)| set.binary_search(&h).is_ok())
            }) && ask.name_out.as_ref().is_none_or(|set| {
                test(names_test(set));
                known.is_some_and(|(h, _)| set.binary_search(&h).is_err())
            }) && wants(ask.not_friends, || {
                test(PLAYER_FRIEND);
                known.is_some_and(|(h, _)| !seat.friend(h))
            }) && wants(ask.mine, || {
                test(PLAYER_TEST);
                known.is_some_and(|(h, _)| seat.mine(h))
            }) && wants(ask.attackable, || {
                test(PLAYER_TEST);
                // Player.checkAttack (Player.java:872-944) on a world without PK mode, every realm's: no party
                // member, and both in the Wilderness, their combat levels within each one's level of it
                // (Player.java:910-927). The levels are those the client was shown.
                let their_wild = pvp::wild_level(c.x, c.y);
                known.is_some_and(|(_, l)| {
                    let diff = (my_combat - l as f64).abs();
                    !seat.party_mate(c.index)
                        && my_wild >= 1
                        && their_wild >= 1
                        && diff <= my_wild as f64
                        && diff <= their_wild as f64
                })
            }) && wants(ask.same_component, || {
                test(PLAYER_TEST);
                realm.components.same(&*realm.walk, w, (bx, by), (c.x, c.y))
            }) && (ask.can_reach.is_some()
                || wants(ask.can_range, || reach.is_some_and(|r| fire(r, (bx, by), (c.x, c.y), &mut test))))
                && (ask.can_reach.is_some()
                    || wants(ask.can_mage, || fire(pvp::SPELL_REACH, (bx, by), (c.x, c.y), &mut test)))
                && wants(ask.range_me, || fire(pvp::RANGE_REACH_MOST, (c.x, c.y), (bx, by), &mut test))
                && wants(ask.mage_me, || fire(pvp::SPELL_REACH, (c.x, c.y), (bx, by), &mut test));
            kept += pass as usize;
            pass
        });
        // The walk search last, of the players every other filter passed: one search for them all.
        if walked {
            units = units.saturating_add(self.players_reached(ask, reach, out, left.saturating_sub(units)));
            let steps = &self.nearest.steps;
            let (mut at, limit) = (0, if ask.sort.is_some() { usize::MAX } else { ask.limit.unwrap_or(usize::MAX) });
            let mut kept = 0usize;
            out.retain_mut(|e| {
                at += 1;
                let pass = kept < limit
                    && wants(ask.can_reach, || {
                        units += PLAYER_TEST;
                        steps[at - 1].is_some()
                    });
                if pass && ask.sort == Some(Sort::Steps) {
                    e.0 |= steps[at - 1].unwrap_or(NEAREST_STEPS + 1) << 16;
                }
                kept += pass as usize;
                pass
            });
        }
        if let Some(sort) = ask.sort {
            units += out.len() as u32 * PLAYER_SORTED;
            if sort == Sort::Distance {
                for e in out.iter_mut() {
                    let c = Cand::of(e.1);
                    e.0 |= chebyshev(c.x, c.y, bx, by) << 16;
                }
            }
            out.sort_unstable_by_key(|e| e.0);
            out.truncate(ask.limit.unwrap_or(usize::MAX));
        }
        units
    }

    /// The input of a `bot.seenBy` question asked this run: one asked before in the run is its input again.
    fn seen_key(&mut self, ask: SeenAsk) -> u64 {
        let at = match self.reads.seen.iter().find(|s| s.1 == ask) {
            Some(s) => s.0,
            None => {
                let s = self.reads.serial();
                self.reads.seen.push((s, ask));
                s
            }
        };
        part::SEEN_BY | at as u64
    }

    /// The version of the `bot.seenBy` question of input `key` now (`seen_add`), the NPCs in view read again.
    fn seen_version(&self, key: u64) -> u64 {
        let mut version = Sum::new();
        self.seen_terms(key, &mut version);
        version.0
    }

    fn seen_terms<T: Terms>(&self, key: u64, version: &mut T) {
        let s = (key & !part::SEEN_BY) as u32;
        let ask = &self.reads.seen.iter().find(|a| a.0 == s).expect("a question the watch holds").1;
        let sight = self.seat.sight();
        let defs = &self.realm.defs;
        self.tables.npcs(self.view.x, self.view.y, &sight, |n| seen_add(version, &ask.groups, ask.bounds, n, defs));
    }

    fn standable(&self, x: f64, y: f64) -> bool {
        let w = &self.realm.map;
        x >= 0.0 && y >= 0.0 && (x as u32) < w.width && (y as u32) < w.height && w.standable(w.tile(x as u32, y as u32))
    }

    /// A walk on the static map reaches the tile, or beside it where no step ends on it, within `NEAREST_STEPS`
    /// (the walker's `step::reachable`, as the lab's `walk_reachable`). Its search's work is charged to the tick, as
    /// `nearest`'s.
    fn reachable(&mut self, cx: &mut Cx<Packet>, x: f64, y: f64) -> bool {
        let w = &self.realm.map;
        if !(x >= 0.0 && y >= 0.0 && (x as u32) < w.width && (y as u32) < w.height) {
            return false;
        }
        let from = w.tile(self.view.x as u32, self.view.y as u32);
        let to = w.tile(x as u32, y as u32);
        // A search of the static map, from and to the same tiles, finds the same, with the same work (shared.rs).
        self.shared.at(self.tick);
        let (found, work) = match self.shared.reachable(from, to) {
            Some(kept) => kept,
            None => {
                let ww = &mut self.walker;
                let before = ww.walk.work(ww.scratch);
                let found = ww.walk.reachable(ww.scratch, from, x as u32, y as u32, NEAREST_STEPS).is_some();
                let work = ww.walk.work(ww.scratch) - before;
                self.shared.keep_reachable(from, to, found, work);
                (found, work)
            }
        };
        cx.charge(nearest_units(work));
        found
    }

    /// `bot.freeTileBeside`: the first tile a step from the bot's goes onto, of x + 1, x - 1, y + 1, y - 1, then the
    /// diagonals (+1, +1), (-1, -1), (+1, -1), (-1, +1); undefined for none. A step is the static map's
    /// (`World::exits`, the server's `checkAdjacent`, WalkingQueue.java:93, PathValidation.java:522-600) past the
    /// bodies in view: an NPC of the realm's `npc_blocking` stands on the tile, or on either tile a diagonal passes
    /// (PathValidation.java:630, :658-692). No player blocks: player_blocking is 0 on both realms (uranium.conf:201,
    /// rsccoleslaw.conf:203). Charged `VIEW_ITEM` an NPC in view read.
    fn free_tile_beside(&mut self, cx: &mut Cx<Packet>) -> V {
        const ORDER: [usize; 8] = [4, 3, 6, 1, 7, 0, 2, 5];
        let v = self.view;
        let w = &self.realm.map;
        let (bx, by) = (v.x as u32, v.y as u32);
        if bx >= w.width || by >= w.height {
            return Value::Undef;
        }
        let exits = w.exits(w.tile(bx, by));
        if exits == 0 {
            return Value::Undef;
        }
        // The bodies round the bot: a bit a tile of the 3 by 3 square, (dx + 1) + 3 (dy + 1).
        let mut bodies = 0u16;
        let npcs = self.walker.npcs;
        if npcs.blocking != live::Blocking::None {
            cx.charge(v.npcs.len() as u32 * VIEW_ITEM);
            let level = live::combat_level(v);
            for m in &v.npcs {
                let (dx, dy) = (m.x as i32 - bx as i32, m.y as i32 - by as i32);
                if dx.abs() <= 1 && dy.abs() <= 1 && npcs.blocks(m.id, level) {
                    bodies |= 1 << ((dx + 1) + 3 * (dy + 1));
                }
            }
        }
        let body = |dx: i32, dy: i32| bodies >> ((dx + 1) + 3 * (dy + 1)) & 1 != 0;
        for d in ORDER {
            let (dx, dy) = (DX[d], DY[d]);
            if exits & (1 << d) == 0 || body(dx, dy) || (dx != 0 && dy != 0 && (body(dx, 0) || body(0, dy))) {
                continue;
            }
            let (x, y) = (bx.wrapping_add_signed(dx), by.wrapping_add_signed(dy));
            return cx.handle(TILE, (x as u64) << 16 | y as u64);
        }
        Value::Undef
    }

    /// `bot.route(x, y)`: the step a navigator of the tile's sends toward it this tick, as a handle (`Routes`).
    fn route(&mut self, cx: &mut Cx<Packet>, x: f64, y: f64) -> V {
        let world = &self.realm.map;
        if !(x >= 0.0 && y >= 0.0 && (x as u32) < world.width && (y as u32) < world.height) {
            return Value::Undef;
        }
        self.route_to(cx, (x as u16, y as u16))
    }

    /// `bot.route`'s answer toward `tile`: a tile of the map, or the banks of a set (`banks_goal`), the one of which
    /// the bot's own trip reaches cheapest the route goes to (`NavState::cheapest_goal`).
    fn route_to(&mut self, cx: &mut Cx<Packet>, tile: (u16, u16)) -> V {
        #[cfg(feature = "measure")]
        let mut clock = walk::prof::Clock::start(3);
        macro_rules! mark {
            ($p:expr) => {
                #[cfg(feature = "measure")]
                clock.mark($p);
            };
        }
        let (tick, key, at) = (self.tick, self.walker.key, (self.view.x, self.view.y));
        let routes = &mut *self.nav;
        // The most recently asked last.
        let kept = routes.goals.iter().position(|g| g.tile == tile).map(|i| {
            let g = routes.goals.remove(i);
            routes.goals.push(g);
            routes.goals.len() - 1
        });
        let (mut followed, mut follows_now) = (false, false);
        let mut cause = None;
        if let Some(g) = kept.map(|i| &routes.goals[i]) {
            // Its answer this tick again; no route, kept; or the stretch its last step answered, the bot following
            // it: the same step, and no step of the navigator.
            let again = if let Some((t, step)) = g.memo
                && t == tick
            {
                Some((step, if g.held.is_some() { Read::Held } else { Read::Now }))
            } else if g.key == key && g.none == Some(at) {
                Some((None, Read::NoRoute))
            } else if g.key == key
                && let Some(h) = &g.held
            {
                cause = held_up(h, self.client, self.seat.stepped_at(), self.view, tick, &self.walker);
                cause.is_none().then(|| {
                    let (x, y) = (h.tiles[h.tiles.len() - 2] as u16, h.tiles[h.tiles.len() - 1] as u16);
                    self.route_tiles.clear();
                    self.route_tiles.extend_from_slice(&h.tiles);
                    self.walking.followed += 1;
                    followed = self.check;
                    follows_now = true;
                    (Some(RouteStep::Walk(x, y, None)), Read::Held)
                })
            } else {
                None
            };
            if let Some((step, read)) = again {
                if step.is_none() {
                    self.nav.said = g.lacks.as_ref().map(|l| format!("no route: lacks {l}"));
                }
                if followed {
                    self.checked(kept.expect("a goal kept"), tile);
                }
                self.route_read(read, tile, follows_now);
                return self.handed(cx, step);
            }
        }
        let mut g = match kept {
            Some(i) => routes.goals.remove(i),
            None => {
                if routes.goals.len() >= ROUTES_KEPT as usize {
                    let old = routes.goals.remove(0);
                    routes.dropped += old.nav.plans();
                }
                let mut nav = self.walker.walk.navigator();
                nav.take_crossings(self.realm.place.rules.tick_ms.max(1));
                // A set of banks: the one the bot's own trip reaches cheapest.
                if banks_of_goal(tile).is_some() {
                    nav.cheapest_goal();
                }
                Goal { tile, nav, key, none: None, lacks: None, memo: None, stuck: Vec::new(), held: None }
            }
        };
        if g.key != key {
            g.stuck.clear();
            g.key = key;
        }
        // What the tick has left, the call's own cost with it: a new plan's price is all the call that buys it costs
        // (the lab's route.ts), no step's charge on top.
        let paid = (CALL_NODE + host_cost(Name::Route)) as u64;
        if self.walker.left.is_some() {
            self.walker.left = Some(cx.left() as u64 + paid);
        }
        let one_bought = self.nav.bought_at == Some(tick);
        mark!(0);
        let (mut step, bought, work) = self.step_toward(&mut g, tile, one_bought);
        // The navigator's own time, taken out of step_toward's.
        #[cfg(feature = "measure")]
        {
            clock.mark(1);
            let n = self.walking.nav_cycles;
            clock.add(2, n);
            clock.add(1, 0u32.wrapping_sub(n));
        }
        if bought > 0 {
            self.nav.bought_at = Some(tick);
        }
        g.none = if step.is_none() { Some(at) } else { None };
        if step.is_none() && banks_of_goal(tile).is_none() && self.nav.missed.len() < ROUTES_KEPT as usize {
            self.nav.missed.push(Missed { from: at, to: tile, key });
        }
        g.lacks = if step.is_none() { g.nav.lacking().map(|t| self.lack_of(t)) } else { None };
        self.nav.said = g.lacks.as_ref().map(|l| format!("no route: lacks {l}"));
        if let Some(why) = self.client.unheld.take() {
            cx.fault(&why);
        }
        g.held = self.stretch(&g, step);
        if let (Some(h), Some(RouteStep::Walk(x, y, _))) = (&g.held, &mut step) {
            // Answered as a walk of the whole stretch, which the walk sent is cut from where the bot stands on it.
            self.route_tiles.clear();
            self.route_tiles.extend_from_slice(&h.tiles);
            (*x, *y) = (h.tiles[h.tiles.len() - 2] as u16, h.tiles[h.tiles.len() - 1] as u16);
        }
        let held = g.held.is_some();
        if let Some(c) = cause {
            // A stretch held and not followed: why, and whether its navigator's step then was other than a walk on
            // along a stretch (a door's click, a wait, an attack, a step back).
            self.walking.held_up[c as usize] += 1;
            self.walking.acted[c as usize] += !held as u64;
        }
        g.memo = Some((tick, step));
        self.nav.goals.push(g);
        mark!(3);
        if bought > 0 {
            // A new plan's price is all the call costs, its node and cost with it, whatever it searched first.
            self.walker.aside += (ROUTE_PLAN as u64).saturating_sub(paid) as u32;
            if self.walking.record {
                self.walking.route_calls.push(ROUTE_PLAN);
                self.walking.plan_calls.push(ROUTE_PLAN);
            }
        } else {
            let units = route_step_units(work);
            cx.charge(units);
            if self.walking.record {
                self.walking.route_calls.push(paid as u32 + units);
            }
            self.walking.route_work_most = self.walking.route_work_most.max(work);
        }
        // The versions are of the answer given: the stretch as this step left it.
        self.versions[part::NO_ROUTE as usize] = None;
        self.route_read(
            if step.is_none() {
                Read::NoRoute
            } else if held {
                Read::Held
            } else {
                Read::Now
            },
            tile,
            false,
        );
        let v = self.handed(cx, step);
        mark!(4);
        #[cfg(feature = "measure")]
        if bought == 0 {
            clock.end();
        }
        v
    }

    /// What a no route lacks, where a gate decided it: of the way `t` it needs, the gate the cut assumed open or its
    /// own, what the account fails of it read out by the game's names (needs.rs, the lab's walker.ts `lacking`); the
    /// way's name where that reads a fact past the file's.
    fn lack_of(&self, t: u32) -> String {
        let world = &self.realm.map;
        let Some(way) = world.transports.get(t as usize) else { return format!("transport {t}") };
        let assumed = self.realm.walk.assumed(t);
        let gate = assumed.as_deref().unwrap_or(&way.gate[..]);
        let mut truth = Vec::new();
        crate::account::truth(world, &self.realm.defs, &self.seat.account(), &mut truth);
        let seat = &*self.seat;
        let quest = |q: u16| seat.quest_name(q);
        let names = crate::needs::Names { facts: &world.facts, defs: &self.realm.defs, quest: &quest };
        crate::needs::lacked(gate, &truth, &names).unwrap_or_else(|| way.name.clone())
    }

    /// The input a route's answer toward `tile` was read from; `follows`, where the bot is known to follow its
    /// stretch.
    fn route_read(&mut self, read: Read, tile: (u16, u16), follows: bool) {
        match read {
            Read::Now => self.note(bit(part::NOW)),
            Read::NoRoute => self.note(bit(part::NO_ROUTE)),
            Read::Held => {
                let key = part::ROUTE_GOAL | (tile.0 as u64) << 16 | tile.1 as u64;
                let version = self.route_version(tile, follows);
                self.reads.pending.push((key, version));
            }
        }
    }

    /// What `tile`'s stretch is, while it was answered this tick or the bot follows it, so that `route` answers it
    /// again; else the tick, each tick's answer its own (route.ts `stretchKey`).
    fn route_version(&self, tile: (u16, u16), follows_known: bool) -> u64 {
        let mut s = Sum::new();
        self.route_terms(tile, follows_known, &mut s);
        s.0
    }

    fn route_terms<T: Terms>(&self, tile: (u16, u16), follows_known: bool, s: &mut T) {
        match self.nav.goals.iter().find(|g| g.tile == tile).and_then(|g| g.held.as_ref().map(|h| (g, h))) {
            Some((g, h))
                if g.key == self.walker.key
                    && (h.tick == self.tick
                        || follows_known
                        || follows(h, self.client, self.seat.stepped_at(), self.view, self.tick, &self.walker)) =>
            {
                s.add((g.tile.0 as u64) << 16 | g.tile.1 as u64);
                s.add(g.key);
                s.add(h.serial as u64);
                s.add(u64::MAX);
                s.named(|| elem("stretch", format!("#{} followed", h.serial)));
            }
            _ => {
                s.add(self.tick as u64);
                s.named(|| elem("tick", self.tick));
            }
        }
    }

    /// The navigator of the goal kept at `i` stepped all the same on a tick its stretch is followed (`check`): its
    /// step must be a walk along the stretch it holds and no more, as the step followed was. Counted apart where that
    /// walk's tiles are others than the walk in flight's from the bot's next tile on: the navigator reads its
    /// stretch again as it passes its route's points, which only its own step knows.
    fn checked(&mut self, i: usize, tile: (u16, u16)) {
        // A copy of the goal, its navigator with it, steps: the goal kept is as the run left it, the check observing.
        let mut g = self.nav.goals[i].clone();
        // The step's marks on the run are put back: its answer, its counts and its cost are the check's alone.
        let answered = std::mem::take(self.route_tiles);
        let counts = std::mem::take(self.walking);
        let w = &self.walker;
        let before = (self.client.last_walk, self.client.unheld.take(), w.left, *w.spent, *w.called);
        let (step, _, _) = self.step_toward(&mut g, tile, false);
        let now = self.stretch(&g, step);
        (self.client.last_walk, self.client.unheld, self.walker.left, *self.walker.spent, *self.walker.called) = before;
        *self.walking = counts;
        let held = g.held.as_ref().expect("a stretch followed");
        let pos = (self.view.x as i32, self.view.y as i32);
        match now {
            None => {
                self.walking.follow_wrong += 1;
                if self.walking.follow_wrong_at.is_none() {
                    self.walking.follow_wrong_at =
                        Some(format!("tick {} at {pos:?}: {:?}", self.tick, self.walker.commands.outs));
                }
            }
            Some(now) => {
                let at = |t: &[i32]| {
                    t.as_chunks::<2>().0.iter().position(|xy| (xy[0], xy[1]) == pos).expect("on its stretch")
                };
                let end = self.client.flight_from + self.client.flight.len() / 2;
                let (a, b) = (at(&held.tiles), at(&now.tiles));
                let same = (a + 1..end).all(|k| {
                    now.tiles.get(2 * (b + k - a)..2 * (b + k - a) + 2) == Some(&held.tiles[2 * k..2 * k + 2])
                });
                self.walking.follow_checked += 1;
                self.walking.follow_revised += !same as u64;
            }
        }
        *self.route_tiles = answered;
    }

    /// The stretch `g`'s walk holds, where `step`, its navigator's, is a walk along it from the bot's place on it and
    /// no more (the lab's route.ts `stretch`); `route_tiles` holds the step's walk.
    fn stretch(&self, g: &Goal, step: Option<RouteStep>) -> Option<Held> {
        let Some(RouteStep::Walk(_, _, None)) = step else { return None };
        let world = &self.realm.map;
        let (path, at, serial) = g.nav.held_stretch();
        let ahead = path.get(at + 1..at + 1 + self.route_tiles.len() / 2)?;
        let same = ahead.iter().zip(self.route_tiles.as_chunks::<2>().0).all(|(&t, xy)| {
            let (x, y) = world.xy(t);
            (x as i32, y as i32) == (xy[0], xy[1])
        });
        if ahead.is_empty() || !same {
            return None;
        }
        let tiles = path
            .iter()
            .flat_map(|&t| {
                let (x, y) = world.xy(t);
                [x as i32, y as i32]
            })
            .collect();
        Some(Held { serial, at, tiles, tick: self.tick })
    }

    /// The answer under way reads from `parts`, a bit each.
    fn note(&mut self, parts: u32) {
        for p in 0..part::COUNT as u32 {
            if parts & bit(p) != 0 {
                let version = self.part_version(p);
                self.reads.pending.push((p as u64, version));
            }
        }
    }

    /// A part's version: summed once a tick, as the client holds it when first asked.
    fn part_version(&mut self, p: u32) -> u64 {
        if let Some(v) = self.versions[p as usize] {
            return v;
        }
        let v = self.sum(p);
        self.versions[p as usize] = Some(v);
        v
    }

    fn sum(&self, p: u32) -> u64 {
        let mut s = Sum::new();
        self.terms(p, &mut s);
        s.0
    }

    /// Part `p`'s terms, each part of what they are of named for the lab.
    fn terms<T: Terms>(&self, p: u32, s: &mut T) {
        let (v, b, defs) = (self.view, &*self.seat, &self.realm.defs);
        let item = |id: u16, amount: u32| match amount {
            1 => def_name(defs, ITEM, id).to_owned(),
            n => format!("{} ×{n}", def_name(defs, ITEM, id)),
        };
        let index = |i: u16| if i == NONE16 { "none".to_owned() } else { format!("#{i}") };
        match p {
            part::NOW => {
                s.add(self.tick as u64);
                s.named(|| elem("tick", self.tick));
            }
            part::TILE => {
                s.add((v.x as u64) << 16 | v.y as u64);
                s.named(|| elem("tile", at(v.x, v.y)));
            }
            part::ME => {
                s.add(v.flags as u64);
                s.named(|| elem("flags", v.flags));
                s.add(v.opponent as u64);
                s.named(|| elem("opponent", index(v.opponent)));
                for (i, &(cur, base)) in v.skills.iter().enumerate() {
                    s.add((cur as u64) << 8 | base as u64);
                    s.named(|| elem(SKILLS[i], format!("{cur}/{base}")));
                }
                s.add(b.fatigue() as u64);
                s.named(|| elem("fatigue", b.fatigue()));
                s.add(b.sleeping() as u64);
                s.named(|| elem("sleeping", b.sleeping()));
                let rounds = b.combat_rounds();
                s.add(rounds.map_or(0, |r| r as u64 + 1));
                s.named(|| elem("combat rounds", rounds.map_or("none".to_owned(), |r| r.to_string())));
                s.add(b.deaths() as u64);
                s.named(|| elem("deaths", b.deaths()));
                let level = b.combat_level();
                s.add(level.map_or(0, |c| c as u64 + 1));
                s.named(|| elem("combat level", level.map_or("none".to_owned(), |c| c.to_string())));
                let fought = b.player_opponent();
                s.add(fought.map_or(0, |i| i as u64 + 1));
                s.named(|| elem("player opponent", fought.map_or("none".to_owned(), |i| format!("#{i}"))));
                s.add(b.combat_style() as u64);
                s.named(|| elem("combat style", b.combat_style()));
                for i in 0..defs.prayers.len() {
                    s.add(b.prayer(i) as u64);
                    s.named(|| elem(defs.name(PRAYER, i as i32), if b.prayer(i) { "on" } else { "off" }));
                }
            }
            part::WALK => {
                s.add(b.walking() as u64);
                s.named(|| elem("walking", b.walking()));
                s.add(b.moved_at() as u64);
                s.named(|| elem("moved at", b.moved_at()));
            }
            part::HEARD => {
                for (_, l) in v.lines() {
                    s.text(l);
                    s.named(|| elem("", l));
                }
                for (t, l) in b.heard() {
                    s.add(t as u64);
                    s.text(l);
                    s.named(|| elem(l, t));
                }
                for l in &b.trading().private_now {
                    s.add(l.serial as u64);
                    s.text(&l.name);
                    s.text(&l.text);
                    s.named(|| elem(format!("{}: {}", l.name, l.text), l.serial));
                }
            }
            part::ITEMS => {
                for (n, i) in v.inventory.iter().enumerate() {
                    s.add((i.id as u64) << 40 | (i.amount as u64) << 8 | i.bits as u64);
                    s.named(|| {
                        let worn = if i.bits & bot_view::ITEM_WORN != 0 { " worn" } else { "" };
                        let noted = if i.bits & bot_view::ITEM_NOTED != 0 { " noted" } else { "" };
                        elem(format!("slot {n}"), format!("{}{worn}{noted}", item(i.id, i.amount)))
                    });
                }
                s.add(u64::MAX);
                for w in &v.worn {
                    s.add((w.slot as u64) << 48 | (w.id as u64) << 32 | w.amount as u64);
                    s.named(|| elem(format!("worn {}", w.slot), item(w.id, w.amount)));
                }
            }
            part::NPCS => {
                for m in &v.npcs {
                    s.add((m.index as u64) << 48 | (m.id as u64) << 32 | (m.x as u64) << 16 | m.y as u64);
                    s.add(m.bits as u64);
                    let hits = b.npc_hits(m.index);
                    s.add(hits.map_or(0, |(h, max)| 1 << 16 | (h as u64) << 8 | max as u64));
                    s.named(|| {
                        let mut value = at(m.x, m.y);
                        mob_bits(&mut value, m.bits);
                        if let Some((h, max)) = hits {
                            let _ = write!(value, " {h}/{max}");
                        }
                        elem(npc_name(defs, m.id, m.index), value)
                    });
                }
            }
            part::PLAYERS => {
                for m in &v.players {
                    s.add((m.index as u64) << 48 | (m.id as u64) << 32 | (m.x as u64) << 16 | m.y as u64);
                    s.add(m.bits as u64);
                    let look = b.player_look(m.index);
                    if let Some((name, combat)) = look {
                        s.text(name);
                        s.add(combat as u64);
                    }
                    s.named(|| {
                        let mut value = at(m.x, m.y);
                        mob_bits(&mut value, m.bits);
                        let name = match look {
                            Some((name, combat)) => {
                                let _ = write!(value, " level {combat}");
                                name.to_owned()
                            }
                            None => format!("player #{}", m.index),
                        };
                        elem(name, value)
                    });
                }
            }
            part::KNOWN => {
                for m in &v.players {
                    let hits = b.player_hits(m.index);
                    let hash = b.player_known(m.index).map(|k| k.0);
                    let (mate, friend, mine) =
                        (b.party_mate(m.index), hash.is_some_and(|h| b.friend(h)), hash.is_some_and(|h| b.mine(h)));
                    s.add((m.index as u64) << 32 | hits.map_or(0, |(h, max)| 1 << 16 | (h as u64) << 8 | max as u64));
                    s.add((mate as u64) << 2 | (friend as u64) << 1 | mine as u64);
                    s.named(|| {
                        let mut value = String::new();
                        if let Some((h, max)) = hits {
                            let _ = write!(value, "{h}/{max}");
                        }
                        for (on, what) in [(mate, " party"), (friend, " friend"), (mine, " mine")] {
                            if on {
                                value.push_str(what);
                            }
                        }
                        let name =
                            b.player_look(m.index).map_or_else(|| format!("player #{}", m.index), |l| l.0.to_owned());
                        elem(name, value.trim_start().to_owned())
                    });
                }
            }
            part::THINGS => {
                for t in &v.scenery {
                    s.add((t.id as u64) << 40 | (t.x as u64) << 24 | (t.y as u64) << 8 | t.dir as u64);
                    s.named(|| elem(format!("{} {}", def_name(defs, SCENERY, t.id), at(t.x, t.y)), ""));
                }
                for t in &v.boundaries {
                    s.add((t.id as u64) << 40 | (t.x as u64) << 24 | (t.y as u64) << 8 | t.dir as u64);
                    s.named(|| elem(format!("{} {} {}", def_name(defs, WALL, t.id), at(t.x, t.y), t.dir), ""));
                }
                s.add(v.scenery.len() as u64);
            }
            part::GROUND => {
                for g in &v.ground {
                    s.add(ground_key(g.x, g.y, g.id));
                    s.named(|| elem(format!("{} {}", def_name(defs, ITEM, g.id), at(g.x, g.y)), ""));
                }
            }
            part::UI => {
                for o in v.menu() {
                    s.text(o);
                    s.named(|| elem("", format!("option {o}")));
                }
                s.add((v.menu_npc as u64) << 16 | (v.menu_ordinal as u64) << 8 | v.bank_seen as u64);
                s.named(|| elem("menu of", index(v.menu_npc)));
                s.named(|| elem("menu", v.menu_ordinal));
                s.named(|| elem("bank seen", v.bank_seen));
                s.add(v.talking as u64);
                s.named(|| elem("talking", index(v.talking)));
                for &(id, n) in &v.bank {
                    s.add((id as u64) << 32 | n as u64);
                    s.named(|| elem(format!("bank {}", def_name(defs, ITEM, id)), n));
                }
                let open = b.open();
                s.add(match open {
                    Open::Nothing => 0,
                    Open::BankMenu => 1,
                    Open::Bank => 2,
                    Open::ShopMenu(n) => 3 | (n as u64) << 8,
                    Open::Shop(n) => 4 | (n as u64) << 8,
                });
                s.named(|| {
                    let open = match open {
                        Open::Nothing => "nothing".to_owned(),
                        Open::BankMenu => "bank menu".to_owned(),
                        Open::Bank => "bank".to_owned(),
                        Open::ShopMenu(n) => format!("shop menu #{n}"),
                        Open::Shop(n) => format!("shop #{n}"),
                    };
                    elem("open", open)
                });
                for &(npc, id, price) in b.shops_seen() {
                    s.add((npc as u64) << 48 | (id as u64) << 32 | price as u64);
                    s.named(|| elem(format!("shop #{npc} {}", def_name(defs, ITEM, id)), price));
                }
                // The open shop's stock and prices, which a restock or another buyer moves.
                for &(id, stock, price) in b.shop_offers() {
                    s.add((id as u64) << 48 | (stock as u64) << 24 | price as u64);
                    s.named(|| elem(format!("offer {}", def_name(defs, ITEM, id)), format!("{stock} at {price}")));
                }
            }
            part::TRADE => {
                let t = b.trading();
                for r in &t.requests {
                    s.add((r.serial as u64) << 32 | r.tick as u64);
                    s.text(&r.name);
                    s.named(|| elem(format!("request {}", r.name), r.tick));
                }
                s.add(t.serial as u64);
                s.named(|| elem("window", t.serial));
                if let Some(w) = &t.window {
                    s.add(1 << 32 | (w.accepted as u64) << 17 | (w.they_accepted as u64) << 16 | w.with as u64);
                    s.text(w.confirm.as_deref().unwrap_or("\n"));
                    s.named(|| elem("with", format!("#{}", w.with)));
                    s.named(|| elem("accepted", w.accepted));
                    s.named(|| elem("they accepted", w.they_accepted));
                    s.named(|| elem("confirm", w.confirm.is_some()));
                    for (side, list) in [("theirs", &w.theirs), ("ours", &w.ours), ("offer", &w.offer)] {
                        for (n, o) in list.iter().enumerate() {
                            s.add((o.item as u64) << 40 | (o.amount as u64) << 8 | o.noted as u64);
                            s.named(|| {
                                let noted = if o.noted { " noted" } else { "" };
                                elem(format!("{side} {n}"), format!("{}{noted}", item(o.item, o.amount)))
                            });
                        }
                        s.add(u64::MAX);
                    }
                }
            }
            // What a tile's "no route" stands on: the profile's key and the bot's tile.
            part::NO_ROUTE => {
                s.add(self.walker.key);
                s.named(|| elem("profile", format!("{:x}", self.walker.key)));
                s.add((v.x as u64) << 16 | v.y as u64);
                s.named(|| elem("tile", at(v.x, v.y)));
            }
            _ => unreachable!("part {p}"),
        }
    }

    /// A test of the bot's number facts that came to `holds`, an input of its own by its serial.
    fn compared(&mut self, c: Compared, holds: bool) {
        let at = match self.reads.compares.iter().find(|x| x.1 == c) {
            Some(x) => x.0,
            None => {
                let s = self.reads.serial();
                self.reads.compares.push((s, c));
                s
            }
        };
        self.reads.pending.push((part::COMPARED | at as u64, holds as u64));
    }

    /// A number fact of the bot's that a comparison is an input of its own for, as the client holds it; None for
    /// any other fact.
    fn own_number(&self, name: Name, skill: Option<usize>) -> Option<f64> {
        let v = self.view;
        Some(match name {
            Name::X => v.x as f64,
            Name::Y => v.y as f64,
            Name::Now => self.tick as f64,
            Name::MovedAt => self.seat.moved_at() as f64,
            Name::FreeSlots => (INV - v.inventory.len()) as f64,
            Name::Level | Name::MaxLevel => match skill {
                Some(i) => {
                    let (cur, base) = v.skills[i];
                    if name == Name::Level { cur as f64 } else { base as f64 }
                }
                None => f64::NAN,
            },
            Name::Xp => skill.map_or(f64::NAN, |i| self.sheet_value(part::SHEET_XP << 16 | i as u64)),
            Name::QuestPoints => self.sheet_value(part::SHEET_QUEST_POINTS << 16),
            Name::Kills => self.sheet_value(part::SHEET_KILLS << 16),
            Name::Fatigue if self.realm.place.rules.fatigue => (self.seat.fatigue() * 100 / FATIGUE_MAX) as f64,
            Name::Fatigue => f64::NAN,
            _ => return None,
        })
    }

    /// The parts a fact of the bot's is read from; `bot.route` notes its own (`route`).
    fn bot_parts(name: Name) -> u32 {
        use part::*;
        match name {
            Name::Realm
            | Name::TickMs
            | Name::IdleTimeOut
            | Name::IdleInFights
            | Name::Batching
            | Name::Blocked
            | Name::Route => 0,
            Name::Now => bit(NOW),
            Name::X | Name::Y | Name::Reachable => bit(TILE),
            Name::FreeTileBeside => bit(TILE) | bit(NPCS),
            Name::Level
            | Name::MaxLevel
            | Name::CombatLevel
            | Name::Fatigue
            | Name::Sleeping
            | Name::InCombat
            | Name::Opponent
            | Name::PlayerOpponent
            | Name::CombatRounds
            | Name::Deaths
            | Name::CombatStyle
            | Name::Prayer
            | Name::BankOpen => bit(ME),
            Name::Walking | Name::MovedAt => bit(WALK),
            Name::Messages | Name::HeardAt | Name::PrivateMessages => bit(HEARD),
            Name::TradeRequests | Name::TradeWindow => bit(TRADE),
            // Its answer is an input of its own (`Host::idle_warned`).
            Name::IdleLogoutAt => 0,
            // Each answer is an input of its own (`Host::sheet_version`).
            Name::Xp | Name::QuestStage | Name::QuestPoints | Name::EquipmentStat | Name::Kills => 0,
            Name::Inventory | Name::FreeSlots | Name::Item | Name::Count | Name::Wearing | Name::Worn => bit(ITEMS),
            // Its answer is an input of its own (`Host::seen_version`).
            Name::SeenBy => 0,
            // Read from the question's answer (`Host::nearest`).
            Name::NearestScenery
            | Name::NearestWall
            | Name::NearestNpc
            | Name::NearestPlayer
            | Name::NearestGroundItem => 0,
            Name::Scenery | Name::Walls => bit(THINGS) | bit(TILE),
            // Its answer is an input of its own (`Host::at_version`).
            Name::SceneryAt | Name::WallsAt => 0,
            Name::Npcs | Name::NpcsAt | Name::Npc => bit(NPCS) | bit(TILE),
            Name::PlayersAt | Name::Player => bit(PLAYERS) | bit(TILE),
            Name::GroundItemsAt => bit(GROUND) | bit(TILE),
            // Noted by `listed`: of filters, by the parts they read (`Host::players_filtered`).
            Name::Players => 0,
            Name::GroundItems => bit(GROUND) | bit(TILE),
            Name::Menu | Name::Banked | Name::ShopOpen | Name::ShopStock | Name::ShopPrice => bit(UI),
            // Whatever else the ruler answers is read as every tick's own.
            _ => bit(NOW),
        }
    }

    /// The parts a handle's kind is read from, with the bot's tile for its distance.
    fn kind_parts(kind: u8, name: Name) -> u32 {
        let of = match kind {
            SLOT | WORN => bit(part::ITEMS),
            // What stands in its place is an input of its own (`Host::thing_version`).
            K_SCENERY | K_WALL => 0,
            // An NPC's price is one seen in its shop.
            K_NPC if name == Name::ShopPrice => bit(part::NPCS) | bit(part::UI),
            K_NPC => bit(part::NPCS),
            PLAYER => bit(part::PLAYERS),
            GROUND => bit(part::GROUND) | bit(part::TILE),
            // The offer screen names the other player as the bot sees it.
            TRADE if name == Name::Name => bit(part::TRADE) | bit(part::PLAYERS),
            TRADE_REQUEST | TRADE | TRADE_ITEM => bit(part::TRADE),
            PRIVATE_MESSAGE => bit(part::HEARD),
            // A route's step is `bot.route`'s answer, and a tile is itself.
            _ => 0,
        };
        of | if name == Name::Distance { bit(part::TILE) } else { 0 }
    }

    /// The parts a command is made from: its target's kind, the menu it answers, the sleep it wakes from.
    fn command_parts(cx: &Cx<Packet>, cmd: Command, a: &[V]) -> u32 {
        let of = |v: Option<&V>| match v {
            Some(Value::Handle { kind, .. }) => Self::kind_parts(*kind, Name::X),
            _ => 0,
        };
        match cmd {
            // A walk by waypoints goes to the last of them.
            Command::Walk if a.len() == 1 => {
                let n = cx.len(&a[0]).unwrap_or(0);
                if n == 0 { 0 } else { of(Some(&cx.item(&a[0], n - 1))) }
            }
            Command::Answer => bit(part::UI),
            // The pack, the worn, the bank and its menu, and whether it is open; where it walks, the route's own.
            Command::EnsureLoadout | Command::OpenBank => bit(part::ITEMS) | bit(part::UI) | bit(part::ME),
            // Whether the shop or a menu is open; the keeper is `nearestNpc`'s answer, and where it walks the route's.
            Command::OpenShop => bit(part::UI),
            Command::WalkTo => 0,
            // Refused while the bank is closed, or the item is not banked, or not carried.
            Command::Withdraw | Command::Deposit | Command::DepositWorn | Command::EquipFromBank => {
                bit(part::UI) | bit(part::ITEMS) | of(a.first())
            }
            Command::AnswerSleep => bit(part::ME),
            // Refused while no shop is open, or for what it lacks; cut to the stock, the coins and the pack.
            Command::Buy | Command::Sell => bit(part::UI) | bit(part::ITEMS),
            Command::Offer | Command::AcceptTrade | Command::DeclineTrade => bit(part::TRADE),
            Command::PrivateMessage => 0,
            // A `bot.packet` call reads nothing of the world but the item an equipment tab's handle names.
            c if c.is_packet() => {
                a.iter().filter(|v| matches!(v, Value::Handle { kind: WORN, .. })).fold(0, |n, v| n | of(Some(v)))
            }
            _ => of(a.first()),
        }
    }

    /// A route's step as its handle; undefined for none.
    fn handed(&mut self, cx: &mut Cx<Packet>, step: Option<RouteStep>) -> V {
        match step {
            Some(s) => {
                self.routes.push(s);
                cx.handle(ROUTE, (self.routes.len() - 1) as u64)
            }
            None => Value::Undef,
        }
    }

    /// The step `g`'s navigator sends toward `tile` this tick, none for no route; and what a new plan for it cost.
    fn step_toward(&mut self, g: &mut Goal, (x, y): (u16, u16), one_bought: bool) -> (Option<RouteStep>, u64, u64) {
        let world = &self.realm.map;
        if let Some(set) = banks_of_goal((x, y)) {
            self.goals.clear();
            for (b, &(bx, by)) in world.banks.iter().enumerate() {
                if set >> b & 1 != 0 {
                    self.goals.push(world.tile(bx, by));
                }
            }
        } else if self.standable(x as f64, y as f64) {
            self.goals.clear();
            self.goals.push(world.tile(x as u32, y as u32));
        } else {
            reach_tiles(world, self.goals, x, y, 1, 1, true);
        }
        let nav = &mut g.nav;
        let w = &mut self.walker;
        let before = nav.plans();
        w.allow(nav, one_bought);
        let cpu0 = if plan_cpu() { thread_cpu_ns() } else { 0 };
        let t = now_ns();
        let out = &mut *w.commands;
        let work0 = w.walk.work(w.scratch);
        #[cfg(feature = "measure")]
        let n0 = walk::prof::now();
        #[cfg(feature = "measure")]
        walk::prof::begin(4);
        w.walk.step(nav, w.scratch, w.profile, w.key, self.view, self.goals, out);
        #[cfg(feature = "measure")]
        {
            walk::prof::finish();
            self.walking.nav_cycles = (walk::prof::now() - n0).min(u32::MAX as u64) as u32;
        }
        let work = w.walk.work(w.scratch) - work0;
        charge(&mut w.left, w.spent, w.walk, nav, w.scratch, now_ns() - t);
        // What the call bought: its new plans' flat prices, all a hosted world's navigator spends.
        let bought = nav.priced();
        *w.called = true;
        let walking = &mut *self.walking;
        // A door's click, or a crossing's first-command click riding the walk before it, as a door's is sent. A
        // crossing's other act goes behind no walk: the bot's action walks to its NPC or its scenery itself (the lab's
        // route.ts `stepsOf`).
        let clicks = |a: &Act| matches!(a, Act::Wall { second: false, .. } | Act::Scenery { second: false, .. });
        let door = out.outs.iter().find_map(|o| match o {
            Out::Click(Click::Wall { x, y, dir }) => Some(Door { kind: K_WALL, x: *x, y: *y, dir: *dir }),
            Out::Click(Click::Scenery { x, y }) => Some(Door { kind: K_SCENERY, x: *x, y: *y, dir: 0 }),
            Out::Cross(act) if clicks(act) => match crossing_step(&mut *self.seat, nav, *act) {
                Some(RouteStep::Interact { kind, x, y, dir, .. }) => Some(Door { kind, x, y, dir }),
                _ => None,
            },
            _ => None,
        });
        let first = match (out.outs.first().copied(), out.outs.get(1).copied()) {
            (Some(Out::Walk), Some(Out::Cross(act))) if !clicks(&act) => Some(Out::Cross(act)),
            (first, _) => first,
        };
        let step = match first {
            Some(Out::Walk) => {
                self.route_tiles.clear();
                self.route_tiles.extend(out.tiles.iter().flat_map(|&t| {
                    let (x, y) = world.xy(t);
                    [x as i32, y as i32]
                }));
                match out.tiles.last() {
                    Some(&t) => {
                        walking.walks += 1;
                        walking.doors += door.is_some() as u64;
                        let (x, y) = world.xy(t);
                        self.client.last_walk = Some((x as u16, y as u16));
                        Some(RouteStep::Walk(x as u16, y as u16, door))
                    }
                    None => {
                        walking.waits += 1;
                        Some(RouteStep::Wait)
                    }
                }
            }
            Some(Out::Click(_)) => {
                let Door { kind, x, y, dir } = door.expect("a click");
                walking.doors += 1;
                Some(RouteStep::Interact { kind, x, y, dir, command: 1 })
            }
            // A transport the walker's step does not take (a bespoke one's hand-written script, `Out::Take`): no host
            // takes it yet, and the bot's script stops (`Body::untaken`), as the lab's does.
            Some(Out::Take { transport, .. }) => {
                self.client.untaken = Some(transport);
                Some(RouteStep::Wait)
            }
            Some(Out::Bank { .. }) => {
                walking.banks += 1;
                nav.banked();
                Some(RouteStep::Wait)
            }
            Some(Out::NpcBlocking { npc, id }) => {
                walking.blocked += 1;
                Some(RouteStep::NpcBlocking { npc, id })
            }
            Some(Out::Wait | Out::Arrived) => {
                walking.waits += 1;
                Some(RouteStep::Wait)
            }
            Some(Out::NoRoute) => {
                walking.no_route += 1;
                if let Some(t) = nav.lacking() {
                    *walking.lacking.entry(t).or_default() += 1;
                }
                None
            }
            Some(Out::Fire) | None => unreachable!("a step to a tile sends no action and always a command"),
            // The crossing's act, its ride told the seat (`Seat::ride`).
            Some(Out::Cross(act)) => {
                walking.takes += 1;
                *walking.took.entry(nav.crossing().map_or(u32::MAX, |c| c.0)).or_default() += 1;
                if !clicks(&act) {
                    walking.acts += 1;
                }
                match crossing_step(&mut *self.seat, nav, act) {
                    Some(step) => Some(step),
                    None => {
                        self.client.unheld = Some(unheld(act));
                        Some(RouteStep::Wait)
                    }
                }
            }
            // The walker tries on; counted once a walk.
            Some(Out::Stuck { transport, why, note }) => {
                if !g.stuck.contains(&transport) {
                    g.stuck.push(transport);
                    walking.stuck += 1;
                    let how = match note {
                        crate::walker::cross::Note::None => format!("{why:?}"),
                        n => format!("{why:?}: {}", n.text()),
                    };
                    *walking.stuck_by.entry((transport, how)).or_default() += 1;
                }
                walking.waits += 1;
                Some(RouteStep::Wait)
            }
        };
        let took = now_ns() - t;
        let cpu = if plan_cpu() { thread_cpu_ns() - cpu0 } else { took };
        walking.calls += 1;
        walking.nav_ns += took;
        if self.clock.sample {
            self.clock.nav_ns += took;
        }
        if nav.plans() > before {
            walking.plans += (nav.plans() - before) as u64;
            walking.plan_ns += took;
            if walking.record {
                walking.plan_times.push(took.min(u32::MAX as u64) as u32);
                walking.plan_trips.push(PlanTrip {
                    ns: took.min(u32::MAX as u64) as u32,
                    cpu_ns: cpu.min(u32::MAX as u64) as u32,
                    work: work.min(u32::MAX as u64) as u32,
                    plan_work: nav.plan_work().min(u32::MAX as u64) as u32,
                    from: (self.view.x, self.view.y),
                    to: (x, y),
                    key: w.made,
                    goals: self.goals.clone(),
                });
            }
        } else if walking.record {
            walking.step_times.push((took.min(u32::MAX as u64) as u32, work.min(u32::MAX as u64) as u32));
        }
        (step, bought, work)
    }

    /// Command `command` (from 1) of the boundary (x, y, dir), the scenery (x, y) or the NPC (its index in x) as its
    /// def has it; empty for none.
    fn command_text(&self, kind: u8, x: u16, y: u16, dir: u8, command: u8) -> String {
        let def = match kind {
            K_WALL => self.tables.wall_at(self.realm, x, y, dir).map(|t| (WALL, t.id)),
            K_NPC => self.realm.place.spawns.get(x as usize).map(|s| (NPC, s.0)),
            _ => self.tables.scenery_at(self.realm, x, y).map(|t| (SCENERY, t.id)),
        };
        def.and_then(|(k, id)| self.realm.defs.commands(k, id as i32).get(command as usize - 1).cloned())
            .unwrap_or_default()
    }

    fn route_fact(&mut self, cx: &mut Cx<Packet>, id: u64, name: Name) -> V {
        let Some(&step) = self.routes.get(id as usize) else {
            return Value::Undef;
        };
        let thing = |cx: &mut Cx<Packet>, on: Door| {
            let id = match on.kind {
                K_WALL => wall_key(on.x, on.y, on.dir),
                K_NPC => on.x as u64,
                _ => scenery_key(on.x, on.y),
            };
            cx.handle(on.kind, id)
        };
        match (name, step) {
            (Name::Kind, RouteStep::Walk(..)) => const { kind("walk") },
            (Name::Kind, RouteStep::Interact { .. }) => const { kind("interact") },
            (Name::Kind, RouteStep::NpcBlocking { .. }) => const { kind("npcBlocking") },
            (Name::Kind, RouteStep::Wait) => const { kind("wait") },
            (Name::Kind, RouteStep::Talk(_)) => const { kind("talk") },
            (Name::Kind, RouteStep::Use { .. }) => const { kind("use") },
            (Name::Kind, RouteStep::Answer(_)) => const { kind("answer") },
            (Name::Kind, RouteStep::Equip(_)) => const { kind("equip") },
            (Name::Kind, RouteStep::Unequip(_)) => const { kind("unequip") },
            (Name::Kind, RouteStep::Cast { .. }) => const { kind("cast") },
            (Name::Kind, RouteStep::ItemCommand(_)) => const { kind("itemCommand") },
            (Name::Kind, RouteStep::UseOnItem { .. }) => const { kind("useOnItem") },
            (Name::Kind, RouteStep::Buy { .. }) => const { kind("buy") },
            (Name::X, RouteStep::Walk(x, ..)) => Value::Num(x as f64),
            (Name::Y, RouteStep::Walk(_, y, _)) => Value::Num(y as f64),
            (Name::X | Name::Y, _) => Value::Num(f64::NAN),
            // The ruler's walk goes to the route's last tile.
            (Name::Tiles, RouteStep::Walk(x, y, _)) => {
                let start = cx.list_start();
                let tile = cx.handle(TILE, (x as u64) << 16 | y as u64);
                cx.push_item(tile);
                cx.list_from(start)
            }
            (Name::Tiles, _) => {
                let start = cx.list_start();
                cx.list_from(start)
            }
            (Name::Door, RouteStep::Walk(_, _, Some(on)))
            | (Name::On, RouteStep::Use { on, .. } | RouteStep::Cast { on: Some(on), .. }) => thing(cx, on),
            (Name::Target, RouteStep::Interact { kind, x, y, dir, .. }) => thing(cx, Door { kind, x, y, dir }),
            (Name::Item, RouteStep::Use { item, .. } | RouteStep::Unequip(item) | RouteStep::ItemCommand(item)) => {
                cx.handle(item.0, item.1 as u64)
            }
            (Name::Item, RouteStep::Equip(slot)) => cx.handle(SLOT, slot as u64),
            (Name::Item, RouteStep::UseOnItem { item, .. }) | (Name::On, RouteStep::UseOnItem { on: item, .. }) => {
                cx.handle(item.0, item.1 as u64)
            }
            (Name::Item, RouteStep::Buy { item, .. }) => Value::Def { kind: ITEM, id: item as i32 },
            (Name::Amount, RouteStep::Buy { amount, .. }) => Value::Num(amount as f64),
            (Name::Amount, _) => Value::Num(f64::NAN),
            (Name::Npc, RouteStep::Talk(npc)) => cx.handle(K_NPC, npc as u64),
            (Name::Option, RouteStep::Answer(o)) => Value::Num(o as f64),
            (Name::Spell, RouteStep::Cast { spell, .. }) => Value::Def { kind: SPELL, id: spell as i32 },
            (Name::Spell, _) => Value::Def { kind: SPELL, id: -1 },
            (Name::Command, RouteStep::ItemCommand((SLOT, slot))) => {
                let item = self.view.inventory.get(slot as usize).map_or(-1, |i| i.id as i32);
                let c = self.realm.defs.commands(ITEM, item).first().cloned().unwrap_or_default();
                cx.text(&c)
            }
            (Name::Command, RouteStep::Interact { kind, x, y, dir, command }) => {
                let c = self.command_text(kind, x, y, dir, command);
                cx.text(&c)
            }
            (Name::Command, RouteStep::Walk(_, _, Some(Door { kind, x, y, dir }))) => {
                let c = self.command_text(kind, x, y, dir, 1);
                cx.text(&c)
            }
            (Name::Npc, RouteStep::NpcBlocking { npc, .. }) => cx.handle(K_NPC, npc as u64),
            (Name::Def, RouteStep::NpcBlocking { id, .. }) => Value::Def { kind: NPC, id: id as i32 },
            (Name::Def, _) => Value::Def { kind: NPC, id: -1 },
            (Name::Door | Name::Target | Name::Npc | Name::Item | Name::On, _) => Value::Undef,
            (Name::Command, _) => cx.text(""),
            (Name::Option, _) => Value::Num(f64::NAN),
            _ => panic!("the engine does not answer a route's {}", name.as_str()),
        }
    }

    fn of(&mut self, cx: &mut Cx<Packet>, kind: u8, id: u64, name: Name, args: Option<&[V]>) -> V {
        if kind == ROUTE {
            return self.route_fact(cx, id, name);
        }
        let v = self.view;
        if kind == TILE {
            let (x, y) = ((id >> 16) as u16, id as u16);
            return match name {
                Name::X => Value::Num(x as f64),
                Name::Y => Value::Num(y as f64),
                Name::Distance => Value::Num(chebyshev(x, y, v.x, v.y) as f64),
                _ => panic!("the engine does not answer a tile's {}", name.as_str()),
            };
        }
        if matches!(kind, TRADE_REQUEST | TRADE | TRADE_ITEM | PRIVATE_MESSAGE) {
            return self.trade_fact(cx, kind, id, name);
        }
        if kind == SLOT || kind == WORN {
            let slot = if kind == WORN {
                v.worn.iter().find(|w| w.slot as u64 == id).map(|w| (w.id, w.amount, true))
            } else {
                v.inventory.get(id as usize).map(|i| (i.id, i.amount, i.bits & ITEM_WORN != 0))
            };
            return match name {
                Name::Def => Value::Def { kind: ITEM, id: slot.map_or(-1, |s| s.0 as i32) },
                Name::Amount => Value::Num(slot.map_or(0, |s| s.1) as f64),
                Name::Worn => Value::Bool(slot.is_some_and(|s| s.2)),
                _ => panic!("the engine does not answer an inventory item's {}", name.as_str()),
            };
        }
        let at = self.locate(kind, id);
        match name {
            Name::X => return Value::Num(at.map_or(f64::NAN, |a| a.x as f64)),
            Name::Y => return Value::Num(at.map_or(f64::NAN, |a| a.y as f64)),
            Name::Distance => return Value::Num(at.map_or(f64::INFINITY, |a| chebyshev(a.x, a.y, v.x, v.y) as f64)),
            Name::Def => {
                let (k, d) = match (kind, at) {
                    (K_SCENERY, Some(a)) => (SCENERY, a.id as i32),
                    (K_WALL, Some(a)) => (WALL, a.id as i32),
                    (K_NPC, Some(a)) => (NPC, a.id as i32),
                    (GROUND, Some(_)) => (ITEM, (id & 0xffff) as i32),
                    (K_SCENERY, None) => (SCENERY, -1),
                    (K_WALL, None) => (WALL, -1),
                    (K_NPC, None) => (NPC, -1),
                    _ => (ITEM, -1),
                };
                return Value::Def { kind: k, id: d };
            }
            _ => {}
        }
        let Some(at) = at else {
            return match name {
                Name::Name => cx.text(""),
                Name::InCombat | Name::Sees => Value::Bool(false),
                Name::Amount if kind == GROUND => Value::Num(1.0),
                _ => Value::Num(f64::NAN),
            };
        };
        match (kind, name) {
            (K_NPC, Name::InCombat) => Value::Bool(at.fighting),
            (K_NPC, Name::HitsPercent) => {
                let hits = self.seat.npc_hits(at.index).filter(|&(_, max)| max > 0);
                Value::Num(match hits {
                    Some((h, max)) if at.fighting => (100.0 * h as f64 / max as f64 + 0.5).floor(),
                    _ => f64::NAN,
                })
            }
            (K_NPC, Name::Index) => Value::Num(at.index as f64),
            // A sight walk, charged as `bot.seenBy` charges one of a watcher in range.
            (K_NPC, Name::Sees) => {
                let n = at;
                let a = args.unwrap_or(&[]);
                let to = sight::tile(a.first().map_or(f64::NAN, num), a.get(1).map_or(f64::NAN, num));
                if to.is_some() {
                    cx.charge(SIGHT_TEST + SIGHT_WALK);
                }
                Value::Bool(to.is_some_and(|to| sight::can_be_seen(self.sight_blocked(), (n.x as i32, n.y as i32), to)))
            }
            (K_NPC, Name::ShopPrice) => {
                self.ids_of(cx, args.and_then(|a| a.first()), ITEM);
                let npc = at.id;
                let item = self.ids.first().copied();
                let seen = item.and_then(|i| {
                    self.seat.shops_seen().iter().find(|&&(n, it, _)| n == npc && it as i32 == i).map(|s| s.2)
                });
                Value::Num(seen.map_or(f64::NAN, |p| p as f64))
            }
            (PLAYER, Name::Name) => {
                let name = self.seat.player_look(at.index).map_or("", |l| l.0).to_owned();
                cx.text(&name)
            }
            (PLAYER, Name::CombatLevel) => Value::Num(self.seat.player_look(at.index).map_or(f64::NAN, |l| l.1 as f64)),
            (GROUND, Name::Amount) => Value::Num(1.0),
            _ => panic!("the engine does not answer a {}'s {}", KINDS[kind as usize], name.as_str()),
        }
    }

    /// The command's slot of the target's def, 1 or 2; a warning's text when it has none such.
    fn op_of(&mut self, cx: &mut Cx<Packet>, kind: u8, id: u16, command: Option<&V>) -> Result<u8, V> {
        let Some(c) = command.filter(|c| !matches!(c, Value::Undef)) else { return Ok(1) };
        let c = cx.str(c).unwrap_or("").to_owned();
        match self.realm.defs.commands(kind, id as i32).iter().position(|x| *x == c) {
            Some(0) => Ok(1),
            Some(_) => Ok(2),
            None => {
                let name = self.realm.defs.name(kind, id as i32).to_owned();
                Err(self.text(cx, |s| {
                    let _ = write!(s, "{name} has no \"{c}\"");
                }))
            }
        }
    }

    fn target(&self, v: Option<&V>, kinds: &[u8]) -> Option<(u8, u64)> {
        match v {
            Some(Value::Handle { kind, id, .. }) if kinds.contains(kind) => Some((*kind, *id)),
            _ => None,
        }
    }

    fn made(&mut self, cx: &mut Cx<Packet>, packet: Packet, why: impl FnOnce(&mut String)) -> Made<Packet> {
        let why = self.text(cx, why);
        Made::Packet { packet, why, idle: false }
    }

    fn warn(&mut self, cx: &mut Cx<Packet>, what: &str) -> Made<Packet> {
        Made::Warn(cx.text(what))
    }

    /// A `bot.packet` call's command, made as the client writes it and charged a byte of it (`packets`).
    fn raw_packet(&mut self, cx: &mut Cx<Packet>, cmd: Command, a: &[V]) -> Made<Packet> {
        let client = crate::packets::Client {
            kimchi: self.realm.defs.kimchi,
            equipment_tab: self.realm.place.rules.equipment_tab,
            worn: &self.view.worn,
        };
        match crate::packets::command(cx, cmd, a, &client) {
            Ok(c) => {
                let mut out = crate::link::Out(Vec::new());
                cx.charge(crate::packets::charge(cmd, &c, &mut out));
                let name = cmd.packet_name().unwrap_or("");
                self.made(cx, Packet::Raw(c), |s| {
                    let _ = write!(s, "packet {name}");
                })
            }
            Err(why) => Made::Fault(cx.text(&why)),
        }
    }

    fn command_of(&mut self, cx: &mut Cx<Packet>, cmd: Command, a: &[V]) -> Made<Packet> {
        if cmd.is_packet() {
            return self.raw_packet(cx, cmd, a);
        }
        let defs: &Defs = &self.realm.defs;
        match cmd {
            Command::Walk => {
                // A walk by waypoints goes to the last of them.
                let (x, y) = if a.len() == 1 {
                    let n = cx.len(&a[0]).unwrap_or(0);
                    let last = if n == 0 { Value::Undef } else { cx.item(&a[0], n - 1) };
                    match last {
                        Value::Handle { kind: TILE, id, .. } => ((id >> 16) as f64, (id & 0xffff) as f64),
                        Value::Handle { kind, id, .. } => match self.locate(kind, id) {
                            Some(at) => (at.x as f64, at.y as f64),
                            None => return self.warn(cx, "the tile is gone"),
                        },
                        _ => return self.warn(cx, "no tiles"),
                    }
                } else {
                    (num(&a[0]), num(&a[1]))
                };
                self.made(cx, Packet::Walk { x: x as u16, y: y as u16 }, |s| {
                    let _ = write!(s, "to ({x}, {y})");
                })
            }
            Command::Interact => {
                let Some((kind, id)) = self.target(a.first(), &[K_SCENERY, K_WALL, K_NPC]) else {
                    return self.warn(cx, "no target");
                };
                let Some(at) = self.locate(kind, id) else { return self.warn(cx, "the target is gone") };
                let (dk, def) = match kind {
                    K_SCENERY => (SCENERY, at.id),
                    K_WALL => (WALL, at.id),
                    _ => (NPC, at.id),
                };
                let op = match self.op_of(cx, dk, def, a.get(1)) {
                    Ok(op) => op,
                    Err(w) => return Made::Warn(w),
                };
                self.client.last_target = Some((kind, id));
                let packet = match kind {
                    K_SCENERY => Packet::Scenery { x: at.x, y: at.y, op },
                    K_WALL => Packet::Wall { x: at.x, y: at.y, dir: at.dir, op },
                    _ => Packet::NpcCommand { npc: id as u16, op },
                };
                let command = defs.commands(dk, def as i32).get(op as usize - 1).cloned().unwrap_or_default();
                let name = defs.name(dk, def as i32);
                self.made(cx, packet, |s| {
                    let _ = write!(s, "{command} {name} ({}, {})", at.x, at.y);
                })
            }
            Command::TalkTo | Command::Attack => {
                let Some((_, id)) = self.target(a.first(), &[K_NPC]) else { return self.warn(cx, "no NPC") };
                let Some(at) = self.locate(K_NPC, id) else { return self.warn(cx, "the NPC is gone") };
                let name = defs.name(NPC, at.id as i32);
                self.client.last_target = Some((K_NPC, id));
                let npc = id as u16;
                let packet = if cmd == Command::Attack { Packet::Attack { npc } } else { Packet::Talk { npc } };
                self.made(cx, packet, |s| {
                    let _ = write!(s, "{name} ({}, {})", at.x, at.y);
                })
            }
            Command::Take => {
                let Some((_, id)) = self.target(a.first(), &[GROUND]) else { return self.warn(cx, "no ground item") };
                let Some(at) = self.locate(GROUND, id) else { return self.warn(cx, "the ground item is gone") };
                self.client.last_target = Some((GROUND, id));
                let item = (id & 0xffff) as u16;
                let name = defs.name(ITEM, item as i32);
                self.made(cx, Packet::Take { x: at.x, y: at.y, id: item }, |s| {
                    let _ = write!(s, "{name} ({}, {})", at.x, at.y);
                })
            }
            Command::ItemCommand | Command::Equip | Command::Unequip | Command::Drop => {
                let kinds: &[u8] = if cmd == Command::Equip { &[SLOT] } else { &[SLOT, WORN] };
                let Some((kind, slot)) = self.target(a.first(), kinds) else {
                    return self.warn(cx, "no item");
                };
                let v = self.view;
                let item = match kind {
                    SLOT => v.inventory.get(slot as usize).map(|i| i.id),
                    _ => v.worn.iter().find(|w| w.slot as u64 == slot).map(|w| w.id),
                };
                let Some(item) = item else { return self.warn(cx, "no such item") };
                let name = defs.name(ITEM, item as i32).to_owned();
                let (slot, worn) = (slot as u8, kind == WORN);
                let packet = match cmd {
                    Command::ItemCommand => {
                        let cs = &defs.items[item as usize].commands;
                        if cs.is_empty() {
                            return self.text_warn(cx, &format!("{name} has no command"));
                        }
                        let i = match a.get(1).filter(|c| !matches!(c, Value::Undef)) {
                            None => 0,
                            Some(c) => match cs.iter().position(|x| Some(x.as_str()) == cx.str(c)) {
                                Some(i) => i,
                                None => return self.text_warn(cx, &format!("{name} has no such command")),
                            },
                        };
                        Packet::ItemCommand { slot, worn, command: i as u8 }
                    }
                    Command::Equip => Packet::Equip { slot },
                    Command::Unequip => Packet::Unequip { slot, worn },
                    _ => Packet::Drop { slot, worn },
                };
                self.made(cx, packet, |s| s.push_str(&name))
            }
            Command::DepositWorn | Command::EquipFromBank if !self.realm.place.rules.equipment_tab => {
                self.warn(cx, "no equipment tab on this world")
            }
            Command::DepositWorn | Command::EquipFromBank if self.view.flags & FLAG_BANK == 0 => {
                self.warn(cx, BANK_CLOSED)
            }
            Command::DepositWorn => {
                let slot = match a.first() {
                    None | Some(Value::Undef) => None,
                    v => match self.target(v, &[WORN]) {
                        Some((_, slot)) => Some(slot as u8),
                        None => return self.warn(cx, "no worn item"),
                    },
                };
                let name = match slot {
                    None => "everything worn".to_owned(),
                    Some(k) => match self.view.worn.iter().find(|w| w.slot == k) {
                        Some(w) => defs.name(ITEM, w.id as i32).to_owned(),
                        None => return self.warn(cx, "no such item"),
                    },
                };
                self.made(cx, Packet::DepositWorn { slot }, |s| s.push_str(&name))
            }
            Command::EquipFromBank => {
                let item = match a.first() {
                    Some(Value::Def { kind: ITEM, id }) if *id >= 0 => *id as u16,
                    _ => return self.warn(cx, "no item"),
                };
                let name = defs.name(ITEM, item as i32);
                if !self.view.bank.iter().any(|b| b.0 == item) {
                    return self.text_warn(cx, &format!("{name} is not banked"));
                }
                self.made(cx, Packet::EquipFromBank { item }, |s| s.push_str(name))
            }
            Command::Logout => self.made(cx, Packet::Logout, |_| {}),
            Command::EnsureLoadout => self.ensure_loadout(cx, a),
            Command::OpenBank => self.open_bank(cx, a),
            Command::OpenShop => self.open_shop(cx, a),
            Command::WalkTo => self.walk_to(cx, a),
            Command::Answer => {
                let option = match a.first() {
                    Some(Value::Num(n)) => Some(*n as usize),
                    Some(t) => {
                        let want = cx.str(t).unwrap_or("").to_owned();
                        self.view.menu().position(|o| o.contains(want.as_str()))
                    }
                    None => None,
                };
                match option {
                    Some(o) => self.made(cx, Packet::Answer { option: o as u8 }, |s| {
                        let _ = write!(s, "option {o}");
                    }),
                    None => self.warn(cx, "no such option in the menu"),
                }
            }
            Command::AnswerSleep => {
                if self.seat.sleeping() {
                    self.made(cx, Packet::SleepWord, |s| s.push_str("sleep"))
                } else {
                    self.warn(cx, "no sleep screen")
                }
            }
            Command::Withdraw | Command::Deposit => {
                let item = match a.first() {
                    Some(Value::Def { kind: ITEM, id }) if *id >= 0 => *id as u16,
                    _ => return self.warn(cx, "no item"),
                };
                if self.view.flags & FLAG_BANK == 0 {
                    return self.warn(cx, BANK_CLOSED);
                }
                let amount = num(a.get(1).unwrap_or(&Value::Undef));
                if amount.is_nan() || amount < 1.0 {
                    return self.warn(cx, "The amount is not 1 or more");
                }
                let amount = amount.min(u32::MAX as f64) as u32;
                let name = defs.name(ITEM, item as i32);
                if cmd == Command::Withdraw && !self.view.bank.iter().any(|b| b.0 == item && b.1 > 0) {
                    return self.text_warn(cx, &format!("{name} is not banked"));
                }
                if cmd == Command::Deposit && !self.view.inventory.iter().any(|i| i.id == item) {
                    return self.text_warn(cx, &format!("{name} is not carried"));
                }
                let packet = if cmd == Command::Withdraw {
                    Packet::Withdraw { item, amount }
                } else {
                    Packet::Deposit { item, amount }
                };
                self.made(cx, packet, |s| {
                    let _ = write!(s, "{amount} {name}");
                })
            }
            // One packet of `amount`: the server buys each in turn while the shop has it, the bot's coins pay its price
            // at the stock left and the pack holds it (InterfaceShopHandler.java:84-85, :101-118, :139-153, :196-223).
            // Neither realm cuts it to one: the hosted client is a custom one, and uses_retro_stock_sensitivity is false
            // (InterfaceShopHandler.java:52-54, uranium.conf:86, rsccoleslaw.conf:87).
            Command::Buy | Command::Sell => {
                let item = match a.first() {
                    Some(Value::Def { kind: ITEM, id }) if *id >= 0 => *id as u16,
                    _ => return self.warn(cx, "no item"),
                };
                let amount = match a.get(1) {
                    None | Some(Value::Undef) => 1.0,
                    Some(v) => num(v),
                };
                if amount.is_nan() || amount < 1.0 {
                    return self.warn(cx, "The amount is not 1 or more");
                }
                let name = defs.name(ITEM, item as i32);
                if !matches!(self.seat.open(), Open::Shop(_)) {
                    return self.warn(cx, "The shop is not open");
                }
                let v = self.view;
                let held = |id: u16| v.inventory.iter().filter(|i| i.id == id).map(|i| i.amount as u64).sum::<u64>();
                if cmd == Command::Sell {
                    // As many as are carried (InterfaceShopHandler.java:239-246).
                    let n = (amount.min(u32::MAX as f64) as u64).min(held(item)) as u32;
                    if n == 0 {
                        return self.text_warn(cx, &format!("{name} is not carried"));
                    }
                    return self.made(cx, Packet::Sell { item, amount: n }, |s| {
                        let _ = write!(s, "{n} {name}");
                    });
                }
                let Some((stock, price)) = self.seat.shop_offer(item) else {
                    return self.text_warn(cx, &format!("{name} is not sold here"));
                };
                if stock == 0 {
                    return self.text_warn(cx, &format!("{name} is out of stock"));
                }
                if held(COINS) < price as u64 {
                    return self.text_warn(cx, &format!("Too few coins for {name}"));
                }
                let stackable = defs.items.get(item as usize).is_some_and(|d| d.stackable);
                let free = (INV - v.inventory.len().min(INV)) as u32;
                let room = if stackable && v.inventory.iter().any(|i| i.id == item && i.bits & ITEM_NOTED == 0) {
                    u32::MAX
                } else if stackable {
                    if free > 0 { u32::MAX } else { 0 }
                } else {
                    free
                };
                if room == 0 {
                    return self.text_warn(cx, &format!("No room for {name}"));
                }
                let n = (amount.min(u32::MAX as f64) as u32).min(stock).min(room);
                self.made(cx, Packet::Buy { item, amount: n }, |s| {
                    let _ = write!(s, "{n} {name}");
                })
            }
            // A worn item is used on a wall alone, as the client's equipment tab offers it.
            Command::Use => {
                let Some((ik, slot)) = self.target(a.first(), &[SLOT, WORN]) else { return self.warn(cx, "no item") };
                let on_kinds: &[u8] =
                    if ik == WORN { &[K_WALL] } else { &[SLOT, GROUND, K_SCENERY, K_WALL, K_NPC, PLAYER] };
                let Some((kind, id)) = self.target(a.get(1), on_kinds) else {
                    return self.warn(cx, "nothing to use it on");
                };
                if kind == SLOT {
                    let Some(item) = self.view.inventory.get(id as usize) else { return self.warn(cx, "no such item") };
                    let name = defs.name(ITEM, item.id as i32);
                    return self.made(cx, Packet::Use { slot: slot as u8, worn: false, on: On::Slot(id as u8) }, |s| {
                        let _ = write!(s, "on {name}");
                    });
                }
                let Some(at) = self.locate(kind, id) else { return self.warn(cx, "the target is gone") };
                let on = match kind {
                    K_SCENERY => On::Scenery { x: at.x, y: at.y },
                    K_WALL => On::Wall { x: at.x, y: at.y, dir: at.dir },
                    GROUND => On::Ground { x: at.x, y: at.y, id: at.id },
                    PLAYER => On::Player(id as u16),
                    _ => On::Npc(id as u16),
                };
                self.client.last_target = Some((kind, id));
                self.made(cx, Packet::Use { slot: slot as u8, worn: ik == WORN, on }, |s| {
                    let _ = write!(s, "on ({}, {})", at.x, at.y);
                })
            }
            Command::Cast => {
                let spell = match a.first() {
                    Some(Value::Def { kind: SPELL, id }) if *id >= 0 => *id as u16,
                    _ => return self.warn(cx, "no spell"),
                };
                let on = match a.get(1).filter(|v| !matches!(v, Value::Undef)) {
                    None => None,
                    Some(v) => {
                        let Some((kind, id)) = self.target(Some(v), &[K_SCENERY]) else {
                            return self.warn(cx, "the ruler casts only on itself or on scenery");
                        };
                        let Some(at) = self.locate(kind, id) else { return self.warn(cx, "the target is gone") };
                        Some((at.x, at.y))
                    }
                };
                let name = defs.name(SPELL, spell as i32);
                self.made(cx, Packet::Cast { spell, on }, |s| s.push_str(name))
            }
            Command::CloseBank => self.made(cx, Packet::CloseBank, |_| {}),
            Command::CloseShop => self.made(cx, Packet::CloseShop, |_| {}),
            // The client sends a trade request where the player stands, with no walk (mudclient.java:13614-13618).
            Command::TradeWith => {
                let Some((_, id)) = self.target(a.first(), &[PLAYER]) else { return self.warn(cx, "no player") };
                if self.locate(PLAYER, id).is_none() {
                    return self.warn(cx, "the player is gone");
                }
                let player = id as u16;
                let name = self.seat.player_look(player).map_or("", |l| l.0).to_owned();
                self.made(cx, Packet::TradeRequest { player }, |s| s.push_str(&name))
            }
            Command::Offer => {
                let item = match a.first() {
                    Some(Value::Def { kind: ITEM, id }) if *id >= 0 => *id as u16,
                    _ => return self.warn(cx, "no item"),
                };
                let amount = num(a.get(1).unwrap_or(&Value::Undef));
                if amount.fract() != 0.0 || !(0.0..=MOST_OFFERED).contains(&amount) {
                    return self.warn(cx, "no such amount");
                }
                match &self.seat.trading().window {
                    None => return self.warn(cx, "no trade window"),
                    Some(w) if w.confirm.is_some() => return self.warn(cx, "no trade offer screen"),
                    Some(_) => {}
                }
                let stackable = defs.items.get(item as usize).is_some_and(|d| d.stackable);
                let name = defs.name(ITEM, item as i32);
                let amount = amount as u32;
                self.made(cx, Packet::Offer { item, amount, stackable }, |s| {
                    let _ = write!(s, "{amount} {name}");
                })
            }
            Command::AcceptTrade | Command::DeclineTrade => {
                if self.seat.trading().window.is_none() {
                    return self.warn(cx, "no trade window");
                }
                let packet = if cmd == Command::AcceptTrade { Packet::AcceptTrade } else { Packet::DeclineTrade };
                self.made(cx, packet, |_| {})
            }
            Command::PrivateMessage => {
                let text = |cx: &Cx<Packet>, i: usize| {
                    let mut s = String::new();
                    cx.line_onto(a, i, &mut s);
                    s
                };
                let (name, line) = (text(cx, 0), text(cx, 1));
                if name.is_empty() || name.contains('\n') || name.chars().count() > NAME_MOST {
                    return self.warn(cx, "no such name");
                }
                if line.is_empty() || line.contains('\n') || line.chars().count() > PRIVATE_MOST {
                    return self.warn(cx, "no such text");
                }
                // The server sends a player's message only to one on their friend list (GameStateUpdater.java:1339-1340).
                self.reads.pending.push((part::FRIENDS, self.friends_version()));
                if !self.seat.friend(crate::seen::name_hash(&name)) {
                    return self.text_warn(cx, &format!("{name} is not a friend"));
                }
                let why = name.clone();
                self.made(cx, Packet::PrivateMessage { name, text: line }, |s| s.push_str(&why))
            }
            Command::Idle => {
                let why = cx.text("idle");
                Made::Packet { packet: Packet::Idle, why, idle: true }
            }
            Command::Stop => {
                let why = a.first().and_then(|w| cx.str(w)).unwrap_or("").to_owned();
                self.made(cx, Packet::Stop, |s| s.push_str(&why))
            }
            // A command the engine has no packet for faults the script that sends it, not the engine.
            _ => Made::Fault(cx.text(&format!("bot.{} is not available to a hosted bot", cmd.as_str()))),
        }
    }

    /// A fact of a trade request, the trade window, one of its offers' items or a private message: as one of a window
    /// since closed, or a request or a line gone, reads "", undefined, empty or none.
    fn trade_fact(&mut self, cx: &mut Cx<Packet>, kind: u8, id: u64, name: Name) -> V {
        let t = self.seat.trading();
        match (kind, name) {
            (TRADE_REQUEST, Name::Name | Name::AskedAt) => {
                let r = t.requests.iter().find(|r| r.serial as u64 == id);
                match name {
                    Name::Name => cx.text(r.map_or("", |r| r.name.as_str())),
                    _ => r.map_or(Value::Undef, |r| Value::tick(r.tick as f64)),
                }
            }
            (PRIVATE_MESSAGE, Name::Name | Name::Text) => {
                let l = t.private_now.iter().find(|l| l.serial as u64 == id);
                cx.text(l.map_or("", |l| if name == Name::Name { l.name.as_str() } else { l.text.as_str() }))
            }
            (TRADE | TRADE_ITEM, _) => {
                let window = if kind == TRADE { id } else { id / TRADE_ITEMS };
                let open = t.window.as_ref().filter(|_| t.serial as u64 == window);
                if kind == TRADE_ITEM {
                    let ours = (id / 256) % 256 == 1;
                    let side = open.map(|w| if ours { &w.ours } else { &w.theirs });
                    let o = side.and_then(|l| l.get((id % 256) as usize));
                    return match name {
                        Name::Def => Value::Def { kind: ITEM, id: o.map_or(-1, |o| o.item as i32) },
                        Name::Amount => Value::Num(o.map_or(0, |o| o.amount) as f64),
                        _ => panic!("the engine does not answer a trade item's {}", name.as_str()),
                    };
                }
                match name {
                    Name::Name => {
                        let name = match open {
                            Some(TradeWindow { confirm: Some(n), .. }) => n.as_str(),
                            Some(w) if self.view.players.iter().any(|p| p.index == w.with) => {
                                self.seat.player_look(w.with).map_or("", |l| l.0)
                            }
                            _ => "",
                        };
                        let name = name.to_owned();
                        cx.text(&name)
                    }
                    Name::Screen => cx.text(match open {
                        Some(w) if w.confirm.is_some() => "confirm",
                        Some(_) => "offer",
                        None => "",
                    }),
                    Name::Theirs | Name::Ours => {
                        let side = (name == Name::Ours) as u64;
                        let n = open.map_or(0, |w| if side == 0 { w.theirs.len() } else { w.ours.len() });
                        let start = cx.list_start();
                        for i in 0..n as u64 {
                            let h = cx.handle(TRADE_ITEM, window * TRADE_ITEMS + side * 256 + i);
                            cx.push_item(h);
                        }
                        cx.list_from(start)
                    }
                    Name::Accepted => Value::Bool(open.is_some_and(|w| w.accepted)),
                    Name::TheyAccepted => Value::Bool(open.is_some_and(|w| w.they_accepted)),
                    _ => panic!("the engine does not answer a trade's {}", name.as_str()),
                }
            }
            _ => panic!("the engine does not answer a {}'s {}", KINDS[kind as usize], name.as_str()),
        }
    }

    fn text_warn(&mut self, cx: &mut Cx<Packet>, what: &str) -> Made<Packet> {
        Made::Warn(cx.text(what))
    }

    /// The friend list's version: its names' hashes, in its order, folded.
    fn friends_version(&self) -> u64 {
        let friends = self.seat.friends();
        friends.iter().fold(friends.len() as u64, |h, &f| (h.rotate_left(7) ^ f).wrapping_mul(0x9E37_79B9_7F4A_7C15))
    }

    /// A def's fact, the realm's game data (lang/host.ts `defFact`).
    fn def_fact(&mut self, cx: &mut Cx<Packet>, kind: u8, id: i32, name: Name) -> V {
        let defs: &Defs = &self.realm.defs;
        let none = id < 0;
        if name == Name::Id {
            return Value::Num(id as f64);
        }
        if name == Name::Name {
            return if none { cx.text("") } else { cx.text(defs.name(kind, id)) };
        }
        let nan = Value::Num(f64::NAN);
        let list = |cx: &mut Cx<Packet>, cs: &[String]| {
            let start = cx.list_start();
            for c in cs {
                let t = cx.text(c);
                cx.push_item(t);
            }
            cx.list_from(start)
        };
        match (kind, name) {
            (_, Name::Commands) if kind <= WALL => list(cx, if none { &[] } else { defs.commands(kind, id) }),
            (ITEM, _) if none => match name {
                Name::Stackable | Name::Members | Name::Wearable => Value::Bool(false),
                Name::WieldSkill => cx.text(""),
                _ => nan,
            },
            (ITEM, _) => {
                let i = &defs.items[id as usize];
                match name {
                    Name::Stackable => Value::Bool(i.stackable),
                    Name::Members => Value::Bool(i.members),
                    Name::Wearable => Value::Bool(i.wearable),
                    Name::Value => Value::Num(i.value),
                    Name::Heals => Value::Num(i.heals),
                    Name::WieldLevel => Value::Num(i.wield_level),
                    Name::WieldSkill if i.wield_skill >= 0 => Value::Sym { set: Set::Skill, id: i.wield_skill as u16 },
                    Name::WieldSkill => cx.text(""),
                    _ => panic!("an item def's {}", name.as_str()),
                }
            }
            (NPC, _) if none => nan,
            (NPC, _) => {
                let n = &defs.npcs[id as usize];
                Value::Num(match name {
                    Name::CombatLevel => n.combat,
                    Name::MaxHit => n.max_hit(),
                    Name::Attack => n.attack,
                    Name::Strength => n.strength,
                    Name::Defense => n.defense,
                    Name::Hits => n.hits,
                    _ => panic!("an NPC def's {}", name.as_str()),
                })
            }
            (SCENERY, _) => {
                let s = (!none).then(|| &defs.scenery[id as usize]);
                let gives = |cx: &mut Cx<Packet>, g: usize| {
                    let start = cx.list_start();
                    if let Some((_, items)) = s.and_then(|s| s.gathers[g].as_ref()) {
                        for &i in items {
                            cx.push_item(Value::Def { kind: ITEM, id: i as i32 });
                        }
                    }
                    cx.list_from(start)
                };
                match name {
                    Name::Width => Value::Num(s.map_or(f64::NAN, |s| s.width as f64)),
                    Name::Height => Value::Num(s.map_or(f64::NAN, |s| s.height as f64)),
                    Name::Level => Value::Num(s.and_then(|s| s.gathers[0].as_ref()).map_or(f64::NAN, |g| g.0)),
                    Name::Level2 => Value::Num(s.and_then(|s| s.gathers[1].as_ref()).map_or(f64::NAN, |g| g.0)),
                    Name::Gives => gives(cx, 0),
                    Name::Gives2 => gives(cx, 1),
                    _ => panic!("a scenery def's {}", name.as_str()),
                }
            }
            (PRAYER, Name::Level) => Value::Num(if none { f64::NAN } else { defs.prayers[id as usize].1 }),
            (SPELL, Name::Level) => Value::Num(if none { f64::NAN } else { defs.spells[id as usize].1 }),
            _ => panic!("a {} def's {}", data::ITEM, name.as_str()),
        }
    }
}

impl<S: Seat> Inputs for Host<'_, '_, S> {
    fn depended(&mut self, out: &mut Vec<(u64, u64)>) {
        out.append(&mut self.reads.pending);
    }

    // A comparison's version is its outcome, the answer itself: none described.
    fn described(&mut self, key: u64, out: &mut Vec<Elem>) {
        let mut d = Described(out);
        if key < part::COMPARED {
            self.terms(key as u32, &mut d);
        } else if key & part::NEAREST != 0 {
            let Some(i) = self.client.nearest.iter().position(|e| e.key == key) else { return };
            let ask = self.client.nearest[i].ask.clone();
            let (count, now, _) = self.shown(&ask);
            let tile = self.realm.map.tile(self.view.x as u32, self.view.y as u32);
            let stands = matches!(self.stands(&self.client.nearest[i], now, tile), Stands::Yes(_));
            self.answered_terms(&self.client.nearest[i], count, now, stands, &mut d);
        } else if key & part::SEEN_BY != 0 {
            self.seen_terms(key, &mut d);
        } else if key == part::IDLE {
            d.named(|| self.idle_warned().map_or_else(|| elem("warned", "no"), |at| elem("warned", at)));
        } else if key == part::FRIENDS {
            d.named(|| elem("friends", self.seat.friends().len()));
        } else if key & part::SHEET != 0 {
            let k = key & !part::SHEET;
            d.named(|| elem(self.sheet_name(k), self.sheet_shown(k)));
        } else if key & part::ROUTE_GOAL != 0 {
            self.route_terms(((key >> 16) as u16, key as u16), false, &mut d);
        }
    }

    fn version(&mut self, key: u64) -> u64 {
        if key & part::THING != 0 {
            return self.thing_version(key);
        }
        if key < part::COMPARED {
            return self.part_version(key as u32);
        }
        if key & part::NEAREST != 0 {
            return self.nearest_version(key);
        }
        if key & part::SEEN_BY != 0 {
            return self.seen_version(key);
        }
        if key == part::IDLE {
            return self.idle_warned().map_or(u64::MAX, u64::from);
        }
        if key == part::FRIENDS {
            return self.friends_version();
        }
        if key & part::SHEET != 0 {
            return self.sheet_version(key & !part::SHEET);
        }
        if key & part::AT != 0 {
            return self.at_version(key);
        }
        if key & part::ROUTE_GOAL != 0 {
            return self.route_version(((key >> 16) as u16, key as u16), false);
        }
        let num = |h: &Self, o: Own| {
            let n = h.own_number(o.name, o.skill).expect("a fact compared");
            o.lin.map_or(n, |l| l.apply(n))
        };
        let s = (key - part::COMPARED) as u32;
        match self.reads.compares.iter().find(|c| c.0 == s).expect("a comparison the watch holds").1 {
            Compared::Num { a, op, rhs } => op.test(num(self, a), f64::from_bits(rhs)) as u64,
            Compared::Far { kind, id, op, rhs } => op.test(self.distance_of(kind, id), f64::from_bits(rhs)) as u64,
            Compared::Two { a, op, b } => op.test(num(self, a), num(self, b)) as u64,
            Compared::Truthy(a) => {
                let n = num(self, a);
                (n != 0.0 && !n.is_nan()) as u64
            }
        }
    }
}

impl<S: Seat> bot_lang::Host for Host<'_, '_, S> {
    type Packet = Packet;

    fn kind_name(&self, kind: u8) -> &str {
        KINDS[kind as usize]
    }

    fn thing_kind(&self, kind: u8) -> Option<u16> {
        thing_kind(kind)
    }

    fn aside(&mut self) -> u32 {
        std::mem::take(&mut self.walker.aside)
    }

    fn said(&mut self) -> Option<String> {
        self.nav.said.take()
    }

    fn bot(&mut self, cx: &mut Cx<Packet>, name: Name, args: Option<&[V]>) -> V {
        self.clock.enter();
        self.tick_fee(cx);
        self.note(Self::bot_parts(name));
        self.note_sheet(cx, name, args.unwrap_or(&[]));
        let v = self.me(cx, name, args);
        self.clock.leave();
        v
    }

    fn member(&mut self, cx: &mut Cx<Packet>, kind: u8, id: u64, name: Name, args: Option<&[V]>) -> V {
        self.clock.enter();
        self.tick_fee(cx);
        self.note_handle(kind, id, name);
        let v = self.of(cx, kind, id, name, args);
        self.clock.leave();
        v
    }

    fn command(&mut self, cx: &mut Cx<Packet>, cmd: Command, args: &[V]) -> Made<Packet> {
        self.clock.enter();
        self.tick_fee(cx);
        self.note(Self::command_parts(cx, cmd, args));
        // Its target's place, scenery's or a boundary's: the last of a walk's waypoints, or what an item is used on
        // or a spell cast at.
        let on = match cmd {
            Command::Walk if args.len() == 1 => cx.len(&args[0]).filter(|&n| n > 0).map(|n| cx.item(&args[0], n - 1)),
            Command::Use | Command::Cast => args.get(1).cloned(),
            _ => args.first().cloned(),
        };
        if let Some(Value::Handle { kind: kind @ (K_SCENERY | K_WALL), id, .. }) = on {
            self.note_handle(kind, id, Name::X);
        }
        let m = self.command_of(cx, cmd, args);
        self.clock.leave();
        m
    }

    fn compare(
        &mut self,
        cx: &mut Cx<Packet>,
        on: Option<(u8, u64)>,
        name: Name,
        args: &[V],
        op: CompareOp,
        rhs: f64,
    ) -> Option<bool> {
        self.clock.enter();
        self.tick_fee(cx);
        let args = if args.is_empty() { None } else { Some(args) };
        let v = match on {
            None => self.me(cx, name, args),
            Some((kind, id)) => self.of(cx, kind, id, name, args),
        };
        let answer = matches!(v, Value::Num(n) if op.test(n, rhs));
        // A fact of the bot's own compared is an input of its own, its version the test's answer.
        let skill = args.and_then(|a| self.skill(cx, a.first()));
        match on {
            None if self.own_number(name, skill).is_some() => {
                let a = Own { name, skill, lin: None };
                self.compared(Compared::Num { a, op, rhs: rhs.to_bits() }, answer);
            }
            None => {
                self.note(Self::bot_parts(name));
                self.note_sheet(cx, name, args.unwrap_or(&[]));
            }
            // Where scenery or a boundary stands is the map's or the view's, and the bot's tile alone moves.
            Some((kind @ (K_SCENERY | K_WALL), id)) if name == Name::Distance => {
                self.compared(Compared::Far { kind, id, op, rhs: rhs.to_bits() }, answer);
            }
            Some((kind, id)) => self.note_handle(kind, id, name),
        }
        self.clock.leave();
        Some(answer)
    }

    // A test of the bot's number facts is an input of its own, its version what it came to, as a comparison's.
    fn tested(&mut self, cx: &mut Cx<Packet>, test: Option<&Test<'_, Packet>>, holds: bool) -> bool {
        let own = |h: &Self, o: &Operand<'_, Packet>| {
            let skill = o.args.and_then(|a| h.skill(cx, a.first()));
            (o.on.is_none() && h.own_number(o.name, skill).is_some()).then_some(Own { name: o.name, skill, lin: o.lin })
        };
        let c = match test {
            Some(Test::Truthy(a)) => own(self, a).map(Compared::Truthy),
            Some(Test::Compare(a, op, Other::Num(k))) => {
                own(self, a).map(|a| Compared::Num { a, op: *op, rhs: k.to_bits() })
            }
            Some(Test::Compare(a, op, Other::Fact(b))) => match (own(self, a), own(self, b)) {
                (Some(a), Some(b)) => Some(Compared::Two { a, op: *op, b }),
                _ => None,
            },
            None => None,
        };
        let Some(c) = c else { return false };
        self.compared(c, holds);
        true
    }

    fn def(&mut self, cx: &mut Cx<Packet>, kind: u8, id: i32, name: Name) -> V {
        self.clock.enter();
        self.tick_fee(cx);
        let v = self.def_fact(cx, kind, id, name);
        self.clock.leave();
        v
    }

    fn lookup(&mut self, cx: &mut Cx<Packet>, kind: u8, by_name: bool, key: &V) -> Result<V, V> {
        self.clock.enter();
        self.tick_fee(cx);
        let defs = &self.realm.defs;
        let r = if by_name {
            let ids = defs.named(kind, cx.str(key).unwrap_or(""));
            match ids.len() {
                0 => Ok(Value::Undef),
                1 => Ok(Value::Def { kind, id: ids[0] }),
                n => {
                    let name = cx.str(key).unwrap_or("").to_owned();
                    Err(cx.text(&format!("{n} defs are named {name:?}")))
                }
            }
        } else {
            let id = num(key);
            if id.fract() == 0.0 && id >= 0.0 && (id as usize) < defs.count(kind) {
                Ok(Value::Def { kind, id: id as i32 })
            } else {
                Ok(Value::Undef)
            }
        };
        self.clock.leave();
        r
    }

    fn lacks(&mut self, cx: &mut Cx<Packet>, v: &V) -> Option<V> {
        self.clock.enter();
        let defs = &self.realm.defs;
        let r = match v {
            Value::Def { kind, id } => (!defs.has(*kind, *id) && *id >= 0).then(|| {
                let name = defs.name(*kind, *id).to_owned();
                cx.text(&format!("{name} exists only on Kimchi; check bot.realm first."))
            }),
            _ => match cx.str(v) {
                Some(s) if !defs.kimchi && SKILLS[STOCK_SKILLS..].contains(&s) => {
                    let s = s.to_owned();
                    Some(cx.text(&format!("{s} exists only on Kimchi; check bot.realm first.")))
                }
                _ => None,
            },
        };
        self.clock.leave();
        r
    }
}

#[cfg(test)]
mod tests {
    use super::{COMBAT_STYLES, EQUIPMENT_STATS, LOC_REACH, NEAR_SIDE, Near, ROUTE_KINDS, SKILLS, Set, THING_KINDS};

    /// The host's tables of skills, combat styles and equipment stats are the declarations' sets, each name its id.
    #[test]
    fn the_hosts_names_are_the_sets_ids() {
        assert_eq!(Set::Skill.names(), SKILLS);
        assert_eq!(Set::CombatStyle.names(), COMBAT_STYLES);
        assert_eq!(Set::EquipmentStat.names(), EQUIPMENT_STATS);
        assert_eq!(Set::Kind.names()[..ROUTE_KINDS.len()], ROUTE_KINDS);
        assert!(THING_KINDS.iter().flatten().all(|k| Set::Kind.id(k).is_some()));
        assert_eq!(Set::Realm.names(), ["radium", "kimchi"]);
    }

    /// `Near` tells the tiles within its reach of some tile as a test of each against every one does, at every reach
    /// it is made with, tiles on the square's edges among them.
    #[test]
    fn near_holds_the_tiles_within_reach_of_some_tile() {
        let (bx, by) = (1000u32, 2000u32);
        let h = (NEAR_SIDE / 2) as i32;
        let mut seed = 7u64;
        let mut next = |n: i32| {
            seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            (seed >> 33) as i32 % n
        };
        for reach in [0, 1, 2, 3, 5, 7, 8, LOC_REACH] {
            for count in [0, 1, 2, 5, 40] {
                let tiles: Vec<(u16, u16)> = (0..count)
                    .map(|_| {
                        (
                            (bx as i32 - h + next(NEAR_SIDE as i32)) as u16,
                            (by as i32 - h + next(NEAR_SIDE as i32)) as u16,
                        )
                    })
                    .collect();
                let near = Near::of(bx, by, tiles.iter().copied(), reach);
                for x in bx as i32 - h - 2..=bx as i32 + h + 2 {
                    for y in by as i32 - h - 2..=by as i32 + h + 2 {
                        let want = (x - (bx as i32 - h)) as u32 <= 2 * h as u32
                            && (y - (by as i32 - h)) as u32 <= 2 * h as u32
                            && tiles.iter().any(|t| {
                                (t.0 as i32 - x).unsigned_abs() <= reach && (t.1 as i32 - y).unsigned_abs() <= reach
                            });
                        assert_eq!(near.has(x as u16, y as u16), want, "({x}, {y}) at reach {reach} of {tiles:?}");
                    }
                }
            }
        }
    }
}
