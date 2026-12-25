//! `FeedWorld.java`: one world as its feed's frames left it: every row of each class by key, the last [`CHAT_KEPT`]
//! chat lines, the live ticks timed and the memory read over the last [`TIMES_KEPT_MS`], and the world's name and tick
//! from its `hello`. The frames are the world feed's, binary ([`crate::world_wire`]) or JSON. Java guards it by its
//! monitor; here its owner does ([`crate::map_hub::MapHub`] holds it under the hub's lock).
//!
//! The mobs' walks the website's cards step (`MobGait`, a world made [`FeedWorld::walking`]) come with the `walks`
//! feature: a world's map hub makes its worlds without them.

use crate::chat_line::{self, ChatLine};
use crate::json::Node;
use crate::row::{self, Cell, Row};
use crate::world_wire::{
    self, Bubble, CacheValue, ClassDelta, Details, Frame, Held, Hello, Memory, PlayerDetails, Projectile, QuestStage,
    Skill, Tick, TickTime, Worn,
};
use fastrsc_java::LinkedHashMap;
use std::collections::{HashMap, HashSet, VecDeque};
use std::fmt;
use std::sync::Arc;

/// Whether `now` holds a hit, line or bubble that `before` has not.
#[cfg(feature = "walks")]
fn new_events(before: &Row, now: &Row) -> bool {
    [row::DMG_TICK, row::MSG_TICK, row::BUBBLE_TICK]
        .into_iter()
        .any(|col| !now.at(col).is_null() && before.at(col) != now.at(col))
}

/// The classes a feed carries, in the order it sends them.
pub const CLASSES: [&str; 5] = ["players", "npcs", "ground", "objects", "walls"];

/// The flags' bit saying the row's line over its head was said for it by the server or a plugin, not typed.
pub const DIALOGUE: i64 = 8;
/// The flags' bits of a player who opted out of the public map, and of invisible staff.
pub const OPTED_OUT: i64 = 2;
pub const HIDDEN_STAFF: i64 = 4;
/// The flags' bit saying the row's [`DIALOGUE`] line holds the name of a player in the world.
pub const NAMED: i64 = 16;
/// The flags' bit saying a ground item shows to every player (GroundItem.java:147-166 at 273e630b6).
pub const PUBLIC_ITEM: i64 = 32;
/// The flags' bit staff are sent on a ground item without [`PUBLIC_ITEM`]: the service's, never the feed's.
pub const PRIVATE_ITEM: i64 = 64;

/// How long the game's client shows a hit splat (1 s) and a line over a head or a bubble (3 s)
/// (PacketHandler.java:2644, mudclient.java:6808, 397 at 273e630b6).
pub const SPLAT_SHOWN_MS: i64 = 1_000;
pub const LINE_SHOWN_MS: i64 = 3_000;
pub const BUBBLE_SHOWN_MS: i64 = 3_000;
/// How long the game's client draws a mob's hits bar after a hit (PacketHandler.java:2686, mudclient.java:6795-6806 at
/// 273e630b6).
pub const BAR_SHOWN_MS: i64 = 4_000;

pub const CHAT_KEPT: usize = 500;
/// How far back the ticks timed and the memory read are kept, for a new viewer's graph.
pub const TIMES_KEPT_MS: i64 = 90_000;
/// The tick the times are kept by for a feed whose hello does not say: authentic's.
pub const DEFAULT_TICK_MS: i64 = 640;
/// How long the teleport bubbles and projectiles of the frames read are kept (mudclient.java:12329-12341,
/// 11971-11983 at 273e630b6).
pub const EVENTS_KEPT_MS: i64 = 1_100;

/// One class's keys a change touched, in the order Java's set of them iterates.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct KeySet {
    order: Vec<i64>,
    set: HashSet<i64>,
}

impl KeySet {
    /// The keys in `order`, each once.
    pub fn of(order: impl IntoIterator<Item = i64>) -> KeySet {
        let mut k = KeySet::default();
        for key in order {
            if k.set.insert(key) {
                k.order.push(key);
            }
        }
        k
    }

    /// The keys as Java's `HashSet<Long>` of them iterates, built by adding `keys` in turn.
    pub fn java_hash_set(keys: impl IntoIterator<Item = i64>) -> KeySet {
        let mut s = fastrsc_java::HashSet::new();
        for key in keys {
            s.add(key);
        }
        KeySet::of(s.iter().copied().collect::<Vec<_>>())
    }

    pub fn contains(&self, key: i64) -> bool {
        self.set.contains(&key)
    }

    pub fn iter(&self) -> impl Iterator<Item = i64> + '_ {
        self.order.iter().copied()
    }

    pub fn len(&self) -> usize {
        self.order.len()
    }

    pub fn is_empty(&self) -> bool {
        self.order.is_empty()
    }
}

