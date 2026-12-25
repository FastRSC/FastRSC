//! `TopicHub`: streams keyed records to stream subscribers. A viewer subscribes to a topic and its arguments, gets
//! every record once, then only the records that changed (`equals`) and the keys that went away. A polled topic is
//! read again at its own cadence while anyone subscribes, and on [`TopicHub::touch`] and [`TopicHub::touch_all`]; a
//! live topic is read once and then fed by its store as records change. Subscribers to one topic, arguments and auth
//! level share a read.
//!
//! Frames are `{"e":"t","d":{"id":n, ...}}` carrying `f` (every record), or `u` (changed records), `r` (gone keys) and
//! `o` (every key, when the order is not the old one with new keys appended), records as `[key, value]` pairs; or
//! `err` and `msg` for a failed read, which leaves the records a viewer has in place. A topic of more than
//! [`ORDER_CAP`] records keeps arrival order.
//!
//! Viewers are mostly anonymous and untrusted: a topic takes only the arguments it declares, at most [`MAX_READS`]
//! reads run at once (logged-in viewers' first, then the longest unread, and one slot kept for logged-in viewers), and
//! anonymous subscriptions are capped per connection, per address and in all, and paced.

use std::collections::{HashMap, HashSet};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::atomic::{AtomicBool, AtomicI32, AtomicI64, Ordering};
use std::sync::{Arc, LazyLock, Mutex, Weak};
use std::time::Duration;

use fastrsc_java::ConcurrentHashMap;
use fastrsc_java::hash::{JavaHash, record_hash, string_hash};
use fastrsc_java::map::LinkedHashMap;
use fastrsc_map::json::quote;

use crate::log::{self, Level, Logger};
use crate::obj::Obj;
use crate::sched::Scheduler;
use crate::stream::session::Message;
use crate::stream::stream_client::StreamClient;
use crate::stream::topic_query::{TopicException, TopicQuery};

static LOG: LazyLock<Logger> = LazyLock::new(|| log::logger("openrsc.livemap.stream.TopicHub"));

const TICK_MS: u64 = 100;
const RETOUCH_MS: i64 = 1_000;
const RETRY_MS: i64 = 5_000;
const MIN_REFRESH_GAP_MS: i64 = 1_000;
const MAX_ARG_CHARS: usize = 256;
pub const ORDER_CAP: usize = 2000;
pub const MAX_READS: i32 = 4;
const MAX_ANONYMOUS_READS: i32 = MAX_READS - 1;
const MAX_SUBSCRIPTIONS: usize = 32;
const MAX_PEER_SUBSCRIPTIONS: usize = 64;
const MAX_ANONYMOUS_STATES: usize = 1024;
const MAX_FRAME_CHARS: usize = 16 << 20;

/// How often a polled topic whose source reports its changes ([`TopicHub::touch`]) is read anyway.
pub const BACKSTOP_MS: i64 = 60_000;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Access {
    Anyone,
    Authed,
}

/// Why a read gave no records: a [`TopicException`], an exception (`RuntimeException`, logged), or an `Error`
/// (not caught, so not logged). A source that panics counts as a `RuntimeException`.
#[derive(Clone, Debug)]
pub enum ReadError {
    Topic(TopicException),
    Runtime(String),
    Error(String),
}

impl From<TopicException> for ReadError {
    fn from(e: TopicException) -> ReadError {
        ReadError::Topic(e)
    }
}

/// A topic's records, in display order.
pub type Records = Vec<(String, Obj)>;

/// Every record of the topic for one subscription, in display order; called only while someone subscribes.
pub type Source = Arc<dyn Fn(&TopicQuery) -> Result<Records, ReadError> + Send + Sync>;

/// Whether the record a live topic's store changed under `key` belongs to a subscription.
pub type Scope = Arc<dyn Fn(&TopicQuery, &str) -> bool + Send + Sync>;

/// A live topic's write side: cheap to call on its store's write path, and a no-op while nobody subscribes.
pub struct Feed {
    hub: Weak<TopicHub>,
    topic: String,
}

impl Feed {
    pub fn put(&self, key: &str, record: Obj) {
        if let Some(hub) = self.hub.upgrade() {
            hub.publish(&self.topic, key, Pending::Put(record));
        }
    }

