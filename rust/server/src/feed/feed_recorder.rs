//! The world feed's side on the game thread (`FeedRecorder`): at the cleanup phase of each sampled tick, after the
//! update packets went out and before the mobs' update flags are reset, it copies into a [`FeedTick`] what changed of
//! each player and NPC since the last sample, the ground items placed, taken, restacked or turned visible to every
//! player, the places whose scenery or boundary changed against the world's boot and the chat said, and hands the
//! sample on. It reads the world and changes nothing of it, draws no random number and never waits.
//!
//! The cleanup walks every player and NPC already; the recorder adds a few int compares to each, against what it last
//! copied of the index, and copies only what differs. What a player wears is read each sample and compared, a slot at
//! a time, with what was last copied, since an arrow spent changes no appearance.
//!
//! Scenery costs the game thread nothing until an object is registered or unregistered (the scenery journal): a
//! sample sorts the journal's places, and for each place reads the object standing there now and compares it with the
//! one the world booted with; only the places that differ are kept between samples, and a full sample is those
//! places, with no walk of the world. The boot's objects are read once, when the recorder is made.
//!
//! A watched player ([`Handoff::watched`]) has its inventory and bank compared, a list only when its writes moved,
//! and copied when they differ; a player not watched has neither read. A player a reader asks about
//! ([`Handoff::probed`]) has its skills, fatigue and equipment compared too, and its quests and cache read again only
//! when they took a write.
//!
//! This is the recorder the hosted engine's link makes for a world with no map feed ([`FeedRecorder::for_engine`]):
//! every tick sampled, each sample written by its [`EngineWire`] and taken back at once.
//!
//! The recorder lives in the world, on the game thread, and is reached from it alone: Java's check that a call comes
//! from the thread that began the first sample has nothing to guard here.

use super::engine_wire::EngineWire;
use super::feed_tick::{
    self as ft, CacheCell, ChatKind, ChatRow, Detail, FeedTick, ItemRow, More, NpcRow, PlaceRow, PlayerRow,
};
use crate::fault::Fault;
use crate::model::ground_item::shares_loot;
use crate::model::mob::{ChatLine, Mob, NO_DAMAGE};
use crate::model::player::party::PartyRef;
use crate::model::player::{CacheValue, ItemRef};
use crate::model::{GameWorld, ItemId, MobRef, NpcId, Player, PlayerId, game_world, npc};
use crate::persist::game_log_row::{GameLogRow, Table, Value};
use fastrsc_java::map::HashMap as JavaHashMap;
use fastrsc_world::map::world_area;
use std::collections::{HashMap, HashSet, VecDeque};
use std::sync::Arc;

/// What the samples go through: the world feed's queues, or the engine's one sample.
pub trait Handoff {
    /// A sample to fill, or none when none is free. Never waits.
    fn take(&mut self) -> Option<FeedTick>;

    /// The filled sample, for the feed's thread. Never waits.
    fn give(&mut self, t: FeedTick);

    /// A sample taken and not filled, unused.
    fn back(&mut self, t: FeedTick);

    /// The players whose details the readers watch: pairs of an index and the generation it was last added to the
    /// watch under, ascending by index; the same `Arc` until the watch changes, none for no player. Never waits.
    fn watched(&mut self) -> Option<Arc<Vec<i32>>> {
        None
    }

    /// The players whose skills, quests, cache, fatigue and equipment the readers watch, as [`Handoff::watched`]
    /// gives its players. Never waits.
    fn probed(&mut self) -> Option<Arc<Vec<i32>>> {
        None
    }
}

/// The process's memory: what is used and committed, the collections and their pauses' ms so far, the last pause's ms.
pub trait Memory {
    /// Into `into`: used, committed, collections, paused ms, the last pause's ms (-1 none).
    fn read(&mut self, into: &mut [i64; 5]);
}

/// A memory never read: nothing used, no collection. The engine built without its host reads no process.
pub struct Unread;

impl Memory for Unread {
    fn read(&mut self, into: &mut [i64; 5]) {
        *into = [0, 0, 0, 0, -1];
    }
}

/// The engine's handoff ([`FeedRecorder::for_engine`]): one sample, taken back as soon as it is given.
struct One(Option<FeedTick>);

impl Handoff for One {
    fn take(&mut self) -> Option<FeedTick> {
        self.0.take()
    }

    fn give(&mut self, t: FeedTick) {
        self.0 = Some(t);
    }

    fn back(&mut self, t: FeedTick) {
        self.0 = Some(t);
    }
}

/// Ticks timed and memory read that are kept for the next sample, at most; past it the oldest go.
pub const TIMED_HELD: usize = 256;
pub const MEMORY_HELD: usize = 64;
/// Upstream's hide-status setting (Player.java:582-588), which upstream's website map honours: hidden too.
const HIDE_ONLINE: &str = "setting_hide_online";
const INVISIBLE: &str = "invisible";
/// Lines kept between samples while none is free; past it they are dropped and counted.
pub const CHAT_HELD: usize = 10_000;
/// How long the client draws a teleport bubble: 51 of its 20 ms cycles (mudclient.java:12329-12341).
pub const BUBBLE_SHOWN_MS: i64 = 1_020;
/// A details record's bits for the parts a probed player's alone carry ([`More`]).
pub const DETAIL_SKILLS: i32 = 4;
pub const DETAIL_QUESTS: i32 = 8;
pub const DETAIL_CACHE: i32 = 16;
pub const DETAIL_FATIGUE: i32 = 32;
pub const DETAIL_EQUIPMENT: i32 = 64;
/// The flags of a bubble ([`ft::B_FLAGS`]), the world feed's flags column's.
const WILDERNESS: i32 = 1;
const OPTED_OUT: i32 = 2;
const HIDDEN_STAFF: i32 = 4;
/// The equipment tab's slots, two ints a slot of what a player wears: the item's id, -1 for none, and its amount.
pub const EQUIP_SLOTS: usize = ft::EQUIP_SLOTS;
/// The equipment tab's slot of each wield position, `Equipment.EquipmentSlot` (Equipment.java:895-908): large and
/// medium helmets the head, plate and chain bodies the body, plate legs and skirts the legs, the off hand the shield,
/// the main hand the weapon.
pub const TAB_SLOT: [usize; 14] = [0, 4, 6, 5, 3, 0, 4, 6, 7, 8, 2, 1, 10, 9];
/// The `skill_table` index of hits.
const SKILL_HITS: usize = crate::login::skill_table::HITS;

/// Per player index: x, y, sprite, hits, max hits, group, bits, the sample it was last seen in, iron man, party,
/// opponent, appearance's bytes.
const PL: usize = 12;
/// Per NPC index: x, y, sprite, hits, max hits, bits, opponent.
const NL: usize = 7;

/// A line said since the last sample: kind, speaker, speaker's index, to whom, the line.
struct Said {
    kind: ChatKind,
    from: String,
    from_index: i32,
    to: Option<String>,
    text: String,
}

/// An item sampled that not every player sees yet, and the game time from which every player will.
#[derive(Clone, Copy)]
struct Private {
    from: i64,
    item: ItemId,
}

/// `java.util.PriorityQueue` of [`Private`]s by `from`: its binary heap, so that items of the same time leave it in
/// the JDK's order.
#[derive(Default)]
struct Privates {
    queue: Vec<Private>,
}

impl Privates {
    fn add(&mut self, x: Private) {
        let mut k = self.queue.len();
        self.queue.push(x);
        while k > 0 {
            let parent = (k - 1) >> 1;
            let e = self.queue[parent];
            if x.from >= e.from {
                break;
            }
            self.queue[k] = e;
            k = parent;
        }
        self.queue[k] = x;
    }

    fn peek(&self) -> Option<&Private> {
        self.queue.first()
    }

    fn poll(&mut self) -> Option<Private> {
        if self.queue.is_empty() {
            return None;
        }
        let result = self.queue[0];
        let x = self.queue.pop().expect("a queue of one or more");
        let n = self.queue.len();
        if n > 0 {
            let mut k = 0;
            let half = n >> 1;
            while k < half {
                let mut child = (k << 1) + 1;
                let mut c = self.queue[child];
                let right = child + 1;
                if right < n && c.from > self.queue[right].from {
                    child = right;
                    c = self.queue[child];
                }
                if x.from <= c.from {
                    break;
                }
                self.queue[k] = c;
                k = child;
            }
            self.queue[k] = x;
        }
        Some(result)
    }

    fn drain(&mut self) -> std::vec::Drain<'_, Private> {
        self.queue.drain(..)
    }
}

/// What was last copied of a probed player's parts past its inventory and bank.
struct Probed {
    who: PlayerId,
    generation: i32,
    level: Vec<i32>,
    max: Vec<i32>,
    xp: Vec<i64>,
    quest_writes: i64,
    quests: Vec<i32>,
    cache_writes: i64,
    last_spell_cast: i64,
    open_pk_points: i64,
    cache: Vec<(String, CacheCell)>,
    fatigue: i32,
    equipment: Vec<i32>,
}

