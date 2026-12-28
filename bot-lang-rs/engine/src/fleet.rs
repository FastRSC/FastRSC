//! The bots one thread runs on one world, a tick at a time (docs/hosted-engine.md §9): each bot's seat kept from the
//! world's TICK frame, then each bot run in turn (`Shard::run`, `Shard::send`) within what its bucket holds, its
//! commands put in COMMANDS frames. It knows neither threads nor clocks nor what carries the frames: its host hands it
//! each tick's frame and the world's mirror, a clock and a deadline on it, and takes the frames it makes. A shard of
//! threads, a socket or the lab's tick-by-tick driving are the host's.
//!
//! - **Order.** A user's bots on a world run in one fixed order, the order they were added in: which bot of a user
//!   sees another's change to `bot.worldMemory` in the same tick never varies. Their commands go to the server, which
//!   handles them in its own PID order, so this order decides no game outcome. Across users a tick is fair (`Fair`):
//!   the next bot is the next of the user whose bots took the least of the tick so far for each bot it has, so each
//!   user's share of a tick is in proportion to its bots, and the bots a late tick skips are those of the users past
//!   their share. Among users even, the one to go first moves on one each tick.
//! - **Burst cap** (`burst`, none unless set). A user's bots take at most so many ticks' earnings of each of its bots
//!   in one tick together, and at least one bot's whole tick: a bot of a user at its cap skips the tick as a late one
//!   does. The bot that crosses it finishes, so a user takes at most one tick's budget past it.
//! - **Budget.** A bot's bucket (budget.ts's rule, `Rates`): each tick it starts by the deadline earns it `earn`, up
//!   to `carry`; its tick takes `tick` at most, its script's run and the plans it bought together; with nothing in its
//!   bucket, or sitting out since a tick stopped at its limit until it holds a whole tick's again, it skips its tick.
//! - **The deadline.** A bot not started by the deadline skips the tick: not run, neither earning nor charged, and it
//!   runs on the next tick's state. One started finishes, and its commands go late.
//! - **Slices.** With `slices`, the commands go out in a frame after each slice of bots (so many bots, or so long),
//!   and the rest at the tick's end; without, in one frame at its end.
//! - **Leaving.** A bot whose script stops or faults, or whose engine's code panicked in its turn, asks to log out, by
//!   the normal rules: then its seat is let go of (DETACH) once the world refuses, or after `LOGOUT_WAIT` ticks with no
//!   answer, and its character stands as a lost connection until the world lets it go (a fight's end, the activity
//!   time-out), which an OPEN of it takes up again. A panic in one bot's turn is caught: that bot leaves, the shard's
//!   scratch is made anew, and the others run on.
//! - **Parking** (`park`, the lab's alone). A bot whose seat the world closes while its script runs (its idle logout,
//!   the script's own logout, a kick) is parked: its script, its variables and its memory kept as they stood between
//!   ticks. Run again (`run`, `resume`), it logs in on its seat through the world's login, and its script runs on from
//!   its next tick, woken by the login; a login refused leaves it parked. It is never logged in again unasked, and is
//!   let go of by a stop, a new program, or its fleet's end. A fleet that does not park (the hosted engine's) lets such
//!   a bot go as stopped: its script and variables gone, its memory as it last saved it.
//! - **`bot.userMemory`** is the user's across worlds: read as it stood when the tick began, its requests done at the
//!   tick's end at the process's keeper (`users`).
//! - **Kept memory** (`persist`, docs/hosted-engine.md §10). A bot starts from its memory as the world kept it, sent
//!   once its login is answered: it runs from the tick all of it came. Each save of a store goes to the world as it is
//!   made, on the seat of the bot whose store it is (`bot_lang::mem::Streamed`), before that seat's commands, and the
//!   world writes what it holds with each periodic and final save of the character, none with a durable one.
//!   `bot.worldMemory` goes on the seat of the bot that changed it, and `bot.userMemory` as it stands on a seat of the
//!   user's whose character the world saved periodically or finally, or which leaves, in the tick's last frame.
//! - **Status** (`reports`, the bots a world asks for, docs/hosted-engine.md §12). What became of each bot goes to the
//!   world as it changes (STATUS): running once in the world, faulted with its fault, stopped with why. A watched bot's
//!   turn goes each tick (CPU), and its variables when asked (VARS), at most one ask's answer a tick.

use crate::Realm;
use crate::hosted::{HostedSeat, Phase, Sees};
use crate::link::{
    ASK_VARS, CLOSED_LOGOUT, Command, Commands, Control, END_CLOSED, END_DETACHED, END_NONE, END_REFUSED, MAX_FRAME,
    MEMORY_DONE, MEMORY_EDIT, MEMORY_REFUSED, MEMORY_UNREADABLE, MemoryAnswer, MemoryAsk, PART_BASE, PART_LOG,
    SAVE_DURABLE, STATE_FAULTED, STATE_RUNNING, STATE_STOPPED, STORE_BOT, STORE_USER, STORE_WORLD, TURN_LATE, TURN_RAN,
    TURN_SAT_OUT, Tick, ToServer, VARS_MOST, WATCH, WATCH_LIST, WATCH_PAGE, closed_reason,
};
use crate::memory;
use crate::packet::Packet;
use crate::runner::{Calls, Gate, Ran, Runner, Shard};
use crate::users::{UserMemory, Users};
use bot_lang::Program;
use bot_lang::api::{BUCKET, BUDGET, EARN, PACKET_BYTE, STEP};
use bot_lang::mem::{Image, Kv, MemStore, Piece, Streamed};
use bot_lang::memtree::{self, Kind};
use bot_view::View;
use std::cell::{Cell, RefCell};
use std::cmp::Reverse;
use std::collections::{BinaryHeap, HashMap};
use std::fmt;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::Arc;

/// What writing a bot's variables for its page takes in units: a step a variable, and a byte of what was written as a
/// command's byte (`PACKET_BYTE`), its name and value both, before the answer's bound cuts it.
pub fn vars_cost(variables: usize, bytes: usize) -> u64 {
    STEP as u64 * variables as u64 + PACKET_BYTE as u64 * bytes as u64
}

/// A frame of commands goes once it holds this much, kept memory with them, whatever the slices: a frame is never more
/// than `MAX_FRAME`.
const FRAME_FULL: usize = MAX_FRAME / 2;

/// A heartbeat each this many ticks: the world logs out a client silent for long.
pub const HEARTBEAT: u32 = 5;
/// A bot leaving lets its seat go once the world refused its logout, or this many ticks after it asked with no answer.
pub const LOGOUT_WAIT: u32 = 5;

/// What a bot's bucket earns and holds, in the language's units (api.rs, the one place they are set).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rates {
    /// Earned each tick the bot runs.
    pub earn: u64,
    /// The most its bucket holds, and a new bot's.
    pub carry: u64,
    /// The most one tick may take.
    pub tick: u64,
}

impl Rates {
    pub const LANGUAGE: Rates = Rates { earn: EARN as u64, carry: BUCKET as u64, tick: BUDGET as u64 };
}

/// A bot's bucket.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Bucket {
    pub saved: u64,
}

impl Bucket {
    /// A new bot's: full.
    pub fn full(r: &Rates) -> Bucket {
        Bucket { saved: r.carry }
    }

    /// Its tick begins: it earns, up to the cap; what the tick may take.
    pub fn begin(&mut self, r: &Rates) -> u64 {
        self.saved = (self.saved + r.earn).min(r.carry);
        self.saved.min(r.tick)
    }

    /// Its tick took `taken` of `limit`: the bucket never owes.
    pub fn spend(&mut self, taken: u64, limit: u64) {
        self.saved = self.saved.saturating_sub(taken.min(limit));
    }
}

/// What a bot's turn in a tick comes to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Turn {
    /// Not started by the deadline: its tick has not begun, so it neither earns nor is charged.
    Late,
    /// Nothing in its bucket, or sitting out (`out`, since a tick stopped at its limit) until it holds a whole tick's.
    SatOut,
    /// It runs, its tick taking `limit` at most.
    Run(u64),
}

/// A bot's turn: `late` past the deadline, `out` sitting out (`Runner::out`).
pub fn turn(bucket: &mut Bucket, r: &Rates, out: bool, late: bool) -> Turn {
    if late {
        return Turn::Late;
    }
    let limit = bucket.begin(r);
    if limit == 0 || (out && limit < r.tick) { Turn::SatOut } else { Turn::Run(limit) }
}

/// The order a tick runs its bots in, fair across users: each user's bots in their one order, and the next the next
/// of the user whose bots took the least of the tick so far for each bot it has (`charge`), ties to the user whose
/// turn to go first is the sooner, the first a further one each tick. A user's share of a tick is so in proportion to
/// its bots: one whose bots burst together runs them after every other user's bots of the tick, past its share, where a
/// deadline skips them. With nothing charged, each user's bots all go in turn, the first user first.
pub struct Fair<'o> {
    users: &'o [Vec<usize>],
    next: Vec<usize>,
    taken: Vec<u64>,
    /// The users with bots to go: by what their bots took a bot (a fraction in 32 bits), their place in the tick's
    /// turn, the user.
    queue: BinaryHeap<Reverse<(u128, usize, usize)>>,
    /// The user of the bot last given, put back with what it took once the next is asked for.
    last: Option<usize>,
    turns: usize,
}

impl<'o> Fair<'o> {
    pub fn new(users: &'o [Vec<usize>], turns: usize) -> Fair<'o> {
        let n = users.len();
        let mut f = Fair { users, next: vec![0; n], taken: vec![0; n], queue: BinaryHeap::new(), last: None, turns };
        for u in 0..n {
            f.queue_user(u);
        }
        f
    }

    fn queue_user(&mut self, u: usize) {
        let mine = &self.users[u];
        if self.next[u] < mine.len() {
            let n = self.users.len();
            let place = (u + n - self.turns % n) % n;
            self.queue.push(Reverse((((self.taken[u] as u128) << 32) / mine.len() as u128, place, u)));
        }
    }

    /// The next bot to run, and its user.
    pub fn next_bot(&mut self) -> Option<(usize, usize)> {
        if let Some(u) = self.last.take() {
            self.queue_user(u);
        }
        let Reverse((_, _, u)) = self.queue.pop()?;
        let b = self.users[u][self.next[u]];
        self.next[u] += 1;
        self.last = Some(u);
        Some((u, b))
    }

    /// The bot last given took `units` of the tick.
    pub fn charge(&mut self, units: u64) {
        if let Some(u) = self.last {
            self.taken[u] += units;
        }
    }

    /// What user `u`'s bots took of the tick so far.
    pub fn taken(&self, u: usize) -> u64 {
        self.taken[u]
    }
}

/// The order of a tick with nothing charged: each user's bots in their one order, the user to go first a further one
/// each tick.
pub fn order(users: &[Vec<usize>], turns: usize) -> Vec<usize> {
    let mut f = Fair::new(users, turns);
    std::iter::from_fn(|| f.next_bot().map(|(_, b)| b)).collect()
}

/// The margin the deadline leaves before the world's next tick starts: a frame's way to the world and its reading.
pub const MARGIN_NS: u64 = 20_000_000;

/// A world's ticks start on a grid, a tick's length apart (`LiveTicks`), and its TICK frame comes once its tick has
/// run; how long that took the engine is not told. The grid's start is where frames came soonest after their tick's
/// slot on it, over the last `WINDOW` frames, so that a world whose grid moved (a stall it skipped ticks for) is
/// followed. The deadline of tick N's bots is tick N+1's start, less `MARGIN_NS`.
pub struct Grid {
    period: u64,
    seen: std::collections::VecDeque<i128>,
}

impl Grid {
    const WINDOW: usize = 64;

    pub fn new(period_ns: u64) -> Grid {
        Grid { period: period_ns, seen: std::collections::VecDeque::new() }
    }

    /// Tick `tick`'s frame came at `at` on the clock: the deadline of its bots.
    pub fn deadline(&mut self, tick: u32, at: u64) -> u64 {
        if self.seen.len() == Self::WINDOW {
            self.seen.pop_front();
        }
        self.seen.push_back(at as i128 - tick as i128 * self.period as i128);
        let start = self.seen.iter().copied().min().expect("one at least");
        let next = start + (tick as i128 + 1) * self.period as i128 - MARGIN_NS as i128;
        next.clamp(0, u64::MAX as i128) as u64
    }
}

/// Commands sent after each slice of this many bots, or of this long a run, whichever comes first.
#[derive(Clone, Copy, Debug)]
pub struct Slices {
    pub bots: usize,
    pub ns: u64,
}

impl Slices {
    /// The design's: about 256 bots, or 5 ms.
    pub const USUAL: Slices = Slices { bots: 256, ns: 5_000_000 };
}

/// A bot to run: its user (whose bots share `bot.worldMemory`), its character and the character's hosted token, its
/// script.
#[derive(Clone)]
pub struct Spec {
    /// The world's number for the bot (BOTS), which its STATUS names; 0 for a bot of the engine's own list.
    pub id: u64,
    pub user: String,
    pub name: String,
    pub token: String,
    pub program: Arc<Program>,
    /// The hashes of its user's characters' names as the world knows them (`seen::name_hash`); its user's bots here
    /// are its user's too (`Fleet::share_mine`).
    pub mine: Vec<u64>,
}

/// Where a bot is in its life on the seat.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Life {
    /// Not opened yet: it opens with the fleet's next tick (the world admits token logins in a count of their own).
    New,
    /// Opened, or in the world and running.
    Running,
    /// It asked to log out, at that tick; its seat is let go of after it (`LOGOUT_WAIT`).
    Leaving(u32),
    /// Logged out by the world while its script ran, its script kept until it is run again (`Fleet::park`): why.
    Parked(Parked),
    /// Its seat is gone: why.
    Gone(Gone),
}

/// Why a bot is parked.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Parked {
    /// Its seat closed by the world, with why (link::frames' `CLOSED_*`).
    Closed(u8),
    /// Its login again refused, with the answer.
    Refused(u8),
}

impl From<Parked> for Gone {
    fn from(p: Parked) -> Gone {
        match p {
            Parked::Closed(code) => Gone::Closed(code),
            Parked::Refused(code) => Gone::Refused(code),
        }
    }
}

impl fmt::Display for Parked {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Parked::Closed(CLOSED_LOGOUT) => f.write_str("logged out"),
            Parked::Closed(code) => write!(f, "logged out: {}", closed_reason(*code)),
            Parked::Refused(code) => write!(f, "login refused: answer {code}"),
        }
    }
}

/// Why a bot's seat is gone.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Gone {
    /// Refused at its login, with the answer.
    Refused(u8),
    /// Closed by the world, with why (link::frames' `CLOSED_*`): its logout, or the world's own reasons.
    Closed(u8),
    /// Let go of by the engine (DETACH) with its character in the world, which stands as a lost connection.
    Detached,
}

impl Gone {
    /// Gone by the bot's own leaving: logged out, or let go of in a fight that refused its logout.
    pub fn left(self) -> bool {
        matches!(self, Gone::Closed(CLOSED_LOGOUT) | Gone::Detached)
    }
}

impl fmt::Display for Gone {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Gone::Refused(code) => write!(f, "refused: answer {code}"),
            Gone::Closed(CLOSED_LOGOUT) => f.write_str("logged out"),
            Gone::Closed(code) => write!(f, "logged out: {}", closed_reason(*code)),
            Gone::Detached => f.write_str("let go of, its character held in the world"),
        }
    }
}

pub struct Bot<'w> {
    pub spec: Spec,
    user: usize,
    pub seat: HostedSeat<'w>,
    pub runner: Runner,
    pub bucket: Bucket,
    pub life: Life,
    /// The tick it was first in the world; its ticks run.
    entered: Option<u32>,
    pub ran: u64,
    /// Its script's fault, or a route no host takes: why it stopped.
    pub fault: Option<String>,
    /// Its last tick's turn, with the tick; and its last run's (the lab's).
    pub turned: Option<(u32, Turn)>,
    pub last: Option<Ran>,
    /// Its memory as the world kept it came (`persist`), and what the world holds of it since.
    loaded: bool,
    streamed: Streamed,
    /// Its page watches it (WATCH_PAGE): its turn goes to the world each tick, and its notes.
    pub watched: bool,
    /// Its owner's list of bots watches it (WATCH_LIST): its status goes to the world as it changes.
    listed: bool,
    /// Its notes the world was last sent: its status's count of changes, and its log's entries; none for none sent
    /// since it was watched.
    told_notes: Option<(u32, u32, u64)>,
    /// Its variables are asked for (ASK_VARS).
    vars_asked: bool,
    /// The STATUS last sent of it: its state, end, code and why.
    told: Option<(u8, u8, u8, String)>,
    /// It began to leave since its user's memory last went to the world: it goes with this tick's end, before its
    /// logout is handled.
    began_leaving: bool,
    /// It logs in again from parked, its login not answered yet.
    relogging: bool,
}

/// One user's memory on the world, `bot.userMemory` as the keeper's `version` of it.
struct User {
    name: String,
    memory: RefCell<MemStore<Packet>>,
    version: u64,
    /// `bot.worldMemory` came from the world, or changed here: one kept by the world is taken only before.
    known: Cell<bool>,
    world: Cell<Streamed>,
    /// The version of `bot.userMemory` last sent to the world.
    sent: Cell<u64>,
}

impl User {
    fn new(name: &str, persist: bool) -> User {
        let mut memory = MemStore::new();
        if persist {
            memory.keep_saves();
        }
        User {
            name: name.to_owned(),
            memory: RefCell::new(memory),
            version: 0,
            known: Cell::new(false),
            world: Cell::new(Streamed::default()),
            sent: Cell::new(0),
        }
    }
}

/// What a tick did, by bot-ticks.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Report {
    /// Bots in the world, their scripts' to run.
    pub bots: u64,
    /// Run: the script ran, or the gate found nothing it read changed and its last commands went again.
    pub ran: u64,
    pub gated: u64,
    /// Not started by the deadline, or past their user's burst cap (`capped` of them).
    pub late: u64,
    pub capped: u64,
    /// Skipped for an empty bucket, or sitting out.
    pub sat_out: u64,
    /// Stopped at their limit, undone.
    pub over: u64,
    pub faults: u64,
    /// The scripts' runs' work, and the plans and clicks they bought, in units.
    pub work: u64,
    pub taken: u64,
    /// Frames made.
    pub frames: u64,
    /// The tick's time on the clock: its seats kept and their views made (`HostedSeat::tick`, `see`), and its bots'
    /// turns, their views filled (`HostedSeat::fill`) among them.
    pub seats_ns: u64,
    pub turns_ns: u64,
    pub fill_ns: u64,
}

impl Report {
    pub fn add(&mut self, o: &Report) {
        self.bots += o.bots;
        self.ran += o.ran;
        self.gated += o.gated;
        self.late += o.late;
        self.capped += o.capped;
        self.sat_out += o.sat_out;
        self.over += o.over;
        self.faults += o.faults;
        self.work += o.work;
        self.taken += o.taken;
        self.frames += o.frames;
        self.seats_ns += o.seats_ns;
        self.turns_ns += o.turns_ns;
        self.fill_ns += o.fill_ns;
    }
}

/// A clock in ns, any origin; the deadline is on it.
pub type Clock<'c> = &'c mut dyn FnMut() -> u64;

pub struct Fleet<'w> {
    realm: &'w Realm<'w>,
    pub shard: Shard,
    pub bots: Vec<Bot<'w>>,
    by_seat: HashMap<u32, usize>,
    users_here: Vec<User>,
    /// Each user's bots, in their order.
    orders: Vec<Vec<usize>>,
    user_of: HashMap<String, usize>,
    view: View,
    calls: Calls,
    commands: Commands,
    pub rates: Rates,
    /// No bucket (the self-hosted engine's, docs/self-hosted-bots.md §9): no bot sits out, and a tick runs to
    /// `unbudgeted`'s ceiling of the world's tick, past which it is a runaway, not a tick stopped at its limit.
    pub unbudgeted: bool,
    pub gate: Gate,
    pub slices: Option<Slices>,
    /// Each bot leaves once in the world this many ticks; none for never.
    pub ticks: Option<u32>,
    /// The seats ask the world for its views, to check theirs against (`--check-views`).
    pub check_views: bool,
    /// The keeper of each user's `bot.userMemory`: the process's, shared by its fleets; one of the fleet's own unless set.
    /// Set before the first bot is added: the fleet holds each of its users there (`UserMemory::hold`) until it drops
    /// them, or itself.
    pub users: Arc<dyn UserMemory>,
    /// The words of the realm's sleep images, by which the seats answer the sleep screen; none for the lab's stand-in.
    pub sleep_words: Option<Arc<crate::sleepword::SleepWords>>,
    /// A bot whose script stopped stays in the world, its script paused, until resumed or let go (the lab's); else it
    /// logs out.
    pub stay: bool,
    /// A bot the world logs out while its script runs is parked until run again (the lab's, never a fleet that
    /// `reports`); else its seat is gone and it stops.
    pub park: bool,
    /// A bot whose seat goes for what holds it back rather than stops it (`link::hold`: a time-out, a restart, a full
    /// world, a refusal of the moment) is parked, its script and memory kept, until the world runs it again (the
    /// hosted engine's, whose hub wakes it as what holds it clears); its owner reads it as waiting. One its script,
    /// its owner or the game ended is gone, as without; so is one logged out idle, which its world runs afresh.
    pub wait: bool,
    /// The world keeps each bot's memory (docs/hosted-engine.md §10): a bot starts from what it sends, and each save
    /// goes to it. Set before the first bot is added.
    pub persist: bool,
    /// What became of each bot goes to the world as it changes (STATUS), and the CPU and the variables of those watched.
    pub reports: bool,
    /// The most a user's bots take of a tick together, as so many ticks' earnings of each of its bots (at least one
    /// bot's whole tick); none for no cap.
    pub burst: Option<u64>,
    /// The bots asked for again while they leave, each added on its seat once its seat is gone.
    waiting: Vec<(u32, Spec)>,
    turns: usize,
    /// The MEMORY asks of its seats' stores, taken at the next tick (`ask`), and their answers' frames (`take_answers`).
    asks: Vec<MemoryAsk>,
    answers: Vec<ToServer>,
}