    pub fn remove(&self, key: &str) {
        if let Some(hub) = self.hub.upgrade() {
            hub.publish(&self.topic, key, Pending::Gone);
        }
    }
}

struct Def {
    name: String,
    access: Access,
    refresh_ms: i64,
    params: HashSet<String>,
    source: Source,
    scope: Option<Scope>,
}

/// `record Key(String topic, TopicQuery query)`.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Key {
    topic: String,
    query: TopicQuery,
}

impl JavaHash for Key {
    fn java_hash(&self) -> i32 {
        record_hash([string_hash(&self.topic), self.query.java_hash()])
    }
}

#[derive(Clone)]
struct Sub {
    client: Arc<StreamClient>,
    id: i32,
}

/// A record a live topic's feed changed, or `GONE`.
#[derive(Clone, Debug)]
enum Pending {
    Put(Obj),
    Gone,
}

struct State {
    def: Arc<Def>,
    key: Key,
    touched: AtomicBool,
    inner: Mutex<Inner>,
}

/// What `synchronized (s)` guards.
struct Inner {
    subs: Vec<Sub>,
    pending: LinkedHashMap<String, Pending>,
    sent: Option<LinkedHashMap<String, Obj>>,
    full: Option<String>,
    err: Option<String>,
    due_at_ms: i64,
    read_at_ms: i64,
    reading: bool,
    again: bool,
    resync: bool,
    dead: bool,
}

/// One client's subscriptions by id.
struct Mine {
    client: Arc<StreamClient>,
    by_id: HashMap<i32, Arc<State>>,
}

pub struct TopicHub {
    me: Weak<TopicHub>,
    defs: Mutex<HashMap<String, Arc<Def>>>,
    states: Mutex<ConcurrentHashMap<Key, Arc<State>>>,
    by_client: Mutex<HashMap<u64, Mine>>,
    ticker: Scheduler,
    read_slots: AtomicI32,
    anonymous_reading: AtomicI32,
    retouch_queued: AtomicBool,
    touched_at_ms: AtomicI64,
}

pub fn now_ms() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis() as i64)
}

impl TopicHub {
    pub fn new() -> Arc<TopicHub> {
        Arc::new_cyclic(|me| TopicHub {
            me: me.clone(),
            defs: Mutex::new(HashMap::new()),
            states: Mutex::new(ConcurrentHashMap::new()),
            by_client: Mutex::new(HashMap::new()),
            ticker: Scheduler::new("web-topics"),
            read_slots: AtomicI32::new(MAX_READS),
            anonymous_reading: AtomicI32::new(0),
            retouch_queued: AtomicBool::new(false),
            touched_at_ms: AtomicI64::new(0),
        })
    }

    /// Defines a topic of no arguments, read again every `refresh_ms` while anyone subscribes.
    pub fn polled(
        &self,
        name: &str,
        access: Access,
        refresh_ms: i64,
        source: impl Fn(&TopicQuery) -> Result<Records, ReadError> + Send + Sync + 'static,
    ) {
        self.polled_with(name, access, refresh_ms, &[], source);
    }

    /// Defines a topic read again every `refresh_ms` while anyone subscribes; it takes only `params`.
    pub fn polled_with(
        &self,
        name: &str,
        access: Access,
        refresh_ms: i64,
        params: &[&str],
        source: impl Fn(&TopicQuery) -> Result<Records, ReadError> + Send + Sync + 'static,
    ) {
        self.define(Def {
            name: name.to_string(),
            access,
            refresh_ms,
            params: params.iter().map(|p| p.to_string()).collect(),
            source: Arc::new(source),
            scope: None,
        });
    }

    /// Defines a topic read once per subscription and kept current through the returned feed from then on.
    pub fn live(
        &self,
        name: &str,
        access: Access,
        params: &[&str],
        snapshot: impl Fn(&TopicQuery) -> Result<Records, ReadError> + Send + Sync + 'static,
        scope: impl Fn(&TopicQuery, &str) -> bool + Send + Sync + 'static,
    ) -> Feed {
        self.define(Def {
            name: name.to_string(),
            access,
            refresh_ms: 0,
            params: params.iter().map(|p| p.to_string()).collect(),
            source: Arc::new(snapshot),
            scope: Some(Arc::new(scope)),
        });
        Feed { hub: self.me.clone(), topic: name.to_string() }
    }