/// A line heard, and its key among the heard lines.
struct Line {
    kind: ChatKind,
    from: String,
    to: Option<String>,
    text: String,
    key: String,
}

/// The player indices a line was sent to, as a set: a line's readers are handed over each once, ascending.
#[derive(Default)]
pub struct Heard {
    bits: Vec<u64>,
}

impl Heard {
    pub fn add(&mut self, index: i32) {
        let w = (index as u32 >> 6) as usize;
        if w >= self.bits.len() {
            let to = (w + 1).max(self.bits.len() * 2);
            self.bits.resize(to, 0);
        }
        self.bits[w] |= 1u64 << (index & 63);
    }

    /// Each index once, ascending.
    pub fn distinct_sorted(&self) -> Vec<i32> {
        let mut a = Vec::new();
        for (w, &b) in self.bits.iter().enumerate() {
            let mut b = b;
            while b != 0 {
                a.push(((w << 6) as u32 + b.trailing_zeros()) as i32);
                b &= b - 1;
            }
        }
        a
    }
}

/// The world feed's recorder of a world.
pub struct FeedRecorder {
    /// Whether what a player wears is its equipment, else its wielded inventory items (Inventory.java:45-60).
    equipment_tab: bool,
    interval: i64,
    /// The world's tick in ms, which a bubble's showing is counted in.
    game_tick: i64,
    handoff: Box<dyn Handoff>,
    t: Option<FeedTick>,
    full: bool,
    /// The tick of the last cleanup begun, sampled or not: a bubble shown since is of the tick after it.
    last_begun: i64,
    /// Samples taken, which stamp what each was seen in.
    sample: i32,
    dropped: i64,
    failures: i64,
    chat_dropped: i64,

    // By player index: who held it at the last sample, and what was copied of it.
    p_who: Vec<Option<PlayerId>>,
    p_last: Vec<i32>,
    /// Per index: its [`Mob::last_move`] at the last sample it was copied in.
    p_move: Vec<i64>,
    p_cache_writes: Vec<i64>,
    p_cache_bits: Vec<i32>,
    p_look_pending: Vec<bool>,
    /// Per index: its `Player::appearance_id` at the last sample it was copied in.
    p_appearance: Vec<i32>,
    /// Per index: what it wore at the last sample it was copied in.
    p_equip: Vec<i32>,
    equip: [i32; 2 * EQUIP_SLOTS],
    p_high: usize,

    // The watched players' details, by index: what was last copied, and under which generation of the watch.
    /// The watch read at the last sampled tick's begin, the very `Arc` the handoff gave.
    watch: Option<Arc<Vec<i32>>>,
    /// Per index, the generation it is watched under; 0 for an index not watched.
    watch_gen: Vec<i32>,
    d_who: Vec<Option<PlayerId>>,
    d_gen: Vec<i32>,
    d_inv: Vec<Option<Vec<i32>>>,
    d_bank: Vec<Option<Vec<i32>>>,
    /// Per index, the inventory's and the bank's writes at that copy.
    d_inv_writes: Vec<i64>,
    d_bank_writes: Vec<i64>,
    /// The probe read at the last sampled tick's begin.
    probe: Option<Arc<Vec<i32>>>,
    /// Per index, the generation it is probed under; 0 for an index not probed.
    probe_gen: Vec<i32>,
    /// Per probed index, what was last copied of it; none for nothing yet.
    probed: Vec<Option<Probed>>,
    /// Whether a save writes the player's open PK points into its cache (`want_openpk_points`).
    open_pk_points: bool,

    // By NPC index.
    n_who: Vec<Option<NpcId>>,
    n_last: Vec<i32>,
    n_move: Vec<i64>,

    /// Each item's feed key.
    item_keys: HashMap<ItemId, i32>,
    /// The next ground item's key.
    pub next_item_key: i32,
    item_keys_wrapped: bool,
    /// The items sampled that not every player sees yet, by the game time from which every player will, each once:
    /// what samples one again in the first sample at or after that time, though nothing in the journal says it
    /// changed. Each is held while it is queued.
    privates: Privates,
    private_items: HashSet<ItemId>,

    /// The object each place held at the world's boot (its spawns), the first registered there.
    booted: HashMap<i64, i32>,
    /// The places whose object differs from the booted one now, with the object there ([`ft::SC_NONE`] none).
    changed: JavaHashMap<i64, i32>,
    places: Vec<i64>,

    /// Chat said since the last sample.
    chat: Vec<Said>,
    parties: i32,

    /// Whose game clients were sent each line said since the last sample, by its [`line_key`]: their indices.
    heard: HashMap<String, Heard>,
    /// The line [`FeedRecorder::heard_line`] last met: a line goes to its readers one after another.
    last_line: Option<Line>,
    /// By speaker index, the public line whose readers are held: each viewer's update meets the speakers in its own
    /// order, so the lines go to their readers interleaved.
    public_line: Vec<Option<Line>>,
    public_high: usize,
    /// Lines' keys made for the heard lines, for the tests.
    pub keys_made: i64,
    /// Bubbles shown since the last sample, and the tick each was shown on.
    bubbles: Vec<[i32; ft::BUBBLE]>,
    bubble_ticks: Vec<i64>,
    bubbles_dropped: i64,

    /// The ticks timed since the last sample, and the memory read since.
    timed: VecDeque<[i64; ft::TIMED]>,
    memory: VecDeque<[i64; ft::MEMORY]>,
    /// The collections and paused ms the next memory record's are counted from; -1 before the first read.
    collections_before: i64,
    paused_before: i64,
    /// The memory is read every this many ticks: about a second's.
    pub memory_every: i64,
    /// Where the memory is read; the host gives the process's.
    pub memory_source: Box<dyn Memory>,
    /// Made for the hosted engine alone ([`FeedRecorder::for_engine`]): no feed reads its samples (`engineOwnsFeed`).
    pub engine_only: bool,

    /// The hosted engine's encoding of each sample, on the game thread as the sample is handed over.
    engine: Option<EngineWire>,
}

