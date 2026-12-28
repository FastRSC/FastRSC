//! `fastrsc.backbone.bus.PgBus`: the bus in the deployment's Postgres (design §8): an outbox table read by id,
//! `NOTIFY` only as a doorbell.
//!
//! - A write bumps `bus_head` in its transaction, so ids commit in id order: a reader that has seen id n has seen
//!   everything below it, and reads from its last position never skip a late commit.
//! - A reader keeps its position in memory. A lost listener connection loses only doorbells: it reconnects and reads
//!   on from its position. Messages pruned while it was away make it start over from a snapshot.
//! - A process's live readers read from one feed ([`Feed`]): each fetch reads every message after the last one fetched
//!   once, for all of its worlds.
//! - The messages are partitioned by id, and the prune drops whole partitions ([`prune`]).
//! - The world applies what arrived at its tick boundaries only, so a live reader reads once a tick, shortly before
//!   the boundary it expects, and only when a doorbell rang or its poll ran out since its last read. One that slept
//!   through that window reads at once after the boundary, for the next.
//! - Each write checks the sender's world instance is still up, under the same row lock the reaper takes, so a world
//!   declared down can never write again.

use super::endpoint::{Bug, Bus, Delivery, Endpoint, Log, Mode, Snapshot};
use super::message::{ALL_WORLDS, EVERY_WORLD, Key, Message, WORLD_DOWN};
use crate::database::{Database, Line};
use crate::outage::Outage;
use crate::sql::{Conn, Failure, P, SqlError, get};
use fastrsc_server::persist::{Completion, StoreError};
use std::collections::{HashMap, VecDeque};
use std::sync::atomic::{AtomicBool, AtomicI64, Ordering};
use std::sync::mpsc::{Sender, channel};
use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::time::{Duration, Instant};

pub const CHANNEL: &str = "fastrsc_bus";
const FETCH: usize = 1000;
/// The most a live endpoint holds unwritten, in [`size`]'s bytes, before a post waits for the writer: what is
/// posted is never dropped, and the world that posts faster than the database takes it slows to its pace.
pub const BACKLOG: usize = 32 << 20;
/// The most a write's transaction takes, in messages and in [`size`]'s bytes: it holds the sender's row of `worlds`,
/// which its heartbeat beats on, only as long as one such batch takes.
pub const WRITE_MESSAGES: usize = 1000;
pub const WRITE_BYTES: usize = 4 << 20;

/// A stepped reader's batch after its position, with the bus head's prune mark in the same statement: one row with no
/// message when nothing is there.
fn read_statement() -> String {
    format!(
        "SELECT h.pruned_below, m.id, m.from_world, m.instance, m.to_world, m.kind, m.body, m.state_key, m.epoch, m.retire, m.state_scope FROM bus_head h LEFT JOIN LATERAL (SELECT id, from_world, instance, to_world, kind, body, state_key, epoch, retire, state_scope FROM bus_messages WHERE id > ? AND (to_world = -1 OR (to_world = 0 OR to_world = ?) AND from_world <> ?) ORDER BY id LIMIT {FETCH}) m ON true ORDER BY m.id"
    )
}

/// How long before the boundary it expects a live reader reads: its read's round trip and the reader's wake-up.
const LEAD_NANOS: i64 = 30_000_000;

/// The clock a live reader paces its reads on and a boundary is timed by: monotonic nanoseconds.
pub type Nanos = Arc<dyn Fn() -> i64 + Send + Sync>;

fn system_nanos() -> Nanos {
    let start = Instant::now();
    // Never 0: 0 is "none yet" for a boundary and a read.
    Arc::new(move || start.elapsed().as_nanos() as i64 + 1)
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
}

pub struct PgBus {
    db: Database,
    mode: Mode,
    poll: Duration,
    nanos: Nanos,
    doorbell: Arc<Doorbell>,
    feed: Arc<Feed>,
}

impl PgBus {
    /// `poll`: how long a live reader waits for a doorbell before it reads anyway.
    pub fn new(db: Database, mode: Mode, poll: Duration) -> PgBus {
        PgBus::with_clock(db, mode, poll, system_nanos())
    }

    /// A bus whose live readers pace their reads on `nanos`, a test's clock.
    pub fn with_clock(db: Database, mode: Mode, poll: Duration, nanos: Nanos) -> PgBus {
        let doorbell = Arc::new(Doorbell::new(db.clone()));
        let feed = Arc::new(Feed::new(db.clone(), doorbell.clone()));
        PgBus { db, mode, poll, nanos, doorbell, feed }
    }

    /// How many times this process's live readers have read the bus off the database ([`Feed`]).
    pub fn fetches(&self) -> i64 {
        self.feed.fetches.load(Ordering::SeqCst)
    }
}

/// The process's fetches of the bus for all of its live readers: one statement reads every message after the last one
/// fetched, whatever world it is for, and each reader takes what is for its world from what the fetches gave, in the
/// bus's order. Each reader keeps its own pace ([`Inner::read_loop`]) and its own place; a read is served by the last
/// fetch when that fetch is one the reader has not taken from yet and it began after every doorbell ring the reader
/// had seen, so a fetch began after any commit whose ring woke the reader; otherwise the reader waits for the fetch
/// under way and then fetches, unless another fetch that will serve it began meanwhile. A fetch that finds messages it
/// needed pruned keeps a resync: each reader still behind the prune mark starts over from its snapshot. What every
/// reader has taken is let go.
struct Feed {
    db: Database,
    doorbell: Arc<Doorbell>,
    state: Mutex<FeedState>,
    fetched: Condvar,
    fetches: AtomicI64,
}

#[derive(Default)]
struct FeedState {
    /// The last id fetched, or after a resync the id before the oldest message kept.
    position: i64,
    /// What the fetches gave that a reader has yet to take, the first numbered `first`.
    entries: VecDeque<Entry>,
    first: u64,
    /// The fetches begun and done, whether one is under way, and the doorbell's rings as the last one done began.
    started: u64,
    done: u64,
    fetching: bool,
    rang: u64,
    /// Each live reader's next entry and the fetches done when it last took, by the reader's number.
    readers: HashMap<u64, Cursor>,
    next_reader: u64,
}

#[derive(Clone, Copy)]
struct Cursor {
    next: u64,
    served: u64,
}

enum Entry {
    Message(Message),
    /// Messages after `through` were pruned before the feed read them: a reader behind starts over from the snapshot.
    Resync {
        snapshot: Snapshot,
        through: i64,
    },
}

/// What a read needs of a fetch.
#[derive(Clone, Copy)]
enum Need {
    /// A fetch the reader has not taken from, begun after the doorbell's `rings`.
    Rang(u64),
    /// A fetch begun after the read was asked for: a catch-up's.
    Now,
}

