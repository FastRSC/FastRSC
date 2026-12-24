//! `fastrsc.server.feed.OwnTaps`: one world's owner taps (docs/2026-11-24-world-map.md §7.5): for each name a map link
//! asks for that is its token's and online here, a copy of every byte the character's outbox hands its connection
//! ([`Outbox::tap`](crate::protocol::outbox::Outbox::tap)), before any ISAAC encoding, after a seed of what its client
//! holds ([`view_seed`]). The tap changes no byte a client is sent, and a link only asks: nothing it sends reaches the
//! game. A deliberate deviation (design §2, D-map-link).
//!
//! Threads. A link's reader and writer change its [`Viewer`] and queue it here ([`Taps::due`]). The game thread
//! applies what was asked at the tick's cleanup ([`OwnTaps::tick`]), after every player's update was flushed: it
//! copies each tapped character's bytes once a flush, whatever its viewers, seeds a character once for all the viewers
//! that need one, and hands the tick's work over as one batch. A thread of the taps' fans each batch out to the links,
//! each into its own bounded queue. A batch that does not fit [`QUEUED_BYTES`] is dropped, and its characters seeded
//! afresh.
//!
//! The game thread's side is the [`OwnTaps`] the server holds; what the links reach is its [`Taps`]
//! ([`OwnTaps::taps`]). A tapped character is held ([`GameWorld::hold_player`]) until its tap goes, as Java's tap
//! keeps its `Player`.

use crate::fault::Fault;
use crate::model::{GameWorld, PlayerId};
use crate::protocol::outbound::Outbound;
use crate::protocol::outbox::Tap as OutboxTap;
use crate::view::view_seed;
use fastrsc_map::chat_line;
use fastrsc_map::own::{ENDED, SEED, SLOTS, Taps, Viewer};
use std::cell::RefCell;
use std::collections::{BTreeMap, HashSet, VecDeque};
use std::rc::Rc;
use std::sync::atomic::{AtomicI64, Ordering};
use std::sync::mpsc::{Receiver, SyncSender, TrySendError};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

pub use fastrsc_map::own::BYTES;

/// A character's bytes kept within a tick at most; past them its viewers are seeded afresh.
pub const TAP_BYTES: usize = 1 << 20;
/// The bytes of batches waiting for the fan-out at most.
pub const QUEUED_BYTES: i64 = 32 << 20;
/// The batches waiting for the fan-out at most (`new ArrayBlockingQueue<>(1024)`).
const BATCHES: usize = 1024;

/// A viewer's place for a character: its slot.
#[derive(Clone)]
struct Member {
    viewer: Arc<Viewer>,
    slot: usize,
}

impl PartialEq for Member {
    fn eq(&self, o: &Member) -> bool {
        Arc::ptr_eq(&self.viewer, &o.viewer) && self.slot == o.slot
    }
}

fn key(v: &Arc<Viewer>) -> usize {
    Arc::as_ptr(v) as usize
}

/// A character tapped, and who views it. Game thread.
struct TapState {
    player: PlayerId,
    /// Whether its stream is of the player's first session's outbox ([`source`]); false while a seat is the first
    /// session.
    out: bool,
    members: Arc<[Member]>,
    seeding: Vec<Member>,
    /// The tick's bytes so far.
    pending: Vec<u8>,
    overflow: bool,
    reseed_all: bool,
    /// Which outbox's tap it takes the bytes of: an untapped outbox's ([`untap`]) hands it none, where Java's untap
    /// sets that outbox's tap to null (OwnTaps.java:126-133).
    generation: u64,
}

type Tap = Rc<RefCell<TapState>>;

/// The tap as the outbox holds it, of its generation.
struct Tapped(Tap, u64);

/// `t` on `p`'s outbox.
fn install(world: &mut GameWorld, p: PlayerId, t: &Tap) {
    let generation = t.borrow().generation;
    world.player_mut(p).out.tap = Some(Box::new(Tapped(t.clone(), generation)));
}