impl FeedRecorder {
    /// `world`'s recorder, its samples handed over through `handoff`, a sample every `interval` ticks.
    pub fn new(world: &mut GameWorld, handoff: Box<dyn Handoff>, interval: i64) -> FeedRecorder {
        let game_tick = i64::from(world.game_tick);
        let mut r = FeedRecorder {
            equipment_tab: world.config.custom.want_equipment_tab,
            interval,
            game_tick,
            handoff,
            t: None,
            full: true,
            last_begun: 0,
            sample: 0,
            dropped: 0,
            failures: 0,
            chat_dropped: 0,
            p_who: vec![None; 2048],
            p_last: vec![0; 2048 * PL],
            p_move: vec![0; 2048],
            p_cache_writes: vec![0; 2048],
            p_cache_bits: vec![0; 2048],
            p_look_pending: vec![false; 2048],
            p_appearance: vec![0; 2048],
            p_equip: vec![0; 2048 * 2 * EQUIP_SLOTS],
            equip: [0; 2 * EQUIP_SLOTS],
            p_high: 0,
            watch: None,
            watch_gen: vec![0; 2048],
            d_who: vec![None; 2048],
            d_gen: vec![0; 2048],
            d_inv: vec![None; 2048],
            d_bank: vec![None; 2048],
            d_inv_writes: vec![0; 2048],
            d_bank_writes: vec![0; 2048],
            probe: None,
            probe_gen: vec![0; 2048],
            probed: (0..2048).map(|_| None).collect(),
            open_pk_points: world.config.custom.want_openpk_points,
            n_who: vec![None; game_world::NPC_CAPACITY],
            n_last: vec![0; game_world::NPC_CAPACITY * NL],
            n_move: vec![0; game_world::NPC_CAPACITY],
            item_keys: HashMap::new(),
            next_item_key: 0,
            item_keys_wrapped: false,
            privates: Privates::default(),
            private_items: HashSet::new(),
            booted: HashMap::new(),
            changed: JavaHashMap::new(),
            places: vec![0; 64],
            chat: Vec::new(),
            parties: 0,
            heard: HashMap::new(),
            last_line: None,
            public_line: (0..2048).map(|_| None).collect(),
            public_high: 0,
            keys_made: 0,
            bubbles: Vec::new(),
            bubble_ticks: Vec::new(),
            bubbles_dropped: 0,
            timed: VecDeque::new(),
            memory: VecDeque::new(),
            collections_before: -1,
            paused_before: 0,
            // Math.round(1_000f / world.gameTick).
            memory_every: ((1_000f32 / game_tick as f32 + 0.5).floor() as i64).max(1),
            memory_source: Box::new(Unread),
            engine_only: false,
            engine: None,
        };
        if let Some(old) = world.ground.journal.replace(Vec::new()) {
            for g in old {
                world.ground.release(g);
            }
        }
        for o in world.scenery_changes.booted() {
            let at = place(o.r#type, o.x, o.y, o.direction);
            r.booted.entry(at).or_insert(pack(o.id, o.direction));
        }
        // What changed before the recorder was made, content's registrations as it starts among them, is noted now.
        let now = standing_all(world);
        for (&at, &object) in now.iter() {
            if object != r.booted_at(at) {
                r.changed.put(at, object);
            }
        }
        for o in world.scenery_changes.booted() {
            let at = place(o.r#type, o.x, o.y, o.direction);
            if !now.contains_key(&at) {
                r.changed.put(at, ft::SC_NONE);
            }
        }
        world.scenery_changes.journal = Some(Vec::new());
        r
    }

    /// A recorder for the hosted engine alone, where no map reads the world: every tick sampled, each sample written
    /// by `w` and taken back at once. The world's journals of ground items and scenery are kept from now on.
    pub fn for_engine(world: &mut GameWorld, w: EngineWire) -> FeedRecorder {
        let mut r = FeedRecorder::new(world, Box::new(One(Some(FeedTick::new()))), 1);
        r.engine(w);
        r.engine_only = true;
        r
    }

    /// `f` with the world's recorder, taken out of the world for the call and put back; nothing for a world without
    /// one.
    pub fn with(world: &mut GameWorld, f: impl FnOnce(&mut FeedRecorder, &GameWorld)) {
        crate::restore::lent(world, |w| &mut w.feed, |feed, w| f(feed, w));
    }

    /// Each sample from now on is also written as the hosted engine's WORLD section, by `w`.
    pub fn engine(&mut self, w: EngineWire) {
        self.engine = Some(w);
    }

    /// The hosted engine's encoding, none until [`FeedRecorder::engine`].
    pub fn engine_wire(&self) -> Option<&EngineWire> {
        self.engine.as_ref()
    }

    pub fn engine_wire_mut(&mut self) -> Option<&mut EngineWire> {
        self.engine.as_mut()
    }

    /// The next sample is a full one: a hosted engine's link wants a snapshot.
    pub fn want_full(&mut self) {
        self.full = true;
    }

    /// Done: its memory source let go. Java's gives the JVM's shared reader back; a process's needs no such count.
    pub fn close(&mut self) {
        self.memory_source = Box::new(Unread);
    }

    /// Ticks not sampled because none was free.
    pub fn dropped(&self) -> i64 {
        self.dropped
    }

    /// The object each place booted with.
    fn booted_at(&self, at: i64) -> i32 {
        self.booted.get(&at).copied().unwrap_or(ft::SC_NONE)
    }

    /// Whether place `at` differs from its boot, kept in `changed`; true when that changed.
    fn note(&mut self, world: &GameWorld, at: i64) -> bool {
        let now = standing(world, at);
        let was = self.changed.get(&at).copied();
        if now == self.booted_at(at) {
            return was.is_some() && self.changed.remove(&at).is_some();
        }
        if was == Some(now) {
            return false;
        }
        self.changed.put(at, now);
        true
    }

    /// The cleanup phase of tick `tick` begins: true when the tick is sampled, and then [`FeedRecorder::player`] for
    /// each player, [`FeedRecorder::npc`] for each NPC slot and [`FeedRecorder::end`] follow; else
    /// [`FeedRecorder::skipped`] for each player.
    pub fn begin(&mut self, world: &mut GameWorld, tick: i64) -> bool {
        self.last_begun = tick;
        if tick % self.interval != 0 {
            return false;
        }
        let Some(mut next) = self.handoff.take() else {
            self.dropped += 1;
            self.full = true;
            // The next sample is full: what the journal holds is noted now, so it never outgrows one sample's changes.
            if let Err(e) = self.settle(world, false) {
                self.failed(world, e);
            }
            return false;
        };
        self.sample = self.sample.wrapping_add(1);
        next.reset(tick, self.full);
        next.game_time = world.game_time();
        self.t = Some(next);
        let w = self.handoff.watched();
        if !same_arc(&w, &self.watch) {
            self.watching(w);
        }
        let pr = self.handoff.probed();
        if !same_arc(&pr, &self.probe) {
            self.probing(pr);
        }
        true
    }

    /// Takes the readers' new watch: an index no longer in it, or back under a new generation, forgets its copy.
    fn watching(&mut self, w: Option<Arc<Vec<i32>>>) {
        let pairs: &[i32] = w.as_deref().map_or(&[], Vec::as_slice);
        let mut top = 0;
        for k in (0..pairs.len()).step_by(2) {
            top = top.max(pairs[k] as usize + 1);
        }
        if top > self.watch_gen.len() {
            self.grow_details(top);
        }
        let mut generation = vec![0; self.watch_gen.len()];
        for k in (0..pairs.len()).step_by(2) {
            generation[pairs[k] as usize] = pairs[k + 1];
        }
        for (i, &g) in generation.iter().enumerate() {
            if self.watch_gen[i] != g {
                self.d_who[i] = None;
                self.d_inv[i] = None;
                self.d_bank[i] = None;
            }
        }
        self.watch_gen = generation;
        self.watch = w;
    }

    /// Takes the readers' new probe: an index no longer in it, or back under a new generation, forgets its copies.
    fn probing(&mut self, pr: Option<Arc<Vec<i32>>>) {
        let pairs: &[i32] = pr.as_deref().map_or(&[], Vec::as_slice);
        let mut top = self.probe_gen.len();
        for k in (0..pairs.len()).step_by(2) {
            top = top.max(pairs[k] as usize + 1);
        }
        let mut generation = vec![0; top];
        for k in (0..pairs.len()).step_by(2) {
            generation[pairs[k] as usize] = pairs[k + 1];
        }
        if top > self.probed.len() {
            self.probed.resize_with(top, || None);
        }
        for (i, &g) in generation.iter().enumerate().take(top) {
            if self.probed[i].as_ref().is_some_and(|c| c.generation != g) {
                self.probed[i] = None;
            }
        }
        self.probe_gen = generation;
        self.probe = pr;
    }

    fn grow_details(&mut self, n: usize) {
        let to = n.max(self.watch_gen.len() * 2);
        self.watch_gen.resize(to, 0);
        self.d_who.resize(to, None);
        self.d_gen.resize(to, 0);
        self.d_inv.resize(to, None);
        self.d_bank.resize(to, None);
        self.d_inv_writes.resize(to, 0);
        self.d_bank_writes.resize(to, 0);
    }

    /// A tick not sampled: what only its flags say, the look's change, kept for the next sample.
    pub fn skipped(&mut self, world: &GameWorld, p: PlayerId) {
        let q = world.player(p);
        if q.appearance_changed && q.index >= 0 && (q.index as usize) < self.p_look_pending.len() {
            self.p_look_pending[q.index as usize] = true;
        }
    }

    /// `p` at a sampled tick's cleanup, its update flags still set.
    pub fn player(&mut self, world: &GameWorld, p: PlayerId) {
        if self.t.is_none() {
            return;
        }
        if let Err(e) = self.record_player(world, p) {
            self.failed(world, e);
        }
    }

    fn record_player(&mut self, world: &GameWorld, id: PlayerId) -> Result<(), Fault> {
        let p = world.player(id);
        if p.index < 0 {
            return Ok(());
        }
        let i = p.index as usize;
        if i >= self.p_who.len() {
            self.grow(i + 1);
        }
        self.p_high = self.p_high.max(i + 1);
        if i < self.watch_gen.len() && self.watch_gen[i] != 0 {
            self.details(world, id, i)?;
        }
        let fresh = self.p_who[i] != Some(id);
        let writes = p.cache.writes();
        if fresh || writes != self.p_cache_writes[i] {
            self.p_cache_writes[i] = writes;
            self.p_cache_bits[i] = (if hides_status(p) { ft::OPTED_OUT } else { 0 })
                | (if p.cache_bool(INVISIBLE, false) { ft::HIDDEN } else { 0 });
        }
        let bits = self.p_cache_bits[i]
            | (if p.flags.map_hidden { ft::OPTED_OUT } else { 0 })
            | (if p.mob.in_combat() { ft::IN_COMBAT } else { 0 })
            | (if p.skulled() { ft::SKULLED } else { 0 })
            | (if p.mob.possessing.is_some() { ft::NO_SPRITES } else { 0 })
            | (if p.mob.teleporting { ft::TELEPORTING } else { 0 })
            | (if p.mob.has_moved { ft::MOVED } else { 0 })
            | (if shares_loot(p) { ft::SHARES_LOOT } else { 0 })
            | (if p.logged_in { 0 } else { ft::LOGGED_OUT });
        let party = self.party_key(&p.party);
        let hits = p.level[SKILL_HITS];
        let max_hits = p.max_level[SKILL_HITS];
        let b = i * PL;
        let look = self.full || fresh || p.appearance_changed || self.p_look_pending[i];
        equipped(world, self.equipment_tab, p, &mut self.equip)?;
        let e = i * 2 * EQUIP_SLOTS;
        let gear = self.full || fresh || self.equip[..] != self.p_equip[e..e + 2 * EQUIP_SLOTS];
        let line = overhead(&p.mob);
        let opponent = mob_ref(world, p.mob.opponent);
        let look_bytes = crate::protocol::custom::appearance_bytes(world, id);
        let last = &mut self.p_last;
        let changed = look
            || gear
            || last[b] != p.mob.x
            || last[b + 1] != p.mob.y
            || last[b + 2] != p.mob.sprite
            || last[b + 3] != hits
            || last[b + 4] != max_hits
            || last[b + 5] != p.group_id
            || last[b + 6] != bits
            || p.mob.damage_update != NO_DAMAGE
            || p.action_bubble >= 0
            || p.mob.chat.is_some()
            || self.p_move[i] != p.mob.last_move
            || last[b + 8] != p.iron_man
            || last[b + 9] != party
            || p.hp_update >= 0
            || p.mob.projectile.is_some()
            || last[b + 10] != opponent
            || last[b + 11] != look_bytes;
        last[b + 7] = self.sample;
        self.projectile(world, &p.mob, p.index, false);
        if !changed {
            return Ok(());
        }
        let last = &mut self.p_last;
        self.p_who[i] = Some(id);
        self.p_look_pending[i] = false;
        let events = (if p.hp_update >= 0 { ft::HITS_SHOWN } else { 0 })
            | (if !fresh && self.p_appearance[i] != p.appearance_id { ft::LOOK_SENT } else { 0 })
            | (if p.action_bubble >= 0 { ft::BUBBLED } else { 0 })
            | (if p.mob.projectile.is_some() { ft::SHOT } else { 0 });
        self.p_appearance[i] = p.appearance_id;
        last[b] = p.mob.x;
        last[b + 1] = p.mob.y;
        last[b + 2] = p.mob.sprite;
        last[b + 3] = hits;
        last[b + 4] = max_hits;
        last[b + 5] = p.group_id;
        last[b + 6] = bits;
        last[b + 8] = p.iron_man;
        last[b + 9] = party;
        last[b + 10] = opponent;
        last[b + 11] = look_bytes;
        self.p_move[i] = p.mob.last_move;
        if gear {
            self.p_equip[e..e + 2 * EQUIP_SLOTS].copy_from_slice(&self.equip);
        }
        let shown = look.then(|| {
            let mut l = [0; crate::player::look::LENGTH];
            crate::player::look::of(p, &mut l, 0);
            l
        });
        let row = PlayerRow {
            index: i as i32,
            x: p.mob.x,
            y: p.mob.y,
            sprite: p.mob.sprite,
            hits,
            max_hits,
            combat: combat_level(world, p),
            bits: bits | (if fresh { ft::NEW } else { 0 }) | typed(&p.mob) | events,
            group: p.group_id,
            damage: p.mob.damage_update,
            bubble: p.action_bubble,
            look: shown,
            equip: gear.then_some(self.equip),
            iron_man: p.iron_man,
            party,
            line: line_bits(&p.mob, Some(p)),
            line_to: line_to(world, &p.mob),
            opponent,
            look_bytes,
            hash: p.username_hash,
            last_move: p.mob.last_move,
            name: Some(p.username.clone()),
            overhead: line,
            line_text: p.mob.chat.as_ref().map(|c| c.message.clone()),
        };
        self.t.as_mut().expect("a sample under way").players.push(row);
        Ok(())
    }

    /// The world feed's key for `party`, given at first sight: 0 for none.
    fn party_key(&mut self, party: &Option<PartyRef>) -> i32 {
        let Some(party) = party else { return 0 };
        let mut party = party.borrow_mut();
        if party.feed_key == 0 {
            self.parties += 1;
            party.feed_key = self.parties;
        }
        party.feed_key
    }

    /// The NPC slot `i` at a sampled tick's cleanup: its NPC, or none.
    pub fn npc(&mut self, world: &GameWorld, i: usize, n: Option<NpcId>) {
        if self.t.is_none() {
            return;
        }
        self.record_npc(world, i, n);
    }

    fn record_npc(&mut self, world: &GameWorld, i: usize, id: Option<NpcId>) {
        let t = self.t.as_mut().expect("a sample under way");
        let n = id.map(|id| world.npc(id)).filter(|n| !n.mob.removed && n.index == i as i32);
        let (Some(id), Some(n)) = (id, n) else {
            if self.n_who[i].is_some() {
                self.n_who[i] = None;
                t.npcs_gone.push(i as i32);
            }
            return;
        };
        self.projectile(world, &n.mob, n.index, true);
        let t = self.t.as_mut().expect("a sample under way");
        let fresh = self.n_who[i] != Some(id);
        let hits = n.level[npc::HITS];
        let max_hits = n.max_level[npc::HITS];
        let bits = (if n.mob.in_combat() { ft::IN_COMBAT } else { 0 })
            | (if n.mob.teleporting { ft::TELEPORTING } else { 0 })
            | (if n.respawning { ft::RESPAWNING } else { 0 });
        let b = i * NL;
        let last = &mut self.n_last;
        let line = overhead(&n.mob);
        let opponent = mob_ref(world, n.mob.opponent);
        if !self.full
            && !fresh
            && last[b] == n.mob.x
            && last[b + 1] == n.mob.y
            && last[b + 2] == n.mob.sprite
            && last[b + 3] == hits
            && last[b + 4] == max_hits
            && last[b + 5] == bits
            && n.mob.damage_update == NO_DAMAGE
            && n.mob.chat.is_none()
            && self.n_move[i] == n.mob.last_move
            && last[b + 6] == opponent
        {
            return;
        }
        self.n_move[i] = n.mob.last_move;
        self.n_who[i] = Some(id);
        last[b] = n.mob.x;
        last[b + 1] = n.mob.y;
        last[b + 2] = n.mob.sprite;
        last[b + 3] = hits;
        last[b + 4] = max_hits;
        last[b + 5] = bits;
        last[b + 6] = opponent;
        let def = world.npc_def(id);
        t.npcs.push(NpcRow {
            index: i as i32,
            id: n.id,
            x: n.mob.x,
            y: n.mob.y,
            sprite: n.mob.sprite,
            hits,
            max_hits,
            combat: def.combat_level,
            bits: bits | (if fresh { ft::NEW } else { 0 }) | typed(&n.mob),
            damage: n.mob.damage_update,
            line: line_bits(&n.mob, None),
            line_to: line_to(world, &n.mob),
            opponent,
            last_move: n.mob.last_move,
            name: def.name.clone(),
            overhead: line,
        });
    }

    /// The projectile the mob at `index` launched this tick, as the game's clients are sent it: only when its caster
    /// and its victim are both in the world (ViewUpdater's test).
    fn projectile(&mut self, world: &GameWorld, m: &Mob, index: i32, npc: bool) {
        let Some(shot) = &m.projectile else { return };
        let victim = world.mob_index(shot.victim);
        if index < 0 || victim < 0 {
            return;
        }
        let kinds = i32::from(npc) | (if matches!(shot.victim, MobRef::Npc(_)) { 2 } else { 0 });
        self.t.as_mut().expect("a sample under way").projectiles.push([kinds, index, victim, shot.r#type]);
    }

    /// The sampled tick's cleanup has walked every player and NPC: the players gone, the ground items, the scenery
    /// and the chat, and the sample handed over.
    pub fn end(&mut self, world: &mut GameWorld) {
        if self.t.is_none() {
            return;
        }
        if let Err(e) = self.finish(world) {
            self.failed(world, e);
            return;
        }
        let done = self.t.take().expect("a sample under way");
        self.full = false;
        self.handoff.give(done);
    }

    fn finish(&mut self, world: &mut GameWorld) -> Result<(), Fault> {
        for i in 0..self.p_high {
            if self.p_who[i].is_some() && self.p_last[i * PL + 7] != self.sample {
                self.p_who[i] = None;
                self.t.as_mut().expect("a sample under way").players_gone.push(i as i32);
            }
            if i < self.d_who.len() && self.d_who[i].is_some() && self.p_last[i * PL + 7] != self.sample {
                self.d_who[i] = None;
                self.d_inv[i] = None;
                self.d_bank[i] = None;
            }
        }
        self.items(world)?;
        self.scenery(world)?;
        let t = self.t.as_mut().expect("a sample under way");
        for s in self.chat.drain(..) {
            let heard = self
                .heard
                .get(&line_key(s.kind, &s.from, s.to.as_deref(), &s.text))
                .map_or_else(Vec::new, Heard::distinct_sorted);
            t.chats.push(ChatRow {
                kind: s.kind,
                from: s.from,
                from_index: s.from_index,
                to: s.to,
                text: s.text,
                heard,
            });
        }
        self.forget_heard();
        let t = self.t.as_mut().expect("a sample under way");
        // A bubble the client has stopped drawing by now (the feed's thread fell behind) is not sent; one of a tick
        // between two samples always is.
        let shown_ticks = self.interval.max((BUBBLE_SHOWN_MS + self.game_tick - 1) / self.game_tick);
        for (b, &at) in self.bubbles.iter().zip(&self.bubble_ticks) {
            if t.tick - at <= shown_ticks {
                t.bubbles.push(*b);
            }
        }
        self.bubbles.clear();
        self.bubble_ticks.clear();
        t.timed.extend(self.timed.drain(..));
        t.memory.extend(self.memory.drain(..));
        if let Some(engine) = &mut self.engine {
            engine.sample(t);
        }
        Ok(())
    }

    fn items(&mut self, world: &mut GameWorld) -> Result<(), Fault> {
        let journal = std::mem::take(world.ground.journal.as_mut().expect("the world's ground journal"));
        if self.full {
            for g in journal {
                world.ground.release(g);
            }
            for p in self.privates.drain() {
                world.ground.release(p.item);
            }
            self.private_items.clear();
            let mut keys: HashMap<ItemId, i32> = HashMap::new();
            // In the world's tile order, not the map's: the hosted engine's sections are recorded and replayed.
            let mut order: Vec<ItemId> = Vec::new();
            let mut tiles: Vec<Vec<ItemId>> = Vec::new();
            world.ground.for_each_tile(|_, items| tiles.push(items.to_vec()));
            for items in tiles {
                for g in items {
                    let k = match self.item_keys.get(&g) {
                        Some(&k) => k,
                        None => self.item_key(),
                    };
                    keys.insert(g, k);
                    order.push(g);
                }
            }
            self.item_keys = keys;
            for g in order {
                let k = self.item_keys[&g];
                self.item(world, g, k)?;
            }
            return Ok(());
        }
        let mut journal = journal.into_iter();
        while let Some(g) = journal.next() {
            let done = self.journaled(world, g);
            world.ground.release(g);
            if let Err(e) = done {
                for rest in journal {
                    world.ground.release(rest);
                }
                return Err(e);
            }
        }
        let now = world.game_time();
        while self.privates.peek().is_some_and(|p| p.from <= now) {
            let g = self.privates.poll().expect("a private item").item;
            self.private_items.remove(&g);
            let k = self.item_keys.get(&g).copied();
            let done = match k {
                Some(k) if !world.ground.get(g).removed => self.item(world, g, k),
                _ => Ok(()),
            };
            world.ground.release(g);
            done?;
        }
        Ok(())
    }

    /// A journal's item: gone with its key, or sampled under its key, a new one given.
    fn journaled(&mut self, world: &mut GameWorld, g: ItemId) -> Result<(), Fault> {
        let k = self.item_keys.get(&g).copied();
        if world.ground.get(g).removed {
            if let Some(k) = k {
                self.item_keys.remove(&g);
                self.t.as_mut().expect("a sample under way").items_gone.push(k);
            }
            return Ok(());
        }
        let k = match k {
            Some(k) => k,
            None => {
                let k = self.item_key();
                self.item_keys.insert(g, k);
                k
            }
        };
        self.item(world, g, k)
    }

    /// The places the journal names since the last sample, each once, that changed against the boot or back to it; in
    /// a full sample every place that differs. A place is read only when an object there was registered or
    /// unregistered.
    fn scenery(&mut self, world: &mut GameWorld) -> Result<(), Fault> {
        self.settle(world, !self.full)?;
        if self.full {
            let changed: Vec<(i64, i32)> = self.changed.iter().map(|(&k, &v)| (k, v)).collect();
            for (at, now) in changed {
                self.place_row(world, at, now)?;
            }
        }
        Ok(())
    }

    /// Each place the journal names, once, noted against the boot, then the journal emptied, so a place a failure
    /// left unnoted is noted at the next sample; with `emit`, a record for each that changed. A record that fails
    /// leaves the sample failed and the next one full ([`FeedRecorder::failed`]), which holds every place that
    /// differs.
    fn settle(&mut self, world: &mut GameWorld, emit: bool) -> Result<(), Fault> {
        let journal = std::mem::take(world.scenery_changes.journal.as_mut().expect("the world's scenery journal"));
        let n = journal.len();
        if self.places.len() < n {
            self.places = vec![0; n.max(self.places.len() * 2)];
        }
        for (j, o) in journal.iter().enumerate() {
            let o = world.scenery_changes.get(*o);
            self.places[j] = place(o.r#type(), o.x(), o.y(), o.direction());
        }
        self.places[..n].sort_unstable();
        let mut moved = 0;
        for j in 0..n {
            let at = self.places[j];
            if (j == 0 || self.places[j - 1] != at) && self.note(world, at) {
                self.places[moved] = at;
                moved += 1;
            }
        }
        if emit {
            for j in 0..moved {
                let at = self.places[j];
                let now = self.changed.get(&at).copied().unwrap_or_else(|| self.booted_at(at));
                self.place_row(world, at, now)?;
            }
        }
        Ok(())
    }

    /// Place `at`'s record: the object there now, `now`, and the one booted there.
    fn place_row(&mut self, world: &GameWorld, at: i64, now: i32) -> Result<(), Fault> {
        let kind = (at >> 48) as i32;
        let mut name = None;
        if now != ft::SC_NONE {
            let id = ((now as u32) >> 3) as i32;
            let defs = &world.image.definitions;
            name = if kind == 0 {
                defs.scenery(id).ok_or_else(Fault::null_pointer)?.name.clone()
            } else {
                defs.boundary(id).ok_or_else(Fault::null_pointer)?.name.clone()
            };
        }
        let booted = self.booted_at(at);
        self.t.as_mut().expect("a sample under way").sceneries.push(PlaceRow {
            kind,
            x: (at >> 20 & 0xFFFFF) as i32,
            y: (at & 0xFFFFF) as i32,
            side: (at >> 40 & 7) as i32,
            now,
            booted,
            name,
        });
        Ok(())
    }

    /// A key no item keyed has: the next of a count that wraps to 0 past `i32::MAX`, the feed's keys being whole
    /// numbers from 0, and skips a key an item still holds once it has wrapped.
    fn item_key(&mut self) -> i32 {
        loop {
            let k = self.next_item_key;
            self.next_item_key = self.next_item_key.wrapping_add(1) & i32::MAX;
            if self.next_item_key == 0 {
                self.item_keys_wrapped = true;
            }
            if !self.item_keys_wrapped || !self.item_keys.values().any(|&v| v == k) {
                return k;
            }
        }
    }

    fn item(&mut self, world: &mut GameWorld, id: ItemId, key: i32) -> Result<(), Fault> {
        let g = world.ground.get(id);
        // The game time the update pass reads (ViewUpdater.itemInvisibleTo), the same all tick: the bit is on from the
        // tick another player's view adds it.
        let from = crate::view::view_updater::item_visible_from(world, g, None)?;
        let seen_by_all = world.game_time() >= from;
        let row = ItemRow {
            key,
            id: g.id,
            x: g.x,
            y: g.y,
            amount: g.amount,
            noted: g.noted,
            public: seen_by_all,
            owner_only: item_owner_only(world, g.id)?,
            owner: g.owner,
            killer: g.killer_hash,
            killed_by: g.killed_by_mob,
            spawned: g.spawned_time,
            public_from: from,
        };
        self.t.as_mut().expect("a sample under way").items.push(row);
        if !seen_by_all && from != i64::MAX && self.private_items.insert(id) {
            world.ground.hold(id);
            self.privates.add(Private { from, item: id });
        }
        Ok(())
    }

    /// A game log row as it is added: its public, private and global chat for the next sample. Upstream's paths log
    /// public chat to `chat_logs` (ChatHandler.java:76-84), content's `::g` and `::pk` there too with their prefixes
    /// (RegularPlayer.java), and private messages and global chat to `private_message_logs`, global chat's receiver
    /// `Global$` (World.java:1089-1104).
    pub fn logged(&mut self, world: &GameWorld, row: &GameLogRow) {
        match row.table {
            Table::ChatLogs => {
                let text = value_of(&row.values[1]);
                let global = text.starts_with("(Global) ") || text.starts_with("(PKing) ");
                let kind = if global { ChatKind::Global } else { ChatKind::Public };
                self.said(world, kind, value_of(&row.values[0]), None, text);
            }
            Table::PrivateMessageLogs => {
                let to = value_of(&row.values[2]);
                let global = to == "Global$";
                let kind = if global { ChatKind::Global } else { ChatKind::Private };
                self.said(
                    world,
                    kind,
                    value_of(&row.values[0]),
                    if global { None } else { Some(to) },
                    value_of(&row.values[1]),
                );
            }
            _ => {}
        }
    }

    /// A line `from` said in the clan `clan`, for the next sample.
    pub fn clan_chat(&mut self, world: &GameWorld, from: PlayerId, clan: &str, text: &str) {
        let from = world.player(from).username.clone();
        self.said(world, ChatKind::Clan, from, Some(clan.to_string()), text.to_string());
    }

    /// A teleport or telegrab bubble sent at tile `x`, `y` this tick, for the next sample (ActionSender.java:1659-1664):
    /// a telegrab's or Iban's magic's when `grab`, else a teleport's. `about` is the player it gives away: the one
    /// teleporting, casting or acted on, or for a bubble sent a player at a time, the one sent it. The bubble takes the
    /// hiding bits of the flags column from it, and the wilderness's when either it or the bubble is in the wilderness;
    /// and its tile, which the map service hides more than the wilderness around. A bubble sent a player at a time is a
    /// bubble for each.
    pub fn bubble(&mut self, world: &GameWorld, about: PlayerId, x: i32, y: i32, grab: bool) {
        if x < 0 || y < 0 {
            return;
        }
        if self.bubbles.len() >= CHAT_HELD {
            if self.bubbles_dropped % 10_000 == 0 {
                world.log_line(&format!(
                    "world feed: {} bubbles dropped, the feed's thread behind",
                    self.bubbles_dropped + 1
                ));
            }
            self.bubbles_dropped += 1;
            return;
        }
        let p = world.player(about);
        let flags = (if hidden(p) { OPTED_OUT } else { 0 })
            | (if p.cache_bool(INVISIBLE, false) { HIDDEN_STAFF } else { 0 })
            | (if crate::npc::npc_ai::in_wilderness(x, y) || crate::npc::npc_ai::in_wilderness(p.mob.x, p.mob.y) {
                WILDERNESS
            } else {
                0
            });
        self.bubble_ticks.push(self.last_begun);
        self.bubbles.push([x, y, i32::from(grab), flags, p.mob.x.max(0), p.mob.y.max(0)]);
    }

    /// Live tick `tick` took `nanos` on the game thread, started `late_nanos` after it was due and allocated
    /// `allocated` bytes there (-1 unknown), `players` online after it: for the next sample, with the memory every
    /// [`FeedRecorder::memory_every`] ticks. Game thread, after the tick.
    pub fn timed(&mut self, tick: i64, nanos: i64, late_nanos: i64, allocated: i64, players: i32) {
        if self.timed.len() == TIMED_HELD {
            self.timed.pop_front();
        }
        self.timed.push_back([
            tick,
            nanos.max(0),
            late_nanos.max(0),
            if allocated < 0 { -1 } else { allocated },
            i64::from(players),
        ]);
        if tick % self.memory_every == 0 {
            self.read_memory(tick);
        }
    }

    fn read_memory(&mut self, tick: i64) {
        let mut m = [0; 5];
        self.memory_source.read(&mut m);
        if self.collections_before < 0 {
            self.collections_before = m[2];
            self.paused_before = m[3];
        }
        if self.memory.len() == MEMORY_HELD {
            self.memory.pop_front();
        }
        self.memory.push_back([
            tick,
            m[0].max(0),
            m[1].max(0),
            (m[2] - self.collections_before).max(0),
            (m[3] - self.paused_before).max(0),
            if m[4] < 0 { -1 } else { m[4] },
        ]);
        self.collections_before = m[2];
        self.paused_before = m[3];
    }

    /// Player `to`'s game client was sent a line of chat: of `kind`, from `from`, to `to_name` (a private line's
    /// recipient, a clan line's clan, else none) and of `text`, each as [`FeedRecorder::logged`] and
    /// [`FeedRecorder::clan_chat`] take the line, so the line's sample names the player among those it reached. It only
    /// observes, and a line it never matches is let go at the sample.
    fn heard_line(
        &mut self,
        world: &GameWorld,
        to: PlayerId,
        kind: ChatKind,
        from: &str,
        to_name: Option<&str>,
        text: &str,
    ) {
        let index = world.player(to).index;
        if index < 0 || self.heard.len() >= CHAT_HELD {
            return;
        }
        // A line goes to its readers one after another: its key is made once, not once a reader.
        let same = self
            .last_line
            .as_ref()
            .is_some_and(|l| l.kind == kind && l.from == from && l.to.as_deref() == to_name && l.text == text);
        if !same {
            self.keys_made += 1;
            let key = line_key(kind, from, to_name, text);
            self.heard.entry(key.clone()).or_default();
            self.last_line = Some(Line {
                kind,
                from: from.to_string(),
                to: to_name.map(str::to_string),
                text: text.to_string(),
                key,
            });
        }
        let key = &self.last_line.as_ref().expect("set above").key;
        self.heard.get_mut(key).expect("made with the line").add(index);
    }

    /// `to` was sent `speaker`'s public chat line this tick, typed and logged as said.
    pub fn heard_public(&mut self, world: &GameWorld, to: PlayerId, speaker: PlayerId) {
        let s = world.player(speaker);
        let Some(line) = s.mob.chat.as_ref().filter(|c| c.typed) else { return };
        let i = s.index;
        if i < 0 || i as usize >= self.public_line.len() {
            let (from, text) = (s.username.clone(), line.message.clone());
            self.heard_line(world, to, ChatKind::Public, &from, None, &text);
            return;
        }
        let index = world.player(to).index;
        if index < 0 || self.heard.len() >= CHAT_HELD {
            return;
        }
        let i = i as usize;
        let held = self.public_line[i].as_ref().is_some_and(|l| l.from == s.username && l.text == line.message);
        if !held {
            self.keys_made += 1;
            let key = line_key(ChatKind::Public, &s.username, None, &line.message);
            self.heard.entry(key.clone()).or_default();
            self.public_line[i] = Some(Line {
                kind: ChatKind::Public,
                from: s.username.clone(),
                to: None,
                text: line.message.clone(),
                key,
            });
            self.public_high = self.public_high.max(i + 1);
        }
        let key = &self.public_line[i].as_ref().expect("set above").key;
        self.heard.get_mut(key).expect("made with the line").add(index);
    }

    /// Forgets every line heard, once the sample has handed them over.
    fn forget_heard(&mut self) {
        self.heard.clear();
        self.last_line = None;
        for l in &mut self.public_line[..self.public_high] {
            *l = None;
        }
        self.public_high = 0;
    }

    /// `to` was sent the private message `from` logged to `to_name`.
    pub fn heard_private(&mut self, world: &GameWorld, to: PlayerId, from: &str, to_name: &str, text: &str) {
        self.heard_line(world, to, ChatKind::Private, from, Some(to_name), text);
    }

    /// `to` was sent `from`'s global chat line.
    pub fn heard_global(&mut self, world: &GameWorld, to: PlayerId, from: &str, text: &str) {
        self.heard_line(world, to, ChatKind::Global, from, None, text);
    }

    /// `to` was sent `from`'s line in the clan `clan`.
    pub fn heard_clan(&mut self, world: &GameWorld, to: PlayerId, from: &str, clan: &str, text: &str) {
        self.heard_line(world, to, ChatKind::Clan, from, Some(clan), text);
    }

    /// The details of `id`, watched at index `i`, into the sample: in a full sample, for a player new at the index or
    /// newly watched, both lists; else each list whose writes moved since its last copy and that differs from it, the
    /// other left out. A list whose writes have not moved is not read. A probed player's other parts come too, as
    /// [`FeedRecorder::more`] finds them.
    fn details(&mut self, world: &GameWorld, id: PlayerId, i: usize) -> Result<(), Fault> {
        let p = world.player(id);
        let inv_writes = p.inventory.writes();
        let bank_writes = p.bank.writes();
        let fresh =
            self.full || self.d_who[i] != Some(id) || self.d_gen[i] != self.watch_gen[i] || self.d_inv[i].is_none();
        let mut inv = None;
        if fresh || inv_writes != self.d_inv_writes[i] {
            self.d_inv_writes[i] = inv_writes;
            let now = items(p.inventory.iter(), true);
            if fresh || self.d_inv[i].as_ref() != Some(&now) {
                self.d_inv[i] = Some(now.clone());
                inv = Some(now);
            }
        }
        let mut bank = None;
        if fresh || bank_writes != self.d_bank_writes[i] {
            self.d_bank_writes[i] = bank_writes;
            let now = items(p.bank.iter(), false);
            if fresh || self.d_bank[i].as_ref() != Some(&now) {
                self.d_bank[i] = Some(now.clone());
                bank = Some(now);
            }
        }
        let more =
            if i < self.probe_gen.len() && self.probe_gen[i] != 0 { self.more(world, id, i, fresh) } else { None };
        if inv.is_none() && bank.is_none() && more.is_none() {
            return Ok(());
        }
        self.d_who[i] = Some(id);
        self.d_gen[i] = self.watch_gen[i];
        self.t.as_mut().expect("a sample under way").details.push(Detail {
            index: i as i32,
            generation: self.watch_gen[i],
            name: p.username.clone(),
            inv,
            bank,
            more,
        });
        Ok(())
    }

    /// The parts of `id`, probed at index `i`, past its inventory and bank that differ from their last copy, or every
    /// one when `fresh` or not yet copied under the probe's generation; none for none. The skills, fatigue and
    /// equipment are compared each sample; the quests and cache are read only when they took a write.
    fn more(&mut self, world: &GameWorld, id: PlayerId, i: usize, fresh: bool) -> Option<More> {
        let p = world.player(id);
        let mut fresh = fresh;
        if fresh || self.probed[i].as_ref().is_none_or(|c| c.who != id) {
            self.probed[i] = Some(Probed {
                who: id,
                generation: self.probe_gen[i],
                level: Vec::new(),
                max: Vec::new(),
                xp: Vec::new(),
                quest_writes: -1,
                quests: Vec::new(),
                cache_writes: -1,
                last_spell_cast: 0,
                open_pk_points: 0,
                cache: Vec::new(),
                fatigue: 0,
                equipment: Vec::new(),
            });
            fresh = true;
        }
        let open_pk_points = self.open_pk_points;
        let equipment_tab = self.equipment_tab;
        let c = self.probed[i].as_mut().expect("made above");
        let mut parts = 0;
        if fresh || p.level != c.level || p.max_level != c.max || p.xp != c.xp {
            c.level = p.level.clone();
            c.max = p.max_level.clone();
            c.xp = p.xp.clone();
            parts |= DETAIL_SKILLS;
        }
        let quest_writes = p.quest_writes();
        if quest_writes != c.quest_writes {
            c.quest_writes = quest_writes;
            let quests: Vec<i32> = p.quests().iter().flat_map(|(&k, &v)| [k, v]).collect();
            if fresh || quests != c.quests {
                c.quests = quests;
                parts |= DETAIL_QUESTS;
            }
        }
        let cache_writes = p.cache.writes();
        if cache_writes != c.cache_writes
            || p.last_spell_cast != c.last_spell_cast
            || p.open_pk_points != c.open_pk_points
        {
            c.cache_writes = cache_writes;
            c.last_spell_cast = p.last_spell_cast;
            c.open_pk_points = p.open_pk_points;
            let cache = cache(p, open_pk_points);
            if fresh || cache != c.cache {
                c.cache = cache;
                parts |= DETAIL_CACHE;
            }
        }
        if fresh || p.fatigue != c.fatigue {
            c.fatigue = p.fatigue;
            parts |= DETAIL_FATIGUE;
        }
        if equipment_tab && (fresh || !wears(&p.equipment, &c.equipment)) {
            c.equipment = equipment(&p.equipment);
            parts |= DETAIL_EQUIPMENT;
        }
        if parts == 0 {
            return None;
        }
        let skills = parts & DETAIL_SKILLS != 0;
        Some(More {
            generation: c.generation,
            parts,
            level: skills.then(|| c.level.clone()),
            max: skills.then(|| c.max.clone()),
            xp: skills.then(|| c.xp.clone()),
            quests: (parts & DETAIL_QUESTS != 0).then(|| c.quests.clone()),
            cache: (parts & DETAIL_CACHE != 0).then(|| c.cache.clone()),
            fatigue: c.fatigue,
            equipment: (parts & DETAIL_EQUIPMENT != 0).then(|| c.equipment.clone()),
        })
    }

    /// `p`'s appearance token and worn-items token (none for nothing worn) as the world feed shows them now.
    pub fn shown(world: &GameWorld, p: PlayerId) -> Result<(String, Option<String>), Fault> {
        let q = world.player(p);
        let mut look = [0; crate::player::look::LENGTH];
        crate::player::look::of(q, &mut look, 0);
        let mut gear = [0; 2 * EQUIP_SLOTS];
        equipped(world, world.config.custom.want_equipment_tab, q, &mut gear)?;
        Ok((crate::player::look::token(&look, 0, q.mob.possessing.is_none()), worn(&gear)))
    }

    fn said(&mut self, world: &GameWorld, kind: ChatKind, from: String, to: Option<String>, text: String) {
        if self.chat.len() >= CHAT_HELD {
            if self.chat_dropped % 10_000 == 0 {
                world.log_line(&format!(
                    "world feed: {} chat lines dropped, the feed's thread behind",
                    self.chat_dropped + 1
                ));
            }
            self.chat_dropped += 1;
            return;
        }
        let from_index = online_by_name(world, &from).map_or(-1, |p| world.player(p).index);
        self.chat.push(Said { kind, from, from_index, to, text });
    }

    fn failed(&mut self, world: &GameWorld, e: Fault) {
        if let Some(engine) = &mut self.engine {
            engine.failed();
        }
        if self.failures % 1_000 == 0 {
            world.log_line(&format!(
                "world feed: a sample failed and is dropped, the next one full ({} so far): {e}",
                self.failures + 1
            ));
        }
        self.failures += 1;
        if let Some(t) = self.t.take() {
            self.handoff.back(t);
        }
        self.full = true;
    }

    fn grow(&mut self, n: usize) {
        let to = n.max(self.p_who.len() * 2);
        self.p_who.resize(to, None);
        self.p_last.resize(to * PL, 0);
        self.p_move.resize(to, 0);
        self.p_cache_writes.resize(to, 0);
        self.p_cache_bits.resize(to, 0);
        self.p_look_pending.resize(to, false);
        self.p_appearance.resize(to, 0);
        self.p_equip.resize(to * 2 * EQUIP_SLOTS, 0);
    }
}

/// Whether two handoff watches are the very same.
fn same_arc(a: &Option<Arc<Vec<i32>>>, b: &Option<Arc<Vec<i32>>>) -> bool {
    match (a, b) {
        (None, None) => true,
        (Some(a), Some(b)) => Arc::ptr_eq(a, b),
        _ => false,
    }
}

/// A line's key among the heard lines: its kind, speaker, recipient and words.
fn line_key(kind: ChatKind, from: &str, to: Option<&str>, text: &str) -> String {
    format!("{}\0{from}\0{}\0{text}", kind.name(), to.unwrap_or(""))
}

/// `items` as three ints each: id, amount, and the [`ft::DETAIL_NOTED`] and, `carried`, [`ft::DETAIL_WIELDED`] bits.
fn items<'a>(items: impl Iterator<Item = &'a ItemRef>, carried: bool) -> Vec<i32> {
    let mut out = Vec::new();
    for it in items {
        out.push(it.id());
        out.push(it.amount().max(0));
        out.push(
            (if it.noted() { ft::DETAIL_NOTED } else { 0 })
                | (if carried && it.wielded() { ft::DETAIL_WIELDED } else { 0 }),
        );
    }
    out
}

/// `p`'s cache as a save writes it (`Logins.rowOf`): without the user's flags, with its open PK points where the world
/// keeps them and its last spell's time; keys and values in pairs, ascending by key, a value of a type no save keeps as
/// its string as the store writes it.
fn cache(p: &Player, open_pk_points: bool) -> Vec<(String, CacheCell)> {
    let flags = crate::persist::character_store::Flag::NAMES;
    let mut m: Vec<(String, CacheCell)> = p
        .cache
        .iter()
        .filter(|(k, _)| !flags.contains(k) && !(open_pk_points && *k == "openpk_points") && *k != "last_spell_cast")
        .map(|(k, v)| {
            let v = match v {
                CacheValue::Int(n) => CacheCell::Int(*n),
                CacheValue::Long(n) => CacheCell::Long(*n),
                CacheValue::Bool(b) => CacheCell::Bool(*b),
                CacheValue::Str(s) => CacheCell::Str(s.clone()),
                CacheValue::Null => CacheCell::Str("null".to_string()),
                CacheValue::Other(s) => CacheCell::Str(s.clone()),
            };
            (k.to_string(), v)
        })
        .collect();
    if open_pk_points {
        m.push(("openpk_points".to_string(), CacheCell::Long(p.open_pk_points)));
    }
    m.push(("last_spell_cast".to_string(), CacheCell::Long(p.last_spell_cast)));
    m.sort_by(|a, b| fastrsc_java::string::compare_to(&a.0, &b.0).cmp(&0));
    m
}

/// Whether `worn`'s items are those of `copy`, as [`equipment`] lays them out.
fn wears(worn: &[Option<ItemRef>], copy: &[i32]) -> bool {
    let mut k = 0;
    for (s, it) in worn.iter().enumerate() {
        let Some(it) = it else { continue };
        if k + 4 > copy.len()
            || copy[k] != s as i32
            || copy[k + 1] != it.id()
            || copy[k + 2] != it.amount().max(0)
            || copy[k + 3] != (if it.noted() { ft::DETAIL_NOTED } else { 0 })
        {
            return false;
        }
        k += 4;
    }
    k == copy.len()
}

/// The items of `worn`, by slot: its slot, id, amount and [`ft::DETAIL_NOTED`] bit, four ints each.
fn equipment(worn: &[Option<ItemRef>]) -> Vec<i32> {
    let mut out = Vec::new();
    for (s, it) in worn.iter().enumerate() {
        if let Some(it) = it {
            out.extend([s as i32, it.id(), it.amount().max(0), if it.noted() { ft::DETAIL_NOTED } else { 0 }]);
        }
    }
    out
}

/// The world feed's worn-items token of `gear` ([`PlayerRow::equip`]'s ints): `slot:id:amount` a slot worn, joined by
/// commas in slot order; none when nothing is worn.
pub fn worn(gear: &[i32]) -> Option<String> {
    let mut sb: Option<String> = None;
    for s in 0..EQUIP_SLOTS {
        let id = gear[2 * s];
        if id < 0 {
            continue;
        }
        let out = sb.get_or_insert_with(String::new);
        if !out.is_empty() {
            out.push(',');
        }
        out.push_str(&format!("{s}:{id}:{}", gear[2 * s + 1]));
    }
    sb
}

/// Opted out of the public map: the user's `map_hidden`, or upstream's hide status.
fn hidden(p: &Player) -> bool {
    p.flags.map_hidden || hides_status(p)
}

/// A place: its kind (0 scenery, by its tile; 1 a boundary, by its tile and side), its tile and a boundary's side.
pub fn place(r#type: i32, x: i32, y: i32, direction: i32) -> i64 {
    (i64::from(r#type) << 48)
        | (i64::from(if r#type == 0 { 0 } else { direction & 7 }) << 40)
        | (i64::from(x & 0xFFFFF) << 20)
        | i64::from(y & 0xFFFFF)
}

/// An object as its id times 8 plus its direction.
fn pack(id: i32, direction: i32) -> i32 {
    id << 3 | (direction & 7)
}

/// Each place's object as the world holds it now, the first standing there, as [`standing`] finds it.
fn standing_all(world: &GameWorld) -> JavaHashMap<i64, i32> {
    let mut out = JavaHashMap::new();
    for r in 0..world_area::REGIONS {
        for &id in world.regions.objects(r) {
            let o = world.scenery_changes.get(id);
            let at = place(o.r#type(), o.x(), o.y(), o.direction());
            if !o.removed() {
                out.put_if_absent(at, pack(o.id(), o.direction()));
            }
        }
    }
    out
}

/// The object at place `at` now, as `Region.getGameObject` finds it; [`ft::SC_NONE`] none.
fn standing(world: &GameWorld, at: i64) -> i32 {
    let x = (at >> 20 & 0xFFFFF) as i32;
    let y = (at & 0xFFFFF) as i32;
    let changes = &world.scenery_changes;
    let o = if at >> 48 == 0 {
        changes.scenery_at(&world.regions, x, y)
    } else {
        changes.boundary_at(&world.regions, x, y, (at >> 40 & 7) as i32)
    };
    o.map_or(ft::SC_NONE, |o| {
        let o = changes.get(o);
        pack(o.id(), o.direction())
    })
}

/// `m`'s chat line this tick as [`ft::LINE`] and the rest, 0 for none; a player's on Tutorial Island too.
fn line_bits(m: &Mob, player: Option<&Player>) -> i32 {
    let Some(c) = &m.chat else { return 0 };
    ft::LINE
        | (if c.muted { ft::LINE_MUTED } else { 0 })
        | (if m.plugin_chat { ft::LINE_PLUGIN } else { 0 })
        | match c.recipient {
            None => 0,
            Some(MobRef::Player(_)) => ft::LINE_TO_PLAYER,
            Some(MobRef::Npc(_)) => ft::LINE_TO_NPC,
        }
        | (if player.is_some_and(tutorial_player) { ft::LINE_TUTORIAL } else { 0 })
}

/// The index of whom `m`'s chat line this tick is said to, -1 for none.
/// `FeedRecorder.mobRef`: a mob as the engine's feed names it, 0 for none or one out of the world, else its index plus
/// one, doubled, plus one for an NPC.
pub fn mob_ref(world: &GameWorld, m: Option<MobRef>) -> i32 {
    let Some(m) = m else { return 0 };
    let index = world.mob_index(m);
    if index < 0 { 0 } else { (index + 1) << 1 | i32::from(matches!(m, MobRef::Npc(_))) }
}

fn line_to(world: &GameWorld, m: &Mob) -> i32 {
    match m.chat.as_ref().and_then(|c| c.recipient) {
        None => -1,
        Some(to) => world.mob_index(to),
    }
}

/// `ViewGenerator.tutorialPlayer`: on Tutorial Island, staff aside.
fn tutorial_player(p: &Player) -> bool {
    p.in_bounds(190, 720, 240, 770) && !p.has_elevated_privileges()
}

/// The mob's line over its head this tick, as others see it; none for none, or a muted one.
fn overhead(m: &Mob) -> Option<String> {
    m.chat.as_ref().filter(|c| !c.muted).map(|c: &ChatLine| c.message.clone())
}

/// [`ft::TYPED_LINE`] when the mob's line this tick was typed in public chat, else 0.
fn typed(m: &Mob) -> i32 {
    if m.chat.as_ref().is_some_and(|c| c.typed) { ft::TYPED_LINE } else { 0 }
}

/// Upstream's hide status set (Player.java:586-588).
fn hides_status(p: &Player) -> bool {
    match p.cache.get(HIDE_ONLINE) {
        Some(CacheValue::Int(n)) => *n != 0,
        Some(CacheValue::Str(s)) => s != "0",
        _ => false,
    }
}

/// `Formulae.getCombatlevel`, as the appearance block shows it; -1 on a world whose formula is not modelled.
fn combat_level(world: &GameWorld, p: &Player) -> i32 {
    crate::view::combat_level(world, &p.max_level).unwrap_or(-1)
}

/// `ViewUpdater.itemOwnerOnly`: an id only ever its owner's to see, members' on a free world, or untradable.
fn item_owner_only(world: &GameWorld, id: i32) -> Result<bool, Fault> {
    let def = world.image.definitions.item(id).ok_or_else(Fault::null_pointer)?;
    Ok(def.is_members_only && !world.config.game.member_world || def.is_untradable)
}

/// The player online here by the name, or none: a typed name's character, for a game log row.
fn online_by_name(world: &GameWorld, name: &str) -> Option<PlayerId> {
    if name.is_empty() {
        return None;
    }
    world.online_player(crate::protocol::names::username_to_hash(name))
}

/// `String.valueOf` of a column's value.
fn value_of(v: &Value) -> String {
    match v {
        Value::Null => "null".to_string(),
        Value::Int(n) => n.to_string(),
        Value::Long(n) => n.to_string(),
        Value::Bool(b) => b.to_string(),
        Value::Text(s) => s.clone(),
    }
}

/// What `p` wears into `into`, by the equipment tab's slots: on a world with the tab its equipment, each at its slot,
/// which is its definition's wield position (Equipment.java:88); else each wielded inventory item at its definition's
/// wield position (EntityHandler.java:387, `wearSlot`).
fn equipped(
    world: &GameWorld,
    equipment_tab: bool,
    p: &Player,
    into: &mut [i32; 2 * EQUIP_SLOTS],
) -> Result<(), Fault> {
    for s in (0..into.len()).step_by(2) {
        into[s] = -1;
        into[s + 1] = 0;
    }
    if equipment_tab {
        for (s, worn) in p.equipment.iter().enumerate() {
            if let Some(it) = worn {
                wear(world, into, s as i32, it)?;
            }
        }
        return Ok(());
    }
    for it in p.inventory.iter() {
        if it.wielded() {
            let at = world.image.definitions.item(it.id()).ok_or_else(Fault::null_pointer)?.worn_item_index;
            wear(world, into, at, it)?;
        }
    }
    Ok(())
}

/// `it` at the tab slot of wield position `at`; its amount the stack's when it stacks (ammo, darts), else 1. Items
/// whose positions share a slot conflict (ItemAffectedTypes.xml, Equipment.java:529-543: a large helm unequips a
/// medium one, a plate body a chain one, plate legs a skirt), so a slot holds one; the first is kept.
fn wear(world: &GameWorld, into: &mut [i32; 2 * EQUIP_SLOTS], at: i32, it: &ItemRef) -> Result<(), Fault> {
    if at < 0 || at as usize >= TAB_SLOT.len() {
        return Ok(());
    }
    let s = 2 * TAB_SLOT[at as usize];
    if into[s] >= 0 {
        return Ok(());
    }
    into[s] = it.id();
    into[s + 1] =
        if it.amount() == 1 || world.image.definitions.item(it.id()).ok_or_else(Fault::null_pointer)?.is_stackable {
            it.amount()
        } else {
            1
        };
    Ok(())
}
