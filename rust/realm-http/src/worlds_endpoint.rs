//! `WorldsEndpoint`: what the home page shows of the worlds, as the public map is shown them (`ViewScope.PUBLIC`),
//! read from the worlds the process runs ([`Live`]) at the call:
//!
//! - `GET /api/worlds`: `[{"world", "realm", "name", "live", "players", "full", "tickMs", "tick", "link", "browser",
//!   "pending"}]` in the realms' order, `players` the public's count, `full` whether every player the feed counts,
//!   hidden staff too, fills it ([`WorldCapacity`]), `tickMs` the game tick's length (null when the feed does not
//!   say), `tick` the live ticks timed over the last `FeedWorld.TIMES_KEPT_MS` as `{"p50Ms", "p95Ms"}` (null without
//!   one), `link` the URL of the link of the JVM serving it ([`WorldLinks`]; null for none), which a client keeps one
//!   of for every world sharing it, and `browser` whether the browser client may play it (`site.browser`, over that
//!   link), and `pending` whether its feed is still to be heard from since the service started
//!   (`FeedWorld.heard`), its players unknown rather than none. A world whose feed is not read is `live: false` with
//!   no players and no tick, and not full. Kept by no browser (`no-store`), and by a shared cache for [`SHARED_S`] s
//!   ([`shared_cache`]);
//! - `GET /api/realms/players`: every realm's home card's shot by the realm's key, in the realms' order, one answer
//!   for every caller, each as `{"world", "count", "frame", "view"}`: `world` the realm's busiest live world (the most
//!   players the public count shows, the first on a tie; null while none is live), whose crowds the 3D card shows,
//!   kept while the busiest has no more than [`SWITCH_MARGIN`] times its players and it has some; `count` the
//!   public's count over the realm's live worlds, as `/api/worlds` gives each (null while none is live); `frame` the
//!   realm's 3D card's frame of now ([`RealmCards`]), null while it has no 3D card; `view` where the 3D map shows
//!   that frame (`RealmCard3d.mapView`), as `{"world", "x", "z", "floor", "zoom", "yaw", "pitch"}`, null with no
//!   frame. A realm's answer is made at most once a game tick (the realm's worlds' shortest, [`DEFAULT_TICK_MS`] while
//!   none says) for every caller, and kept by no browser (`no-store`): a browser that may keep it makes each request
//!   for it wait for the one still loading it. A shared cache keeps it [`SHARED_S`] s ([`shared_cache`]), the cards'
//!   poll.
//!
//! A realm's `RealmShot`, which the cards take ([`WorldsEndpoint::shot`]), is made here, its land the realm's
//! ([`crate::live::Realm::land`]).

use std::collections::HashMap;
use std::sync::{Arc, Mutex, OnceLock, PoisonError};
use std::time::Instant;

use fastrsc_http::shared_cache;
use fastrsc_http::{Body, Entity, Failure, Reply, Site};
use fastrsc_java::number;
use fastrsc_map::feed_world::FeedWorld;
use fastrsc_map::json::Value;
use fastrsc_map::row::{Cell, X, Z};
use fastrsc_map::view_scope::ViewScope;
use fastrsc_map::world_wire::TickTime;

use crate::live::{Live, Realm, Realms};
use crate::realm_cards::{MapView, RealmCards};
use crate::realm_shot::{Land, RealmShot};

/// Upstream's game tick (ServerConfiguration.java:408), for a realm none of whose feeds says its own.
pub const DEFAULT_TICK_MS: i32 = 640;
/// How many times the shown world's players the realm's busiest needs to take the shot from it.
pub const SWITCH_MARGIN: f64 = 1.10;
/// How long a shared cache keeps either answer.
pub const SHARED_S: i32 = 1;

/// The realm's world the shot shows ([`busiest`]; none while none is live), where its players stand that the public
/// map shows (`x, z` pairs), and the public's count over every live world of the realm.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Seen {
    pub world: Option<i32>,
    pub at: Vec<i64>,
    pub count: Option<i32>,
}