impl<'w> Fleet<'w> {
    /// A fleet of world `world` of `realm`, on its join `join` of the link (its COMMANDS carry it).
    pub fn new(realm: &'w Realm<'w>, world: u16, join: u32) -> Fleet<'w> {
        Fleet {
            realm,
            shard: Shard::new(&*realm.walk),
            bots: Vec::new(),
            by_seat: HashMap::new(),
            users_here: Vec::new(),
            orders: Vec::new(),
            user_of: HashMap::new(),
            view: View::default(),
            calls: Default::default(),
            commands: Commands::new(world, join),
            rates: Rates::LANGUAGE,
            unbudgeted: false,
            gate: Gate::On,
            slices: None,
            ticks: None,
            check_views: false,
            users: Arc::new(Users::new()),
            sleep_words: None,
            stay: false,
            park: false,
            wait: false,
            persist: false,
            reports: false,
            burst: None,
            waiting: Vec::new(),
            turns: 0,
            asks: Vec::new(),
            answers: Vec::new(),
        }
    }

    /// A MEMORY ask of the store of a bot of its seat `a.seat`, or of its user's, shown or edited at the next tick
    /// once the world's memory has loaded and `bot.userMemory` been read, before any bot's turn.
    pub fn ask(&mut self, a: MemoryAsk) {
        self.asks.push(a);
    }

    /// The MEMORY answers' frames made since last taken, to go after the tick's COMMANDS: an edit's store went in them.
    pub fn take_answers(&mut self) -> Vec<ToServer> {
        std::mem::take(&mut self.answers)
    }

    /// User `user`'s index, made for a user it has none of yet.
    fn user(&mut self, user: &str) -> usize {
        if let Some(&u) = self.user_of.get(user) {
            return u;
        }
        self.users.hold(user);
        self.users_here.push(User::new(user, self.persist));
        self.orders.push(Vec::new());
        self.user_of.insert(user.to_owned(), self.users_here.len() - 1);
        self.users_here.len() - 1
    }

    /// A bot added on seat `id`, which no other bot of the link has, after the others of its user; it opens with the
    /// next tick.
    pub fn add(&mut self, id: u32, spec: Spec) {
        let seat = self.seat(id, &spec.program);
        let u = self.user(&spec.user);
        let b = self.bots.len();
        self.orders[u].push(b);
        self.by_seat.insert(id, b);
        self.bots.push(Bot {
            spec,
            user: u,
            seat,
            runner: Runner::default(),
            bucket: Bucket::full(&self.rates),
            life: Life::New,
            entered: None,
            ran: 0,
            fault: None,
            turned: None,
            last: None,
            loaded: false,
            streamed: Streamed::default(),
            watched: false,
            listed: false,
            told_notes: None,
            vars_asked: false,
            told: None,
            began_leaving: false,
            relogging: false,
        });
        self.share_mine(u);
    }

    /// Each bot of user `u` told its user's characters: those the world names for each, and each bot's own.
    fn share_mine(&mut self, u: usize) {
        let mut all: Vec<u64> = self.orders[u]
            .iter()
            .flat_map(|&b| {
                let s = &self.bots[b].spec;
                s.mine.iter().copied().chain([crate::seen::name_hash(&s.name)])
            })
            .collect();
        all.sort_unstable();
        all.dedup();
        for &b in &self.orders[u] {
            self.bots[b].seat.mine.clone_from(&all);
        }
    }

    /// A new seat `id` of a bot running `program`.
    fn seat(&self, id: u32, program: &Program) -> HostedSeat<'w> {
        let mut seat = HostedSeat::new(&self.realm.map, id, self.realm.place.rules.tick_ms);
        seat.interests = program.interests();
        seat.checks.wanted = self.check_views;
        seat.sleep_words = self.sleep_words.clone();
        seat
    }

    /// Parked bot `i` logs in again on its seat with the next tick, through the world's login, as a new client; its
    /// script runs on once it is in the world (`Runner::relogged`), its memory as it holds it.
    fn relog(&mut self, i: usize) {
        let seat = self.seat(self.bots[i].seat.id, &self.bots[i].spec.program);
        let b = &mut self.bots[i];
        b.seat = seat;
        b.life = Life::New;
        b.relogging = true;
        let u = b.user;
        // The world sends what it holds of the bot's memory again, which the bot waits for; the first save after goes
        // whole.
        b.loaded = false;
        b.streamed = Streamed::default();
        b.watched = false;
        b.vars_asked = false;
        // What becomes of this login is told afresh, a refusal the same as the last among it: its hub counts its tries.
        b.told = None;
        b.runner.relogged();
        self.share_mine(u);
    }

    /// Parked bot `i` let go of: its script stopped and its memory closed.
    fn let_go(&mut self, i: usize) {
        let b = &mut self.bots[i];
        let Life::Parked(p) = b.life else { return };
        b.runner.close(&self.users_here[b.user].memory, &b.spec.name);
        b.life = Life::Gone(Gone::from(p));
    }

    /// The bot the world numbers `id`, its seat not gone.
    pub fn alive(&self, id: u64) -> Option<&Bot<'w>> {
        self.bots.iter().find(|b| b.spec.id == id && !matches!(b.life, Life::Gone(_)))
    }

    /// The world asks for bot `spec.id` to run `spec.program`: one running already runs it from its next tick (an
    /// edit, its variables it still declares kept, as the lab's), or goes on where it runs it; one parked logs in again
    /// with `spec.token` and runs on where it stood, or, for a new program, is let go of and added afresh; else it is
    /// added on seat `seat`. One leaving is added again once its seat is gone. Whether it was added now.
    pub fn run(&mut self, seat: u32, spec: Spec) -> bool {
        self.waiting.retain(|(_, w)| w.id != spec.id);
        if let Some(b) = self.alive(spec.id) {
            let i = self.by_seat[&b.seat.id];
            if matches!(b.life, Life::Leaving(_)) {
                self.waiting.push((seat, spec));
            } else if matches!(b.life, Life::Parked(_)) {
                if !Arc::ptr_eq(&b.spec.program, &spec.program) {
                    self.let_go(i);
                    self.add(seat, spec);
                    return true;
                }
                self.bots[i].spec.token = spec.token;
                self.bots[i].spec.mine = spec.mine;
                self.relog(i);
            } else {
                let same = Arc::ptr_eq(&self.bots[i].spec.program, &spec.program);
                self.bots[i].spec.token = spec.token;
                self.bots[i].spec.mine = spec.mine;
                if !same {
                    let id = self.bots[i].seat.id;
                    self.edit(id, spec.program);
                }
            }
            self.share_mine(self.bots[i].user);
            return false;
        }
        self.add(seat, spec);
        true
    }

    /// Each new bot's seat opened (OPEN), its view's check asked with it where wanted: the server then keeps its whole view.
    fn open_new(&mut self) {
        for b in &mut self.bots {
            if b.life == Life::New {
                self.commands.open(b.seat.id, &b.spec.name, &b.spec.token, "", b.seat.interests);
                b.seat.flush(&mut self.commands);
                b.life = Life::Running;
            }
        }
    }

    /// The new bots' seats opened now, between the world's ticks, and the frame of their OPENs; none where none is new. A
    /// host on the socket sends it at once, so that the login joins the world's next login batch, as a client's
    /// connecting then does, rather than waiting for the next TICK frame first.
    pub fn open_now(&mut self) -> Option<ToServer> {
        if !self.bots.iter().any(|b| b.life == Life::New) {
            return None;
        }
        self.open_new();
        self.commands.take()
    }

    /// The world wants bot `id` run no more: it leaves by the normal rules, or, parked, is let go of.
    pub fn stop(&mut self, id: u64) {
        self.waiting.retain(|(_, w)| w.id != id);
        if let Some(seat) = self.alive(id).map(|b| b.seat.id) {
            self.leave(seat);
        }
    }

    /// The bots whose seats are gone and whose last STATUS went dropped, the others kept in their order, and the bots
    /// waiting for theirs added; then each user with no bot here or waiting dropped, their memory here with them, and
    /// let go of at the keeper: a fleet that runs for good keeps no bot past its end, and no user past their last bot's.
    /// Each store's last save went to the world with the tick its bot left in (`stream`, `send_user`), before its seat
    /// went. The users dropped.
    pub fn prune(&mut self) -> Vec<String> {
        let reports = self.reports;
        let keep: Vec<bool> = self
            .bots
            .iter()
            .map(|b| {
                !matches!(b.life, Life::Gone(_))
                    || reports && b.spec.id != 0 && b.told.as_ref().is_none_or(|t| t.0 == STATE_RUNNING)
            })
            .collect();
        let gone = keep.iter().filter(|k| !**k).count();
        if gone > 0 {
            self.drop_bots(&keep);
        }
        for (seat, spec) in std::mem::take(&mut self.waiting) {
            if self.alive(spec.id).is_some() {
                self.waiting.push((seat, spec));
            } else {
                self.add(seat, spec);
            }
        }
        if gone > 0 { self.drop_users() } else { Vec::new() }
    }

    /// The join of the world its frames are of.
    pub fn join(&self) -> u32 {
        self.commands.join()
    }

    /// The bots here and those waiting for their seats: what the fleet's thread carries.
    pub fn size(&self) -> usize {
        self.bots.len() + self.waiting.len()
    }

    /// The users here, by name.
    pub fn users(&self) -> impl Iterator<Item = &str> {
        self.users_here.iter().map(|u| u.name.as_str())
    }

    /// Each user with no bot dropped, the others kept in their order; their names.
    fn drop_users(&mut self) -> Vec<String> {
        let mut index = vec![usize::MAX; self.users_here.len()];
        let (mut users, mut orders, mut dropped) = (Vec::new(), Vec::new(), Vec::new());
        let old = std::mem::take(&mut self.users_here).into_iter().zip(std::mem::take(&mut self.orders));
        for (u, (user, order)) in old.enumerate() {
            if order.is_empty() && !self.waiting.iter().any(|(_, w)| w.user == user.name) {
                self.users.release(&user.name);
                dropped.push(user.name);
            } else {
                index[u] = users.len();
                users.push(user);
                orders.push(order);
            }
        }
        self.users_here = users;
        self.orders = orders;
        for b in &mut self.bots {
            b.user = index[b.user];
        }
        self.user_of = self.users_here.iter().enumerate().map(|(i, u)| (u.name.clone(), i)).collect();
        dropped
    }

    fn drop_bots(&mut self, keep: &[bool]) {
        let mut index = vec![usize::MAX; self.bots.len()];
        let mut kept = Vec::with_capacity(self.bots.len());
        for (i, b) in std::mem::take(&mut self.bots).into_iter().enumerate() {
            if keep[i] {
                index[i] = kept.len();
                kept.push(b);
            }
        }
        self.bots = kept;
        for o in &mut self.orders {
            o.retain(|&b| index[b] != usize::MAX);
            for b in o.iter_mut() {
                *b = index[*b];
            }
        }
        self.by_seat = self.bots.iter().enumerate().map(|(i, b)| (b.seat.id, i)).collect();
    }

    /// The variables of the bot on seat `id` as the lab's Variables panel shows them: a JSON object, each mutable
    /// top-level variable by `file#name` in order, its value as a template shows it; at most `most` bytes, the variables
    /// past it left out. None for no bot or none started.
    pub fn variables(&self, id: u32, most: usize) -> Option<String> {
        self.rendered_vars(id, most).map(|(out, _)| out)
    }

    /// [`Fleet::variables`], and what writing them took in the language's units ([`vars_cost`]).
    fn rendered_vars(&self, id: u32, most: usize) -> Option<(String, u64)> {
        let b = self.bot(id)?;
        let bot = b.runner.bot.as_ref()?;
        let p = &b.spec.program;
        let mut shown = std::collections::BTreeMap::new();
        for ((name, g), v) in p.globals().zip(bot.globals()) {
            if g.mutable {
                shown.insert(format!("{}#{name}", p.file(g.file)), self.shard.machine.show(p, &Shower, v));
            }
        }
        let cost = vars_cost(shown.len(), shown.iter().map(|(k, v)| k.len() + v.len()).sum());
        let mut out = String::from("{");
        for (key, value) in shown {
            let entry = format!("{}:{}", serde_json::Value::String(key), serde_json::Value::String(value));
            if out.len() + entry.len() + 2 > most {
                break;
            }
            if out.len() > 1 {
                out.push(',');
            }
            out.push_str(&entry);
        }
        out.push('}');
        Some((out, cost))
    }

    /// The bot on seat `id`.
    pub fn bot(&self, id: u32) -> Option<&Bot<'w>> {
        self.by_seat.get(&id).map(|&i| &self.bots[i])
    }

    pub fn bot_mut(&mut self, id: u32) -> Option<&mut Bot<'w>> {
        self.by_seat.get(&id).map(|&i| &mut self.bots[i])
    }

    /// User `user`'s memory on the world, made empty for a user it has none of yet.
    pub fn memory(&mut self, user: &str) -> &RefCell<MemStore<Packet>> {
        let u = self.user(user);
        &self.users_here[u].memory
    }

    /// The bot on seat `id` let go: its script stopped, its memory closed, and its character logged out by the normal
    /// rules, where it is in the world.
    pub fn leave(&mut self, id: u32) {
        let Some(&i) = self.by_seat.get(&id) else { return };
        if matches!(self.bots[i].life, Life::Parked(_)) {
            self.let_go(i);
            return;
        }
        let b = &mut self.bots[i];
        b.runner.stopped = true;
        b.runner.close(&self.users_here[b.user].memory, &b.spec.name);
        let tick = b.turned.map_or(0, |t| t.0);
        leave(b, tick);
    }

    /// The bot on seat `id` runs `program` from its next tick, its script edited (the lab's): the variables it still
    /// declares kept, and the world told what it cares about now.
    pub fn edit(&mut self, id: u32, program: Arc<Program>) {
        let Some(&i) = self.by_seat.get(&id) else { return };
        let b = &mut self.bots[i];
        if b.runner.bot.is_some() && b.runner.edited.is_none() {
            b.runner.edited = Some(b.spec.program.clone());
        }
        b.spec.program = program;
        let interests = b.spec.program.interests();
        if interests != b.seat.interests {
            b.seat.interests = interests;
            // A parked bot's seat is closed: its next OPEN carries them.
            if matches!(b.life, Life::Running | Life::Leaving(_)) {
                self.commands.interests(id, interests);
            }
        }
    }

    /// The bot on seat `id`, stopped and staying (`stay`), runs on from its next tick, its variables kept; one parked
    /// logs in again first.
    pub fn resume(&mut self, id: u32) {
        let Some(&i) = self.by_seat.get(&id) else { return };
        if matches!(self.bots[i].life, Life::Parked(_)) {
            self.relog(i);
        } else if self.bots[i].life != Life::Running {
            return;
        }
        let b = &mut self.bots[i];
        b.runner.resume();
        b.fault = None;
    }

    /// The bot on seat `id`, running, is taken up on a new connection, its player held in the world (a self-hosted
    /// engine's channel opened again on a new link): the world sends its login state and its view whole again, which a
    /// new seat takes in, open; its script runs on once it is in the world, woken by the login as a relogged one is.
    pub fn reattach(&mut self, id: u32) {
        let Some(&i) = self.by_seat.get(&id) else { return };
        if self.bots[i].life != Life::Running {
            return;
        }
        let mut seat = self.seat(id, &self.bots[i].spec.program);
        seat.control(&Control { kind: crate::link::OPENED, seat: id, code: crate::link::LOGIN_OK });
        let b = &mut self.bots[i];
        b.seat = seat;
        b.runner.relogged();
        let u = b.user;
        self.share_mine(u);
    }

    /// A control of the world's of a bot's seat: its login answered, or its seat closed. A bot the world logs out while
    /// its script runs is parked (`park`), as is one whose login again is refused.
    pub fn control(&mut self, c: &Control) {
        let Some(&i) = self.by_seat.get(&c.seat) else { return };
        let (park, wait) = (self.park, self.wait);
        let b = &mut self.bots[i];
        if matches!(b.life, Life::Parked(_) | Life::Gone(_)) {
            return;
        }
        b.seat.control(c);
        // Waits: its script neither ended nor faulted, nor its owner's stop under way, and what closed or refused it
        // holds it back rather than stops it. One logged out idle is let go of: its row waits out its back-off, and it
        // starts afresh.
        let may = wait && b.fault.is_none() && !b.runner.stopped && matches!(b.life, Life::Running | Life::New);
        let waits = |end, code| {
            may && crate::link::hold(STATE_STOPPED, end, code, "").is_some_and(|h| h != crate::link::Hold::Idle)
        };
        match b.seat.phase {
            Phase::Refused(code) if waits(END_REFUSED, code) => b.life = Life::Parked(Parked::Refused(code)),
            Phase::Refused(code) if wait && b.relogging => {
                // Its login again refused for good: its script let go of, as a stop lets a parked one go.
                b.life = Life::Parked(Parked::Refused(code));
                b.relogging = false;
                self.let_go(i);
            }
            Phase::Refused(code) if b.relogging => b.life = Life::Parked(Parked::Refused(code)),
            Phase::Refused(code) => b.life = Life::Gone(Gone::Refused(code)),
            Phase::Closed(why) if waits(END_CLOSED, why) => b.life = Life::Parked(Parked::Closed(why)),
            Phase::Closed(why) if park && b.life == Life::Running => b.life = Life::Parked(Parked::Closed(why)),
            Phase::Closed(why) => b.life = Life::Gone(Gone::Closed(why)),
            Phase::Open => b.relogging = false,
            Phase::Opening => {}
        }
    }

    /// Whether every bot's seat is gone.
    pub fn done(&self) -> bool {
        self.bots.iter().all(|b| matches!(b.life, Life::Gone(_)))
    }

    /// Tick `t` of the world, which `world` mirrors as it ended: the seats kept from it, then each bot run in its turn,
    /// those not started by `deadline` on `clock` skipped. Each frame of commands goes to `out`, the last at the end;
    /// with `always`, that last one goes even with no entries, for a host that waits for a frame a tick.
    pub fn tick<W: Sees>(
        &mut self,
        t: &Tick,
        world: &W,
        deadline: Option<u64>,
        clock: Clock,
        always: bool,
        out: &mut dyn FnMut(ToServer),
    ) -> Report {
        let mut report = Report::default();
        let seats_at = clock();
        let tick = t.tick;
        self.open_new();
        for s in &t.seats {
            if let Some(&i) = self.by_seat.get(&s.seat) {
                let b = &mut self.bots[i];
                match catch_unwind(AssertUnwindSafe(|| b.seat.tick(s, tick))) {
                    Ok(Ok(())) => {}
                    Ok(Err(e)) => fault(b, tick, &mut report, format!("a record not read: {e}")),
                    Err(p) => fault(b, tick, &mut report, format!("engine error: {}", panic_text(&p))),
                }
            }
        }
        for c in &t.controls {
            if let Some(&i) = self.by_seat.get(&c.seat) {
                let b = &mut self.bots[i];
                match c.kind {
                    WATCH => {
                        let (page, list) = (c.code & WATCH_PAGE != 0, c.code & WATCH_LIST != 0);
                        if page && !b.watched || list && !b.listed {
                            b.told_notes = None;
                        }
                        b.watched = page;
                        b.listed = list;
                    }
                    ASK_VARS => b.vars_asked = true,
                    _ => self.control(c),
                }
            }
        }
        if self.persist {
            self.load();
        }
        for b in &mut self.bots {
            if !matches!(b.life, Life::Gone(_) | Life::Parked(_))
                && let Err(p) = catch_unwind(AssertUnwindSafe(|| world.see(&mut b.seat)))
            {
                fault(b, tick, &mut report, format!("engine error: {}", panic_text(&p)));
            }
        }
        // `bot.userMemory` as it stands at the tick's start, another world's changes with it.
        for u in &mut self.users_here {
            if let Some((v, bytes)) = self.users.read(&u.name, u.version) {
                u.memory.borrow_mut().set_user(Kv::from_bytes(&bytes).expect("a user's memory as its keeper wrote it"));
                u.version = v;
            }
        }

        if !self.asks.is_empty() {
            self.answer_asks();
            // An edited store goes to the world before its answer does.
            if let Some(f) = self.commands.take() {
                report.frames += 1;
                out(f);
            }
        }

        let now0 = clock();
        report.seats_ns = now0.saturating_sub(seats_at);
        let (mut slice_n, mut slice_at) = (0usize, now0);
        let mut fair = Fair::new(&self.orders, self.turns);
        let ceiling = if self.unbudgeted {
            bot_lang::api::unbudgeted(self.realm.place.rules.tick_ms)
        } else {
            bot_lang::api::BUDGET
        };
        self.shard.machine.set_ceiling(ceiling);
        while let Some((u, i)) = fair.next_bot() {
            let b = &mut self.bots[i];
            if b.life != Life::Running
                || !b.seat.in_world
                || !world.synced()
                || b.runner.stopped
                || self.persist && !b.loaded
            {
                continue;
            }
            let entered = *b.entered.get_or_insert(tick);
            report.bots += 1;
            if self.ticks.is_some_and(|n| tick - entered >= n) {
                leave(b, tick);
                b.seat.flush(&mut self.commands);
                continue;
            }
            let capped = self.burst.is_some_and(|k| {
                fair.taken(u) >= (k * self.orders[u].len() as u64 * self.rates.earn).max(self.rates.tick)
            });
            report.capped += capped as u64;
            let late = capped || deadline.is_some_and(|d| clock() >= d);
            let turned = match self.unbudgeted {
                true if late => Turn::Late,
                true => Turn::Run(u64::MAX),
                false => turn(&mut b.bucket, &self.rates, b.runner.out, late),
            };
            let limited = !self.unbudgeted;
            b.turned = Some((tick, turned));
            let limit = match turned {
                Turn::Late => {
                    report.late += 1;
                    continue;
                }
                Turn::SatOut => {
                    report.sat_out += 1;
                    continue;
                }
                Turn::Run(limit) => limit,
            };
            let memory = &self.users_here[b.user].memory;
            let (shard, view, calls, gate) = (&mut self.shard, &mut self.view, &mut self.calls, self.gate);
            let filling = clock();
            let mut filled = filling;
            let turn = catch_unwind(AssertUnwindSafe(|| {
                world.fill(&mut b.seat, world.tick(), view);
                filled = clock();
                let view: &View = view;
                let mut ran = shard.run(
                    &mut b.runner,
                    &b.spec.program,
                    world,
                    &mut b.seat,
                    view,
                    limited.then_some(limit),
                    gate,
                    memory,
                    &b.spec.name,
                    calls,
                );
                shard.send(&mut b.runner, world, &mut b.seat, view, world.tick(), &mut ran);
                ran
            }));
            report.fill_ns += filled.saturating_sub(filling);
            let mut ran: Ran = match turn {
                Ok(ran) => ran,
                Err(p) => {
                    // The engine's own bug in this bot's turn: the bot leaves as a fault does, the shard's scratch
                    // (the machine, the walker's search) made anew, and the other bots run on.
                    let why = format!("engine error: {}", panic_text(&p));
                    eprintln!("{}: tick {tick}: {why}", b.spec.name);
                    self.shard = Shard::new(&*self.realm.walk);
                    self.shard.machine.set_ceiling(ceiling);
                    let _ = catch_unwind(AssertUnwindSafe(|| drop(std::mem::take(&mut b.runner))));
                    b.runner.stopped = true;
                    b.seat.flush(&mut self.commands);
                    fault(b, tick, &mut report, why);
                    continue;
                }
            };
            b.bucket.spend(ran.taken, limit);
            fair.charge(ran.taken.min(limit));
            b.ran += 1;
            report.ran += 1;
            report.gated += ran.skips as u64;
            report.over += ran.over as u64;
            report.work += ran.work;
            report.taken += ran.taken.min(limit);
            if let Some(f) = ran.fault.take() {
                b.fault = Some(format!("tick {tick}: {f}"));
            } else if let Some(u) = ran.untaken {
                b.fault =
                    Some(format!("tick {tick}: the route goes through transport {u}, which bots cannot take yet"));
            }
            if b.runner.stopped {
                report.faults += b.fault.is_some() as u64;
                if !self.stay {
                    let (runner, name) = (&mut b.runner, &b.spec.name);
                    if let Err(p) = catch_unwind(AssertUnwindSafe(|| runner.close(memory, name))) {
                        eprintln!("{name}: tick {tick}: its memory not kept: engine error: {}", panic_text(&p));
                    }
                    leave(b, tick);
                }
            }
            b.last = Some(ran);
            let (u, id) = (b.user, b.seat.id);
            if self.persist {
                stream(&mut self.bots, &self.orders[u], &self.users_here[u], id, &mut self.commands);
            }
            self.bots[i].seat.flush(&mut self.commands);
            slice_n += 1;
            if self.slices.is_some_and(|s| slice_n >= s.bots || clock().saturating_sub(slice_at) >= s.ns)
                || self.commands.len() >= FRAME_FULL
            {
                if let Some(f) = self.commands.take() {
                    report.frames += 1;
                    out(f);
                }
                (slice_n, slice_at) = (0, clock());
            }
        }
        report.turns_ns = clock().saturating_sub(now0);
        // The tick's requests of `bot.userMemory` done at its keeper, in the order sent, and answered.
        for u in &mut self.users_here {
            let requests = u.memory.borrow_mut().take_requests();
            if !requests.is_empty() {
                let (v, after) = crate::users::send(&*self.users, &u.name, requests);
                u.memory.borrow_mut().set_user(after);
                u.version = v;
            }
        }
        self.turns += 1;
        for b in &mut self.bots {
            b.runner.stamp(tick);
        }
        if self.reports {
            self.report(tick);
        }
        if self.persist {
            for u in 0..self.users_here.len() {
                let mine = &self.orders[u];
                let bots = &self.bots;
                let leaving = mine.iter().any(|&b| bots[b].began_leaving);
                // A durable save writes no memory (docs/hosted-engine.md §10): only a periodic or final one asks for it.
                if (leaving || mine.iter().any(|&b| bots[b].seat.saved.is_some_and(|k| k != SAVE_DURABLE)))
                    && let Some(via) = self.open_seat(u)
                {
                    // A bot stopped between ticks (`stop`) saved its stores as it closed.
                    if leaving {
                        stream(&mut self.bots, &self.orders[u], &self.users_here[u], via, &mut self.commands);
                    }
                    self.send_user(u, via);
                }
                for k in 0..self.orders[u].len() {
                    let b = self.orders[u][k];
                    self.bots[b].began_leaving = false;
                }
            }
        }

        for b in &mut self.bots {
            if matches!(b.life, Life::Gone(_) | Life::Parked(_) | Life::New) {
                continue;
            }
            if let Life::Leaving(at) = b.life
                && (b.seat.logout == Some(false) || b.seat.logout.is_none() && tick.wrapping_sub(at) >= LOGOUT_WAIT)
            {
                // Refused, in a fight or within its logout delay, or unanswered: the seat goes, and the character
                // stands as a lost connection, as a client's that closed in a fight. One accepted waits for its CLOSED.
                b.seat.flush(&mut self.commands);
                self.commands.detach(b.seat.id);
                b.life = Life::Gone(Gone::Detached);
                continue;
            }
            if tick.is_multiple_of(HEARTBEAT) {
                b.seat.command(Command::Heartbeat);
            }
            b.seat.flush(&mut self.commands);
        }
        let last = if always { Some(self.commands.take_any()) } else { self.commands.take() };
        if let Some(f) = last {
            report.frames += 1;
            out(f);
        }
        report
    }

    /// What became of each bot since last told, and the turns of the watched and the variables asked for, to the world.
    fn report(&mut self, tick: u32) {
        for i in 0..self.bots.len() {
            let b = &self.bots[i];
            let (end, code) = match b.life {
                Life::Gone(Gone::Refused(c)) => (END_REFUSED, c),
                Life::Gone(Gone::Closed(c)) => (END_CLOSED, c),
                Life::Gone(Gone::Detached) => (END_DETACHED, 0),
                _ => (END_NONE, 0),
            };
            let now = match (&b.life, &b.fault) {
                (Life::Gone(_) | Life::Leaving(_), Some(f)) => Some((STATE_FAULTED, end, code, f.clone())),
                (Life::Gone(g), None) => Some((STATE_STOPPED, end, code, g.to_string())),
                // Waiting (`wait`): stopped as its seat went, which the world reads as holding it back.
                (Life::Parked(p), _) => {
                    let g = Gone::from(*p);
                    let (end, code) = match g {
                        Gone::Refused(c) => (END_REFUSED, c),
                        Gone::Closed(c) => (END_CLOSED, c),
                        Gone::Detached => (END_DETACHED, 0),
                    };
                    Some((STATE_STOPPED, end, code, g.to_string()))
                }
                (Life::Running, _) if b.seat.in_world => Some((STATE_RUNNING, end, code, String::new())),
                _ => None,
            };
            let seat = b.seat.id;
            if let Some(now) = now
                && b.told.as_ref() != Some(&now)
                && b.spec.id != 0
            {
                let last = if now.0 == STATE_RUNNING { &[][..] } else { b.runner.notes().status() };
                self.commands.status(seat, b.spec.id, now.0, now.1, now.2, &now.3, last);
                self.bots[i].told = Some(now);
            }
            let b = &self.bots[i];
            if (b.watched || b.listed) && !matches!(b.life, Life::Gone(_) | Life::New) {
                let n = b.runner.notes();
                // A new start's notes go whole: its log is its own.
                let now = (n.run(), n.status_seq(), if b.watched { n.log_seq() } else { 0 });
                if b.told_notes != Some(now) {
                    let status = (b.told_notes.map(|t| t.1) != Some(now.1)).then(|| n.status());
                    let whole = b.watched && b.told_notes.is_none_or(|t| t.0 != now.0);
                    let since = if whole { 0 } else { b.told_notes.map_or(0, |t| t.2) };
                    let log = n.log_since(if b.watched { since } else { n.log_seq() });
                    self.commands.notes(seat, status, whole, log);
                    self.bots[i].told_notes = Some(now);
                }
            }
            let b = &self.bots[i];
            if matches!(b.life, Life::Gone(_) | Life::Parked(_) | Life::New) {
                continue;
            }
            if b.watched {
                let (turn, taken) = match b.turned {
                    Some((t, Turn::Run(_))) if t == tick => (TURN_RAN, b.last.as_ref().map_or(0, |r| r.taken)),
                    Some((t, Turn::SatOut)) if t == tick => (TURN_SAT_OUT, 0),
                    Some((t, Turn::Late)) if t == tick => (TURN_LATE, 0),
                    _ => (0, 0),
                };
                if turn != 0 {
                    self.commands.cpu(
                        seat,
                        turn,
                        taken.min(u32::MAX as u64) as u32,
                        b.bucket.saved.min(u32::MAX as u64) as u32,
                    );
                }
                // The lines its view showed it, made each tick for every seat (`HostedSeat::see`): whatever its bot
                // reads, its owner sees the players' chat it was shown.
                let players = b.seat.said.iter().filter(|(_, from, npc)| npc.is_none() && !from.is_empty());
                self.commands.heard(seat, players.map(|(text, from, _)| (from.as_str(), text.as_str())));
            }
            if b.vars_asked {
                self.bots[i].vars_asked = false;
                let (v, cost) = catch_unwind(AssertUnwindSafe(|| self.rendered_vars(seat, VARS_MOST)))
                    .unwrap_or_else(|p| {
                        eprintln!(
                            "{}: its variables not shown: engine error: {}",
                            self.bots[i].spec.name,
                            panic_text(&p)
                        );
                        None
                    })
                    .unwrap_or_else(|| ("{}".to_owned(), 0));
                // Its page's ask is the bot's work: its bucket pays, never owing.
                self.bots[i].bucket.spend(cost, u64::MAX);
                self.commands.vars(seat, &v);
            }
        }
    }

    /// Each bot whose memory as the world kept it has all come starts from it: its own, and the user's
    /// `bot.worldMemory` where none of the user's bots here has started yet; `bot.userMemory` where the process holds an
    /// earlier version.
    fn load(&mut self) {
        for b in &mut self.bots {
            if b.loaded || !b.seat.loading.done {
                continue;
            }
            b.loaded = true;
            let [bot, world, user] = std::mem::take(&mut b.seat.loading.parts);
            let u = &self.users_here[b.user];
            let mut m = u.memory.borrow_mut();
            // A bot logged in again from parked keeps its own, the newest: the world holds what it was sent.
            match Image::from_parts(&bot[0], &bot[1]) {
                _ if b.runner.bot.is_some() => {}
                Some(img) => {
                    m.set_bot(&b.spec.name, img);
                }
                None => eprintln!("{}: its memory as the world kept it does not read: it starts empty", b.spec.name),
            }
            if !u.known.replace(true) {
                match Image::from_parts(&world[0], &world[1]) {
                    Some(img) => {
                        m.set_world(img);
                    }
                    None => {
                        eprintln!("{}: the world memory as the world kept it does not read: it starts empty", u.name)
                    }
                }
            }
            if let Some((v, kv)) = user[0].split_first_chunk::<8>() {
                let v = u64::from_be_bytes(*v);
                self.users.load(&u.name, v, kv);
                u.sent.set(u.sent.get().max(v));
            }
        }
    }

    fn answer_asks(&mut self) {
        for a in std::mem::take(&mut self.asks) {
            let answer = match catch_unwind(AssertUnwindSafe(|| self.answer_ask(&a))) {
                Ok(answer) => answer,
                Err(p) => {
                    eprintln!("memory ask {}: engine error: {}", a.ask, panic_text(&p));
                    memory::bare(a.ask, MEMORY_UNREADABLE, "Engine error.")
                }
            };
            self.answers.push(ToServer::MemoryAnswer(Box::new(answer)));
        }
    }

    /// Ask `a` of a store it holds, answered: an edit made to the live store before any bot's turn, as the bots' own
    /// changes are, and streamed to the world as their saves are (`stream`).
    fn answer_ask(&mut self, a: &MemoryAsk) -> MemoryAnswer {
        let Some(&i) = self.by_seat.get(&a.seat) else { return memory::not_held(a.ask) };
        let b = &self.bots[i];
        if b.spec.user != a.user
            || !a.character.is_empty() && b.spec.name != a.character
            || matches!(b.life, Life::New | Life::Gone(_))
            || self.persist && !b.loaded
        {
            return memory::not_held(a.ask);
        }
        let (u, seat, name) = (b.user, b.seat.id, b.spec.name.clone());
        let edit = a.op == MEMORY_EDIT;
        let Some(kind) = memory::kind(a.store) else {
            let user = &self.users_here[u];
            if !edit {
                let shown = memtree::show_kv(user.memory.borrow().user());
                return shown.map_or_else(|| memory::unreadable(a.ask), |s| memory::shown(a.ask, &s));
            }
            let answer = memory::at_keeper(a, &*self.users).expect("a fleet's user is held");
            if answer.outcome == MEMORY_DONE
                && let Some((v, bytes)) = self.users.read(&user.name, user.version)
            {
                let user = &mut self.users_here[u];
                user.memory
                    .borrow_mut()
                    .set_user(Kv::from_bytes(&bytes).expect("a user's memory as its keeper wrote it"));
                user.version = v;
                if self.persist {
                    self.send_user(u, seat);
                }
            }
            return MemoryAnswer { part: PART_BASE, bytes: Vec::new(), ..answer };
        };
        let bot = (kind == Kind::Bot).then_some(name.as_str());
        if edit {
            let done = self.users_here[u].memory.borrow_mut().edit(bot, &a.edits);
            match done {
                None => return memory::unreadable(a.ask),
                Some(Err(why)) => {
                    let shown = self.shown(u, bot, &name, kind);
                    return shown.map_or_else(
                        || memory::unreadable(a.ask),
                        |s| memory::answer(a.ask, MEMORY_REFUSED, &s, &why, PART_BASE, Vec::new()),
                    );
                }
                Some(Ok(())) => {
                    if bot.is_none() {
                        self.users_here[u].known.set(true);
                    }
                    if self.persist {
                        stream(&mut self.bots, &self.orders[u], &self.users_here[u], seat, &mut self.commands);
                    }
                }
            }
        }
        self.shown(u, bot, &name, kind).map_or_else(|| memory::unreadable(a.ask), |s| memory::shown(a.ask, &s))
    }

    /// User `u`'s store of `kind` as it is: bot `name`'s (`bot`), or their world store's.
    fn shown(&self, u: usize, bot: Option<&str>, name: &str, kind: Kind) -> Option<memtree::Shown> {
        let img = {
            let m = self.users_here[u].memory.borrow();
            m.live(bot).or_else(|| m.bot(name).cloned()).unwrap_or_default()
        };
        memtree::show_image(kind, &img)
    }

    /// The bot of user `u` whose seat is open first in the user's order.
    fn open_seat(&self, u: usize) -> Option<u32> {
        self.orders[u]
            .iter()
            .map(|&b| &self.bots[b])
            // The world takes memory only on a seat it sent its own to.
            .find(|b| {
                matches!(b.life, Life::Running | Life::Leaving(_))
                    && b.seat.phase == Phase::Open
                    && (b.loaded || !self.persist)
            })
            .map(|b| b.seat.id)
    }

    /// User `u`'s `bot.userMemory` to the world on seat `via`, its version first, where it changed since last sent.
    fn send_user(&mut self, u: usize, via: u32) {
        let user = &self.users_here[u];
        if let Some((v, bytes)) = self.users.read(&user.name, user.sent.get()) {
            let kept = Kv::from_bytes(&bytes).expect("a user's memory as Kv::to_bytes wrote it").bytes() as u64;
            let mut b = Vec::with_capacity(8 + bytes.len());
            b.extend_from_slice(&v.to_be_bytes());
            b.extend_from_slice(&bytes);
            self.commands.memory(via, STORE_USER, PART_BASE, kept, &b);
            user.sent.set(v);
        }
    }

    /// The engine stops: each user's memory sent on one of its seats, then every seat let go of (DETACH), its
    /// character standing in the world, which an OPEN of it with the same token takes up again with the memory the
    /// world holds. The frame of it, none for no entries.
    pub fn detach_all(&mut self) -> Option<ToServer> {
        for u in 0..self.users_here.len() {
            if self.persist
                && let Some(via) = self.open_seat(u)
            {
                stream(&mut self.bots, &self.orders[u], &self.users_here[u], via, &mut self.commands);
                self.send_user(u, via);
            }
            for k in 0..self.orders[u].len() {
                let b = &mut self.bots[self.orders[u][k]];
                if matches!(b.life, Life::Running | Life::Leaving(_)) {
                    b.seat.flush(&mut self.commands);
                    self.commands.detach(b.seat.id);
                    b.life = Life::Gone(Gone::Detached);
                }
            }
        }
        self.commands.take()
    }
}

