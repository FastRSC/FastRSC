//! Upstream's `GameTickEventStore`.

use super::game_event::{Dedup, EventId, GameEvent};
use crate::fault::{Fault, Kind};
use crate::model::{GameWorld, MobRef, NpcId, PlayerId};
use crate::not_built;
use std::any::TypeId;
use std::cell::RefCell;
use std::cmp::Reverse;
use std::collections::{BTreeMap, BinaryHeap, HashMap};
use std::rc::Rc;

/// Whose event it is, under its strategy: a player is the same mob across logins (`new UUID(0, usernameHash)`,
/// Player.java:452); an NPC is its object.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
enum Who {
    Event(EventId),
    Server,
    Player(i64),
    Npc(NpcId),
}

/// `GameTickKey`: name, whether a player owns it, and the owner's identity under the strategy.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
struct Key {
    name: String,
    player_event: bool,
    who: Who,
}

struct Slot {
    generation: u32,
    event: Option<GameEvent>,
    /// Whether its maker still holds its id ([`EventStore::release`]).
    held: bool,
    /// Its place in the store's insertion order while it is in the store.
    seq: Option<u64>,
    /// Whether it was ever added: a stop tells the store from then on.
    tracked: bool,
    kind: TypeId,
}

/// Runs due at one pass, each with the event's place and schedule it was made at; in that order unless `sorted` is
/// off.
struct Runs {
    events: Vec<EventId>,
    seqs: Vec<i64>,
    gens: Vec<i32>,
    sorted: bool,
}

impl Default for Runs {
    fn default() -> Runs {
        Runs {
            events: Vec::with_capacity(64),
            seqs: Vec::with_capacity(64),
            gens: Vec::with_capacity(64),
            sorted: true,
        }
    }
}