    /// Panics as Java throws `IllegalStateException` for a topic defined twice.
    fn define(&self, def: Def) {
        let mut defs = self.defs.lock().unwrap();
        assert!(!defs.contains_key(&def.name), "topic {} is defined twice", def.name);
        defs.insert(def.name.clone(), Arc::new(def));
    }

    /// Starts reading and delivering; once.
    pub fn start(&self) {
        let me = self.me.clone();
        self.ticker.with_fixed_delay(Duration::from_millis(TICK_MS), Duration::from_millis(TICK_MS), move || {
            if let Some(hub) = me.upgrade() {
                hub.tick();
            }
        });
    }

    /// No tick runs after. A read under way runs to its end and delivers, as Java's, whose interrupt a source may
    /// ignore.
    pub fn stop(&self) {
        self.ticker.shutdown_now();
    }

    /// Subscribes `client` to `topic` under its own `id`, replacing what that id was subscribed to. A refusal (no such
    /// topic, an argument the topic does not take, a cap) is sent to the client as an `err` frame. `args` in the order
    /// Java's `HashMap` of them iterates, which decides the refusal named first.
    pub fn subscribe(
        &self,
        client: &Arc<StreamClient>,
        id: i32,
        topic: &str,
        args: &fastrsc_java::map::HashMap<String, String>,
    ) {
        self.unsubscribe(client, id);
        if let Some(refused) = self.refusal(client, topic, args) {
            client.offer(frame(id, &refused));
            return;
        }
        let def = Arc::clone(&self.defs.lock().unwrap()[topic]);
        let key = Key {
            topic: topic.to_string(),
            query: TopicQuery::new(args.iter().map(|(k, v)| (k.clone(), v.clone())), client.authed()),
        };
        if !client.authed()
            && !self.states.lock().unwrap().contains_key(&key)
            && self.anonymous_states() >= MAX_ANONYMOUS_STATES
        {
            client.offer(frame(id, &error(429, Some("too many viewers"))));
            return;
        }
        let sub = Sub { client: Arc::clone(client), id };
        let joined = loop {
            let s = {
                let mut states = self.states.lock().unwrap();
                Arc::clone(states.compute_if_absent(key.clone(), |k| {
                    Arc::new(State {
                        def: Arc::clone(&def),
                        key: k.clone(),
                        touched: AtomicBool::new(false),
                        inner: Mutex::new(Inner {
                            subs: Vec::new(),
                            pending: LinkedHashMap::new(),
                            sent: None,
                            full: None,
                            err: None,
                            due_at_ms: 0,
                            read_at_ms: now_ms(),
                            reading: false,
                            again: false,
                            resync: false,
                            dead: false,
                        }),
                    })
                }))
            };
            let mut inner = s.inner.lock().unwrap();
            if inner.dead {
                continue;
            }
            inner.subs.push(sub.clone());
            self.by_client
                .lock()
                .unwrap()
                .entry(client.serial())
                .or_insert_with(|| Mine { client: Arc::clone(client), by_id: HashMap::new() })
                .by_id
                .insert(id, Arc::clone(&s));
            offer_full(&mut inner, &sub);
            if let Some(err) = &inner.err {
                client.offer(frame(id, err));
            }
            drop(inner);
            break s;
        };
        if !client.is_open() {
            // The socket closed meanwhile, and its forget may already have walked past this subscription.
            self.drop_sub(&joined, client, id);
            self.forget(client);
        }
    }