/// `FeedWorld.Change`: what a frame changed: each class's keys whose rows are new, changed or gone (in the order a
/// class came), the keys among them whose row may be another mob's (`renewed`), the chat lines it brought, the
/// teleport bubbles, ticks timed, memory read, details and projectiles. `emptied`: the world holds no row now;
/// `full`: a full snapshot.
#[derive(Clone, Debug, Default)]
pub struct Change {
    pub keys: Vec<(&'static str, KeySet)>,
    pub renewed: Vec<(&'static str, KeySet)>,
    pub chat: Vec<ChatLine>,
    pub emptied: bool,
    pub full: bool,
    pub bubbles: Vec<Bubble>,
    pub ticks: Vec<TickTime>,
    pub memory: Vec<Memory>,
    pub details: Vec<PlayerDetails>,
    pub projectiles: Vec<Projectile>,
}

static NO_KEYS: std::sync::LazyLock<KeySet> = std::sync::LazyLock::new(KeySet::default);

impl Change {
    /// Whether it changed nothing: a full snapshot never is.
    pub fn empty(&self) -> bool {
        self.keys.is_empty()
            && self.chat.is_empty()
            && self.bubbles.is_empty()
            && self.ticks.is_empty()
            && self.memory.is_empty()
            && self.details.is_empty()
            && self.projectiles.is_empty()
            && !self.emptied
            && !self.full
    }

    /// The keys of `cls` it touched; none for none.
    pub fn keys(&self, cls: &str) -> &KeySet {
        self.keys.iter().find(|(c, _)| *c == cls).map_or(&NO_KEYS, |(_, k)| k)
    }

    /// The keys of `cls` whose row may be another mob's than the one it held before.
    pub fn renewed_keys(&self, cls: &str) -> &KeySet {
        self.renewed.iter().find(|(c, _)| *c == cls).map_or(&NO_KEYS, |(_, k)| k)
    }

    /// Whether `key`'s row of `cls` is another mob's than the one it held before this frame.
    pub fn renewed(&self, cls: &str, key: i64) -> bool {
        self.renewed_keys(cls).contains(key)
    }

    fn details_only(details: Vec<PlayerDetails>) -> Change {
        Change { details, ..Change::default() }
    }
}

/// `FeedWorld.BadFrame`: a frame that does not read as the feed's format.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BadFrame(pub String);

impl fmt::Display for BadFrame {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for BadFrame {}

/// `FeedWorld.UnknownFormat`'s message: a feed of a format this service does not read.
pub fn unknown_format(format: i64) -> BadFrame {
    BadFrame(format!(
        "the feed's frames are of format {format}; this map service reads format {} only, so it reads none of them: \
         run the map service and the worlds of one build",
        world_wire::FORMAT
    ))
}

fn bad<T>(why: impl Into<String>) -> Result<T, BadFrame> {
    Err(BadFrame(why.into()))
}

/// A class's rows, frozen, in the order they came, and by key.
#[derive(Default)]
struct Rows {
    order: LinkedHashMap<i64, Arc<Row>>,
}

impl Rows {
    fn get(&self, key: i64) -> Option<&Arc<Row>> {
        self.order.peek(&key)
    }

    fn contains_key(&self, key: i64) -> bool {
        self.order.peek(&key).is_some()
    }

    fn put(&mut self, key: i64, row: Arc<Row>) -> Option<Arc<Row>> {
        self.order.put(key, row)
    }

    fn remove(&mut self, key: i64) -> Option<Arc<Row>> {
        self.order.remove(&key)
    }

    fn clear(&mut self) {
        self.order.clear();
    }

    fn len(&self) -> usize {
        self.order.len()
    }

    fn keys(&self) -> impl Iterator<Item = i64> + '_ {
        self.order.keys().copied()
    }

    fn entries(&self) -> impl Iterator<Item = (i64, &Arc<Row>)> + '_ {
        self.order.iter().map(|(k, v)| (*k, v))
    }
}

/// `FeedWorld.Seen`: a one-off event of a frame, the frame's tick and when it was read.
#[derive(Clone, Debug, PartialEq)]
pub struct Seen<T> {
    pub event: T,
    pub tick: i64,
    pub read_ms: i64,
}

/// Who asks the feed for the details of the players [`FeedWorld::watch`] names.
pub type Asker = Arc<dyn Fn(&[i64]) + Send + Sync>;

/// A tile's world units, as the game client counts them.
pub const TILE_UNITS: i32 = 128;

/// A mob's walk (`MobGait`), the tick since which the public's client has held it, before which it was sent none of the
/// mob's hits, lines and bubbles, and its hits bar's steps of 30 as of its last hit, the only time the client learns
/// its hits (mudclient.java:6603, 6803; PacketHandler.java:1916, 2686), -1 for none.
#[cfg(feature = "walks")]
struct Walk {
    gait: fastrsc_client_render::render::mob_gait::MobGait,
    since: i64,
    hit_tick: Option<i64>,
    hit_bar: i32,
    x: i32,
    z: i32,
    /// When the frame that last sent it to another tile was read; `i64::MIN` for none.
    moved_ms: i64,
}

/// `FeedWorld.Walked`: a player's or NPC's walk as the public's game client has it at a moment
/// ([`FeedWorld::gait`]): `gait` stepped to then, `since` the tick from which the client was sent the mob's hits,
/// lines and bubbles, `hit_bar` its hits bar's steps of 30 as of its last hit, -1 for none, and `moved_ms` when the
/// frame that last sent it to another tile was read, `i64::MIN` for none.
#[cfg(feature = "walks")]
#[derive(Clone, Debug)]
pub struct Walked {
    pub gait: fastrsc_client_render::render::mob_gait::MobGait,
    pub since: i64,
    pub hit_bar: i32,
    pub moved_ms: i64,
}

pub struct FeedWorld {
    number: i32,
    /// The players' and NPCs' walks as the public's game client steps them, by key: each row the public is sent, as
    /// its frames are read, a mob new to the public placed where it first shows. None for a world that does not step
    /// them.
    #[cfg(feature = "walks")]
    gaits: Option<[HashMap<i64, Walk>; 2]>,
    rows: Vec<Rows>,
    /// What watched players hold, by their keys: each one's last record, while its player is in the world.
    details: HashMap<i64, PlayerDetails>,
    /// Every record the feed sent of a player whose row is there, with what the ones after it left out filled in.
    held: HashMap<i64, PlayerDetails>,
    chat: VecDeque<ChatLine>,
    name: Option<String>,
    realm: Option<String>,
    interval: i32,
    tick_ms: i32,
    tick: i64,
    ticks_kept: VecDeque<TickTime>,
    memory_kept: VecDeque<Memory>,
    seq: i64,
    live: bool,
    heard: bool,
    /// The last few seconds' tick frames: each one's tick and when it was read, oldest first.
    arrivals: VecDeque<(i64, i64)>,
    recent_bubbles: VecDeque<Seen<Bubble>>,
    recent_shots: VecDeque<Seen<Projectile>>,
    asker: Option<Asker>,
    /// The keys [`FeedWorld::watch`] last named, ascending (`Set.copyOf`'s iteration is unordered; the asker is told
    /// them sorted).
    watched: Vec<i64>,
    takes_watch: bool,
    /// The players' keys by their folded names, made once a frame.
    by_name: Option<HashMap<String, i64>>,
}

fn class_index(cls: &str) -> usize {
    match cls {
        "players" => 0,
        "npcs" => 1,
        "ground" => 2,
        "objects" => 3,
        "walls" => 4,
        _ => panic!("no class {cls}"),
    }
}

impl FeedWorld {
    pub fn new(number: i32) -> FeedWorld {
        FeedWorld {
            number,
            #[cfg(feature = "walks")]
            gaits: None,
            rows: CLASSES.iter().map(|_| Rows::default()).collect(),
            details: HashMap::new(),
            held: HashMap::new(),
            chat: VecDeque::new(),
            name: None,
            realm: None,
            interval: 1,
            tick_ms: 0,
            tick: -1,
            ticks_kept: VecDeque::new(),
            memory_kept: VecDeque::new(),
            seq: 0,
            live: false,
            heard: false,
            arrivals: VecDeque::new(),
            recent_bubbles: VecDeque::new(),
            recent_shots: VecDeque::new(),
            asker: None,
            watched: Vec::new(),
            takes_watch: true,
            by_name: None,
        }
    }

