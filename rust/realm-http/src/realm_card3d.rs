//! `RealmCard3d`: a realm's card in 3D, [`WIDTH`] by [`HEIGHT`] px, its crowd as the game client draws its world
//! ([`CardRender`]) from what the realm's worlds boot from (its data root and conf) and the client's cache, and the
//! world's rows as the process's map feed leaves them:
//!
//! - `GET /api/realms/{key}/card3d/{n}.jpg`: frame `n`, the `n`th [`FRAME_MS`] of the realms' one clock ([`frame`]),
//!   one of `n - 1` to `n + 1` of now; any other is 404. Every realm's frame `n` begins at once, so the cards change
//!   together. A frame shows the realm's crowd of the moment from one of [`card_angle::ALL`]: each crowd is shown from
//!   [`ANGLES_PER_CROWD`] angles in turn, the angles taken round the list, then the next crowd ([`RealmShot`], the
//!   busiest places of the realm's busiest world in turn, or a spot of its land while no one is about), no two realms'
//!   crowds of a frame near each other ([`crowds_apart`]). A frame is drawn once, at its first request, for every
//!   caller, and may be kept for good by anyone: its address is its own.
//! - `GET /api/realms/{key}/card.jpg?v=n`: a link's preview, frame `n`'s image, kept for good by anyone as
//!   `card3d/n.jpg` is, for `n` one of `n - 1` to `n + 1` of now. Without `v`, or for any other, the frame of now, kept
//!   for one [`FRAME_MS`]: a preview asked for again long after its page was read still shows the realm. 404 while the
//!   realm's inputs are not all there or its frame fails.
//!
//! Nothing is drawn while no one asks: a realm's definitions, land and scenery are read when it is first asked about,
//! and kept; a realm whose inputs could not be read is tried again once a [`RETRY_MS`]. Each realm draws with
//! definitions of its own, one frame at a time across the realms.
//!
//! The client's renderer is not `Send`: each realm's lives on a thread of its own ([`Renderer`]), which runs what a
//! request asks of it, one thing at a time, while the request waits. The thread runs `card_nice` steps below the
//! worlds' priority ([`crate::nice`]), and encodes the frames it draws there too. Java reads a realm's ground for a camera
//! (`standAt`) on whichever thread plans a crowd, possibly while another draws with the same renderer; here the two
//! take turns.

use std::collections::HashMap;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::rc::Rc;
use std::sync::mpsc;
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};

use fastrsc_client_render::image::IntImage;
use fastrsc_client_render::render::mob_gait;
use fastrsc_client_render::render::overhead::Overhead;
use fastrsc_client_render::render::world_renderer::PROJECTILE_FRAMES;
use fastrsc_game_data::world::collision_map::FLOOR_HEIGHT;
use fastrsc_java::JavaHash;
use fastrsc_map::feed_world::{FeedWorld, TILE_UNITS, Walked};
use fastrsc_map::row::{self, Cell, Row};
use fastrsc_map::view_scope::{ViewScope, hidden_tile};
use fastrsc_map::world_wire::{MOBS, SCENERY};
use fastrsc_world3d_bake::realm_scene::Change;

use crate::card3d::card_angle::{self, CardAngle};
use crate::card3d::card_camera::CardCamera;
use crate::card3d::card_encoder;
use crate::card3d::card_render::{Bubble, CardRender, Inputs, Kind, Mob, Shot};
use crate::crowds_apart;
use crate::live::{self, Realms};
use crate::log::{Level, Log};
pub use crate::realm_cards::{FRAME_MS, HEIGHT, WIDTH, frame};
use crate::realm_cards::{MapView, RealmCards};
use crate::realm_shot::{Choice, RealmShot};
use crate::worlds_endpoint::{self, Seen, WorldsEndpoint};
use fastrsc_http::bind;
use fastrsc_http::{Body, Entity, Failure, Reply, Request, Site};

pub const ANGLES_PER_CROWD: i64 = 3;
pub const QUALITY: f32 = 0.85;
/// The frames kept per realm: the one before now, now's and the next.
pub const KEPT_FRAMES: i64 = 3;
pub const RETRY_MS: i64 = 60_000;

/// `CacheControl.maxAge(365, DAYS).cachePublic().immutable()`.
const FOREVER: &str = "max-age=31536000, public, immutable";
/// `CacheControl.maxAge(FRAME_MS, MILLISECONDS).cachePublic()`.
const BRIEF: &str = "max-age=5, public";

/// How long the client takes to walk a tile: 32 frames of 4 units (Config.java:58).
pub const TILE_WALK_MS: i64 = (TILE_UNITS / 4) as i64 * mob_gait::FRAME_MS;

