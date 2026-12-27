//! `fastrsc.server.net.EngineLinks`: a process's worlds of one realm as the hosted engine's links reach them
//! (docs/hosted-engine.md §2): the worlds attached, the links open, and the listener that takes them, if one listens.
//! It holds the bots each world wants run (§11, [`EngineLinks::want`]), which every link serving the world is told as
//! they change and whole when it comes, and hands on what became of them ([`EngineLinks::statuses`]).
//! A deliberate deviation (design §2, D-hosted-engine).

use super::bot_notes;
use super::bot_watch::{self, BotWatch};
use super::engine_frames as ef;
use super::engine_link::{EngineLink, Peer};
use super::engine_world::{EngineWorld, Hooks};
use super::hosted_memory_asks::HostedMemoryAsks;
use super::hosted_users::HostedUsers;
use fastrsc_engine_link::waits::{Slots, Waiter};
use fastrsc_net::event::Sink;
use std::collections::{BTreeMap, HashMap, HashSet, VecDeque};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError, RwLock};

/// A bot a world wants run: the world's number for it (its character's id), its user as the engine groups its bots,
/// its character's name, the character's hosted token, its program: the SHA-256 of its IR, in hex, and the IR; the
/// hashes of the names of its user's characters, ascending; and the user's own address, as the website recorded the
/// request that last started or assigned it, empty for none, which its seat logs in from
/// ([`EngineLinks::seat_address`]). A change of any but the IR and the address is a new RUN: the address is the next
/// login's.
#[derive(Clone, Debug)]
pub struct Wanted {
    pub id: i64,
    pub user: String,
    pub character: String,
    pub token: String,
    pub program: String,
    pub ir: String,
    pub mine: Vec<i64>,
    pub address: String,
}

impl PartialEq for Wanted {
    fn eq(&self, o: &Wanted) -> bool {
        o.id == self.id
            && o.user == self.user
            && o.character == self.character
            && o.token == self.token
            && o.program == self.program
            && o.mine == self.mine
    }
}

/// What became of bot `id` of world `world` (`EngineFrames.STATUS`), `why` the engine's words; `notes` its last
/// status's JSON as a page reads it ([`bot_notes::status`]), None for none.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Status {
    pub world: i32,
    pub id: i64,
    pub state: i32,
    pub end: i32,
    pub code: i32,
    pub why: String,
    pub notes: Option<String>,
}

impl Status {
    /// Why its owner reads, where the engine's why is not for them: [`ef::status_reason`].
    pub fn reason(&self) -> String {
        ef::status_reason(self.state, self.end, self.code, &self.why)
    }
}

/// Something the hub closes with it: its listener, the keeper of its wanted bots.
pub trait Closer: Send + Sync {
    fn close(&self);
}

/// The hubs a host's worlds share, one a realm, so one link reaches every world of the process's realm.
#[derive(Default)]
pub struct Shared {
    by_realm: Mutex<HashMap<String, Arc<EngineLinks>>>,
}

impl Shared {
    /// The realm's hub, made by `make` for the first world asking.
    pub fn get(&self, realm: &str, make: impl FnOnce() -> Arc<EngineLinks>) -> Arc<EngineLinks> {
        self.by_realm
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .entry(realm.to_string())
            .or_insert_with(make)
            .clone()
    }

    /// The realm's hub, where a world of it attached.
    pub fn hub(&self, realm: &str) -> Option<Arc<EngineLinks>> {
        self.by_realm.lock().unwrap_or_else(PoisonError::into_inner).get(realm).cloned()
    }

    /// The realm's hub closed, its worlds stopped: the next world of the realm to ask makes a new one.
    pub fn close_realm(&self, realm: &str) {
        let hub = self.by_realm.lock().unwrap_or_else(PoisonError::into_inner).remove(realm);
        if let Some(l) = hub {
            l.close();
        }
    }

    pub fn close(&self) {
        let all: Vec<_> = self.by_realm.lock().unwrap_or_else(PoisonError::into_inner).drain().collect();
        for (_, l) in all {
            l.close();
        }
    }
}

type Log = Arc<dyn Fn(&str) + Send + Sync>;
type StartKeeper = Arc<dyn Fn() -> Option<Box<dyn Closer>> + Send + Sync>;