impl OutboxTap for Tapped {
    /// OwnTaps.java:136-156.
    fn sent(&mut self, bytes: &[u8]) {
        let mut t = self.0.borrow_mut();
        if t.generation != self.1 || t.members.is_empty() || t.overflow || bytes.is_empty() {
            return;
        }
        if t.pending.len() + bytes.len() > TAP_BYTES {
            t.overflow = true;
            t.pending = Vec::new();
            return;
        }
        t.pending.extend_from_slice(bytes);
    }

    fn is(&self, key: usize) -> bool {
        Rc::as_ptr(&self.0) as usize == key && self.0.borrow().generation == self.1
    }
}

fn tap_key(t: &Tap) -> usize {
    Rc::as_ptr(t) as usize
}

/// One op of a tick's work for the fan-out: its members are sent its payload as its kind.
struct Op {
    members: Arc<[Member]>,
    kind: i32,
    payload: Arc<[u8]>,
}

/// A tick's work for the fan-out, in order.
struct Batch {
    ops: Vec<Op>,
    bytes: i64,
}

/// A tick's work as the game thread makes it: each op with the tap it came of, which a dropped batch seeds afresh.
#[derive(Default)]
struct Making {
    ops: Vec<(Op, Option<Tap>)>,
    bytes: i64,
}

impl Making {
    fn add(&mut self, op: Op, tap: Option<Tap>) {
        self.bytes += op.payload.len() as i64 * op.members.len().max(1) as i64;
        self.ops.push((op, tap));
    }
}

fn ended(m: &Member) -> Op {
    Op { members: Arc::from(vec![m.clone()]), kind: ENDED, payload: Arc::from(Vec::new()) }
}

/// What the links reach: the world's number and the viewers whose asks changed.
struct Shared {
    number: i32,
    due: Mutex<(VecDeque<Arc<Viewer>>, HashSet<usize>)>,
}

impl Shared {
    fn lock(&self) -> MutexGuard<'_, (VecDeque<Arc<Viewer>>, HashSet<usize>)> {
        self.due.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl Taps for Shared {
    fn world(&self) -> i32 {
        self.number
    }

    /// `v` changed what it asks of this world: applied at the next cleanup. Any thread.
    fn due(&self, v: &Arc<Viewer>) {
        let mut d = self.lock();
        if d.1.insert(key(v)) {
            d.0.push_back(v.clone());
        }
    }
}

/// What a character's client holds for its panels, as the packets that told it (`ClientState.apply`).
pub type State<'a> = dyn FnMut(&GameWorld, PlayerId) -> Result<Vec<Outbound>, Fault> + 'a;

pub struct OwnTaps {
    shared: Arc<Shared>,
    /// By viewer, the tap at each slot.
    attached: Vec<(Arc<Viewer>, Vec<Option<Tap>>)>,
    /// The taps, in the order they started.
    taps: Vec<Tap>,
    /// The names asked for and not online, with who asked; looked for again when the world list changes.
    waiting: BTreeMap<String, Vec<Member>>,
    roster_seen: Option<Vec<PlayerId>>,
    /// Ends a dropped batch held, sent with the next.
    carried: Vec<Op>,
    batches: Option<SyncSender<Batch>>,
    queued_bytes: Arc<AtomicI64>,
}

impl OwnTaps {
    /// World `number`'s taps (OwnTaps.java:212-220), their fan-out thread started. Java's fan-out logs an `Out` that
    /// throws; a link's [`Out`](fastrsc_map::own::Out) returns nothing to log.
    pub fn new(number: i32) -> OwnTaps {
        let (send, receive) = std::sync::mpsc::sync_channel(BATCHES);
        let queued_bytes = Arc::new(AtomicI64::new(0));
        let q = queued_bytes.clone();
        std::thread::Builder::new()
            .name(format!("world {number} : own taps"))
            .spawn(move || fan(&receive, number, &q))
            .expect("a thread");
        OwnTaps {
            shared: Arc::new(Shared { number, due: Mutex::new((VecDeque::new(), HashSet::new())) }),
            attached: Vec::new(),
            taps: Vec::new(),
            waiting: BTreeMap::new(),
            roster_seen: None,
            carried: Vec::new(),
            batches: Some(send),
            queued_bytes,
        }
    }

