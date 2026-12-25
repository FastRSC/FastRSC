//! `LiveFeed`: sends every viewer the bots and what they see, as deltas. Each flush sends the bots parked in the
//! [`BotLiveStore`] since the last (`bd`); every third also sends the bots' merged view of the world (`world`, as
//! [`WorldPool`] lays it out), now and then the server's clock (`serverTime`), and each [`LiveOverlay`]'s changes. An
//! anonymous viewer is sent only what the [`AnonymousView`] shows. Flushes run on a thread of the feed's own, every
//! `openrsc.web.flushMs` ms (200 by default), and only while anyone watches.

use std::collections::HashMap;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::{Arc, LazyLock, Mutex, MutexGuard, Weak};
use std::time::Duration;

use fastrsc_map::json::Node;

use crate::dto::BotLiveDto;
use crate::live::{AnonymousView, BotLiveStore, DetailFanout, LiveOverlay, LiveRoster, WorldPool};
use crate::log::{self, Level, Logger};
use crate::obj::{Obj, ToObj, node_equals, node_put};
use crate::sched::Scheduler;
use crate::stream::StreamRegistry;
use crate::stream::topic_hub::now_ms;

static LOG: LazyLock<Logger> = LazyLock::new(|| log::logger("openrsc.livemap.live.LiveFeed"));

/// `openrsc.web.flushMs`'s default.
pub const DEFAULT_FLUSH_MS: i64 = 200;
const WORLD_EVERY: i32 = 3;
const SERVER_TIME_EVERY: i32 = 128;

const TICK: &str = "serverTick";

const EVENTS: [&str; 2] = ["dmg", "projectiles"];

/// A bot as the last `bd` frame left it for an audience: its tree's properties.
pub type Sent = HashMap<String, Vec<(String, Node)>>;

/// What the stream lock guards.
pub struct Streamed {
    sent_all: Sent,
    sent_anon: Sent,
    since_world: i32,
    since_server_time: i32,
}

pub struct LiveFeed {
    me: Weak<LiveFeed>,
    flush_ms: i64,
    flusher: Mutex<Option<Scheduler>>,
    registry: Arc<StreamRegistry>,
    store: Arc<BotLiveStore>,
    detail: Arc<DetailFanout>,
    roster: Arc<dyn LiveRoster>,
    anonymous: Arc<dyn AnonymousView>,
    overlays: Vec<Arc<dyn LiveOverlay>>,
    stream_lock: Mutex<Streamed>,
    world_all: WorldPool,
    world_anon: WorldPool,
}