/// How many client frames a line over a head and an action bubble show, and a hits bar and a hit splat after a hit: a
/// line's and a bubble's timers start at 150 (PacketHandler.java:1896, 2614, 2644, 2666), the combat timer at 200
/// (PacketHandler.java:1916, 2686), each counted down a frame at a time (mudclient.java:11831-11841), the bar drawn
/// while the combat timer runs and the splat while it is above 150 (mudclient.java:6795-6823).
pub const LINE_FRAMES: i64 = 150;
pub const BAR_FRAMES: i64 = 200;
pub const SPLAT_FRAMES: i64 = 50;

/// The frames the game's client shows a teleport bubble: from 0 to 50 (mudclient.java:12329-12341).
pub const BUBBLE_FRAMES: i64 = 51;

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

/// The wall clock the cards are drawn by, epoch ms.
pub type Clock = Arc<dyn Fn() -> i64 + Send + Sync>;

/// The crowd a run of frames shows: its world (none while none is live) and the camera on it.
#[derive(Clone, Copy, Debug)]
struct Crowd {
    #[allow(dead_code)]
    number: i64,
    world: Option<i32>,
    camera: CardCamera,
}

type Job = Box<dyn FnOnce(&mut CardRender) + Send>;

/// A realm's [`CardRender`] on a thread of its own, made there from its inputs: what is asked of it runs there, one
/// thing at a time, the asker waiting for its answer. A panic of what it runs is the asker's, as Java's
/// `RuntimeException` would be; the renderer is kept.
struct Renderer {
    jobs: Mutex<mpsc::Sender<Job>>,
}

impl Renderer {
    /// The renderer of `inputs` read on a new thread, or why it could not be.
    fn start(key: &str, inputs: Inputs, nice: i32) -> Result<Renderer, String> {
        let (jobs, inbox) = mpsc::channel::<Job>();
        let (made, answer) = mpsc::channel::<Result<(), String>>();
        std::thread::Builder::new()
            .name(format!("card {key}"))
            .spawn(move || {
                crate::nice::lower_this_thread(nice);
                let read = catch_unwind(|| -> Result<CardRender, String> {
                    let defs = inputs.defs()?;
                    CardRender::new(&inputs, Rc::new(defs), WIDTH, HEIGHT)
                })
                .unwrap_or_else(|p| Err(panic_message(&p)));
                let mut render = match read {
                    Ok(r) => r,
                    Err(e) => {
                        let _ = made.send(Err(e));
                        return;
                    }
                };
                let _ = made.send(Ok(()));
                for job in inbox {
                    job(&mut render);
                }
            })
            .map_err(|e| format!("java.lang.OutOfMemoryError: unable to create native thread: {e}"))?;
        answer.recv().map_err(|_| "the card's thread ended".to_string())??;
        Ok(Renderer { jobs: Mutex::new(jobs) })
    }

    /// `f` run on the renderer's thread, its panic an error.
    fn run<R: Send + 'static>(&self, f: impl FnOnce(&mut CardRender) -> R + Send + 'static) -> Result<R, String> {
        let (tx, rx) = mpsc::sync_channel(1);
        let job: Job = Box::new(move |r| {
            let _ = tx.send(catch_unwind(AssertUnwindSafe(|| f(r))).map_err(|p| panic_message(&p)));
        });
        lock(&self.jobs).send(job).map_err(|_| "the card's thread ended".to_string())?;
        rx.recv().map_err(|_| "the card's thread ended".to_string())?
    }
}

fn panic_message(p: &Box<dyn std::any::Any + Send>) -> String {
    let m = p.downcast_ref::<&str>().map(|s| s.to_string()).or_else(|| p.downcast_ref::<String>().cloned());
    format!("java.lang.RuntimeException: {}", m.unwrap_or_default())
}

/// A frame as its first caller draws it, every other caller waiting for it (`CompletableFuture`).
struct FrameCell {
    done: Mutex<Option<Option<Arc<Vec<u8>>>>>,
    ready: Condvar,
}

impl FrameCell {
    fn new() -> FrameCell {
        FrameCell { done: Mutex::new(None), ready: Condvar::new() }
    }

    fn complete(&self, v: Option<Arc<Vec<u8>>>) {
        let mut d = lock(&self.done);
        if d.is_none() {
            *d = Some(v);
        }
        self.ready.notify_all();
    }

    fn join(&self) -> Option<Arc<Vec<u8>>> {
        let mut d = lock(&self.done);
        while d.is_none() {
            d = self.ready.wait(d).unwrap_or_else(PoisonError::into_inner);
        }
        d.clone().flatten()
    }
}

struct Reading {
    render: Option<Arc<Renderer>>,
    /// When the inputs were last found unreadable; 0 before.
    failed_ms: i64,
}