impl Runs {
    fn add(&mut self, id: EventId, e: &GameEvent) {
        if self.seqs.last().is_some_and(|&last| last > e.seq) {
            self.sorted = false;
        }
        self.events.push(id);
        self.seqs.push(e.seq);
        self.gens.push(e.r#gen);
    }

    /// A stable sort by place, as `Arrays.sort` of the boxed order is.
    fn sort(&mut self) {
        if self.sorted {
            return;
        }
        let mut order: Vec<usize> = (0..self.events.len()).collect();
        order.sort_by_key(|&i| self.seqs[i]);
        self.events = order.iter().map(|&i| self.events[i]).collect();
        self.seqs = order.iter().map(|&i| self.seqs[i]).collect();
        self.gens = order.iter().map(|&i| self.gens[i]).collect();
        self.sorted = true;
    }

    fn clear(&mut self) {
        self.events.clear();
        self.seqs.clear();
        self.gens.clear();
        self.sorted = true;
    }
}

/// A scheduled event's run: at the pass its countdown reaches zero, in its place in the insertion order. The queue
/// orders by pass, then place; two entries of one place are one event's, of which at most the latest schedule
/// stands.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
struct Due {
    pass: i64,
    seq: i64,
    r#gen: i32,
    e: EventId,
}

/// Upstream's `GameTickEventStore` (event/rsc/handler/GameTickEventStore.java): every event by its de-duplication
/// key in insertion order; a player's events by its session, run in that player's tick; the others run in the event
/// phase. An event added while a pass runs is not in that pass's snapshot. Stopped events leave at the cleanup
/// phase. Game thread.
///
/// An event stops by [`GameWorld::stop_event`], and is stopped already when added stopped; each way the store is
/// told, so the cleanup takes only those told of that are still stopped and still in the store, not a walk of every
/// event. With [`EventStore::check_stops`] on, the cleanup also walks them all for one stopped some other way.
///
/// The event phase visits only the events due. Upstream's pass counts every event down by one in insertion order
/// and runs those reaching zero (GameTickEventStore.java:46-56, GameTickEvent.java:43-65); here each event's
/// countdown is reckoned from the passes that have visited it, and the running events wait in `due` by the pass
/// they reach zero at and their insertion order. An event visited already in the pass under way is one before the
/// pass's cursor in that order; one added during it is not in its snapshot, and one removed during it before the
/// pass reaches it still is. So a pass runs the same events in the same order, and every countdown reads as
/// upstream's.
///
/// An event lives in the store's arena from [`EventStore::make`] until it is both out of the store and released by
/// its maker; its slot is taken back at a cleanup, never during a pass.
pub struct EventStore {
    slots: Vec<Slot>,
    free: Vec<u32>,
    events: HashMap<Key, EventId>,
    /// Every event in the store, in insertion order.
    order: BTreeMap<u64, EventId>,
    /// A player's events by its session, each session's its own (docs/item-integrity.md §15.4). Upstream files them
    /// by username hash (GameTickEventStore.java:62-63, :125-128), so an event made for a player after it left runs
    /// in the ticks of the next login under that name; here a gone session takes no event ([`EventStore::add`]). A
    /// stopped one of an earlier session, still in the store until the cleanup, keeps its key, so it holds off the
    /// same event of a login in that tick as upstream's.
    by_player: HashMap<PlayerId, Vec<EventId>>,
    /// The events no player owns, by their place in `order`.
    non_player: BTreeMap<u64, EventId>,
    /// `byType`: by the event's own class, each in insertion order (`LinkedHashMultimap`).
    by_type: HashMap<TypeId, Vec<EventId>>,
    /// The runs due at the next pass, which most runs are; the others wait in `due`.
    next: Runs,
    current: Runs,
    due: BinaryHeap<Reverse<Due>>,
    /// The event passes begun.
    pass: i64,
    in_pass: bool,
    /// The first insertion not in the snapshot of the pass under way.
    pass_start: i64,
    /// The insertion the pass under way has reached; -1 before its first.
    cursor: i64,
    next_seq: i64,
    /// Out of the store during the pass under way, before it reached them.
    leaving: Vec<EventId>,
    /// Put back during the pass under way before it reached them.
    requeued: Vec<EventId>,
    /// How many scheduled runs the passes have taken; for the tests.
    pub visited: i64,
    /// The events told stopped since the last cleanup, some perhaps running again or out of the store since.
    stopped: Vec<EventId>,
    /// Out of the store or released since the last cleanup: each taken back there if it is both by then.
    unheld: Vec<EventId>,
    /// The players whose objects events held while in the store, out of it since the last sweep: let go at it
    /// ([`EventStore::let_go`]).
    let_go: Vec<PlayerId>,
    /// The events whose makers have let go of them, nothing of theirs reaching the event any longer: each let go
    /// at the world's sweep ([`GameWorld::makers_gone`]) unless it is in the store.
    makers_gone: Rc<RefCell<Vec<EventId>>>,
    next_order: u64,
    check_stops: bool,
}

impl Default for EventStore {
    fn default() -> EventStore {
        EventStore {
            slots: Vec::new(),
            free: Vec::new(),
            events: HashMap::new(),
            order: BTreeMap::new(),
            by_player: HashMap::new(),
            non_player: BTreeMap::new(),
            by_type: HashMap::new(),
            next: Runs::default(),
            current: Runs::default(),
            due: BinaryHeap::new(),
            pass: 0,
            in_pass: false,
            pass_start: 0,
            cursor: -1,
            next_seq: 0,
            leaving: Vec::new(),
            requeued: Vec::new(),
            visited: 0,
            stopped: Vec::new(),
            unheld: Vec::new(),
            let_go: Vec::new(),
            makers_gone: Rc::default(),
            next_order: 0,
            check_stops: false,
        }
    }
}

impl EventStore {
    /// The passes that have visited `e`: each begun, but the one under way until it reaches `e`.
    fn visits(&self, e: &GameEvent) -> i64 {
        if self.in_pass && e.seq < self.pass_start && e.seq > self.cursor { self.pass - 1 } else { self.pass }
    }

