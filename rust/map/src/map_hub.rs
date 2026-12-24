//! `MapHub.java`: one JVM's worlds and the viewers of each (docs/2026-11-24-world-map.md §7.3), every viewer watching
//! one world in the scope of its audience: a staff member's ([`ViewScope::Everything`], or the [`StaffScope`] of a group
//! kept from some of it) or the anonymous one, or one of those but for the chat its viewer hears. A viewer is sent its
//! world as binary world frames, a full seed first, each frame encoded once for the viewers of its audience who hear
//! the same lines; and as events `chat-history`, `worlds`, `details`, `character` and `own`.
//!
//! A viewer that owns characters ([`OwnerScope`]) shares the anonymous audience's frames whole; the lines that reach its
//! characters and not the anonymous audience follow them in a frame of their own, and the event `own` names its
//! characters in the world and where they stand, each time one comes, goes or crosses into another [`OWN_CELL`]-tile
//! cell.
//!
//! Java guards each world by its monitor and each viewer by its own; here one lock guards the hub, its worlds and its
//! viewers, so a frame of a world is applied and sent to each of its viewers before anything else of the hub happens.
//! A [`Sink`] is called under it and must not call back into the hub.

use crate::chat_line::{self, ChatLine};
use crate::feed_world::{BadFrame, Change, FeedWorld};
use crate::json::{Node, Value, quote};
use crate::public_ids::PublicIds;
use crate::row::{self, Row};
use crate::scoped_pool::{Delta, Failed, ScopedPool};
use crate::view_scope::{OwnerScope, StaffScope, ViewScope};
use crate::world_wire::{self, Bubble, CacheValue, Frame, Held, Memory, PlayerDetails, Projectile, TickTime};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::sync::{Arc, Mutex, MutexGuard};

/// Where a viewer's frames and events go: one map link's, or a test's. Called under the hub's lock: it must not call
/// the hub.
pub trait Sink: Send + Sync {
    /// An event, `{"e": event, "d": data}`, its data written as JSON already.
    fn event(&self, event: &str, data: &str);
    /// A world frame, the same array for every viewer it is sent to.
    fn frame(&self, frame: &Arc<[u8]>);
    /// Ends the viewer: `503` for one to be seeded afresh (its audience made again), any other code for one that is
    /// over.
    fn end(&self, code: i32, msg: &str);
}

/// A viewer, as the hub knows it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct WatcherId(u64);

/// What a call of the hub throws to its caller, past the hub's own catches: the exception as Java prints it. What the
/// hub had changed before it stands.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Thrown(pub String);

impl std::fmt::Display for Thrown {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

/// The tiles a side of the cells the event `own` places a character in.
pub const OWN_CELL: i64 = 8;
/// Names no world in a join: the viewer watches the hub's first.
pub const FIRST: i32 = -1;
/// The most players a feed takes in one watch (the world feed's `WATCH_MAX`).
pub const WATCH_MAX: usize = 64;
/// The rows of a floor in the feed's `z`.
const FLOOR_ROWS: i64 = 944;

/// A staff viewer's character followed live: what it was last sent of it.
struct Follow {
    name: String,
    live: CharacterLive,
    /// What was last sent; none before the first, and while none of the worlds shows the character.
    sent: Option<Vec<(String, Value)>>,
    absent_sent: bool,
}

struct Watcher {
    out: Arc<dyn Sink>,
    /// What the viewer is sent: of its audience's frames, the chat it hears.
    scope: ViewScope,
    /// The scope of the audience whose frames the viewer shares.
    audience: ViewScope,
    /// The characters it owns, for a viewer that is not staff's.
    own: Option<Arc<OwnerScope>>,
    world: i32,
    inspected: i64,
    inspected_as: i64,
    inspected_name: Option<String>,
    peeked: i64,
    peeked_as: i64,
    follow: Option<Follow>,
    /// Its characters in its world and the cell each stands in, as last sent; none for never.
    own_sent: Option<BTreeMap<String, (i64, i64)>>,
}

/// One audience of a world: its rows as it is sent them, and its viewers.
struct Audience {
    pool: ScopedPool,
    watchers: Vec<WatcherId>,
}

struct World {
    world: FeedWorld,
    /// Its audiences: staff's, the anonymous one, then one per staff scope while a viewer of it watches, in the order
    /// they came, which is the order each change is applied in.
    audiences: Vec<(ViewScope, Audience)>,
    /// Its viewers that own characters, by each character's folded name.
    owners: HashMap<String, Vec<WatcherId>>,
    /// The probes open: each one's id and the feed's key of the player it watches.
    probes: Vec<(u64, i64)>,
    /// The last chat line published.
    published: i64,
}

impl World {
    fn audience(&self, scope: &ViewScope) -> Option<usize> {
        self.audiences.iter().position(|(s, _)| s == scope)
    }
}

struct Hub {
    worlds: BTreeMap<i32, World>,
    watchers: BTreeMap<WatcherId, Watcher>,
    /// The viewers inspecting a player or with a pointer on one.
    probing: BTreeSet<WatcherId>,
    /// The viewers following a character.
    following: BTreeSet<WatcherId>,
    anonymous: ViewScope,
    ids: PublicIds,
    clock: Arc<dyn Fn() -> i64 + Send + Sync>,
    log: Arc<dyn Fn(&str) + Send + Sync>,
    next: u64,
}

type Listener = Arc<dyn Fn(i32) + Send + Sync>;

pub struct MapHub {
    state: Mutex<Hub>,
    listeners: Mutex<Vec<(u64, Listener)>>,
    next_listener: std::sync::atomic::AtomicU64,
}

/// A player of a world watched for a viewer's follow, beside the viewers'.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Probe {
    id: u64,
    world: i32,
    key: i64,
}

impl Probe {
    pub fn world(&self) -> i32 {
        self.world
    }

    /// The feed's key of the player watched.
    pub fn key(&self) -> i64 {
        self.key
    }
}

/// `MapHub.HeardLine`: a line of a viewer's `chat-history`.
fn heard_line(l: &ChatLine, distant: bool) -> Value {
    Value::object(vec![
        ("seq", Value::Int(l.seq)),
        ("tick", Value::Int(l.tick)),
        ("at", Value::Int(l.at)),
        ("kind", Value::str(&*l.kind)),
        ("from", Value::str(&*l.from)),
        ("fromIndex", Value::Int(l.from_index)),
        ("to", l.to.as_deref().map_or(Value::Null, Value::str)),
        ("text", Value::str(&*l.text)),
        ("distant", Value::Bool(distant)),
    ])
}