/// One realm's card: its renderer, its shot and its last frames.
struct Realm {
    settings: live::Realm,
    inputs: Option<Inputs>,
    /// Guards the renderer's reading: asking whether there is one never waits on a frame being drawn.
    reading: Mutex<Reading>,
    shot: Mutex<Option<Arc<RealmShot>>>,
    frames: Mutex<HashMap<i64, Arc<FrameCell>>>,
}

pub struct RealmCard3d {
    settings: Arc<Realms>,
    worlds: Arc<WorldsEndpoint>,
    realms: Mutex<HashMap<String, Arc<Realm>>>,
    /// Held while a frame is drawn: one at a time, which bounds the CPU the cards take.
    drawing: Mutex<()>,
    /// Each crowd's place for every realm, found together at the first frame of it any realm draws ([`Self::plan`]).
    plans: Mutex<HashMap<i64, fastrsc_java::HashMap<String, Crowd>>>,
    log: Log,
    clock: Clock,
}

impl RealmCard3d {
    pub fn new(settings: Arc<Realms>, worlds: Arc<WorldsEndpoint>, log: Log) -> RealmCard3d {
        RealmCard3d {
            settings,
            worlds,
            realms: Mutex::new(HashMap::new()),
            drawing: Mutex::new(()),
            plans: Mutex::new(HashMap::new()),
            log,
            clock: Arc::new(fastrsc_http::date::now_ms),
        }
    }

    /// These cards drawn by `clock` in place of the wall clock.
    pub fn with_clock(mut self, clock: Clock) -> RealmCard3d {
        self.clock = clock;
        self
    }

    fn now_ms(&self) -> i64 {
        (self.clock)()
    }

    fn warn(&self, msg: &str, e: &str) {
        (self.log)(Level::Warn, &format!("{msg}\n{e}"));
    }

    /// `GET /api/realms/{key}/card3d/{n}.jpg`.
    fn frame_route(&self, key: &str, n: i64) -> Reply {
        let Some(r) = self.realm(key) else { return not_found() };
        if self.render(&r).is_none() {
            return not_found();
        }
        let now = frame(self.now_ms());
        if n < now.wrapping_sub(1) || n > now.wrapping_add(1) {
            return not_found();
        }
        match self.realm_frame(&r, n) {
            None => not_found(),
            Some(jpg) => jpeg(&jpg, FOREVER),
        }
    }

    /// `GET /api/realms/{key}/card.jpg`.
    fn card_route(&self, key: &str, v: Option<i64>) -> Reply {
        if !self.settings.realms.iter().any(|r| r.key == key) {
            return not_found();
        }
        let r = self.realm(key);
        let now = frame(self.now_ms());
        let exact = v.is_some_and(|v| v >= now.wrapping_sub(1) && v <= now.wrapping_add(1));
        let jpg = match &r {
            Some(r) if self.render(r).is_some() => self.realm_frame(r, if exact { v.unwrap_or(now) } else { now }),
            _ => None,
        };
        match jpg {
            None => not_found(),
            Some(jpg) => jpeg(&jpg, if exact { FOREVER } else { BRIEF }),
        }
    }

    fn realm(&self, key: &str) -> Option<Arc<Realm>> {
        for r in &self.settings.realms {
            if r.key == key {
                let mut realms = lock(&self.realms);
                if let Some(held) = realms.get(key) {
                    return Some(Arc::clone(held));
                }
                let made = Arc::new(self.new_realm(r.clone()));
                realms.insert(key.to_string(), Arc::clone(&made));
                return Some(made);
            }
        }
        None
    }

    fn new_realm(&self, settings: live::Realm) -> Realm {
        let inputs = settings.inputs.clone();
        if inputs.is_none() {
            (self.log)(
                Level::Info,
                &format!("{} has no card: its data_root, conf or client_cache is not set or not there", settings.key),
            );
        }
        Realm {
            settings,
            inputs,
            reading: Mutex::new(Reading { render: None, failed_ms: 0 }),
            shot: Mutex::new(None),
            frames: Mutex::new(HashMap::new()),
        }
    }

    /// The realm's renderer, read at the first call; none while its inputs are missing or unreadable.
    fn render(&self, realm: &Realm) -> Option<Arc<Renderer>> {
        let inputs = realm.inputs.as_ref()?;
        let mut reading = lock(&realm.reading);
        let now = self.now_ms();
        if reading.render.is_none() && (reading.failed_ms == 0 || now - reading.failed_ms >= RETRY_MS) {
            match Renderer::start(&realm.settings.key, inputs.clone(), self.settings.card_nice) {
                Ok(r) => {
                    reading.render = Some(Arc::new(r));
                    (self.log)(Level::Info, &format!("{}'s card drawn from {inputs}", realm.settings.key));
                }
                Err(e) => {
                    reading.failed_ms = now;
                    self.warn(&format!("{}'s card inputs unread: it has no card", realm.settings.key), &e);
                }
            }
        }
        reading.render.clone()
    }