    /// Whether `d` is the standing schedule of an event the store still schedules.
    fn stands(&self, d: &Due) -> bool {
        self.get(d.e).is_some_and(|e| e.wheel && e.r#gen == d.r#gen)
    }

    /// `e`'s run at the first pass not yet at it at which its countdown has reached zero, while it runs.
    fn schedule(&mut self, id: EventId) {
        let visits = match self.get(id) {
            Some(e) => self.visits(e),
            None => return,
        };
        let pass = self.pass;
        let e = self.slots[id.index as usize].event.as_mut().expect("checked above");
        e.r#gen += 1;
        if e.running {
            let at = e.zero_at.max(visits + 1);
            if at == pass + 1 {
                let e = self.slots[id.index as usize].event.as_ref().expect("checked above");
                self.next.add(id, e);
                return;
            }
            self.due.push(Reverse(Due { pass: at, seq: e.seq, r#gen: e.r#gen, e: id }));
            if self.due.len() > 2 * (self.non_player.len() + self.leaving.len()) + 1024 {
                let due = std::mem::take(&mut self.due);
                self.due = due.into_iter().filter(|d| self.stands(&d.0)).collect();
            }
        }
    }

    /// `ticksBeforeRun()`: a scheduled event's from the passes that have visited it.
    pub fn ticks_before_run(&self, id: EventId) -> Option<i64> {
        let e = self.get(id)?;
        Some(if e.wheel { e.zero_at - self.visits(e) } else { e.ticks_before_run })
    }

    fn countdown(&mut self, id: EventId, ticks: i64) {
        let Some(e) = self.get(id) else { return };
        if e.wheel {
            let visits = self.visits(e);
            self.slots[id.index as usize].event.as_mut().expect("checked above").zero_at = ticks + visits;
            self.schedule(id);
        } else {
            self.slots[id.index as usize].event.as_mut().expect("checked above").ticks_before_run = ticks;
        }
    }

    /// `setDelayTicks`: a new delay, and the countdown from it.
    pub fn set_delay_ticks(&mut self, id: EventId, ticks: i64) {
        if let Some(e) = self.get_mut(id) {
            e.delay_ticks = ticks;
            self.countdown(id, ticks);
        }
    }

    /// `resetCountdown` (GameTickEvent.java:85-87): the whole delay again from now.
    pub fn reset_countdown(&mut self, id: EventId) {
        if let Some(e) = self.get(id) {
            let ticks = e.delay_ticks;
            self.countdown(id, ticks);
        }
    }

    /// `running = true`: a stopped event still in the store runs again, its countdown where it was.
    pub fn restart(&mut self, id: EventId) {
        if let Some(e) = self.get_mut(id) {
            e.running = true;
            if e.wheel {
                self.schedule(id);
            }
        }
    }

    /// Scheduled by the store at `seq`, its countdown where it was.
    fn enter(&mut self, id: EventId, seq: i64) {
        let left = self.ticks_before_run(id).expect("an event of this store's arena");
        let e = self.slots[id.index as usize].event.as_mut().expect("checked above");
        e.seq = seq;
        e.leaving = false;
        e.requeue = -1;
        e.ticks_before_run = left;
        e.wheel = true;
        let e = self.slots[id.index as usize].event.as_ref().expect("checked above");
        let zero_at = left + self.visits(e);
        self.slots[id.index as usize].event.as_mut().expect("checked above").zero_at = zero_at;
        self.schedule(id);
    }

    /// Its own countdown again, from where the store's left it.
    fn leave(&mut self, id: EventId) {
        let left = self.ticks_before_run(id).expect("an event of this store's arena");
        let e = self.slots[id.index as usize].event.as_mut().expect("checked above");
        e.wheel = false;
        e.leaving = false;
        e.requeue = -1;
        e.r#gen += 1;
        e.ticks_before_run = left;
    }

    /// A new event, in the arena and not in the store; its maker holds the id until [`EventStore::release`].
    pub fn make(&mut self, event: GameEvent) -> EventId {
        let kind = event.body.as_ref().expect("a new event has its body").kind();
        let slot = Slot { generation: 0, event: Some(event), held: true, seq: None, tracked: false, kind };
        match self.free.pop() {
            Some(index) => {
                let generation = self.slots[index as usize].generation + 1;
                self.slots[index as usize] = Slot { generation, ..slot };
                EventId { index, generation }
            }
            None => {
                self.slots.push(slot);
                EventId { index: self.slots.len() as u32 - 1, generation: 0 }
            }
        }
    }

    /// The maker of `id` holds it no longer: the event goes once it is out of the store too.
    pub fn release(&mut self, id: EventId) {
        if let Some(slot) = self.slot_mut(id) {
            slot.held = false;
            self.unheld.push(id);
        }
    }

    fn slot(&self, id: EventId) -> Option<&Slot> {
        self.slots.get(id.index as usize).filter(|s| s.generation == id.generation && s.event.is_some())
    }

    fn slot_mut(&mut self, id: EventId) -> Option<&mut Slot> {
        self.slots.get_mut(id.index as usize).filter(|s| s.generation == id.generation && s.event.is_some())
    }

    /// The event, while the arena has it.
    pub fn get(&self, id: EventId) -> Option<&GameEvent> {
        self.slot(id).and_then(|s| s.event.as_ref())
    }

    pub fn get_mut(&mut self, id: EventId) -> Option<&mut GameEvent> {
        self.slot_mut(id).and_then(|s| s.event.as_mut())
    }

    /// Whether the event still runs; false for one the arena has let go.
    pub fn running(&self, id: EventId) -> bool {
        self.get(id).is_some_and(GameEvent::running)
    }

    fn key(id: EventId, e: &GameEvent) -> Key {
        let player_event = matches!(e.owner, Some(MobRef::Player(_)));
        let who = match e.dedup {
            Dedup::AllowMultiple => Who::Event(id),
            Dedup::OnePerServer => Who::Server,
            Dedup::OnePerMob => match e.owner {
                None => Who::Event(id),
                Some(MobRef::Player(_)) => Who::Player(e.owner_hash),
                Some(MobRef::Npc(n)) => Who::Npc(n),
            },
        };
        Key { name: e.name.clone(), player_event, who }
    }

    /// Whether each cleanup also walks every event for one stopped without the store being told (the test
    /// capability).
    pub fn check_stops(&mut self, on: bool) {
        self.check_stops = on;
    }

    /// `e`, in this store, has stopped.
    pub(crate) fn told_stopped(&mut self, id: EventId) {
        if self.slot(id).is_some_and(|s| s.tracked) {
            self.stopped.push(id);
        }
    }

    /// `add`: false, and nothing added, when an event with the same key is still in the store, or when its owner is
    /// a player gone from the world (`owner_live` false), against whom nothing may fire.
    pub fn add(&mut self, id: EventId, owner_live: bool) -> bool {
        let e = self.get(id).expect("an event of this store's arena");
        // An event of a player out of the world is refused, a deliberate deviation (design §2, D-events-end-with-membership).
        if matches!(e.owner, Some(MobRef::Player(_))) && !owner_live {
            return false;
        }
        let k = Self::key(id, e);
        if self.events.contains_key(&k) {
            return false;
        }
        let owner = e.owner;
        let running = e.running;
        let requeues = e.wheel && e.leaving;
        let seq = self.next_order;
        self.next_order += 1;
        self.events.insert(k, id);
        self.order.insert(seq, id);
        let slot = self.slot_mut(id).expect("checked above");
        slot.seq = Some(seq);
        slot.tracked = true;
        let kind = slot.kind;
        self.by_type.entry(kind).or_default().push(id);
        match owner {
            Some(MobRef::Player(p)) => self.by_player.entry(p).or_default().push(id),
            _ => {
                self.non_player.insert(seq, id);
                let place = self.next_seq;
                self.next_seq += 1;
                if requeues {
                    // Still in the snapshot of the pass under way, which visits it where it stood.
                    let e = self.get_mut(id).expect("checked above");
                    e.leaving = false;
                    e.requeue = place;
                    self.requeued.push(id);
                } else {
                    self.enter(id, place);
                }
            }
        }
        if !running {
            self.stopped.push(id);
        }
        if let Some(l) = self.get(id).and_then(|e| e.listing.clone()) {
            l.listed(true);
        }
        true
    }

    fn untype(&mut self, id: EventId) {
        let kind = self.slot(id).expect("in the store").kind;
        let s = self.by_type.get_mut(&kind).expect("typed when added");
        s.retain(|&x| x != id);
        if s.is_empty() {
            self.by_type.remove(&kind);
        }
    }

    /// `addOrUpdate` (GameTickEventStore.java:71-97): false, and nothing added, while an event with the same key
    /// still runs; a stopped one under the key is taken out first.
    pub fn add_or_update(&mut self, id: EventId, owner_live: bool) -> bool {
        let k = Self::key(id, self.get(id).expect("an event of this store's arena"));
        if let Some(&existing) = self.events.get(&k) {
            if self.running(existing) {
                return false;
            }
            self.remove(existing);
        }
        self.add(id, owner_live)
    }

    /// `remove`: out of the store at once, the pass already under way unchanged (GameTickEventStore.java:105-123).
    pub fn remove(&mut self, id: EventId) {
        let Some(e) = self.get(id) else { return };
        let k = Self::key(id, e);
        if self.events.get(&k) != Some(&id) {
            return;
        }
        self.events.remove(&k);
        self.untype(id);
        self.unlist(id);
    }

    /// `e` out of its player's list or the others.
    fn unlist(&mut self, id: EventId) {
        let slot = self.slot_mut(id).expect("in the store");
        let seq = slot.seq.take().expect("in the store");
        let e = slot.event.as_mut().expect("in the arena");
        let held = std::mem::take(&mut e.holds_made_for).then(|| e.made_for.expect("held"));
        let owner = e.owner;
        let listing = e.listing.clone();
        self.let_go.extend(held);
        self.order.remove(&seq);
        match owner {
            Some(MobRef::Player(p)) => {
                let l = self.by_player.get_mut(&p).expect("listed when added");
                l.retain(|&x| x != id);
                if l.is_empty() {
                    self.by_player.remove(&p);
                }
            }
            _ => {
                self.non_player.remove(&seq);
                let e = self.get(id).expect("in the arena");
                let e_seq = e.seq;
                if e.wheel {
                    if self.in_pass && e_seq < self.pass_start && e_seq > self.cursor {
                        self.get_mut(id).expect("in the arena").leaving = true;
                        self.leaving.push(id);
                    } else {
                        self.leave(id);
                    }
                }
            }
        }
        self.unheld.push(id);
        if let Some(l) = listing {
            l.listed(false);
        }
    }

    /// An event an add was asked of that has not been taken: its maker hears it is out of the store.
    pub fn not_taken(&mut self, id: EventId) {
        if !self.has(id)
            && let Some(l) = self.get(id).and_then(|e| e.listing.clone())
        {
            l.listed(false);
        }
    }

    /// Where a maker says it has let go of its event ([`EventStore::makers_gone`]).
    pub fn maker_gone_queue(&self) -> Rc<RefCell<Vec<EventId>>> {
        self.makers_gone.clone()
    }

    /// Whether the event's maker still holds it.
    pub fn held(&self, id: EventId) -> bool {
        self.slot(id).is_some_and(|s| s.held)
    }

    /// `contains`: whether an event with this event's key is in the store, this one or another.
    pub fn contains(&self, id: EventId) -> bool {
        self.get(id).is_some_and(|e| self.events.contains_key(&Self::key(id, e)))
    }

    /// Whether this very event is in the store (`events.get(key(e)) == e`).
    pub fn has(&self, id: EventId) -> bool {
        self.slot(id).is_some_and(|s| s.seq.is_some())
    }

    /// The snapshot `processEvents(player)` walks.
    pub(crate) fn player_snapshot(&self, p: PlayerId) -> Vec<EventId> {
        self.by_player.get(&p).cloned().unwrap_or_default()
    }

    /// `cleanupEvents`: every stopped event leaves the store.
    pub fn cleanup(&mut self) {
        for id in std::mem::take(&mut self.stopped) {
            if self.running(id) || !self.has(id) {
                continue;
            }
            let k = Self::key(id, self.get(id).expect("contained"));
            self.events.remove(&k);
            self.untype(id);
            self.unlist(id);
        }
        if self.check_stops {
            for id in self.order.values() {
                let e = self.get(*id).expect("in the store");
                assert!(e.running, "the event {} stopped without the store being told", e.name);
            }
        }
        for id in std::mem::take(&mut self.unheld) {
            if let Some(slot) = self.slot_mut(id)
                && !slot.held
                && slot.seq.is_none()
            {
                slot.event = None;
                self.free.push(id.index);
            }
        }
    }

    /// The players whose objects events that have left the store held, since the last call: the world lets go of
    /// them at its sweep, after every run of the tick.
    pub fn let_go(&mut self) -> Vec<PlayerId> {
        std::mem::take(&mut self.let_go)
    }

    /// How many events the arena has: those in the store, and those out of it that are still held.
    pub fn live(&self) -> usize {
        self.slots.iter().filter(|s| s.event.is_some()).count()
    }

    /// How many events are in the store.
    pub fn listed(&self) -> usize {
        self.order.len()
    }

    /// `getTrackedEvents`: every event in the store, in insertion order (GameTickEventStore.java:155-159).
    pub fn tracked(&self) -> Vec<EventId> {
        self.order.values().copied().collect()
    }

    /// `getEvents(type)`: the events of exactly that class, in insertion order (GameTickEventStore.java:143-147).
    pub fn of_type<T: 'static>(&self) -> Vec<EventId> {
        self.by_type.get(&TypeId::of::<T>()).cloned().unwrap_or_default()
    }

    /// `hasEvent(type)`: an event of exactly that class is in the store (GameTickEventStore.java:149-153).
    pub fn has_type<T: 'static>(&self) -> bool {
        self.by_type.contains_key(&TypeId::of::<T>())
    }

    /// The player's events in order, stopped ones not yet cleaned up included.
    pub fn player_events(&self, p: PlayerId) -> Vec<EventId> {
        self.player_snapshot(p)
    }
}

/// An event's body out of the store while it runs: put back as the run returns or unwinds, where the event is still
/// there.
struct Running<'a> {
    world: &'a mut GameWorld,
    id: EventId,
    body: Option<Box<dyn super::Body>>,
}

impl Running<'_> {
    /// The body back in its event; the body itself where the run took the event out of the store.
    fn put_back(mut self) -> Option<Box<dyn super::Body>> {
        let body = self.body.take()?;
        match self.world.events.get_mut(self.id) {
            Some(e) => {
                e.body = Some(body);
                None
            }
            None => Some(body),
        }
    }
}

impl Drop for Running<'_> {
    fn drop(&mut self) {
        if let Some(body) = self.body.take()
            && let Some(e) = self.world.events.get_mut(self.id)
        {
            e.body = Some(body);
        }
    }
}