#[derive(Default)]
struct Inner {
    worlds: BTreeMap<i32, Arc<EngineWorld>>,
    links: Vec<Arc<EngineLink>>,
    next_ordinal: i32,
    listener: Option<Box<dyn Closer>>,
    listening: Option<String>,
    /// Each world's bots wanted, by their numbers, in the order given.
    wanted: BTreeMap<i32, Vec<Wanted>>,
    /// Each world's wanted bots' addresses, by their tokens.
    addresses: HashMap<i32, HashMap<String, String>>,
    /// What keeps the wanted bots, started as the hub listens or at the first HELLO; none for none.
    wanted_by: Option<StartKeeper>,
    keeper: Option<Option<Box<dyn Closer>>>,
    /// The bots last stopped, by their numbers: the program their last STATUS's status is of. The 1024 latest put, in
    /// the order first put, a LinkedHashMap's.
    stopped: HashMap<i64, Wanted>,
    stopped_order: VecDeque<i64>,
    /// Each world's last tick, which its waiters' waits are counted in.
    ticks: HashMap<i32, i32>,
    /// Closed: a link opened from now on is closed at once.
    closed: bool,
}

impl Inner {
    fn stopped_put(&mut self, id: i64, b: Wanted) {
        if self.stopped.insert(id, b).is_none() {
            self.stopped_order.push_back(id);
            if self.stopped_order.len() > 1024
                && let Some(eldest) = self.stopped_order.pop_front()
            {
                self.stopped.remove(&eldest);
            }
        }
    }
}

/// A program's templates: their JSON ([`bot_notes::templates`]) and each one's fixed parts.
struct Templates {
    json: String,
    parts: Vec<Vec<String>>,
}

/// Each program's templates, by its SHA-256, the 256 latest asked for kept, an access-ordered LinkedHashMap's.
#[derive(Default)]
struct TemplatesKept {
    by_program: HashMap<String, Arc<Templates>>,
    order: VecDeque<String>,
}

pub struct EngineLinks {
    log: Log,
    inner: Mutex<Inner>,
    statuses: RwLock<Arc<dyn Fn(Status) + Send + Sync>>,
    /// The worlds' hosted bots as their owners watch them.
    watch: Arc<BotWatch>,
    /// The users' `bot.userMemory`, one across the worlds.
    users: Arc<HostedUsers>,
    /// The website's asks of the users' kept memory (docs/hosted-engine.md §10.1).
    asks: Arc<HostedMemoryAsks>,
    /// Under their own lock, which a world's may hold.
    templates: Mutex<TemplatesKept>,
    /// Each world's wanted bots by their characters' names as [`bot_watch::fold`] folds them, a copy made at each change.
    by_name: RwLock<Arc<HashMap<i32, HashMap<String, Wanted>>>>,
    /// The bots waiting to log in again, in one order with the realm's held hosted-family opens. Taken after the
    /// hub's lock, never before it.
    slots: Arc<Slots>,
}

/// The bots wanted of each world a link serves.
pub(super) type WantedOf = Vec<(Arc<EngineWorld>, Vec<Wanted>)>;

impl EngineLinks {
    pub fn new(log: Log) -> Arc<EngineLinks> {
        Arc::new_cyclic(|me| EngineLinks {
            watch: Arc::new(BotWatch::new(log.clone())),
            log,
            inner: Mutex::new(Inner::default()),
            statuses: RwLock::new(Arc::new(|_| {})),
            users: Arc::new(HostedUsers::default()),
            asks: HostedMemoryAsks::new(me.clone()),
            templates: Mutex::new(TemplatesKept::default()),
            by_name: RwLock::new(Arc::new(HashMap::new())),
            slots: Arc::default(),
        })
    }

    /// The waits of the realm's worlds, which their bot transport's worlds share ([`fastrsc_engine_link::waits`]).
    pub fn slots(&self) -> &Arc<Slots> {
        &self.slots
    }

    fn lock(&self) -> MutexGuard<'_, Inner> {
        self.inner.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The worlds' hosted bots as their owners watch them.
    pub fn watch(&self) -> &Arc<BotWatch> {
        &self.watch
    }

    pub fn users(&self) -> &Arc<HostedUsers> {
        &self.users
    }