    /// Frame `n`, drawn once for every caller; none where it cannot be drawn.
    fn realm_frame(&self, realm: &Realm, n: i64) -> Option<Arc<Vec<u8>>> {
        let mine = Arc::new(FrameCell::new());
        let (f, first) = {
            let mut frames = lock(&realm.frames);
            match frames.get(&n) {
                Some(f) => (Arc::clone(f), false),
                None => {
                    frames.insert(n, Arc::clone(&mine));
                    (mine, true)
                }
            }
        };
        if first {
            let drawn =
                catch_unwind(AssertUnwindSafe(|| self.draw(realm, n))).unwrap_or_else(|p| Err(panic_message(&p)));
            match drawn {
                Ok(v) => f.complete(v.map(Arc::new)),
                Err(e) => {
                    self.warn(&format!("{}'s card frame {n} not drawn", realm.settings.key), &e);
                    f.complete(None);
                }
            }
            lock(&realm.frames).retain(|&k, _| !(k <= n.wrapping_sub(KEPT_FRAMES) || k > n.wrapping_add(KEPT_FRAMES)));
        }
        f.join()
    }

    fn draw(&self, realm: &Realm, n: i64) -> Result<Option<Vec<u8>>, String> {
        let Some(r) = self.render(realm) else { return Ok(None) };
        let _drawing = lock(&self.drawing);
        let angles = angles(n);
        let c = self.crowd(realm, n / ANGLES_PER_CROWD)?.ok_or("java.lang.NullPointerException: no crowd")?;
        let angle = angles[n.rem_euclid(ANGLES_PER_CROWD) as usize].clone();
        let now = self.now_ms();
        // One reading of the world, so a projectile's ends are where its mobs are drawn.
        let read = c.world.and_then(|w| {
            self.worlds.with_world(w, |fw| {
                (self::mobs(fw, now), self::scenery(fw), self::shots(fw, now), self::bubbles(fw, now))
            })
        });
        let (mobs, scenery, shots, bubbles) = read.unwrap_or_default();
        let frame_counter = now.div_euclid(mob_gait::FRAME_MS).rem_euclid(i64::from(i32::MAX)) as i32;
        let camera = c.camera;
        let jpg = r.run(move |cr| {
            let image: IntImage = cr.draw(&camera, &angle, &mobs, &scenery, &shots, &bubbles, frame_counter);
            card_encoder::jpeg(&image, QUALITY)
        })?;
        Ok(Some(jpg))
    }

    /// The realm's shot, made at its first crowd.
    fn shot(&self, realm: &Realm) -> Arc<RealmShot> {
        let mut shot = lock(&realm.shot);
        Arc::clone(shot.get_or_insert_with(|| Arc::new(self.worlds.shot(&realm.settings.key))))
    }

    /// Crowd `number` of `realm`: its place as [`Self::plan`] found it, the same for all its frames.
    fn crowd(&self, realm: &Realm, number: i64) -> Result<Option<Crowd>, String> {
        let key = realm.settings.key.clone();
        let mut plans = lock(&self.plans);
        let known = plans.get(&number).is_some_and(|p| p.contains_key(&key));
        if !known {
            let plan = self.plan(number, plans.get(&number))?;
            plans.insert(number, plan);
            plans.retain(|&k, _| !(k < number.wrapping_sub(KEPT_FRAMES) || k > number.wrapping_add(KEPT_FRAMES)));
        }
        Ok(plans.get(&number).and_then(|p| p.get(&key)).copied())
    }