impl Feed {
    fn new(db: Database, doorbell: Arc<Doorbell>) -> Feed {
        Feed {
            db,
            doorbell,
            state: Mutex::new(FeedState::default()),
            fetched: Condvar::new(),
            fetches: AtomicI64::new(0),
        }
    }

    /// A new live reader's snapshot and number, taken with no fetch under way, so every fetch after it starts at or
    /// before its head: the reader takes what comes after its head. The first reader of an idle feed sets the feed's
    /// place to its head.
    fn join(&self) -> Result<(Snapshot, u64), StoreError> {
        let mut st = lock(&self.state);
        while st.fetching {
            st = self.fetched.wait(st).unwrap_or_else(std::sync::PoisonError::into_inner);
        }
        let joined = self.db.snapshot(|c| Ok(snapshot(c)?))?;
        if st.readers.is_empty() {
            st.position = joined.head;
            st.first += st.entries.len() as u64;
            st.entries.clear();
        }
        let number = st.next_reader;
        st.next_reader += 1;
        let cursor = Cursor { next: st.first + st.entries.len() as u64, served: st.done };
        st.readers.insert(number, cursor);
        Ok((joined, number))
    }

    fn leave(&self, reader: u64) {
        let mut st = lock(&self.state);
        if st.readers.remove(&reader).is_some() {
            st.let_go();
        }
    }

    /// `inner`'s read: what the fetches gave for its world since its last, once a fetch that serves it ([`Need`]) is
    /// done, fetching on `line` when none is under way.
    fn read(&self, inner: &Inner, line: &Line, need: Need) -> Result<(), StoreError> {
        let reader = inner.reader.expect("a live reader");
        let mut st = lock(&self.state);
        let after = st.started + 1;
        loop {
            let Some(cursor) = st.readers.get(&reader).copied() else { return Ok(()) };
            let served = match need {
                Need::Rang(rings) => st.done > cursor.served && st.rang >= rings,
                Need::Now => st.done >= after,
            };
            if served {
                break;
            }
            if st.fetching {
                st = self.fetched.wait(st).unwrap_or_else(std::sync::PoisonError::into_inner);
                continue;
            }
            st.fetching = true;
            st.started += 1;
            let from = st.position;
            drop(st);
            let rings = self.doorbell.rings();
            let got = line.lock().auto_commit(|c| self.fetch(c, from).map_err(Failure::Thrown));
            st = lock(&self.state);
            st.fetching = false;
            self.fetched.notify_all();
            match got {
                Ok((entries, position)) => {
                    self.fetches.fetch_add(1, Ordering::SeqCst);
                    st.entries.extend(entries);
                    st.position = position;
                    st.done = st.started;
                    st.rang = rings;
                }
                Err(e) => {
                    st.started = st.done;
                    return Err(e);
                }
            }
        }
        let taken = st.take(reader, inner);
        st.let_go();
        taken
    }

    /// Every message after `from`, in batches, a resync first when the first batch's prune mark shows some were pruned;
    /// with the place they leave the feed at.
    fn fetch(&self, c: &mut Conn, mut from: i64) -> Result<(Vec<Entry>, i64), StoreError> {
        let read = feed_statement();
        let mut out = Vec::new();
        let mut first = true;
        loop {
            let rows = c.query(&read, &[P::Long(from)])?;
            let pruned_below = match rows.first() {
                Some(row) => get::long(row, 1)?,
                None => 0,
            };
            if first && from + 1 < pruned_below {
                let snapshot = self.db.snapshot(|c| Ok(snapshot(c)?))?;
                out.push(Entry::Resync { snapshot, through: pruned_below - 1 });
                from = pruned_below - 1;
                first = false;
                continue;
            }
            first = false;
            let mut batch = 0;
            for row in &rows {
                if let Some(m) = message(row)? {
                    batch += 1;
                    from = m.id;
                    out.push(Entry::Message(m));
                }
            }
            if batch < FETCH {
                return Ok((out, from));
            }
        }
    }
}

impl FeedState {
    /// What the fetches gave since `reader`'s last read, for `inner`'s world, onto what arrived. A world-down whose
    /// body is short fails the read past it, as a read of it alone would.
    fn take(&mut self, reader: u64, inner: &Inner) -> Result<(), StoreError> {
        let world = inner.world;
        let cursor = self.readers.get_mut(&reader).expect("a reader of the feed");
        cursor.served = self.done;
        let mut place = lock(&inner.place);
        let mut arrived = lock(&inner.arrived);
        let mut failed = None;
        while cursor.next < self.first + self.entries.len() as u64 {
            let entry = &self.entries[(cursor.next - self.first) as usize];
            cursor.next += 1;
            let m = match entry {
                Entry::Resync { snapshot, through } => {
                    if place.position < *through {
                        arrived.push_back(Delivery::Resync(snapshot.clone()));
                        place.keyed_through = snapshot.head;
                        place.position = *through;
                    }
                    continue;
                }
                Entry::Message(m) => m,
            };
            if m.id <= place.position {
                continue;
            }
            place.position = m.id;
            let addressed = m.to == ALL_WORLDS || (m.to == EVERY_WORLD || m.to == world) && m.from != world;
            if !addressed || m.key.is_some() && m.id <= place.keyed_through {
                continue;
            }
            match delivery(m.clone()) {
                Ok(d) => arrived.push_back(d),
                Err(e) => {
                    failed = Some(e);
                    break;
                }
            }
        }
        inner.read_through.store(place.position, Ordering::SeqCst);
        failed.map_or(Ok(()), Err)
    }

    /// Lets go of what every reader has taken.
    fn let_go(&mut self) {
        let taken = self.readers.values().map(|c| c.next).min().unwrap_or(self.first + self.entries.len() as u64);
        while self.first < taken {
            self.entries.pop_front();
            self.first += 1;
        }
    }
}

/// The feed's batch after its place, with the bus head's prune mark in the same statement: one row with no message
/// when nothing is there.
fn feed_statement() -> String {
    format!(
        "SELECT h.pruned_below, m.id, m.from_world, m.instance, m.to_world, m.kind, m.body, m.state_key, m.epoch, m.retire, m.state_scope FROM bus_head h LEFT JOIN LATERAL (SELECT id, from_world, instance, to_world, kind, body, state_key, epoch, retire, state_scope FROM bus_messages WHERE id > ? ORDER BY id LIMIT {FETCH}) m ON true ORDER BY m.id"
    )
}