impl MapHub {
    /// A hub of no world yet, whose anonymous viewers are `anonymous`'s, its own ids from `ids`, the time from `clock`
    /// (epoch ms), its failures told `log`.
    pub fn new(
        anonymous: ViewScope,
        ids: PublicIds,
        clock: Arc<dyn Fn() -> i64 + Send + Sync>,
        log: Arc<dyn Fn(&str) + Send + Sync>,
    ) -> MapHub {
        MapHub {
            state: Mutex::new(Hub {
                worlds: BTreeMap::new(),
                watchers: BTreeMap::new(),
                probing: BTreeSet::new(),
                following: BTreeSet::new(),
                anonymous,
                ids,
                clock,
                log,
                next: 0,
            }),
            listeners: Mutex::new(Vec::new()),
            next_listener: std::sync::atomic::AtomicU64::new(0),
        }
    }

    fn hub(&self) -> MutexGuard<'_, Hub> {
        self.state.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    /// Takes in `w`, a world that boots after the hub was made; its frames are applied from now.
    pub fn attach(&self, w: FeedWorld) {
        let mut h = self.hub();
        let number = w.number();
        assert!(!h.worlds.contains_key(&number), "world {number} is attached already");
        let clock = h.clock.clone();
        let anonymous = h.anonymous.clone();
        let world = World {
            world: w,
            audiences: vec![
                (
                    ViewScope::Everything,
                    Audience { pool: ScopedPool::new(ViewScope::Everything, clock.clone()), watchers: Vec::new() },
                ),
                (anonymous.clone(), Audience { pool: ScopedPool::new(anonymous, clock), watchers: Vec::new() }),
            ],
            owners: HashMap::new(),
            probes: Vec::new(),
            published: 0,
        };
        h.worlds.insert(number, world);
    }

    /// The worlds' numbers, ascending.
    pub fn worlds(&self) -> Vec<i32> {
        self.hub().worlds.keys().copied().collect()
    }

    /// Runs `f` on world `number` under the hub's lock; none for no such world.
    pub fn with_world<T>(&self, number: i32, f: impl FnOnce(&mut FeedWorld) -> T) -> Option<T> {
        self.hub().worlds.get_mut(&number).map(|w| f(&mut w.world))
    }

    /// The world a viewer watches, -1 for none yet.
    pub fn world_of(&self, w: WatcherId) -> i32 {
        self.hub().watchers.get(&w).map_or(-1, |x| x.world)
    }

    /// How many viewers watch, for the metrics.
    pub fn viewers(&self) -> usize {
        self.hub().watchers.len()
    }

    /// `joinAnonymous`: a viewer who has not signed in.
    pub fn join_anonymous(&self, out: Arc<dyn Sink>, world: i32) -> Result<WatcherId, Thrown> {
        let mut h = self.hub();
        let anonymous = h.anonymous.clone();
        h.joined(out, anonymous, None, world)
    }

    /// Seeds a new viewer in `scope`, whose audience must be everything, a [`StaffScope`], the anonymous one or nothing,
    /// with world `world`, or the hub's first when it has no world of that number.
    pub fn join(&self, out: Arc<dyn Sink>, scope: ViewScope, world: i32) -> Result<WatcherId, Thrown> {
        let mut h = self.hub();
        let audience = scope.rows();
        assert!(
            matches!(audience, ViewScope::Everything | ViewScope::Nothing | ViewScope::Staff(_))
                || *audience == h.anonymous,
            "no audience of {scope:?}"
        );
        h.joined(out, scope, None, world)
    }

    /// `joinOwner`: a viewer that is not staff's, which owns the characters `owns`, by name. One that owns none is an
    /// anonymous viewer.
    pub fn join_owner(&self, out: Arc<dyn Sink>, owns: &[String], world: i32) -> Result<WatcherId, Thrown> {
        let mut h = self.hub();
        let anonymous = h.anonymous.clone();
        if owns.is_empty() {
            return h.joined(out, anonymous, None, world);
        }
        let own = Arc::new(OwnerScope::new(owns));
        h.joined(out, ViewScope::Owner(own.clone()), Some((own, anonymous)), world)
    }

    /// Moves the viewer to world `number`, seeding it; false for a world the hub has not, and for a viewer whose scope
    /// is nothing. A world's hello that cannot be written is thrown (MapHub.java:308, outside the seed's catch).
    pub fn watch(&self, w: WatcherId, number: i32) -> Result<bool, Thrown> {
        self.hub().watch(w, number)
    }

    /// [`MapHub::watch`], `before` run first under the lock the hub publishes under, so that no frame of any world
    /// comes between the two: a link's reseed takes offers again in `before` (MapLink.java:735-739).
    pub fn watch_after(&self, w: WatcherId, number: i32, before: impl FnOnce()) -> Result<bool, Thrown> {
        let mut h = self.hub();
        before();
        h.watch(w, number)
    }

    /// Whether the hub has world `number`.
    pub fn has_world(&self, number: i32) -> bool {
        self.hub().worlds.contains_key(&number)
    }

    pub fn leave(&self, w: WatcherId) {
        self.hub().leave(w);
    }

    /// Sends the viewer, from now on, what the player it holds under `key` holds, when its scope lets it; -1 for none.
    pub fn inspect(&self, w: WatcherId, key: i64) {
        self.hub().inspect(w, key, None);
    }

    /// `inspectNamed`: of one of the viewer's own characters, named `name`.
    pub fn inspect_named(&self, w: WatcherId, name: &str) {
        self.hub().inspect(w, -1, Some(name.to_string()));
    }

    /// Watches, ahead of a click, the player the viewer holds under `key`, which its pointer rests on.
    pub fn peek(&self, w: WatcherId, key: i64) {
        self.hub().peek(w, key);
    }

    /// Sends a staff viewer of group `group`, from now on, the character named `name` as [`CharacterLive`] shows it;
    /// none for none. The caller has checked that the viewer may.
    pub fn follow(&self, w: WatcherId, name: Option<&str>, group: i64) {
        self.hub().follow(w, name, group);
    }

    /// Watches the player at feed key `key` of `world` until the probe is closed.
    pub fn probe(&self, world: i32, key: i64) -> Probe {
        self.hub().probe(world, key)
    }

    pub fn close_probe(&self, p: Probe) {
        self.hub().close_probe(p);
    }

    /// Applies `frame` to world `number` as read at `now_ms`, and sends what it changed. A frame the world refuses is
    /// `Err(Ok(bad))`; a failure past it, which Java throws out of `publish`, `Err(Err(failed))`.
    pub fn apply(&self, number: i32, frame: &Frame, now_ms: i64) -> Result<(), Result<BadFrame, Failed>> {
        let change = {
            let mut h = self.hub();
            let Some(w) = h.worlds.get_mut(&number) else { return Ok(()) };
            w.world.apply(frame, now_ms).map_err(Ok)?
        };
        self.publish(number, change).map_err(Err)
    }