    /// `new FeedWorld(number)`: a world whose mobs' walks are stepped ([`FeedWorld::gait`]).
    #[cfg(feature = "walks")]
    pub fn walking(number: i32) -> FeedWorld {
        FeedWorld { gaits: Some([HashMap::new(), HashMap::new()]), ..FeedWorld::new(number) }
    }

    pub fn number(&self) -> i32 {
        self.number
    }

    /// Asks the feed for the details of the players at `keys`, and no others; the details kept of a player no longer
    /// watched go.
    pub fn watch(&mut self, keys: &std::collections::BTreeSet<i64>) {
        let now: Vec<i64> = keys.iter().copied().collect();
        if now == self.watched {
            return;
        }
        self.watched = now;
        let watched = &self.watched;
        self.details.retain(|k, _| watched.binary_search(k).is_ok());
        if let Some(a) = &self.asker {
            a(&self.watched);
        }
    }

    pub fn takes_watch(&self) -> bool {
        self.takes_watch
    }

    /// Sets whether the feed read takes a watch.
    pub fn set_takes_watch(&mut self, takes: bool) {
        self.takes_watch = takes;
    }

    /// The keys [`FeedWorld::watch`] last named, ascending.
    pub fn watched(&self) -> &[i64] {
        &self.watched
    }

    /// Has `asker` told the feed each set of keys [`FeedWorld::watch`] names from now on.
    pub fn ask_with(&mut self, asker: Asker) {
        self.asker = Some(asker);
    }

    /// One frame of the binary feed; a `hello` naming another world, or a frame out of order, fails.
    pub fn apply(&mut self, frame: &Frame, now_ms: i64) -> Result<Change, BadFrame> {
        self.by_name = None;
        match frame {
            Frame::Hello(h) => self.hello(h),
            Frame::Tick(t) => self.apply_tick(t, now_ms),
            Frame::Details(d) => self.details_frame(d),
        }
    }

    /// One frame of the JSON feed.
    pub fn apply_json(&mut self, frame: &Node, now_ms: i64) -> Result<Change, BadFrame> {
        let f = parse(frame)?;
        self.apply(&f, now_ms)
    }

    fn details_frame(&mut self, d: &Details) -> Result<Change, BadFrame> {
        if !self.live {
            return bad("details before the full snapshot");
        }
        let mut kept = Vec::new();
        for r in &d.players {
            let mut p = r.clone();
            if p.gone() {
                self.details.remove(&p.key);
                self.held.remove(&p.key);
                kept.push(p);
            } else if self.rows[0].contains_key(p.key) {
                let was = self.held.get(&p.key);
                if was.is_none() && (p.inventory.is_none() || p.bank.is_none()) {
                    continue;
                }
                if let Some(was) = was
                    && p.parts() != world_wire::DETAILS_ALL
                {
                    p = PlayerDetails {
                        key: p.key,
                        name: p.name.clone(),
                        inventory: p.inventory.clone().or_else(|| was.inventory.clone()),
                        bank: p.bank.clone().or_else(|| was.bank.clone()),
                        skills: p.skills.clone().or_else(|| was.skills.clone()),
                        quests: p.quests.clone().or_else(|| was.quests.clone()),
                        cache: p.cache.clone().or_else(|| was.cache.clone()),
                        fatigue: p.fatigue.or(was.fatigue),
                        equipment: p.equipment.clone().or_else(|| was.equipment.clone()),
                    };
                }
                self.held.insert(p.key, p.clone());
                if self.watched.binary_search(&p.key).is_ok() {
                    self.details.insert(p.key, p.clone());
                }
                kept.push(if r.inventory.is_some() || r.bank.is_some() {
                    p
                } else {
                    PlayerDetails { inventory: None, bank: None, ..p }
                });
            }
        }
        Ok(if kept.is_empty() { Change::default() } else { Change::details_only(kept) })
    }

    /// The last details the feed sent of the player at `key`; none for none, or a player since gone or renewed.
    pub fn details(&self, key: i64) -> Option<&PlayerDetails> {
        self.details.get(&key)
    }

    fn hello(&mut self, h: &Hello) -> Result<Change, BadFrame> {
        if h.world != self.number {
            return bad(format!("the feed is world {}'s, not {}'s", h.world, self.number));
        }
        self.name = Some(h.name.clone().unwrap_or_else(|| self.number.to_string()));
        self.realm = Some(h.realm.clone().unwrap_or_default());
        self.interval = h.interval;
        self.tick_ms = if h.tick_ms > 0 { h.tick_ms } else { 0 };
        Ok(Change::default())
    }