    /// What a map link reaches: [`MapLinks::tap`](crate::net::map_links::MapLinks::tap) it.
    pub fn taps(&self) -> Arc<dyn Taps> {
        self.shared.clone()
    }

    pub fn world(&self) -> i32 {
        self.shared.number
    }

    /// How many characters are tapped, for the tests and the bench. Game thread.
    pub fn tapped(&self) -> usize {
        self.taps.len()
    }

    /// The tick's cleanup, after every player's update was flushed: the tick's work handed to the fan-out
    /// (OwnTaps.java:239-324). `roster` is the world list by index; `state` what a character's client holds for its
    /// panels, as the packets that told it, for its seed. Game thread.
    pub fn tick(&mut self, world: &mut GameWorld, roster: &[PlayerId], state: &mut State<'_>) -> Result<(), Fault> {
        let due_empty = self.shared.lock().0.is_empty();
        if self.taps.is_empty() && due_empty && self.waiting.is_empty() && self.carried.is_empty() {
            return Ok(());
        }
        let mut batch = Making::default();
        for op in std::mem::take(&mut self.carried) {
            batch.add(op, None);
        }
        for t in &self.taps {
            let p = t.borrow().player;
            let from = source(world, p);
            let ours = world.player(p).out.tap.as_ref().is_some_and(|x| x.is(tap_key(t)));
            if from != t.borrow().out || (from && !ours) {
                handed_over(world, t, from, &mut batch);
            }
            let mut s = t.borrow_mut();
            if s.overflow {
                s.overflow = false;
                s.reseed_all = true;
            }
            if !s.pending.is_empty() && !s.reseed_all && s.out {
                let payload: Arc<[u8]> = Arc::from(std::mem::take(&mut s.pending));
                let members = s.members.clone();
                drop(s);
                batch.add(Op { members, kind: BYTES, payload }, Some(t.clone()));
            } else {
                s.pending = Vec::new();
            }
        }
        loop {
            let v = {
                let mut d = self.shared.lock();
                let Some(v) = d.0.pop_front() else { break };
                d.1.remove(&key(&v));
                v
            };
            self.apply(world, &v, &mut batch);
        }
        let now = roster.to_vec();
        if self.roster_seen.as_ref() != Some(&now) {
            self.roster_seen = Some(now);
            if !self.waiting.is_empty() {
                self.look_again(world);
            }
        }
        let mut kept = Vec::with_capacity(self.taps.len());
        for t in std::mem::take(&mut self.taps) {
            let p = t.borrow().player;
            if world.player(p).logged_in {
                kept.push(t);
                continue;
            }
            untap(world, &t);
            let name = chat_line::name(&world.player(p).username);
            let members = t.borrow().members.clone();
            for m in members.iter() {
                batch.add(ended(m), None);
                if let Some((_, at)) = self.attached.iter_mut().find(|(v, _)| Arc::ptr_eq(v, &m.viewer)) {
                    at[m.slot] = None;
                }
                self.waiting.entry(name.clone()).or_default().push(m.clone());
            }
            world.release_player(p);
        }
        self.taps = kept;
        for t in &self.taps {
            let mut s = t.borrow_mut();
            if !s.out {
                s.reseed_all = false;
                s.seeding.clear();
                continue;
            }
            if s.reseed_all {
                s.reseed_all = false;
                s.seeding = s.members.to_vec();
            }
            if !s.seeding.is_empty() {
                let members: Arc<[Member]> = Arc::from(std::mem::take(&mut s.seeding));
                let p = s.player;
                drop(s);
                let held = state(world, p)?;
                let seed = view_seed::of(world, p, &held)?;
                batch.add(Op { members, kind: SEED, payload: Arc::from(seed) }, Some(t.clone()));
            }
        }
        if batch.ops.is_empty() {
            return Ok(());
        }
        let Some(send) = &self.batches else { return Ok(()) };
        if self.queued_bytes.load(Ordering::SeqCst) + batch.bytes > QUEUED_BYTES {
            self.dropped(batch);
            return Ok(());
        }
        let bytes = batch.bytes;
        let (ops, taps): (Vec<Op>, Vec<Option<Tap>>) = batch.ops.into_iter().unzip();
        match send.try_send(Batch { ops, bytes }) {
            Ok(()) => {
                self.queued_bytes.fetch_add(bytes, Ordering::SeqCst);
            }
            Err(TrySendError::Full(b) | TrySendError::Disconnected(b)) => {
                self.dropped(Making { ops: b.ops.into_iter().zip(taps).collect(), bytes });
            }
        }
        Ok(())
    }

