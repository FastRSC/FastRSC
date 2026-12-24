//! `fastrsc.backbone.bus.MemoryBus`: the bus for worlds in one process (design §8): the same contract as
//! [`super::pg_bus::PgBus`], in memory. One log in the bus's order, the keyed state beside it; every endpoint reads
//! the log from its own position.

use super::endpoint::{Bus, Delivery, Endpoint, Mode, Snapshot};
use super::message::Message;
use crate::sql::{Conn, SqlError};
use fastrsc_server::persist::{Completion, StoreError};
use std::collections::{BTreeMap, HashSet, VecDeque};
use std::sync::atomic::{AtomicBool, AtomicI64, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};

/// An entry of the log: a message, or an instance declared down.
enum Entry {
    Sent(Message),
    Down { world: i32, instance: i64 },
}

struct State {
    /// The log from id `base + 1`.
    log: VecDeque<Entry>,
    base: i64,
    head: i64,
    /// What is kept, by (kind, key, scope), in that order.
    state: BTreeMap<(i32, i64, i32), Message>,
    down: HashSet<i64>,
    /// Each open endpoint's position, by the endpoint's number.
    positions: BTreeMap<u64, i64>,
}

struct Shared {
    state: Mutex<State>,
    endpoints: AtomicU64,
}

impl Shared {
    fn lock(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
    }
}

pub struct MemoryBus {
    mode: Mode,
    shared: Arc<Shared>,
}

impl MemoryBus {
    pub fn new(mode: Mode) -> MemoryBus {
        MemoryBus {
            mode,
            shared: Arc::new(Shared {
                state: Mutex::new(State {
                    log: VecDeque::new(),
                    base: 0,
                    head: 0,
                    state: BTreeMap::new(),
                    down: HashSet::new(),
                    positions: BTreeMap::new(),
                }),
                endpoints: AtomicU64::new(0),
            }),
        }
    }

    /// The world `world`'s instance `instance` is down: what it kept goes, and every world is told.
    pub fn world_down(&self, world: i32, instance: i64) {
        let mut s = self.shared.lock();
        s.down.insert(instance);
        s.head += 1;
        s.log.push_back(Entry::Down { world, instance });
        s.state.retain(|_, m| !(m.from == world && m.instance == instance));
    }
}

fn keep(s: &mut State, m: &Message) {
    let Some(key) = m.key else { return };
    let k = (m.kind, key.key, key.scope);
    if let Some(kept) = s.state.get(&k)
        && kept.key.is_some_and(|kk| kk.epoch > key.epoch)
    {
        return;
    }
    if key.retire {
        s.state.remove(&k);
    } else {
        s.state.insert(k, m.clone());
    }
}

fn append(shared: &Shared, from: &MemoryEndpoint, batch: Vec<Message>) {
    let mut s = shared.lock();
    if s.down.contains(&from.instance) {
        from.fenced.store(true, Ordering::SeqCst);
        return;
    }
    for m in batch {
        s.head += 1;
        let sent = m.sent(s.head, from.world, from.instance);
        keep(&mut s, &sent);
        s.log.push_back(Entry::Sent(sent));
    }
}

/// Drops the log every open endpoint has read past.
fn compact(s: &mut State) {
    let low = s.positions.values().fold(s.head, |low, &p| low.min(p));
    let drop = (low - s.base) as usize;
    if drop >= 4096 || (drop > 0 && drop == s.log.len()) {
        s.log.drain(..drop);
        s.base = low;
    }
}

fn read(shared: &Shared, e: &MemoryEndpoint, up_to: i64) -> Vec<Delivery> {
    let mut s = shared.lock();
    let mut out = Vec::new();
    let position = e.position.load(Ordering::SeqCst);
    for id in position + 1..=up_to {
        match &s.log[(id - s.base - 1) as usize] {
            Entry::Sent(m) if m.reaches(e.world) => out.push(Delivery::Received(m.clone())),
            Entry::Down { world, instance } => out.push(Delivery::WorldDown { world: *world, instance: *instance }),
            Entry::Sent(_) => {}
        }
    }
    let position = position.max(up_to);
    e.position.store(position, Ordering::SeqCst);
    if let Some(p) = s.positions.get_mut(&e.number) {
        *p = position;
    }
    compact(&mut s);
    out
}

impl Bus for MemoryBus {
    fn join(&self, world: i32, instance: i64) -> Result<Arc<dyn Endpoint>, StoreError> {
        let mut s = self.shared.lock();
        let number = self.shared.endpoints.fetch_add(1, Ordering::SeqCst);
        let joined = Snapshot { head: s.head, state: s.state.values().cloned().collect() };
        s.positions.insert(number, joined.head);
        let (position, watermark) = (AtomicI64::new(joined.head), AtomicI64::new(joined.head));
        Ok(Arc::new(MemoryEndpoint {
            shared: self.shared.clone(),
            number,
            world,
            instance,
            mode: self.mode,
            joined,
            position,
            watermark,
            pending: Mutex::new(Vec::new()),
            fenced: AtomicBool::new(false),
        }))
    }

    fn announce_within(&self, _c: &mut Conn, _m: &Message) -> Result<bool, SqlError> {
        Ok(false)
    }

    fn announce(&self, m: Message) -> Result<(), StoreError> {
        let mut s = self.shared.lock();
        s.head += 1;
        let sent = m.sent(s.head, 0, 0);
        keep(&mut s, &sent);
        s.log.push_back(Entry::Sent(sent));
        Ok(())
    }

    fn world_down_after_commit(&self, world: i32, instance: i64) {
        self.world_down(world, instance);
    }

    fn close(&self) {}
}

struct MemoryEndpoint {
    shared: Arc<Shared>,
    /// This endpoint's number among the bus's, which its position is kept by.
    number: u64,
    world: i32,
    instance: i64,
    mode: Mode,
    joined: Snapshot,
    /// The last id read, written under the bus's lock.
    position: AtomicI64,
    watermark: AtomicI64,
    pending: Mutex<Vec<Message>>,
    fenced: AtomicBool,
}

impl Endpoint for MemoryEndpoint {
    fn world(&self) -> i32 {
        self.world
    }

    fn instance(&self) -> i64 {
        self.instance
    }

    fn mode(&self) -> Mode {
        self.mode
    }

    fn joined(&self) -> &Snapshot {
        &self.joined
    }

    fn post(&self, m: Message) {
        if self.mode == Mode::Live {
            append(&self.shared, self, vec![m]);
        } else {
            self.pending.lock().unwrap_or_else(std::sync::PoisonError::into_inner).push(m);
        }
    }

    fn post_within(&self, _c: &mut Conn, _m: &Message) -> Result<bool, SqlError> {
        Ok(false)
    }

    fn arrived(&self) -> Vec<Delivery> {
        let up_to =
            if self.mode == Mode::Live { self.shared.lock().head } else { self.watermark.load(Ordering::SeqCst) };
        read(&self.shared, self, up_to)
    }

    fn flush(&self) -> Completion<()> {
        let batch = std::mem::take(&mut *self.pending.lock().unwrap_or_else(std::sync::PoisonError::into_inner));
        if !batch.is_empty() {
            append(&self.shared, self, batch);
        }
        Completion::done(())
    }

    fn catch_up(&self) -> Completion<()> {
        let head = self.shared.lock().head;
        self.watermark.store(head, Ordering::SeqCst);
        Completion::done(())
    }

    fn fenced(&self) -> bool {
        self.fenced.load(Ordering::SeqCst)
    }

    fn close(&self) {
        self.shared.lock().positions.remove(&self.number);
    }
}