impl GameWorld {
    /// [`EventStore::make`], [`EventStore::add`] and [`EventStore::release`] in one, for an event nothing keeps:
    /// whether the store took it.
    pub fn add_event(&mut self, event: GameEvent) -> bool {
        let id = self.events.make(event);
        let added = self.add_made_event(id);
        self.events.release(id);
        added
    }

    /// The events whose makers let go of them since the last sweep, out of the store: what each holds let go
    /// (`Stopper::dropped`), and the event with it.
    pub fn makers_gone(&mut self) {
        let gone = std::mem::take(&mut *self.events.makers_gone.borrow_mut());
        for id in gone {
            if !self.events.held(id) || self.events.has(id) {
                continue;
            }
            let stopper = self.events.get_mut(id).and_then(|e| e.stopper.take());
            if let Some(mut stopper) = stopper {
                stopper.dropped(self);
                if let Some(e) = self.events.get_mut(id) {
                    e.stopper = Some(stopper);
                }
            }
            self.events.release(id);
        }
    }

    /// [`EventStore::add`] of an event its maker holds. An event made for a player holds the player's object while
    /// it is in the store, so that its run finds the player as Java's `madeFor` does, gone from the world or not.
    pub fn add_made_event(&mut self, id: EventId) -> bool {
        let live = match self.events.get(id).and_then(GameEvent::owner) {
            Some(MobRef::Player(p)) => self.membership_live(p),
            _ => true,
        };
        let added = self.events.add(id, live);
        if added
            && let Some(e) = self.events.get_mut(id)
            && let Some(p) = e.made_for
            && !e.holds_made_for
        {
            e.holds_made_for = true;
            self.hold_player(p);
        }
        added
    }

