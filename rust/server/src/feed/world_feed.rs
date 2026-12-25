//! One world's feed of its whole state, for the map, read in the world's process ([`WorldFeed::subscribe`]): every
//! player, NPC and ground item, the scenery and boundaries that differ from the world's boot, the chat and the
//! teleport bubbles, as binary frames ([`super::feed_wire`]) or newline-delimited JSON frames, a full snapshot first
//! and a delta for each sample after (docs/2026-11-24-world-map.md §7.3). Each sample is encoded once in each of the
//! two a reader reads. Its own thread takes the samples the game thread hands it ([`FeedRecorder`]), keeps the world
//! as the last sample left it, diffs each sample against it and hands each reader the delta. It holds nothing of the
//! world's but what the samples copied, and the game thread never waits for it: it is reached only through two bounded
//! queues of samples (design §5), each behind a lock held for a push or a pop.
//!
//! A JSON frame is `{"e": event, "d": data}`, live-map's `Frame`. `hello` names the world and the columns; each
//! `tick` carries, per class (`players`, `npcs`, `ground`), live-map's `WorldPool` delta: `u` the rows new to the class
//! or replacing one, `p` `[key, column, value, ...]` for the columns of a row that changed (null when cleared), `r` the
//! keys gone; then `chat`, each line `{k, f, i, t, m, h}`, `h` the keys of the players whose game clients were sent it
//! when known; then `bubbles`, each `[x, z, kind, flags, x, z]`, the last two the tile of the player it gives away
//! ([`FeedRecorder::bubble`]), present when there are any; then `projectiles`, each `[class, key, class, key, type]`,
//! present when there are any. A frame with `"full": true` holds every row under `u`. A row's columns are
//! `WorldPool`'s, in its order, then the feed's own ([`COLUMNS`]); trailing nulls are cut.
//!
//! The scenery is two more classes, live-map's `WorldPool`'s `objects` and `walls`: a row a place whose scenery (or
//! boundary, on its side) is not the one the world booted with, keyed by [`object_key`], its id the object there now,
//! its name its definition's, and with id -1 the booted object at that key gone. A place back as it booted holds
//! none, so the classes are the overlay on the bake and no history.
//!
//! A full snapshot carries no chat and no teleport bubble, and a row's last hit, line over its head and bubble only
//! while the game's client still shows them ([`SPLAT_SHOWN_MS`], [`LINE_SHOWN_MS`], [`BUBBLE_SHOWN_MS`]); an older one
//! goes as null, as if never said.
//!
//! A reader that falls more than [`READER_FRAMES`] frames behind loses what it has not read and is sent a full
//! snapshot next, so no reader is queued for without bound.
//!
//! A reader may watch up to [`WATCH_MAX`] players ([`WorldFeed::watch`]): it is sent at once, as a frame of its own
//! ([`feed_wire::DETAILS`], or a JSON `details` line), the inventory and bank the last sample left of each player it
//! has just begun to watch; then after each sample's tick frame those of the players it watches that changed in the
//! sample, and a record without a name for one that left the world; after a full snapshot, every watched player's.
//! While any reader reads, the game thread compares every player's inventory and bank at each sampled tick's cleanup
//! with what it last copied and copies only a change, and the feed's thread keeps every player's, so no watch waits
//! for a tick. A watched player's skills, quests, cache, fatigue and, on a world with the equipment tab, equipment are
//! copied likewise, but only while some reader watches it ([`WorldFeed::probed`]).

use super::feed_recorder::{FeedRecorder, Handoff};
use super::feed_settings;
use super::feed_tick::{self as ft, CacheCell, FeedTick, ItemRow, NpcRow, PlaceRow, PlayerRow};
use super::feed_wire::{self as fw, Buf, Cell, Delta, Details, Keys, Row, RowRef, WireError};
use crate::model::GameWorld;
use crate::npc::npc_ai::in_wilderness;
use fastrsc_java::map::LinkedHashMap;
use std::collections::{HashMap, HashSet, VecDeque};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, OnceLock};
use std::thread::JoinHandle;
use std::time::Duration;

pub use super::feed_wire::{
    AMOUNT, BUBBLE, BUBBLE_TICK, COMBAT, DIALOGUE, DIR, DMG, DMG_TICK, FLAGS, GROUP, HIDDEN_STAFF, HP, ID, IN_COMBAT,
    KEY, LOOK, MAX_HP, MSG, MSG_TICK, NAME, NAMED, NOTED, OPTED_OUT, PUBLIC_ITEM, SKULLED, WIDTH, WILDERNESS, WORN, X,
    Z, object_key,
};

/// Samples between the threads: one being filled, one being read, two waiting.
pub const SAMPLES: usize = 4;
/// Frames a reader may be behind before it is sent a full snapshot instead: about 2.7 minutes of 640 ms ticks.
pub const READER_FRAMES: usize = 256;
/// The most players one reader watches.
pub const WATCH_MAX: usize = feed_settings::WATCH_MAX as usize;
const LINE_FLAGS: i64 = DIALOGUE | NAMED;
/// How long the game's client shows a line over a head and a bubble, 150 of its 20 ms cycles (PacketHandler.java:1896,
/// 2614, 2644, 2666; mudclient.java:397, 11831-11841), and a hit splat, while its 200-cycle combat timer is above 150
/// (PacketHandler.java:1916, 2686; mudclient.java:6604, 6808).
pub const LINE_SHOWN_MS: i64 = 3_000;
pub const BUBBLE_SHOWN_MS: i64 = 3_000;
pub const SPLAT_SHOWN_MS: i64 = 1_000;
/// How long a player's name still counts as one after the player leaves the world: a line said as it leaves, or a
/// plugin's line naming it after, is still [`NAMED`].
pub const NAMES_KEPT_MS: i64 = 60_000;
/// The tick of a world whose feed is not told its own: authentic's (game_tick 640).
pub const DEFAULT_TICK_MS: i32 = 640;
const PLAYER_KEYS: usize = 2048;

pub const COLUMNS: [&str; WIDTH] = [
    "key",
    "id",
    "x",
    "z",
    "name",
    "dir",
    "inCombat",
    "hp",
    "maxHp",
    "combatLvl",
    "appearance",
    "skulled",
    "dmg",
    "dmgTick",
    "msg",
    "msgTick",
    "bubble",
    "bubbleTick",
    "flags",
    "group|amount",
    "noted",
    "worn",
];

/// What the hello frame names.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Identity {
    pub world: i32,
    pub realm: String,
    pub name: String,
    pub interval: i32,
}

/// Where the feed's lines go.
pub type Log = Arc<dyn Fn(&str) + Send + Sync>;

/// A frame as the readers share it.
pub type Frame = Arc<[u8]>;

/// What a reader's queue holds: a frame, or the feed's close.
enum Queued {
    Frame(Frame),
    Closed,
}

/// The feed thread's side of a reader: the players it watches, ascending, and those of them it has just begun to
/// watch.
#[derive(Default)]
struct Watching {
    watching: Vec<i32>,
    fresh: HashSet<i32>,
}

/// A reader of the feed in the world's process: its frames waiting, at most its capacity, each a binary frame after
/// its length ([`super::feed_wire`]), the hello first, or a JSON line.
pub struct Reader {
    frames: Mutex<VecDeque<Queued>>,
    arrived: Condvar,
    capacity: usize,
    /// Whether it reads the binary frames, each after its length; else the JSON lines.
    pub binary: bool,
    needs_full: AtomicBool,
    /// Whether the feed closed: nothing more comes once its frames are read.
    closed: AtomicBool,
    /// Whether a poll is to return at once, as an interrupted thread's wait does.
    interrupted: AtomicBool,
    /// A watch asked for and not yet taken by the feed's thread: player indexes, ascending and distinct.
    pending: Mutex<Option<Vec<i32>>>,
    /// The players its last watch named, ascending, from the watch on: what [`WorldFeed::probed`] is made of.
    asked: Mutex<Vec<i32>>,
    watch: Mutex<Watching>,
}

impl Reader {
    fn new(capacity: usize, binary: bool) -> Reader {
        Reader {
            frames: Mutex::new(VecDeque::new()),
            arrived: Condvar::new(),
            capacity,
            binary,
            needs_full: AtomicBool::new(true),
            closed: AtomicBool::new(false),
            interrupted: AtomicBool::new(false),
            pending: Mutex::new(None),
            asked: Mutex::new(Vec::new()),
            watch: Mutex::new(Watching::default()),
        }
    }

    /// `frame` queued, or false when the reader is full.
    fn offer(&self, q: Queued) -> bool {
        let mut f = lock(&self.frames);
        if f.len() >= self.capacity {
            return false;
        }
        f.push_back(q);
        self.arrived.notify_all();
        true
    }

    fn clear(&self) {
        lock(&self.frames).clear();
    }