/// The message of a read's row, none for the row with no message.
fn message(row: &tokio_postgres::Row) -> Result<Option<Message>, SqlError> {
    let Some(id) = get::opt_long(row, 2)? else { return Ok(None) };
    let key = match get::opt_long(row, 8)? {
        None => None,
        Some(key) => Some(Key {
            key,
            scope: get::opt_int(row, 11)?.unwrap_or(0),
            epoch: get::opt_long(row, 9)?.unwrap_or(0),
            retire: get::opt_bool(row, 10)?.unwrap_or(false),
        }),
    };
    Ok(Some(Message {
        id,
        from: get::int(row, 3)?,
        instance: get::long(row, 4)?,
        to: get::int(row, 5)?,
        kind: get::int(row, 6)?,
        body: get::bytes(row, 7)?.unwrap_or_default(),
        key,
    }))
}

/// A message read as what arrives: a world-down as its world and instance, any other as itself. A world-down's body
/// too short is `BufferUnderflowException`.
fn delivery(m: Message) -> Result<Delivery, StoreError> {
    if m.kind != WORLD_DOWN {
        return Ok(Delivery::Received(m));
    }
    let (Some(world), Some(instance)) = (m.body.get(0..4), m.body.get(4..12)) else {
        return Err(StoreError::IllegalState(format!(
            "java.nio.BufferUnderflowException: a world-down of {} bytes",
            m.body.len()
        )));
    };
    let world = i32::from_be_bytes(world.try_into().expect("four bytes"));
    let instance = i64::from_be_bytes(instance.try_into().expect("eight bytes"));
    Ok(Delivery::WorldDown { world, instance })
}

/// The process's doorbell: one connection listening on [`CHANNEL`] for all of the bus's live readers, whatever the
/// number of its worlds. Each ring (and each connection made anew, which may have missed some) is counted and wakes
/// every reader. Its thread runs while any reader does, a later reader starting it again.
struct Doorbell {
    db: Database,
    bell: Mutex<Bell>,
    rung: Condvar,
}

struct Bell {
    rings: u64,
    readers: usize,
    listening: bool,
}

/// How long the listener waits for a ring before it looks whether any reader is left.
const LISTEN_WAIT: Duration = Duration::from_secs(1);

impl Doorbell {
    fn new(db: Database) -> Doorbell {
        Doorbell { db, bell: Mutex::new(Bell { rings: 0, readers: 0, listening: false }), rung: Condvar::new() }
    }

    fn enter(self: &Arc<Doorbell>) {
        let mut b = lock(&self.bell);
        b.readers += 1;
        if !b.listening {
            b.listening = true;
            let bell = self.clone();
            std::thread::Builder::new()
                .name("bus listener".to_string())
                .spawn(move || bell.listen())
                .expect("the bus listener's thread");
        }
    }

    fn leave(&self) {
        lock(&self.bell).readers -= 1;
    }

    fn rings(&self) -> u64 {
        lock(&self.bell).rings
    }

    /// The count of rings once it is past `seen`, or as it is after `wait`.
    fn wait(&self, seen: u64, wait: Duration) -> u64 {
        let b = lock(&self.bell);
        let (b, _) = self.rung.wait_timeout_while(b, wait, |b| b.rings == seen).unwrap_or_else(|e| e.into_inner());
        b.rings
    }

    fn ring(&self) {
        lock(&self.bell).rings += 1;
        self.rung.notify_all();
    }

    /// Listens, connecting again whenever the connection goes, until no reader is left. A lost connection loses only
    /// doorbells: the readers' polls read anyway, and each connection made rings once.
    fn listen(&self) {
        let outage = Outage::stderr("bus listener");
        let mut backoff = 50u64;
        loop {
            let ran = (|| -> Result<(), StoreError> {
                let mut c = self.db.dedicated("bus listener")?;
                c.update(&format!("LISTEN {CHANNEL}"), &[])?;
                backoff = 50;
                outage.reached();
                self.ring();
                loop {
                    if self.done() {
                        return Ok(());
                    }
                    if !c.notifications(LISTEN_WAIT)?.is_empty() {
                        self.ring();
                    }
                }
            })();
            match ran {
                Ok(()) => return,
                Err(e) => {
                    if self.done() {
                        return;
                    }
                    if !outage.wait_out(&e) {
                        outage.line(&format!("could not listen for the bus's doorbell, listening again: {e}"));
                    }
                }
            }
            std::thread::sleep(Duration::from_millis(backoff));
            backoff = (backoff * 2).min(2_000);
        }
    }

    /// Whether no reader is left, the listener then let go in the same look, so a reader that enters after it starts
    /// another.
    fn done(&self) -> bool {
        let mut b = lock(&self.bell);
        if b.readers == 0 {
            b.listening = false;
        }
        !b.listening
    }
}

/// The head and every kept message, in one snapshot.
pub fn snapshot(c: &mut Conn) -> Result<Snapshot, SqlError> {
    let head = get::long(&c.query("SELECT last_id FROM bus_head", &[])?[0], 1)?;
    let mut state = Vec::new();
    for row in c.query(
        "SELECT kind, key, from_world, instance, epoch, message_id, body, scope FROM bus_state ORDER BY kind, key, scope",
        &[],
    )? {
        state.push(Message {
            id: get::long(&row, 6)?,
            from: get::int(&row, 3)?,
            instance: get::long(&row, 4)?,
            to: EVERY_WORLD,
            kind: get::int(&row, 1)?,
            body: get::bytes(&row, 7)?.unwrap_or_default(),
            key: Some(Key { key: get::long(&row, 2)?, scope: get::int(&row, 8)?, epoch: get::long(&row, 5)?, retire: false }),
        });
    }
    Ok(Snapshot { head, state })
}

/// Writes `batch` as `from`'s, inside `c`'s open transaction, and rings the doorbell.
pub fn write(c: &mut Conn, from: i32, instance: i64, batch: &[Message]) -> Result<(), SqlError> {
    if batch.is_empty() {
        return Ok(());
    }
    let last = get::long(
        &c.query("UPDATE bus_head SET last_id = last_id + ? RETURNING last_id", &[P::Int(batch.len() as i32)])?[0],
        1,
    )?;
    let mut id = last - batch.len() as i64;
    let mut rows = Vec::with_capacity(batch.len());
    for m in batch {
        id += 1;
        let keyed = match m.key {
            Some(k) => [P::Long(k.key), P::Long(k.epoch), P::Bool(k.retire), P::Short(k.scope as i16)],
            None => [P::NullLong, P::NullLong, P::NullBool, P::NullShort],
        };
        let mut row = vec![
            P::Long(id),
            P::Int(from),
            P::Long(instance),
            P::Int(m.to),
            P::Int(m.kind),
            P::Bytes(Some(m.body.clone())),
        ];
        row.extend(keyed);
        rows.push(row);
    }
    c.insert_batch(
        "INSERT INTO bus_messages (id, from_world, instance, to_world, kind, body, state_key, epoch, retire, state_scope) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
        &rows,
    )?;
    let mut id = last - batch.len() as i64;
    for m in batch {
        id += 1;
        if m.key.is_some() {
            keep(c, &m.sent(id, from, instance))?;
        }
    }
    c.update(&format!("NOTIFY {CHANNEL}"), &[])?;
    Ok(())
}