    /// `GameTickEvent.stop`: the flag cleared, the store told, and what the event's own `stop` does besides, at
    /// once, whether or not the event's run is under way.
    pub fn stop_event(&mut self, id: EventId) {
        let Some(e) = self.events.get_mut(id) else { return };
        e.running = false;
        let stopper = e.stopper.take();
        self.events.told_stopped(id);
        if let Some(mut stopper) = stopper {
            stopper.stopped(self);
            if let Some(e) = self.events.get_mut(id) {
                e.stopper = Some(stopper);
            }
        }
    }

    /// `GameTickEvent.restart`.
    pub fn restart_event(&mut self, id: EventId) {
        self.events.restart(id);
    }

    /// `GameTickEvent.call` (GameTickEvent.java:43-65): count down first, then run when due. An exception is logged
    /// and stops the event, and the pass goes on with the next. What fastrsc does not model (an
    /// `UnsupportedOperationException`) fails the tick, or with `not_built` containing is logged as any exception
    /// is. An `Error` neither stops the event nor counts it down again: the pass goes on, and the event runs again
    /// at the next. It is logged, a deliberate deviation (design §2, U106).
    fn do_run(&mut self, id: EventId) -> Result<(), Fault> {
        let Some(e) = self.events.get_mut(id) else { return Ok(()) };
        // A scheduled event's visit is counted by the pass itself.
        let left = if e.wheel {
            self.events.ticks_before_run(id).expect("checked above")
        } else {
            e.ticks_before_run -= 1;
            e.ticks_before_run
        };
        let e = self.events.get_mut(id).expect("checked above");
        if !(e.running && left <= 0) {
            return Ok(());
        }
        let body = e.body.take().expect("an event runs once at a time");
        let name = e.name.clone();
        let owner = e.owner;
        let mut running = Running { world: self, id, body: Some(body) };
        let result = running.body.as_mut().expect("put in above").run(id, running.world);
        // A body whose event its run took out of the store is dropped as this returns.
        let _gone = running.put_back();
        match result {
            Ok(()) => {
                if let Some(e) = self.events.get_mut(id) {
                    e.times_ran += 1;
                    let delay = e.delay_ticks;
                    self.events.countdown(id, delay);
                }
                Ok(())
            }
            Err(f) if f.kind == Kind::Unsupported => {
                let who = not_built::who(self, owner);
                match self.contain(f, &who, &format!("the event {name}")) {
                    Ok(()) => {
                        self.stop_event(id);
                        Ok(())
                    }
                    Err(f) => Err(f),
                }
            }
            Err(f) if f.kind == Kind::Runtime => {
                self.engine_exception(&format!("Exception while executing GameTickEvent call() {name}: {f}"));
                self.stop_event(id);
                Ok(())
            }
            Err(f) => {
                self.engine_exception(&format!("Error while executing GameTickEvent call() {name}: {f}"));
                Ok(())
            }
        }
    }