    /// The next frame, waiting up to `timeout` for one; none when none came, or the feed closed
    /// ([`Reader::closed`]). A reader that falls [`READER_FRAMES`] frames behind loses what it has not read and is
    /// sent a full snapshot next.
    pub fn poll(&self, timeout: Duration) -> Option<Frame> {
        let mut f = lock(&self.frames);
        if f.is_empty() && !self.interrupted.load(Ordering::SeqCst) {
            f = self.arrived.wait_timeout(f, timeout).unwrap_or_else(|e| e.into_inner()).0;
        }
        match f.pop_front()? {
            Queued::Frame(frame) => Some(frame),
            Queued::Closed => {
                self.closed.store(true, Ordering::SeqCst);
                None
            }
        }
    }

    /// A poll waiting now returns, and every later one without waiting: `Thread.interrupt` of its reader's thread.
    pub fn interrupt(&self) {
        let _f = lock(&self.frames);
        self.interrupted.store(true, Ordering::SeqCst);
        self.arrived.notify_all();
    }

    /// The next frame queued, none waiting; for a feed with no thread of its own.
    pub fn take(&self) -> Option<Frame> {
        self.poll(Duration::ZERO)
    }

    /// Whether the feed closed and every frame before it was read.
    pub fn closed(&self) -> bool {
        self.closed.load(Ordering::SeqCst)
    }
}

/// The feed thread's: the world as the last sample left it.
struct State {
    players: Vec<Option<RowRef>>,
    npcs: Vec<Option<RowRef>>,
    ground: LinkedHashMap<i32, RowRef>,
    /// The scenery and boundaries that differ from the world's boot, by [`object_key`].
    objects: LinkedHashMap<i32, RowRef>,
    walls: LinkedHashMap<i32, RowRef>,
    /// Each place that differs ([`super::feed_recorder::place`]), and the keys of its rows.
    place_rows: HashMap<i64, Vec<i32>>,
    tick: i64,
    full_frame: Option<(i64, Frame)>,
    full_binary: Option<(i64, Frame)>,
    /// The keys every binary reader holds, which a binary frame's ranks count among.
    held_players: Keys,
    held_npcs: Keys,
    held_ground: Keys,
    held_objects: Keys,
    held_walls: Keys,
    /// Per player key, whether the sample's chat carries its line over the head.
    overhead: Vec<bool>,
    /// The players' names as [`words`] gives them, each with how many players bear it.
    names: HashMap<String, i32>,
    /// The names of players gone from the world, each with the tick it went at, kept [`NAMES_KEPT_MS`].
    departed: HashMap<String, i64>,
    /// The most words any name of `names` has had.
    name_words: usize,
    /// The sample's rows with a new [`DIALOGUE`] line, checked for names once every row of the sample is in: an
    /// NPC's when true, by key.
    said: Vec<(bool, usize)>,
    /// The last details of each watched player in the world, by index.
    details: HashMap<i32, Details>,
    /// The probe the kept details were last pruned for.
    pruned: Option<Arc<Vec<i32>>>,
}

/// One sample's changes, by class.
pub struct Sample {
    pub tick: i64,
    pub players: Delta,
    pub npcs: Delta,
    pub ground: Delta,
    pub objects: Delta,
    pub walls: Delta,
}

struct Shared {
    identity: Identity,
    tick_ms: i32,
    log: Log,
    free: Mutex<VecDeque<FeedTick>>,
    ready: Mutex<VecDeque<FeedTick>>,
    /// The feed's thread lost its state: the next sample the game thread takes is skipped, and the one after full.
    resync: AtomicBool,
    readers: Mutex<Vec<Arc<Reader>>>,
    /// The players whose details the game thread copies: every index, under one generation ([`every_player`]), while
    /// any reader reads, else none.
    watched: Mutex<Option<Arc<Vec<i32>>>>,
    /// The players some reader watches, whose details past the inventory and bank the game thread copies, and the
    /// last generation it gave an index.
    probed: Mutex<(Option<Arc<Vec<i32>>>, i32)>,
    /// Raised for each sample handed over and each watch asked: the feed's thread waits on it.
    wake: Mutex<bool>,
    woken: Condvar,
    samples: AtomicU64,
    resyncs: AtomicU64,
    closing: AtomicBool,
    state: Mutex<State>,
    hello: Frame,
    binary_hello: Frame,
}

/// One world's feed.
pub struct WorldFeed {
    shared: Arc<Shared>,
    thread: Mutex<Option<JoinHandle<()>>>,
    watcher: Mutex<Option<JoinHandle<()>>>,
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

/// Every player index, each under generation 1.
fn every_player() -> Arc<Vec<i32>> {
    static EVERY: OnceLock<Arc<Vec<i32>>> = OnceLock::new();
    EVERY.get_or_init(|| Arc::new((0..PLAYER_KEYS as i32).flat_map(|i| [i, 1]).collect())).clone()
}

/// The game thread's side: the recorder's handoff.
struct FeedHandoff(Arc<Shared>);

impl Handoff for FeedHandoff {
    fn take(&mut self) -> Option<FeedTick> {
        if self.0.resync.swap(false, Ordering::SeqCst) {
            return None;
        }
        lock(&self.0.free).pop_front()
    }

    fn give(&mut self, t: FeedTick) {
        {
            let mut ready = lock(&self.0.ready);
            assert!(ready.len() < SAMPLES, "a sample more than the feed has");
            ready.push_back(t);
        }
        self.0.raise();
    }

    fn back(&mut self, t: FeedTick) {
        lock(&self.0.free).push_back(t);
    }

    fn watched(&mut self) -> Option<Arc<Vec<i32>>> {
        lock(&self.0.watched).clone()
    }

    fn probed(&mut self) -> Option<Arc<Vec<i32>>> {
        lock(&self.0.probed).0.clone()
    }
}

impl Shared {
    fn raise(&self) {
        *lock(&self.wake) = true;
        self.woken.notify_all();
    }

    fn readers(&self) -> Vec<Arc<Reader>> {
        lock(&self.readers).clone()
    }

    fn probe(&self) -> Option<Arc<Vec<i32>>> {
        lock(&self.probed).0.clone()
    }
}

impl WorldFeed {
    /// A feed with nothing started, of a world whose tick is `tick_ms` long: [`WorldFeed::step`] applies each sample,
    /// [`WorldFeed::subscribe`] reads it.
    pub fn new(identity: Identity, tick_ms: i32, log: Log) -> WorldFeed {
        let hello: Frame = hello_json(&identity, tick_ms).into();
        let binary_hello: Frame =
            fw::hello(identity.world, &identity.realm, &identity.name, identity.interval, tick_ms).into();
        let free = (0..SAMPLES).map(|_| FeedTick::new()).collect();
        WorldFeed {
            shared: Arc::new(Shared {
                identity,
                tick_ms,
                log,
                free: Mutex::new(free),
                ready: Mutex::new(VecDeque::new()),
                resync: AtomicBool::new(false),
                readers: Mutex::new(Vec::new()),
                watched: Mutex::new(None),
                probed: Mutex::new((None, 0)),
                wake: Mutex::new(false),
                woken: Condvar::new(),
                samples: AtomicU64::new(0),
                resyncs: AtomicU64::new(0),
                closing: AtomicBool::new(false),
                state: Mutex::new(State {
                    players: vec![None; PLAYER_KEYS],
                    npcs: vec![None; crate::model::game_world::NPC_CAPACITY],
                    ground: LinkedHashMap::new(),
                    objects: LinkedHashMap::new(),
                    walls: LinkedHashMap::new(),
                    place_rows: HashMap::new(),
                    tick: -1,
                    full_frame: None,
                    full_binary: None,
                    held_players: Keys::default(),
                    held_npcs: Keys::default(),
                    held_ground: Keys::default(),
                    held_objects: Keys::default(),
                    held_walls: Keys::default(),
                    overhead: vec![false; PLAYER_KEYS],
                    names: HashMap::new(),
                    departed: HashMap::new(),
                    name_words: 1,
                    said: Vec::new(),
                    details: HashMap::new(),
                    pruned: None,
                }),
                hello,
                binary_hello,
            }),
            thread: Mutex::new(None),
            watcher: Mutex::new(None),
        }
    }

    /// The feed of a world whose tick is `tick_ms` long, its thread started.
    pub fn start(identity: Identity, tick_ms: i32, log: Log) -> WorldFeed {
        let interval = identity.interval;
        let name = identity.name.clone();
        let f = WorldFeed::new(identity, tick_ms, log);
        let shared = f.shared.clone();
        let thread = std::thread::Builder::new()
            .name(format!("{name} : world feed"))
            .spawn(move || run(&shared))
            .expect("the world feed's thread starts");
        *lock(&f.thread) = Some(thread);
        (f.shared.log)(&format!("world feed: on, a sample every {interval} tick(s)"));
        f
    }