fn keep(c: &mut Conn, m: &Message) -> Result<(), SqlError> {
    let k = m.key.expect("a keyed message");
    if k.retire {
        c.update(
            "DELETE FROM bus_state WHERE kind = ? AND key = ? AND scope = ? AND epoch <= ?",
            &[P::Int(m.kind), P::Long(k.key), P::Short(k.scope as i16), P::Long(k.epoch)],
        )?;
        return Ok(());
    }
    c.update(
        "INSERT INTO bus_state (kind, key, from_world, instance, epoch, message_id, body, scope) VALUES (?, ?, ?, ?, ?, ?, ?, ?) ON CONFLICT (kind, key, scope) DO UPDATE SET from_world = EXCLUDED.from_world, instance = EXCLUDED.instance, epoch = EXCLUDED.epoch, message_id = EXCLUDED.message_id, body = EXCLUDED.body WHERE bus_state.epoch <= EXCLUDED.epoch",
        &[
            P::Int(m.kind),
            P::Long(k.key),
            P::Int(m.from),
            P::Long(m.instance),
            P::Long(k.epoch),
            P::Long(m.id),
            P::Bytes(Some(m.body.clone())),
            P::Short(k.scope as i16),
        ],
    )?;
    Ok(())
}

/// The ids a partition of `bus_messages` holds: partition k, `bus_messages_<k>`, holds those from k times this
/// (V47__bus_partitions.sql).
pub const PARTITION_IDS: i64 = 1 << 32;
/// The advisory lock a prune holds in each of its transactions, so that one runs at a time across the deployment.
pub const PRUNE_LOCK: i64 = 0x6661_7374_7273_6362;
/// How long a prune waits for the bus's table to drop and make partitions before it leaves them to the next prune.
const PRUNE_LOCK_TIMEOUT: &str = "2s";
/// Postgres's lock_not_available.
const LOCK_NOT_AVAILABLE: &str = "55P03";

/// The partitions of `bus_messages` by number, in order.
fn partitions(c: &mut Conn) -> Result<Vec<i64>, SqlError> {
    let mut out = Vec::new();
    for row in c.query(
        "SELECT c.relname FROM pg_inherits i JOIN pg_class c ON c.oid = i.inhrelid WHERE i.inhparent = 'bus_messages'::regclass ORDER BY length(c.relname), c.relname",
        &[],
    )? {
        if let Some(k) = get::string(&row, 1)?.strip_prefix("bus_messages_").and_then(|k| k.parse().ok()) {
            out.push(k);
        }
    }
    Ok(out)
}

/// The prune, every hundred beats of a world, in two transactions on `c`, whose open one it commits first; it drops
/// whole partitions and deletes no message.
///
/// - The first, under the head's row lock: when the next partition is made and the first message of the one written
///   now was posted more than a quarter of `keep` ago, the head moves to the id before the next partition's first, so
///   the writes that follow go there. Then, from the oldest, each partition before the one written now whose last
///   message was posted longer than `keep` ago is to be dropped, unless a world up has yet to read through it
///   (`worlds.bus_read`, which each beat reports) and that message is not twice `keep` old; and the head's prune mark
///   moves past its last message: a reader behind it starts over from a snapshot, before the partition goes. So every
///   message stays `keep` at least, and a world that falls further behind loses none for another `keep`.
/// - The second keeps what a dropped partition holds of a change to a name's socials that its account's stored ones do
///   not hold, which a login of the name makes on top of them, under the account in `bus_socials` (a deliberate
///   deviation, design §2, D-socials-every-realm), drops the partitions, and makes the one after the one written now.
///   Its locks wait [`PRUNE_LOCK_TIMEOUT`] for the bus's readers and writers, which wait for it in turn; past that, the
///   drops wait for the next prune. It ends by deleting what `bus_socials` keeps that a save has stored since.
///
/// The messages dropped, those kept in `bus_socials` not counted.
pub fn prune(c: &mut Conn, keep: Duration) -> Result<u64, SqlError> {
    let lock = format!("SELECT pg_try_advisory_xact_lock({PRUNE_LOCK})");
    let keep_seconds = keep.as_millis() as f64 / 1000.0;
    if !get::bool(&c.query(&lock, &[])?[0], 1)? {
        return Ok(0);
    }
    let last = get::long(&c.query("SELECT last_id FROM bus_head FOR UPDATE", &[])?[0], 1)?;
    let have = partitions(c)?;
    let mut now = (last + 1) / PARTITION_IDS;
    let mut head = last;
    if have.contains(&(now + 1)) {
        let first = c.query(
            "SELECT posted_at < now() - make_interval(secs => ?) FROM bus_messages WHERE id >= ? AND id < ? ORDER BY id LIMIT 1",
            &[P::Double(keep_seconds / 4.0), P::Long(now * PARTITION_IDS), P::Long((now + 1) * PARTITION_IDS)],
        )?;
        if let Some(row) = first.first()
            && get::bool(row, 1)?
        {
            now += 1;
            head = now * PARTITION_IDS - 1;
        }
    }
    let mut mark = 0;
    let mut dropped = Vec::new();
    for &k in have.iter().filter(|&&k| k < now) {
        let last_message = c.query(
            "SELECT id, posted_at < now() - make_interval(secs => ?) AND (posted_at < now() - make_interval(secs => ?) OR NOT EXISTS (SELECT 1 FROM worlds w WHERE w.up AND w.bus_read < m.id)) FROM bus_messages m WHERE id >= ? AND id < ? ORDER BY id DESC LIMIT 1",
            &[
                P::Double(keep_seconds),
                P::Double(keep_seconds * 2.0),
                P::Long(k * PARTITION_IDS),
                P::Long((k + 1) * PARTITION_IDS),
            ],
        )?;
        match last_message.first() {
            None => {}
            Some(row) if get::bool(row, 2)? => mark = get::long(row, 1)? + 1,
            Some(_) => break,
        }
        dropped.push(k);
    }
    if head != last || mark > 0 {
        c.update(
            "UPDATE bus_head SET last_id = ?, pruned_below = greatest(pruned_below, ?)",
            &[P::Long(head), P::Long(mark)],
        )?;
    }
    c.commit()?;
    if !get::bool(&c.query(&lock, &[])?[0], 1)? {
        return Ok(0);
    }
    let have = partitions(c)?;
    dropped.retain(|k| have.contains(k));
    let mut pruned = 0;
    for k in &dropped {
        let kept = c.update(
            &format!(
                "INSERT INTO bus_socials (account_id, id, body) SELECT a.id, m.id, m.body FROM bus_messages_{k} m JOIN accounts a ON int8send(a.username_hash) = substring(m.body FROM 1 FOR 8) AND a.socials_version < m.id WHERE m.kind = 15 ON CONFLICT DO NOTHING"
            ),
            &[],
        )?;
        let held = get::long(&c.query(&format!("SELECT count(*) FROM bus_messages_{k}"), &[])?[0], 1)?;
        pruned += held as u64 - kept;
    }
    let make = !have.contains(&(now + 1));
    if !dropped.is_empty() || make {
        c.update(&format!("SET LOCAL lock_timeout = '{PRUNE_LOCK_TIMEOUT}'"), &[])?;
        match c.update("LOCK TABLE bus_messages IN ACCESS EXCLUSIVE MODE", &[]) {
            Err(e) if e.state.as_deref() == Some(LOCK_NOT_AVAILABLE) => {
                c.rollback()?;
                return Ok(0);
            }
            locked => locked?,
        };
        if !dropped.is_empty() {
            let names: Vec<String> = dropped.iter().map(|k| format!("bus_messages_{k}")).collect();
            c.update(&format!("DROP TABLE {}", names.join(", ")), &[])?;
        }
        if make {
            c.update(
                &format!(
                    "CREATE TABLE bus_messages_{} PARTITION OF bus_messages FOR VALUES FROM ({}) TO ({})",
                    now + 1,
                    (now + 1) * PARTITION_IDS,
                    (now + 2) * PARTITION_IDS
                ),
                &[],
            )?;
        }
    }
    c.update(
        "DELETE FROM bus_socials s USING accounts a WHERE a.id = s.account_id AND a.socials_version >= s.id",
        &[],
    )?;
    Ok(pruned)
}