    /// Crowd `number`'s place for every realm with a card, found together so no two cards of a frame show places near
    /// each other and none looks at the hidden area or the wilderness ([`pick_apart`]), a different realm first at
    /// each crowd. The crowds of `fixed`, found before a realm's card could be drawn, are kept and picked first.
    fn plan(
        &self,
        number: i64,
        fixed: Option<&fastrsc_java::HashMap<String, Crowd>>,
    ) -> Result<fastrsc_java::HashMap<String, Crowd>, String> {
        let mut with_cards: Vec<Arc<Realm>> = Vec::new();
        for s in &self.settings.realms {
            if let Some(r) = self.realm(&s.key)
                && !fixed.is_some_and(|f| f.contains_key(&s.key))
                && self.render(&r).is_some()
            {
                with_cards.push(r);
            }
        }
        let mut out: fastrsc_java::HashMap<String, Crowd> = fastrsc_java::HashMap::new();
        if let Some(f) = fixed {
            out.put_all(f.iter().map(|(k, c)| (k.clone(), *c)).collect::<Vec<_>>());
        }
        if with_cards.is_empty() {
            return Ok(out);
        }
        let turn = number.rem_euclid(with_cards.len() as i64) as usize;
        with_cards.rotate_left(turn);
        let mut seen: Vec<Seen> = Vec::new();
        let mut shots: Vec<Arc<RealmShot>> = Vec::new();
        let mut at: Vec<Vec<i64>> = Vec::new();
        for r in &with_cards {
            let s = self.worlds.seen(&r.settings);
            at.push(s.at.clone());
            seen.push(s);
            shots.push(self.shot(r));
        }
        let taken: Vec<[f64; 2]> = fixed.map(|f| f.values().map(|c| at_of(&c.camera)).collect()).unwrap_or_default();
        let shot_refs: Vec<&RealmShot> = shots.iter().map(|s| s.as_ref()).collect();
        let picks = pick_apart(number, &shot_refs, &at, &taken);
        for (i, r) in with_cards.iter().enumerate() {
            out.put(r.settings.key.clone(), self.place(r, number, picks[i].bounds, &seen[i])?);
        }
        Ok(out)
    }

    /// `realm`'s crowd `number` in `bounds`: the camera on its players there.
    fn place(&self, realm: &Realm, number: i64, bounds: [i64; 4], seen: &Seen) -> Result<Crowd, String> {
        let r = self.render(realm);
        let floor = bounds[1].div_euclid(i64::from(FLOOR_HEIGHT)) as i32;
        let mut failed: Option<String> = None;
        let mut stand = |x: i32, z: i32| match &r {
            None => 0.0,
            Some(r) => match r.run(move |cr| cr.stand_at(floor, x, z)) {
                Ok(y) => y,
                Err(e) => {
                    failed.get_or_insert(e);
                    0.0
                }
            },
        };
        let camera = camera(bounds, &seen.at, &angles(number.wrapping_mul(ANGLES_PER_CROWD)), &mut stand);
        if let Some(e) = failed {
            return Err(e);
        }
        Ok(Crowd { number, world: seen.world, camera })
    }
}

impl RealmCards for RealmCard3d {
    fn frame_now(&self, key: &str) -> Option<i64> {
        let r = self.realm(key)?;
        self.render(&r)?;
        Some(frame(self.now_ms()))
    }

    fn map_view(&self, key: &str, n: i64) -> Result<Option<MapView>, String> {
        let Some(r) = self.realm(key) else { return Ok(None) };
        if self.render(&r).is_none() {
            return Ok(None);
        }
        let Some(c) = self.crowd(&r, n / ANGLES_PER_CROWD)? else { return Ok(None) };
        let Some(world) = c.world.or_else(|| r.settings.worlds.first().copied()) else { return Ok(None) };
        let angle = angles(n)[n.rem_euclid(ANGLES_PER_CROWD) as usize].clone();
        let v = c.camera.map_view(&angle, HEIGHT, HEIGHT);
        Ok(Some(MapView {
            world,
            x: v[0],
            z: v[1],
            floor: c.camera.floor,
            zoom: v[2],
            yaw: angle.yaw,
            pitch: angle.pitch,
        }))
    }

    fn has(&self, key: &str) -> bool {
        self.realm(key).is_some_and(|r| self.render(&r).is_some())
    }

    fn routes(self: Arc<Self>, site: &mut Site) -> Result<(), String> {
        let me = Arc::clone(&self);
        site.route(&["GET"], &["/api/realms/{key}/card3d/{n}.jpg"], move |req, _| {
            let key = req.var("key").unwrap_or_default().to_string();
            let n = bind::number(req.var("n").unwrap_or_default(), i64::MIN, i64::MAX)?;
            Ok(me.frame_route(&key, n))
        })?;
        let me = Arc::clone(&self);
        site.route(&["GET"], &["/api/realms/{key}/card.jpg"], move |req, _| {
            let key = req.var("key").unwrap_or_default().to_string();
            let v = optional_long(req, "v")?;
            Ok(me.card_route(&key, v))
        })
    }
}

/// A `@RequestParam(required = false) Long`: none when absent or empty; else the first value, converted as Spring
/// converts it (a type mismatch is a 400).
fn optional_long(req: &mut Request, name: &str) -> Result<Option<i64>, Failure> {
    let values = match req.params()?.iter().find(|(n, _)| n == name) {
        None => return Ok(None),
        Some((_, v)) => v.clone(),
    };
    match values.first() {
        None => Ok(None),
        Some(first) if first.is_empty() => Ok(None),
        Some(first) => bind::number(first, i64::MIN, i64::MAX).map(Some),
    }
}

fn not_found() -> Reply {
    Reply::Entity(Entity::new(404))
}