    /// The recorder of `world`'s game thread, which hands this feed its samples.
    pub fn recorder(&self, world: &mut GameWorld) -> FeedRecorder {
        FeedRecorder::new(world, Box::new(FeedHandoff(self.shared.clone())), i64::from(self.shared.identity.interval))
    }

    /// Samples applied so far.
    pub fn samples(&self) -> u64 {
        self.shared.samples.load(Ordering::SeqCst)
    }

    /// Full snapshots sent to readers that fell behind.
    pub fn resyncs(&self) -> u64 {
        self.shared.resyncs.load(Ordering::SeqCst)
    }

    pub fn readers(&self) -> usize {
        lock(&self.shared.readers).len()
    }

    /// The players some reader watches: pairs of an index and the generation it was last added under, ascending by
    /// index.
    pub fn probed(&self) -> Option<Arc<Vec<i32>>> {
        self.shared.probe()
    }

    /// Answers the watches asked, then applies one sample waiting, if any; for a feed with no thread of its own.
    pub fn step(&self) -> bool {
        step(&self.shared)
    }

    /// A reader of the feed's binary frames, its hello first, then a full snapshot; [`WorldFeed::unsubscribe`] when
    /// done.
    pub fn subscribe(&self) -> Arc<Reader> {
        self.subscribe_with(READER_FRAMES, true, true)
    }

    /// A reader of the feed's JSON lines, its hello first, then a full snapshot.
    pub fn subscribe_json(&self) -> Arc<Reader> {
        self.subscribe_with(READER_FRAMES, false, true)
    }

    /// A reader of the feed's binary frames or JSON lines, `capacity` frames at most, a full snapshot first, its hello
    /// before it with `hello`.
    pub fn subscribe_with(&self, capacity: usize, binary: bool, hello: bool) -> Arc<Reader> {
        let r = Arc::new(Reader::new(capacity + usize::from(hello), binary));
        if hello {
            let h = if binary { self.shared.binary_hello.clone() } else { self.shared.hello.clone() };
            r.offer(Queued::Frame(h));
        }
        if self.shared.closing.load(Ordering::SeqCst) {
            r.offer(Queued::Closed);
        }
        lock(&self.shared.readers).push(r.clone());
        *lock(&self.shared.watched) = Some(every_player());
        r
    }

    pub fn unsubscribe(&self, r: &Arc<Reader>) {
        unsubscribe(&self.shared, r);
    }

    /// Sets the players `r` watches: indexes from 0 to 2047, at most [`WATCH_MAX`] of them, any order, repeats counted
    /// once. The feed's thread answers it at once with what it keeps of the players newly watched.
    pub fn watch(&self, r: &Reader, players: &[i32]) -> Result<(), String> {
        watch(&self.shared, r, players)
    }

    /// The JSON hello frame.
    pub fn hello(&self) -> Frame {
        self.shared.hello.clone()
    }

    /// The binary hello frame, after its length.
    pub fn binary_hello(&self) -> Frame {
        self.shared.binary_hello.clone()
    }

    /// The keys the binary readers hold, per class, after the last sample; for tests.
    pub fn held_for_test(&self) -> Vec<Vec<i32>> {
        let s = lock(&self.shared.state);
        vec![
            s.held_players.to_vec(),
            s.held_npcs.to_vec(),
            s.held_ground.to_vec(),
            s.held_objects.to_vec(),
            s.held_walls.to_vec(),
        ]
    }

    /// Whether `line` holds the name of a player in the world, or one gone within [`NAMES_KEPT_MS`].
    pub fn names_a_player(&self, line: &str) -> bool {
        names_a_player(&lock(&self.shared.state), line)
    }

    /// Reads the feed in the process until it closes, watching the details of the players at indexes 0 to `n` less
    /// one ([`feed_settings::FeedSettings::watch`]), and logs at the close how many frames it read and how many of them
    /// were details.
    pub fn watch_first(&self, n: i32) {
        let r = self.subscribe();
        let all: Vec<i32> = (0..n).collect();
        if let Err(e) = self.watch(&r, &all) {
            (self.shared.log)(&format!("world feed: {e}"));
        }
        (self.shared.log)(&format!("world feed: watching players 0 to {} in the process", n - 1));
        let shared = self.shared.clone();
        let watcher = std::thread::Builder::new()
            .name(format!("{} : world feed watch", shared.identity.name))
            .spawn(move || {
                let mut frames: u64 = 0;
                let mut details: u64 = 0;
                while !r.closed() {
                    let Some(f) = r.poll(Duration::from_secs(1)) else { continue };
                    frames += 1;
                    let mut at = 0;
                    while f[at] & 0x80 != 0 {
                        at += 1;
                    }
                    if f.len() > at + 1 && f[at + 1] == fw::DETAILS {
                        details += 1;
                    }
                }
                unsubscribe(&shared, &r);
                (shared.log)(&format!("world feed: the watch read {details} details frame(s) of {frames} frame(s)"));
            })
            .expect("the world feed's watch starts");
        *lock(&self.watcher) = Some(watcher);
    }