/// Inside `c`'s transaction: every world told that `world`'s instance `instance` is down, and what the bus kept for
/// it gone. The message goes as the dead instance's own, so it reaches every other world, the reaper among them.
pub fn world_down(c: &mut Conn, world: i32, instance: i64) -> Result<(), SqlError> {
    let mut body = Vec::with_capacity(12);
    body.extend_from_slice(&world.to_be_bytes());
    body.extend_from_slice(&instance.to_be_bytes());
    let m = Message { id: 0, from: 0, instance: 0, to: EVERY_WORLD, kind: WORLD_DOWN, body, key: None };
    write(c, world, instance, &[m])?;
    c.update("DELETE FROM bus_state WHERE from_world = ? AND instance = ?", &[P::Int(world), P::Long(instance)])?;
    Ok(())
}

impl Bus for PgBus {
    fn join(&self, world: i32, instance: i64) -> Result<Arc<dyn Endpoint>, StoreError> {
        if self.mode == Mode::Live {
            let (joined, reader) = self.feed.join()?;
            let e = Arc::new(PgEndpoint::new(self, world, instance, joined, Some(reader)));
            e.start_reader();
            return Ok(e);
        }
        let joined = self.db.snapshot(|c| Ok(snapshot(c)?))?;
        Ok(Arc::new(PgEndpoint::new(self, world, instance, joined, None)))
    }

    fn announce_within(&self, c: &mut Conn, m: &Message) -> Result<bool, SqlError> {
        write(c, 0, 0, std::slice::from_ref(m))?;
        Ok(true)
    }

    fn announce(&self, m: Message) -> Result<(), StoreError> {
        self.db.tx(|c| Ok(write(c, 0, 0, std::slice::from_ref(&m))?))
    }

    fn in_database(&self) -> bool {
        true
    }

    fn world_down_within(&self, c: &mut Conn, world: i32, instance: i64) -> Result<(), SqlError> {
        world_down(c, world, instance)
    }

    fn close(&self) {}
}

/// How many reads of the bus a Postgres endpoint has made; -1 for another bus's (`PgBus.reads`).
pub fn reads(e: &dyn Endpoint) -> i64 {
    e.reads()
}

/// When a live reader's last read ended, on the bus's clock; 0 before its first, -1 for another bus's endpoint
/// (`PgBus.lastRead`).
pub fn last_read(e: &dyn Endpoint) -> i64 {
    e.last_read()
}

/// The writer's batches: the one that failed to write, written again before anything after it, its number, and the
/// last number given (from 1). The writer's thread only.
struct Writes {
    unwritten: Vec<Message>,
    unwritten_number: i64,
    batches: i64,
}

/// A message's share of the backlog: its body and what holds it.
fn size(m: &Message) -> usize {
    m.body.len() + std::mem::size_of::<Message>()
}

/// What was posted and not yet written: the queue the writer takes, in order, and the messages held behind it, each
/// under its kind, key and scope. `bytes` counts both and the batch the writer took until it is written.
#[derive(Default)]
struct Pending {
    queue: VecDeque<Message>,
    held: Vec<Message>,
    held_at: HashMap<(i32, i64, i32), usize>,
    bytes: usize,
}

impl Pending {
    fn post(&mut self, m: Message) {
        self.release();
        self.ahead_of_held(m);
    }

    fn ahead_of_held(&mut self, m: Message) {
        self.bytes += size(&m);
        self.queue.push_back(m);
    }

    /// `m` held: in the place of the one held under its key at its epoch, else after everything held, what was held
    /// under its key at another epoch queued first.
    fn hold(&mut self, m: Message) {
        let k = m.key.expect("a held message is keyed");
        let at = (m.kind, k.key, k.scope);
        if let Some(&i) = self.held_at.get(&at) {
            if self.held[i].key.is_some_and(|h| h.epoch == k.epoch && !h.retire) && !k.retire {
                self.bytes = self.bytes - size(&self.held[i]) + size(&m);
                self.held[i] = m;
                return;
            }
            self.release();
        }
        self.bytes += size(&m);
        self.held_at.insert(at, self.held.len());
        self.held.push(m);
    }

    /// What is held, queued in its order; whether there was any.
    fn release(&mut self) -> bool {
        if self.held.is_empty() {
            return false;
        }
        self.queue.extend(self.held.drain(..));
        self.held_at.clear();
        true
    }

    /// The queue's first [`WRITE_MESSAGES`] messages and [`WRITE_BYTES`] bytes, one at least, for the writer, their
    /// bytes counted until [`Pending::written`]. A queue taken whole is left a new one, so a spike's capacity goes
    /// with it.
    fn take(&mut self) -> Vec<Message> {
        let (mut n, mut bytes) = (0, 0);
        for m in &self.queue {
            if n == WRITE_MESSAGES || n > 0 && bytes + size(m) > WRITE_BYTES {
                break;
            }
            n += 1;
            bytes += size(m);
        }
        if n == self.queue.len() {
            return Vec::from(std::mem::take(&mut self.queue));
        }
        self.queue.drain(..n).collect()
    }