    fn apply_tick(&mut self, t: &Tick, now_ms: i64) -> Result<Change, BadFrame> {
        if self.name.is_none() {
            return bad("a tick before the hello");
        }
        let full = t.full;
        if !full && !self.live {
            return bad("a delta before the full snapshot");
        }
        validate(t)?;
        let classes: Vec<Option<(Vec<Row>, &ClassDelta)>> = CLASSES
            .iter()
            .map(|cls| {
                t.class(cls)
                    .map(|c| Ok::<_, BadFrame>((c.u.iter().map(|r| checked(r)).collect::<Result<Vec<_>, _>>()?, c)))
                    .transpose()
            })
            .collect::<Result<_, _>>()?;
        self.live = true;
        self.heard = true;
        self.tick = t.tick;
        self.keep_times(t);
        // Never before the last frame's, should the clock step back.
        let read = self.arrivals.back().map_or(now_ms, |a| now_ms.max(a.1));
        self.arrivals.push_back((self.tick, read));
        while self.arrivals.len() > 1 && read - self.arrivals[0].1 > BAR_SHOWN_MS + 1_000 {
            self.arrivals.pop_front();
        }
        let mut keys = Vec::new();
        let mut renewed = Vec::new();
        #[cfg(feature = "walks")]
        let mut befores: [HashMap<i64, Arc<Row>>; 2] = [HashMap::new(), HashMap::new()];
        for (ci, cls) in CLASSES.iter().enumerate() {
            let pool = &mut self.rows[ci];
            let mut touched = fastrsc_java::HashSet::new();
            let mut others = fastrsc_java::HashSet::new();
            let mut before: HashSet<i64> = HashSet::new();
            if full {
                for k in pool.keys() {
                    touched.add(k);
                    before.insert(k);
                }
                #[cfg(feature = "walks")]
                if self.gaits.is_some() && ci < 2 {
                    befores[ci] = pool.entries().map(|(k, r)| (k, Arc::clone(r))).collect();
                }
                pool.clear();
            }
            let Some((u, c)) = &classes[ci] else { continue };
            for r in u {
                let key = r.num(row::KEY);
                let was = pool.put(key, Arc::new(r.clone()));
                if full {
                    if before.contains(&key) {
                        others.add(key);
                    }
                } else if was.is_some() {
                    others.add(key);
                }
                touched.add(key);
            }
            for patch in &c.p {
                let Some(Cell::Long(key)) = patch.first() else {
                    return bad(format!("{cls} patch without a key: {}", row::list_string(patch)));
                };
                let Some(was) = pool.get(*key) else {
                    return bad(format!("{cls} patch of {key}, which the world has not"));
                };
                let mut now = (**was).clone();
                let mut i = 1;
                while i + 1 < patch.len() {
                    let col = match &patch[i] {
                        Cell::Long(col) if *col >= 1 && (*col as u64) < row::WIDTH as u64 => *col as usize,
                        other => return bad(format!("{cls} patch of column {other}")),
                    };
                    if now.len() <= col {
                        now.resize(col + 1);
                    }
                    now.set(col, patch[i + 1].clone());
                    i += 2;
                }
                pool.put(*key, Arc::new(now));
                touched.add(*key);
            }
            for &key in &c.r {
                pool.remove(key);
                touched.add(key);
            }
            if !touched.is_empty() {
                keys.push((*cls, KeySet::of(touched.iter().copied().collect::<Vec<_>>())));
            }
            if !others.is_empty() {
                renewed.push((*cls, KeySet::of(others.iter().copied().collect::<Vec<_>>())));
            }
        }
        #[cfg(feature = "walks")]
        if self.gaits.is_some() {
            self.walk(0, &keys, &renewed, &befores[0], full, read);
            self.walk(1, &keys, &renewed, &befores[1], full, read);
        }
        // A record is its login's: another mob at the key, or none, holds nothing the record says.
        let players = &self.rows[0];
        let renewed_players = renewed.iter().find(|(c, _)| *c == "players").map(|(_, k)| k);
        let stays = |k: &i64| players.contains_key(*k) && !renewed_players.is_some_and(|r| r.contains(*k));
        self.details.retain(|k, _| stays(k));
        self.held.retain(|k, _| stays(k));
        let mut lines = Vec::new();
        for c in &t.chat {
            self.seq += 1;
            let line = ChatLine::new(
                self.seq,
                self.tick,
                now_ms,
                &c.kind,
                &c.from,
                c.index,
                c.to.as_deref(),
                &c.text,
                self.hearers(&c.heard),
                self.invisible_group(c.index),
            );
            lines.push(line.clone());
            self.chat.push_back(line);
            while self.chat.len() > CHAT_KEPT {
                self.chat.pop_front();
            }
        }
        for b in &t.bubbles {
            self.recent_bubbles.push_back(Seen { event: *b, tick: t.tick, read_ms: read });
        }
        for p in &t.projectiles {
            self.recent_shots.push_back(Seen { event: *p, tick: t.tick, read_ms: read });
        }
        while self.recent_bubbles.front().is_some_and(|b| read - b.read_ms > EVENTS_KEPT_MS) {
            self.recent_bubbles.pop_front();
        }
        while self.recent_shots.front().is_some_and(|b| read - b.read_ms > EVENTS_KEPT_MS) {
            self.recent_shots.pop_front();
        }
        Ok(Change {
            keys,
            renewed,
            chat: lines,
            emptied: false,
            full,
            bubbles: t.bubbles.clone(),
            ticks: t.ticks.clone(),
            memory: t.memory.clone(),
            details: Vec::new(),
            projectiles: t.projectiles.clone(),
        })
    }

    /// The teleport bubbles of the frames read in the last [`EVENTS_KEPT_MS`], oldest first.
    pub fn recent_bubbles(&self) -> Vec<Seen<Bubble>> {
        self.recent_bubbles.iter().cloned().collect()
    }

    /// The projectiles of the frames read in the last [`EVENTS_KEPT_MS`], oldest first.
    pub fn recent_projectiles(&self) -> Vec<Seen<Projectile>> {
        self.recent_shots.iter().cloned().collect()
    }

    /// When the first frame read of the last few seconds' that was at tick `at` or after it was read; none for a tick
    /// before them or after the last.
    pub fn read_at(&self, at: i64) -> Option<i64> {
        let first = self.arrivals.front()?;
        if at < first.0 - i64::from(self.interval) {
            return None;
        }
        self.arrivals.iter().find(|a| a.0 >= at).map(|a| a.1)
    }

    /// The group of the speaker at `index` when its row marks it invisible staff; else -1. A speaker whose row the
    /// frame took away is taken for invisible staff of the most senior group.
    fn invisible_group(&self, index: i64) -> i64 {
        if index < 0 {
            return -1;
        }
        let Some(speaker) = self.rows[0].get(index) else { return crate::view_scope::OWNER };
        match speaker.long(row::FLAGS) {
            Some(f) if f & HIDDEN_STAFF != 0 => speaker.long(row::AMOUNT).unwrap_or(crate::view_scope::OWNER),
            _ => -1,
        }
    }

    /// The folded names of the players whose game clients were sent the line, as the frame left the rows
    /// (GameStateUpdater.java:629-654, 1331-1366, World.java:1085-1106, Clan.java:151-158 at 273e630b6).
    fn hearers(&self, heard: &[i64]) -> Vec<String> {
        heard
            .iter()
            .filter_map(|&key| self.rows[0].get(key).and_then(|p| p.str(row::NAME)).map(chat_line::name))
            .collect()
    }

    /// The frame's ticks timed and memory read kept, and those older than [`TIMES_KEPT_MS`] let go.
    fn keep_times(&mut self, t: &Tick) {
        self.ticks_kept.extend(t.ticks.iter().cloned());
        self.memory_kept.extend(t.memory.iter().cloned());
        let oldest =
            self.tick - TIMES_KEPT_MS / (if self.tick_ms > 0 { i64::from(self.tick_ms) } else { DEFAULT_TICK_MS });
        while self.ticks_kept.front().is_some_and(|r| r.tick < oldest) {
            self.ticks_kept.pop_front();
        }
        while self.memory_kept.front().is_some_and(|r| r.tick < oldest) {
            self.memory_kept.pop_front();
        }
    }