    /// The feed closed: its thread stopped, each reader handed the close after what it has queued (or instead of it,
    /// for one with no room).
    pub fn close(&self) {
        self.shared.closing.store(true, Ordering::SeqCst);
        self.shared.raise();
        if let Some(t) = lock(&self.thread).take() {
            let _ = t.join();
        }
        for r in self.shared.readers() {
            if !r.offer(Queued::Closed) {
                r.clear();
                r.offer(Queued::Closed);
            }
        }
        if let Some(w) = lock(&self.watcher).take() {
            let _ = w.join();
        }
    }
}

fn unsubscribe(shared: &Shared, r: &Arc<Reader>) {
    lock(&shared.readers).retain(|x| !Arc::ptr_eq(x, r));
    reprobe(shared);
}

fn watch(shared: &Shared, r: &Reader, players: &[i32]) -> Result<(), String> {
    let mut want = players.to_vec();
    want.sort_unstable();
    want.dedup();
    if want.len() > WATCH_MAX
        || !want.is_empty() && (want[0] < 0 || *want.last().expect("not empty") >= PLAYER_KEYS as i32)
    {
        return Err(format!("a watch names at most {WATCH_MAX} indexes from 0 to {}", PLAYER_KEYS - 1));
    }
    *lock(&r.asked) = want.clone();
    reprobe(shared);
    *lock(&r.pending) = Some(want);
    shared.raise();
    Ok(())
}

/// Makes the probe anew from every reader's watch: an index still watched keeps its generation, one newly watched
/// takes the next.
fn reprobe(shared: &Shared) {
    let mut on: Vec<i32> = Vec::new();
    for r in shared.readers() {
        on.extend(lock(&r.asked).iter());
    }
    on.sort_unstable();
    on.dedup();
    let mut probed = lock(&shared.probed);
    let was: Vec<i32> = probed.0.as_deref().cloned().unwrap_or_default();
    let mut next = Vec::with_capacity(2 * on.len());
    let mut w = 0;
    for i in on {
        while w < was.len() && was[w] < i {
            w += 2;
        }
        next.push(i);
        if w < was.len() && was[w] == i {
            next.push(was[w + 1]);
        } else {
            probed.1 += 1;
            next.push(probed.1);
        }
    }
    if next != was {
        probed.0 = if next.is_empty() { None } else { Some(Arc::new(next)) };
    }
}

fn run(shared: &Shared) {
    while !shared.closing.load(Ordering::SeqCst) {
        {
            let mut wake = lock(&shared.wake);
            if !*wake {
                wake = shared.woken.wait_timeout(wake, Duration::from_millis(200)).unwrap_or_else(|e| e.into_inner()).0;
            }
            *wake = false;
        }
        if shared.closing.load(Ordering::SeqCst) {
            return;
        }
        let mut state = lock(&shared.state);
        answer_watches(shared, &mut state);
        loop {
            let t = lock(&shared.ready).pop_front();
            let Some(t) = t else { break };
            apply(shared, &mut state, t);
        }
    }
}

fn step(shared: &Shared) -> bool {
    let mut state = lock(&shared.state);
    answer_watches(shared, &mut state);
    let t = lock(&shared.ready).pop_front();
    let Some(t) = t else { return false };
    apply(shared, &mut state, t);
    true
}

/// Takes each reader's new watch and sends it at once, as a details frame of its own, what the last sample left of
/// the players it has just begun to watch; one not yet copied (a login since) comes with the next sample. A reader
/// still owed its full snapshot takes its watch with that.
fn answer_watches(shared: &Shared, state: &mut State) {
    let probe = shared.probe();
    for r in shared.readers() {
        if r.needs_full.load(Ordering::SeqCst) {
            continue;
        }
        let Some(want) = lock(&r.pending).take() else { continue };
        let mut out = Vec::new();
        let mut w = lock(&r.watch);
        for &k in &want {
            if w.watching.binary_search(&k).is_ok() {
                continue;
            }
            match current(&probe, state.details.get(&k)) {
                Some(d) if d.name.is_some() => out.push(d.whole()),
                _ => {
                    w.fresh.insert(k);
                }
            }
        }
        w.watching = want;
        drop(w);
        if !out.is_empty() {
            match details_frame(&r, state.tick, &out) {
                Ok(f) => offer(shared, &r, f),
                Err(e) => (shared.log)(&format!("world feed: answering a watch failed: {e}")),
            }
        }
    }
}

fn details_frame(r: &Reader, tick: i64, out: &[Details]) -> Result<Frame, WireError> {
    Ok(if r.binary { fw::details(tick, out)?.into() } else { details_json(tick, out).into() })
}

/// Queues `frame` for `r`; a reader too far behind loses what it has not read and is owed a full snapshot.
fn offer(shared: &Shared, r: &Reader, frame: Frame) {
    if !r.offer(Queued::Frame(frame)) {
        r.clear();
        shared.resyncs.fetch_add(1, Ordering::SeqCst);
        r.needs_full.store(true, Ordering::SeqCst);
    }
}

/// `t` sent; it goes back to the game thread only once every frame of it is made: a full snapshot reads its ticks
/// timed.
fn apply(shared: &Shared, state: &mut State, t: FeedTick) {
    send(shared, state, &t);
    lock(&shared.free).push_back(t);
}

fn send(shared: &Shared, state: &mut State, t: &FeedTick) {
    let readers = shared.readers();
    let made = (|| -> Result<_, WireError> {
        let sample = delta(shared, state, t);
        let sampled = details(shared, state, t, &sample.players.r);
        let want_json = readers.iter().any(|r| !r.binary);
        let want_binary = readers.iter().any(|r| r.binary);
        let json: Option<Frame> = if want_json { Some(json(&sample, t).into()) } else { None };
        let binary: Option<Frame> = if want_binary {
            Some(binary(state, &sample, t)?.into())
        } else {
            fw::advance(&sample.players, &mut state.held_players);
            fw::advance(&sample.npcs, &mut state.held_npcs);
            fw::advance(&sample.ground, &mut state.held_ground);
            fw::advance(&sample.objects, &mut state.held_objects);
            fw::advance(&sample.walls, &mut state.held_walls);
            None
        };
        Ok((sampled, json, binary))
    })();
    let (sampled, json, binary) = match made {
        Ok(m) => m,
        Err(e) => {
            (shared.log)(&format!("world feed: a sample failed to apply; starting over from a full one: {e}"));
            state.players.fill(None);
            state.npcs.fill(None);
            state.ground.clear();
            state.objects.clear();
            state.walls.clear();
            state.place_rows.clear();
            state.names.clear();
            state.departed.clear();
            state.held_players.clear();
            state.held_npcs.clear();
            state.held_ground.clear();
            state.held_objects.clear();
            state.held_walls.clear();
            state.details.clear();
            for r in &readers {
                r.needs_full.store(true, Ordering::SeqCst);
            }
            shared.resync.store(true, Ordering::SeqCst);
            return;
        }
    };
    shared.samples.fetch_add(1, Ordering::SeqCst);
    for r in &readers {
        let delta = if r.binary { binary.clone() } else { json.clone() };
        let mut sent_full = false;
        let delta = delta.filter(|_| !r.needs_full.load(Ordering::SeqCst));
        if let Some(delta) = delta {
            if !r.offer(Queued::Frame(delta)) {
                r.clear();
                shared.resyncs.fetch_add(1, Ordering::SeqCst);
                let sent = full(shared, state, r.binary, t).is_some_and(|f| r.offer(Queued::Frame(f)));
                r.needs_full.store(!sent, Ordering::SeqCst);
                sent_full = sent;
            }
        } else if let Some(f) = full(shared, state, r.binary, t)
            && r.offer(Queued::Frame(f))
        {
            r.needs_full.store(false, Ordering::SeqCst);
            sent_full = true;
        }
        if !r.needs_full.load(Ordering::SeqCst) {
            send_details(shared, state, r, &sampled, sent_full);
        }
        lock(&r.watch).fresh.clear();
    }
}

/// The readers' new watches taken, what the game thread is to copy set (every player while any reader reads), and the
/// details `t` brought kept, with a record without a name for each player of `gone`, the sample's, that had details
/// kept. Returns them by index.
fn details(shared: &Shared, state: &mut State, t: &FeedTick, gone: &[i32]) -> HashMap<i32, Details> {
    let readers = shared.readers();
    for r in &readers {
        if let Some(want) = lock(&r.pending).take() {
            let mut w = lock(&r.watch);
            for &k in &want {
                if w.watching.binary_search(&k).is_err() {
                    w.fresh.insert(k);
                }
            }
            w.watching = want;
        }
    }
    // The last reader gone, the game thread stops copying; the first back, it copies every player afresh.
    *lock(&shared.watched) = if readers.is_empty() { None } else { Some(every_player()) };
    if readers.is_empty() {
        state.details.clear();
    }
    let probe = shared.probe();
    if !same_arc(&probe, &state.pruned) {
        for d in state.details.values_mut() {
            if let Some(c) = current(&probe, Some(d)) {
                *d = c;
            }
        }
        state.pruned = probe.clone();
    }
    let mut out = HashMap::new();
    for n in &t.details {
        let key = n.index;
        let was = state.details.get(&key);
        if (n.inv.is_none() || n.bank.is_none()) && was.is_none_or(|w| w.name.is_none()) {
            // The copy the record leaves a list as was let go (every reader gone, or a sample that failed to apply):
            // the next sample is full.
            shared.resync.store(true, Ordering::SeqCst);
            continue;
        }
        let inv = match &n.inv {
            Some(v) => Arc::new(v.clone()),
            None => was.expect("checked above").inv.clone(),
        };
        let bank = match &n.bank {
            Some(v) => Arc::new(v.clone()),
            None => was.expect("checked above").bank.clone(),
        };
        let lists =
            (if n.inv.is_none() { 0 } else { fw::DETAIL_INV }) | (if n.bank.is_none() { 0 } else { fw::DETAIL_BANK });
        let generation = probe_gen(&probe, key);
        // Copied under a probe since dropped: the game thread copies the player afresh under the new one.
        let m = n.more.as_ref().filter(|m| generation != 0 && m.generation == generation);
        let parts = m.map_or(0, |m| m.parts);
        let kept = was.filter(|w| generation != 0 && w.name.is_some() && w.generation == generation);
        let part = |bit: i32| m.filter(|_| parts & bit != 0);
        let skills = match part(fw::DETAIL_SKILLS) {
            Some(m) => Some(Arc::new(skills(m))),
            None => kept.and_then(|w| w.skills.clone()),
        };
        let quests = match part(fw::DETAIL_QUESTS) {
            Some(m) => m.quests.clone().map(Arc::new),
            None => kept.and_then(|w| w.quests.clone()),
        };
        let cache = match part(fw::DETAIL_CACHE) {
            Some(m) => m.cache.clone().map(Arc::new),
            None => kept.and_then(|w| w.cache.clone()),
        };
        let fatigue = match part(fw::DETAIL_FATIGUE) {
            Some(m) => m.fatigue,
            None => kept.map_or(-1, |w| w.fatigue),
        };
        let equipment = match part(fw::DETAIL_EQUIPMENT) {
            Some(m) => m.equipment.clone().map(Arc::new),
            None => kept.and_then(|w| w.equipment.clone()),
        };
        if lists | parts == 0 {
            continue;
        }
        let rec = Details {
            key,
            name: Some(n.name.clone()),
            inv,
            bank,
            skills,
            quests,
            cache,
            fatigue,
            equipment,
            generation,
            lists: lists | parts,
        };
        state.details.insert(key, rec.clone());
        out.insert(key, rec);
    }
    for &key in gone {
        if !out.contains_key(&key) && state.details.remove(&key).is_some() {
            out.insert(key, Details::gone(key));
        }
    }
    out
}

fn same_arc(a: &Option<Arc<Vec<i32>>>, b: &Option<Arc<Vec<i32>>>) -> bool {
    match (a, b) {
        (None, None) => true,
        (Some(a), Some(b)) => Arc::ptr_eq(a, b),
        _ => false,
    }
}

/// Each skill's current level, max level and experience in quarter points as stored, three longs a skill.
fn skills(m: &ft::More) -> Vec<i64> {
    let (Some(level), Some(max), Some(xp)) = (&m.level, &m.max, &m.xp) else { return Vec::new() };
    let mut out = Vec::with_capacity(3 * level.len());
    for k in 0..level.len() {
        out.push(i64::from(level[k]));
        out.push(i64::from(max[k]));
        out.push(crate::player::xp::stored(xp[k]));
    }
    out
}

/// The generation `probe` gives player `key`; 0 for one it does not probe.
fn probe_gen(probe: &Option<Arc<Vec<i32>>>, key: i32) -> i32 {
    let Some(probe) = probe else { return 0 };
    let (mut lo, mut hi) = (0i64, probe.len() as i64 / 2 - 1);
    while lo <= hi {
        let mid = (lo + hi) / 2;
        let at = probe[2 * mid as usize];
        if at < key {
            lo = mid + 1;
        } else if at > key {
            hi = mid - 1;
        } else {
            return probe[2 * mid as usize + 1];
        }
    }
    0
}

/// `d` without the parts copied under a probe of its player since dropped; none for none.
fn current(probe: &Option<Arc<Vec<i32>>>, d: Option<&Details>) -> Option<Details> {
    let d = d?;
    if d.name.is_none() || d.generation == 0 || d.generation == probe_gen(probe, d.key) {
        return Some(d.clone());
    }
    Some(d.lists_only())
}

/// Sends `r` the details of the players it watches: after a full snapshot (`full`) every one kept, else those
/// `sampled` brought and those kept of the players it has just begun to watch.
fn send_details(shared: &Shared, state: &State, r: &Reader, sampled: &HashMap<i32, Details>, full: bool) {
    let w = lock(&r.watch);
    if w.watching.is_empty() {
        return;
    }
    let probe = shared.probe();
    let mut out = Vec::new();
    for &k in &w.watching {
        let mut d = if full { current(&probe, state.details.get(&k)) } else { sampled.get(&k).cloned() };
        if d.is_none() && w.fresh.contains(&k) {
            d = current(&probe, state.details.get(&k));
        }
        if let Some(d) = d
            && !(full && d.name.is_none())
        {
            out.push(if full || w.fresh.contains(&k) { d.whole() } else { d });
        }
    }
    drop(w);
    if out.is_empty() {
        return;
    }
    let f = match details_frame(r, state.tick, &out) {
        Ok(f) => f,
        Err(e) => {
            (shared.log)(&format!("world feed: a details frame failed: {e}"));
            return;
        }
    };
    if !r.offer(Queued::Frame(f)) {
        r.clear();
        shared.resyncs.fetch_add(1, Ordering::SeqCst);
        r.needs_full.store(true, Ordering::SeqCst);
    }
}

/// The JSON `details` line of `records` at `tick`: each record carries the lists the binary one does, a list left out
/// being as the reader's last record of the player left it.
pub fn details_json(tick: i64, records: &[Details]) -> Vec<u8> {
    let mut j = Json::default();
    j.out.push_str(&format!("{{\"e\":\"details\",\"d\":{{\"tick\":{tick},\"players\":["));
    for (n, d) in records.iter().enumerate() {
        j.out.push_str(if n > 0 { ",{\"key\":" } else { "{\"key\":" });
        j.out.push_str(&d.key.to_string());
        j.out.push_str(",\"name\":");
        j.opt_string(d.name.as_deref());
        if d.name.is_some() {
            if d.lists & fw::DETAIL_INV != 0 {
                j.out.push_str(",\"inv\":");
                items(&mut j, &d.inv);
            }
            if d.lists & fw::DETAIL_BANK != 0 {
                j.out.push_str(",\"bank\":");
                items(&mut j, &d.bank);
            }
            if d.lists & fw::DETAIL_SKILLS != 0 {
                j.out.push_str(",\"skills\":[");
                let k = d.skills.as_deref().map_or(&[][..], Vec::as_slice);
                for (i, s) in k.chunks(3).enumerate() {
                    j.out.push_str(&format!("{}[{},{},{}]", if i > 0 { "," } else { "" }, s[0], s[1], s[2]));
                }
                j.out.push(']');
            }
            if d.lists & fw::DETAIL_QUESTS != 0 {
                j.out.push_str(",\"quests\":[");
                let q = d.quests.as_deref().map_or(&[][..], Vec::as_slice);
                for (i, s) in q.chunks(2).enumerate() {
                    j.out.push_str(&format!("{}[{},{}]", if i > 0 { "," } else { "" }, s[0], s[1]));
                }
                j.out.push(']');
            }
            if d.lists & fw::DETAIL_CACHE != 0 {
                j.out.push_str(",\"cache\":[");
                let c = d.cache.as_deref().map_or(&[][..], Vec::as_slice);
                for (i, (k, v)) in c.iter().enumerate() {
                    j.out.push_str(if i > 0 { ",[" } else { "[" });
                    j.string(k);
                    let (kind, value) = match v {
                        CacheCell::Int(n) => (0, n.to_string()),
                        CacheCell::Bool(b) => (2, b.to_string()),
                        CacheCell::Long(n) => (3, n.to_string()),
                        CacheCell::Str(s) => (1, Json::quoted(s)),
                    };
                    j.out.push_str(&format!(",{kind},{value}]"));
                }
                j.out.push(']');
            }
            if d.lists & fw::DETAIL_FATIGUE != 0 {
                j.out.push_str(&format!(",\"fatigue\":{}", d.fatigue));
            }
            if d.lists & fw::DETAIL_EQUIPMENT != 0 {
                j.out.push_str(",\"equipment\":[");
                let e = d.equipment.as_deref().map_or(&[][..], Vec::as_slice);
                for (i, s) in e.chunks(4).enumerate() {
                    j.out.push_str(&format!("{}[{},{},{},{}]", if i > 0 { "," } else { "" }, s[0], s[1], s[2], s[3]));
                }
                j.out.push(']');
            }
        }
        j.out.push('}');
    }
    j.out.push_str("]}}\n");
    j.out.into_bytes()
}

fn items(j: &mut Json, items: &[i32]) {
    j.out.push('[');
    for (i, s) in items.chunks(3).enumerate() {
        j.out.push_str(&format!("{}[{},{},{}]", if i > 0 { "," } else { "" }, s[0], s[1], s[2]));
    }
    j.out.push(']');
}

/// The world as it stands now, every row a new one, as a binary frame or the JSON line, with the ticks timed and the
/// memory read of `t`, the sample that brought it there; made once a sample, for the readers that need it. None when
/// it fails to write, which leaves the reader owed it.
fn full(shared: &Shared, state: &mut State, binary: bool, t: &FeedTick) -> Option<Frame> {
    let tick = state.tick;
    let held = if binary { &state.full_binary } else { &state.full_frame };
    if let Some((at, f)) = held
        && *at == tick
    {
        return Some(f.clone());
    }
    let p = shown(shared, tick, rows(&state.players));
    let n = shown(shared, tick, rows(&state.npcs));
    let g: Vec<RowRef> = state.ground.values().cloned().collect();
    let objects: Vec<RowRef> = state.objects.values().cloned().collect();
    let walls: Vec<RowRef> = state.walls.values().cloned().collect();
    if binary {
        let made = (|| -> Result<Vec<u8>, WireError> {
            let mut b = Buf::new();
            fw::head(&mut b, tick, true);
            fw::full_section(&mut b, &p, tick, false)?;
            fw::full_section(&mut b, &n, tick, false)?;
            fw::full_section(&mut b, &g, tick, false)?;
            b.new_section();
            // No chat, no teleport bubble and no projectile: a full snapshot carries none.
            b.uvarint(0);
            b.uvarint(0);
            b.uvarint(0);
            fw::ticks(&mut b, t);
            fw::full_section(&mut b, &objects, tick, true)?;
            fw::full_section(&mut b, &walls, tick, true)?;
            b.framed()
        })();
        match made {
            Ok(f) => {
                let f: Frame = f.into();
                state.full_binary = Some((tick, f.clone()));
                Some(f)
            }
            Err(e) => {
                (shared.log)(&format!("world feed: a full snapshot failed: {e}"));
                None
            }
        }
    } else {
        let mut j = Json::default();
        j.out.push_str(&format!("{{\"e\":\"tick\",\"d\":{{\"tick\":{tick},\"full\":true"));
        j.rows("players", &p);
        j.rows("npcs", &n);
        j.rows("ground", &g);
        j.rows("objects", &objects);
        j.rows("walls", &walls);
        ticks_json(&mut j, t);
        j.out.push_str("}}\n");
        let f: Frame = j.out.into_bytes().into();
        state.full_frame = Some((tick, f.clone()));
        Some(f)
    }
}

fn rows(by_index: &[Option<RowRef>]) -> Vec<RowRef> {
    by_index.iter().flatten().cloned().collect()
}

/// `rows`, each without the hit, line or bubble the game's client no longer shows at this tick.
fn shown(shared: &Shared, tick: i64, mut rows: Vec<RowRef>) -> Vec<RowRef> {
    for r in rows.iter_mut() {
        let dmg = stale(shared, tick, r, DMG_TICK, SPLAT_SHOWN_MS);
        let msg = stale(shared, tick, r, MSG_TICK, LINE_SHOWN_MS);
        let bubble = stale(shared, tick, r, BUBBLE_TICK, BUBBLE_SHOWN_MS);
        if dmg || msg || bubble {
            let mut c: Row = (**r).clone();
            if dmg {
                c[DMG] = Cell::Null;
                c[DMG_TICK] = Cell::Null;
            }
            if msg {
                c[MSG] = Cell::Null;
                c[MSG_TICK] = Cell::Null;
            }
            if bubble {
                c[BUBBLE] = Cell::Null;
                c[BUBBLE_TICK] = Cell::Null;
            }
            *r = Arc::new(c);
        }
    }
    rows
}

/// Whether the event whose tick is in column `col` is no longer shown at this tick: `shown_ms` past.
fn stale(shared: &Shared, tick: i64, row: &Row, col: usize, shown_ms: i64) -> bool {
    row[col].num().is_some_and(|at| (tick - at) * i64::from(shared.tick_ms) >= shown_ms)
}

/// The sample applied to the state: what it changed.
fn delta(shared: &Shared, state: &mut State, t: &FeedTick) -> Sample {
    state.tick = t.tick;
    state.said.clear();
    let mut dp = Delta::default();
    let mut dn = Delta::default();
    let mut dg = Delta::default();
    // Each row's change is put in its delta once every row of the sample is in, its names checked.
    let mut players_changed: Vec<(usize, Option<RowRef>)> = Vec::new();
    let mut npcs_changed: Vec<(usize, Option<RowRef>)> = Vec::new();
    let mut seen_players = if t.full { Some(vec![false; state.players.len()]) } else { None };
    let mut seen_npcs = if t.full { Some(vec![false; state.npcs.len()]) } else { None };
    for p in &t.players {
        let k = p.index as usize;
        let was = state.players[k].clone();
        let now = Arc::new(player(state, t, p, was.as_deref(), k));
        state.players[k] = Some(now.clone());
        if was.as_ref().is_none_or(|w| w[NAME] != now[NAME]) {
            if let Some(w) = &was {
                named(state, w, -1);
            }
            named(state, &now, 1);
        }
        players_changed.push((k, if p.bits & ft::NEW != 0 { None } else { was }));
        if let Some(seen) = &mut seen_players {
            seen[k] = true;
        }
    }
    for &k in &t.players_gone {
        let k = k as usize;
        if let Some(w) = state.players[k].take() {
            named(state, &w, -1);
            dp.gone(k as i32);
        }
    }
    for n in &t.npcs {
        let k = n.index as usize;
        let was = state.npcs[k].clone();
        let now = Arc::new(npc(state, t, n, was.as_deref(), k));
        state.npcs[k] = Some(now);
        npcs_changed.push((k, if n.bits & ft::NEW != 0 { None } else { was }));
        if let Some(seen) = &mut seen_npcs {
            seen[k] = true;
        }
    }
    for &k in &t.npcs_gone {
        if state.npcs[k as usize].take().is_some() {
            dn.gone(k);
        }
    }
    let mut seen_items: Option<HashSet<i32>> = if t.full { Some(HashSet::new()) } else { None };
    for g in &t.items {
        let now = Arc::new(item(g));
        let was = state.ground.put(g.key, now.clone());
        dg.changed(g.key, was, now);
        if let Some(seen) = &mut seen_items {
            seen.insert(g.key);
        }
    }
    for &k in &t.items_gone {
        if state.ground.remove(&k).is_some() {
            dg.gone(k);
        }
    }
    let mut dob = Delta::default();
    let mut dw = Delta::default();
    let mut seen_places: Option<HashSet<i64>> = if t.full { Some(HashSet::new()) } else { None };
    for s in &t.sceneries {
        let at = super::feed_recorder::place(s.kind, s.x, s.y, s.side);
        placed(state, at, s.kind, scenery_rows(s), &mut dob, &mut dw);
        if let Some(seen) = &mut seen_places {
            seen.insert(at);
        }
    }
    if t.full {
        let seen_places = seen_places.expect("a full sample's");
        let places: Vec<i64> = state.place_rows.keys().copied().collect();
        for at in places {
            if !seen_places.contains(&at) {
                placed(state, at, (at as u64 >> 48) as i32, Vec::new(), &mut dob, &mut dw);
            }
        }
        let seen_players = seen_players.expect("a full sample's");
        for (k, &seen) in seen_players.iter().enumerate() {
            if state.players[k].is_some() && !seen {
                let w = state.players[k].take().expect("checked above");
                named(state, &w, -1);
                dp.gone(k as i32);
            }
        }
        let seen_npcs = seen_npcs.expect("a full sample's");
        for (k, &seen) in seen_npcs.iter().enumerate() {
            if state.npcs[k].is_some() && !seen {
                state.npcs[k] = None;
                dn.gone(k as i32);
            }
        }
        let seen_items = seen_items.expect("a full sample's");
        let unseen: Vec<i32> = state.ground.keys().copied().filter(|k| !seen_items.contains(k)).collect();
        for k in unseen {
            state.ground.remove(&k);
            dg.gone(k);
        }
    }
    let said = std::mem::take(&mut state.said);
    for &(is_npc, k) in &said {
        let slot = if is_npc { &state.npcs[k] } else { &state.players[k] };
        let Some(row) = slot else { continue };
        let named = row[MSG].str().is_some_and(|m| names_a_player(state, m));
        if named {
            let slot = if is_npc { &mut state.npcs[k] } else { &mut state.players[k] };
            let row = Arc::make_mut(slot.as_mut().expect("checked above"));
            row[FLAGS] = Cell::Num(row[FLAGS].num().unwrap_or(0) | NAMED);
        }
    }
    for (k, was) in players_changed {
        let now = state.players[k].clone().expect("a row put this sample");
        dp.changed(k as i32, was, now);
    }
    for (k, was) in npcs_changed {
        let now = state.npcs[k].clone().expect("a row put this sample");
        dn.changed(k as i32, was, now);
    }
    if !state.departed.is_empty() {
        let (tick, tick_ms) = (state.tick, i64::from(shared.tick_ms));
        state.departed.retain(|_, at| (tick - *at) * tick_ms < NAMES_KEPT_MS);
    }
    Sample { tick: t.tick, players: dp, npcs: dn, ground: dg, objects: dob, walls: dw }
}

/// `row`'s name counted `by` more players.
fn named(state: &mut State, row: &Row, by: i32) {
    let Some(name) = row[NAME].str() else { return };
    let w = words(name).join(" ");
    if w.is_empty() {
        return;
    }
    if by > 0 {
        *state.names.entry(w.clone()).or_insert(0) += by;
        state.name_words = state.name_words.max(w.split(' ').count());
    } else {
        let left = match state.names.get_mut(&w) {
            Some(n) if *n + by > 0 => {
                *n += by;
                true
            }
            Some(_) => {
                state.names.remove(&w);
                false
            }
            None => false,
        };
        if !left {
            state.departed.insert(w, state.tick);
        }
    }
}

/// Whether `line` holds the name of a player in the world, or one gone within [`NAMES_KEPT_MS`], as its words, in any
/// case, whatever stands between them.
fn names_a_player(state: &State, line: &str) -> bool {
    let w = words(line);
    let mut sb = String::new();
    for i in 0..w.len() {
        sb.clear();
        for (n, word) in w[i..].iter().take(state.name_words).enumerate() {
            if n > 0 {
                sb.push(' ');
            }
            sb.push_str(word);
            if state.names.contains_key(&sb) || state.departed.contains_key(&sb) {
                return true;
            }
        }
    }
    false
}

/// `s`'s runs of letters and digits, lower case: a name's or a line's words. Java reads UTF-16 units with
/// `Character.toLowerCase` and `isLetterOrDigit`; this reads each character with Rust's: the same on every character
/// of the Basic Latin and Latin-1 letters a name or a line holds, and a supplementary character is one character here
/// where Java's two units are none.
pub fn words(s: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut w = String::new();
    for c in s.chars().chain(std::iter::once(' ')) {
        let c = lower(c);
        if c.is_alphanumeric() {
            w.push(c);
        } else if !w.is_empty() {
            out.push(std::mem::take(&mut w));
        }
    }
    out
}

/// `Character.toLowerCase` of one character: its single lower case, or itself where that is more than one.
fn lower(c: char) -> char {
    let mut l = c.to_lowercase();
    match (l.next(), l.next()) {
        (Some(one), None) => one,
        _ => c,
    }
}

/// A sample's JSON frame, its chat from `t`.
fn json(s: &Sample, t: &FeedTick) -> Vec<u8> {
    let mut j = Json::default();
    j.out.push_str(&format!("{{\"e\":\"tick\",\"d\":{{\"tick\":{}", s.tick));
    j.delta("players", &s.players);
    j.delta("npcs", &s.npcs);
    j.delta("ground", &s.ground);
    j.delta("objects", &s.objects);
    j.delta("walls", &s.walls);
    if !t.chats.is_empty() {
        j.out.push_str(",\"chat\":[");
        for (c, line) in t.chats.iter().enumerate() {
            if c > 0 {
                j.out.push(',');
            }
            j.out.push_str("{\"k\":");
            j.string(line.kind.name());
            j.out.push_str(",\"f\":");
            j.string(&line.from);
            if line.from_index >= 0 {
                j.out.push_str(&format!(",\"i\":{}", line.from_index));
            }
            if let Some(to) = &line.to {
                j.out.push_str(",\"t\":");
                j.string(to);
            }
            j.out.push_str(",\"m\":");
            j.string(&line.text);
            if !line.heard.is_empty() {
                let h: Vec<String> = line.heard.iter().map(i32::to_string).collect();
                j.out.push_str(&format!(",\"h\":[{}]", h.join(",")));
            }
            j.out.push('}');
        }
        j.out.push(']');
    }
    if !t.bubbles.is_empty() {
        j.out.push_str(",\"bubbles\":[");
        for (i, b) in t.bubbles.iter().enumerate() {
            let cells: Vec<String> = b.iter().map(i32::to_string).collect();
            j.out.push_str(&format!("{}[{}]", if i > 0 { "," } else { "" }, cells.join(",")));
        }
        j.out.push(']');
    }
    if !t.projectiles.is_empty() {
        j.out.push_str(",\"projectiles\":[");
        for (i, p) in t.projectiles.iter().enumerate() {
            let kinds = p[ft::R_KINDS];
            j.out.push_str(&format!(
                "{}[{}{},{}{},{}]",
                if i > 0 { "," } else { "" },
                if kinds & 1 != 0 { "\"npcs\"," } else { "\"players\"," },
                p[ft::R_FROM],
                if kinds & 2 != 0 { "\"npcs\"," } else { "\"players\"," },
                p[ft::R_TO],
                p[ft::R_TYPE]
            ));
        }
        j.out.push(']');
    }
    ticks_json(&mut j, t);
    j.out.push_str("}}\n");
    j.out.into_bytes()
}

/// The sample's live ticks timed, `"ticks": [[tick, µs, µs late, KiB allocated or null, players or null], ...]`, and
/// its memory read, `"memory": [[tick, KiB used, KiB committed, collections, ms paused, last pause's ms or null],
/// ...]`, each when there are any: [`fw::ticks`]'s, with each tick whole.
fn ticks_json(j: &mut Json, t: &FeedTick) {
    if !t.timed.is_empty() {
        j.out.push_str(",\"ticks\":[");
        for (i, r) in t.timed.iter().enumerate() {
            let allocated =
                if r[ft::T_ALLOCATED] < 0 { "null".to_string() } else { (r[ft::T_ALLOCATED] / 1_024).to_string() };
            let players = if r[ft::T_PLAYERS] < 0 { "null".to_string() } else { r[ft::T_PLAYERS].to_string() };
            j.out.push_str(&format!(
                "{}[{},{},{},{allocated},{players}]",
                if i > 0 { "," } else { "" },
                r[ft::T_TICK],
                r[ft::T_NANOS] / 1_000,
                r[ft::T_LATE] / 1_000
            ));
        }
        j.out.push(']');
    }
    if !t.memory.is_empty() {
        j.out.push_str(",\"memory\":[");
        for (i, m) in t.memory.iter().enumerate() {
            let last = if m[ft::M_LAST_PAUSE_MS] < 0 { "null".to_string() } else { m[ft::M_LAST_PAUSE_MS].to_string() };
            j.out.push_str(&format!(
                "{}[{},{},{},{},{},{last}]",
                if i > 0 { "," } else { "" },
                m[ft::M_TICK],
                m[ft::M_USED] / 1_024,
                m[ft::M_COMMITTED] / 1_024,
                m[ft::M_COLLECTIONS],
                m[ft::M_PAUSED_MS]
            ));
        }
        j.out.push(']');
    }
}

/// A sample's binary frame, its chat from `t`, ranked against the keys the readers held before it.
fn binary(state: &mut State, s: &Sample, t: &FeedTick) -> Result<Vec<u8>, WireError> {
    let mut b = Buf::new();
    fw::head(&mut b, s.tick, false);
    state.overhead.fill(false);
    let heads = fw::chat_heads(t, &state.players, s.tick, &mut state.overhead);
    fw::section(&mut b, &s.players, s.tick, &mut state.held_players, Some(&state.overhead), false)?;
    fw::section(&mut b, &s.npcs, s.tick, &mut state.held_npcs, None, false)?;
    fw::section(&mut b, &s.ground, s.tick, &mut state.held_ground, None, false)?;
    fw::chat(&mut b, t, &heads);
    fw::bubbles(&mut b, t);
    fw::projectiles(&mut b, t);
    fw::ticks(&mut b, t);
    fw::section(&mut b, &s.objects, s.tick, &mut state.held_objects, None, true)?;
    fw::section(&mut b, &s.walls, s.tick, &mut state.held_walls, None, true)?;
    b.framed()
}

fn num(v: i32) -> Cell {
    Cell::Num(i64::from(v))
}

fn player(state: &mut State, t: &FeedTick, r: &PlayerRow, was: Option<&Row>, k: usize) -> Row {
    let fresh = was.is_none() || r.bits & ft::NEW != 0;
    let was = if fresh { None } else { was };
    let mut row = fw::empty_row();
    row[KEY] = num(r.index);
    row[ID] = num(0);
    row[X] = num(r.x);
    row[Z] = num(r.y);
    row[NAME] = Cell::of(r.name.clone());
    row[DIR] = num(r.sprite);
    row[IN_COMBAT] = if r.bits & ft::IN_COMBAT != 0 { num(1) } else { Cell::Null };
    row[HP] = num(r.hits);
    row[MAX_HP] = num(r.max_hits);
    row[COMBAT] = if r.combat >= 0 { num(r.combat) } else { Cell::Null };
    row[LOOK] = match &r.look {
        Some(look) => Cell::Str(crate::player::look::token(look, 0, r.bits & ft::NO_SPRITES == 0)),
        None => was.map_or(Cell::Null, |w| w[LOOK].clone()),
    };
    row[SKULLED] = if r.bits & ft::SKULLED != 0 { num(1) } else { Cell::Null };
    let line = events(state, &mut row, was, t.tick, r.damage, r.overhead.as_deref(), r.bubble, r.bits, (false, k));
    let flags = (if in_wilderness(r.x, r.y) { WILDERNESS } else { 0 })
        | (if r.bits & ft::OPTED_OUT != 0 { OPTED_OUT } else { 0 })
        | (if r.bits & ft::HIDDEN != 0 { HIDDEN_STAFF } else { 0 })
        | line;
    row[FLAGS] = if flags != 0 { Cell::Num(flags) } else { Cell::Null };
    row[GROUP] = num(r.group);
    row[WORN] = match &r.equip {
        Some(gear) => Cell::of(super::feed_recorder::worn(gear)),
        None => was.map_or(Cell::Null, |w| w[WORN].clone()),
    };
    row
}

fn npc(state: &mut State, t: &FeedTick, r: &NpcRow, was: Option<&Row>, k: usize) -> Row {
    let fresh = was.is_none() || r.bits & ft::NEW != 0;
    let was = if fresh { None } else { was };
    let mut row = fw::empty_row();
    row[KEY] = num(r.index);
    row[ID] = num(r.id);
    row[X] = num(r.x);
    row[Z] = num(r.y);
    row[NAME] = Cell::of(r.name.clone());
    row[DIR] = num(r.sprite);
    row[IN_COMBAT] = if r.bits & ft::IN_COMBAT != 0 { num(1) } else { Cell::Null };
    row[HP] = num(r.hits);
    row[MAX_HP] = num(r.max_hits);
    row[COMBAT] = num(r.combat);
    let line = events(state, &mut row, was, t.tick, r.damage, r.overhead.as_deref(), -1, r.bits, (true, k));
    let flags = (if in_wilderness(r.x, r.y) { WILDERNESS } else { 0 }) | line;
    row[FLAGS] = if flags != 0 { Cell::Num(flags) } else { Cell::Null };
    row
}

fn item(r: &ItemRow) -> Row {
    let mut row = fw::empty_row();
    row[KEY] = num(r.key);
    row[ID] = num(r.id);
    row[X] = num(r.x);
    row[Z] = num(r.y);
    let flags = (if in_wilderness(r.x, r.y) { WILDERNESS } else { 0 }) | (if r.public { PUBLIC_ITEM } else { 0 });
    row[FLAGS] = if flags != 0 { Cell::Num(flags) } else { Cell::Null };
    row[AMOUNT] = num(r.amount);
    row[NOTED] = if r.noted { num(1) } else { Cell::Null };
    row
}

/// The rows of a place's record: the object there now, at its tile and direction; and with id -1, the booted one gone
/// from its tile and direction, when nothing stands there now or what does faces another way. None for a place back as
/// it booted.
fn scenery_rows(s: &PlaceRow) -> Vec<RowRef> {
    if s.now == s.booted {
        return Vec::new();
    }
    let mut out = Vec::with_capacity(2);
    if s.now != ft::SC_NONE {
        out.push(Arc::new(scenery_row(s.x, s.y, (s.now as u32 >> 3) as i32, s.now & 7, s.name.clone())));
    }
    if s.booted != ft::SC_NONE && (s.now == ft::SC_NONE || (s.now & 7) != (s.booted & 7)) {
        out.push(Arc::new(scenery_row(s.x, s.y, -1, s.booted & 7, None)));
    }
    out
}

fn scenery_row(x: i32, y: i32, id: i32, dir: i32, name: Option<String>) -> Row {
    let mut row = fw::empty_row();
    row[KEY] = num(object_key(x, y, dir));
    row[ID] = num(id);
    row[X] = num(x);
    row[Z] = num(y);
    row[NAME] = Cell::of(name);
    row[DIR] = num(dir);
    row[FLAGS] = if in_wilderness(x, y) { Cell::Num(WILDERNESS) } else { Cell::Null };
    row
}

/// Place `at`, of `kind`, now holds `rows`: the rows it held and holds no more gone, the rest put.
fn placed(state: &mut State, at: i64, kind: i32, rows: Vec<RowRef>, objects: &mut Delta, walls: &mut Delta) {
    let (cls, d) = if kind == 0 { (&mut state.objects, objects) } else { (&mut state.walls, walls) };
    let keys: Vec<i32> = rows.iter().map(|r| r[KEY].num().unwrap_or(0) as i32).collect();
    if let Some(held) = state.place_rows.get(&at) {
        for &k in held {
            if !keys.contains(&k) && cls.remove(&k).is_some() {
                d.gone(k);
            }
        }
    }
    for row in rows {
        let k = row[KEY].num().unwrap_or(0) as i32;
        let was = cls.put(k, row.clone());
        // Another object at the key is a row new to it, as live-map's WorldPool has it.
        d.changed(k, was.filter(|w| w[ID] == row[ID]), row);
    }
    if keys.is_empty() {
        state.place_rows.remove(&at);
    } else {
        state.place_rows.insert(at, keys);
    }
}

/// The last damage, line and bubble and the ticks they came at: this sample's, else the row's before. Returns the
/// line's flags: [`DIALOGUE`] for a new line not typed (its names checked when the sample is in), else the row's
/// before.
#[allow(clippy::too_many_arguments)]
fn events(
    state: &mut State,
    row: &mut Row,
    was: Option<&Row>,
    tick: i64,
    damage: i32,
    line: Option<&str>,
    bubble: i32,
    bits: i32,
    who: (bool, usize),
) -> i64 {
    if damage != crate::model::mob::NO_DAMAGE {
        row[DMG] = num(damage);
        row[DMG_TICK] = Cell::Num(tick);
    } else if let Some(w) = was {
        row[DMG] = w[DMG].clone();
        row[DMG_TICK] = w[DMG_TICK].clone();
    }
    let mut line_flags = 0;
    if let Some(line) = line {
        row[MSG] = Cell::Str(line.to_string());
        row[MSG_TICK] = Cell::Num(tick);
        if bits & ft::TYPED_LINE == 0 {
            line_flags = DIALOGUE;
            state.said.push(who);
        }
    } else if let Some(w) = was {
        row[MSG] = w[MSG].clone();
        row[MSG_TICK] = w[MSG_TICK].clone();
        line_flags = w[FLAGS].num().map_or(0, |f| f & LINE_FLAGS);
    }
    if bubble >= 0 {
        row[BUBBLE] = num(bubble);
        row[BUBBLE_TICK] = Cell::Num(tick);
    } else if let Some(w) = was {
        row[BUBBLE] = w[BUBBLE].clone();
        row[BUBBLE_TICK] = w[BUBBLE_TICK].clone();
    }
    line_flags
}

/// The JSON hello frame.
fn hello_json(id: &Identity, tick_ms: i32) -> Vec<u8> {
    let mut j = Json::default();
    j.out.push_str(&format!("{{\"e\":\"hello\",\"d\":{{\"world\":{},\"realm\":", id.world));
    j.string(&id.realm);
    j.out.push_str(",\"name\":");
    j.string(&id.name);
    j.out.push_str(&format!(",\"interval\":{},\"tickMs\":{tick_ms},\"columns\":[", id.interval));
    for (i, c) in COLUMNS.iter().enumerate() {
        if i > 0 {
            j.out.push(',');
        }
        j.string(c);
    }
    j.out.push_str(&format!(
        "],\"flags\":{{\"wilderness\":{WILDERNESS},\"optedOut\":{OPTED_OUT},\"hiddenStaff\":{HIDDEN_STAFF},\
         \"dialogue\":{DIALOGUE},\"named\":{NAMED},\"publicItem\":{PUBLIC_ITEM}}}}}}}\n"
    ));
    j.out.into_bytes()
}

/// The frames' JSON: numbers, strings, null, and rows with their trailing nulls cut.
#[derive(Default)]
pub struct Json {
    pub out: String,
}

impl Json {
    fn rows(&mut self, cls: &str, rows: &[RowRef]) {
        self.out.push_str(&format!(",\"{cls}\":{{\"u\":["));
        for (i, r) in rows.iter().enumerate() {
            if i > 0 {
                self.out.push(',');
            }
            self.row(r);
        }
        self.out.push_str("]}");
    }