    fn written(&mut self, batch: &[Message]) {
        self.bytes -= batch.iter().map(size).sum::<usize>();
    }
}

/// The reader's place: the last id read, and after a resync the snapshot's head, up to which keyed messages are in
/// the snapshot (`fetchLock`).
struct Place {
    position: i64,
    keyed_through: i64,
}

struct Inner {
    db: Database,
    doorbell: Arc<Doorbell>,
    feed: Arc<Feed>,
    /// Its number among the feed's readers; none when stepped, which reads on its own.
    reader: Option<u64>,
    mode: Mode,
    poll: Duration,
    nanos: Nanos,
    world: i32,
    instance: i64,
    pending: Mutex<Pending>,
    /// Rung when the writer has written a batch, for a post waiting for room in the backlog.
    room: Condvar,
    writes: Mutex<Writes>,
    arrived: Mutex<VecDeque<Delivery>>,
    scheduled: AtomicBool,
    place: Mutex<Place>,
    /// `position` as the last fetch left it, for the heartbeat's measure of the lag.
    read_through: AtomicI64,
    fenced: AtomicBool,
    closed: AtomicBool,
    /// When the game thread last took what arrived (on the bus's clock), 0 before it first did, and the interval
    /// between.
    last_boundary: AtomicI64,
    boundary_interval: AtomicI64,
    /// When the live reader's last read ended, on the bus's clock.
    last_read: AtomicI64,
    /// When the window before `last_boundary` opened, as the two boundaries before it foretold; 0 if they could not.
    window: AtomicI64,
    read_count: AtomicI64,
    write_outage: Outage,
    read_outage: Outage,
}

type Job = Box<dyn FnOnce() + Send>;

/// A single-thread executor: its jobs run in the order given. A job that panics is a programming bug: what it held
/// is answered as failed (its completers dropped), the world fails fast through `bug`, and the jobs after it still
/// run, its stop's among them.
struct Worker {
    jobs: Mutex<Option<Sender<Job>>>,
    bug: Arc<Mutex<Option<Bug>>>,
}

impl Worker {
    fn start(name: String) -> Worker {
        let (send, receive) = channel::<Job>();
        let bug: Arc<Mutex<Option<Bug>>> = Arc::default();
        let told = bug.clone();
        let thread = name.clone();
        std::thread::Builder::new()
            .name(name)
            .spawn(move || {
                while let Ok(job) = receive.recv() {
                    if let Err(panic) = std::panic::catch_unwind(std::panic::AssertUnwindSafe(job)) {
                        let why = format!("a panic on the {thread}: {}", fastrsc_server::fault::panic_message(&*panic));
                        match lock(&told).clone() {
                            Some(bug) => bug(why),
                            None => eprintln!("ALERT a programming bug off the game thread: {why}"),
                        }
                    }
                }
            })
            .expect("a bus writer's thread");
        Worker { jobs: Mutex::new(Some(send)), bug }
    }

    /// Runs `job` after every job before it; false when the worker is shut down.
    fn execute(&self, job: Job) -> bool {
        lock(&self.jobs).as_ref().is_some_and(|s| s.send(job).is_ok())
    }

    fn shutdown(&self) {
        lock(&self.jobs).take();
    }
}

pub struct PgEndpoint {
    inner: Arc<Inner>,
    joined: Snapshot,
    writer: Worker,
}

impl PgEndpoint {
    fn new(bus: &PgBus, world: i32, instance: i64, joined: Snapshot, reader: Option<u64>) -> PgEndpoint {
        let inner = Arc::new(Inner {
            db: bus.db.clone(),
            doorbell: bus.doorbell.clone(),
            feed: bus.feed.clone(),
            reader,
            mode: bus.mode,
            poll: bus.poll,
            nanos: bus.nanos.clone(),
            world,
            instance,
            pending: Mutex::new(Pending::default()),
            room: Condvar::new(),
            writes: Mutex::new(Writes { unwritten: Vec::new(), unwritten_number: 0, batches: 0 }),
            arrived: Mutex::new(VecDeque::new()),
            scheduled: AtomicBool::new(false),
            place: Mutex::new(Place { position: joined.head, keyed_through: 0 }),
            read_through: AtomicI64::new(joined.head),
            fenced: AtomicBool::new(false),
            closed: AtomicBool::new(false),
            last_boundary: AtomicI64::new(0),
            boundary_interval: AtomicI64::new(0),
            last_read: AtomicI64::new(0),
            window: AtomicI64::new(0),
            read_count: AtomicI64::new(0),
            write_outage: Outage::stderr(&format!("bus writer of world {world}")),
            read_outage: Outage::stderr(&format!("bus reader of world {world}")),
        });
        PgEndpoint { inner, joined, writer: Worker::start(format!("bus writer {world}")) }
    }

    /// Live: the writer woken for what was queued, unless it is already due to run.
    fn schedule(&self) {
        let i = &self.inner;
        if i.mode == Mode::Live && !i.scheduled.swap(true, Ordering::SeqCst) {
            let inner = i.clone();
            self.writer.execute(Box::new(move || {
                inner.scheduled.store(false, Ordering::SeqCst);
                inner.write_live();
            }));
        }
    }

    fn start_reader(&self) {
        let inner = self.inner.clone();
        std::thread::Builder::new()
            .name(format!("bus reader {}", inner.world))
            .spawn(move || inner.read_loop())
            .expect("a bus reader's thread");
    }
}

fn describe(batch: &[Message]) -> String {
    let mut b = format!("a batch of {} (kind to world:", batch.len());
    for m in batch {
        b.push_str(&format!(" {}>{}", m.kind, m.to));
    }
    b.push(')');
    b
}

impl Inner {
    /// Live: writes until everything pending is on the bus, waiting out an outage. A batch the database refuses for
    /// any other reason would be refused again: it is dropped, and the drop logged with what it held.
    fn write_live(&self) {
        let mut backoff = 50u64;
        while !self.closed.load(Ordering::SeqCst) && !self.fenced.load(Ordering::SeqCst) {
            match self.write_once() {
                Ok(false) => return,
                Ok(true) => {
                    self.write_outage.reached();
                    backoff = 50;
                }
                Err(e) => {
                    if !self.write_outage.wait_out(&e) {
                        let mut w = lock(&self.writes);
                        self.write_outage
                            .line(&format!("the database refused {}, dropped: {e}", describe(&w.unwritten)));
                        let dropped = std::mem::take(&mut w.unwritten);
                        drop(w);
                        self.written(&dropped);
                        continue;
                    }
                    std::thread::sleep(Duration::from_millis(backoff));
                    backoff = (backoff * 2).min(2_000);
                }
            }
        }
    }