    /// What answers the website's asks of the users' kept memory: its rows read and written through `store`.
    pub fn memory(&self, store: Arc<dyn crate::persist::character_store::CharacterStore>) -> Arc<HostedMemoryAsks> {
        self.asks.rows(store);
        self.asks.clone()
    }

    pub fn asks(&self) -> &Arc<HostedMemoryAsks> {
        &self.asks
    }

    pub fn worlds(&self) -> Vec<Arc<EngineWorld>> {
        self.lock().worlds.values().cloned().collect()
    }

    /// A link welcomed and open, the first opened; none for none.
    pub fn any_link(&self) -> Option<Arc<EngineLink>> {
        self.lock().links.iter().find(|l| l.open()).cloned()
    }

    /// World `number`, its tick `tick_ms`, attached: its events go to `sink`, its seats' ordinals from `ordinals`.
    /// Each link welcomed already that may serve it is told (JOINED) and serves it from now on.
    pub fn attach(
        self: &Arc<EngineLinks>,
        number: i32,
        tick_ms: i32,
        sink: Sink,
        ordinals: Box<dyn Fn() -> u32 + Send + Sync>,
        hooks: Box<dyn Hooks>,
    ) -> Result<Arc<EngineWorld>, String> {
        let (w, to) = {
            let mut inner = self.lock();
            if inner.worlds.contains_key(&number) {
                return Err(format!("world {number} is attached to the hosted engine's links already"));
            }
            let w = EngineWorld::new(self, number, tick_ms, sink, ordinals, hooks);
            inner.worlds.insert(number, w.clone());
            (w, inner.links.clone())
        };
        // Outside the hub's lock: a link takes its own first, then the hub's, as its HELLO does.
        for l in to {
            l.join(&w);
        }
        Ok(w)
    }

    /// World `w` closed: each link serving it is told (LEFT).
    pub fn detach(&self, w: &Arc<EngineWorld>) {
        let to = {
            let mut inner = self.lock();
            match inner.worlds.get(&w.number) {
                Some(x) if Arc::ptr_eq(x, w) => {}
                _ => return,
            }
            inner.worlds.remove(&w.number);
            self.slots.world_gone(w.number);
            inner.ticks.remove(&w.number);
            inner.links.clone()
        };
        for l in to {
            l.leave(w);
        }
    }

    /// A trusted link (`grant`) whose messages go to `peer`, served every world attached when its HELLO comes, or world
    /// `only` alone where it is not -1; `ordinal` its number, or -1 for the hub's next.
    pub fn open(
        self: &Arc<EngineLinks>,
        grant: fastrsc_engine_link::wire::Trusted,
        peer: Box<dyn Peer>,
        only: i32,
        ordinal: i32,
    ) -> Arc<EngineLink> {
        let mut inner = self.lock();
        let ordinal = if ordinal >= 0 {
            ordinal
        } else {
            inner.next_ordinal += 1;
            inner.next_ordinal - 1
        };
        let l = EngineLink::new(self, grant, peer, only, ordinal);
        if inner.closed {
            drop(inner);
            l.close();
            return l;
        }
        inner.links.push(l.clone());
        l
    }

    /// Whether the hub is closed.
    pub fn closed(&self) -> bool {
        self.lock().closed
    }

    pub(super) fn serve(&self, only: i32) -> Vec<Arc<EngineWorld>> {
        self.lock().worlds.values().filter(|w| only < 0 || w.number == only).cloned().collect()
    }

    pub(super) fn forget(&self, l: &Arc<EngineLink>) {
        self.lock().links.retain(|x| !Arc::ptr_eq(x, l));
    }

    pub fn log(&self, line: &str) {
        (self.log)(line);
    }

    /// What keeps the worlds' wanted bots ([`EngineLinks::want`]), made by `by` when the hub listens for the engine or
    /// the first link's HELLO comes, so that no engine costs nothing; the first given stands. Closed with the hub.
    pub fn wanted_by(&self, by: StartKeeper) {
        let mut inner = self.lock();
        if inner.wanted_by.is_none() {
            inner.wanted_by = Some(by);
        }
    }