    fn delta(&mut self, cls: &str, d: &Delta) {
        if d.empty() {
            return;
        }
        self.out.push_str(&format!(",\"{cls}\":{{"));
        let mut first = true;
        if !d.u.is_empty() {
            self.out.push_str("\"u\":[");
            for (i, r) in d.u.iter().enumerate() {
                if i > 0 {
                    self.out.push(',');
                }
                self.row(r);
            }
            self.out.push(']');
            first = false;
        }
        if !d.pk.is_empty() {
            self.out.push_str(if first { "\"p\":[" } else { ",\"p\":[" });
            for i in 0..d.pk.len() {
                if i > 0 {
                    self.out.push(',');
                }
                let (was, now) = (&d.p_was[i], &d.p_now[i]);
                self.out.push_str(&format!("[{}", d.pk[i]));
                for c in 1..WIDTH {
                    if was[c] != now[c] {
                        self.out.push_str(&format!(",{c},"));
                        self.value(&now[c]);
                    }
                }
                self.out.push(']');
            }
            self.out.push(']');
            first = false;
        }
        if !d.r.is_empty() {
            self.out.push_str(if first { "\"r\":[" } else { ",\"r\":[" });
            let r: Vec<String> = d.r.iter().map(i32::to_string).collect();
            self.out.push_str(&r.join(","));
            self.out.push(']');
        }
        self.out.push('}');
    }