    /// [`MapHub::apply`] of a frame of the JSON feed.
    pub fn apply_json(&self, number: i32, frame: &Node, now_ms: i64) -> Result<(), Result<BadFrame, Failed>> {
        let f = crate::feed_world::parse(frame).map_err(Ok)?;
        self.apply(number, &f, now_ms)
    }

    /// The feed of world `number` went away, or a frame failed partway: every row is gone, and its viewers are sent so.
    pub fn lost(&self, number: i32) -> Result<(), Failed> {
        let change = {
            let mut h = self.hub();
            let Some(w) = h.worlds.get_mut(&number) else { return Ok(()) };
            w.world.lost()
        };
        self.publish(number, change)
    }

    /// Applies `change`, which world `number` has just made, to each audience, and sends it.
    pub fn publish(&self, number: i32, change: Change) -> Result<(), Failed> {
        if change.empty() {
            return Ok(());
        }
        let result = {
            let mut h = self.hub();
            let r = h.published(number, &change);
            h.follows_after(number);
            r
        };
        let listeners: Vec<Listener> = self.listeners_now();
        for l in listeners {
            l(number);
        }
        result
    }

    fn listeners_now(&self) -> Vec<Listener> {
        self.listeners
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .iter()
            .map(|(_, l)| l.clone())
            .collect()
    }

    /// Runs `changed` with each world's number after a frame of it was applied and sent, until [`MapHub::unlisten`].
    pub fn listen(&self, changed: Listener) -> u64 {
        let id = self.next_listener.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        self.listeners.lock().unwrap_or_else(std::sync::PoisonError::into_inner).push((id, changed));
        id
    }

    pub fn unlisten(&self, id: u64) {
        self.listeners.lock().unwrap_or_else(std::sync::PoisonError::into_inner).retain(|(i, _)| *i != id);
    }

    /// Sends every viewer the worlds as its audience sees them: a staff scope's as it lists them, else the public's.
    pub fn broadcast_worlds(&self) {
        self.hub().broadcast_worlds();
    }
}

fn details_event(number: i32, key: i64, name: Option<&str>, d: &PlayerDetails) -> String {
    let mut o = vec![("world", Value::Int(i64::from(number))), ("key", Value::Int(key))];
    if let Some(n) = name {
        o.push(("name", Value::str(n)));
    }
    if d.gone() {
        o.push(("gone", Value::Bool(true)));
    } else {
        o.push(("inv", stacks(d.inventory.as_deref().unwrap_or_default())));
        o.push(("bank", stacks(d.bank.as_deref().unwrap_or_default())));
    }
    Value::object(o).to_json()
}

fn stacks(held: &[Held]) -> Value {
    Value::Array(
        held.iter().map(|h| Value::Array(vec![Value::Int(h.id), Value::Int(h.amount), Value::Int(h.bits)])).collect(),
    )
}

/// `l` as a frame carries it, marked `distant`.
fn chat(l: &ChatLine, distant: bool) -> world_wire::Chat {
    world_wire::Chat {
        kind: l.kind.to_string(),
        from: l.from.to_string(),
        index: l.from_index,
        to: l.to.as_deref().map(str::to_string),
        text: l.text.to_string(),
        seq: l.seq,
        at: l.at,
        distant,
        heard: Vec::new(),
    }
}

/// `line` as a viewer of `pool`'s audience is sent it: its speaker under the key the audience holds the speaker's row
/// by, -1 when it holds none.
fn as_heard(line: &ChatLine, pool: &ScopedPool) -> ChatLine {
    let key = if line.from_index < 0 { -1 } else { pool.key("players", line.from_index) };
    line.as_heard(key)
}

/// The row of the player who sent `line`, as the world holds it now.
fn sender<'a>(world: &'a FeedWorld, line: &ChatLine) -> Option<&'a Arc<Row>> {
    if line.from_index < 0 { None } else { world.row("players", line.from_index) }
}

/// The projectiles of `all` an audience is sent: each whose caster and victim it holds the rows of, named by the keys
/// it holds them under.
fn shots(pool: &ScopedPool, all: &[Projectile]) -> Vec<Projectile> {
    let mut out = Vec::new();
    for p in all {
        let from = pool.key(if p.from_npc { "npcs" } else { "players" }, p.from);
        let to = pool.key(if p.to_npc { "npcs" } else { "players" }, p.to);
        if from >= 0 && to >= 0 {
            out.push(Projectile { from, to, ..*p });
        }
    }
    out
}

/// A bubble's records by its tile and kind, `(x, z, kind)` first.
type PlacedBubbles = ((i64, i64, i64), Vec<Bubble>);