pub struct WorldsEndpoint {
    realms: Arc<Realms>,
    live: Arc<dyn Live>,
    /// Each realm's answer as last made, and when (ns): shared by every caller until a tick has passed.
    answers: Mutex<HashMap<String, (i64, Value)>>,
    /// Each realm's world its shot last showed.
    shown: Mutex<HashMap<String, i32>>,
    /// The 3D cards, asked for at each answer: they ask this for the worlds.
    cards: OnceLock<Arc<dyn RealmCards>>,
    started: Instant,
    /// What each realm's shot draws its places by.
    random: Box<dyn Fn() -> fastrsc_java::SplittableRandom + Send + Sync>,
}

impl WorldsEndpoint {
    pub fn new(realms: Arc<Realms>, live: Arc<dyn Live>) -> WorldsEndpoint {
        WorldsEndpoint {
            realms,
            live,
            answers: Mutex::new(HashMap::new()),
            shown: Mutex::new(HashMap::new()),
            cards: OnceLock::new(),
            started: Instant::now(),
            random: Box::new(fastrsc_java::SplittableRandom::new_default),
        }
    }

    /// The shots' places drawn by what `random` makes, in place of a generator seeded at random.
    pub fn with_random(
        mut self,
        random: Box<dyn Fn() -> fastrsc_java::SplittableRandom + Send + Sync>,
    ) -> WorldsEndpoint {
        self.random = random;
        self
    }

    /// The cards this asks for frames and views, once they are made.
    pub fn cards_made(&self, cards: Arc<dyn RealmCards>) {
        let _ = self.cards.set(cards);
    }

    /// A new shot of the realm, its land read from its bake's public ground-floor terrain.
    pub fn shot(&self, realm: &str) -> RealmShot {
        let mut land = None;
        if let Some(dir) = self.realms.realm(realm).and_then(|r| r.bake_dir.as_deref())
            && let Ok(tree) = fastrsc_map_bake::baked_tree::BakedTree::open(dir)
        {
            let floor =
                fastrsc_map_bake::baked_tree::floor_file(0, ".png", Some(fastrsc_map_bake::baked_tree::PUBLIC_SET));
            if let Some(png) = tree.file(&floor) {
                land = Land::of(&png);
            }
        }
        RealmShot::new(realm, land, (self.random)())
    }

    /// The routes, in the class's order.
    pub fn routes(self: &Arc<Self>, site: &mut Site) -> Result<(), String> {
        let me = Arc::clone(self);
        site.route(&["GET"], &["/api/worlds"], move |_, _| me.worlds())?;
        let me = Arc::clone(self);
        site.route(&["GET"], &["/api/realms/players"], move |_, _| me.players())
    }

    /// An empty list, of a process that names no world, is kept by no shared cache either.
    fn worlds(&self) -> Result<Reply, Failure> {
        let listing = self.listing();
        let mut e = Entity::new(200).header("Cache-Control", "no-store");
        if !listing.is_empty() {
            e = e.header(shared_cache::HEADER, &shared_cache::keep(SHARED_S));
        }
        Ok(Reply::Entity(e.body(Body::Json(Value::Array(listing).to_json()))))
    }

    /// The `/api/worlds` answer now.
    pub fn listing(&self) -> Vec<Value> {
        let play = self.realms.browser;
        let mut out = Vec::new();
        for r in &self.realms.realms {
            for &a in &r.worlds {
                // Read before the world's rows, whose lock it does not need.
                let link = self.link(a);
                let mut o = None;
                self.live.world(a, &mut |w| o = Some(self.entry(r, a, Some(w), play, link.clone())));
                out.push(o.unwrap_or_else(|| self.entry(r, a, None, play, link.clone())));
            }
        }
        out
    }

    /// World `a`'s entry, of `fw` its rows where the process runs it, `link` its link.
    fn entry(&self, r: &Realm, a: i32, fw: Option<&FeedWorld>, play: bool, link: Option<String>) -> Value {
        let live = fw.as_ref().is_some_and(|w| w.live());
        let listing = if live { fw.as_ref().and_then(|w| ViewScope::Public.listing(w)) } else { None };
        let field = |k: &str| listing.as_ref().and_then(|l| l.get(k)).cloned();
        let tick_ms = fw.as_ref().map_or(0, |w| w.tick_ms());
        let o = vec![
            ("world", Value::Int(i64::from(a))),
            ("realm", Value::str(r.key.as_str())),
            ("name", field("name").unwrap_or_else(|| Value::str(a.to_string()))),
            ("live", Value::Bool(live)),
            ("players", if live { field("players").unwrap_or(Value::Null) } else { Value::Null }),
            ("full", Value::Bool(live && fw.as_ref().is_some_and(|w| full(w, self.realms.capacity.full_at(&r.key))))),
            ("tickMs", if fw.is_some() && tick_ms > 0 { Value::Int(i64::from(tick_ms)) } else { Value::Null }),
            ("tick", if live { tick(&fw.as_ref().expect("live").ticks_kept()) } else { Value::Null }),
            ("link", link.clone().map_or(Value::Null, Value::Str)),
            ("browser", Value::Bool(play && link.is_some())),
            ("pending", Value::Bool(fw.as_ref().is_some_and(|w| !w.heard()))),
        ];
        Value::object(o)
    }