    fn refusal(
        &self,
        client: &StreamClient,
        topic: &str,
        args: &fastrsc_java::map::HashMap<String, String>,
    ) -> Option<String> {
        let def = self.defs.lock().unwrap().get(topic).cloned();
        let Some(def) = def else { return Some(error(404, Some(&format!("no topic {topic}")))) };
        if def.access == Access::Authed && !client.authed() {
            return Some(error(401, Some("authentication required")));
        }
        for (k, v) in args.iter() {
            if !def.params.contains(k) {
                return Some(error(400, Some(&format!("{topic} takes no argument {k}"))));
            }
            if fastrsc_java::string::length(v) > MAX_ARG_CHARS {
                return Some(error(400, Some(&format!("{k} is too long"))));
            }
        }
        if !client.is_open() {
            return Some(error(410, None));
        }
        let held = self.by_client.lock().unwrap().get(&client.serial()).map(|m| m.by_id.len());
        if held.is_some_and(|n| n >= MAX_SUBSCRIPTIONS) {
            return Some(error(429, Some("too many subscriptions")));
        }
        if !client.authed() && self.peer_subscriptions(client.peer()) >= MAX_PEER_SUBSCRIPTIONS {
            return Some(error(429, Some("too many subscriptions")));
        }
        if !client.authed() && !client.take_subscribe_token() {
            return Some(error(429, Some("subscribing too fast")));
        }
        None
    }

    fn peer_subscriptions(&self, peer: &str) -> usize {
        let by_client = self.by_client.lock().unwrap();
        by_client.values().filter(|m| !m.client.authed() && m.client.peer() == peer).map(|m| m.by_id.len()).sum()
    }

    fn anonymous_states(&self) -> usize {
        self.states.lock().unwrap().keys().filter(|k| !k.query.authed).count()
    }

    pub fn unsubscribe(&self, client: &StreamClient, id: i32) {
        let s = self.by_client.lock().unwrap().get_mut(&client.serial()).and_then(|m| m.by_id.remove(&id));
        if let Some(s) = s {
            self.drop_sub(&s, client, id);
        }
    }

    /// Reads the subscription's topic again now, unless it was read in the last second; for a live topic, a fresh
    /// snapshot replaces what its feed built.
    pub fn refresh(&self, client: &StreamClient, id: i32) {
        let s = self.by_client.lock().unwrap().get(&client.serial()).and_then(|m| m.by_id.get(&id).cloned());
        let Some(s) = s else { return };
        let mut inner = s.inner.lock().unwrap();
        if now_ms() - inner.read_at_ms >= MIN_REFRESH_GAP_MS {
            due(&mut inner);
        }
    }

    pub fn forget(&self, client: &StreamClient) {
        let mine = self.by_client.lock().unwrap().remove(&client.serial());
        if let Some(mine) = mine {
            for (id, s) in mine.by_id {
                self.drop_sub(&s, client, id);
            }
        }
    }

    fn states(&self) -> Vec<Arc<State>> {
        self.states.lock().unwrap().values().cloned().collect()
    }

    /// Reads the subscriptions to `topic` that `which` picks again on the next tick of this hub, or right after a read
    /// under way. Takes no lock of a subscription's, so it may be called from a hot path.
    pub fn touch(&self, topic: &str, which: impl Fn(&TopicQuery) -> bool) {
        for s in self.states() {
            if s.key.topic == topic && which(&s.key.query) {
                s.touched.store(true, Ordering::SeqCst);
            }
        }
    }