    /// Writes the failed batch, or else the next of what is pending ([`Pending::take`]), in one transaction; false
    /// when there was nothing. The batch's number goes to the sender's row in the same transaction, under the row lock
    /// the reaper takes: asked again after a commit whose answer was lost, a batch whose number is there landed, and
    /// is not written twice.
    fn write_once(&self) -> Result<bool, StoreError> {
        let (batch, number) = {
            let mut w = lock(&self.writes);
            if w.unwritten.is_empty() {
                w.unwritten = lock(&self.pending).take();
                if !w.unwritten.is_empty() {
                    w.batches += 1;
                    w.unwritten_number = w.batches;
                }
            }
            if w.unwritten.is_empty() {
                return Ok(false);
            }
            (w.unwritten.clone(), w.unwritten_number)
        };
        let (world, instance) = (self.world, self.instance);
        let up = self.db.tx(|c| {
            if c.update(
                "UPDATE worlds SET bus_batch = ? WHERE number = ? AND instance = ? AND up AND bus_batch < ?",
                &[P::Long(number), P::Int(world), P::Long(instance), P::Long(number)],
            )? == 1
            {
                write(c, world, instance, &batch)?;
                return Ok(true);
            }
            // Not written: this instance is down, or the batch landed already.
            let rows = c.query(
                "SELECT up AND instance = ? FROM worlds WHERE number = ?",
                &[P::Long(instance), P::Int(world)],
            )?;
            Ok(match rows.first() {
                Some(r) => get::bool(r, 1)?,
                None => false,
            })
        })?;
        let written = std::mem::take(&mut lock(&self.writes).unwritten);
        if !up {
            self.fenced.store(true, Ordering::SeqCst);
            *lock(&self.pending) = Pending::default();
            self.room.notify_all();
        } else {
            self.written(&written);
        }
        Ok(true)
    }

    /// `batch` is off the backlog: written, or dropped as the database refused it.
    fn written(&self, batch: &[Message]) {
        lock(&self.pending).written(batch);
        self.room.notify_all();
    }

    /// `queue` run on what is pending, live once the backlog has room; nothing once this endpoint can write no more.
    /// Whether it queued anything for the writer.
    fn queue(&self, queue: impl FnOnce(&mut Pending) -> bool) -> bool {
        let stopped = || self.fenced.load(Ordering::SeqCst) || self.closed.load(Ordering::SeqCst);
        if stopped() {
            return false;
        }
        let mut p = lock(&self.pending);
        if self.mode == Mode::Live {
            while p.bytes >= BACKLOG && !stopped() {
                p = self
                    .room
                    .wait_timeout(p, Duration::from_millis(100))
                    .unwrap_or_else(std::sync::PoisonError::into_inner)
                    .0;
            }
        }
        queue(&mut p)
    }

    /// Stepped: reads everything after the position, in batches, resyncing first when what it needs was pruned, as the
    /// first batch's prune mark shows.
    fn fetch(&self, c: &mut Conn) -> Result<(), StoreError> {
        self.read_count.fetch_add(1, Ordering::SeqCst);
        let read = read_statement();
        let mut place = lock(&self.place);
        let mut first = true;
        loop {
            let mut batch = Vec::new();
            let mut pruned_below = 0;
            for row in c.query(&read, &[P::Long(place.position), P::Int(self.world), P::Int(self.world)])? {
                pruned_below = get::long(&row, 1)?;
                batch.extend(message(&row)?);
            }
            if first && place.position + 1 < pruned_below {
                // What was pruned is lost: start over from what is kept, then read on from the oldest message still
                // there, past the keyed ones the snapshot already holds.
                let s = self.db.snapshot(|c| Ok(snapshot(c)?))?;
                place.keyed_through = s.head;
                lock(&self.arrived).push_back(Delivery::Resync(s));
                place.position = pruned_below - 1;
                first = false;
                continue;
            }
            first = false;
            let full = batch.len() >= FETCH;
            let mut arrived = lock(&self.arrived);
            for m in batch {
                place.position = m.id;
                if m.key.is_some() && m.id <= place.keyed_through {
                    continue;
                }
                arrived.push_back(delivery(m)?);
            }
            if !full {
                break;
            }
        }
        self.read_through.store(place.position, Ordering::SeqCst);
        Ok(())
    }

    /// Live: reads once a tick from the process's feed ([`Feed`]), which fetches on the process's bus reader line, woken
    /// by the process's doorbell ([`Doorbell`]): shortly before the boundary it expects from the game thread's last two,
    /// once a doorbell rang or the poll ran out since its last read; before the game thread's first boundaries, on each
    /// ring or poll. A ring during a read counts for the next. A read has nothing to give up, so it is tried again
    /// whatever failed: an outage is logged as it starts and ends, and any other failure each time it recurs.
    fn read_loop(&self) {
        let line = self.db.line("bus reader", None);
        self.doorbell.enter();
        let mut backoff = 50u64;
        let poll_nanos = self.poll.as_nanos() as i64;
        while !self.closed.load(Ordering::SeqCst) {
            let ran = (|| -> Result<(), StoreError> {
                while !self.closed.load(Ordering::SeqCst) {
                    let mut seen = self.doorbell.rings();
                    self.read_count.fetch_add(1, Ordering::SeqCst);
                    self.feed.read(self, &line, Need::Rang(seen))?;
                    backoff = 50;
                    self.read_outage.reached();
                    let read_at = (self.nanos)();
                    self.last_read.store(read_at, Ordering::SeqCst);
                    let mut rang = false;
                    while !self.closed.load(Ordering::SeqCst) {
                        let now = (self.nanos)();
                        let due = self.next_read(read_at);
                        let polled = read_at + poll_nanos;
                        if now >= due && (rang || now >= polled) {
                            break;
                        }
                        let wait = (if now >= due { polled } else { due }) - now;
                        let rings = self.doorbell.wait(seen, Duration::from_millis((wait / 1_000_000).max(1) as u64));
                        rang |= rings != seen;
                        seen = rings;
                    }
                }
                Ok(())
            })();
            let Err(e) = ran else { continue };
            if self.closed.load(Ordering::SeqCst) {
                break;
            }
            if !self.read_outage.wait_out(&e) {
                self.read_outage.line(&format!("could not read the bus, reading again: {e}"));
            }
            std::thread::sleep(Duration::from_millis(backoff));
            backoff = (backoff * 2).min(2_000);
        }
        self.doorbell.leave();
    }