    /// World `number`'s link URL; none for none.
    pub fn link(&self, number: i32) -> Option<String> {
        self.live.link(number)
    }

    /// A card that fails its view fails the request, as its exception leaves the handler.
    fn players(&self) -> Result<Reply, Failure> {
        let body = self.realm_players().map_err(|_| Failure::Thrown(500))?;
        Ok(Reply::Entity(
            Entity::new(200)
                .header("Cache-Control", "no-store")
                .header(shared_cache::HEADER, &shared_cache::keep(SHARED_S))
                .body(Body::Json(body.to_json())),
        ))
    }

    /// The `/api/realms/players` answer now; the failure of a realm's card's view ([`RealmCards::map_view`]).
    pub fn realm_players(&self) -> Result<Value, String> {
        let mut out = Vec::new();
        for r in &self.realms.realms {
            out.push((r.key.clone(), self.answer(r)?));
        }
        Ok(Value::Object(out))
    }

    /// The realm's answer, made again once its tick has passed since the last; a failed one is not kept.
    fn answer(&self, realm: &Realm) -> Result<Value, String> {
        let mut tick_ms = i32::MAX;
        for &a in &realm.worlds {
            self.live.world(a, &mut |w| {
                let t = w.tick_ms();
                if t > 0 {
                    tick_ms = tick_ms.min(t);
                }
            });
        }
        let ttl = i64::from(if tick_ms == i32::MAX { DEFAULT_TICK_MS } else { tick_ms }) * 1_000_000;
        let now = self.started.elapsed().as_nanos() as i64;
        let mut answers = self.answers.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some((at, body)) = answers.get(&realm.key)
            && now - at < ttl
        {
            return Ok(body.clone());
        }
        let body = self.body(realm)?;
        answers.insert(realm.key.clone(), (now, body.clone()));
        Ok(body)
    }

    fn body(&self, realm: &Realm) -> Result<Value, String> {
        let seen = self.seen(realm);
        let cards = self.cards.get();
        let frame = cards.and_then(|c| c.frame_now(&realm.key));
        let v = match (cards, frame) {
            (Some(c), Some(f)) => c.map_view(&realm.key, f)?,
            _ => None,
        };
        Ok(Value::object(vec![
            ("world", seen.world.map_or(Value::Null, |w| Value::Int(i64::from(w)))),
            ("count", seen.count.map_or(Value::Null, |c| Value::Int(i64::from(c)))),
            ("frame", frame.map_or(Value::Null, Value::Int)),
            ("view", v.map_or(Value::Null, view)),
        ]))
    }

    /// Where the realm's shot looks now: its busiest live world, as the shot's answer takes it, and that world's
    /// players.
    pub fn seen(&self, realm: &Realm) -> Seen {
        let mut worlds = Vec::new();
        let mut players = Vec::new();
        let mut count: Option<i32> = None;
        for &a in &realm.worlds {
            let mut n = None;
            self.live.world(a, &mut |fw| {
                if fw.live() {
                    n = Some(match ViewScope::Public.listing(fw).as_ref().and_then(|l| l.get("players")) {
                        Some(Value::Int(i)) => *i as i32,
                        _ => 0,
                    });
                }
            });
            let Some(n) = n else { continue };
            count = Some(count.unwrap_or(0) + n);
            worlds.push(a);
            players.push(n);
        }
        let shown = self.shown.lock().unwrap_or_else(PoisonError::into_inner).get(&realm.key).copied();
        let Some(world) = busiest(&worlds, &players, shown) else {
            self.shown.lock().unwrap_or_else(PoisonError::into_inner).remove(&realm.key);
            return Seen { world: None, at: Vec::new(), count };
        };
        self.shown.lock().unwrap_or_else(PoisonError::into_inner).insert(realm.key.clone(), world);
        let mut here = Vec::new();
        self.live.world(world, &mut |fw| {
            for k in fw.keys("players") {
                let visible = fw.row("players", k).and_then(|row| ViewScope::Public.row("players", row));
                if let Some(v) = visible
                    && let (Cell::Long(x), Cell::Long(z)) = (v.get(X), v.get(Z))
                {
                    here.push(x);
                    here.push(z);
                }
            }
        });
        Seen { world: Some(world), at: here, count }
    }