    /// Reads every polled topic again now and once more shortly after, for writes a store applies later.
    pub fn touch_all(&self) {
        self.touched_at_ms.store(now_ms(), Ordering::SeqCst);
        self.touch_now();
        if self.retouch_queued.compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst).is_ok() {
            self.schedule_retouch(RETOUCH_MS);
        }
    }

    fn schedule_retouch(&self, ms: i64) {
        let me = self.me.clone();
        self.ticker.schedule(Duration::from_millis(ms as u64), move || {
            if let Some(hub) = me.upgrade() {
                hub.retouch();
            }
        });
    }

    fn retouch(&self) {
        let wait = self.touched_at_ms.load(Ordering::SeqCst) + RETOUCH_MS - now_ms();
        if wait > 0 {
            self.schedule_retouch(wait);
            return;
        }
        self.retouch_queued.store(false, Ordering::SeqCst);
        self.touch_now();
    }

    fn touch_now(&self) {
        for s in self.states() {
            if s.def.refresh_ms > 0 {
                due(&mut s.inner.lock().unwrap());
            }
        }
    }

    fn drop_sub(&self, s: &Arc<State>, client: &StreamClient, id: i32) {
        let mut inner = s.inner.lock().unwrap();
        inner.subs.retain(|sub| !(sub.client.serial() == client.serial() && sub.id == id));
        if inner.subs.is_empty() {
            inner.dead = true;
            let mut states = self.states.lock().unwrap();
            if states.get(&s.key).is_some_and(|now| Arc::ptr_eq(now, s)) {
                states.remove(&s.key);
            }
        }
    }

    fn publish(&self, topic: &str, key: &str, record: Pending) {
        for s in self.states() {
            let Some(scope) = &s.def.scope else { continue };
            if s.key.topic != topic || !scope(&s.key.query, key) {
                continue;
            }
            let mut inner = s.inner.lock().unwrap();
            if !inner.dead {
                inner.pending.put(key.to_string(), record.clone());
            }
        }
    }

    fn tick(&self) {
        let ran = catch_unwind(AssertUnwindSafe(|| {
            let due = self.due_states();
            self.start_reads(due);
        }));
        if ran.is_err() {
            LOG(Level::Warn, "topics: tick failed", Some("a panic"));
        }
    }

    fn due_states(&self) -> Vec<Arc<State>> {
        let now = now_ms();
        let mut due = Vec::new();
        for s in self.states() {
            let mut inner = s.inner.lock().unwrap();
            if inner.dead || inner.reading {
                continue;
            }
            if s.touched.swap(false, Ordering::SeqCst) {
                inner.due_at_ms = 0;
            }
            if inner.sent.is_some() && !inner.pending.is_empty() {
                flush_pending(&mut inner);
            }
            if (inner.sent.is_none() || inner.resync || s.def.refresh_ms > 0) && now >= inner.due_at_ms {
                drop(inner);
                due.push(s);
            }
        }
        due
    }

    fn start_reads(&self, mut due: Vec<Arc<State>>) {
        let now = now_ms();
        // A state's read_at_ms changes only below, on this thread, so the sort keys hold still.
        let keys: HashMap<usize, (bool, i64)> = due
            .iter()
            .map(|s| (Arc::as_ptr(s) as usize, (!s.key.query.authed, s.inner.lock().unwrap().read_at_ms)))
            .collect();
        due.sort_by_key(|s| keys[&(Arc::as_ptr(s) as usize)]);
        for s in due {
            let anonymous = !s.key.query.authed;
            if anonymous && self.anonymous_reading.load(Ordering::SeqCst) >= MAX_ANONYMOUS_READS {
                return;
            }
            if !self.try_acquire_slot() {
                return;
            }
            let start = {
                let mut inner = s.inner.lock().unwrap();
                let start = !inner.dead && !inner.reading;
                if start {
                    inner.reading = true;
                    inner.resync = false;
                    inner.read_at_ms = now;
                }
                start
            };
            if start {
                if anonymous {
                    self.anonymous_reading.fetch_add(1, Ordering::SeqCst);
                }
                let me = self.me.clone();
                std::thread::spawn(move || {
                    if let Some(hub) = me.upgrade() {
                        hub.read(&s);
                    }
                });
            } else {
                self.read_slots.fetch_add(1, Ordering::SeqCst);
            }
        }
    }

    /// `Semaphore.tryAcquire`.
    fn try_acquire_slot(&self) -> bool {
        self.read_slots.fetch_update(Ordering::SeqCst, Ordering::SeqCst, |n| (n > 0).then(|| n - 1)).is_ok()
    }

    fn read(&self, s: &Arc<State>) {
        let mut next = None;
        let mut failure = error(500, Some("internal error"));
        let got = catch_unwind(AssertUnwindSafe(|| (s.def.source)(&s.key.query)))
            .unwrap_or_else(|_| Err(ReadError::Runtime("a panic".into())));
        match got {
            Ok(records) => next = Some(records),
            Err(ReadError::Topic(e)) => failure = error(e.status, e.reason.as_deref()),
            Err(ReadError::Runtime(e)) => {
                LOG(Level::Warn, &format!("topic {} {}: read failed", s.key.topic, args_string(&s.key.query)), Some(&e))
            }
            Err(ReadError::Error(_)) => {}
        }
        self.read_slots.fetch_add(1, Ordering::SeqCst);
        if !s.key.query.authed {
            self.anonymous_reading.fetch_add(-1, Ordering::SeqCst);
        }
        self.settle(s, next, &failure);
    }

    /// Delivers a read, or its failure when `next` is none, and schedules the next one.
    fn settle(&self, s: &Arc<State>, next: Option<Records>, failure: &str) {
        let mut inner = s.inner.lock().unwrap();
        if !inner.dead {
            match next {
                Some(next) => deliver(&mut inner, next),
                None => fail(&mut inner, failure),
            }
        }
        inner.reading = false;
        let refresh = s.def.refresh_ms;
        let wait = if refresh <= 0 {
            RETRY_MS
        } else if inner.err.is_none() {
            refresh
        } else {
            refresh.min(RETRY_MS)
        };
        inner.due_at_ms = if inner.again { 0 } else { now_ms() + wait };
        inner.resync = inner.again;
        inner.again = false;
    }
}