    /// Where what became of each wanted bot goes, on a link's reader thread: never blocking.
    pub fn statuses(&self, to: Arc<dyn Fn(Status) + Send + Sync>) {
        *self.statuses.write().unwrap_or_else(PoisonError::into_inner) = to;
    }

    /// The program of the bot world `world` wants run on character `name`, as [`bot_watch::fold`] folds it: its SHA-256
    /// and its templates' JSON ([`bot_notes::templates`]); None for none wanted.
    pub fn program(&self, world: i32, name: &str) -> Option<(String, String)> {
        let by_name = self.by_name.read().unwrap_or_else(PoisonError::into_inner).clone();
        let b = by_name.get(&world)?.get(name)?;
        Some((b.program.clone(), self.templates_of(b).json.clone()))
    }

    /// The templates of `b`'s program, read once.
    fn templates_of(&self, b: &Wanted) -> Arc<Templates> {
        let mut kept = self.templates.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(t) = kept.by_program.get(&b.program).cloned() {
            if let Some(at) = kept.order.iter().position(|p| *p == b.program) {
                let p = kept.order.remove(at).expect("a position held");
                kept.order.push_back(p);
            }
            return t;
        }
        let json = bot_notes::templates(&b.ir);
        let t = Arc::new(Templates { parts: bot_notes::parts(&json), json });
        kept.by_program.insert(b.program.clone(), t.clone());
        kept.order.push_back(b.program.clone());
        if kept.order.len() > 256
            && let Some(eldest) = kept.order.pop_front()
        {
            kept.by_program.remove(&eldest);
        }
        t
    }

    /// `s` to where statuses go, with `last`, the status its bot last set (bot_lang's notes.rs bytes, none for none),
    /// read with its templates' fixed parts in place ([`bot_notes::status_with`]) and its defs named by `names`.
    pub(super) fn status(&self, mut s: Status, last: &[u8], names: bot_notes::Names) -> Result<(), ef::Malformed> {
        self.waited(&s);
        if !last.is_empty() {
            let b = {
                let inner = self.lock();
                inner
                    .wanted
                    .get(&s.world)
                    .and_then(|v| v.iter().find(|b| b.id == s.id))
                    .or_else(|| inner.stopped.get(&s.id))
                    .cloned()
            };
            let parts = b.map(|b| self.templates_of(&b));
            let no_parts: [Vec<String>; 0] = [];
            let parts = parts.as_ref().map_or(&no_parts[..], |t| &t.parts[..]);
            s.notes = Some(bot_notes::status_with(last, names, Some(parts))?);
        }
        let to = self.statuses.read().unwrap_or_else(PoisonError::into_inner).clone();
        to(s);
        Ok(())
    }

    /// What `s` makes of its bot's wait ([`fastrsc_engine_link::waits`]): one wanted and held back waits, or tries once
    /// more; one in, or stopped for good, waits no more. One that was in the world and left it frees a slot of its
    /// owner's online limit, which wakes the earliest of theirs it holds.
    fn waited(&self, s: &Status) {
        let hold = ef::holds(s.state, s.end, s.code, &s.why);
        if s.state == ef::STATE_STOPPED
            && s.end == ef::END_REFUSED
            && s.code == i32::from(fastrsc_engine_link::hold::ANSWER_MEMBERS_ONLY)
        {
            (self.log)(&format!(
                "SERVER FAULT: world {} refused hosted bot {} as members only: a hosted bot's world is a members' \
                 world, so the world's conf is wrong; the bot waits and tries again",
                s.world, s.id
            ));
        }
        let (wanted, user, tick) = {
            let inner = self.lock();
            let wanted =
                inner.wanted.get(&s.world).and_then(|v| v.iter().find(|b| b.id == s.id)).map(|b| b.user.clone());
            let Some(user) = wanted.clone().or_else(|| inner.stopped.get(&s.id).map(|b| b.user.clone())) else {
                return;
            };
            (wanted, user, inner.ticks.get(&s.world).copied().unwrap_or(0))
        };
        let id = Waiter::Bot(s.id);
        let mut slots = self.slots.lock();
        let was = slots.waits(id);
        let left = s.state != ef::STATE_RUNNING && s.end != ef::END_REFUSED && !was;
        let began = match hold {
            // An idle logout's back-off is its row's to wait out, its realm's reader's to end.
            Some(h) if wanted.is_some() && h != fastrsc_engine_link::Hold::Idle => {
                slots.wait(id, s.world, &user, h, tick)
            }
            _ => {
                slots.done(id);
                false
            }
        };
        if left {
            slots.left(&user);
        }
        drop(slots);
        if began {
            (self.log)(&format!("hosted bot {} of world {}: waiting ({})", s.id, s.world, s.reason()));
        }
    }