    /// The feed went away, or a frame failed partway: every row is gone, the chat kept.
    pub fn lost(&mut self) -> Change {
        self.live = false;
        self.heard = true;
        self.name = None;
        self.by_name = None;
        self.details.clear();
        self.held.clear();
        self.arrivals.clear();
        #[cfg(feature = "walks")]
        if let Some(g) = self.gaits.as_mut() {
            g.iter_mut().for_each(HashMap::clear);
        }
        self.recent_bubbles.clear();
        self.recent_shots.clear();
        self.ticks_kept.clear();
        self.memory_kept.clear();
        let mut keys = Vec::new();
        for (ci, cls) in CLASSES.iter().enumerate() {
            let pool = &mut self.rows[ci];
            if pool.len() > 0 {
                keys.push((*cls, KeySet::java_hash_set(pool.keys().collect::<Vec<_>>())));
                pool.clear();
            }
        }
        Change { keys, emptied: true, ..Change::default() }
    }

    /// Whether something that happened at tick `at` is still shown, `shown_ms` long from when its frame was read, as of
    /// the last frame read.
    pub fn showing(&self, at: i64, shown_ms: i64) -> bool {
        let Some(last) = self.arrivals.back() else { return false };
        let mut read = -1;
        for a in &self.arrivals {
            if a.0 > at {
                break;
            }
            read = a.1;
        }
        read >= 0 && last.1 - read < shown_ms
    }