    fn row(&mut self, row: &Row) {
        let last = row.iter().rposition(|c| !c.is_null());
        self.out.push('[');
        if let Some(last) = last {
            for (c, cell) in row[..=last].iter().enumerate() {
                if c > 0 {
                    self.out.push(',');
                }
                self.value(cell);
            }
        }
        self.out.push(']');
    }

    fn value(&mut self, v: &Cell) {
        match v {
            Cell::Null => self.out.push_str("null"),
            Cell::Num(n) => self.out.push_str(&n.to_string()),
            Cell::Str(s) => self.string(s),
        }
    }

    fn opt_string(&mut self, s: Option<&str>) {
        match s {
            None => self.out.push_str("null"),
            Some(s) => self.string(s),
        }
    }

    fn string(&mut self, s: &str) {
        let q = Json::quoted(s);
        self.out.push_str(&q);
    }

    /// `s` as a JSON string, escaped as the feed's Java escapes it.
    pub fn quoted(s: &str) -> String {
        let mut out = String::with_capacity(s.len() + 2);
        out.push('"');
        for c in s.chars() {
            match c {
                '"' => out.push_str("\\\""),
                '\\' => out.push_str("\\\\"),
                '\n' => out.push_str("\\n"),
                '\r' => out.push_str("\\r"),
                '\t' => out.push_str("\\t"),
                c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
                c => out.push(c),
            }
        }
        out.push('"');
        out
    }
}