    /// What `v` asks of this world, applied: each slot's tap kept, ended, or started (OwnTaps.java:327-375).
    fn apply(&mut self, world: &mut GameWorld, v: &Arc<Viewer>, batch: &mut Making) {
        let want = v.wanted(self.shared.number);
        let reseed = v.take_reseed();
        let at_index = self.attached.iter().position(|(x, _)| Arc::ptr_eq(x, v));
        self.unwait(v);
        let Some(want) = want else {
            if let Some(i) = at_index {
                let (_, at) = self.attached.remove(i);
                for (s, t) in at.into_iter().enumerate() {
                    if let Some(t) = t {
                        self.end(world, &t, &Member { viewer: v.clone(), slot: s }, batch);
                    }
                }
            }
            return;
        };
        let mut at = match at_index {
            Some(i) => self.attached.remove(i).1,
            None => vec![None; SLOTS],
        };
        let mut any = false;
        for (s, slot) in at.iter_mut().enumerate() {
            let name = want.get(s).cloned().flatten();
            let m = Member { viewer: v.clone(), slot: s };
            if let Some(t) = slot.clone() {
                let its = chat_line::name(&world.player(t.borrow().player).username);
                if name.as_ref().is_none_or(|n| *n != its) {
                    self.end(world, &t, &m, batch);
                    *slot = None;
                }
            }
            match (slot.as_ref(), &name) {
                (None, Some(name)) => match online_by_name(world, name) {
                    Some(p) => *slot = Some(self.start(world, p, m)),
                    None => self.waiting.entry(name.clone()).or_default().push(m),
                },
                (Some(t), _) if reseed && !t.borrow().seeding.contains(&m) => t.borrow_mut().seeding.push(m),
                _ => {}
            }
            any |= slot.is_some();
        }
        if any {
            self.attached.push((v.clone(), at));
        }
    }

    /// `v`'s waits dropped (OwnTaps.java:378-390).
    fn unwait(&mut self, v: &Arc<Viewer>) {
        self.waiting.retain(|_, members| {
            members.retain(|m| !Arc::ptr_eq(&m.viewer, v));
            !members.is_empty()
        });
    }

    /// The names waited for, looked for again: each one now online tapped for those asking (OwnTaps.java:393-408).
    fn look_again(&mut self, world: &mut GameWorld) {
        let names: Vec<String> = self.waiting.keys().cloned().collect();
        for name in names {
            let Some(p) = online_by_name(world, &name) else { continue };
            let members = self.waiting.remove(&name).unwrap_or_default();
            for m in members {
                let i = match self.attached.iter().position(|(x, _)| Arc::ptr_eq(x, &m.viewer)) {
                    Some(i) => i,
                    None => {
                        self.attached.push((m.viewer.clone(), vec![None; SLOTS]));
                        self.attached.len() - 1
                    }
                };
                if self.attached[i].1[m.slot].is_none() {
                    let slot = m.slot;
                    let t = self.start(world, p, m);
                    self.attached[i].1[slot] = Some(t);
                }
            }
        }
    }