    /// World `world`'s tick `tick` ended, `free` the slots a hosted login may take there: the bots whose wait is over,
    /// and a slot's worth of those waiting for one, are run again on each link serving it, which logs each in again.
    pub fn wake(&self, world: i32, tick: i32, free: i64) {
        let (w, runs, live, to) = {
            let mut inner = self.lock();
            inner.ticks.insert(world, tick);
            let ids = self.slots.woken(world, tick, free, Waiter::is_bot);
            if ids.is_empty() {
                return;
            }
            let Some(w) = inner.worlds.get(&world).cloned() else { return };
            let all = inner.wanted.get(&world).cloned().unwrap_or_default();
            let mut runs = Vec::new();
            for waiter in ids {
                let Waiter::Bot(id) = waiter else { continue };
                match all.iter().find(|b| b.id == id) {
                    Some(b) => runs.push(b.clone()),
                    None => {
                        self.slots.lock().done(waiter);
                    }
                }
            }
            let live: HashSet<String> = all.iter().map(|b| b.program.clone()).collect();
            let to: Vec<_> = inner.links.clone();
            (w, runs, live, to)
        };
        // Outside the hub's lock: a link takes its own first, then the hub's.
        for l in to {
            if l.serves(world) {
                l.send_bots(&w, &runs, &[], &live);
            }
        }
    }

    /// What bot `id` waits for, and its tries; none for none.
    pub fn waiting(&self, id: i64) -> Option<(fastrsc_engine_link::Hold, u32)> {
        self.slots.lock().of(Waiter::Bot(id))
    }

    /// World `world`'s `idle_timer`, in ms, as its hooks say; none where it is not attached.
    pub fn idle_ms(&self, world: i32) -> Option<i64> {
        let w = self.lock().worlds.get(&world).cloned()?;
        Some(w.hooks.idle_ms())
    }

    /// The numbers of the worlds attached.
    pub fn world_numbers(&self) -> Vec<i32> {
        self.lock().worlds.keys().copied().collect()
    }

    /// World `world` wants `bots` run, and no others: each link serving it is sent a RUN for each bot new or changed,
    /// after the PROGRAM of each program the link has not had, and a STOP for each gone, in BOTS frames. Entries are
    /// the engine's to take more than once: a RUN of a bot running its program, or a STOP of one not running, is
    /// nothing.
    pub fn want(&self, world: i32, bots: &[Wanted]) {
        let mut runs = Vec::new();
        let mut stops = Vec::new();
        let mut live = HashSet::new();
        let (w, to) = {
            let mut inner = self.lock();
            let w = inner.worlds.get(&world).cloned();
            let was: HashMap<i64, Wanted> =
                inner.wanted.get(&world).map(|v| v.iter().map(|b| (b.id, b.clone())).collect()).unwrap_or_default();
            // A LinkedHashMap's put: a later bot of the same id takes the earlier's place in the order.
            let mut now: Vec<Wanted> = Vec::new();
            for b in bots {
                match now.iter_mut().find(|x| x.id == b.id) {
                    Some(x) => *x = b.clone(),
                    None => now.push(b.clone()),
                }
                live.insert(b.program.clone());
            }
            // The stops in the order the bots were wanted before, a LinkedHashMap's.
            let was_order: Vec<i64> =
                inner.wanted.get(&world).map(|v| v.iter().map(|b| b.id).collect()).unwrap_or_default();
            for id in was_order {
                if !now.iter().any(|b| b.id == id) {
                    stops.push(id);
                    inner.stopped_put(id, was[&id].clone());
                    self.slots.lock().done(Waiter::Bot(id));
                }
            }
            for b in &now {
                if was.get(&b.id) != Some(b) {
                    runs.push(b.clone());
                }
            }
            let mut names = HashMap::clone(&self.by_name.read().unwrap_or_else(PoisonError::into_inner));
            let named: HashMap<String, Wanted> =
                now.iter().map(|b| (bot_watch::fold(&b.character), b.clone())).collect();
            names.insert(world, named);
            *self.by_name.write().unwrap_or_else(PoisonError::into_inner) = Arc::new(names);
            if now.is_empty() {
                inner.wanted.remove(&world);
                inner.addresses.remove(&world);
            } else {
                let by_token: HashMap<String, String> =
                    now.iter().map(|b| (b.token.clone(), b.address.clone())).collect();
                inner.addresses.insert(world, by_token);
                inner.wanted.insert(world, now);
            }
            let to: Vec<_> = inner.links.iter().filter(|l| l.serves(world)).cloned().collect();
            (w, to)
        };
        let Some(w) = w else { return };
        if runs.is_empty() && stops.is_empty() {
            return;
        }
        for l in to {
            l.send_bots(&w, &runs, &stops, &live);
        }
    }