impl Drop for Fleet<'_> {
    /// The fleet's users let go of at the keeper: a world gone from the link, or the link lost, holds none.
    fn drop(&mut self) {
        for u in &self.users_here {
            self.users.release(&u.name);
        }
    }
}

/// The saves of user `user`'s stores since last sent, to the world: each bot's on its own seat (`mine` the user's
/// bots), `bot.worldMemory`'s on `via`.
fn stream(bots: &mut [Bot], mine: &[usize], user: &User, via: u32, to: &mut Commands) {
    let mut m = user.memory.borrow_mut();
    for (store, save) in m.take_saves() {
        let (kept, save) = (save.kept, save.bytes);
        let (seat, kind, piece) = match store {
            None => {
                user.known.set(true);
                let mut w = user.world.get();
                let piece = w.next(m.world(), save);
                user.world.set(w);
                (via, STORE_WORLD, piece)
            }
            Some(name) => {
                let Some(&b) = mine.iter().find(|&&b| bots[b].spec.name == name) else { continue };
                let b = &mut bots[b];
                (b.seat.id, STORE_BOT, b.streamed.next(m.bot(&name).expect("a store saved"), save))
            }
        };
        match piece {
            Piece::Whole(bytes) => to.memory(seat, kind, PART_BASE, kept, &bytes),
            Piece::Log(bytes) => to.memory(seat, kind, PART_LOG, kept, &bytes),
        }
    }
}

/// The bot faulted, `why`: it leaves.
fn fault(b: &mut Bot, tick: u32, report: &mut Report, why: String) {
    if b.fault.is_none() {
        b.fault = Some(format!("tick {tick}: {why}"));
        report.faults += 1;
    }
    leave(b, tick);
}

/// What a panic said.
pub fn panic_text(p: &Box<dyn std::any::Any + Send>) -> String {
    p.downcast_ref::<&str>().map(|s| s.to_string()).or_else(|| p.downcast_ref::<String>().cloned()).unwrap_or_default()
}

/// A host for showing values alone: a handle shows its kind, which is all `Machine::show` asks.
pub struct Shower;

impl bot_lang::Host for Shower {
    type Packet = Packet;

    fn kind_name(&self, kind: u8) -> &str {
        crate::host::KINDS[kind as usize]
    }

    fn thing_kind(&self, kind: u8) -> Option<u16> {
        crate::host::thing_kind(kind)
    }

    fn bot(
        &mut self,
        _: &mut bot_lang::Cx<Packet>,
        _: bot_lang::api::Name,
        _: Option<&[bot_lang::Value<Packet>]>,
    ) -> bot_lang::Value<Packet> {
        bot_lang::Value::Undef
    }

    fn member(
        &mut self,
        _: &mut bot_lang::Cx<Packet>,
        _: u8,
        _: u64,
        _: bot_lang::api::Name,
        _: Option<&[bot_lang::Value<Packet>]>,
    ) -> bot_lang::Value<Packet> {
        bot_lang::Value::Undef
    }

    fn command(
        &mut self,
        cx: &mut bot_lang::Cx<Packet>,
        _: bot_lang::api::Command,
        _: &[bot_lang::Value<Packet>],
    ) -> bot_lang::Made<Packet> {
        bot_lang::Made::Fault(cx.text(""))
    }

    fn compare(
        &mut self,
        _: &mut bot_lang::Cx<Packet>,
        _: Option<(u8, u64)>,
        _: bot_lang::api::Name,
        _: &[bot_lang::Value<Packet>],
        _: bot_lang::api::CompareOp,
        _: f64,
    ) -> Option<bool> {
        None
    }

    fn def(&mut self, _: &mut bot_lang::Cx<Packet>, _: u8, _: i32, _: bot_lang::api::Name) -> bot_lang::Value<Packet> {
        bot_lang::Value::Undef
    }

    fn lookup(
        &mut self,
        cx: &mut bot_lang::Cx<Packet>,
        _: u8,
        _: bool,
        _: &bot_lang::Value<Packet>,
    ) -> Result<bot_lang::Value<Packet>, bot_lang::Value<Packet>> {
        Err(cx.text(""))
    }

    fn lacks(&mut self, _: &mut bot_lang::Cx<Packet>, _: &bot_lang::Value<Packet>) -> Option<bot_lang::Value<Packet>> {
        None
    }
}