fn jpeg(jpg: &[u8], cache: &str) -> Reply {
    Reply::Entity(
        Entity::new(200)
            .header("Content-Type", "image/jpeg")
            .header("Cache-Control", cache)
            .body(Body::Bytes(jpg.to_vec())),
    )
}

/// The angles of frame `n`'s crowd: [`ANGLES_PER_CROWD`] at a time, round [`card_angle::ALL`].
pub fn angles(n: i64) -> Vec<CardAngle> {
    let all = &*card_angle::ALL;
    let first = n.div_euclid(ANGLES_PER_CROWD).wrapping_mul(ANGLES_PER_CROWD);
    (0..ANGLES_PER_CROWD).map(|k| all[first.wrapping_add(k).rem_euclid(all.len() as i64) as usize].clone()).collect()
}

/// Crowd `number`'s place for each of `shots`, in turn, its players at the same index of `at`: its shot's first
/// choice ([`RealmShot::choices`]) whose camera's focus is not near one of `taken` nor of a pick before it
/// ([`crowds_apart`]), each pick taken by its shot. A choice whose focus is a tile the public is sent nothing on is
/// passed over, but for the last, the fallback, which lies outside.
pub fn pick_apart(number: i64, shots: &[&RealmShot], at: &[Vec<i64>], taken: &[[f64; 2]]) -> Vec<Choice> {
    let mut choices: Vec<Vec<Choice>> = Vec::new();
    let mut places: Vec<Vec<[f64; 2]>> = taken.iter().map(|t| vec![*t]).collect();
    for (i, shot) in shots.iter().enumerate() {
        let offered = shot.choices(number, &at[i]);
        let mut mine = Vec::new();
        let mut foci = Vec::new();
        for (k, c) in offered.iter().enumerate() {
            let f = focus(number, c.bounds, &at[i]);
            if k < offered.len() - 1 && hidden(f) {
                continue;
            }
            mine.push(*c);
            foci.push(f);
        }
        choices.push(mine);
        places.push(foci);
    }
    let picks = crowds_apart::pick(&places);
    let mut out = Vec::new();
    for (i, shot) in shots.iter().enumerate() {
        let c = choices[i][picks[taken.len() + i] as usize];
        shot.take(number, c);
        out.push(c);
    }
    out
}

/// The tile `x, z` (z absolute) crowd `number`'s camera on the players at `at` in `bounds` looks at.
pub fn focus(number: i64, bounds: [i64; 4], at: &[i64]) -> [f64; 2] {
    at_of(&camera(bounds, at, &angles(number.wrapping_mul(ANGLES_PER_CROWD)), &mut |_, _| 0.0))
}

/// Whether a camera's focus ([`at_of`]) is on a tile the public is sent nothing on (`PublicScope.hiddenTile`).
pub fn hidden(focus: [f64; 2]) -> bool {
    hidden_tile(focus[0].floor() as i64, focus[1].floor() as i64)
}

/// The tile `x, z` (z absolute) a camera looks at.
fn at_of(c: &CardCamera) -> [f64; 2] {
    [c.x, c.z + f64::from(c.floor) * f64::from(FLOOR_HEIGHT)]
}

/// The camera on the players at `at` in `bounds`, standing where `stand` has the ground; on the box's middle where the
/// crowd's own would be a tile the public is sent nothing on.
fn camera(bounds: [i64; 4], at: &[i64], angles: &[CardAngle], stand: &mut dyn FnMut(i32, i32) -> f64) -> CardCamera {
    let floor = bounds[1].div_euclid(i64::from(FLOOR_HEIGHT)) as i32;
    let base = i64::from(floor) * i64::from(FLOOR_HEIGHT);
    let inside = worlds_endpoint::in_box(at, bounds);
    let mut local = vec![0i64; inside.len()];
    let mut i = 0;
    while i + 1 < local.len() {
        local[i] = inside[i];
        local[i + 1] = inside[i + 1] - base;
        i += 2;
    }
    let cx = (bounds[0] + bounds[2] + 1) as f64 / 2.0;
    let cz = (bounds[1] + bounds[3] + 1) as f64 / 2.0 - base as f64;
    let c = CardCamera::of_crowd(&local, floor, cx, cz, angles, WIDTH, HEIGHT, stand);
    if hidden(at_of(&c)) {
        CardCamera::new(cx, cz, floor, stand(cx.floor() as i32, cz.floor() as i32), c.zoom)
    } else {
        c
    }
}

/// Column `col` of a row as `FeedWorld.at` reads it: null past its end.
fn at(v: &Row, col: usize) -> Cell {
    v.at(col)
}