/// `TopicQuery.args()` as Java's `Map.toString` writes it (an immutable map, its order the JVM's own).
fn args_string(q: &TopicQuery) -> String {
    format!("{{{}}}", q.args.iter().map(|(k, v)| format!("{k}={v}")).collect::<Vec<_>>().join(", "))
}

fn due(inner: &mut Inner) {
    if inner.reading {
        inner.again = true;
    } else {
        inner.due_at_ms = 0;
        inner.resync = true;
    }
}

/// Sends what changed from `sent` to the merged read and makes that the new `sent`. A frame is serialized before
/// anything is committed, so a failure leaves viewers and `sent` agreeing.
fn deliver(inner: &mut Inner, read: Records) {
    let mut next: LinkedHashMap<String, Obj> = LinkedHashMap::new();
    for (k, v) in read {
        next.put(k, v);
    }
    for (k, v) in inner.pending.iter() {
        match v {
            Pending::Gone => {
                next.remove(k);
            }
            Pending::Put(v) => {
                next.put(k.clone(), v.clone());
            }
        }
    }
    let Some(was) = inner.sent.as_ref() else {
        let f = full(&next);
        if too_large(inner, &f) {
            return;
        }
        inner.pending.clear();
        inner.sent = Some(next);
        inner.full = Some(f.clone());
        inner.err = None;
        for sub in &inner.subs {
            sub.client.offer(frame(sub.id, &f));
        }
        return;
    };
    let mut up: Vec<(String, Obj)> = Vec::new();
    let mut appended: LinkedHashMap<String, Obj> = LinkedHashMap::new();
    for (k, _) in was.iter() {
        if let Some(v) = next.peek(k) {
            appended.put(k.clone(), v.clone());
        }
    }
    for (k, v) in next.iter() {
        if was.peek(k) != Some(v) {
            up.push((k.clone(), v.clone()));
        }
        if !appended.contains_key(k) {
            appended.put(k.clone(), v.clone());
        }
    }
    let gone: Vec<String> = was.keys().filter(|k| !next.contains_key(k)).cloned().collect();
    let mut order = None;
    if next.len() <= ORDER_CAP && grouped(appended.keys()) != grouped(next.keys()) {
        order = Some(next.keys().cloned().collect::<Vec<_>>());
    }
    let payload = delta(&up, &gone, order.as_deref(), inner.err.is_some());
    if let Some(p) = &payload
        && too_large(inner, p)
    {
        return;
    }
    inner.pending.clear();
    inner.sent = Some(if order.is_some() { next } else { appended });
    if let Some(payload) = payload {
        inner.full = None;
        inner.err = None;
        offer_all(inner, &payload);
    }
}

/// The keys in order within each group of keys sharing what precedes their first `/`: one list or map of a
/// [`crate::stream::parts::Parts`] layout, whose order is all a viewer assembles by.
fn grouped<'a>(keys: impl Iterator<Item = &'a String>) -> HashMap<&'a str, Vec<&'a str>> {
    let mut out: HashMap<&str, Vec<&str>> = HashMap::new();
    for k in keys {
        let group = k.find('/').map_or("", |slash| &k[..slash]);
        out.entry(group).or_default().push(k);
    }
    out
}