    fn run_event(&mut self, id: EventId) -> Result<(), Fault> {
        let running = self.events.running(id);
        // Where the world logs movements, each is named after the event that made it (EventStore.java:284-297).
        let scoped = self.audit.movements();
        if scoped && let Some(e) = self.events.get_mut(id) {
            self.audit.scope = Some(std::borrow::Cow::Owned(e.name.clone()));
        }
        let result = crate::restore::restoring(
            self,
            |w| w.do_run(id),
            |w| {
                if scoped {
                    w.audit.scope = None;
                }
            },
        );
        // Its run stopped it; the stop has told the store already, and the cleanup takes it once.
        if running && !self.events.running(id) {
            self.events.told_stopped(id);
        }
        result
    }

    /// `processNonPlayerEvents`: a snapshot, in insertion order; of it, the events due run.
    pub fn run_non_player_events(&mut self) -> Result<(), Fault> {
        let s = &mut self.events;
        s.pass += 1;
        s.in_pass = true;
        s.pass_start = s.next_seq;
        s.cursor = -1;
        std::mem::swap(&mut s.next, &mut s.current);
        s.current.sort();
        let mut i = 0;
        let mut failed = None;
        loop {
            let s = &mut self.events;
            // A pass that threw leaves its runs not reached, each scheduled again since.
            while let Some(d) = s.due.peek() {
                if s.stands(&d.0) {
                    break;
                }
                s.due.pop();
            }
            let d = s.due.peek().map(|d| d.0);
            let queued = d.is_some_and(|d| d.pass <= s.pass);
            let (id, r#gen) = if i < s.current.events.len() && (!queued || s.current.seqs[i] < d.expect("queued").seq) {
                i += 1;
                (s.current.events[i - 1], s.current.gens[i - 1])
            } else if queued {
                s.due.pop();
                let d = d.expect("queued");
                (d.e, d.r#gen)
            } else {
                break;
            };
            let seq = match s.get(id) {
                Some(e) if e.wheel && e.r#gen == r#gen => e.seq,
                _ => continue,
            };
            s.cursor = seq;
            s.visited += 1;
            let result = self.run_event(id);
            // A run that set its countdown again was scheduled by it.
            if self.events.get(id).is_some_and(|e| e.wheel && e.r#gen == r#gen) {
                self.events.schedule(id);
            }
            if let Err(f) = result {
                failed = Some(f);
                break;
            }
        }
        let s = &mut self.events;
        s.current.clear();
        s.in_pass = false;
        if failed.is_some() {
            s.unvisit();
        }
        s.cursor = -1;
        for id in std::mem::take(&mut s.leaving) {
            if s.get(id).is_some_and(|e| e.leaving) {
                s.leave(id);
            }
        }
        for id in std::mem::take(&mut s.requeued) {
            if let Some(e) = s.get_mut(id)
                && e.wheel
                && e.requeue >= 0
            {
                e.seq = e.requeue;
                e.requeue = -1;
                s.schedule(id);
            }
        }
        match failed {
            Some(f) => Err(f),
            None => Ok(()),
        }
    }

    /// `processEvents(player)`: a snapshot of the player's events.
    pub fn run_player_events(&mut self, p: PlayerId) -> Result<(), Fault> {
        for id in self.events.player_snapshot(p) {
            self.run_event(id)?;
        }
        Ok(())
    }

    /// `logoutSaveSuccess`: every event of the player stops (reference PlayerSaveRequest.java:64), its membership
    /// gone already, so no other is taken.
    pub fn stop_player_events(&mut self, p: PlayerId) {
        for id in self.events.player_snapshot(p) {
            self.stop_event(id);
        }
    }
}

impl EventStore {
    /// A pass that threw: the events of its snapshot it had not reached were not counted down.
    fn unvisit(&mut self) {
        // One taken out, put back and taken out again is listed as leaving twice.
        let mut missed: Vec<EventId> = Vec::new();
        for &id in &self.leaving {
            if self.get(id).is_some_and(|e| e.leaving && e.seq > self.cursor) && !missed.contains(&id) {
                missed.push(id);
            }
        }
        for &id in self.non_player.values() {
            let e = self.get(id).expect("in the store");
            if e.seq < self.pass_start && e.seq > self.cursor && !missed.contains(&id) {
                missed.push(id);
            }
        }
        for id in missed {
            if let Some(e) = self.get_mut(id)
                && e.wheel
            {
                e.zero_at += 1;
                self.schedule(id);
            }
        }
    }
}