    /// OwnTaps.java:456-461.
    fn start(&mut self, world: &mut GameWorld, p: PlayerId, m: Member) -> Tap {
        let t = match self.taps.iter().find(|t| t.borrow().player == p) {
            Some(t) => t.clone(),
            None => {
                world.hold_player(p);
                let out = source(world, p);
                let t: Tap = Rc::new(RefCell::new(TapState {
                    player: p,
                    out,
                    members: Arc::from(Vec::new()),
                    seeding: Vec::new(),
                    pending: Vec::new(),
                    overflow: false,
                    reseed_all: false,
                    generation: 0,
                }));
                if out {
                    install(world, p, &t);
                }
                self.taps.push(t.clone());
                t
            }
        };
        {
            let mut s = t.borrow_mut();
            let mut members = s.members.to_vec();
            members.push(m.clone());
            s.members = Arc::from(members);
            s.seeding.push(m);
        }
        t
    }

    /// OwnTaps.java:463-471.
    fn end(&mut self, world: &mut GameWorld, t: &Tap, m: &Member, batch: &mut Making) {
        let empty = {
            let mut s = t.borrow_mut();
            let members: Vec<Member> = s.members.iter().filter(|x| *x != m).cloned().collect();
            s.members = Arc::from(members);
            s.seeding.retain(|x| x != m);
            s.members.is_empty()
        };
        batch.add(ended(m), None);
        if empty {
            self.taps.retain(|x| !Rc::ptr_eq(x, t));
            untap(world, t);
            world.release_player(t.borrow().player);
        }
    }

    /// A batch the fan-out has no room for: its characters seeded afresh at the next cleanup, its ends sent then
    /// (OwnTaps.java:474-482).
    fn dropped(&mut self, batch: Making) {
        for (op, tap) in batch.ops {
            if op.kind == ENDED {
                self.carried.push(op);
            } else if let Some(t) = tap {
                t.borrow_mut().reseed_all = true;
            }
        }
    }

    /// The fan-out stopped (OwnTaps.java:503-507): what is queued is still handed out.
    pub fn close(&mut self) {
        self.batches = None;
    }
}

impl Drop for OwnTaps {
    fn drop(&mut self) {
        self.close();
    }
}

/// `world.onlineByName` (GameWorld.java:355-357), and online as a tap takes it (OwnTaps.java:410-412).
fn online_by_name(world: &GameWorld, name: &str) -> Option<PlayerId> {
    if name.is_empty() {
        return None;
    }
    let p = world.online_player(crate::protocol::names::username_to_hash(name))?;
    let player = world.player(p);
    (player.logged_in && !player.logout_queued && player.index >= 0).then_some(p)
}

/// Whether `p`'s stream is of its first session's outbox (D-attach); not where that is a seat's, which is sent no
/// client's bytes and keeps no client's view (OwnTaps.java:418-420).
fn source(world: &GameWorld, p: PlayerId) -> bool {
    !world.player(p).hosted
}

/// Off every outbox (OwnTaps.java:125-133): off the player's, where it is on it, and dead on any other.
fn untap(world: &mut GameWorld, t: &Tap) {
    let p = t.borrow().player;
    let out = &mut world.player_mut(p).out;
    if out.tap.as_ref().is_some_and(|x| x.is(tap_key(t))) {
        out.tap = None;
    }
    t.borrow_mut().generation += 1;
}

/// `t`'s character's first session is another now: its stream taken up from the new one, whose view its viewers
/// hold none of, so seeded afresh at this cleanup, the tick's bytes dropped; or, for a seat's, its stream ended until a
/// client's session is first again, then seeded (OwnTaps.java:428-440).
fn handed_over(world: &mut GameWorld, t: &Tap, from: bool, batch: &mut Making) {
    untap(world, t);
    let was = t.borrow().out;
    if from {
        let p = t.borrow().player;
        install(world, p, t);
        t.borrow_mut().reseed_all = true;
    } else if was {
        let members = t.borrow().members.clone();
        for m in members.iter() {
            batch.add(ended(m), None);
        }
    }
    t.borrow_mut().out = from;
}

/// The fan-out (OwnTaps.java:484-501).
fn fan(batches: &Receiver<Batch>, number: i32, queued: &AtomicI64) {
    while let Ok(b) = batches.recv() {
        for op in &b.ops {
            for m in op.members.iter() {
                m.viewer.out.own(number, m.slot, op.kind, &op.payload);
            }
        }
        queued.fetch_sub(b.bytes, Ordering::SeqCst);
    }
}