/// The players, NPCs and ground items of `w` that the public map shows, as the public's game client has them at
/// wall-clock `now_ms`: a player or NPC where its walk has brought it (`FeedWorld.gait`), facing the way it walks or
/// was last sent, with what the client still shows over it ([`overhead`]).
pub fn mobs(w: &FeedWorld, now_ms: i64) -> Vec<Mob> {
    let mut out = Vec::new();
    for cls in MOBS {
        let kind = match cls {
            "players" => Kind::Player,
            "npcs" => Kind::Npc,
            _ => Kind::Item,
        };
        for k in w.keys(cls) {
            let v = w.row(cls, k).and_then(|row| ViewScope::Public.row(cls, row));
            let Some(v) = v else { continue };
            let (Cell::Long(x), Cell::Long(z)) = (at(&v, row::X), at(&v, row::Z)) else { continue };
            let id = match at(&v, row::ID) {
                Cell::Long(i) => i as i32,
                _ => 0,
            };
            let dir = match at(&v, row::DIR) {
                Cell::Long(d) => d as i32,
                _ => -1,
            };
            let look = match at(&v, row::LOOK) {
                Cell::Str(s) => Some(s.to_string()),
                _ => None,
            };
            let walked = if kind == Kind::Item { None } else { w.gait(cls, k, now_ms) };
            let Some(walked) = walked else {
                out.push(Mob::standing(kind, id, x as i32, z as i32, dir, look));
                continue;
            };
            let g = &walked.gait;
            let tx = g.x().div_euclid(TILE_UNITS);
            let tz = g.z().div_euclid(TILE_UNITS);
            let walking = g.x() != tx.wrapping_mul(TILE_UNITS).wrapping_add(TILE_UNITS / 2)
                || g.z() != tz.wrapping_mul(TILE_UNITS).wrapping_add(TILE_UNITS / 2)
                || (walked.moved_ms != i64::MIN && now_ms.wrapping_sub(walked.moved_ms) < TILE_WALK_MS);
            let over = overhead(w, kind, &v, &walked, now_ms);
            out.push(Mob {
                kind,
                id,
                x: tx,
                z: tz,
                dir: g.direction(),
                look,
                unit_x: g.x(),
                unit_z: g.z(),
                step_frame: g.step_frame(),
                over,
                phase: phase(cls, k),
                walking,
            });
        }
    }
    out
}

/// The quarter of the walk cycle the cards move the mob of `cls` at `key` on (`CardRender.drawnStep`): the same at every
/// frame, and spread over the four for a crowd.
pub fn phase(cls: &str, key: i64) -> i32 {
    let h = key.wrapping_add(i64::from(cls.java_hash())).wrapping_mul(0x9E37_79B9_7F4A_7C15_u64 as i64);
    ((h as u64) >> 62) as i32
}

/// What the public's game client still draws over the mob of public row `v`, walking as `walked`, at wall-clock
/// `now_ms`: its line over its head and its action bubble while their timers run, its hits bar as of its last hit for
/// a while after it and that hit's splat for the first of it, each timed from when the frame of its tick was read, none
/// from before the client held the mob; and a player's skull.
pub fn overhead(w: &FeedWorld, kind: Kind, v: &Row, walked: &Walked, now_ms: i64) -> Overhead {
    let since = walked.since;
    let message = match at(v, row::MSG) {
        Cell::Str(m) if !m.is_empty() && shown(w, &at(v, row::MSG_TICK), since, now_ms, LINE_FRAMES) => {
            Some(m.to_string())
        }
        _ => None,
    };
    let bubble = match at(v, row::BUBBLE) {
        Cell::Long(b)
            if kind == Kind::Player && b >= 0 && shown(w, &at(v, row::BUBBLE_TICK), since, now_ms, LINE_FRAMES) =>
        {
            b as i32
        }
        _ => -1,
    };
    let mut bar = -1;
    let mut damage = -1;
    if shown(w, &at(v, row::DMG_TICK), since, now_ms, BAR_FRAMES) {
        bar = walked.hit_bar;
        if let Cell::Long(d) = at(v, row::DMG)
            && shown(w, &at(v, row::DMG_TICK), since, now_ms, SPLAT_FRAMES)
        {
            damage = d as i32;
        }
    }
    let skull = match at(v, row::SKULLED) {
        Cell::Long(k) if kind == Kind::Player && k > 0 => k as i32,
        _ => 0,
    };
    Overhead { message, bubble_item: bubble, health_step: bar, damage, skull }
}