/// A binary world frame: its tick the feed's last (0 before any); a seed (`full`) deflated. Where the audience holds
/// players under the feed's keys, a line names its speaker by the speaker's row.
#[allow(clippy::too_many_arguments)]
fn frame(
    world: &FeedWorld,
    full: bool,
    changes: &[(&'static str, world_wire::Changes)],
    pool: &ScopedPool,
    lines: &[world_wire::Chat],
    bubbles: &[Bubble],
    shots: &[Projectile],
    ticks: &[TickTime],
    memory: &[Memory],
) -> Result<Arc<[u8]>, Failed> {
    let speakers = |key: i64| pool.held("players", key);
    let speakers: Option<&dyn Fn(i64) -> Option<Arc<Row>>> =
        if pool.scope().own_ids("players") { None } else { Some(&speakers) };
    let frame =
        world_wire::try_tick(world.tick().max(0), full, changes, lines, speakers, bubbles, shots, ticks, memory)
            .map_err(Failed)?;
    Ok(if full { world_wire::deflated(&frame).into() } else { frame.into() })
}

impl Hub {
    fn log(&self, line: &str) {
        (self.log)(line);
    }

    fn joined(
        &mut self,
        out: Arc<dyn Sink>,
        scope: ViewScope,
        owner: Option<(Arc<OwnerScope>, ViewScope)>,
        world: i32,
    ) -> Result<WatcherId, Thrown> {
        let id = WatcherId(self.next);
        self.next += 1;
        let (own, audience) = match owner {
            Some((own, audience)) => (Some(own), audience),
            None => (None, scope.rows().clone()),
        };
        let nothing = scope == ViewScope::Nothing;
        let list = self.world_list(&audience).to_json();
        self.watchers.insert(
            id,
            Watcher {
                out: out.clone(),
                scope,
                audience,
                own,
                world: -1,
                inspected: -1,
                inspected_as: -1,
                inspected_name: None,
                peeked: -1,
                peeked_as: -1,
                follow: None,
                own_sent: None,
            },
        );
        out.event("snapshot", "[]");
        out.event("serverTime", &(self.clock)().to_string());
        out.event("worlds", &list);
        if !nothing {
            // A throw leaves the viewer in the hub, as Java's leaves it in `watchers` (MapHub.java:227-236).
            if self.worlds.contains_key(&world) {
                self.watch(id, world)?;
            } else if let Some(&first) = self.worlds.keys().next() {
                self.watch(id, first)?;
            }
        }
        Ok(id)
    }

    fn watch(&mut self, id: WatcherId, number: i32) -> Result<bool, Thrown> {
        let Some(w) = self.watchers.get(&id) else { return Ok(false) };
        if !self.worlds.contains_key(&number) || w.scope == ViewScope::Nothing {
            return Ok(false);
        }
        let was = w.world;
        if was != number && self.worlds.contains_key(&was) {
            self.drop_watcher(was, id);
            let w = self.watchers.get_mut(&id).expect("a viewer");
            w.inspected = -1;
            w.inspected_as = -1;
            w.inspected_name = None;
            w.peeked = -1;
            w.peeked_as = -1;
            self.probed(id);
            self.rewatch(was);
        }
        let a = match self.audience_of(number, id) {
            Ok(a) => a,
            Err(e) => {
                self.log(&format!("world {number}: a viewer's audience could not be made; ending it: {e}"));
                self.watchers[&id].out.end(503, "the map is being made again");
                return Ok(true);
            }
        };
        let w = self.watchers.get_mut(&id).expect("a viewer");
        w.world = number;
        let own = w.own.clone();
        let out = w.out.clone();
        let world = self.worlds.get_mut(&number).expect("a world");
        if !world.audiences[a].1.watchers.contains(&id) {
            world.audiences[a].1.watchers.push(id);
        }
        if let Some(own) = &own {
            for name in own.names() {
                let of = world.owners.entry(name.clone()).or_default();
                if !of.contains(&id) {
                    of.push(id);
                }
            }
            self.watchers.get_mut(&id).expect("a viewer").own_sent = None;
        }
        let world = &self.worlds[&number];
        let pool = &world.audiences[a].1.pool;
        let seed = frame(
            &world.world,
            true,
            &pool.seed(&world.world),
            pool,
            &[],
            &[],
            &[],
            &pool.scope().ticks(&world.world.ticks_kept()),
            &pool.scope().memory(&world.world.memory_kept()),
        );
        let seed = match seed {
            Ok(s) => s,
            Err(e) => {
                self.restart(number, a, &e);
                return Ok(true);
            }
        };
        let fw = &world.world;
        // A feed's negative interval: thrown to the caller, the viewer left in its audience unseeded.
        let hello =
            world_wire::try_hello(number, fw.realm(), fw.name(), fw.interval(), fw.tick_ms()).map_err(Thrown)?;
        out.frame(&Arc::from(hello));
        out.frame(&seed);
        let last = world.published;
        let w = &self.watchers[&id];
        let mut heard = Vec::new();
        for line in fw.chat() {
            if line.seq <= last && w.scope.hears(line, sender(fw, line).map(|r| &**r)) {
                heard.push(heard_line(&as_heard(line, pool), w.scope.distant(line)));
            }
        }
        out.event(
            "chat-history",
            &Value::object(vec![("world", Value::Int(i64::from(number))), ("lines", Value::Array(heard))]).to_json(),
        );
        self.send_own(number, id);
        Ok(true)
    }

    fn leave(&mut self, id: WatcherId) {
        self.probing.remove(&id);
        self.following.remove(&id);
        let Some(w) = self.watchers.get_mut(&id) else { return };
        let follow = w.follow.take();
        let number = w.world;
        if let Some(f) = follow {
            self.close_live(f.live);
        }
        if self.worlds.contains_key(&number) {
            self.drop_watcher(number, id);
            self.rewatch(number);
        }
        self.watchers.remove(&id);
    }

    /// The audience `id` is to be in at world `number`: its scope's, made and seeded from the world as it stands for a
    /// staff scope that has none.
    fn audience_of(&mut self, number: i32, id: WatcherId) -> Result<usize, Failed> {
        let audience = self.watchers[&id].audience.clone();
        let clock = self.clock.clone();
        let world = self.worlds.get_mut(&number).expect("a world");
        if let Some(a) = world.audience(&audience) {
            return Ok(a);
        }
        if let ViewScope::Staff(_) = audience {
            let mut pool = ScopedPool::new(audience.clone(), clock);
            pool.rebuild(&world.world, &mut self.ids)?;
            world.audiences.push((audience, Audience { pool, watchers: Vec::new() }));
            return Ok(world.audiences.len() - 1);
        }
        Err(Failed(format!("no audience of {audience:?}")))
    }

    /// Takes `id` out of its audience at world `number`; a staff scope's audience goes with its last viewer.
    fn drop_watcher(&mut self, number: i32, id: WatcherId) {
        let w = &self.watchers[&id];
        let world = self.worlds.get_mut(&number).expect("a world");
        if let Some(own) = &w.own {
            for name in own.names() {
                if let Some(of) = world.owners.get_mut(name) {
                    of.retain(|x| *x != id);
                    if of.is_empty() {
                        world.owners.remove(name);
                    }
                }
            }
        }
        let Some(a) = world.audience(&w.audience) else { return };
        world.audiences[a].1.watchers.retain(|x| *x != id);
        if world.audiences[a].0.is_staff() && world.audiences[a].1.watchers.is_empty() {
            world.audiences.remove(a);
        }
    }

    fn inspect(&mut self, id: WatcherId, key: i64, name: Option<String>) {
        let Some(w) = self.watchers.get(&id) else { return };
        let number = w.world;
        let Some(world) = self.worlds.get_mut(&number) else { return };
        let a = world.audience(&w.audience).filter(|&a| world.audiences[a].1.watchers.contains(&id));
        let feed_key = match a {
            None => -1,
            Some(a) => match &name {
                Some(n) => {
                    if w.own.as_ref().is_some_and(|o| o.owns(Some(n))) {
                        world.world.player_named(n)
                    } else {
                        -1
                    }
                }
                None => {
                    if key < 0 {
                        -1
                    } else {
                        world.audiences[a].1.pool.feed_key("players", key)
                    }
                }
            },
        };
        let row = if feed_key < 0 { None } else { world.world.row("players", feed_key) };
        let allowed = row.is_some_and(|r| w.scope.details(r));
        let w = self.watchers.get_mut(&id).expect("a viewer");
        w.inspected = if allowed { feed_key } else { -1 };
        w.inspected_as = if allowed { key } else { -1 };
        w.inspected_name = if allowed { name.clone() } else { None };
        self.probed(id);
        self.rewatch(number);
        let asked = key >= 0 || name.is_some();
        let w = &self.watchers[&id];
        let signed_in = w.own.is_some() || w.audience != self.anonymous;
        let world = &self.worlds[&number].world;
        if asked && signed_in && (!allowed || !world.takes_watch()) {
            // None will come: the page drops what it holds open for them. The anonymous are told nothing.
            let mut o = vec![("world", Value::Int(i64::from(number))), ("key", Value::Int(key))];
            if let Some(n) = &name {
                o.push(("name", Value::str(n.as_str())));
            }
            o.push(("none", Value::Bool(true)));
            w.out.event("details", &Value::object(o).to_json());
            return;
        }
        let d = if allowed { world.details(feed_key) } else { None };
        if let Some(d) = d
            && w.inspected == feed_key
        {
            w.out.event("details", &details_event(number, key, name.as_deref(), d));
        }
    }

    fn peek(&mut self, id: WatcherId, key: i64) {
        let Some(w) = self.watchers.get(&id) else { return };
        let number = w.world;
        let Some(world) = self.worlds.get(&number) else { return };
        let a = world.audience(&w.audience).filter(|&a| world.audiences[a].1.watchers.contains(&id));
        let feed_key = match a {
            Some(a) if key >= 0 => world.audiences[a].1.pool.feed_key("players", key),
            _ => -1,
        };
        let row = if feed_key < 0 { None } else { world.world.row("players", feed_key) };
        let allowed = row.is_some_and(|r| w.scope.details(r));
        let now = if allowed { feed_key } else { -1 };
        if w.peeked == now {
            return;
        }
        let w = self.watchers.get_mut(&id).expect("a viewer");
        w.peeked = now;
        w.peeked_as = if allowed { key } else { -1 };
        self.probed(id);
        self.rewatch(number);
        let world = &self.worlds[&number].world;
        let w = &self.watchers[&id];
        if allowed
            && let Some(d) = world.details(feed_key)
            && w.peeked == feed_key
        {
            w.out.event("details", &details_event(number, key, None, d));
        }
    }

    fn follow(&mut self, id: WatcherId, name: Option<&str>, group: i64) {
        let worlds: BTreeSet<i32> = self.worlds.keys().copied().collect();
        let Some(w) = self.watchers.get_mut(&id) else { return };
        let now = name.map(|n| Follow {
            name: n.to_string(),
            live: CharacterLive::new(worlds, n, group),
            sent: None,
            absent_sent: false,
        });
        let followed = now.is_some();
        let was = std::mem::replace(&mut w.follow, now);
        if followed {
            self.following.insert(id);
        } else {
            self.following.remove(&id);
        }
        if let Some(f) = was {
            self.close_live(f.live);
        }
        if followed {
            self.send_follow(id);
        }
    }

    fn send_follow(&mut self, id: WatcherId) {
        let Some(mut f) = self.watchers.get_mut(&id).and_then(|w| w.follow.take()) else { return };
        let now = self.character_now(&mut f.live);
        let w = self.watchers.get_mut(&id).expect("a viewer");
        let mut o = vec![("name", Value::str(f.name.as_str()))];
        let send = match now {
            None => {
                f.sent = None;
                if f.absent_sent {
                    false
                } else {
                    f.absent_sent = true;
                    o.push(("absent", Value::Bool(true)));
                    true
                }
            }
            Some(now) => match &f.sent {
                None => {
                    f.absent_sent = false;
                    o.push(("f", Value::Object(now.clone())));
                    f.sent = Some(now);
                    true
                }
                Some(sent) => {
                    let mut changed = Vec::new();
                    for (k, v) in &now {
                        if sent.iter().find(|(x, _)| x == k).map(|(_, s)| s) != Some(v) {
                            changed.push((k.clone(), v.clone()));
                        }
                    }
                    let gone: Vec<Value> = sent
                        .iter()
                        .filter(|(k, _)| !now.iter().any(|(x, _)| x == k))
                        .map(|(k, _)| Value::str(k.as_str()))
                        .collect();
                    f.sent = Some(now);
                    if changed.is_empty() && gone.is_empty() {
                        false
                    } else {
                        o.push(("u", Value::Object(changed)));
                        o.push(("r", Value::Array(gone)));
                        true
                    }
                }
            },
        };
        if send {
            w.out.event("character", &Value::object(o).to_json());
        }
        w.follow = Some(f);
    }

    fn probe(&mut self, number: i32, key: i64) -> Probe {
        self.next += 1;
        let p = Probe { id: self.next, world: number, key };
        if let Some(w) = self.worlds.get_mut(&number) {
            w.probes.push((p.id, key));
            self.rewatch(number);
        }
        p
    }

    fn close_probe(&mut self, p: Probe) {
        if let Some(w) = self.worlds.get_mut(&p.world)
            && let Some(i) = w.probes.iter().position(|(id, _)| *id == p.id)
        {
            w.probes.remove(i);
            self.rewatch(p.world);
        }
    }

    /// Asks world `number`'s feed for the players its viewers are sent the details of, then those their pointers rest
    /// on, at most [`WATCH_MAX`].
    fn rewatch(&mut self, number: i32) {
        let Some(world) = self.worlds.get_mut(&number) else { return };
        let mut keys = BTreeSet::new();
        let mut peeks = BTreeSet::new();
        for (_, key) in &world.probes {
            if keys.len() < WATCH_MAX {
                keys.insert(*key);
            }
        }
        for (_, a) in &world.audiences {
            for id in &a.watchers {
                let w = &self.watchers[id];
                if w.inspected >= 0 && keys.len() < WATCH_MAX {
                    keys.insert(w.inspected);
                }
                if w.peeked >= 0 {
                    peeks.insert(w.peeked);
                }
            }
        }
        for k in peeks {
            if keys.len() >= WATCH_MAX {
                break;
            }
            keys.insert(k);
        }
        world.world.watch(&keys);
    }

    /// Sends each viewer inspecting a player of `details`, or with its pointer on one, its record, while its scope
    /// still lets it.
    fn send_details(&self, number: i32, details: &[PlayerDetails]) {
        let world = &self.worlds[&number];
        for (_, a) in &world.audiences {
            for id in &a.watchers {
                let w = &self.watchers[id];
                for d in details {
                    if !d.gone() && d.inventory.is_none() {
                        continue;
                    }
                    if (w.inspected != d.key && w.peeked != d.key) || w.world != number {
                        continue;
                    }
                    let inspected = w.inspected == d.key;
                    let name = if inspected { w.inspected_name.as_deref() } else { None };
                    if d.gone() {
                        let key = if inspected { w.inspected_as } else { w.peeked_as };
                        w.out.event("details", &details_event(number, key, name, d));
                        continue;
                    }
                    let row = world.world.row("players", d.key);
                    let key = if name.is_some() { -1 } else { a.pool.key("players", d.key) };
                    if let Some(row) = row
                        && (key >= 0 || name.is_some())
                        && w.scope.details(row)
                    {
                        w.out.event("details", &details_event(number, key, name, d));
                    }
                }
            }
        }
    }

    /// Stops sending each viewer what a player it inspects or points at holds once its scope keeps that from it.
    fn forget_withheld(&mut self, number: i32) {
        let mut changed = false;
        let probing: Vec<WatcherId> = self.probing.iter().copied().collect();
        for id in probing {
            let world = &self.worlds[&number].world;
            let w = self.watchers.get_mut(&id).expect("a viewer");
            if w.world != number {
                continue;
            }
            let withheld = |key: i64| world.row("players", key).is_some_and(|r| !w.scope.details(r));
            let (drop_inspected, drop_peeked) =
                (w.inspected >= 0 && withheld(w.inspected), w.peeked >= 0 && withheld(w.peeked));
            if drop_inspected {
                w.inspected = -1;
                w.inspected_as = -1;
                w.inspected_name = None;
                changed = true;
            }
            if drop_peeked {
                w.peeked = -1;
                w.peeked_as = -1;
                changed = true;
            }
            self.probed(id);
        }
        if changed {
            self.rewatch(number);
        }
    }

    /// Files `id` among the probing or not, as it stands.
    fn probed(&mut self, id: WatcherId) {
        let w = &self.watchers[&id];
        if w.inspected >= 0 || w.peeked >= 0 {
            self.probing.insert(id);
        } else {
            self.probing.remove(&id);
        }
    }

    fn published(&mut self, number: i32, change: &Change) -> Result<(), Failed> {
        if !self.worlds.contains_key(&number) {
            return Ok(());
        }
        // Only a player's row moving can withhold its details.
        if change.emptied || !change.keys("players").is_empty() {
            self.forget_withheld(number);
        }
        if !change.details.is_empty() {
            self.send_details(number, &change.details);
        }
        if let Some(last) = change.chat.last() {
            self.worlds.get_mut(&number).expect("a world").published = last.seq;
        }
        // A bubble's records, by its tile and kind: the server sends some a player at a time.
        let mut bubbles: Vec<PlacedBubbles> = Vec::new();
        for b in &change.bubbles {
            let k = (b.x, b.z, b.kind);
            match bubbles.iter_mut().find(|(x, _)| *x == k) {
                Some((_, v)) => v.push(*b),
                None => bubbles.push((k, vec![*b])),
            }
        }
        let mut a = 0;
        while a < self.worlds[&number].audiences.len() {
            let sent = self.audience_frames(number, a, change, &bubbles);
            match sent {
                Err(e) => self.restart(number, a, &e),
                Ok(None) => {}
                Ok(Some((viewers, frames))) => {
                    for (id, f) in viewers.iter().zip(frames) {
                        if let Some(f) = f {
                            let w = &self.watchers[id];
                            if w.world == number {
                                w.out.frame(&f);
                            }
                        }
                    }
                }
            }
            a += 1;
        }
        let anonymous = self.anonymous.clone();
        if let Some(open) = self.worlds[&number].audience(&anonymous) {
            self.own_chat(number, change, open)?;
        }
        self.own_moves(number, change);
        Ok(())
    }

    /// Audience `a`'s delta of `change` and the frame each of its viewers is sent; none when it has no viewers.
    #[allow(clippy::type_complexity)]
    fn audience_frames(
        &mut self,
        number: i32,
        a: usize,
        change: &Change,
        bubbles: &[PlacedBubbles],
    ) -> Result<Option<(Vec<WatcherId>, Vec<Option<Arc<[u8]>>>)>, Failed> {
        let world = self.worlds.get_mut(&number).expect("a world");
        let audience = &mut world.audiences[a].1;
        let delta = audience.pool.delta(&world.world, change, &mut self.ids)?;
        if audience.watchers.is_empty() {
            return Ok(None);
        }
        let viewers = audience.watchers.clone();
        let frames = self.frames(number, a, change, delta.as_ref(), bubbles, &viewers)?;
        Ok(Some((viewers, frames)))
    }

    /// The frame of `change` each of `viewers`, audience `a`'s, is sent, none for none, by the chat it hears: viewers
    /// who hear the same lines, marked alike, share one.
    fn frames(
        &self,
        number: i32,
        a: usize,
        change: &Change,
        delta: Option<&Delta>,
        bubbles: &[PlacedBubbles],
        viewers: &[WatcherId],
    ) -> Result<Vec<Option<Arc<[u8]>>>, Failed> {
        let world = &self.worlds[&number];
        let fw = &world.world;
        let pool = &world.audiences[a].1.pool;
        let mut out = vec![None; viewers.len()];
        let seen: Vec<Bubble> = bubbles.iter().filter_map(|(_, records)| pool.scope().bubble(records)).collect();
        let ticks = pool.scope().ticks(&change.ticks);
        let memory = pool.scope().memory(&change.memory);
        let shots = shots(pool, &change.projectiles);
        let rows = delta.is_some() || !seen.is_empty() || !shots.is_empty() || !ticks.is_empty() || !memory.is_empty();
        if !rows && change.chat.is_empty() {
            return Ok(out);
        }
        let mut by_marks: HashMap<Vec<i64>, Arc<[u8]>> = HashMap::new();
        let mut last: Option<&ViewScope> = None;
        let mut last_frame: Option<Arc<[u8]>> = None;
        for (v, id) in viewers.iter().enumerate() {
            let w = &self.watchers[id];
            // A viewer that owns characters hears its own lines in frames of their own, so it shares its audience's
            // frames whole.
            let hearing = if w.own.is_some() { pool.scope() } else { &w.scope };
            if last != Some(hearing) {
                last = Some(hearing);
                let mut lines = Vec::new();
                let mut marks = Vec::new();
                for line in &change.chat {
                    if hearing.hears(line, sender(fw, line).map(|r| &**r)) {
                        lines.push(as_heard(line, pool));
                        marks.push(line.seq * 2 + i64::from(hearing.distant(line)));
                    }
                }
                if !rows && lines.is_empty() {
                    last_frame = None;
                } else if let Some(f) = by_marks.get(&marks) {
                    last_frame = Some(f.clone());
                } else {
                    let chat: Vec<world_wire::Chat> =
                        lines.iter().zip(&marks).map(|(l, m)| chat(l, m & 1 != 0)).collect();
                    let empty = Vec::new();
                    let f = frame(fw, false, delta.unwrap_or(&empty), pool, &chat, &seen, &shots, &ticks, &memory)?;
                    by_marks.insert(marks, f.clone());
                    last_frame = Some(f);
                }
            }
            out[v] = last_frame.clone();
        }
        Ok(out)
    }

    /// Sends each viewer that owns characters the lines of `change` that reach one of them and that the anonymous
    /// audience does not hear, in a frame of their own after the audience's.
    fn own_chat(&self, number: i32, change: &Change, open: usize) -> Result<(), Failed> {
        let world = &self.worlds[&number];
        let by_name = &world.owners;
        if change.chat.is_empty() || by_name.is_empty() {
            return Ok(());
        }
        let pool = &world.audiences[open].1.pool;
        let mut lines: Vec<(WatcherId, Vec<world_wire::Chat>)> = Vec::new();
        for line in &change.chat {
            if self.anonymous.hears(line, sender(&world.world, line).map(|r| &**r)) {
                continue;
            }
            let mut reached: Vec<WatcherId> = Vec::new();
            let mut reach = |of: Option<&Vec<WatcherId>>| {
                for id in of.into_iter().flatten() {
                    if !reached.contains(id) {
                        reached.push(*id);
                    }
                }
            };
            reach(by_name.get(&chat_line::name(&line.from)));
            for h in line.hearers.iter() {
                reach(by_name.get(h));
            }
            if reached.is_empty() {
                continue;
            }
            let c = chat(&as_heard(line, pool), false);
            for id in reached {
                match lines.iter_mut().find(|(x, _)| *x == id) {
                    Some((_, l)) => l.push(c.clone()),
                    None => lines.push((id, vec![c.clone()])),
                }
            }
        }
        for (id, l) in lines {
            let f: Arc<[u8]> =
                world_wire::try_tick(world.world.tick().max(0), false, &[], &l, None, &[], &[], &[], &[])
                    .map_err(Failed)?
                    .into();
            let w = &self.watchers[&id];
            if w.world == number {
                w.out.frame(&f);
            }
        }
        Ok(())
    }

    /// Sends each viewer that owns characters the event `own` when one of them came, went or crossed into another cell
    /// in `change`.
    fn own_moves(&mut self, number: i32, change: &Change) {
        let world = self.worlds.get_mut(&number).expect("a world");
        if world.owners.is_empty() {
            return;
        }
        let players = change.keys("players");
        if players.is_empty() && !change.emptied && !change.full {
            return;
        }
        let mut due: Vec<WatcherId> = Vec::new();
        let add = |of: &Vec<WatcherId>, due: &mut Vec<WatcherId>| {
            for id in of {
                if !due.contains(id) {
                    due.push(*id);
                }
            }
        };
        let mut any_gone = change.emptied || change.full;
        for k in players.iter() {
            match world.world.row("players", k) {
                None => any_gone = true,
                Some(r) => {
                    if row::NAME < r.len()
                        && let Some(n) = r.str(row::NAME)
                        && let Some(of) = world.owners.get(&chat_line::name(n))
                    {
                        add(of, &mut due);
                    }
                }
            }
        }
        if any_gone {
            for of in world.owners.values() {
                add(of, &mut due);
            }
        }
        for id in due {
            if self.watchers[&id].world == number {
                self.send_own(number, id);
            }
        }
    }

    /// Sends `id`, a viewer that owns characters, the event `own` when what it shows changed since it was last sent:
    /// `{"world", "characters": [{"name", "x", "z"}]}`, each of its characters in the world.
    fn send_own(&mut self, number: i32, id: WatcherId) {
        let Some(own) = self.watchers[&id].own.clone() else { return };
        let world = &mut self.worlds.get_mut(&number).expect("a world").world;
        let keys: Vec<Option<i64>> = {
            let by_name = world.players_by_name();
            own.names().iter().map(|n| by_name.get(n).copied()).collect()
        };
        let mut now = BTreeMap::new();
        let mut shown = Vec::new();
        for (name, key) in own.names().iter().zip(keys) {
            let Some(r) = key.and_then(|k| world.row("players", k)) else { continue };
            let (Some(x), Some(z)) = (r.long(row::X), r.long(row::Z)) else { continue };
            now.insert(name.clone(), (x.div_euclid(OWN_CELL), z.div_euclid(OWN_CELL)));
            shown.push(Value::object(vec![
                ("name", r.str(row::NAME).map_or(Value::Null, Value::str)),
                ("x", Value::Int(x)),
                ("z", Value::Int(z)),
            ]));
        }
        let w = self.watchers.get_mut(&id).expect("a viewer");
        if w.own_sent.as_ref() == Some(&now) {
            return;
        }
        w.own_sent = Some(now);
        // Java writes an immutable two-entry map, whose order a JVM picks at its start: "world" first here.
        w.out.event(
            "own",
            &Value::object(vec![("world", Value::Int(i64::from(number))), ("characters", Value::Array(shown))])
                .to_json(),
        );
    }

    /// After a frame of audience `a` failed partway: its viewers are ended (`503`), and its pool takes the world anew.
    fn restart(&mut self, number: i32, a: usize, e: &Failed) {
        let world = self.worlds.get_mut(&number).expect("a world");
        let viewers = std::mem::take(&mut world.audiences[a].1.watchers);
        (self.log)(&format!(
            "world {number}: a frame for its {} viewer(s) of one audience failed; ending them to be seeded afresh: {e}",
            viewers.len()
        ));
        for id in &viewers {
            self.watchers[id].out.end(503, "the map is being made again");
        }
        let world = self.worlds.get_mut(&number).expect("a world");
        let audience = &mut world.audiences[a].1;
        if let Err(again) = audience.pool.rebuild(&world.world, &mut self.ids) {
            (self.log)(&format!(
                "world {number}: the audience's rows could not be taken anew; it starts from none: {again}"
            ));
            audience.pool.forget();
        }
    }

    /// The follows to send again once world `number` changed: each viewer's whose character's worlds hold it.
    fn follows_after(&mut self, number: i32) {
        let following: Vec<WatcherId> = self.following.iter().copied().collect();
        for id in following {
            let watches =
                self.watchers.get(&id).and_then(|w| w.follow.as_ref()).is_some_and(|f| f.live.watches(number));
            if watches {
                self.send_follow(id);
            }
        }
    }

    fn broadcast_worlds(&self) {
        let mut lists: Vec<(ViewScope, String)> = Vec::new();
        let other = self.world_list(&self.anonymous).to_json();
        for w in self.watchers.values() {
            let a = &w.audience;
            if matches!(a, ViewScope::Everything | ViewScope::Staff(_)) {
                let list = match lists.iter().find(|(s, _)| s == a) {
                    Some((_, l)) => l.clone(),
                    None => {
                        let l = self.world_list(a).to_json();
                        lists.push((a.clone(), l.clone()));
                        l
                    }
                };
                w.out.event("worlds", &list);
            } else {
                w.out.event("worlds", &other);
            }
        }
    }

    /// Each world `scope` lists, as it lists it.
    fn world_list(&self, scope: &ViewScope) -> Value {
        Value::Array(self.worlds.values().filter_map(|w| scope.listing(&w.world)).collect())
    }

    // ---- CharacterLive's side ----

    fn close_live(&mut self, mut live: CharacterLive) {
        self.reprobe(&mut live, None);
    }

    fn reprobe(&mut self, live: &mut CharacterLive, at: Option<(i32, i64)>) {
        if let Some(p) = live.probe
            && Some((p.world, p.key)) != at
        {
            self.close_probe(p);
            live.probe = None;
        }
        if live.probe.is_none()
            && let Some((w, key)) = at
        {
            live.probe = Some(self.probe(w, key));
        }
    }

    /// `CharacterLive.now`: what the feed shows of the character now; none while none of the worlds shows it. Its
    /// details are asked of the feed from the first call on.
    fn character_now(&mut self, live: &mut CharacterLive) -> Option<Vec<(String, Value)>> {
        let mut at: Option<(i32, i64)> = None;
        if let Some(p) = live.probe
            && self.worlds.get(&p.world).is_some_and(|w| live.named(&w.world, p.key))
        {
            at = Some((p.world, p.key));
        } else {
            for (n, w) in &self.worlds {
                if live.worlds.contains(n) {
                    let k = w.world.player_named(&live.name);
                    if k >= 0 {
                        at = Some((*n, k));
                        break;
                    }
                }
            }
        }
        let row = at.and_then(|(n, k)| self.worlds[&n].world.row("players", k).cloned());
        let (Some((number, key)), Some(row)) = (at, row) else {
            self.reprobe(live, None);
            return None;
        };
        if live.scope.hides(&row) {
            self.reprobe(live, None);
            return None;
        }
        self.reprobe(live, Some((number, key)));
        let num = |col: usize| row.long(col).unwrap_or(0);
        let z = num(row::Z);
        let mut o: Vec<(String, Value)> = vec![
            ("world".into(), Value::Int(i64::from(number))),
            ("x".into(), Value::Int(num(row::X))),
            ("y".into(), Value::Int(z % FLOOR_ROWS)),
            ("floor".into(), Value::Int(z / FLOOR_ROWS)),
            ("hp".into(), Value::Int(num(row::HP))),
            ("maxHp".into(), Value::Int(num(row::MAX_HP))),
            ("combat".into(), Value::Int(num(row::COMBAT))),
            ("inCombat".into(), Value::Bool(row.long(row::IN_COMBAT).is_some_and(|n| n != 0))),
        ];
        let d = self.worlds[&number].world.details(key).filter(|d| !d.gone());
        let held = |h: &Option<Vec<Held>>| {
            h.as_ref().map_or(Value::Null, |h| {
                Value::Array(
                    h.iter()
                        .map(|h| {
                            Value::object(vec![
                                ("item", Value::Int(h.id)),
                                ("amount", Value::Int(h.amount)),
                                ("noted", Value::Bool(h.bits & world_wire::HELD_NOTED != 0)),
                                ("worn", Value::Bool(h.bits & world_wire::HELD_WIELDED != 0)),
                            ])
                        })
                        .collect(),
                )
            })
        };
        o.push(("inventory".into(), d.map_or(Value::Null, |d| held(&d.inventory))));
        o.push(("bank".into(), d.map_or(Value::Null, |d| held(&d.bank))));
        o.push((
            "skills".into(),
            d.and_then(|d| d.skills.as_ref()).map_or(Value::Null, |s| {
                Value::Array(
                    s.iter()
                        .map(|k| {
                            Value::object(vec![
                                ("current", Value::Int(k.current)),
                                ("max", Value::Int(k.max)),
                                ("experience", Value::Int(k.xp / 4)),
                            ])
                        })
                        .collect(),
                )
            }),
        ));
        o.push((
            "quests".into(),
            d.and_then(|d| d.quests.as_ref()).map_or(Value::Null, |q| {
                Value::Array(
                    q.iter()
                        .map(|q| Value::object(vec![("id", Value::Int(q.id)), ("stage", Value::Int(q.stage))]))
                        .collect(),
                )
            }),
        ));
        o.push(("cache".into(), d.and_then(|d| d.cache.as_ref()).map_or(Value::Null, |c| cache(c))));
        o.push(("fatigue".into(), d.and_then(|d| d.fatigue).map_or(Value::Null, Value::Int)));
        o.push((
            "equipment".into(),
            d.and_then(|d| d.equipment.as_ref()).map_or(Value::Null, |w| {
                Value::Array(
                    w.iter()
                        .map(|w| {
                            Value::object(vec![
                                ("slot", Value::Int(w.slot)),
                                ("item", Value::Int(w.id)),
                                ("amount", Value::Int(w.amount)),
                                ("noted", Value::Bool(w.bits & world_wire::HELD_NOTED != 0)),
                            ])
                        })
                        .collect(),
                )
            }),
        ));
        Some(o)
    }
}

/// The cache by key (`TreeMap`: UTF-16 order), each value as its string.
fn cache(cache: &[(String, CacheValue)]) -> Value {
    let mut entries: Vec<&(String, CacheValue)> = cache.iter().collect();
    entries.sort_by(|a, b| fastrsc_java::string::compare_to(&a.0, &b.0).cmp(&0));
    Value::Array(
        entries
            .into_iter()
            .map(|(k, v)| {
                let (kind, value) = match v {
                    CacheValue::Int(n) => ("int", n.to_string()),
                    CacheValue::Bool(b) => ("boolean", b.to_string()),
                    CacheValue::Long(n) => ("long", n.to_string()),
                    CacheValue::Str(s) => ("string", s.clone()),
                };
                Value::object(vec![
                    ("key", Value::str(k.as_str())),
                    ("type", Value::str(kind)),
                    ("value", Value::str(value)),
                ])
            })
            .collect(),
    )
}

/// `CharacterLive.java`: a character online on one of a realm's worlds as the world's feed shows it, for the staff
/// character page, seen as a [`StaffScope`] of its group that reads characters would show it. Found by name in
/// whichever of the worlds shows it, so a logout, a login and a hop are followed.
pub struct CharacterLive {
    worlds: BTreeSet<i32>,
    name: String,
    scope: StaffScope,
    probe: Option<Probe>,
}

impl CharacterLive {
    fn new(worlds: BTreeSet<i32>, name: &str, group: i64) -> CharacterLive {
        CharacterLive {
            worlds,
            name: name.to_string(),
            scope: StaffScope { group, chat: false, pms: false, details: true },
            probe: None,
        }
    }

    /// Whether a frame of world `number` may change what it gives.
    pub fn watches(&self, number: i32) -> bool {
        self.worlds.contains(&number)
    }

    fn named(&self, w: &FeedWorld, key: i64) -> bool {
        w.row("players", key).is_some_and(|r| {
            row::NAME < r.len()
                && r.str(row::NAME).is_some_and(|n| fastrsc_java::string::equals_ignore_case(n, &self.name))
        })
    }
}

/// `writeValueAsString` of an event's name.
pub fn event_name(event: &str) -> String {
    quote(event)
}