/// The bot asks to log out, by the normal rules: the world may refuse it, in a fight.
fn leave(b: &mut Bot, tick: u32) {
    if b.life == Life::Running {
        b.life = Life::Leaving(tick);
        b.began_leaving = true;
        b.seat.command(Command::Logout);
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    const R: Rates = Rates::LANGUAGE;

    use crate::data::{Defs, Placement};
    use crate::hosted::HostedWorld;
    use crate::link::{
        CLOSED, CLOSED_IDLE, COMMAND, HEARD, IN_WORLD, INTEREST, In, LOGIN_OK, MEMORY, OPEN, OPENED, REFUSED, STATUS,
        STORE_END, SeatTick,
    };
    use bot_lang::interest;

    /// On a world of hosted-family channels (`ChannelWorld`, D5): the tables hold what some seat's client holds, and
    /// each seat sees and is handed what its own client holds alone. Seat 1's client holds NPC 4, seat 2's NPC 5; a
    /// ground item lies in seat 2's view alone.
    #[test]
    fn a_channel_seat_sees_only_what_its_own_client_holds() {
        use crate::World as _;
        use fastrsc_engine_link::view::{AddedNpc, GroundItem, ItemOp, Npcs, View as Shown};
        let realm = realm();
        let mut w = crate::channel::ChannelWorld::new(realm);
        let records = |views: &[Shown]| {
            let mut o = fastrsc_engine_link::Out::default();
            for v in views {
                v.write(&mut o);
            }
            o.0
        };
        let npc = |index, dx| {
            Shown::Npcs(Npcs { known: vec![], added: vec![AddedNpc { index, dx, dy: 0, sprite: 0, id: 1 }] })
        };
        let item = Shown::Items(vec![GroundItem { op: ItemOp::Added, id: 10, dx: 0, dy: 1, noted: false }]);
        let mut seats = vec![in_world(1, records(&[npc(4, 1)])), in_world(2, records(&[npc(5, 2), item]))];
        assert!(w.ended(5, &mut seats).is_empty());
        assert!(seats.iter().all(|s| s.records.is_empty()), "the VIEW records taken from the seats' records");
        let mut npcs = Vec::new();
        w.tables().mobs_in_range(true, 10, 10, |m| npcs.push(m.index));
        npcs.sort_unstable();
        assert_eq!(npcs, vec![4, 5], "the NPCs some seat's client holds");
        let mut seat = HostedSeat::new(&realm.map, 1, 640);
        seat.tick(&seats[0], 5).unwrap();
        Sees::see(&w, &mut seat);
        assert_eq!(seat.seen.npc_set, vec![4]);
        let mut view = View::default();
        Sees::fill(&w, &mut seat, w.tick(), &mut view);
        assert_eq!(view.npcs.iter().map(|m| m.index).collect::<Vec<_>>(), vec![4], "its own client's NPC alone");
        assert!(view.ground.is_empty(), "no ground item its client does not hold: {:?}", view.ground);
        let mut other = HostedSeat::new(&realm.map, 2, 640);
        other.tick(&seats[1], 5).unwrap();
        Sees::see(&w, &mut other);
        Sees::fill(&w, &mut other, w.tick(), &mut view);
        assert_eq!(view.npcs.iter().map(|m| m.index).collect::<Vec<_>>(), vec![5]);
        assert_eq!(view.ground.len(), 1, "the item its client holds");
    }

    /// A realm of an open 64 by 64 map: no bot of these tests walks.
    pub(crate) fn realm() -> &'static Realm<'static> {
        static REALM: std::sync::OnceLock<&'static Realm<'static>> = std::sync::OnceLock::new();
        REALM.get_or_init(|| made_realm(0, &[], false))
    }

    /// The open map but for the steps out of (10, 10) toward x + 1 and y - 1, where every NPC blocks a player.
    fn walled_realm() -> &'static Realm<'static> {
        static REALM: std::sync::OnceLock<&'static Realm<'static>> = std::sync::OnceLock::new();
        REALM.get_or_init(|| made_realm(4, &[(10, 10, 4), (10, 10, 1)], false))
    }

    /// The open map with Kimchi's defs: its quick-trade keepers' `Trade` command.
    fn kimchi_realm() -> &'static Realm<'static> {
        static REALM: std::sync::OnceLock<&'static Realm<'static>> = std::sync::OnceLock::new();
        REALM.get_or_init(|| made_realm(0, &[], true))
    }

    /// A 64 by 64 map, every step on it but `cut`'s (x, y, direction), its NPCs blocking by `npc_blocking`, with
    /// Kimchi's defs or Radium's.
    fn made_realm(npc_blocking: u32, cut: &[(u32, u32, usize)], kimchi: bool) -> &'static Realm<'static> {
        banked_realm(npc_blocking, cut, kimchi, None)
    }

    /// The open map with a bank, Kimchi's (its equipment tab) or Radium's: a chest at (40, 40), that opens it.
    fn bank_realm(kimchi: bool) -> &'static Realm<'static> {
        static RADIUM: std::sync::OnceLock<&'static Realm<'static>> = std::sync::OnceLock::new();
        static KIMCHI: std::sync::OnceLock<&'static Realm<'static>> = std::sync::OnceLock::new();
        (if kimchi { &KIMCHI } else { &RADIUM }).get_or_init(|| banked_realm(0, &[], kimchi, Some((40, 40))))
    }

    /// As `made_realm`, with a bank whose chest stands at `bank`, if any; with one, Kimchi's has its equipment tab.
    fn banked_realm(
        npc_blocking: u32,
        cut: &[(u32, u32, usize)],
        kimchi: bool,
        bank: Option<(u32, u32)>,
    ) -> &'static Realm<'static> {
        {
            let (w, h) = (64u32, 64u32);
            let n = (w * h) as usize;
            // Every step within the map, as walk's own tests' open map has it.
            let mut steps = vec![0u8; n];
            for y in 0..h as i32 {
                for x in 0..w as i32 {
                    for d in 0..8 {
                        let (nx, ny) = (x + crate::walker::world::DX[d], y + crate::walker::world::DY[d]);
                        if nx >= 0 && ny >= 0 && nx < w as i32 && ny < h as i32 {
                            steps[(y as u32 * w + x as u32) as usize] |= 1 << d;
                        }
                    }
                }
            }
            for &(x, y, d) in cut {
                steps[(y * w + x) as usize] &= !(1 << d);
            }
            let input = bot_inputs::Input {
                width: w,
                height: h,
                floor_height: h,
                steps: steps.clone(),
                reach: steps.repeat(3),
                mask: vec![0; n],
                loc_mask: vec![0; n],
                banks: bank.into_iter().collect(),
                openers: bank
                    .map(|chest| bot_inputs::Opener { chest: Some(chest), staff: Vec::new() })
                    .into_iter()
                    .collect(),
                ..Default::default()
            };
            let world = crate::walker::of_input(input);
            let defs = Defs::load(include_str!("../../../web/frontend/src/lab/bots/gamedata/defs.ts"), kimchi);
            let rules = format!(
                "version	3
rules	640	1	0	{npc_blocking}	{}	120	648	500	1	0
",
                (kimchi && bank.is_some()) as u8
            );
            let place = Placement::parse(&rules).expect("a placement");
            Box::leak(Box::new(Realm::new(world, defs, place)))
        }
    }

    fn program(src: &str) -> Arc<Program> {
        let mut files = bot_lang_compile::Files::new();
        files.insert("main.ts".into(), format!("export const scriptConfig: ScriptConfig = {{}};\n{src}"));
        let c = bot_lang_compile::compile(&files, "main.ts").unwrap_or_else(|e| panic!("{e:?}"));
        Arc::new(Program::load(&c.ir_json()).expect("a program"))
    }

    fn spec(id: u64, user: &str, name: &str, program: &Arc<Program>) -> Spec {
        Spec {
            id,
            user: user.into(),
            name: name.into(),
            token: format!("token of {name}"),
            program: program.clone(),
            mine: Vec::new(),
        }
    }

    /// A fleet of the worlds' own bots, as fastrsc-hosted's link mode makes it.
    fn link_fleet() -> Fleet<'static> {
        let mut f = Fleet::new(realm(), 3, 1);
        f.reports = true;
        f
    }

    /// A tick of the world with `controls` and nothing else; the entries of the frames the fleet made, by kind and seat.
    fn world_tick(f: &mut Fleet<'static>, n: u32, controls: Vec<Control>) -> Vec<(u8, u32)> {
        seats_tick(f, n, Vec::new(), controls).into_iter().map(|(kind, seat, _)| (kind, seat)).collect()
    }

    /// A tick of the world with `seats` and `controls`; the entries of the frames the fleet made, with their bodies.
    fn seats_tick(
        f: &mut Fleet<'static>,
        n: u32,
        seats: Vec<SeatTick>,
        controls: Vec<Control>,
    ) -> Vec<(u8, u32, Vec<u8>)> {
        mirrored_tick(f, n, HostedWorld::new(realm()), seats, controls)
    }

    /// A tick of `world` with `seats` and `controls`; the entries of the frames the fleet made, with their bodies.
    fn mirrored_tick(
        f: &mut Fleet<'static>,
        n: u32,
        world: HostedWorld<'static, 'static>,
        seats: Vec<SeatTick>,
        controls: Vec<Control>,
    ) -> Vec<(u8, u32, Vec<u8>)> {
        let t = Tick { world: 3, tick: n, seats, controls, section: None };
        let mut frames = Vec::new();
        let mut clock = || 0;
        f.tick(&t, &world, None, &mut clock, false, &mut |b| frames.push(b));
        let mut entries = Vec::new();
        for b in frames {
            let b = b.encode();
            let mut i = In::new(&b[5..]);
            assert_eq!(i.u16().expect("a world"), 3);
            assert_eq!(i.u32().expect("a join"), f.commands.join(), "the frame of the fleet's join of the world");
            for _ in 0..i.u32().expect("a count") {
                let (kind, seat) = (i.u8().expect("a kind"), i.u32().expect("a seat"));
                let len = i.u16().expect("a length") as usize;
                entries.push((kind, seat, i.bytes(len).expect("a body").to_vec()));
            }
        }
        entries
    }

    /// Seat `seat` in the world with `records`.
    fn in_world(seat: u32, records: Vec<u8>) -> SeatTick {
        SeatTick { seat, flags: IN_WORLD, index: seat as u16, x: 10, y: 10, records }
    }

    /// A MEMORY record of the world's: `bytes` of `store`'s base, whole.
    fn memory_record(store: u8, bytes: &[u8]) -> Vec<u8> {
        let mut r = Vec::new();
        r.extend_from_slice(&((3 + 3 + bytes.len()) as u16).to_be_bytes());
        r.extend_from_slice(&[crate::link::Record::MEMORY, store, PART_BASE, 1]);
        r.extend_from_slice(bytes);
        r
    }

    fn closed(seat: u32) -> Control {
        Control { kind: CLOSED, seat, code: CLOSED_LOGOUT }
    }

    /// Tick `n` of a world whose mirror holds the players of `seats` alone, each at (10, 10): bots run on it.
    fn mirrored(n: u32, seats: &[u32]) -> HostedWorld<'static, 'static> {
        let mut w = HostedWorld::new(realm());
        w.mirror.tick = Some(n);
        for &s in seats {
            let p = crate::link::world::Player { name: format!("p{s}"), x: 10, y: 10, ..Default::default() };
            w.mirror.players.insert(s as u16, p);
        }
        w.ended(n, None).expect("no section");
        w
    }

    /// A fleet that parks, as the lab's, whose runs say why they ran.
    fn parking_fleet() -> Fleet<'static> {
        let mut f = Fleet::new(realm(), 3, 1);
        f.park = true;
        f.shard.trace = true;
        f
    }

    /// The bot on seat `seat`'s `main.ts#ticks`.
    fn ticks_of(f: &Fleet<'static>, seat: u32) -> String {
        let v: serde_json::Value =
            serde_json::from_str(&f.variables(seat, usize::MAX).expect("started")).expect("JSON");
        v["main.ts#ticks"].as_str().expect("ticks").to_owned()
    }

    /// The STATUS entries of `entries`: each one's state, end, code and why.
    fn statuses(entries: &[(u8, u32, Vec<u8>)]) -> Vec<(u8, u8, u8, String)> {
        entries
            .iter()
            .filter(|e| e.0 == STATUS)
            .map(|e| {
                let mut i = In::new(&e.2);
                i.u64().expect("a bot");
                let (state, end, code) = (i.u8().expect("a state"), i.u8().expect("an end"), i.u8().expect("a code"));
                (state, end, code, i.str().expect("a why").to_owned())
            })
            .collect()
    }

    const COUNTS: &str = "let ticks = 0;\nexport function onTick(): Action { ticks += 1; return idle(); }\n";

    #[test]
    fn a_bot_the_world_logs_out_is_parked_its_script_kept_and_run_again_logs_in_and_runs_on_from_its_variables() {
        let counts = program(COUNTS);
        let mut f = parking_fleet();
        let opened = Control { kind: OPENED, seat: 1, code: LOGIN_OK };
        f.run(1, spec(10, "u", "alice", &counts));
        assert_eq!(world_tick(&mut f, 1, Vec::new()), [(OPEN, 1)]);
        mirrored_tick(&mut f, 2, mirrored(2, &[1]), vec![in_world(1, Vec::new())], vec![opened]);
        mirrored_tick(&mut f, 3, mirrored(3, &[1]), vec![in_world(1, Vec::new())], Vec::new());
        assert_eq!(f.bot(1).and_then(|b| b.last.as_ref()?.why.clone()).as_deref(), Some("variables"));
        assert_eq!(ticks_of(&f, 1), "2");

        // Idle too long: the world closes its seat, and its script is kept as it stood.
        let idle = Control { kind: CLOSED, seat: 1, code: CLOSED_IDLE };
        mirrored_tick(&mut f, 4, mirrored(4, &[]), Vec::new(), vec![idle]);
        assert_eq!(f.bot(1).map(|b| b.life.clone()), Some(Life::Parked(Parked::Closed(CLOSED_IDLE))));
        assert_eq!(Parked::Closed(CLOSED_IDLE).to_string(), "logged out: idle");
        for n in 5..8 {
            assert!(
                mirrored_tick(&mut f, n, mirrored(n, &[]), Vec::new(), Vec::new()).is_empty(),
                "parked: nothing sent"
            );
        }
        assert!(f.prune().is_empty(), "a parked bot and its user are kept");
        assert_eq!(ticks_of(&f, 1), "2", "its variables kept");

        // Run again, with its next token: it logs in on its seat, and its script runs on from the tick its login is in.
        let mut again = spec(10, "u", "alice", &counts);
        again.token = "a new token".into();
        assert!(!f.run(9, again), "no new bot: the parked one logs in again");
        assert_eq!(f.bot(1).map(|b| b.life.clone()), Some(Life::New));
        assert_eq!(world_tick(&mut f, 8, Vec::new()), [(OPEN, 1)], "on its own seat");
        assert_eq!(f.bot(1).expect("its seat").spec.token, "a new token");
        mirrored_tick(&mut f, 9, mirrored(9, &[1]), vec![in_world(1, Vec::new())], vec![opened]);
        let b = f.bot(1).expect("its seat");
        assert_eq!(b.life, Life::Running);
        assert_eq!(b.last.as_ref().and_then(|r| r.why.as_deref()), Some("logged in"), "woken by its login");
        assert_eq!(ticks_of(&f, 1), "3", "counting on from where it stood");
        mirrored_tick(&mut f, 10, mirrored(10, &[1]), vec![in_world(1, Vec::new())], Vec::new());
        assert_eq!(ticks_of(&f, 1), "4");

        // Its own logout parks it too; a stop lets it go.
        mirrored_tick(&mut f, 11, mirrored(11, &[]), Vec::new(), vec![closed(1)]);
        assert_eq!(f.bot(1).map(|b| b.life.clone()), Some(Life::Parked(Parked::Closed(CLOSED_LOGOUT))));
        f.stop(10);
        assert_eq!(f.bot(1).map(|b| b.life.clone()), Some(Life::Gone(Gone::Closed(CLOSED_LOGOUT))));
        assert_eq!(f.prune(), ["u"], "let go of, and its user with it");
    }

    #[test]
    fn a_kept_bot_logged_in_again_waits_for_its_memory_from_the_world_and_keeps_its_own() {
        let counts = program(COUNTS);
        let mut f = parking_fleet();
        f.persist = true;
        let opened = Control { kind: OPENED, seat: 1, code: LOGIN_OK };
        let end = || memory_record(STORE_END, &[]);
        f.run(1, spec(10, "u", "alice", &counts));
        world_tick(&mut f, 1, Vec::new());
        mirrored_tick(&mut f, 2, mirrored(2, &[1]), vec![in_world(1, end())], vec![opened]);
        assert_eq!(ticks_of(&f, 1), "1");
        mirrored_tick(
            &mut f,
            3,
            mirrored(3, &[]),
            Vec::new(),
            vec![Control { kind: CLOSED, seat: 1, code: CLOSED_IDLE }],
        );
        f.run(2, spec(10, "u", "alice", &counts));
        world_tick(&mut f, 4, Vec::new());
        let entries = mirrored_tick(&mut f, 5, mirrored(5, &[1]), vec![in_world(1, Vec::new())], vec![opened]);
        assert_eq!(ticks_of(&f, 1), "1", "not run before the world's memory came");
        assert!(!entries.iter().any(|e| e.0 == MEMORY), "nothing of its memory sent before");
        let mut records = memory_record(STORE_BOT, &[]);
        records.extend(end());
        mirrored_tick(&mut f, 6, mirrored(6, &[1]), vec![in_world(1, records)], Vec::new());
        assert_eq!(ticks_of(&f, 1), "2", "run on, its own memory kept");
    }

    #[test]
    fn a_parked_bot_whose_login_again_is_refused_stays_parked_and_one_run_with_a_new_program_starts_afresh() {
        let counts = program(COUNTS);
        let mut f = parking_fleet();
        let opened = Control { kind: OPENED, seat: 1, code: LOGIN_OK };
        f.run(1, spec(10, "u", "alice", &counts));
        world_tick(&mut f, 1, Vec::new());
        mirrored_tick(&mut f, 2, mirrored(2, &[1]), vec![in_world(1, Vec::new())], vec![opened]);
        mirrored_tick(
            &mut f,
            3,
            mirrored(3, &[]),
            Vec::new(),
            vec![Control { kind: CLOSED, seat: 1, code: CLOSED_IDLE }],
        );
        f.run(2, spec(10, "u", "alice", &counts));
        world_tick(&mut f, 4, Vec::new());
        world_tick(&mut f, 5, vec![Control { kind: REFUSED, seat: 1, code: 4 }]);
        assert_eq!(f.bot(1).map(|b| b.life.clone()), Some(Life::Parked(Parked::Refused(4))), "parked still");
        assert_eq!(Parked::Refused(4).to_string(), "login refused: answer 4");
        assert!(f.prune().is_empty());
        assert_eq!(ticks_of(&f, 1), "1", "its variables kept");
        // Run again: this time in.
        f.run(3, spec(10, "u", "alice", &counts));
        world_tick(&mut f, 6, Vec::new());
        mirrored_tick(&mut f, 7, mirrored(7, &[1]), vec![in_world(1, Vec::new())], vec![opened]);
        assert_eq!(ticks_of(&f, 1), "2");

        // A new program: the parked script let go of, and the bot started afresh on a seat of its own.
        mirrored_tick(
            &mut f,
            8,
            mirrored(8, &[]),
            Vec::new(),
            vec![Control { kind: CLOSED, seat: 1, code: CLOSED_IDLE }],
        );
        let other = program("let ticks = 100;\nexport function onTick(): Action { ticks += 1; return idle(); }\n");
        assert!(f.run(4, spec(10, "u", "alice", &other)), "added afresh");
        assert!(matches!(f.bot(1).map(|b| b.life.clone()), Some(Life::Gone(_))));
        assert_eq!(f.bot(4).map(|b| b.life.clone()), Some(Life::New));
        assert_eq!(f.alive(10).map(|b| b.seat.id), Some(4));

        // A first login refused is no parking: its seat is gone.
        let mut g = parking_fleet();
        g.run(1, spec(11, "v", "bob", &counts));
        world_tick(&mut g, 1, Vec::new());
        world_tick(&mut g, 2, vec![Control { kind: REFUSED, seat: 1, code: 4 }]);
        assert_eq!(g.bot(1).map(|b| b.life.clone()), Some(Life::Gone(Gone::Refused(4))));
    }

    /// With no bucket (the self-hosted engine's), a tick may take many ticks' earnings, and only one past
    /// `unbudgeted`'s ceiling is a runaway: the bot faults, told so, never a tick stopped at its limit and sat out.
    #[test]
    fn an_unbudgeted_fleets_heavy_tick_runs_and_only_a_runaway_faults() {
        let heavy = program(
            "let total = 0;\nexport function onTick(): Action {\n    let s = 0;\n    \
             let i = 0;\n    while (i < 20000) { s += i; i += 1; }\n    total = s;\n    return idle();\n}\n",
        );
        let endless = program("export function onTick(): Action {\n    while (true) {}\n    return idle();\n}\n");
        let mut f = link_fleet();
        f.unbudgeted = true;
        f.run(1, spec(10, "u", "alice", &heavy));
        f.run(2, spec(11, "u", "bob", &endless));
        world_tick(&mut f, 1, Vec::new());
        let opened = |seat| Control { kind: OPENED, seat, code: LOGIN_OK };
        let both = || vec![in_world(1, Vec::new()), in_world(2, Vec::new())];
        mirrored_tick(&mut f, 2, mirrored(2, &[1, 2]), both(), vec![opened(1), opened(2)]);
        for n in 3..6 {
            mirrored_tick(&mut f, n, mirrored(n, &[1, 2]), both(), Vec::new());
        }
        let alice = f.bot(1).expect("alice");
        assert!(alice.fault.is_none() && alice.life == Life::Running, "{:?} {:?}", alice.fault, alice.life);
        assert!(alice.ran >= 3, "never sat out: {}", alice.ran);
        let bob = f.bot(2).expect("bob");
        assert!(
            bob.fault.as_deref().is_some_and(|f| f.ends_with(bot_lang::api::RUNAWAY_UNBUDGETED)),
            "{:?}",
            bob.fault
        );
    }

    /// A script that spends `cpu` units each tick, in a fleet with no bucket or the hosted one; the bot after its login
    /// and `ticks` more of the world.
    fn spending(unbudgeted: bool, cpu: u64, ticks: u32) -> (Option<String>, Life, u64) {
        let spends = program(&format!(
            "export function onTick(): Action {{\n    while (bot.cpu.used() < {cpu}) {{}}\n    return idle();\n}}\n"
        ));
        let mut f = link_fleet();
        f.unbudgeted = unbudgeted;
        f.run(1, spec(10, "u", "alice", &spends));
        world_tick(&mut f, 1, Vec::new());
        let opened = Control { kind: OPENED, seat: 1, code: LOGIN_OK };
        mirrored_tick(&mut f, 2, mirrored(2, &[1]), vec![in_world(1, Vec::new())], vec![opened]);
        for n in 3..3 + ticks {
            mirrored_tick(&mut f, n, mirrored(n, &[1]), vec![in_world(1, Vec::new())], Vec::new());
        }
        let b = f.bot(1).expect("alice");
        (b.fault.clone(), b.life.clone(), b.ran)
    }

    /// A tick of 100 ms of the reference machine's core runs on the player's machine, tick after tick, and is a runaway
    /// hosted, past its bucket.
    #[test]
    fn a_tick_of_100_ms_runs_on_the_players_machine_and_is_stopped_hosted() {
        let ms_100 = 100 * 1_000_000 * 1000 / 336;
        let (fault, life, ran) = spending(true, ms_100, 3);
        assert!(fault.is_none() && life == Life::Running, "{fault:?} {life:?}");
        assert!(ran >= 3, "every tick ran: {ran}");
        let (fault, _, _) = spending(false, ms_100, 12);
        assert!(fault.as_deref().is_some_and(|f| f.ends_with(bot_lang::api::RUNAWAY)), "{fault:?}");
    }

    /// On the player's machine a tick may take one and a half of the world's ticks: 1.4 of them run, 1.6 are a runaway.
    #[test]
    fn a_tick_past_one_and_a_half_of_the_worlds_ticks_is_stopped_on_the_players_machine() {
        let tick_ms = realm().place.rules.tick_ms as u64;
        let of_ticks = |tenths: u64| tick_ms * tenths * 100_000 * 1000 / 336;
        let (fault, life, ran) = spending(true, of_ticks(14), 1);
        assert!(fault.is_none() && life == Life::Running && ran >= 1, "{fault:?} {life:?} {ran}");
        let (fault, _, _) = spending(true, of_ticks(16), 1);
        assert!(fault.as_deref().is_some_and(|f| f.ends_with(bot_lang::api::RUNAWAY_UNBUDGETED)), "{fault:?}");
    }

    #[test]
    fn a_hosted_bot_the_world_logs_out_stops_told_why_and_a_run_of_it_starts_afresh() {
        let counts = program(COUNTS);
        let mut f = link_fleet();
        f.shard.trace = true;
        let opened = Control { kind: OPENED, seat: 1, code: LOGIN_OK };
        f.run(1, spec(10, "u", "alice", &counts));
        world_tick(&mut f, 1, Vec::new());
        mirrored_tick(&mut f, 2, mirrored(2, &[1]), vec![in_world(1, Vec::new())], vec![opened]);
        mirrored_tick(&mut f, 3, mirrored(3, &[1]), vec![in_world(1, Vec::new())], Vec::new());
        assert_eq!(ticks_of(&f, 1), "2");

        // Idle too long: the world closes its seat, and the bot stops, its script gone.
        let idle = Control { kind: CLOSED, seat: 1, code: CLOSED_IDLE };
        let entries = mirrored_tick(&mut f, 4, mirrored(4, &[]), Vec::new(), vec![idle]);
        assert_eq!(f.bot(1).map(|b| b.life.clone()), Some(Life::Gone(Gone::Closed(CLOSED_IDLE))));
        assert_eq!(statuses(&entries), [(STATE_STOPPED, END_CLOSED, CLOSED_IDLE, "logged out: idle".to_owned())]);
        assert_eq!(f.prune(), ["u"], "let go of once told, and its user with it");

        // Run again: a bot afresh on the seat given, its variables from their start.
        assert!(f.run(2, spec(10, "u", "alice", &counts)), "added afresh");
        assert!(world_tick(&mut f, 5, Vec::new()).contains(&(OPEN, 2)), "opened on its new seat");
        let opened = Control { kind: OPENED, seat: 2, code: LOGIN_OK };
        mirrored_tick(&mut f, 6, mirrored(6, &[2]), vec![in_world(2, Vec::new())], vec![opened]);
        assert_eq!(f.bot(2).and_then(|b| b.last.as_ref()?.why.clone()).as_deref(), Some("start"));
        assert_eq!(ticks_of(&f, 2), "1", "counting from its start");
    }

    #[test]
    fn a_run_adds_a_bot_once_and_a_run_of_it_again_edits_it_or_takes_its_new_token() {
        let (idle, npcs) = (
            program("export function onTick(): Action { return idle(); }\n"),
            program("export function onTick(): Action { return bot.npcs().length > 0 ? idle() : idle(); }\n"),
        );
        let mut f = link_fleet();
        assert!(f.run(1, spec(10, "u", "alice", &idle)), "a new bot is added");
        assert!(!f.run(2, spec(10, "u", "alice", &idle)), "the same bot asked for again: no second seat");
        assert_eq!(f.bots.len(), 1);
        assert_eq!(world_tick(&mut f, 1, Vec::new()), [(OPEN, 1)]);
        let mut again = spec(10, "u", "alice", &idle);
        again.token = "a new token".into();
        assert!(!f.run(3, again));
        assert_eq!(f.bot(1).expect("its seat").spec.token, "a new token", "a new generation's token taken");
        assert!(Arc::ptr_eq(&f.bot(1).expect("its seat").spec.program, &idle));
        assert!(!f.run(3, spec(10, "u", "alice", &npcs)));
        let b = f.bot(1).expect("its seat");
        assert!(Arc::ptr_eq(&b.spec.program, &npcs), "a new program runs from its next tick");
        assert_eq!(b.seat.interests, npcs.interests());
        assert!(world_tick(&mut f, 2, Vec::new()).contains(&(INTEREST, 1)), "the world told what it cares about now");
        assert!(f.run(4, spec(11, "u", "bob", &idle)), "another bot of the user");
        assert_eq!(f.users().count(), 1, "one user");
    }

    #[test]
    fn a_stop_logs_its_bot_out_and_one_asked_for_while_it_leaves_runs_again_on_a_new_seat_once_it_is_gone() {
        let idle = program("export function onTick(): Action { return idle(); }\n");
        let mut f = link_fleet();
        f.run(1, spec(10, "u", "alice", &idle));
        world_tick(&mut f, 1, Vec::new());
        f.stop(10);
        assert!(matches!(f.bot(1).expect("its seat").life, Life::Leaving(_)), "it logs out by the normal rules");
        f.stop(99);
        assert!(!f.run(2, spec(10, "u", "alice", &idle)), "asked for again while it leaves: it waits");
        assert_eq!(f.size(), 2, "the bot leaving, and the one waiting for its seat to go");
        assert!(f.prune().is_empty(), "nothing gone yet");
        assert!(f.bot(2).is_none());
        let entries = world_tick(&mut f, 2, vec![closed(1)]);
        assert!(entries.contains(&(STATUS, 1)), "the world told it stopped");
        assert!(f.prune().is_empty(), "the user stays: their bot is back");
        assert!(f.bot(1).is_none(), "the seat gone, its bot dropped");
        assert_eq!(f.bot(2).map(|b| b.life.clone()), Some(Life::New), "the bot asked for again, on its new seat");
        assert_eq!(f.size(), 1);
        // One asked for again and stopped before its old seat went never comes back.
        f.stop(10);
        f.run(3, spec(10, "u", "alice", &idle));
        f.stop(10);
        world_tick(&mut f, 3, vec![closed(2)]);
        assert_eq!(f.prune(), ["u"]);
        assert_eq!(f.size(), 0);
    }

    #[test]
    fn a_prune_drops_the_bots_gone_once_told_keeping_the_others_order_and_seats_and_each_user_with_no_bot_left() {
        let idle = program("export function onTick(): Action { return idle(); }\n");
        let mut f = link_fleet();
        for (i, (user, name)) in [("u", "a"), ("v", "b"), ("u", "c"), ("w", "d"), ("v", "e")].into_iter().enumerate() {
            f.run(i as u32 + 1, spec(100 + i as u64, user, name, &idle));
        }
        world_tick(&mut f, 1, Vec::new());
        // Seat 2 (v's b) and 4 (w's d) close; the STATUS of each goes with the tick that saw it.
        f.bots[1].life = Life::Gone(Gone::Closed(CLOSED_LOGOUT));
        assert!(f.prune().is_empty(), "a bot gone whose STATUS has not gone yet is kept");
        let entries = world_tick(&mut f, 2, vec![closed(4)]);
        assert!(entries.contains(&(STATUS, 2)) && entries.contains(&(STATUS, 4)));
        assert_eq!(f.prune(), ["w"], "w had d alone; v keeps e");
        let names: Vec<&str> = f.bots.iter().map(|b| b.spec.name.as_str()).collect();
        assert_eq!(names, ["a", "c", "e"], "the others in their order");
        for (seat, name) in [(1, "a"), (3, "c"), (5, "e")] {
            assert_eq!(f.bot(seat).map(|b| b.spec.name.as_str()), Some(name), "each seat its bot still");
        }
        assert_eq!(f.users().collect::<Vec<_>>(), ["u", "v"]);
        assert_eq!(f.orders, [vec![0, 1], vec![2]], "each user's bots by their new places");
        // A bot of the engine's own list (no world's number) is never held for a STATUS.
        let mut own = link_fleet();
        own.add(1, spec(0, "x", "f", &idle));
        own.bots[0].life = Life::Gone(Gone::Detached);
        assert_eq!(own.prune(), ["x"]);
        // Users come and go for good: the fleet holds those with bots alone.
        let mut f = link_fleet();
        for i in 0..2_000u32 {
            f.run(i + 1, spec(1_000 + i as u64, &format!("user {i}"), &format!("bot {i}"), &idle));
            world_tick(&mut f, 2 * i, Vec::new());
            world_tick(&mut f, 2 * i + 1, vec![closed(i + 1)]);
            assert_eq!(f.prune(), [format!("user {i}")]);
        }
        assert_eq!((f.size(), f.users().count(), f.user_of.len()), (0, 0, 0));
    }

    #[test]
    fn a_users_memory_is_dropped_with_their_last_bot_once_its_last_save_went_and_their_next_bot_loads_it_again() {
        let idle = program("export function onTick(): Action { return idle(); }\n");
        let users = Arc::new(Users::new());
        let mut f = link_fleet();
        f.persist = true;
        f.users = users.clone();
        let opened = |seat| Control { kind: OPENED, seat, code: LOGIN_OK };
        // A first start: the world kept nothing of the user.
        f.run(1, spec(10, "u", "alice", &idle));
        assert_eq!(users.len(), 1, "held while its bot runs");
        seats_tick(&mut f, 1, Vec::new(), Vec::new());
        seats_tick(&mut f, 2, vec![in_world(1, memory_record(STORE_END, &[]))], vec![opened(1)]);
        assert!(f.bot(1).expect("its seat").loaded);
        // The user's memory changes (on any world), then the bot is stopped between ticks: the change goes to the world
        // with the next tick, before the bot's logout.
        crate::users::tests::put(&*users, "u", "n", 5.0);
        f.stop(10);
        let entries = seats_tick(&mut f, 3, vec![in_world(1, Vec::new())], Vec::new());
        let kinds: Vec<u8> = entries.iter().map(|e| e.0).collect();
        let user = entries.iter().position(|e| e.0 == MEMORY && e.2[0] == STORE_USER).expect("the user's memory sent");
        assert!(user < kinds.iter().position(|&k| k == COMMAND).expect("its logout"), "before its logout: {kinds:?}");
        let kept = entries[user].2[11..].to_vec();
        assert_eq!(&kept[..8], &1u64.to_be_bytes(), "its version first");
        let takes = Kv::from_bytes(&kept[8..]).expect("a memory").bytes() as u64;
        assert_eq!(entries[user].2[3..11], takes.to_be_bytes(), "with what it takes against its cap");
        assert_eq!(users.len(), 1, "kept until its bot is gone and told");
        seats_tick(&mut f, 4, Vec::new(), vec![closed(1)]);
        assert_eq!(f.prune(), ["u"]);
        assert!(users.is_empty(), "nothing held of a user with no bot");
        // Started again: the world sends what it kept, and the bot reads it.
        f.run(2, spec(10, "u", "alice", &idle));
        assert!(users.read("u", 0).is_none(), "empty until the world's comes");
        seats_tick(&mut f, 5, Vec::new(), Vec::new());
        let mut records = memory_record(STORE_USER, &kept);
        records.extend(memory_record(STORE_END, &[]));
        seats_tick(&mut f, 6, vec![in_world(2, records)], vec![opened(2)]);
        let (v, bytes) = users.read("u", 0).expect("loaded");
        assert_eq!(v, 1);
        assert_eq!(Kv::from_bytes(&bytes).expect("a memory").get("n"), Some(&bot_lang::mem::num_bytes(5.0)[..]));
        drop(f);
        assert!(users.is_empty(), "a fleet gone (its world left, the link lost) holds no user");
    }

    /// The MEMORY answers the fleet made since last asked: each one's outcome, version, why and tree.
    fn answers_of(f: &mut Fleet<'static>) -> Vec<(u8, u64, String, serde_json::Value)> {
        f.take_answers()
            .into_iter()
            .map(|b| {
                let b = b.encode();
                assert_eq!(b[4], crate::link::MEMORY_ANSWER);
                let mut i = In::new(&b[5..]);
                let (_, outcome, version, _, _, why) = (
                    i.u32().unwrap(),
                    i.u8().unwrap(),
                    i.u64().unwrap(),
                    i.u32().unwrap(),
                    i.u32().unwrap(),
                    i.str().unwrap(),
                );
                let n = i.u32().unwrap() as usize;
                let tree = i.bytes(n).unwrap();
                let tree =
                    if tree.is_empty() { serde_json::Value::Null } else { serde_json::from_slice(tree).unwrap() };
                (outcome, version, why, tree)
            })
            .collect()
    }

    /// Each part the world is sent of a store carries what the store takes against its cap, which is what the row its
    /// parts make is shown to take: what a store's listing and its page agree on.
    #[test]
    fn each_part_sent_carries_what_its_store_takes_as_its_row_shows() {
        let p = program(
            "let n = 0;
export function onTick(): Action {
    n += 1;
    bot.memory.n = n;
    bot.memory.l = [n, \"t\" + n];
    bot.worldMemory.w = {n: n};
    return idle();
}
",
        );
        let mut f = link_fleet();
        f.persist = true;
        f.users = Arc::new(Users::new());
        f.run(1, spec(10, "u", "alice", &p));
        let tick = |f: &mut Fleet<'static>, n: u32, records: Vec<u8>, controls| {
            mirrored_tick(f, n, mirrored(n, &[1]), vec![in_world(1, records)], controls)
        };
        tick(&mut f, 1, Vec::new(), Vec::new());
        tick(&mut f, 2, memory_record(STORE_END, &[]), vec![Control { kind: OPENED, seat: 1, code: LOGIN_OK }]);
        let mut rows: [(Vec<u8>, Vec<u8>, Option<u64>); 2] = Default::default();
        for n in 3..10 {
            for e in tick(&mut f, n, Vec::new(), Vec::new()) {
                if e.0 != MEMORY {
                    continue;
                }
                let r = &mut rows[usize::from(e.2[0])];
                let bytes = &e.2[11..];
                if e.2[1] == PART_BASE {
                    (r.0, r.1) = (bytes.to_vec(), Vec::new());
                } else {
                    r.1.extend_from_slice(bytes);
                }
                r.2 = Some(u64::from_be_bytes(e.2[3..11].try_into().expect("8 bytes")));
            }
        }
        for (kind, (base, log, kept)) in [Kind::Bot, Kind::World].into_iter().zip(rows) {
            let img = Image::from_parts(&base, &log).expect("a row");
            let shown = memtree::show_image(kind, &img).expect("shown").kept;
            assert!(shown > 0, "{kind:?}");
            assert_eq!(kept, Some(shown), "{kind:?}");
        }
    }

    fn memory_ask(op: u8, store: u8, seat: u32, user: &str, edits: &str) -> MemoryAsk {
        MemoryAsk {
            ask: 1,
            op,
            store,
            world: 3,
            seat,
            user: user.into(),
            character: String::new(),
            base: Vec::new(),
            log: Vec::new(),
            edits: edits.as_bytes().to_vec(),
        }
    }

    /// The field `key` of a store's tree, as its node.
    fn field<'t>(tree: &'t serde_json::Value, key: &str) -> Option<&'t serde_json::Value> {
        tree["items"].as_array()?.iter().find(|p| p[0] == key).map(|p| &p[1])
    }

    #[test]
    fn a_running_bots_store_edited_is_changed_in_place_before_its_turn_and_streamed_as_its_saves_are() {
        use crate::link::{MEMORY_DONE, MEMORY_NOT_HELD, MEMORY_SHOW};
        let p = program(&format!(
            "let held: any = undefined;
export function onTick(): Action {{
    if (held === undefined) {{
        bot.memory.pad = \"{}\";
        bot.memory.o = {{n: -1}};
        held = bot.memory.o;
    }}
    bot.memory.seen = held.n;
    bot.memory.same = bot.memory.o === held;
    return idle();
}}
",
            "p".repeat(400)
        ));
        let users = Arc::new(Users::new());
        let mut f = link_fleet();
        f.persist = true;
        f.users = users.clone();
        f.run(1, spec(10, "u", "alice", &p));
        let tick = |f: &mut Fleet<'static>, n: u32, records: Vec<u8>, controls| {
            mirrored_tick(f, n, mirrored(n, &[1]), vec![in_world(1, records)], controls)
        };
        tick(&mut f, 1, Vec::new(), Vec::new());
        tick(&mut f, 2, memory_record(STORE_END, &[]), vec![Control { kind: OPENED, seat: 1, code: LOGIN_OK }]);
        f.ask(memory_ask(MEMORY_SHOW, STORE_BOT, 1, "u", ""));
        tick(&mut f, 3, Vec::new(), Vec::new());
        let [(outcome, _, _, tree)] = &answers_of(&mut f)[..] else { panic!("one answer") };
        assert_eq!(*outcome, MEMORY_DONE);
        assert_eq!(field(tree, "seen"), Some(&serde_json::json!({"t": "num", "v": -1.0})), "{tree}");

        // The object the script holds, changed where it is: its turn sees the edit through what it holds.
        f.ask(memory_ask(
            MEMORY_EDIT,
            STORE_BOT,
            1,
            "u",
            r#"[{"at":[{"key":"o"},{"key":"n"}],"set":{"t":"num","v":7}},{"at":[{"key":"pad"}],"delete":true}]"#,
        ));
        let entries = tick(&mut f, 4, Vec::new(), Vec::new());
        let parts: Vec<[u8; 2]> =
            entries.iter().filter(|e| e.0 == MEMORY && e.1 == 1).map(|e| [e.2[0], e.2[1]]).collect();
        assert_eq!(parts.first(), Some(&[STORE_BOT, PART_LOG]), "the edit as the log's next part, first: {parts:?}");
        assert!(!parts.contains(&[STORE_BOT, PART_BASE]), "no base: {parts:?}");
        let [(outcome, _, _, tree)] = &answers_of(&mut f)[..] else { panic!("one answer") };
        assert_eq!(*outcome, MEMORY_DONE);
        assert!(field(tree, "pad").is_none());
        f.ask(memory_ask(MEMORY_SHOW, STORE_BOT, 1, "u", ""));
        tick(&mut f, 5, Vec::new(), Vec::new());
        let [(_, _, _, tree)] = &answers_of(&mut f)[..] else { panic!("one answer") };
        assert_eq!(field(tree, "seen"), Some(&serde_json::json!({"t": "num", "v": 7.0})), "its turn saw it: {tree}");
        assert_eq!(field(tree, "same"), Some(&serde_json::json!({"t": "bool", "v": true})), "{tree}");

        // An edit of a key the script writes in the same tick, and of one it does not: the later write stands on the
        // one, the edit on the other; never refused for what changed since the page read it.
        f.ask(memory_ask(
            MEMORY_EDIT,
            STORE_BOT,
            1,
            "u",
            r#"[{"at":[{"key":"seen"}],"set":{"t":"text","v":"edited"}},{"at":[{"key":"e"}],"set":{"t":"num","v":1}}]"#,
        ));
        tick(&mut f, 6, Vec::new(), Vec::new());
        assert_eq!(answers_of(&mut f)[0].0, MEMORY_DONE);
        f.ask(memory_ask(MEMORY_SHOW, STORE_BOT, 1, "u", ""));
        tick(&mut f, 7, Vec::new(), Vec::new());
        let [(_, _, _, tree)] = &answers_of(&mut f)[..] else { panic!("one answer") };
        assert_eq!(field(tree, "seen"), Some(&serde_json::json!({"t": "num", "v": 7.0})), "the script's write: {tree}");
        assert_eq!(field(tree, "e"), Some(&serde_json::json!({"t": "num", "v": 1.0})), "the edit's: {tree}");

        // The world's, by the same seat.
        f.ask(memory_ask(MEMORY_EDIT, STORE_WORLD, 1, "u", r#"[{"at":[{"key":"w"}],"set":{"t":"bool","v":true}}]"#));
        let entries = tick(&mut f, 8, Vec::new(), Vec::new());
        assert!(entries.iter().any(|e| e.0 == MEMORY && e.2[0] == STORE_WORLD), "the world's sent");
        let [(outcome, _, _, tree)] = &answers_of(&mut f)[..] else { panic!("one answer") };
        assert_eq!(*outcome, MEMORY_DONE);
        assert!(field(tree, "w").is_some());

        // The user's: at its keeper, its version moved on, and sent at once.
        f.ask(memory_ask(MEMORY_SHOW, STORE_USER, 1, "u", ""));
        tick(&mut f, 9, Vec::new(), Vec::new());
        let [(_, _, _, tree)] = &answers_of(&mut f)[..] else { panic!("one answer") };
        assert_eq!(tree["sizes"], serde_json::json!([]));
        let before = users.read("u", u64::MAX).map_or(0, |(v, _)| v);
        f.ask(memory_ask(MEMORY_EDIT, STORE_USER, 1, "u", r#"[{"at":[{"key":"k"}],"set":{"t":"num","v":3}}]"#));
        let entries = tick(&mut f, 10, Vec::new(), Vec::new());
        let [(outcome, _, why, tree)] = &answers_of(&mut f)[..] else { panic!("one answer") };
        assert_eq!(*outcome, MEMORY_DONE, "{why}");
        assert!(field(tree, "k").is_some());
        let (v, bytes) = users.read("u", u64::MAX).expect("held");
        assert_eq!(v, before + 1, "its version moved on");
        assert!(Kv::from_bytes(&bytes).expect("a memory").get("k").is_some());
        let sent = entries.iter().find(|e| e.0 == MEMORY && e.2[0] == STORE_USER).expect("the user's sent");
        assert_eq!(&sent.2[11..19], &v.to_be_bytes(), "at its new version");
        assert_eq!(sent.2[3..11], (Kv::from_bytes(&bytes).expect("a memory").bytes() as u64).to_be_bytes());

        // Past a limit: refused, the store as it is.
        f.ask(memory_ask(MEMORY_EDIT, STORE_BOT, 1, "u", r#"[{"at":[{"key":"nope"}],"delete":true}]"#));
        tick(&mut f, 11, Vec::new(), Vec::new());
        let [(outcome, _, why, tree)] = &answers_of(&mut f)[..] else { panic!("one answer") };
        assert_eq!((*outcome, why.as_str()), (MEMORY_REFUSED, "Nothing at \"nope\"."));
        assert!(field(tree, "e").is_some());

        // Not this fleet's: no seat, or another user's.
        f.ask(memory_ask(MEMORY_SHOW, STORE_BOT, 99, "u", ""));
        f.ask(memory_ask(MEMORY_SHOW, STORE_BOT, 1, "v", ""));
        tick(&mut f, 12, Vec::new(), Vec::new());
        let outcomes: Vec<u8> = answers_of(&mut f).iter().map(|a| a.0).collect();
        assert_eq!(outcomes, [MEMORY_NOT_HELD, MEMORY_NOT_HELD]);
    }

    #[test]
    fn many_users_cycling_on_two_worlds_are_each_held_while_a_bot_of_theirs_is_on_either_and_no_longer() {
        let idle = program("export function onTick(): Action { return idle(); }\n");
        let users = Arc::new(Users::new());
        let (mut a, mut b) = (link_fleet(), link_fleet());
        a.users = users.clone();
        b.users = users.clone();
        for i in 0..1_000u32 {
            let (user, seat) = (format!("user {i}"), i + 1);
            a.run(seat, spec(2 * i as u64, &user, &format!("a {i}"), &idle));
            b.run(seat, spec(2 * i as u64 + 1, &user, &format!("b {i}"), &idle));
            world_tick(&mut a, 2 * i, Vec::new());
            world_tick(&mut b, 2 * i, Vec::new());
            world_tick(&mut a, 2 * i + 1, vec![closed(seat)]);
            assert_eq!(a.prune(), std::slice::from_ref(&user));
            assert_eq!(users.len(), 1, "the other world's bot holds them");
            crate::users::tests::put(&*users, &user, "n", 1.0);
            world_tick(&mut b, 2 * i + 1, vec![closed(seat)]);
            assert_eq!(b.prune(), [user]);
            assert!(users.is_empty(), "user {i} gone with their last bot");
        }
    }

    #[test]
    fn a_watched_bot_tells_the_players_chat_it_was_shown_whatever_it_reads_and_an_unwatched_one_nothing() {
        let chat =
            program("export function onTick(): Action { return bot.privateMessages.length > 0 ? idle() : idle(); }\n");
        let deaf = program("export function onTick(): Action { return idle(); }\n");
        assert!(chat.interests() & interest::CHAT != 0 && deaf.interests() & interest::CHAT == 0);
        let mut f = link_fleet();
        f.run(1, spec(10, "u", "alice", &chat));
        f.run(2, spec(11, "u", "bob", &chat));
        f.run(3, spec(12, "u", "carol", &deaf));
        f.run(4, spec(13, "u", "dave", &deaf));
        world_tick(&mut f, 1, Vec::new());
        f.commands.take();
        let said = vec![
            ("hello".to_owned(), "Zed".to_owned(), None),
            ("Welcome".to_owned(), String::new(), Some(4)),
            ("bye".to_owned(), "Ann".to_owned(), None),
        ];
        for b in &mut f.bots {
            b.seat.said = said.clone();
        }
        f.bots[0].watched = true;
        f.bots[2].watched = true;
        f.report(1);
        let frame = f.commands.take().expect("a frame").encode();
        let mut i = In::new(&frame[5..]);
        i.u16().expect("a world");
        i.u32().expect("a join");
        let mut heard = Vec::new();
        for _ in 0..i.u32().expect("a count") {
            let (kind, seat) = (i.u8().expect("a kind"), i.u32().expect("a seat"));
            let len = i.u16().expect("a length") as usize;
            let mut body = In::new(i.bytes(len).expect("a body"));
            if kind == HEARD {
                for _ in 0..body.u8().expect("a count") {
                    heard.push((seat, body.str().expect("a sender"), body.str().expect("a line")));
                }
            }
        }
        let (alice, carol) = (f.bots[0].seat.id, f.bots[2].seat.id);
        let lines = |seat| [(seat, "Zed".to_owned(), "hello".to_owned()), (seat, "Ann".to_owned(), "bye".to_owned())];
        assert_eq!(
            heard,
            [lines(alice), lines(carol)].concat(),
            "each watched bot, of the chat interest or not, the players' lines alone; the unwatched none"
        );
    }

    /// The entries of a frame the fleet made, by kind and seat.
    fn kinds(frame: &ToServer) -> Vec<(u8, u32)> {
        let frame = frame.encode();
        let mut i = In::new(&frame[5..]);
        i.u16().expect("a world");
        i.u32().expect("a join");
        (0..i.u32().expect("a count"))
            .map(|_| {
                let (kind, seat) = (i.u8().expect("a kind"), i.u32().expect("a seat"));
                let len = i.u16().expect("a length") as usize;
                i.bytes(len).expect("a body");
                (kind, seat)
            })
            .collect()
    }

    #[test]
    fn a_bot_taken_up_opens_its_seat_at_once_and_its_next_tick_opens_it_no_more() {
        let idle = program("export function onTick(): Action { return idle(); }\n");
        let mut f = link_fleet();
        assert_eq!(f.open_now(), None, "nothing new");
        f.run(1, spec(10, "u", "alice", &idle));
        let frame = f.open_now().expect("the OPEN's frame, before any tick");
        assert_eq!(kinds(&frame), [(OPEN, 1)]);
        assert_eq!(f.open_now(), None, "opened once");
        assert!(world_tick(&mut f, 1, Vec::new()).iter().all(|e| e.0 != OPEN), "the tick opens it no more");
    }

    /// A page's ask for its bot's variables is the bot's work: what writing them took comes out of its bucket.
    #[test]
    fn a_pages_ask_for_a_bots_variables_is_paid_from_its_bucket() {
        let text = "x".repeat(900);
        let src = format!(
            "let a = \"{text}\";\nlet b = a;\nlet c = a;\nexport function onTick(): Action {{ return idle(); }}\n"
        );
        let held = program(&src);
        let saved = |ask: bool| {
            let mut f = link_fleet();
            f.run(1, spec(10, "u", "alice", &held));
            world_tick(&mut f, 1, Vec::new());
            let opened = Control { kind: OPENED, seat: 1, code: LOGIN_OK };
            mirrored_tick(&mut f, 2, mirrored(2, &[1]), vec![in_world(1, Vec::new())], vec![opened]);
            let asks = if ask { vec![Control { kind: ASK_VARS, seat: 1, code: 0 }] } else { Vec::new() };
            mirrored_tick(&mut f, 3, mirrored(3, &[1]), vec![in_world(1, Vec::new())], asks);
            f.bot(1).expect("its bot").bucket.saved
        };
        let (plain, asked) = (saved(false), saved(true));
        assert!(plain > asked, "{plain} against {asked}");
        let paid = plain - asked;
        assert!(paid >= vars_cost(3, 3 * text.len()) && paid <= vars_cost(3, 3 * (text.len() + 16)), "paid {paid}");
    }

    #[test]
    fn a_watched_running_bot_tells_each_tick_its_turn_what_it_took_and_what_its_bucket_holds() {
        let busy = program(
            "let n = 0;\nexport function onTick(): Action { let i = 0; while (i < 200) { n += i; i += 1; } return idle(); }\n",
        );
        let mut f = link_fleet();
        f.run(1, spec(10, "u", "alice", &busy));
        world_tick(&mut f, 1, Vec::new());
        let opened = Control { kind: OPENED, seat: 1, code: LOGIN_OK };
        let watch = Control { kind: WATCH, seat: 1, code: 1 };
        mirrored_tick(&mut f, 2, mirrored(2, &[1]), vec![in_world(1, Vec::new())], vec![opened, watch]);
        let mut turns = Vec::new();
        for n in 3..6 {
            for (kind, seat, body) in
                mirrored_tick(&mut f, n, mirrored(n, &[1]), vec![in_world(1, Vec::new())], Vec::new())
            {
                if kind == crate::link::CPU {
                    let mut i = In::new(&body);
                    let turn = i.u8().expect("a turn");
                    turns.push((seat, turn, i.u32().expect("taken"), i.u32().expect("a bucket")));
                }
            }
        }
        assert_eq!(turns.len(), 3, "a turn a tick: {turns:?}");
        for (seat, turn, taken, bucket) in turns {
            assert_eq!((seat, turn), (1, TURN_RAN));
            assert!(taken > 0, "it took what its loop cost: {taken}");
            assert!(bucket > 0 && bucket as u64 <= R.carry, "its bucket holds some, at most a full one: {bucket}");
        }
    }

    /// A NOTES entry's body: whether its status came, the status (empty for none), whether its log is whole, and
    /// its log's entries' lines as JSON.
    fn notes_of(body: &[u8]) -> (Option<String>, bool, Vec<String>) {
        let mut i = In::new(body);
        let flags = i.u8().expect("flags");
        let status = (flags & crate::link::NOTES_STATUS != 0).then(|| {
            let len = i.u16().expect("a length") as usize;
            bot_lang::notes::json_status(i.bytes(len).expect("a status"))
        });
        let log = (0..i.u8().expect("a count"))
            .map(|_| {
                let len = i.u16().expect("a length") as usize;
                bot_lang::notes::json_entry(i.bytes(len).expect("an entry"))
            })
            .collect();
        (status, flags & crate::link::NOTES_WHOLE != 0, log)
    }

    #[test]
    fn a_bots_notes_go_only_while_watched_and_only_as_they_change() {
        let noting = program(
            "let n = 0;\nexport function onTick(): Action {\n    n += 1;\n    bot.setStatus(`Phase ${n < 4 ? 1 : 2}`);\n    if (n % 2 === 0) bot.log(`Tick ${n}`);\n    return idle();\n}\n",
        );
        let mut f = link_fleet();
        f.run(1, spec(10, "u", "alice", &noting));
        world_tick(&mut f, 1, Vec::new());
        let opened = Control { kind: OPENED, seat: 1, code: LOGIN_OK };
        let tick = |f: &mut Fleet<'static>, n: u32, controls: Vec<Control>| {
            mirrored_tick(f, n, mirrored(n, &[1]), vec![in_world(1, Vec::new())], controls)
                .into_iter()
                .filter(|e| e.0 == crate::link::NOTES)
                .map(|e| notes_of(&e.2))
                .collect::<Vec<_>>()
        };
        assert_eq!(tick(&mut f, 2, vec![opened]), [], "no one watches it");
        assert_eq!(tick(&mut f, 3, Vec::new()), []);
        let page = Control { kind: WATCH, seat: 1, code: WATCH_PAGE };
        let got = tick(&mut f, 4, vec![page]);
        let status = r#"{"md":true,"lines":[{"t":0,"v":[1]}]}"#;
        assert_eq!(got.len(), 1);
        assert_eq!(got[0].0.as_deref(), Some(status), "its status, whole");
        assert!(got[0].1, "its log whole");
        assert_eq!(got[0].2, [r#"{"tick":3,"md":true,"line":{"t":1,"v":[2]}}"#.to_owned()], "the ring");
        let got = tick(&mut f, 5, Vec::new());
        let phase2 = r#"{"md":true,"lines":[{"t":0,"v":[2]}]}"#;
        let entry = r#"{"tick":5,"md":true,"line":{"t":1,"v":[4]}}"#.to_owned();
        assert_eq!(got, [(Some(phase2.to_owned()), false, vec![entry])], "the status changed, and the entry since");
        assert_eq!(tick(&mut f, 6, Vec::new()), [], "the same status, no entry");
        let list = Control { kind: WATCH, seat: 1, code: WATCH_LIST };
        assert_eq!(tick(&mut f, 7, vec![list]), [(Some(phase2.to_owned()), false, vec![])], "its list: its status");
        assert_eq!(tick(&mut f, 8, Vec::new()), [], "no log to its list");
        let none = Control { kind: WATCH, seat: 1, code: 0 };
        assert_eq!(tick(&mut f, 9, vec![none]), []);
        let both = Control { kind: WATCH, seat: 1, code: WATCH_PAGE | WATCH_LIST };
        let got = tick(&mut f, 10, vec![both]);
        assert_eq!(got[0].0.as_deref(), Some(phase2), "watched again: whole");
        assert_eq!(got[0].2.len(), 4, "the ring entire");
    }

    #[test]
    fn a_stopped_bot_tells_its_last_status_with_its_stop() {
        let stops = program(
            "let n = 0;\nexport function onTick(): Action {\n    n += 1;\n    bot.setStatus(`Done ${n}`);\n    return n > 1 ? bot.stop(\"done\") : idle();\n}\n",
        );
        let mut f = link_fleet();
        f.run(1, spec(10, "u", "alice", &stops));
        world_tick(&mut f, 1, Vec::new());
        let mut last = Vec::new();
        for n in 2..7 {
            // The stop logs the bot out, and the world closes its seat.
            let (seats, controls) = match n {
                2 => (vec![1], vec![Control { kind: OPENED, seat: 1, code: LOGIN_OK }]),
                6 => (vec![], vec![Control { kind: CLOSED, seat: 1, code: CLOSED_IDLE }]),
                _ => (vec![1], Vec::new()),
            };
            let records = seats.iter().map(|&s| in_world(s, Vec::new())).collect();
            for (kind, _, body) in mirrored_tick(&mut f, n, mirrored(n, &seats), records, controls) {
                if kind == STATUS {
                    let mut i = In::new(&body);
                    i.u64().expect("a bot");
                    let state = i.u8().expect("a state");
                    i.bytes(2).expect("end and code");
                    i.str().expect("a why");
                    let len = i.u16().expect("a length") as usize;
                    last.push((state, bot_lang::notes::json_status(i.bytes(len).expect("a status"))));
                }
            }
        }
        let gone =
            last.iter().find(|(state, _)| *state != STATE_RUNNING).unwrap_or_else(|| panic!("it stopped: {last:?}"));
        assert_eq!(gone.1, r#"{"md":true,"lines":[{"t":0,"v":[2]}]}"#);
        assert_eq!(last[0], (STATE_RUNNING, "null".to_owned()), "a running bot's STATUS has none");
    }

    /// A record of the world's, `kind` and its body, as the link frames it.
    fn record(kind: u8, body: &[u8]) -> Vec<u8> {
        let mut r = ((body.len() + 3) as u16).to_be_bytes().to_vec();
        r.push(kind);
        r.extend_from_slice(body);
        r
    }

    /// What the stats and quest tabs show, as the world's records say it: Mining's experience in quarters, Cook's
    /// assistant's stage, the quest points, the armour bonus and the kills; the quest list with Mining's at login.
    fn sheet_records(mining_xp: u32, cooks: i32, points: u8, armour: i32, kills: i32, login: bool) -> Vec<u8> {
        use crate::link::Record as R;
        let mut out = Vec::new();
        if login {
            let mut stats = vec![18];
            for i in 0..18 {
                stats.extend_from_slice(&[1, 1]);
                stats.extend_from_slice(&(if i == 14 { mining_xp } else { 0 }).to_be_bytes());
            }
            stats.push(points);
            out.extend(record(R::STATS, &stats));
            let mut quests = vec![2];
            for (id, stage, name) in [(0i32, 0i32, "Black knights' fortress"), (1, cooks, "Cook's assistant")] {
                quests.extend_from_slice(&id.to_be_bytes());
                quests.extend_from_slice(&stage.to_be_bytes());
                quests.extend_from_slice(&(name.len() as u16).to_be_bytes());
                quests.extend_from_slice(name.as_bytes());
            }
            out.extend(record(R::QUESTS, &quests));
        } else {
            let mut xp = vec![14];
            xp.extend_from_slice(&mining_xp.to_be_bytes());
            out.extend(record(R::EXPERIENCE, &xp));
            let mut quest = 1i32.to_be_bytes().to_vec();
            quest.extend_from_slice(&cooks.to_be_bytes());
            out.extend(record(R::QUEST, &quest));
            let mut stats = vec![18];
            for i in 0..18 {
                stats.extend_from_slice(&[1, 1]);
                stats.extend_from_slice(&(if i == 14 { mining_xp } else { 0 }).to_be_bytes());
            }
            stats.push(points);
            out.extend(record(R::STATS, &stats));
        }
        let bonuses: Vec<u8> = [armour, 0, 0, 0, 0].iter().flat_map(|b| b.to_be_bytes()).collect();
        out.extend(record(R::EQUIPMENT_STATS, &bonuses));
        let killed: Vec<u8> = [kills, -1, 0].iter().flat_map(|k| k.to_be_bytes()).collect();
        out.extend(record(R::NPC_KILLS, &killed));
        out
    }

    /// Mining's experience in quarters, Cook's assistant's stage, the quest points, the armour bonus and the kills.
    type Tabs = (u32, i32, u8, i32, i32);

    /// Each fact of the stats and quest tabs a script reads is an input of its own: the script runs again when what it
    /// read changes, and stays skipped when any other of them does.
    #[test]
    fn each_stats_and_quest_tab_read_wakes_its_script_on_its_own_change_alone() {
        let reads = [
            ("xp", "bot.xp(\"Mining\")"),
            ("quest", "bot.questStage(\"Cook's assistant\")"),
            ("points", "bot.questPoints"),
            ("armour", "bot.equipmentStat(\"Armour\")"),
            ("kills", "bot.kills"),
            ("xp compared", "bot.xp(\"Mining\") >= 100 ? 1 : 0"),
        ];
        // From (Mining 50 xp, Cook's assistant stage 1, 2 quest points, 7 armour, 3 kills), one changed at a time.
        let base = (200, 1, 2, 7, 3);
        let changes: [(&str, Tabs); 6] = [
            ("xp", (300, 1, 2, 7, 3)),
            ("quest", (200, -1, 2, 7, 3)),
            ("points", (200, 1, 3, 7, 3)),
            ("armour", (200, 1, 2, 9, 3)),
            ("kills", (200, 1, 2, 7, 4)),
            ("xp past 100", (400, 1, 2, 7, 3)),
        ];
        for (read, fact) in reads {
            let p = program(&format!("export function onTick(): Action {{ return done(`${{{fact}}}`); }}\n"));
            for (changed, to) in changes {
                let mut f = link_fleet();
                f.run(1, spec(10, "u", "alice", &p));
                let tick = |f: &mut Fleet<'static>, n: u32, records: Vec<u8>| {
                    let mut world = HostedWorld::new(realm());
                    world.mirror.tick = Some(n - 1);
                    world.ended(n - 1, None).expect("an empty world");
                    let t = Tick {
                        world: 3,
                        tick: n,
                        seats: vec![in_world(1, records)],
                        controls: Vec::new(),
                        section: None,
                    };
                    let mut clock = || 0;
                    f.tick(&t, &world, None, &mut clock, false, &mut |_| {})
                };
                let s = |v: Tabs, login| sheet_records(v.0, v.1, v.2, v.3, v.4, login);
                assert_eq!(tick(&mut f, 1, Vec::new()).gated, 0, "{read}: its first run");
                let login = tick(&mut f, 2, s(base, true));
                // Mining's 50 xp is under 100, as its 0 before the stats came.
                assert_eq!(login.gated, (read == "xp compared") as u64, "{read}: the stats and quests come");
                let still = tick(&mut f, 3, s(base, false));
                assert_eq!(still.gated, 1, "{read}: nothing it read changed");
                let r = tick(&mut f, 4, s(to, false));
                let wakes = match read {
                    "xp" => changed.starts_with("xp"),
                    // 200 quarters is 50 xp, 300 is 75: under 100 both; 400 is 100.
                    "xp compared" => changed == "xp past 100",
                    _ => changed == read,
                };
                assert_eq!(r.ran, 1, "{read}: its turn");
                assert_eq!(r.gated, (!wakes) as u64, "{read} after {changed} changed: woken {wakes}");
            }
        }
    }

    #[test]
    fn the_rates_are_the_languages_and_a_new_bucket_is_full() {
        assert_eq!((R.earn, R.carry, R.tick), (EARN as u64, BUCKET as u64, BUDGET as u64));
        assert_eq!(Bucket::full(&R).saved, R.carry);
    }

    #[test]
    fn a_bucket_earns_to_its_cap_and_never_owes() {
        let mut b = Bucket::full(&R);
        assert_eq!(b.begin(&R), R.tick, "full: a whole tick's");
        b.spend(R.tick, R.tick);
        assert_eq!(b.saved, R.carry - R.tick);
        // Spending all it may each tick: a tick's earnings a tick from then on.
        for _ in 0..20 {
            let limit = b.begin(&R);
            b.spend(u64::MAX, limit);
        }
        assert_eq!(b.saved, 0);
        assert_eq!(b.begin(&R), R.earn);
        b.spend(5 * R.earn, R.earn);
        assert_eq!(b.saved, 0, "never owing: a tick takes its limit at most");
        // Idle, it fills to its cap and no further.
        for _ in 0..100 {
            b.begin(&R);
        }
        assert_eq!(b.saved, R.carry);
    }

    /// A tick of a fleet's policy: each bot of `order` in turn, those past the deadline late, the rest run if their
    /// buckets let them, each run taking `cost` of the clock and spending `work` (its limit at most). The bots run.
    fn tick(
        buckets: &mut [Bucket],
        order: &[usize],
        clock: &mut u64,
        deadline: u64,
        cost: u64,
        work: u64,
    ) -> Vec<usize> {
        let mut ran = Vec::new();
        for &b in order {
            match turn(&mut buckets[b], &R, false, *clock >= deadline) {
                Turn::Run(limit) => {
                    *clock += cost;
                    buckets[b].spend(work, limit);
                    ran.push(b);
                }
                Turn::Late | Turn::SatOut => {}
            }
        }
        ran
    }

    #[test]
    fn a_bot_not_started_by_the_deadline_skips_uncharged_and_runs_the_next_tick() {
        let mut buckets = vec![Bucket::full(&R); 4];
        for b in &mut buckets {
            b.saved = R.carry / 2;
        }
        let order: Vec<usize> = (0..4).collect();
        let mut clock = 0;
        // Each bot's run takes 10 of the clock: two fit before 20.
        let ran = tick(&mut buckets, &order, &mut clock, 20, 10, R.earn);
        assert_eq!(ran, [0, 1]);
        assert_eq!(buckets[2].saved, R.carry / 2, "late: neither earned nor charged");
        assert_eq!(buckets[0].saved, R.carry / 2, "run: earned, then charged its work");
        // The next tick's deadline leaves room: the late ones run, on its state.
        let mut clock = 100;
        assert_eq!(tick(&mut buckets, &order, &mut clock, 1000, 10, R.earn), [0, 1, 2, 3]);
        // One that started before the deadline finishes past it: it ran, and only those after it are late.
        let mut clock = 0;
        assert_eq!(tick(&mut buckets, &order, &mut clock, 5, 100, 0), [0]);
    }

    #[test]
    fn a_bot_that_spent_its_bucket_sits_out_until_it_earns_and_one_stopped_until_a_whole_tick() {
        let mut b = Bucket { saved: 0 };
        assert_eq!(turn(&mut b, &R, false, false), Turn::Run(R.earn), "an empty bucket earns its tick's");
        b.spend(R.earn, R.earn);
        let zero = Rates { earn: 0, ..R };
        assert_eq!(turn(&mut b, &zero, false, false), Turn::SatOut, "nothing to spend");
        // Stopped at its limit: out until the bucket holds a whole tick's, eight ticks' earnings.
        let mut b = Bucket { saved: 0 };
        let mut waited = 0;
        while turn(&mut b, &R, true, false) == Turn::SatOut {
            waited += 1;
        }
        assert_eq!(waited, (R.tick / R.earn - 1) as usize);
        assert_eq!(b.saved, R.tick);
    }

    /// The lab's rule (budget.ts, budget.rs's `Buckets` as the ruler serves it) and the fleet's give each bot the same
    /// limit and leave the same in its bucket, tick by tick, whatever the bots spend, whichever stop at their limits,
    /// and whichever ticks they are stopped or logged out for. With each bot its own user and all running, they serve
    /// them in the same order; the lab moves its first bot on over the bots running, the fleet its first user over all.
    #[test]
    fn the_fleets_buckets_are_the_labs() {
        let n = 6;
        let mut lab = crate::budget::Buckets::new(R.earn, R.carry, n, false);
        let mut ours = vec![Bucket::full(&R); n];
        let mut out = vec![false; n];
        let mut seed = 0x9e37_79b9_7f4a_7c15u64;
        let mut next = |m: u64| {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            seed % m
        };
        let alone: Vec<Vec<usize>> = (0..n).map(|b| vec![b]).collect();
        for turns in 0..5000 {
            let running: Vec<usize> = (0..n).filter(|_| next(10) != 0).collect();
            let served = lab.enter(&running);
            if running.len() == n {
                assert_eq!(order(&alone, turns), served, "each bot its own user, all running");
            }
            for &b in &running {
                let whole = lab.tick;
                let limit = lab.limit(b);
                let lab_sits = limit == 0 || (out[b] && limit < whole);
                let t = turn(&mut ours[b], &R, out[b], false);
                assert_eq!(t, if lab_sits { Turn::SatOut } else { Turn::Run(limit) });
                if let Turn::Run(limit) = t {
                    let work = match next(4) {
                        0 => 0,
                        1 => next(R.earn),
                        2 => next(R.tick + R.earn),
                        _ => R.tick + 1,
                    };
                    out[b] = work > limit && !out[b];
                    lab.spend(b, work.min(limit));
                    ours[b].spend(work, limit);
                }
                assert_eq!(ours[b].saved, lab.saved(b));
            }
            lab.turn();
        }
    }

    #[test]
    fn each_users_bots_keep_one_order_and_the_first_user_moves_on_each_tick() {
        let users = vec![vec![0, 2, 4], vec![1], vec![3, 5]];
        let orders: Vec<Vec<usize>> = (0..4).map(|t| order(&users, t)).collect();
        assert_eq!(orders[0], [0, 2, 4, 1, 3, 5]);
        assert_eq!(orders[1], [1, 3, 5, 0, 2, 4]);
        assert_eq!(orders[2], [3, 5, 0, 2, 4, 1]);
        assert_eq!(orders[3], orders[0]);
        for o in &orders {
            let first: Vec<usize> = o.iter().copied().filter(|b| users[0].contains(b)).collect();
            assert_eq!(first, users[0], "a user's bots in their one order");
        }
        assert!(order(&[], 3).is_empty());
    }

    #[test]
    fn a_tick_is_fair_across_users_by_their_bots_and_a_user_bursting_goes_past_its_share_last() {
        // User 0 has four bots, users 1 and 2 two each: with each bot charged alike, user 0 goes twice as often.
        let users = vec![vec![0, 1, 2, 3], vec![4, 5], vec![6, 7]];
        let mut f = Fair::new(&users, 0);
        let mut ran = Vec::new();
        while let Some((u, b)) = f.next_bot() {
            ran.push((u, b));
            f.charge(100);
        }
        let firsts: Vec<usize> = ran.iter().map(|&(u, _)| u).collect();
        assert_eq!(firsts, [0, 1, 2, 0, 0, 1, 2, 0], "shares of 4, 2 and 2 bots, ties to the turn's first");
        for (u, theirs) in users.iter().enumerate() {
            let mine: Vec<usize> = ran.iter().filter(|r| r.0 == u).map(|r| r.1).collect();
            assert_eq!(mine, *theirs, "a user's bots in their one order");
        }
        // User 0's bots burst: a whole bucket each, the others' a tick's earnings. Every other user's bots go before
        // user 0's second, wherever user 0 stands in the turn.
        for turns in 0..3 {
            let mut f = Fair::new(&users, turns);
            let mut seq = Vec::new();
            while let Some((u, b)) = f.next_bot() {
                seq.push(b);
                f.charge(if u == 0 { R.tick } else { R.earn });
            }
            let second = seq.iter().position(|&b| b == 1).expect("user 0's second bot");
            assert!(seq[second..].iter().all(|&b| b < 4), "turn {turns}: {seq:?}");
        }
    }

    #[test]
    fn a_users_bots_past_its_burst_cap_skip_the_tick_as_late_ones_do() {
        let burn = program(
            "export function onTick(): Action { let n = 0; while (bot.cpu.used() < 900000) { n += 1; } return idle(); }\n",
        );
        let idle = program("export function onTick(): Action { return idle(); }\n");
        let mut f = Fleet::new(realm(), 3, 1);
        f.burst = Some(2);
        // Four bots of a burning user: two ticks' earnings each is a million, about one bot's whole tick.
        for i in 0..4u32 {
            f.add(i + 1, spec(0, "burner", &format!("b{i}"), &burn));
        }
        f.add(5, spec(0, "other", "o", &idle));
        let seats: Vec<u32> = (1..=5).collect();
        let t = Tick {
            world: 3,
            tick: 1,
            seats: seats.iter().map(|&s| in_world(s, Vec::new())).collect(),
            controls: Vec::new(),
            section: None,
        };
        let mut clock = || 0;
        let r = f.tick(&t, &mirrored(1, &seats), None, &mut clock, false, &mut |_| {});
        assert_eq!((r.ran, r.capped, r.late), (3, 2, 2), "two burners within the cap's million, the next two capped");
        assert!(matches!(f.bot(5).and_then(|b| b.turned), Some((1, Turn::Run(_)))), "another user runs");
        assert_eq!(f.bot(3).map(|b| b.bucket.saved), Some(R.carry), "capped: neither earned nor charged");
    }

    #[test]
    fn the_deadline_is_the_next_ticks_start_on_the_grid_less_the_margin() {
        let p = 640_000_000;
        let mut g = Grid::new(p);
        // Tick 10's frame came 30 ms into its slot of a grid from 1 s: the grid as soon as that.
        assert_eq!(
            g.deadline(10, 1_000_000_000 + 10 * p + 30_000_000),
            1_000_000_000 + 30_000_000 + 11 * p - MARGIN_NS
        );
        // Tick 11's came sooner into its slot: the grid is that much earlier.
        assert_eq!(g.deadline(11, 1_000_000_000 + 11 * p + 5_000_000), 1_000_000_000 + 5_000_000 + 12 * p - MARGIN_NS);
        // A long tick's late frame moves nothing; a frame lost leaves the grid as it was.
        assert_eq!(
            g.deadline(13, 1_000_000_000 + 13 * p + 300_000_000),
            1_000_000_000 + 5_000_000 + 14 * p - MARGIN_NS
        );
        // A grid that moved later is followed once the earlier frames are past the window.
        for t in 14..14 + Grid::WINDOW as u32 {
            g.deadline(t, 2_000_000_000 + t as u64 * p);
        }
        assert_eq!(g.deadline(100, 2_000_000_000 + 100 * p), 2_000_000_000 + 101 * p - MARGIN_NS);
    }

    /// The bot on seat `seat`'s `main.ts#name`, a text.
    fn text_of(f: &Fleet<'static>, seat: u32, name: &str) -> String {
        let v: serde_json::Value =
            serde_json::from_str(&f.variables(seat, usize::MAX).expect("started")).expect("JSON");
        v[format!("main.ts#{name}")].as_str().unwrap_or_else(|| panic!("{name}: {v}")).to_owned()
    }

    /// A player of the mirror: its name, tile and combat level.
    fn player(name: &str, x: u16, y: u16, combat: u8) -> crate::link::world::Player {
        let hash = crate::seen::name_hash(name);
        crate::link::world::Player { hash, name: name.into(), x, y, combat, ..Default::default() }
    }

    /// Tick `n` of a world of the bot (seat 1, "Me", level 20 at (10, 10), of party 7) and `others`, by index.
    fn crowd(n: u32, others: &[(u16, crate::link::world::Player)]) -> HostedWorld<'static, 'static> {
        let mut w = HostedWorld::new(realm());
        w.mirror.tick = Some(n);
        let mut me = player("Me", 10, 10, 20);
        me.party = 7;
        // Its own appearance sent each tick, so that its combat level is the one the test gives it.
        me.look_sent = true;
        w.mirror.players.insert(1, me);
        for (i, p) in others {
            w.mirror.players.insert(*i, p.clone());
        }
        w.ended(n, None).expect("no section");
        w
    }

    /// Alice (skulled, of the bot's party, which its party window names), Bob (fighting, a hit that left him 5 of 20),
    /// Carol (full health, never hit), Dave (10 tiles east), round the bot.
    fn four() -> Vec<(u16, crate::link::world::Player)> {
        let mut alice = player("Alice", 12, 10, 21);
        alice.flags = crate::link::world::SKULLED;
        alice.party = 7;
        let mut bob = player("Bob", 10, 14, 30);
        bob.sprite = 8;
        (bob.hits, bob.max_hits, bob.damage) = (5, 20, Some(3));
        let mut carol = player("Carol", 11, 11, 22);
        (carol.hits, carol.max_hits) = (10, 10);
        vec![(2, alice), (3, bob), (4, carol), (5, player("Dave", 20, 10, 19))]
    }

    const FILTERS: &str = r#"let got = "";
function names(ps: readonly Player[]): string {
    let s = "";
    for (const p of ps) s = s + p.name + ",";
    return s + ";";
}
export function onTick(): Action {
    got = names(bot.players({skulled: true}))
        + names(bot.players({inCombat: true}))
        + names(bot.players({maxHitsPercent: 50}))
        + names(bot.players({attackable: true}))
        + names(bot.players({minCombatLevel: 21, maxCombatLevel: 22}))
        + names(bot.players({nameIn: ["ALICE", "dave"]}))
        + names(bot.players({nameNotIn: ["bob"]}))
        + names(bot.players({maxDistance: 2}))
        + names(bot.players({minDistance: 4}))
        + names(bot.players({sort: "distance", limit: 2}))
        + names(bot.players({limit: 1}))
        + names(bot.players({myUser: true}))
        + names(bot.players({notFriends: false}))
        + names(bot.players({canRange: true, rangeRadius: 2}))
        + names(bot.players({canRange: true}))
        + names(bot.players({canMage: true}))
        + names(bot.players({canMageMe: false}))
        + names(bot.players({sameMapComponent: true}))
        + names(bot.players({minWildLevel: 70}))
        + names(bot.players(["Dave", "Alice"], {skulled: false}))
        + names(bot.players({skulled: true, inCombat: true}))
        + names(bot.players({canReach: true, maxSteps: 3}))
        + names(bot.players({canReach: true, sort: "steps"}))
        + names(bot.players({canReach: false, canMage: true, maxSteps: 2}))
        + names(bot.players({canReach: true, canRange: true, rangeRadius: 5, maxSteps: 0}));
    return idle();
}
"#;

    /// `bot.players`' filters, each as the bot's client knows its players, the bot in the Wilderness at level 70
    /// (Point.java:372-381): the skull (GameStateUpdater.java:1007) and the fight (a sprite of 8 or more) of each, the
    /// health bar of the last damage update shown (GameStateUpdater.java:804-812, 655-658), a party member never
    /// attackable and the others where their combat levels are within the Wilderness level (Player.java:875-878,
    /// 910-927), names by their hashes whatever their case (DataConversions.java:548-575), the user's characters as
    /// its RUN named them, its friends list; the lines of fire of a radius by truncated pythagoras
    /// (Point.java:210-217) on an open map; and the walk to a tile each is fought from, by its steps.
    #[test]
    fn the_players_filters_answer_as_the_client_knows_its_players() {
        let mut f = parking_fleet();
        let mut s = spec(10, "u", "Me", &program(FILTERS));
        s.mine = vec![crate::seen::name_hash("Dave")];
        f.run(1, s);
        let opened = Control { kind: OPENED, seat: 1, code: LOGIN_OK };
        world_tick(&mut f, 1, Vec::new());
        let party = party_record(&["Me", "Alice"]);
        mirrored_tick(&mut f, 2, crowd(2, &four()), vec![in_world(1, party)], vec![opened]);
        let b = f.bots.iter_mut().find(|b| b.seat.id == 1).expect("the bot");
        b.seat.social.friends = vec![crate::seen::name_hash("Bob")];
        // The filters' walks take more than a tick earns: the tick that asks them knowing the friend, a full bucket's.
        b.bucket = Bucket::full(&Rates::LANGUAGE);
        let mut later = four();
        later[1].1.damage = None;
        mirrored_tick(&mut f, 3, crowd(3, &later), vec![in_world(1, Vec::new())], Vec::new());
        let got = text_of(&f, 1, "got");
        let want = [
            "Alice,",
            "Bob,",
            "Bob,",
            "Bob,Carol,Dave,",
            "Alice,Carol,",
            "Alice,Dave,",
            "Alice,Carol,Dave,",
            "Alice,Carol,",
            "Bob,Dave,",
            "Carol,Alice,",
            "Alice,",
            "Dave,",
            "Bob,",
            "Alice,Carol,",
            "",
            "Alice,Bob,Carol,",
            "Dave,",
            "Alice,Bob,Carol,Dave,",
            "Alice,Carol,Dave,",
            "Dave,",
            "",
            "Alice,Bob,Carol,",
            "Carol,Alice,Bob,Dave,",
            "Dave,",
            "Alice,Bob,Carol,",
        ];
        let got: Vec<&str> = got.split(';').collect();
        for (k, w) in want.iter().enumerate() {
            assert_eq!(got[k], *w, "filter {k} of FILTERS");
        }
        assert_eq!(got.len(), want.len() + 1);
    }

    /// A player's health bar is the last damage update its bot's client was shown of it, kept while it stays in
    /// view and forgotten once it leaves (GameStateUpdater.java:804-812, 655-658).
    #[test]
    fn a_players_health_bar_is_forgotten_once_it_leaves_view() {
        let p = program(
            "let got = \"\";\nexport function onTick(): Action {\n    got = \"\";\n    for (const p of bot.players({maxHitsPercent: 50})) \
             got = got + p.name;\n    return idle();\n}\n",
        );
        let mut f = parking_fleet();
        f.run(1, spec(10, "u", "Me", &p));
        let opened = Control { kind: OPENED, seat: 1, code: LOGIN_OK };
        world_tick(&mut f, 1, Vec::new());
        let mut others = four();
        mirrored_tick(&mut f, 2, crowd(2, &others), vec![in_world(1, Vec::new())], vec![opened]);
        others[1].1.damage = None;
        mirrored_tick(&mut f, 3, crowd(3, &others), vec![in_world(1, Vec::new())], Vec::new());
        assert_eq!(text_of(&f, 1, "got"), "Bob", "kept in view");
        let without: Vec<_> = others.iter().filter(|o| o.0 != 3).cloned().collect();
        mirrored_tick(&mut f, 4, crowd(4, &without), vec![in_world(1, Vec::new())], Vec::new());
        mirrored_tick(&mut f, 5, crowd(5, &others), vec![in_world(1, Vec::new())], Vec::new());
        assert_eq!(text_of(&f, 1, "got"), "", "back in view, no damage update shown since");
    }

    /// A filtered `bot.players` is an input of its own: a move of a player it does not answer, or one that leaves its
    /// answer the same, wakes no script; a player it comes to answer does, and so does a change of the bot's own that
    /// its answer reads: its combat level, of `attackable`, and its friends list, of `notFriends`.
    #[test]
    fn a_filtered_players_answer_wakes_its_script_when_it_changes_alone() {
        for (filter, change) in
            [("skulled: true", "skull"), ("attackable: true", "level"), ("notFriends: true", "friend")]
        {
            let p = program(&format!(
                "export function onTick(): Action {{\n    let s = \"\";\n    for (const p of bot.players({{{filter}}})) \
                 s = s + p.name + \",\";\n    return done(s);\n}}\n"
            ));
            let mut f = link_fleet();
            f.run(1, spec(10, "u", "Me", &p));
            let tick = |f: &mut Fleet<'static>, n: u32, others: &[(u16, crate::link::world::Player)], level: u8| {
                let mut world = crowd(n - 1, others);
                world.mirror.players.get_mut(&1).expect("the bot").combat = level;
                world.ended(n - 1, None).expect("no section");
                // Alice of the bot's party, as its party window names her from the first tick.
                let records = if n == 1 { party_record(&["Me", "Alice"]) } else { Vec::new() };
                let t =
                    Tick { world: 3, tick: n, seats: vec![in_world(1, records)], controls: Vec::new(), section: None };
                let mut clock = || 0;
                f.tick(&t, &world, None, &mut clock, false, &mut |_| {})
            };
            let mut others = four();
            assert_eq!(tick(&mut f, 1, &others, 20).gated, 0, "{filter}: its first run");
            assert_eq!(tick(&mut f, 2, &others, 20).gated, 1, "{filter}: nothing changed");
            others[3].1.x = 21;
            others[0].1.x = 13;
            assert_eq!(tick(&mut f, 3, &others, 20).gated, 1, "{filter}: Dave and Alice moved, its answer the same");
            let level = match change {
                // 20 against Bob's 30 at level 69 of the Wilderness, Carol's 22 and Dave's 19 at 70: 99 leaves Bob
                // alone within reach.
                "level" => 99,
                "friend" => {
                    let b = f.bots.iter_mut().find(|b| b.seat.id == 1).expect("the bot");
                    b.seat.social.friends = vec![crate::seen::name_hash("Bob")];
                    20
                }
                _ => {
                    // A skull is shown with the appearance the server sends with it.
                    others[2].1.flags = crate::link::world::SKULLED;
                    others[2].1.look_sent = true;
                    20
                }
            };
            let r = tick(&mut f, 4, &others, level);
            assert_eq!((r.ran, r.gated), (1, 0), "{filter}: {change} changed its answer: woken");
        }
    }

    /// The COMMAND entries' bodies a bot running `src`, Alice its friend, sends in its first `ticks` ticks in the
    /// world, and its STATUS entries' whys.
    fn sent_by(src: &str, ticks: u32) -> (Vec<Vec<u8>>, Vec<String>) {
        let p = program(src);
        let mut f = link_fleet();
        f.run(1, spec(10, "u", "alice", &p));
        seats_tick(&mut f, 1, Vec::new(), Vec::new());
        let (mut sent, mut whys) = (Vec::new(), Vec::new());
        for n in 2..2 + ticks {
            let opened = if n == 2 { vec![Control { kind: OPENED, seat: 1, code: LOGIN_OK }] } else { Vec::new() };
            let records = if n == 2 { friend_record("Alice") } else { Vec::new() };
            let e = mirrored_tick(&mut f, n, mirrored(n, &[1]), vec![in_world(1, records)], opened);
            whys.extend(statuses(&e).into_iter().map(|s| s.3));
            sent.extend(e.into_iter().filter(|e| e.0 == COMMAND).map(|e| e.2));
        }
        (sent, whys)
    }

    fn once(action: &str) -> String {
        format!(
            "let sent = false;\nexport function onTick(): Action {{ if (sent) return idle(); sent = true; return {action}; }}\n"
        )
    }

    #[test]
    fn a_packet_call_sends_the_bytes_the_command_of_the_same_packet_does() {
        for (high, packet) in [
            ("bot.logout()", "bot.packet.logout()"),
            ("bot.privateMessage(\"Alice\", \"a line\")", "bot.packet.privateMessage(\"Alice\", \"a line\")"),
            ("bot.answer(2)", "bot.packet.answer(2)"),
        ] {
            let (a, why) = sent_by(&once(high), 2);
            assert!(!a.is_empty(), "{high} sends: {why:?}");
            assert_eq!(a, sent_by(&once(packet), 2).0, "{packet} as {high}");
        }
    }

    /// A template given in place as a line is written into the packet from its parts and values: the bytes, and the
    /// faults of a line the game would not take, those of the same template made into a text first.
    #[test]
    fn a_line_given_as_a_template_sends_the_bytes_its_text_does() {
        let values = [
            "1.5",
            "-0",
            "1e21",
            "0.1 + 0.2",
            "0 / 0",
            "-1 / 0",
            "123456789",
            "\"é😀\"",
            "\"x\" + 1",
            "true",
            "false",
            "undefined",
            "[1, [2, 3]]",
            "[]",
            "{a: 1}",
            "ItemId.COINS",
            "bot.now",
            "bot.x",
            "\"a\\nb\"",
            "\"\"",
        ]
        .map(str::to_owned)
        .into_iter()
        .chain([76, 300].map(|n| format!("\"{}\"", "y".repeat(n))));
        let calls = [
            ("bot.packet.chat", "", "`a ${v} b`"),
            ("bot.packet.chat", "", "`${v}`"),
            ("bot.packet.command", "", "`give ${v}`"),
            ("bot.packet.privateMessage", "", "\"Alice\", `hi ${v}!`"),
            ("bot.packet.privateMessage", "", "`Ali${v}`, `${v}`"),
            ("bot.privateMessage", "", "\"Alice\", `hi ${v}!`"),
            ("bot.privateMessage", "", "`Al${v}ice`, \"hi\""),
        ];
        let mut sent = 0;
        for v in values {
            for (f, _, args) in calls {
                let args = args.replace("${v}", &format!("${{{v}}}"));
                let given = once(&format!("{f}({args})"));
                // The same templates made into texts before the call, as a local's.
                let mut made = String::new();
                let mut texts = Vec::new();
                let mut rest = args.as_str();
                while let Some(at) = rest.find('`') {
                    let end = at + 1 + rest[at + 1..].find('`').expect("a template's end");
                    made.push_str(&rest[..at]);
                    made.push_str(&format!("t{}", texts.len()));
                    texts.push(rest[at..=end].to_owned());
                    rest = &rest[end + 1..];
                }
                made.push_str(rest);
                let locals = texts.iter().enumerate().map(|(i, t)| format!("const t{i} = {t}; ")).collect::<String>();
                let text = format!(
                    "let sent = false;\nexport function onTick(): Action {{ if (sent) return idle(); sent = true; \
                     {locals}return {f}({made}); }}\n"
                );
                let (a, why_a) = sent_by(&given, 2);
                let (b, why_b) = sent_by(&text, 2);
                assert_eq!(a, b, "{f}({args}): its bytes");
                sent += usize::from(!a.is_empty() && a != [[Command::LOGOUT]]);
                let fault = |w: &[String]| w.iter().filter(|w| !w.is_empty()).cloned().collect::<Vec<_>>();
                let (fa, fb) = (fault(&why_a), fault(&why_b));
                let at = |w: &[String]| {
                    w.iter().map(|w| w.split(" at ").next().unwrap_or("").to_owned()).collect::<Vec<_>>()
                };
                assert_eq!(at(&fa), at(&fb), "{f}({args}): its faults");
            }
        }
        assert!(sent > 100, "{sent} calls sent their line");
    }

    #[test]
    fn a_packet_the_client_could_not_write_stops_the_script_and_sends_nothing() {
        let long = format!("bot.packet.chat(\"{}\")", "x".repeat(81));
        for (call, why) in [
            (long.as_str(), "bot.packet.chat: line is longer than 80 characters."),
            ("bot.packet.chat(\"a\\nb\")", "bot.packet.chat: line holds a line break."),
            ("bot.packet.chat(\"\")", "bot.packet.chat: line is empty."),
            ("bot.packet.answer(256)", "bot.packet.answer: option is not a whole number from 0 to 255."),
            (
                "bot.packet.bankDeposit(ItemId.COINS, -1)",
                "bot.packet.bankDeposit: amount is not a whole number from 0 to 2147483647.",
            ),
            (
                "bot.packet.walk(10, 10, [[1, 200]])",
                "bot.packet.walk: a step is not [dx, dy], each a whole number from -128 to 127.",
            ),
            (
                "bot.packet.bankWithdraw(ItemId.COINS, 1, true)",
                "bot.packet.bankWithdraw: Radium's client withdraws no notes.",
            ),
        ] {
            let (sent, whys) = sent_by(&once(call), 2);
            assert_eq!(sent, [[Command::LOGOUT]], "{call}: its logout alone");
            assert!(whys.iter().any(|w| w.contains(why)), "{call}: {whys:?}");
        }
        let steps = (0..26).map(|i| format!("[{i}, 0]")).collect::<Vec<_>>().join(", ");
        let (sent, whys) = sent_by(&once(&format!("bot.packet.walk(10, 10, [{steps}])")), 2);
        assert_eq!(sent, [[Command::LOGOUT]]);
        assert!(whys.iter().any(|w| w.contains("bot.packet.walk: steps holds more than 25 steps.")), "{whys:?}");
    }

    #[test]
    fn a_seat_sends_at_most_64_commands_a_tick_and_150_in_3_ticks() {
        let tick = |n: usize| {
            format!(
                "export function onTick(): Action {{ const a: Action[] = []; let i = 0; \
                 while (i < {n}) {{ a.push(bot.packet.combatStyle(1)); i += 1; }} return a; }}\n"
            )
        };
        let (sent, whys) = sent_by(&tick(64), 2);
        assert_eq!(sent.len(), 128, "{whys:?}");
        let (_, whys) = sent_by(&tick(65), 1);
        assert!(whys.iter().any(|w| w.contains("More than 64 commands in one tick.")), "{whys:?}");
        let (sent, whys) = sent_by(&tick(60), 3);
        let n = |c: &[u8]| sent.iter().filter(|s| *s == c).count();
        assert_eq!(n(&[Command::COMBAT_STYLE, 1]) + n(&[Command::HEARTBEAT]), 150, "the third tick's past 150 unsent");
        assert!(whys.iter().any(|w| w.contains("More than 150 commands in 3 ticks.")), "{whys:?}");
    }

    /// What a bot of `src` on `realm`, at (10, 10), sends from its login on for `ticks` ticks, its login's records
    /// `records` and the mirror as `world` makes it each tick; and its statuses' whys, then its runs' traces as text.
    fn sent_on(
        realm: &'static Realm<'static>,
        src: &str,
        ticks: u32,
        records: Vec<u8>,
        world: impl Fn(&mut crate::link::Mirror),
    ) -> (Vec<Vec<u8>>, Vec<String>) {
        let (sent, whys) =
            sent_each(realm, src, ticks, |n| if n == 2 { records.clone() } else { Vec::new() }, |_, m| world(m));
        (sent.concat(), whys)
    }

    /// As `sent_on`, the records and the mirror `records` and `world` make of each tick, from the login's, 2; what it
    /// sends, by tick.
    fn sent_each(
        realm: &'static Realm<'static>,
        src: &str,
        ticks: u32,
        records: impl Fn(u32) -> Vec<u8>,
        world: impl Fn(u32, &mut crate::link::Mirror),
    ) -> (Vec<Vec<Vec<u8>>>, Vec<String>) {
        let p = program(src);
        let mut f = Fleet::new(realm, 3, 1);
        f.reports = true;
        f.shard.trace = true;
        f.run(1, spec(10, "u", "alice", &p));
        mirrored_tick(&mut f, 1, HostedWorld::new(realm), Vec::new(), Vec::new());
        let mut traces = Vec::new();
        let (mut sent, mut whys) = (Vec::new(), Vec::new());
        for n in 2..2 + ticks {
            let mut w = HostedWorld::new(realm);
            w.mirror.tick = Some(n);
            let me = crate::link::world::Player { name: "p1".into(), x: 10, y: 10, ..Default::default() };
            w.mirror.players.insert(1, me);
            world(n, &mut w.mirror);
            w.ended(n, None).expect("no section");
            let opened = if n == 2 { vec![Control { kind: OPENED, seat: 1, code: LOGIN_OK }] } else { Vec::new() };
            let e = mirrored_tick(&mut f, n, w, vec![in_world(1, records(n))], opened);
            whys.extend(statuses(&e).into_iter().map(|s| s.3));
            sent.push(e.into_iter().filter(|e| e.0 == COMMAND).map(|e| e.2).collect());
            if let Some(t) = f.bot(1).and_then(|b| b.last.as_ref()?.trace.as_ref()) {
                traces.push(String::from_utf8_lossy(t).into_owned());
            }
        }
        whys.extend(traces);
        (sent, whys)
    }

    /// A command's bytes as the fleet sends it.
    fn bytes_of(c: Command) -> Vec<u8> {
        let mut o = crate::link::Out(Vec::new());
        c.write(&mut o);
        o.0
    }

    /// The INVENTORY record of a pack of `items`: id, amount.
    fn pack(items: &[(u16, u32)]) -> Vec<u8> {
        let mut body = vec![items.len() as u8];
        for &(id, amount) in items {
            body.extend_from_slice(&id.to_be_bytes());
            body.extend_from_slice(&amount.to_be_bytes());
            body.push(0);
        }
        record(crate::link::Record::INVENTORY, &body)
    }

    const COINS: u16 = 10;
    const BONES: u16 = 20;
    /// Bronze arrows, a stackable item.
    const ARROWS: u16 = 11;

    /// A ground item `id` on (x, y), its key `k`, that every player sees.
    fn lay(m: &mut crate::link::Mirror, k: u32, id: u16, x: u16, y: u16) {
        m.ground.insert(k, crate::link::world::Ground { id, x, y, amount: 1, ..Default::default() });
    }

    /// `nearestGroundItem` with `within` answers one at most `r` from its tile, the larger axis; with `fits` and a
    /// full pack, only one a stack of which the pack holds.
    #[test]
    fn the_nearest_ground_item_within_a_square_and_fitting_the_pack_is_the_one_taken() {
        let take = |within: &str, fits: bool, held: &[(u16, u32)]| {
            let src = format!(
                "let sent = false;\nexport function onTick(): Action {{ if (sent) return idle(); sent = true; \
                 const g = bot.nearestGroundItem([ItemId.COINS, ItemId.BONES, ItemId.BRONZE_ARROWS], \
                 {{{within}fits: {fits}}}); return g ? bot.take(g) : bot.stop(\"none\"); }}\n"
            );
            let (sent, whys) = sent_on(realm(), &src, 3, pack(held), |m| {
                lay(m, 1, BONES, 11, 10);
                lay(m, 2, COINS, 13, 10);
                lay(m, 3, ARROWS, 10, 16);
            });
            let takes: Vec<(u16, u16, u16)> = [(11, 10, BONES), (13, 10, COINS), (10, 16, ARROWS)]
                .into_iter()
                .filter(|&(x, y, item)| sent.contains(&bytes_of(Command::Take { x, y, item })))
                .collect();
            (takes, whys)
        };
        let mut full: Vec<(u16, u32)> = (0..29).map(|_| (BONES, 1)).collect();
        full.push((COINS, 5));
        assert_eq!(take("", false, &[]).0, [(11, 10, BONES)], "the nearest");
        assert_eq!(take("", true, &[]).0, [(11, 10, BONES)], "room in the pack");
        assert_eq!(take("", true, &full).0, [(13, 10, COINS)], "a full pack takes coins onto its stack");
        assert_eq!(take("", false, &full).0, [(11, 10, BONES)], "without fits, whatever the pack");
        let mut no_stack: Vec<(u16, u32)> = (0..30).map(|_| (BONES, 1)).collect();
        let (none, whys) = take("", true, &no_stack);
        assert!(none.is_empty() && whys.iter().any(|w| w.contains("none")), "nothing fits: {none:?} {whys:?}");
        no_stack[0] = (ARROWS, 3);
        assert_eq!(take("", true, &no_stack).0, [(10, 16, ARROWS)], "the arrows' stack");
        assert_eq!(take("within: {x: 10, y: 17, r: 1}, ", false, &[]).0, [(10, 16, ARROWS)], "the square's own");
        assert_eq!(take("within: {x: 12, y: 10, r: 1}, ", false, &[]).0, [(11, 10, BONES)], "both in it: the nearer");
        assert_eq!(take("within: {x: 14, y: 10, r: 1}, ", false, &[]).0, [(13, 10, COINS)]);
        let (none, _) = take("within: {x: 30, y: 30, r: 2}, ", false, &[]);
        assert!(none.is_empty(), "none in the square: {none:?}");
    }

    /// `freeTileBeside` is the first step out of the bot's tile, x + 1, x - 1, y + 1, y - 1, then the diagonals, that
    /// neither the map nor a blocking NPC on the tile, or on either tile a diagonal passes, stops.
    #[test]
    fn the_free_tile_beside_is_the_first_step_the_map_and_the_npcs_let_the_bot_take() {
        let src = "let sent = false;\nexport function onTick(): Action { if (sent) return idle(); sent = true; \
                   const t = bot.freeTileBeside; return bot.stop(t ? `at ${t.x} ${t.y}` : \"none\"); }\n";
        let beside = |realm, npcs: &[(u16, u16)]| {
            let npcs = npcs.to_vec();
            let (_, whys) = sent_on(realm, src, 3, Vec::new(), move |m| {
                for (i, &(x, y)) in npcs.iter().enumerate() {
                    let n = crate::link::world::Npc { id: 0, x, y, ..Default::default() };
                    m.npcs.insert(i as u16 + 5, n);
                }
            });
            whys.into_iter().find(|w| w.contains("at ") || w.contains("none")).unwrap_or_default()
        };
        assert!(beside(realm(), &[]).contains("at 11 10"), "x + 1 first");
        assert!(beside(realm(), &[(11, 10)]).contains("at 11 10"), "no NPC blocks there");
        assert!(beside(walled_realm(), &[]).contains("at 9 10"), "x + 1 walled");
        assert!(beside(walled_realm(), &[(9, 10)]).contains("at 10 11"), "x - 1 an NPC's");
        // y - 1 walled; the diagonals by (9, 10) and (10, 11) passing them, (11, 9) passing (11, 10) and (10, 9).
        assert!(beside(walled_realm(), &[(9, 10), (10, 11)]).contains("at 11 9"), "past the bodies");
        let all = [(9, 10), (10, 11), (10, 9)];
        assert!(beside(walled_realm(), &all).contains("none"), "every step stopped");
    }

    /// `bot.buy` sends one packet of the amount, cut to the shop's stock and the pack's room, and warns when it can
    /// buy none; `bot.sell` one of as many as are carried.
    #[test]
    fn a_buy_is_one_packet_of_what_the_shop_and_the_pack_allow_and_a_sell_of_what_is_carried() {
        // A general store's arrows, 7 in stock, and bones, 2.
        let shop = || {
            let mut b = vec![1, 100, 60, 3, 2];
            for (id, stock, base) in [(ARROWS, 7u16, 7u16), (BONES, 2, 2)] {
                b.extend_from_slice(&id.to_be_bytes());
                b.extend_from_slice(&stock.to_be_bytes());
                b.extend_from_slice(&base.to_be_bytes());
            }
            record(crate::link::Record::SHOP_OPEN, &b)
        };
        let run = |call: &str, held: &[(u16, u32)], open: bool| {
            let src = format!(
                "let sent = false;\nexport function onTick(): Action {{ if (sent) return idle(); sent = true; \
                 return {call}; }}\n"
            );
            let mut records = pack(held);
            if open {
                records.extend(shop());
            }
            sent_on(realm(), &src, 3, records, |_| {})
        };
        let buy = |item, stock, amount| bytes_of(Command::ShopBuy { item, stock, amount });
        let coins = [(COINS, 1000)];
        assert!(run("bot.buy(ItemId.BRONZE_ARROWS, 5)", &coins, true).0.contains(&buy(ARROWS, 7, 5)));
        assert!(run("bot.buy(ItemId.BRONZE_ARROWS)", &coins, true).0.contains(&buy(ARROWS, 7, 1)), "one");
        assert!(run("bot.buy(ItemId.BRONZE_ARROWS, 50)", &coins, true).0.contains(&buy(ARROWS, 7, 7)), "the stock");
        let mut nearly: Vec<(u16, u32)> = (0..28).map(|_| (BONES, 1)).collect();
        nearly.push((COINS, 1000));
        assert!(run("bot.buy(ItemId.BONES, 5)", &nearly, true).0.contains(&buy(BONES, 2, 1)), "one slot free");
        let warns = |call: &str, held: &[(u16, u32)], open: bool, why: &str| {
            let (sent, whys) = run(call, held, open);
            assert!(!sent.iter().any(|c| c[0] == Command::SHOP_BUY || c[0] == Command::SHOP_SELL), "{call}");
            assert!(whys.iter().any(|w| w.contains(why)), "{call}: {why}");
        };
        warns("bot.buy(ItemId.BRONZE_ARROWS, 5)", &coins, false, "The shop is not open");
        warns("bot.buy(ItemId.BRONZE_ARROWS, 5)", &[], true, "Too few coins for Bronze Arrows");
        warns("bot.buy(ItemId.COINS, 5)", &coins, true, "Coins is not sold here");
        warns("bot.buy(ItemId.BRONZE_ARROWS, 0)", &coins, true, "The amount is not 1 or more");
        let mut full: Vec<(u16, u32)> = (0..29).map(|_| (BONES, 1)).collect();
        full.push((COINS, 1000));
        warns("bot.buy(ItemId.BONES, 1)", &full, true, "No room for Bones");
        let sell = |item, stock, amount| bytes_of(Command::ShopSell { item, stock, amount });
        let held = [(COINS, 1000), (BONES, 1), (BONES, 1), (BONES, 1)];
        assert!(run("bot.sell(ItemId.BONES, 2)", &held, true).0.contains(&sell(BONES, 2, 2)));
        assert!(run("bot.sell(ItemId.BONES, 9)", &held, true).0.contains(&sell(BONES, 2, 3)), "as many as carried");
        warns("bot.sell(ItemId.BRONZE_ARROWS, 1)", &held, true, "Bronze Arrows is not carried");
    }

    /// A record's text: its length, a u16, then its UTF-8.
    fn text(s: &str) -> Vec<u8> {
        let mut b = (s.len() as u16).to_be_bytes().to_vec();
        b.extend_from_slice(s.as_bytes());
        b
    }

    /// The FRIEND record of `name`, a friend offline.
    fn friend_record(name: &str) -> Vec<u8> {
        let mut b = text(name);
        b.extend(text(""));
        b.push(0);
        b.extend(text(""));
        record(crate::link::Record::FRIEND, &b)
    }

    /// The PARTY record of a party window of these members, the first its leader, none of them the bot.
    fn party_record(members: &[&str]) -> Vec<u8> {
        let mut b = text(members[0]);
        b.push(0);
        b.push(members.len() as u8);
        for m in members {
            b.extend(text(m));
            b.extend_from_slice(&[0; 11]);
            b.extend_from_slice(&0i64.to_be_bytes());
        }
        record(crate::link::Record::PARTY, &b)
    }

    /// The MESSAGE record of a server line.
    fn message_record(line: &str) -> Vec<u8> {
        let mut b = 0i32.to_be_bytes().to_vec();
        b.extend_from_slice(&[0, 0]);
        for s in [line, "", ""] {
            b.extend(text(s));
        }
        record(crate::link::Record::MESSAGE, &b)
    }

    /// A line the world sent in its tick 2 is the bot's to read in tick 3: one in `bot.messages` was heard at
    /// `bot.now`.
    #[test]
    fn a_line_is_heard_at_the_tick_its_bot_first_reads_it() {
        let src = "export function onTick(): Action {\n  if (bot.messages.length > 0) \
                   return bot.heardAt(\"some logs\")?.is(bot.now) ? bot.walk(11, 10) : bot.walk(9, 10);\n  \
                   return idle();\n}\n";
        let (sent, whys) = sent_on(realm(), src, 3, message_record("You get some logs"), |_| {});
        let walks: Vec<_> = sent.iter().filter(|c| c[0] == Command::WALK).collect();
        assert_eq!(walks.len(), 1, "{whys:?}");
        assert_eq!(*walks[0], bytes_of(Command::walk(&[(11, 10)]).expect("a walk")), "{whys:?}");
    }

    /// `bot.privateMessage` sends only to a name on the bot's friend list, as the server delivers it only then; to
    /// another it warns, and sends nothing.
    #[test]
    fn a_private_message_goes_only_to_a_friend() {
        let src = "let sent = false;\nexport function onTick(): Action { if (sent) return idle(); sent = true; \
                   return bot.privateMessage(\"Bob\", \"hi\"); }\n";
        let friend = friend_record("Bob");
        let pm = bytes_of(Command::PrivateMessage { name: "Bob".into(), text: "hi".into() });
        let (sent, whys) = sent_on(realm(), src, 3, friend, |_| {});
        assert!(sent.contains(&pm), "{whys:?}");
        let (sent, whys) = sent_on(realm(), src, 3, Vec::new(), |_| {});
        assert!(!sent.iter().any(|c| c[0] == Command::PRIVATE_MESSAGE), "{sent:?}");
        assert!(whys.iter().any(|w| w.contains("Bob is not a friend")), "{whys:?}");
    }

    /// The BANK_OPEN record of a bank holding `items`.
    fn bank_record(items: &[(u16, u32)]) -> Vec<u8> {
        let mut b = 192u16.to_be_bytes().to_vec();
        b.extend_from_slice(&(items.len() as u16).to_be_bytes());
        for &(id, amount) in items {
            b.extend_from_slice(&id.to_be_bytes());
            b.extend_from_slice(&amount.to_be_bytes());
        }
        record(crate::link::Record::BANK_OPEN, &b)
    }

    const LOBSTER: u16 = 373;
    const BRONZE_AXE: u16 = 87;

    /// What `bot.ensureLoadout(loadout)` sends each tick on `realm`, from the records of its first tick.
    fn loadout_sends(realm: &'static Realm<'static>, loadout: &str, records: Vec<u8>) -> (Vec<Vec<u8>>, Vec<String>) {
        let src = format!("export function onTick(): Action {{ return bot.ensureLoadout({loadout}) ?? idle(); }}\n");
        sent_on(realm, &src, 3, records, |_| {})
    }

    /// A pack too full to take what a band lacks, which the bank holds, makes no trip that would bring none: the bot
    /// is warned.
    #[test]
    fn a_full_pack_makes_no_trip_the_bank_would_settle_nothing_of() {
        let mut records = pack(&[(BONES, 1); 30]);
        records.extend(bank_record(&[(LOBSTER, 5)]));
        records.extend(record(crate::link::Record::BANK_CLOSE, &[]));
        let loadout = "{items: [{item: ItemId.BONES, min: 30}, {item: ItemId.LOBSTER, min: 1}]}";
        let (sent, whys) = loadout_sends(bank_realm(false), loadout, records);
        assert!(sent.is_empty(), "{sent:?} {whys:?}");
        assert!(whys.iter().any(|w| w.contains("Short of Lobster")), "{whys:?}");
        let mut records = pack(&[(BONES, 1); 29]);
        records.extend(bank_record(&[(LOBSTER, 5)]));
        records.extend(record(crate::link::Record::BANK_CLOSE, &[]));
        let loadout = "{items: [{item: ItemId.BONES, min: 29}, {item: ItemId.LOBSTER, min: 1}]}";
        let (sent, whys) = loadout_sends(bank_realm(false), loadout, records);
        assert!(sent.iter().any(|c| c[0] == Command::WALK), "room for one: the trip; {whys:?}");
    }

    /// On Kimchi a band past its max banks what is worn of it from the equipment tab, at the open bank, and goes to
    /// the bank for it.
    #[test]
    fn kimchi_banks_a_bands_worn_items_past_its_max() {
        let axe = record(crate::link::Record::EQUIPMENT, &[1, 4, 0, BRONZE_AXE as u8, 0, 0, 0, 1]);
        let loadout = "{items: [{item: ItemId.BRONZE_AXE, max: 0}]}";
        let mut records = axe.clone();
        records.extend(bank_record(&[(LOBSTER, 5)]));
        let (sent, whys) = loadout_sends(bank_realm(true), loadout, records);
        assert!(sent.contains(&bytes_of(Command::BankDepositWornItem { slot: 4 })), "{sent:?} {whys:?}");
        let mut records = axe;
        records.extend(bank_record(&[(LOBSTER, 5)]));
        records.extend(record(crate::link::Record::BANK_CLOSE, &[]));
        let (sent, whys) = loadout_sends(bank_realm(true), loadout, records);
        assert!(sent.iter().any(|c| c[0] == Command::WALK), "{sent:?} {whys:?}");
    }

    /// A bank command the bank would refuse warns, and sends nothing: one of an item not carried, or of none.
    #[test]
    fn a_bank_command_of_nothing_warns() {
        let run = |call: &str| {
            let src = format!(
                "let sent = false;\nexport function onTick(): Action {{ if (sent) return idle(); sent = true; \
                 return {call}; }}\n"
            );
            let mut records = pack(&[(BONES, 1)]);
            records.extend(bank_record(&[(COINS, 50)]));
            sent_on(realm(), &src, 3, records, |_| {})
        };
        let banked = |c: &Vec<u8>| c[0] == Command::BANK_WITHDRAW || c[0] == Command::BANK_DEPOSIT;
        assert!(run("bot.deposit(ItemId.BONES, 1)").0.iter().any(banked), "carried");
        for (call, why) in [
            ("bot.deposit(ItemId.COINS, 5)", "Coins is not carried"),
            ("bot.deposit(ItemId.BONES, 0)", "The amount is not 1 or more"),
            ("bot.withdraw(ItemId.COINS, 0)", "The amount is not 1 or more"),
        ] {
            let (sent, whys) = run(call);
            assert!(!sent.iter().any(banked), "{call}: {sent:?}");
            assert!(whys.iter().any(|w| w.contains(why)), "{call}: {whys:?}");
        }
    }

    /// The SHOP_OPEN record of a general store's arrows, 7 in stock, and bones, 2.
    fn shop_record() -> Vec<u8> {
        let mut b = vec![1, 100, 60, 3, 2];
        for (id, stock, base) in [(ARROWS, 7u16, 7u16), (BONES, 2, 2)] {
            b.extend_from_slice(&id.to_be_bytes());
            b.extend_from_slice(&stock.to_be_bytes());
            b.extend_from_slice(&base.to_be_bytes());
        }
        record(crate::link::Record::SHOP_OPEN, &b)
    }

    /// The MENU record of `options`.
    fn menu_record(options: &[&str]) -> Vec<u8> {
        let mut b = vec![options.len() as u8];
        for o in options {
            b.extend_from_slice(&(o.len() as u16).to_be_bytes());
            b.extend_from_slice(o.as_bytes());
        }
        record(crate::link::Record::MENU, &b)
    }

    /// NPC `index` of def `id` at (x, y), saying `line` to the bot, if any.
    fn npc_at(m: &mut crate::link::Mirror, index: u16, id: u16, (x, y): (u16, u16), line: Option<&str>) {
        let line = line.map(|text| crate::link::world::Line { flags: 0, to: 1, text: text.into() });
        m.npcs.insert(index, crate::link::world::Npc { id, x, y, line, ..Default::default() });
    }

    const SHOPKEEPER_VARROCK: u16 = 51;
    const BARTENDER_VARROCK: u16 = 12;
    const KEEPER: u16 = 5;
    const BARTENDER: u16 = 6;

    /// `bot.openShop` on Kimchi sends the keeper's `Trade` command, on Radium a talk, each tick until the shop is open,
    /// as the walker walks the bot up to the keeper; answers the keeper's menu for the shop and never another NPC's,
    /// which its talk cancels; waits on no answer, asking again the tick after it answered; and is done once a shop is
    /// open.
    #[test]
    fn a_shop_opens_by_the_keepers_trade_command_on_kimchi_and_its_menu_on_radium_and_no_other_menu_holds_it() {
        let src = "export function onTick(): Action {\n    return bot.openShop(NpcId.SHOPKEEPER_VARROCK) ?? \
                   bot.stop(\"open\");\n}\n";
        let beside = |m: &mut crate::link::Mirror| npc_at(m, KEEPER, SHOPKEEPER_VARROCK, (11, 10), None);
        let away = |m: &mut crate::link::Mirror| npc_at(m, KEEPER, SHOPKEEPER_VARROCK, (14, 10), None);
        let talk = bytes_of(Command::NpcTalk { npc: KEEPER });
        let trade = bytes_of(Command::NpcCommand { npc: KEEPER });
        let count = |sent: &[Vec<u8>], c: &[u8]| sent.iter().filter(|s| *s == c).count();
        let (sent, _) = sent_on(kimchi_realm(), src, 6, Vec::new(), beside);
        assert_eq!((count(&sent, &trade), count(&sent, &talk)), (6, 0), "Kimchi's Trade, each tick");
        let (sent, _) = sent_on(realm(), src, 6, Vec::new(), beside);
        assert_eq!((count(&sent, &talk), count(&sent, &trade)), (6, 0), "Radium's talk, each tick");
        let (sent, _) = sent_on(realm(), src, 6, Vec::new(), away);
        let walks = sent.iter().filter(|c| c[0] == Command::WALK).count();
        assert_eq!((walks, count(&sent, &talk)), (6, 0), "the walker's walk up to it a tick: {sent:?}");
        // The bartender's menu open at the login, a "Yes please" in it; the keeper's from the tick after its talk.
        let records = |n: u32| match n {
            2 => menu_record(&["A glass of your finest ale please", "Yes please"]),
            3 => menu_record(&["Yes please, what are you selling?", "No thanks"]),
            5 => shop_record(),
            _ => Vec::new(),
        };
        let world = |n: u32, m: &mut crate::link::Mirror| {
            npc_at(m, KEEPER, SHOPKEEPER_VARROCK, (12, 10), (n == 3).then_some("Can I help you at all?"));
            npc_at(m, BARTENDER, BARTENDER_VARROCK, (11, 11), (n == 2).then_some("What can I do yer for?"));
        };
        let (sent, whys) = sent_each(realm(), src, 5, records, world);
        let answer = |option| bytes_of(Command::Answer { option });
        let answered = |t: &[Vec<u8>]| t.iter().any(|c| c[0] == Command::ANSWER);
        assert!(sent[0].contains(&talk) && !answered(&sent[0]), "the bartender's menu left to the keeper's talk");
        assert_eq!(sent[1], [answer(0)], "the keeper's menu answered: {sent:?}");
        assert!(sent[2].contains(&talk), "the keeper asked again the tick after, no answer waited on: {sent:?}");
        let asks = |t: &[Vec<u8>]| t.iter().any(|c| [Command::ANSWER, Command::NPC_TALK].contains(&c[0]));
        assert!(!sent[3..].iter().any(|t| asks(t)), "nothing asked once the shop is open: {sent:?}");
        assert!(whys.iter().any(|w| w.contains("open")), "done once the shop is open: {whys:?}");
        let (_, whys) = sent_on(realm(), src, 2, Vec::new(), |_| {});
        assert!(whys.iter().any(|w| w.contains("No Shopkeeper in reach")), "{whys:?}");
    }

    /// `bot.walkTo` is done on the tile, walks toward another, and warns of one off the map.
    #[test]
    fn walk_to_is_done_on_its_tile_walks_toward_another_and_warns_of_one_with_no_route() {
        let run = |to: &str| {
            let src = format!(
                "export function onTick(): Action {{\n    return bot.walkTo({to}) ?? bot.stop(\"there\");\n}}\n"
            );
            sent_on(realm(), &src, 2, Vec::new(), |_| {})
        };
        let walked = |sent: &[Vec<u8>]| sent.iter().any(|c| c[0] == Command::WALK);
        let (sent, whys) = run("10, 10");
        assert!(!walked(&sent) && whys.iter().any(|w| w.contains("there")), "{sent:?} {whys:?}");
        let (sent, whys) = run("20, 10");
        assert!(walked(&sent), "{sent:?} {whys:?}");
        let (sent, whys) = run("99, 10");
        assert!(!walked(&sent) && whys.iter().any(|w| w.contains("No route to (99, 10)")), "{sent:?} {whys:?}");
    }

    mod conformance;
    #[cfg(feature = "native-walker")]
    mod crossings;
    mod shown;
    mod waiting;
    #[cfg(all(feature = "native-walker", feature = "wasm-walker"))]
    mod walkers;
}