    /// The frame's word of each player or NPC of class `ci` it touched (`keys`), read at `read`: a mob the public is
    /// not sent (gone, flagged or on a hidden tile) dropped, as the public's client drops it, and a mob new at its key
    /// (`renewed`) placed afresh; the rest sent on to where they stand now, as the client walks a mob it holds to
    /// wherever it is sent next, however far (mudclient.java:2321-2328), a full snapshot's too. A full snapshot's hit,
    /// line or bubble that the row before it (`before`) had not may have come while the mob was hidden: the walk holds
    /// none from before the snapshot (`since`), as `ScopedPool` sends the public none.
    #[cfg(feature = "walks")]
    fn walk(
        &mut self,
        ci: usize,
        keys: &[(&'static str, KeySet)],
        renewed: &[(&'static str, KeySet)],
        before: &HashMap<i64, Arc<Row>>,
        full: bool,
        read: i64,
    ) {
        use fastrsc_client_render::render::mob_gait::MobGait;
        let cls = CLASSES[ci];
        let tick = self.tick;
        let Some(gaits) = self.gaits.as_mut() else { return };
        let walks = &mut gaits[ci];
        let pool = &self.rows[ci];
        let others = if full { None } else { renewed.iter().find(|(c, _)| *c == cls).map(|(_, k)| k) };
        let Some((_, touched)) = keys.iter().find(|(c, _)| *c == cls) else { return };
        for key in touched.iter() {
            let row = pool.get(key);
            if others.is_some_and(|o| o.contains(key)) {
                walks.remove(&key);
            }
            let Some(row) = row.filter(|r| !crate::view_scope::hidden(r)) else {
                walks.remove(&key);
                continue;
            };
            let x = (row.num(row::X) as i32).wrapping_mul(TILE_UNITS).wrapping_add(TILE_UNITS / 2);
            let z = (row.num(row::Z) as i32).wrapping_mul(TILE_UNITS).wrapping_add(TILE_UNITS / 2);
            let dir = match row.long(row::DIR) {
                Some(d) if (0..=9).contains(&d) => d as i32,
                _ => 0,
            };
            let npc = match row.long(row::ID) {
                Some(id) if cls == "npcs" => id as i32,
                _ => -1,
            };
            let w = match walks.entry(key) {
                std::collections::hash_map::Entry::Vacant(v) => v.insert(Walk {
                    gait: MobGait::placed(x, z, dir, npc, read),
                    since: tick,
                    hit_tick: None,
                    hit_bar: -1,
                    x,
                    z,
                    moved_ms: i64::MIN,
                }),
                std::collections::hash_map::Entry::Occupied(o) => {
                    let w = o.into_mut();
                    w.gait.sent(x, z, dir, npc, read);
                    if x != w.x || z != w.z {
                        w.x = x;
                        w.z = z;
                        w.moved_ms = read;
                    }
                    if full && before.get(&key).is_some_and(|was| new_events(was, row)) {
                        w.since = tick;
                    }
                    w
                }
            };
            if let Some(h) = row.long(row::DMG_TICK)
                && w.hit_tick != Some(h)
            {
                w.hit_tick = Some(h);
                w.hit_bar =
                    crate::view_scope::bar_step(row.long(row::HP), row.long(row::MAX_HP)).map_or(-1, |b| b as i32);
            }
        }
    }

    /// Where the public's game client has the player or NPC `key` of `cls` at wall-clock `now_ms`, its walk stepped
    /// on from the last frame read; none for one the public is not sent.
    #[cfg(feature = "walks")]
    pub fn gait(&self, cls: &str, key: i64, now_ms: i64) -> Option<Walked> {
        let ci = match cls {
            "players" => 0,
            "npcs" => 1,
            _ => return None,
        };
        let w = self.gaits.as_ref()?[ci].get(&key)?;
        let mut now = w.gait.copy();
        now.step_to(now_ms);
        Some(Walked { gait: now, since: w.since, hit_bar: w.hit_bar, moved_ms: w.moved_ms })
    }

    /// The row of `key`; none when the class has none.
    pub fn row(&self, cls: &str, key: i64) -> Option<&Arc<Row>> {
        self.rows[class_index(cls)].get(key)
    }

    /// The key of the player row named `name`, ignoring case (`equalsIgnoreCase`); -1 for none.
    pub fn player_named(&self, name: &str) -> i64 {
        for (k, r) in self.rows[0].entries() {
            if let Some(n) = r.str(row::NAME)
                && fastrsc_java::string::equals_ignore_case(n, name)
            {
                return k;
            }
        }
        -1
    }

    /// The key of each player row by its name as [`chat_line::name`] folds it, as of the last frame.
    pub fn players_by_name(&mut self) -> &HashMap<String, i64> {
        if self.by_name.is_none() {
            let mut m = HashMap::new();
            for (k, r) in self.rows[0].entries() {
                if let Some(n) = r.str(row::NAME) {
                    m.entry(chat_line::name(n)).or_insert(k);
                }
            }
            self.by_name = Some(m);
        }
        self.by_name.as_ref().expect("made")
    }

    /// Every key of the class, in the order the rows came.
    pub fn keys(&self, cls: &str) -> Vec<i64> {
        self.rows[class_index(cls)].keys().collect()
    }

    pub fn count(&self, cls: &str) -> usize {
        self.rows[class_index(cls)].len()
    }

    /// How many rows of the class `which` accepts.
    pub fn count_where(&self, cls: &str, which: impl Fn(&Row) -> bool) -> usize {
        self.rows[class_index(cls)].entries().filter(|(_, r)| which(r)).count()
    }

    pub fn chat(&self) -> impl Iterator<Item = &ChatLine> {
        self.chat.iter()
    }

    /// The world's name from its hello; none while no feed is read.
    pub fn name(&self) -> Option<&str> {
        self.name.as_deref()
    }

    pub fn realm(&self) -> Option<&str> {
        self.realm.as_deref()
    }

    /// The game tick's length from the feed's hello, ms; 0 when it does not say.
    pub fn tick_ms(&self) -> i32 {
        self.tick_ms
    }

    pub fn ticks_kept(&self) -> Vec<TickTime> {
        self.ticks_kept.iter().cloned().collect()
    }

    pub fn memory_kept(&self) -> Vec<Memory> {
        self.memory_kept.iter().cloned().collect()
    }

    /// The ticks between the feed's samples, from its hello.
    pub fn interval(&self) -> i32 {
        self.interval
    }

    /// Whether a full snapshot has come since the feed was last lost.
    pub fn live(&self) -> bool {
        self.live
    }

    /// Whether the feed has been heard from since the world was made: a full snapshot read, or the feed lost.
    pub fn heard(&self) -> bool {
        self.heard
    }

    /// The last tick a frame named; -1 before any.
    pub fn tick(&self) -> i64 {
        self.tick
    }
}

/// The key of a row: its first column, a whole number 0 or more.
fn key(row: &[Cell]) -> Result<i64, BadFrame> {
    match row.first() {
        Some(Cell::Long(k)) if *k >= 0 => Ok(*k),
        _ => bad(format!("a row without a key: {}", row::list_string(row))),
    }
}

/// The classes whose id may be -1: live scenery.
fn signed_ids(cls: &str) -> bool {
    cls == "objects" || cls == "walls"
}

fn unsigned_column(col: usize) -> bool {
    matches!(col, row::ID | row::X | row::Z | row::FLAGS)
}

/// Refuses a frame that is not what the world's audiences can be sent, before any of it is applied.
fn validate(t: &Tick) -> Result<(), BadFrame> {
    for cls in CLASSES {
        let Some(c) = t.class(cls) else { continue };
        for r in &c.u {
            if r.len() > row::WIDTH {
                return bad(format!("a row of {} columns", r.len()));
            }
            key(r)?;
            for (col, v) in r.iter().enumerate().skip(1) {
                checked_column(cls, col, v)?;
            }
            if r.len() <= row::Z || r[row::X].is_null() || r[row::Z].is_null() {
                return bad(format!("{cls} row without a place: {}", row::list_string(r)));
            }
        }
        for patch in &c.p {
            if !matches!(patch.first(), Some(Cell::Long(_))) {
                return bad(format!("{cls} patch without a key: {}", row::list_string(patch)));
            }
            let mut i = 1;
            while i + 1 < patch.len() {
                let col = match &patch[i] {
                    Cell::Long(col) if *col >= 1 && (*col as u64) < row::WIDTH as u64 => *col as usize,
                    other => return bad(format!("{cls} patch of column {other}")),
                };
                let v = &patch[i + 1];
                if v.is_null() && (col == row::X || col == row::Z) {
                    return bad(format!("{cls} patch of a place to nothing: {}", row::list_string(patch)));
                }
                checked_column(cls, col, v)?;
                i += 2;
            }
        }
    }
    for line in &t.chat {
        if !world_wire::CHAT_KINDS.contains(&line.kind.as_str()) {
            return bad(format!("a chat line of no known kind: {}", line.kind));
        }
    }
    for b in &t.bubbles {
        if b.x < 0 || b.z < 0 || b.kind < 0 || b.flags < 0 || b.about_x < 0 || b.about_z < 0 {
            return bad(format!("a bubble out of range: {b:?}"));
        }
    }
    for r in &t.ticks {
        if r.tick < 0 || r.tick > t.tick || r.micros < 0 || r.late_micros < 0 || r.allocated_kib < -1 || r.players < -1
        {
            return bad(format!("a tick timed out of range: {r:?}"));
        }
    }
    for m in &t.memory {
        if m.tick < 0
            || m.tick > t.tick
            || m.used_kib < 0
            || m.committed_kib < 0
            || m.collections < 0
            || m.paused_ms < 0
            || m.last_pause_ms < -1
        {
            return bad(format!("memory read out of range: {m:?}"));
        }
    }
    Ok(())
}

fn checked_column(cls: &str, col: usize, v: &Cell) -> Result<(), BadFrame> {
    let n = match v {
        Cell::Null => return Ok(()),
        Cell::Str(s) => {
            if !Row::string_column(col) {
                return bad(format!("{} of {s}", row::COLUMNS[col]));
            }
            if col == row::WORN && !worn_token(s) {
                return bad(format!("worn items of {s}"));
            }
            return Ok(());
        }
        Cell::Long(n) => *n,
    };
    if Row::string_column(col) {
        return bad(format!("{} of {n}", row::COLUMNS[col]));
    }
    if unsigned_column(col) && n < (if col == row::ID && signed_ids(cls) { -1 } else { 0 }) {
        return bad(format!("{} below 0: {n}", row::COLUMNS[col]));
    }
    Ok(())
}

/// Whether `token` is worn items as the wire writes them: "slot:id:amount" entries, comma separated
/// (`\d+:\d+:\d+(,\d+:\d+:\d+)*`, `\d` ASCII digits), at most `MAX_WORN` of them, no number past 18 digits.
pub fn worn_token(token: &str) -> bool {
    let entries: Vec<&str> = token.split(',').collect();
    for e in &entries {
        let parts: Vec<&str> = e.split(':').collect();
        if parts.len() != 3 || parts.iter().any(|n| n.is_empty() || !n.bytes().all(|b| b.is_ascii_digit())) {
            return false;
        }
    }
    if entries.len() as i64 > world_wire::MAX_WORN {
        return false;
    }
    entries.iter().all(|e| e.split(':').all(|n| n.len() <= 18))
}

/// A row checked and frozen.
fn checked(row: &[Cell]) -> Result<Row, BadFrame> {
    if row.len() > row::WIDTH {
        return bad(format!("a row of {} columns", row.len()));
    }
    Ok(Row::of(row))
}

/// A JSON feed frame as the binary one it stands for; a `hello` naming other columns fails.
pub fn parse(frame: &Node) -> Result<Frame, BadFrame> {
    let ne = |e: crate::json::NodeError| BadFrame(e.0);
    let event = frame.path("e").as_string_or("");
    let d = frame.path("d");
    match event.as_str() {
        "hello" => {
            let mut columns = Vec::new();
            for c in d.path("columns").elements() {
                columns.push(c.as_string().map_err(ne)?);
            }
            if columns.iter().map(String::as_str).ne(row::COLUMNS.iter().copied()) {
                return bad(format!(
                    "the feed's columns are [{}], not [{}]",
                    columns.join(", "),
                    row::COLUMNS.join(", ")
                ));
            }
            Ok(Frame::Hello(Hello {
                world: d.path("world").as_int_or(-1),
                realm: Some(d.path("realm").as_string_or("")),
                name: if d.path("name").is_missing() { None } else { Some(d.path("name").as_string().map_err(ne)?) },
                interval: d.path("interval").as_int_or(1),
                tick_ms: d.path("tickMs").as_int_or(0),
            }))
        }
        "tick" => {
            let mut classes = Vec::new();
            for cls in CLASSES {
                let c = d.path(cls);
                let mut u = Vec::new();
                for r in c.path("u").elements() {
                    u.push(json_row(r)?);
                }
                let mut p = Vec::new();
                for patch in c.path("p").elements() {
                    if !patch.is_array() || patch.size() == 0 {
                        return bad(format!("{cls} patch {}", patch.to_json()));
                    }
                    let mut out = Vec::new();
                    for v in patch.elements() {
                        out.push(value(v)?);
                    }
                    p.push(out);
                }
                let mut r = Vec::new();
                for gone in c.path("r").elements() {
                    r.push(gone.as_long().map_err(ne)?);
                }
                classes.push((cls, ClassDelta { u, p, r }));
            }
            let mut chat = Vec::new();
            for c in d.path("chat").elements() {
                let mut heard = Vec::new();
                for h in c.path("h").elements() {
                    heard.push(h.as_long().map_err(ne)?);
                }
                heard.sort_unstable();
                heard.dedup();
                chat.push(world_wire::Chat {
                    kind: c.path("k").as_string_or(""),
                    from: c.path("f").as_string_or(""),
                    index: match c.get("i") {
                        Some(i) => i64::from(i.as_int().map_err(ne)?),
                        None => -1,
                    },
                    to: if c.has_non_null("t") { Some(c.path("t").as_string().map_err(ne)?) } else { None },
                    text: c.path("m").as_string_or(""),
                    seq: 0,
                    at: 0,
                    distant: false,
                    heard,
                });
            }
            let mut bubbles = Vec::new();
            for b in d.path("bubbles").elements() {
                if !b.is_array() || b.size() != 6 {
                    return bad(format!("a bubble {}", b.to_json()));
                }
                for v in b.elements() {
                    if !v.is_integral_number() || v.as_long().map_err(ne)? < 0 {
                        return bad(format!("a bubble {}", b.to_json()));
                    }
                }
                let n = |i: usize| b.at(i).as_long().map_err(ne);
                bubbles.push(Bubble { x: n(0)?, z: n(1)?, kind: n(2)?, flags: n(3)?, about_x: n(4)?, about_z: n(5)? });
            }
            let mut projectiles = Vec::new();
            for r in d.path("projectiles").elements() {
                let whole = |i: usize| -> Result<bool, BadFrame> {
                    Ok(r.at(i).is_integral_number() && r.at(i).as_long().map_err(ne)? >= 0)
                };
                if !r.is_array()
                    || r.size() != 5
                    || !mob_class(r.at(0))
                    || !mob_class(r.at(2))
                    || !whole(1)?
                    || !whole(3)?
                    || !whole(4)?
                {
                    return bad(format!("a projectile {}", r.to_json()));
                }
                projectiles.push(Projectile {
                    from_npc: r.at(0).as_string().map_err(ne)? == "npcs",
                    from: r.at(1).as_long().map_err(ne)?,
                    to_npc: r.at(2).as_string().map_err(ne)? == "npcs",
                    to: r.at(3).as_long().map_err(ne)?,
                    type_: r.at(4).as_long().map_err(ne)?,
                });
            }
            let mut ticks = Vec::new();
            for r in d.path("ticks").elements() {
                let v = numbers(r, 5, 3, "a tick timed ")?;
                ticks.push(TickTime {
                    tick: v[0],
                    micros: v[1],
                    late_micros: v[2],
                    allocated_kib: v[3],
                    players: v[4],
                });
            }
            let mut memory = Vec::new();
            for m in d.path("memory").elements() {
                let v = numbers(m, 6, 5, "memory read ")?;
                memory.push(Memory {
                    tick: v[0],
                    used_kib: v[1],
                    committed_kib: v[2],
                    collections: v[3],
                    paused_ms: v[4],
                    last_pause_ms: v[5],
                });
            }
            Ok(Frame::Tick(Tick {
                tick: d.path("tick").as_long().map_err(ne)?,
                full: d.path("full").as_boolean_or(false),
                classes,
                chat,
                bubbles,
                ticks,
                memory,
                projectiles,
            }))
        }
        "details" => {
            let mut players = Vec::new();
            for p in d.path("players").elements() {
                if !p.path("key").is_integral_number() || p.path("key").as_long().map_err(ne)? < 0 {
                    return bad(format!("details without a key: {}", p.to_json()));
                }
                let key = p.path("key").as_long().map_err(ne)?;
                let name = p.path("name");
                if name.is_null() || name.is_missing() {
                    players.push(PlayerDetails::of_held(key, None, Some(Vec::new()), Some(Vec::new())));
                } else if !name.is_string() {
                    return bad(format!("details whose name is not a string: {}", p.to_json()));
                } else {
                    let fatigue = p.path("fatigue");
                    if !fatigue.is_missing() && !(fatigue.is_integral_number() && fatigue.as_long().map_err(ne)? >= 0) {
                        return bad(format!("details whose fatigue is not a count: {}", p.to_json()));
                    }
                    players.push(PlayerDetails {
                        key,
                        name: Some(name.as_string().map_err(ne)?),
                        inventory: held(p.path("inv"))?,
                        bank: held(p.path("bank"))?,
                        skills: skills(p.path("skills"))?,
                        quests: quests(p.path("quests"))?,
                        cache: cache(p.path("cache"))?,
                        fatigue: if fatigue.is_missing() { None } else { Some(fatigue.as_long().map_err(ne)?) },
                        equipment: worn(p.path("equipment"))?,
                    });
                }
            }
            Ok(Frame::Details(Details { tick: d.path("tick").as_long().map_err(ne)?, players }))
        }
        _ => bad(format!("no such event: {event}")),
    }
}

fn mob_class(n: &Node) -> bool {
    n.is_string() && matches!(n.as_string_or("").as_str(), "players" | "npcs")
}

fn held(stacks: &Node) -> Result<Option<Vec<Held>>, BadFrame> {
    if stacks.is_missing() {
        return Ok(None);
    }
    if !stacks.is_array() {
        return bad(format!("stacks held {}", stacks.to_json()));
    }
    if stacks.size() > world_wire::MAX_HELD {
        return bad(format!("{} stacks held", stacks.size()));
    }
    let mut out = Vec::new();
    for h in stacks.elements() {
        let v = numbers(h, 3, 3, "a stack held ")?;
        out.push(Held { id: v[0], amount: v[1], bits: v[2] });
    }
    Ok(Some(out))
}

fn skills(skills: &Node) -> Result<Option<Vec<Skill>>, BadFrame> {
    if skills.is_missing() {
        return Ok(None);
    }
    let mut out = Vec::new();
    for k in list(skills, "skills")?.elements() {
        let v = numbers(k, 3, 3, "a skill ")?;
        out.push(Skill { current: v[0], max: v[1], xp: v[2] });
    }
    Ok(Some(out))
}

fn quests(quests: &Node) -> Result<Option<Vec<QuestStage>>, BadFrame> {
    if quests.is_missing() {
        return Ok(None);
    }
    let ne = |e: crate::json::NodeError| BadFrame(e.0);
    let mut out = Vec::new();
    for q in list(quests, "quests")?.elements() {
        if !q.is_array()
            || q.size() != 2
            || !q.at(0).is_integral_number()
            || q.at(0).as_long().map_err(ne)? < 0
            || !q.at(1).is_integral_number()
        {
            return bad(format!("a quest {}", q.to_json()));
        }
        out.push(QuestStage { id: q.at(0).as_long().map_err(ne)?, stage: q.at(1).as_long().map_err(ne)? });
    }
    Ok(Some(out))
}

fn cache(cache: &Node) -> Result<Option<Vec<(String, CacheValue)>>, BadFrame> {
    if cache.is_missing() {
        return Ok(None);
    }
    let ne = |e: crate::json::NodeError| BadFrame(e.0);
    let mut out: Vec<(String, CacheValue)> = Vec::new();
    for e in list(cache, "cache entries")?.elements() {
        if !e.is_array() || e.size() != 3 || !e.at(0).is_string() || !e.at(1).is_integral_number() {
            return bad(format!("a cache entry {}", e.to_json()));
        }
        let v = e.at(2);
        let kind = match e.at(1) {
            Node::Big(s) => {
                if s.starts_with('-') {
                    -1
                } else {
                    4
                }
            }
            k => k.as_long().map_err(ne)?.clamp(-1, 4),
        };
        let value = match kind {
            0 if v.is_int() => Some(CacheValue::Int(v.as_int().map_err(ne)?)),
            1 if v.is_string() => Some(CacheValue::Str(v.as_string().map_err(ne)?)),
            2 if v.is_boolean() => Some(CacheValue::Bool(v.as_boolean_or(false))),
            3 if v.is_int() || v.is_long() => Some(CacheValue::Long(v.as_long().map_err(ne)?)),
            _ => None,
        };
        let k = e.at(0).as_string().map_err(ne)?;
        let Some(value) = value else { return bad(format!("a cache entry {}", e.to_json())) };
        if out.iter().any(|(x, _)| *x == k) {
            return bad(format!("a cache entry {}", e.to_json()));
        }
        out.push((k, value));
    }
    Ok(Some(out))
}

fn worn(worn: &Node) -> Result<Option<Vec<Worn>>, BadFrame> {
    if worn.is_missing() {
        return Ok(None);
    }
    let mut out = Vec::new();
    for w in list(worn, "items worn")?.elements() {
        let v = numbers(w, 4, 4, "an item worn ")?;
        out.push(Worn { slot: v[0], id: v[1], amount: v[2], bits: v[3] });
    }
    Ok(Some(out))
}

fn list<'a>(n: &'a Node, what: &str) -> Result<&'a Node, BadFrame> {
    if !n.is_array() {
        return bad(format!("{what} {}", n.to_json()));
    }
    if n.size() > world_wire::MAX_HELD {
        return bad(format!("{} {what}", n.size()));
    }
    Ok(n)
}

/// A JSON record of `n` whole numbers, each 0 or more, but that those from `nullable_from` on may be null (-1).
fn numbers(r: &Node, n: usize, nullable_from: usize, what: &str) -> Result<Vec<i64>, BadFrame> {
    if !r.is_array() || r.size() != n {
        return bad(format!("{what}{}", r.to_json()));
    }
    let mut out = vec![0; n];
    for (i, o) in out.iter_mut().enumerate() {
        let v = r.at(i);
        if v.is_null() && i >= nullable_from {
            *o = -1;
        } else if v.is_integral_number() && v.as_long().map_err(|e| BadFrame(e.0))? >= 0 {
            *o = v.as_long().map_err(|e| BadFrame(e.0))?;
        } else {
            return bad(format!("{what}{}", r.to_json()));
        }
    }
    Ok(out)
}

fn json_row(r: &Node) -> Result<Vec<Cell>, BadFrame> {
    if !r.is_array() || r.size() > row::WIDTH {
        return bad(format!("a row of {} columns", r.size()));
    }
    r.elements().map(value).collect()
}

fn value(v: &Node) -> Result<Cell, BadFrame> {
    if v.is_null() {
        return Ok(Cell::Null);
    }
    if v.is_integral_number() {
        return v.as_long().map(Cell::Long).map_err(|e| BadFrame(e.0));
    }
    if v.is_string() {
        return Ok(Cell::Str(Arc::from(v.as_string_or("").as_str())));
    }
    bad(format!("a value that is not a whole number, a string or null: {}", v.to_json()))
}