/// The projectiles of `w` in flight at wall-clock `now_ms`, as the public's game client flies them: each between a
/// caster and a victim the public map shows, from where each's walk has brought it, with the frames left of its flight
/// from when the frame of its tick was read; none from or at a mob the client did not yet hold then.
pub fn shots(w: &FeedWorld, now_ms: i64) -> Vec<Shot> {
    let mut out = Vec::new();
    // The client holds one projectile a caster, a new one replacing it (PacketHandler.java:1919-1936, 2688-2705).
    let mut latest: Vec<((bool, i64), fastrsc_map::feed_world::Seen<fastrsc_map::world_wire::Projectile>)> = Vec::new();
    for s in w.recent_projectiles() {
        let key = (s.event.from_npc, s.event.from);
        latest.retain(|(k, _)| *k != key);
        latest.push((key, s));
    }
    let frames = i64::from(PROJECTILE_FRAMES);
    for (_, s) in latest {
        let flown = now_ms.div_euclid(mob_gait::FRAME_MS) - s.read_ms.div_euclid(mob_gait::FRAME_MS);
        if flown < 0 || flown >= frames {
            continue;
        }
        let p = s.event;
        let from = end(w, p.from_npc, p.from, s.tick, now_ms);
        let to = end(w, p.to_npc, p.to, s.tick, now_ms);
        if let (Some(from), Some(to)) = (from, to) {
            out.push(Shot {
                from_x: from[0],
                from_z: from[1],
                to_x: to[0],
                to_z: to[1],
                caster_npc_id: if p.from_npc { from[2] } else { 0 },
                sprite: p.type_ as i32,
                range: PROJECTILE_FRAMES - flown as i32,
            });
        }
    }
    out
}

/// Where the mob of `key` stands at `now_ms`, in world units, and its id: none where the public map does not show it,
/// or showed it only after `tick`.
fn end(w: &FeedWorld, npc: bool, key: i64, tick: i64, now_ms: i64) -> Option<[i32; 3]> {
    let cls = if npc { "npcs" } else { "players" };
    let v = w.row(cls, key).and_then(|row| ViewScope::Public.row(cls, row))?;
    let walked = w.gait(cls, key, now_ms)?;
    if tick < walked.since {
        return None;
    }
    let id = match at(&v, row::ID) {
        Cell::Long(i) => i as i32,
        _ => 0,
    };
    Some([walked.gait.x(), walked.gait.z(), id])
}

/// The teleport bubbles of `w` still shown at wall-clock `now_ms`, as the public map is sent them (`ViewScope.bubble`, a
/// bubble's records of one tick, tile and kind together), each with its frames shown from when the frame of its tick
/// was read.
pub fn bubbles(w: &FeedWorld, now_ms: i64) -> Vec<Bubble> {
    let mut records: Vec<([i64; 4], Vec<fastrsc_map::world_wire::Bubble>, i64)> = Vec::new();
    for s in w.recent_bubbles() {
        let b = s.event;
        let k = [s.tick, b.x, b.z, b.kind];
        match records.iter_mut().find(|(key, _, _)| *key == k) {
            Some((_, list, _)) => list.push(b),
            None => records.push((k, vec![b], s.read_ms)),
        }
    }
    let mut out = Vec::new();
    for (_, list, read) in records {
        let shown = now_ms.div_euclid(mob_gait::FRAME_MS) - read.div_euclid(mob_gait::FRAME_MS);
        let b = if !(0..BUBBLE_FRAMES).contains(&shown) { None } else { ViewScope::Public.bubble(&list) };
        if let Some(b) = b {
            out.push(Bubble { x: b.x as i32, z: b.z as i32, kind: b.kind as i32, time: shown as i32 });
        }
    }
    out
}

/// Whether something of tick `tick`, not before `since`, still shows `frames` client frames from when its frame was
/// read.
fn shown(w: &FeedWorld, tick: &Cell, since: i64, now_ms: i64, frames: i64) -> bool {
    let Cell::Long(t) = *tick else { return false };
    if t < since {
        return false;
    }
    w.read_at(t)
        .is_some_and(|read| now_ms.div_euclid(mob_gait::FRAME_MS) - read.div_euclid(mob_gait::FRAME_MS) < frames)
}

/// The places of `w` whose scenery or boundary is not the one the world booted with, as the public map has them
/// (`WorldWire.SCENERY`): its id now, or -1 for the booted one gone.
pub fn scenery(w: &FeedWorld) -> Vec<Change> {
    let mut out = Vec::new();
    for cls in SCENERY {
        for k in w.keys(cls) {
            let v = w.row(cls, k).and_then(|row| ViewScope::Public.row(cls, row));
            let Some(v) = v else { continue };
            let (Cell::Long(id), Cell::Long(x), Cell::Long(z)) = (at(&v, row::ID), at(&v, row::X), at(&v, row::Z))
            else {
                continue;
            };
            let dir = match at(&v, row::DIR) {
                Cell::Long(d) => d as i32,
                _ => 0,
            };
            out.push(Change { boundary: cls == "walls", id: id as i32, x: x as i32, y: z as i32, direction: dir });
        }
    }
    out
}