impl LiveFeed {
    /// `flush_ms` is `openrsc.web.flushMs` ([`DEFAULT_FLUSH_MS`] when unset), at least 20; `overlays` in their order.
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        registry: Arc<StreamRegistry>,
        store: Arc<BotLiveStore>,
        detail: Arc<DetailFanout>,
        roster: Arc<dyn LiveRoster>,
        anonymous: Arc<dyn AnonymousView>,
        overlays: Vec<Arc<dyn LiveOverlay>>,
        flush_ms: Option<i64>,
    ) -> Arc<LiveFeed> {
        Arc::new_cyclic(|me| LiveFeed {
            me: me.clone(),
            flush_ms: flush_ms.unwrap_or(DEFAULT_FLUSH_MS).max(20),
            flusher: Mutex::new(None),
            registry,
            store,
            detail,
            roster,
            anonymous,
            overlays,
            stream_lock: Mutex::new(Streamed {
                sent_all: HashMap::new(),
                sent_anon: HashMap::new(),
                since_world: 0,
                since_server_time: SERVER_TIME_EVERY,
            }),
            world_all: WorldPool::new(),
            world_anon: WorldPool::new(),
        })
    }

    /// Starts the flushes, on `web-batch-flusher`.
    pub fn start(&self) {
        let flusher = Scheduler::new("web-batch-flusher");
        let me = self.me.clone();
        let every = Duration::from_millis(self.flush_ms as u64);
        flusher.with_fixed_delay(every, every, move || {
            if let Some(feed) = me.upgrade() {
                feed.flush();
            }
        });
        *self.flusher.lock().unwrap() = Some(flusher);
    }

    pub fn stop(&self) {
        if let Some(f) = self.flusher.lock().unwrap().take() {
            f.shutdown_now();
        }
    }

    /// One flush, as the flush thread runs it.
    pub fn flush(&self) {
        let ran = catch_unwind(AssertUnwindSafe(|| {
            let mut s = self.stream_lock.lock().unwrap();
            self.flush_batch(&mut s);
            s.since_world += 1;
            if s.since_world >= WORLD_EVERY {
                s.since_world = 0;
                self.flush_world(&mut s);
            }
        }));
        if ran.is_err() {
            LOG(Level::Warn, "stream flush failed", Some("a panic"));
        }
    }

    /// Held while a viewer is seeded and while every delta stream is computed and sent, so a seed is always the base
    /// the next delta was taken against.
    pub(crate) fn stream_lock(&self) -> MutexGuard<'_, Streamed> {
        self.stream_lock.lock().unwrap()
    }

    /// The bot as the last `bd` frame left it for that audience, or none when no delta base is kept for it; under the
    /// stream lock.
    pub(crate) fn sent_bot(s: &Streamed, authed: bool, username: &str) -> Option<Node> {
        let sent = if authed { &s.sent_all } else { &s.sent_anon };
        sent.get(username).map(|p| Node::Object(p.clone()))
    }

    pub(crate) fn world_seed(&self, authed: bool) -> Obj {
        if authed { self.world_all.seed() } else { self.world_anon.seed() }
    }

    fn flush_batch(&self, s: &mut Streamed) {
        self.roster.before_flush(&self.store);
        if !self.registry.has_subscribers() {
            self.store.drain_dirty();
            s.sent_all.clear();
            s.sent_anon.clear();
            return;
        }
        let changed = self.store.drain_dirty();
        if changed.is_empty() {
            return;
        }
        let slim: Vec<BotLiveDto> = changed.iter().map(shared).collect();
        let all = bot_delta(&mut s.sent_all, &slim);
        if self.registry.has_anonymous_subscribers() {
            let anon = bot_delta(&mut s.sent_anon, &self.anonymous_batch(&slim));
            if all.is_some() || anon.is_some() {
                let empty = || Obj::Map(Vec::new());
                self.registry.broadcast_scoped("bd", &all.unwrap_or_else(empty), &anon.unwrap_or_else(empty));
            }
        } else {
            s.sent_anon.clear();
            if let Some(all) = all {
                self.registry.broadcast_authed("bd", &all);
            }
        }
        self.detail.flush(&changed);
    }

    fn anonymous_batch(&self, batch: &[BotLiveDto]) -> Vec<BotLiveDto> {
        batch.iter().filter(|d| self.anonymous.shows(d)).map(BotLiveDto::without_description).collect()
    }

    fn flush_world(&self, s: &mut Streamed) {
        let parked = self.store.all();
        let delta = self.world_all.update(&parked);
        let shown: Vec<BotLiveDto> = parked.iter().filter(|b| self.anonymous.shows(b)).cloned().collect();
        let anon_delta = self.world_anon.update(&shown);
        if delta.is_some() || anon_delta.is_some() {
            if self.registry.has_anonymous_subscribers() {
                let empty = || Obj::Map(Vec::new());
                self.registry.broadcast_scoped(
                    "world",
                    &delta.unwrap_or_else(empty),
                    &anon_delta.unwrap_or_else(empty),
                );
            } else if let Some(delta) = delta {
                self.registry.broadcast_authed("world", &delta);
            }
        }
        let now = now_ms();
        self.broadcast_server_time(s, now);
        for o in &self.overlays {
            o.flush(&self.registry, now);
        }
    }

    fn broadcast_server_time(&self, s: &mut Streamed, now: i64) {
        s.since_server_time += 1;
        if s.since_server_time < SERVER_TIME_EVERY {
            return;
        }
        s.since_server_time = 0;
        self.registry.broadcast("serverTime", &Obj::Long(now));
    }
}