    /// The soonest to read again after a read at `read_at`: shortly before the first boundary expected after it; at
    /// once while the boundaries are not yet known, or when the reader slept through the window before the last
    /// boundary, for the next one.
    fn next_read(&self, read_at: i64) -> i64 {
        let at = self.last_boundary.load(Ordering::SeqCst);
        let interval = self.boundary_interval.load(Ordering::SeqCst);
        if at == 0 || interval == 0 {
            return read_at;
        }
        // Each boundary moves the boundary expected next, so a reader woken after one would otherwise aim at the
        // next window, and the next, and never read.
        let opened = self.window.load(Ordering::SeqCst);
        if opened != 0 && opened <= at && read_at < opened {
            return opened;
        }
        let mut boundary = at + interval;
        while boundary - LEAD_NANOS <= read_at {
            boundary += interval;
        }
        boundary - LEAD_NANOS
    }
}

impl Endpoint for PgEndpoint {
    fn world(&self) -> i32 {
        self.inner.world
    }

    fn instance(&self) -> i64 {
        self.inner.instance
    }

    fn mode(&self) -> Mode {
        self.inner.mode
    }

    fn joined(&self) -> &Snapshot {
        &self.joined
    }

    fn post(&self, m: Message) {
        if self.inner.queue(|p| {
            p.post(m);
            true
        }) {
            self.schedule();
        }
    }

    fn hold(&self, m: Message) {
        if self.inner.mode == Mode::Stepped {
            return self.post(m);
        }
        self.inner.queue(|p| {
            p.hold(m);
            false
        });
    }

    fn post_ahead_of_held(&self, m: Message) {
        if self.inner.queue(|p| {
            p.ahead_of_held(m);
            true
        }) {
            self.schedule();
        }
    }

    fn release(&self) {
        if self.inner.queue(Pending::release) {
            self.schedule();
        }
    }

    fn backlog(&self) -> usize {
        lock(&self.inner.pending).bytes
    }

    fn post_within(&self, c: &mut Conn, m: &Message) -> Result<bool, SqlError> {
        write(c, self.inner.world, self.inner.instance, std::slice::from_ref(m))?;
        Ok(true)
    }

    fn log(&self, log: Log) {
        self.inner.write_outage.log(log.clone());
        self.inner.read_outage.log(log);
    }

    fn fails_fast_by(&self, bug: Bug) {
        *lock(&self.writer.bug) = Some(bug);
    }

    fn arrived(&self) -> Vec<Delivery> {
        let i = &self.inner;
        let now = (i.nanos)();
        let last = i.last_boundary.load(Ordering::SeqCst);
        let interval = i.boundary_interval.load(Ordering::SeqCst);
        // Written before the boundary: a reader that sees the boundary sees its window.
        i.window.store(if last != 0 && interval != 0 { last + interval - LEAD_NANOS } else { 0 }, Ordering::SeqCst);
        if last != 0 {
            // A tick's length, kept within bounds against a stall or boundaries run back to back.
            i.boundary_interval.store((now - last).clamp(50_000_000, 2_000_000_000), Ordering::SeqCst);
        }
        i.last_boundary.store(now, Ordering::SeqCst);
        // Taken whole, so a backlog's capacity goes with it.
        std::mem::take(&mut *lock(&i.arrived)).into()
    }

    fn flush(&self) -> Completion<()> {
        lock(&self.inner.pending).release();
        let (done, out) = Completion::pair();
        let inner = self.inner.clone();
        let job: Job = Box::new(move || {
            if inner.mode == Mode::Live {
                inner.write_live();
                done.complete(Ok(()));
                return;
            }
            loop {
                if inner.fenced.load(Ordering::SeqCst) {
                    break;
                }
                match inner.write_once() {
                    Ok(true) => {}
                    Ok(false) => break,
                    Err(e) => {
                        done.complete(Err(e));
                        return;
                    }
                }
            }
            done.complete(Ok(()));
        });
        if !self.writer.execute(job) {
            return Completion::failed(StoreError::Rejected("the bus writer is shut down".to_string()));
        }
        out
    }

    fn catch_up(&self) -> Completion<()> {
        let (done, out) = Completion::pair();
        let inner = self.inner.clone();
        std::thread::Builder::new()
            .name(format!("bus catch-up {}", inner.world))
            .spawn(move || {
                if inner.reader.is_some() {
                    inner.read_count.fetch_add(1, Ordering::SeqCst);
                    let line = inner.db.line("bus reader", None);
                    done.complete(inner.feed.read(&inner, &line, Need::Now));
                    return;
                }
                let read = (|| -> Result<(), StoreError> {
                    let mut c = inner.db.connection()?;
                    c.set_auto_commit(true)?;
                    let fetched = inner.fetch(&mut c);
                    c.set_auto_commit(false)?;
                    fetched
                })();
                done.complete(read);
            })
            .expect("a bus catch-up's thread");
        out
    }

    fn fenced(&self) -> bool {
        self.inner.fenced.load(Ordering::SeqCst)
    }

    fn read_through(&self) -> i64 {
        self.inner.read_through.load(Ordering::SeqCst)
    }

    fn reads(&self) -> i64 {
        self.inner.read_count.load(Ordering::SeqCst)
    }

    fn last_read(&self) -> i64 {
        self.inner.last_read.load(Ordering::SeqCst)
    }

    fn close(&self) {
        self.inner.closed.store(true, Ordering::SeqCst);
        self.inner.room.notify_all();
        self.writer.shutdown();
        if let Some(reader) = self.inner.reader {
            self.inner.feed.leave(reader);
        }
    }
}

impl Drop for PgEndpoint {
    fn drop(&mut self) {
        if let Some(reader) = self.inner.reader {
            self.inner.feed.leave(reader);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_writer_job_that_panics_fails_the_world_fast_and_the_writer_goes_on() {
        let worker = Worker::start("bus writer 9".to_string());
        let (bugs, found) = channel::<String>();
        let bugs = Mutex::new(bugs);
        *lock(&worker.bug) = Some(Arc::new(move |why| lock(&bugs).send(why).expect("the test waits")));
        let (done, flushed) = Completion::<()>::pair();
        assert!(worker.execute(Box::new(move || {
            let _done = done;
            panic!("a programming bug in a write");
        })));
        assert!(flushed.join().is_err(), "what the job held answered failed");
        assert_eq!(
            Ok("a panic on the bus writer 9: a programming bug in a write".to_string()),
            found.recv_timeout(Duration::from_secs(30))
        );
        let (done, flushed) = Completion::<()>::pair();
        assert!(worker.execute(Box::new(move || done.complete(Ok(())))), "the writer takes jobs after it");
        assert!(flushed.join().is_ok());
        worker.shutdown();
    }
}