fn flush_pending(inner: &mut Inner) {
    let sent = inner.sent.as_ref().expect("records sent");
    let mut changed: Vec<(String, Pending)> = Vec::new();
    let mut up: Vec<(String, Obj)> = Vec::new();
    let mut gone: Vec<String> = Vec::new();
    for (k, v) in inner.pending.iter() {
        match v {
            Pending::Gone => {
                if sent.contains_key(k) {
                    changed.push((k.clone(), v.clone()));
                    gone.push(k.clone());
                }
            }
            Pending::Put(o) => {
                if sent.peek(k) != Some(o) {
                    changed.push((k.clone(), v.clone()));
                    up.push((k.clone(), o.clone()));
                }
            }
        }
    }
    let payload = delta(&up, &gone, None, false);
    if let Some(p) = &payload
        && too_large(inner, p)
    {
        return;
    }
    inner.pending.clear();
    let Some(payload) = payload else { return };
    let sent = inner.sent.as_mut().expect("records sent");
    for (k, v) in changed {
        match v {
            Pending::Gone => {
                sent.remove(&k);
            }
            Pending::Put(o) => {
                sent.put(k, o);
            }
        }
    }
    inner.full = None;
    offer_all(inner, &payload);
}

/// Forgets what viewers were sent, so the next read sends every record again.
fn resync(inner: &mut Inner) {
    inner.sent = None;
    inner.full = None;
    inner.pending.clear();
}

/// True when `payload` is too big for one frame: the topic's viewers are told so, and keep what they have.
fn too_large(inner: &mut Inner, payload: &str) -> bool {
    if fastrsc_java::string::length(payload) <= MAX_FRAME_CHARS {
        return false;
    }
    resync(inner);
    fail(inner, &error(413, Some("too large to send")));
    true
}

fn delta(up: &[(String, Obj)], gone: &[String], order: Option<&[String]>, recovered: bool) -> Option<String> {
    if up.is_empty() && gone.is_empty() && order.is_none() && !recovered {
        return None;
    }
    let mut out = String::from("\"u\":");
    pairs(up.iter().map(|(k, v)| (k, v)), &mut out);
    if !gone.is_empty() {
        out.push_str(",\"r\":");
        strings(gone, &mut out);
    }
    if let Some(order) = order {
        out.push_str(",\"o\":");
        strings(order, &mut out);
    }
    Some(out)
}

fn pairs<'a>(records: impl Iterator<Item = (&'a String, &'a Obj)>, out: &mut String) {
    out.push('[');
    for (i, (k, v)) in records.enumerate() {
        if i > 0 {
            out.push(',');
        }
        out.push('[');
        out.push_str(&quote(k));
        out.push(',');
        v.write(out);
        out.push(']');
    }
    out.push(']');
}

fn strings(keys: &[String], out: &mut String) {
    out.push('[');
    for (i, k) in keys.iter().enumerate() {
        if i > 0 {
            out.push(',');
        }
        out.push_str(&quote(k));
    }
    out.push(']');
}

fn offer_all(inner: &Inner, payload: &str) {
    for sub in &inner.subs {
        sub.client.offer(frame(sub.id, payload));
    }
}

fn offer_full(inner: &mut Inner, sub: &Sub) {
    let Some(sent) = inner.sent.as_ref() else { return };
    if inner.full.is_none() {
        inner.full = Some(full(sent));
    }
    let f = inner.full.as_deref().expect("the full frame");
    let payload = if fastrsc_java::string::length(f) <= MAX_FRAME_CHARS {
        f.to_string()
    } else {
        error(413, Some("too large to send"))
    };
    sub.client.offer(frame(sub.id, &payload));
}

fn fail(inner: &mut Inner, failure: &str) {
    if inner.err.as_deref() == Some(failure) {
        return;
    }
    inner.err = Some(failure.to_string());
    for sub in &inner.subs {
        sub.client.offer(frame(sub.id, failure));
    }
}

fn full(records: &LinkedHashMap<String, Obj>) -> String {
    let mut out = String::from("\"f\":");
    pairs(records.iter(), &mut out);
    out
}

fn error(status: i32, reason: Option<&str>) -> String {
    format!("\"err\":{status},\"msg\":{}", reason.map_or("null".to_string(), quote))
}

fn frame(id: i32, payload: &str) -> Message {
    Message::text(format!("{{\"e\":\"t\",\"d\":{{\"id\":{id},{payload}}}}}"))
}