/// `f`: bots new to this audience, whole; `d`: the rest as `username` plus each field that changed since the last
/// frame, null for a field that is gone. `serverTick` rides along with any other change but is no change of its own;
/// an event field goes out every tick it is present, as a repeat is a new event. None when nothing changed.
pub fn bot_delta(sent: &mut Sent, bots: &[BotLiveDto]) -> Option<Obj> {
    let mut full = Vec::new();
    let mut part = Vec::new();
    for dto in bots {
        let Node::Object(cur) = dto.to_obj().to_node() else { unreachable!("a record's tree is an object") };
        let Some(prev) = sent.insert(dto.username.clone(), cur.clone()) else {
            full.push(Obj::Tree(Node::Object(cur)));
            continue;
        };
        let entry = || vec![("username".to_string(), Node::Str(dto.username.clone()))];
        let get = |p: &[(String, Node)], k: &str| p.iter().find(|(n, _)| n == k).map(|(_, v)| v.clone());
        let mut d: Option<Vec<(String, Node)>> = None;
        for (key, value) in &cur {
            if key != TICK
                && (EVENTS.contains(&key.as_str()) || !get(&prev, key).is_some_and(|p| node_equals(value, &p)))
            {
                node_put(d.get_or_insert_with(entry), key, value.clone());
            }
        }
        for (key, _) in &prev {
            if get(&cur, key).is_none() {
                node_put(d.get_or_insert_with(entry), key, Node::Null);
            }
        }
        if let Some(mut d) = d {
            if let Some(tick) = get(&cur, TICK)
                && !get(&prev, TICK).is_some_and(|p| node_equals(&tick, &p))
            {
                node_put(&mut d, TICK, tick);
            }
            part.push(Obj::Tree(Node::Object(d)));
        }
    }
    if full.is_empty() && part.is_empty() {
        return None;
    }
    let mut out = Vec::new();
    if !full.is_empty() {
        out.push(("f".to_string(), Obj::List(full)));
    }
    if !part.is_empty() {
        out.push(("d".to_string(), Obj::List(part)));
    }
    Some(Obj::Map(out))
}

/// The bot as every viewer is sent it: without its entity lists, and without what [`DetailFanout`] sends.
pub fn shared(full: &BotLiveDto) -> BotLiveDto {
    BotLiveDto {
        username: full.username.clone(),
        status: full.status.clone(),
        script_class: full.script_class.clone(),
        task: full.task.clone(),
        server_tick: full.server_tick,
        position: full.position,
        sleeping: full.sleeping,
        in_combat: full.in_combat,
        server_index: full.server_index,
        appearance: full.appearance.clone(),
        dir: full.dir,
        hits: full.hits,
        max_hits: full.max_hits,
        skulled: full.skulled,
        dmg: full.dmg,
        msg: full.msg.clone(),
        msg_tick: full.msg_tick,
        projectiles: full.projectiles.clone(),
        bubble: full.bubble,
        bubble_tick: full.bubble_tick,
        combat_lvl: full.combat_lvl,
        groups: full.groups.clone(),
        ..BotLiveDto::default()
    }
}

/// The bot without the lists of what it sees, which go out through the [`WorldPool`].
pub fn strip_entity_lists(full: &BotLiveDto) -> BotLiveDto {
    if full.npcs.is_none()
        && full.players.is_none()
        && full.objects.is_none()
        && full.wall_objects.is_none()
        && full.ground_items.is_none()
    {
        return full.clone();
    }
    BotLiveDto { npcs: None, players: None, objects: None, wall_objects: None, ground_items: None, ..full.clone() }
}