    /// The address a seat of world `world` opened with `token` logs in from: its wanted bot's user's own, as the
    /// website recorded it; empty for none, or for a token no bot wanted holds.
    pub(super) fn seat_address(&self, world: i32, token: &str) -> String {
        self.lock().addresses.get(&world).and_then(|m| m.get(token)).cloned().unwrap_or_default()
    }

    /// Whether a link welcomed and open serves world `world`.
    pub fn served(&self, world: i32) -> bool {
        let all = self.lock().links.clone();
        // Outside the hub's lock: a link takes its own first, then the hub's.
        all.iter().any(|l| l.open() && l.serves(world))
    }

    /// What a link just welcomed is to be told of the bots wanted of each world it serves, and the keeper to start, if
    /// it is the first: the link sends the bots under its own lock, then starts the keeper ([`EngineLinks::started`]).
    pub(super) fn welcomed(&self, served: &[Arc<EngineWorld>]) -> (WantedOf, Option<StartKeeper>) {
        let mut inner = self.lock();
        let mut start = None;
        if inner.keeper.is_none()
            && let Some(by) = inner.wanted_by.clone()
        {
            start = Some(by);
            inner.keeper = Some(None);
        }
        let each = served
            .iter()
            .filter_map(|w| inner.wanted.get(&w.number).filter(|b| !b.is_empty()).map(|b| (w.clone(), b.clone())))
            .collect();
        (each, start)
    }

    /// The keeper `start` made, started outside the hub's lock, kept to close with the hub.
    pub(super) fn started(&self, start: StartKeeper) {
        let k = start();
        self.lock().keeper = Some(k);
    }

    /// Whether the hub listens at `path`: true when this call is the first, whose `open` it ran to listen, or one
    /// listened there already; false, with nothing opened, when it listens somewhere else.
    pub fn listen(&self, path: &str, open: impl FnOnce() -> Result<Box<dyn Closer>, String>) -> Result<bool, String> {
        let start = {
            let mut inner = self.lock();
            if let Some(l) = &inner.listening {
                return Ok(l == path);
            }
            inner.listener = Some(open()?);
            inner.listening = Some(path.to_string());
            // An engine is expected from now on: its keeper reads the bots wanted, and says them waiting for it while no
            // link serves their world.
            match inner.wanted_by.clone() {
                Some(by) if inner.keeper.is_none() => {
                    inner.keeper = Some(None);
                    Some(by)
                }
                _ => None,
            }
        };
        if let Some(start) = start {
            self.started(start);
        }
        Ok(true)
    }

    /// A MEMORY answer of `l`'s engine: the website's ask it answers (docs/hosted-engine.md §10.1).
    pub(super) fn answered(&self, l: &Arc<EngineLink>, a: ef::MemoryAnswer) -> Result<(), ef::Malformed> {
        self.asks.answered(l, a)
    }

    pub fn close(&self) {
        let (l, k, open) = {
            let mut inner = self.lock();
            inner.closed = true;
            (inner.listener.take(), inner.keeper.take(), inner.links.clone())
        };
        self.watch.close();
        if let Some(Some(k)) = k {
            k.close();
        }
        if let Some(l) = l {
            l.close();
        }
        for link in open {
            link.close();
        }
    }
}