    /// `f` run on world `number`'s rows, where the process runs it.
    pub fn with_world<T>(&self, number: i32, f: impl FnOnce(&FeedWorld) -> T) -> Option<T> {
        let mut f = Some(f);
        let mut out = None;
        self.live.world(number, &mut |w| out = f.take().map(|f| f(w)));
        out
    }
}

/// Whether the players in `w`, every one the feed sends, are `full_at` or more.
pub fn full(w: &FeedWorld, full_at: i32) -> bool {
    w.count("players") as i64 >= i64::from(full_at)
}

/// A frame's `view` as the answer gives it: tiles and zoom to a tenth, as the map's URL writes them.
fn view(v: MapView) -> Value {
    Value::object(vec![
        ("world", Value::Int(i64::from(v.world))),
        ("x", Value::Double(tenth(v.x))),
        ("z", Value::Double(tenth(v.z))),
        ("floor", Value::Int(i64::from(v.floor))),
        ("zoom", Value::Double(tenth(v.zoom))),
        ("yaw", Value::Double(v.yaw)),
        ("pitch", Value::Double(v.pitch)),
    ])
}

/// `Math.round(d * 10) / 10.0`.
fn tenth(d: f64) -> f64 {
    number::round(d * 10.0) as f64 / 10.0
}

/// The world of `worlds` (live, in the realm's order, with the `players` the public count shows) the realm's shot
/// shows: `shown`, the one it showed last, while it has players and the busiest (the first on a tie) has no more than
/// [`SWITCH_MARGIN`] times as many; else the busiest. None for no world.
pub fn busiest(worlds: &[i32], players: &[i32], shown: Option<i32>) -> Option<i32> {
    let mut best: Option<usize> = None;
    for i in 0..worlds.len() {
        if best.is_none_or(|b| players[i] > players[b]) {
            best = Some(i);
        }
    }
    let best = best?;
    if let Some(was) = shown.and_then(|s| worlds.iter().position(|&w| w == s))
        && players[was] > 0
        && f64::from(players[best]) <= f64::from(players[was]) * SWITCH_MARGIN
    {
        return shown;
    }
    Some(worlds[best])
}

/// The positions (`x, z` pairs) inside `bounds` (`x0, z0, x1, z1`), both corners in.
pub fn in_box(at: &[i64], bounds: [i64; 4]) -> Vec<i64> {
    let mut out = Vec::new();
    let mut i = 0;
    while i + 1 < at.len() {
        let (x, z) = (at[i], at[i + 1]);
        if x >= bounds[0] && z >= bounds[1] && x <= bounds[2] && z <= bounds[3] {
            out.push(x);
            out.push(z);
        }
        i += 2;
    }
    out
}

/// The ticks' median and 95th percentile time on the game thread, ms to a tenth; null for none.
pub fn tick(ticks: &[TickTime]) -> Value {
    if ticks.is_empty() {
        return Value::Null;
    }
    let mut us: Vec<i64> = ticks.iter().map(|t| t.micros).collect();
    us.sort_unstable();
    let p95 = (0.95 * us.len() as f64).ceil() as usize - 1;
    Value::object(vec![
        ("p50Ms", Value::Double(tenths(us[(us.len() - 1) / 2]))),
        ("p95Ms", Value::Double(tenths(us[p95]))),
    ])
}

/// `Math.round(micros / 100.0) / 10.0`.
fn tenths(micros: i64) -> f64 {
    number::round(micros as f64 / 100.0) as f64 / 10.0
}
