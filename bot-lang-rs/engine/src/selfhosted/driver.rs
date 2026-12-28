//! The self-hosted engine's bots (docs/self-hosted-bots.md §4): each a hosted-family channel of its character on a
//! launcher link, signed in by the machine's session, and a bot of its world's fleet on what its own client is shown
//! (`ChannelWorld`, D5).
//!
//! - **Links.** One pool a JVM's link (the world list's `link`, by URL), shared by the worlds it serves: a link per
//!   endpoint, a second past its channels (`fastrsc_botlink::client::pool`).
//! - **Worlds.** A thread a world, made when a bot of it first runs, holds the world's fleet: the fleet's frames go out
//!   as its seats' messages (`channels::asks`), and the channels' messages come in as the world's ticks
//!   (`channels::Gather`). No bucket: a bot's ticks are never sat out (§9); the runaway and the command rates stay.
//! - **The turn** is the fleet's, with the hosted engine's deadline: the next tick's start on the grid of the ticks'
//!   arrivals, less the margin (`fleet::Grid`). A bot not started by then skips its tick. The SEATs of a world's tick
//!   come in one batch a link, so a tick waits for its streaming seats' SEATs, or a later tick, or `GATHER_WAIT`.
//! - **A lost link.** The pool opens each of its channels again, reattach only, and the server's held player is taken
//!   up: the bot's seat is made anew for the login state and the view the server sends whole again, its script running
//!   on (`Fleet::reattach`). One not taken up in time is told closed as a lost connection, and waits.
//! - **Parking and waits.** A bot whose seat goes while its script runs is parked, its script and variables kept, and
//!   logs in again after the hosted bots' waits (`waits`): it stops for good only on its own logout, its script's end or
//!   throw, its owner's Stop, a ban or a kick, and is then marked not running in `bots.json`. A full world's OPEN waits
//!   in the server's queue for its answer. One whose open the website refused the machine's session logs in again as
//!   soon as the machine signs in again (`Engine::set_session`), its wait cut short.
//! - **Memory** is the folder's (`keep`): each bot's and world's store read when its bot starts, and written as it
//!   changes, every `SAVE_EVERY` and when the engine stops.

use super::channels::{Ask, Gather, asks};
use super::hub::Hub;
use super::keep::{Keep, Wanted};
use super::waits::{IDLE_MS, Next, Tries};
use crate::Realm;
use crate::channel::ChannelWorld;
use crate::fleet::{Fleet, Grid, Life, Spec};
use crate::link::{
    ASK_VARS, CLOSED, CLOSED_CONNECTION_LOST, CLOSED_ERROR, CLOSED_SESSION_LOST, CLOSED_UNKNOWN, Control, Entry,
    OPENED, REFUSED, ToServer, WATCH, WATCH_LIST, WATCH_PAGE,
};
use crate::sleepword::SleepWords;
use crate::users::{UserMemory, Users};
use bot_lang::Program;
use bot_lang::mem::{Image, Kv};
use fastrsc_botlink::client::link::{Channel, End, LinkErr, OpenRequest, Options, Status};
use fastrsc_botlink::client::pool::{LinkPool, Listener, Managed};
use fastrsc_engine_link::hosted_family::VERSION;
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

/// How long a tick's first SEAT waits for the others before the tick goes as it stands.
pub const GATHER_WAIT: Duration = Duration::from_millis(150);
/// How long the engine's end waits for its bots to log out, should the world's ticks stop coming: the fleet's own wait
/// for a logout ends sooner while they come.
pub const QUIT_WAIT: Duration = Duration::from_secs(30);
/// How often the memory changed is written.
pub const SAVE_EVERY: Duration = Duration::from_secs(10);
/// Why a bot stopped when a server refused the engine's protocol (ERROR 2): an engine of a later release is wanted.
pub const OUT_OF_DATE: &str = "This bot engine is out of date";
/// The most links to one JVM (`bot_transport_max_links_per_user`, D6).
pub const MAX_LINKS: usize = 4;
/// How long an OPEN waits for its answer: a full world holds it in its queue for as long as it is full.
pub const OPEN_WAIT: Duration = Duration::from_secs(24 * 3600);

/// What the engine runs with.
pub struct Config {
    /// The scripts folder: the bots' entries are its files, its `.fastrsc/` the engine's (`keep`).
    pub folder: PathBuf,
    /// The machine's session token (the launcher's sign-in) and its user's name.
    pub session: String,
    pub user: String,
    /// Each realm's data, by name.
    pub realms: HashMap<String, &'static Realm<'static>>,
    /// Each world's JVM's link, by realm and world.
    pub links: HashMap<(String, u16), String>,
    pub sleep_words: Option<Arc<SleepWords>>,
    /// The links' options: their client name, log, batching.
    pub link: Options,
    /// A bot's script, by the folder and its entry's path there, with the files it imports: `serve::compile_in` in the
    /// program.
    pub compile: Arc<dyn Fn(&std::path::Path, &str) -> Result<Program, String> + Send + Sync>,
}

/// What became of a bot, as the control API shows it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Shown {
    /// `starting`, `running`, `waiting` or `stopped`.
    pub state: &'static str,
    pub why: String,
    /// Stopped by its script's fault, `why`.
    pub faulted: bool,
}

/// What the engine's threads share.
struct Shared {
    keep: Keep,
    user: String,
    users: Arc<Users>,
    /// What the local page watches (`hub`).
    hub: Hub,
    wanted: Mutex<Vec<Wanted>>,
    shown: Mutex<HashMap<String, Shown>>,
    /// The version of `bot.userMemory` last written.
    user_saved: Mutex<u64>,
    /// The website turned the machine's session away (ERROR 11 on a link): a sign-in is wanted.
    rejected: tokio::sync::Notify,
    /// The sign-ins since the engine started (`Engine::set_session`): an open made before the latest is of a session
    /// since replaced.
    signins: AtomicU64,
    /// A server refused the engine's protocol (ERROR 2).
    outdated: AtomicBool,
}

impl Shared {
    /// Whether the website refused the session seat `s` last opened with, and the machine signed in again since.
    fn refused_since(&self, s: &Seat) -> bool {
        s.refused_with.is_some_and(|w| w < self.signins.load(Ordering::SeqCst))
    }

    fn show(&self, character: &str, state: &'static str, why: impl Into<String>) {
        self.show_as(character, Shown { state, why: why.into(), faulted: false });
    }

    fn show_as(&self, character: &str, s: Shown) {
        self.hub.state(character, super::local::page_state(&s), &s.why);
        self.shown.lock().unwrap_or_else(|e| e.into_inner()).insert(character.to_ascii_lowercase(), s);
        self.hub.hosted();
    }

    /// Bot `character` stopped by its script's fault, `why`: not wanted running any more.
    fn faulted(&self, character: &str, why: &str) {
        self.stopped(character, why);
        self.show_as(character, Shown { state: "stopped", why: why.into(), faulted: true });
    }

    /// Bot `character` stopped for good, why: not wanted running any more. One stopped because a server refused the
    /// engine's protocol stays wanted running, so the next engine's start runs it again.
    fn stopped(&self, character: &str, why: &str) {
        self.show(character, "stopped", why);
        if why == OUT_OF_DATE {
            return;
        }
        let mut w = self.wanted.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(b) = w.iter_mut().find(|b| b.character.eq_ignore_ascii_case(character)) {
            b.running = false;
        }
        if let Err(e) = self.keep.save_bots(&w) {
            eprintln!("fastrsc-bots: {e}");
        }
        drop(w);
        self.hub.hosted();
    }

    fn save_user(&self) {
        let mut saved = self.user_saved.lock().unwrap_or_else(|e| e.into_inner());
        if let Some((v, bytes)) = self.users.read(&self.user, *saved) {
            match self.keep.save_user_memory(&bytes) {
                Ok(()) => *saved = v,
                Err(e) => eprintln!("fastrsc-bots: {e}"),
            }
        }
    }
}

/// What a world's thread is told.
enum Event {
    /// Bytes of seat's channel of its open `round`.
    Data(u32, u64, Vec<u8>),
    Opened(u32, u64, Result<Arc<Managed>, LinkErr>),
    Lost(u32, u64),
    Ended(u32, u64, End, Option<LinkErr>),
    Run(Wanted, Arc<Program>),
    Stop(String),
    /// The bot of a character's variables asked for.
    AskVars(String),
    /// The machine signed in again (`Engine::set_session`).
    SignedIn,
    Quit,
}

/// The engine: its worlds' threads and what they share.
pub struct Engine {
    cfg: Config,
    shared: Arc<Shared>,
    rt: tokio::runtime::Handle,
    /// The machine's session now: `cfg.session`, or the one signed in since.
    session: Mutex<String>,
    pools: Mutex<HashMap<String, Arc<LinkPool>>>,
    worlds: Mutex<HashMap<(String, u16), (Sender<Event>, JoinHandle<()>)>>,
}

impl Engine {
    /// The engine of `cfg`, its links on `rt`: each bot `bots.json` wants running started.
    pub fn start(cfg: Config, rt: tokio::runtime::Handle) -> Result<Arc<Engine>, String> {
        let keep = Keep::of(&cfg.folder);
        let wanted = keep.bots()?;
        let users = Arc::new(Users::new());
        users.hold(&cfg.user);
        if let Some(b) = keep.user_memory()? {
            if Kv::from_bytes(&b).is_none() || !users.load(&cfg.user, 1, &b) {
                return Err("the kept bot.userMemory does not read".into());
            }
        }
        let shared = Arc::new(Shared {
            keep,
            user: cfg.user.clone(),
            users,
            hub: Hub::default(),
            wanted: Mutex::new(wanted.clone()),
            shown: Mutex::new(HashMap::new()),
            user_saved: Mutex::new(1),
            rejected: tokio::sync::Notify::new(),
            signins: AtomicU64::new(0),
            outdated: AtomicBool::new(false),
        });
        let session = Mutex::new(cfg.session.clone());
        let e = Arc::new(Engine { cfg, shared, rt, session, pools: Mutex::default(), worlds: Mutex::default() });
        for w in wanted {
            if w.running {
                if let Err(why) = e.start_bot(w.clone()) {
                    e.shared.stopped(&w.character, &why);
                }
            } else {
                e.shared.show(&w.character, "stopped", "");
            }
        }
        Ok(e)
    }

    /// Each bot of `bots.json`, and what became of it.
    pub fn list(&self) -> Vec<(Wanted, Shown)> {
        let shown = self.shared.shown.lock().unwrap_or_else(|e| e.into_inner()).clone();
        let wanted = self.shared.wanted.lock().unwrap_or_else(|e| e.into_inner()).clone();
        wanted
            .into_iter()
            .map(|w| {
                let s = shown.get(&w.character.to_ascii_lowercase()).cloned();
                (w, s.unwrap_or(Shown { state: "stopped", why: String::new(), faulted: false }))
            })
            .collect()
    }

    /// Bot `w` wanted running, its script compiled afresh: one parked or waiting logs in again now, one running runs the
    /// new script from its next tick. `bots.json` written first.
    pub fn run(&self, w: Wanted) -> Result<(), String> {
        {
            let mut all = self.shared.wanted.lock().unwrap_or_else(|e| e.into_inner());
            let mut w = w.clone();
            w.running = true;
            match all.iter_mut().find(|b| b.character.eq_ignore_ascii_case(&w.character)) {
                Some(b) if (&b.realm, b.world) != (&w.realm, w.world) && self.running_on(b) => {
                    return Err(format!("{} runs on {} world {}: stop it first", b.character, b.realm, b.world));
                }
                Some(b) => *b = w,
                None => all.push(w),
            }
            self.shared.keep.save_bots(&all)?;
        }
        self.start_bot(w)
    }

    fn running_on(&self, b: &Wanted) -> bool {
        b.running && self.worlds.lock().unwrap_or_else(|e| e.into_inner()).contains_key(&(b.realm.clone(), b.world))
    }

    /// Bot `character` stopped by its owner: it logs out by the normal rules, or, parked, is let go of.
    pub fn stop(&self, character: &str) -> Result<(), String> {
        let w = {
            let all = self.shared.wanted.lock().unwrap_or_else(|e| e.into_inner());
            all.iter().find(|b| b.character.eq_ignore_ascii_case(character)).cloned()
        };
        let Some(w) = w else { return Err(format!("no bot {character}")) };
        self.shared.stopped(&w.character, "stopped");
        if let Some((tx, _)) = self.worlds.lock().unwrap_or_else(|e| e.into_inner()).get(&(w.realm.clone(), w.world)) {
            let _ = tx.send(Event::Stop(w.character));
        }
        Ok(())
    }

    /// Bot `w` assigned its realm, world and script, wanted running as it was: one running runs the script, compiled
    /// afresh, from its next tick, or moves to the world given. `bots.json` written first.
    pub fn assign(&self, w: Wanted) -> Result<(), String> {
        let was = {
            let all = self.shared.wanted.lock().unwrap_or_else(|e| e.into_inner());
            all.iter().find(|b| b.character.eq_ignore_ascii_case(&w.character)).cloned()
        };
        match was {
            Some(b) if b.running => {
                if (&b.realm, b.world) != (&w.realm, w.world) {
                    self.stop(&b.character)?;
                }
                self.run(Wanted { running: true, ..w })
            }
            _ => {
                let mut all = self.shared.wanted.lock().unwrap_or_else(|e| e.into_inner());
                let w = Wanted { running: false, ..w };
                match all.iter_mut().find(|b| b.character.eq_ignore_ascii_case(&w.character)) {
                    Some(b) => *b = w,
                    None => all.push(w),
                }
                self.shared.keep.save_bots(&all)?;
                drop(all);
                self.shared.hub.hosted();
                Ok(())
            }
        }
    }

    /// Bot `character` stopped and taken out of `bots.json`.
    pub fn remove(&self, character: &str) -> Result<(), String> {
        self.stop(character)?;
        let mut all = self.shared.wanted.lock().unwrap_or_else(|e| e.into_inner());
        all.retain(|b| !b.character.eq_ignore_ascii_case(character));
        self.shared.keep.save_bots(&all)?;
        drop(all);
        self.shared.hub.hosted();
        Ok(())
    }

    /// What the local page watches of the bots.
    pub fn hub(&self) -> &Hub {
        &self.shared.hub
    }

    /// Bot `character`'s variables asked for: its next tick's end renders them (`Hub::vars`).
    pub fn ask_vars(&self, character: &str) {
        let w = {
            let all = self.shared.wanted.lock().unwrap_or_else(|e| e.into_inner());
            all.iter().find(|b| b.character.eq_ignore_ascii_case(character)).cloned()
        };
        let Some(w) = w else { return };
        if let Some((tx, _)) = self.worlds.lock().unwrap_or_else(|e| e.into_inner()).get(&(w.realm, w.world)) {
            let _ = tx.send(Event::AskVars(w.character));
        }
    }

    /// Each world's bots logged out (docs/self-hosted-bots.md §7), wanted running still, so the next start runs them
    /// again: one the world does not let out in time held there as a lost connection, which the next start's OPEN takes
    /// up. Their memory written, and the worlds' threads ended.
    pub fn quit(&self) {
        let worlds: Vec<_> = self.worlds.lock().unwrap_or_else(|e| e.into_inner()).drain().collect();
        for (_, (tx, _)) in &worlds {
            let _ = tx.send(Event::Quit);
        }
        for (_, (_, h)) in worlds {
            let _ = h.join();
        }
        self.shared.save_user();
    }

    /// The machine signed in again as `session` (docs/self-hosted-bots.md §8.2): each bot's next open is made with it,
    /// at once. A bot waiting because the website refused the session it opened with logs in again now; the others as
    /// their waits end.
    pub async fn set_session(&self, session: &str) {
        *self.session.lock().unwrap_or_else(|e| e.into_inner()) = session.into();
        let pools: Vec<_> = self.pools.lock().unwrap_or_else(|e| e.into_inner()).values().cloned().collect();
        for p in pools {
            p.set_session(session).await;
        }
        self.shared.signins.fetch_add(1, Ordering::SeqCst);
        for (tx, _) in self.worlds.lock().unwrap_or_else(|e| e.into_inner()).values() {
            let _ = tx.send(Event::SignedIn);
        }
    }

    /// Whether a server refused the engine's protocol (ERROR 2): its bots stopped, wanted running still.
    pub fn outdated(&self) -> bool {
        self.shared.outdated.load(Ordering::SeqCst)
    }

    /// Completes once a link meets the website's refusal of the machine's session, after this is called.
    pub async fn rejected(&self) {
        self.shared.rejected.notified().await
    }

    fn start_bot(&self, w: Wanted) -> Result<(), String> {
        let realm = *self.cfg.realms.get(&w.realm).ok_or_else(|| format!("no realm {} here", w.realm))?;
        let link = self
            .cfg
            .links
            .get(&(w.realm.clone(), w.world))
            .ok_or_else(|| format!("{} world {} has no link", w.realm, w.world))?
            .clone();
        let program = Arc::new((self.cfg.compile)(&self.cfg.folder, &w.script)?);
        self.shared.show(&w.character, "starting", "");
        let pool = self
            .pools
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .entry(link.clone())
            .or_insert_with(|| {
                let mut o = self.cfg.link.clone();
                o.open_timeout = OPEN_WAIT;
                LinkPool::new(&link, &self.session.lock().unwrap_or_else(|e| e.into_inner()), o, MAX_LINKS)
            })
            .clone();
        let mut worlds = self.worlds.lock().unwrap_or_else(|e| e.into_inner());
        let key = (w.realm.clone(), w.world);
        if !worlds.contains_key(&key) {
            let (tx, rx) = channel();
            let (name, number, shared, rt, words) =
                (w.realm.clone(), w.world, self.shared.clone(), self.rt.clone(), self.cfg.sleep_words.clone());
            let ttx = tx.clone();
            // The fleet is the thread's own: made there.
            let h = std::thread::Builder::new()
                .name(format!("world-{}-{}", w.realm, w.world))
                .spawn(move || {
                    let mut world = World::new(&name, number, realm, shared, pool, rt, ttx);
                    world.fleet.sleep_words = words;
                    world.run(rx)
                })
                .map_err(|e| format!("a world's thread: {e}"))?;
            worlds.insert(key.clone(), (tx, h));
        }
        let _ = worlds[&key].0.send(Event::Run(w, program));
        Ok(())
    }
}

/// The website turned the machine's session away.
fn rejects_the_session(e: &LinkErr) -> bool {
    matches!(e, LinkErr::Server { code, .. } if *code == fastrsc_botlink::wire::SESSION_REJECTED as i64)
}

/// Whether `e` is a server's refusal of the engine's protocol (ERROR 2).
fn refuses_the_protocol(e: &LinkErr) -> bool {
    matches!(e, LinkErr::Server { code, .. } if *code == fastrsc_botlink::wire::UNSUPPORTED as i64)
}

/// A seat of the world's: its bot's character and channel.
struct Seat {
    character: String,
    /// Its open's number: the events of an earlier one are stale.
    round: u64,
    channel: Option<Arc<Managed>>,
    /// Its parking or its seat's end is seen to.
    handled: bool,
    tries: Tries,
    /// When it got in the world, while it is.
    entered: Option<Instant>,
    /// When it logs in again by itself.
    due: Option<Instant>,
    /// Why it stops for good at its next parking, beside what its world told: its character not the session's, or
    /// taken over.
    fatal: Option<String>,
    /// What it runs: run afresh after the engine's own fault in its turn.
    spec: Option<Spec>,
    /// Its world's `idle_timer`, as its channel's RULES last told it.
    idle_ms: Option<i64>,
    /// The sign-in its last open was made with (`Shared::signins`), and that sign-in where the website refused it.
    opened_with: u64,
    refused_with: Option<u64>,
}

/// One world's thread.
struct World {
    realm: String,
    world: u16,
    tick_ms: u32,
    fleet: Fleet<'static>,
    views: ChannelWorld<'static, 'static>,
    gather: Gather,
    grid: Grid,
    seats: HashMap<u32, Seat>,
    next_seat: u32,
    shared: Arc<Shared>,
    pool: Arc<LinkPool>,
    rt: tokio::runtime::Handle,
    tx: Sender<Event>,
    /// The tick last handed to the fleet.
    tick: u32,
    /// Ending: each bot logging out, until this.
    quitting: Option<Instant>,
}

impl World {
    fn new(
        name: &str,
        world: u16,
        realm: &'static Realm<'static>,
        shared: Arc<Shared>,
        pool: Arc<LinkPool>,
        rt: tokio::runtime::Handle,
        tx: Sender<Event>,
    ) -> World {
        let mut fleet = Fleet::new(realm, world, 1);
        // No bucket (§9): no tick is sat out, and one runs until it is a runaway.
        fleet.unbudgeted = true;
        fleet.park = true;
        fleet.wait = true;
        // Each bot's notes, turns, chat and variables for the local page (`hub`), as its watch asks them.
        fleet.reports = true;
        fleet.users = shared.users.clone();
        let mut w = World {
            realm: name.into(),
            world,
            tick_ms: realm.place.rules.tick_ms,
            fleet,
            views: ChannelWorld::new(realm),
            gather: Gather::new(world),
            grid: Grid::new(u64::from(realm.place.rules.tick_ms) * 1_000_000),
            seats: HashMap::new(),
            next_seat: 1,
            shared,
            pool,
            rt,
            tx,
            tick: 0,
            quitting: None,
        };
        match w.shared.keep.world_memory(name, world).map(|b| b.map(|b| Image::from_bytes(&b))) {
            Ok(Some(Some(img))) => {
                w.fleet.memory(&w.shared.user).borrow_mut().set_world(img);
            }
            Ok(Some(None)) => eprintln!("fastrsc-bots: {name} world {world}: its kept bot.worldMemory does not read"),
            Ok(None) => {}
            Err(e) => eprintln!("fastrsc-bots: {e}"),
        }
        w
    }

    fn run(mut self, rx: Receiver<Event>) {
        let mut first_waiting: Option<Instant> = None;
        let mut saved = Instant::now();
        loop {
            let now = Instant::now();
            let mut wake = saved + SAVE_EVERY;
            if let Some(t) = first_waiting {
                wake = wake.min(t + GATHER_WAIT);
            }
            for s in self.seats.values() {
                if let Some(d) = s.due {
                    wake = wake.min(d);
                }
            }
            if let Some(end) = self.quitting {
                wake = wake.min(end);
            }
            match rx.recv_timeout(wake.saturating_duration_since(now)) {
                Err(RecvTimeoutError::Disconnected) => break,
                Ok(e) => self.event(e),
                Err(RecvTimeoutError::Timeout) => {}
            }
            while let Ok(e) = rx.try_recv() {
                self.event(e);
            }
            let now = Instant::now();
            if self.gather.waiting() {
                first_waiting.get_or_insert(now);
            }
            let waited = first_waiting.is_some_and(|t| now >= t + GATHER_WAIT);
            for t in self.gather.due(waited) {
                self.tick(t);
            }
            first_waiting = if self.gather.waiting() { first_waiting.filter(|_| !waited).or(Some(now)) } else { None };
            self.review();
            for (&id, s) in &mut self.seats {
                if s.due.is_some_and(|d| d <= now) {
                    s.due = None;
                    s.handled = false;
                    self.shared.show(&s.character, "starting", "");
                    if self.fleet.bot(id).is_some_and(|b| matches!(b.life, Life::Parked(_))) {
                        self.fleet.resume(id);
                    } else if let Some(spec) = s.spec.clone() {
                        run_watched(&mut self.fleet, &self.shared.hub, self.world, id, spec);
                    }
                }
            }
            if let Some(f) = self.fleet.open_now() {
                self.route(f);
            }
            if now >= saved + SAVE_EVERY {
                self.save();
                saved = now;
            }
            if self.quitting.is_some_and(|end| now >= end || !self.in_world()) {
                break;
            }
        }
        self.quit();
    }

    /// Whether a bot here is logged in, logging in or logging out.
    fn in_world(&self) -> bool {
        self.seats.keys().any(|&id| {
            self.fleet.bot(id).is_some_and(|b| matches!(b.life, Life::New | Life::Running | Life::Leaving(_)))
        })
    }

    /// The engine ending: each bot logs out, by the world's rules, wanted running still, so the next start runs it
    /// again; none logs in again meanwhile.
    fn begin_quitting(&mut self) {
        if self.quitting.is_some() {
            return;
        }
        self.quitting = Some(Instant::now() + QUIT_WAIT);
        let ids: Vec<u32> = self.seats.keys().copied().collect();
        for id in ids {
            if let Some(s) = self.seats.get_mut(&id) {
                s.due = None;
            }
            self.fleet.leave(id);
        }
    }

    /// The bots still logged in let go of, their players held in the world as lost connections, which the next start's
    /// OPENs take up; the memory written.
    fn quit(mut self) {
        if let Some(f) = self.fleet.detach_all() {
            self.route(f);
        }
        self.save();
    }

    fn event(&mut self, e: Event) {
        match e {
            Event::Data(id, round, b) => {
                if self.seats.get(&id).is_some_and(|s| s.round == round) {
                    if let Err(m) = self.gather.data(id, &b) {
                        eprintln!("fastrsc-bots: {}: its channel broke the protocol: {m}", self.name(id));
                        self.end_channel(id);
                        self.gather.control(Control { kind: CLOSED, seat: id, code: CLOSED_ERROR });
                    }
                    for (seat, idle) in self.gather.rules() {
                        if let Some(s) = self.seats.get_mut(&seat) {
                            s.idle_ms = Some(i64::from(idle));
                        }
                    }
                }
            }
            Event::Opened(id, round, r) => {
                let Some(s) = self.seats.get_mut(&id).filter(|s| s.round == round) else {
                    if let Ok(m) = r {
                        m.close();
                    }
                    return;
                };
                match r {
                    Ok(m) => {
                        let code = m.current().map_or(0, |c| c.code() as u8);
                        s.channel = Some(m);
                        opened(&mut self.gather, id, code);
                    }
                    Err(e) => {
                        let code = match &e {
                            LinkErr::Refused { status: Status::Refused, code, .. } => *code as u8,
                            LinkErr::Refused { status: Status::NotYours, .. } => {
                                s.fatal = Some("not a character of this session's user".into());
                                0
                            }
                            _ => 0,
                        };
                        if rejects_the_session(&e) {
                            s.refused_with = Some(s.opened_with);
                            self.shared.rejected.notify_waiters();
                        }
                        if refuses_the_protocol(&e) {
                            s.fatal = Some(OUT_OF_DATE.into());
                            self.shared.outdated.store(true, Ordering::SeqCst);
                        }
                        eprintln!("fastrsc-bots: {}: {}", s.character, e.message());
                        self.gather.control(Control { kind: REFUSED, seat: id, code });
                    }
                }
            }
            Event::Lost(id, round) => {
                if self.seats.get(&id).is_some_and(|s| s.round == round) {
                    self.gather.forget(id);
                    self.views.forget(id);
                    self.fleet.reattach(id);
                }
            }
            Event::Ended(id, round, why, error) => {
                let Some(s) = self.seats.get_mut(&id).filter(|s| s.round == round) else { return };
                s.round += 1;
                s.channel = None;
                let code = match why {
                    End::Closed => None,
                    End::ClosedByServer => Some(CLOSED_UNKNOWN),
                    End::LinkLost => Some(CLOSED_CONNECTION_LOST),
                    End::LinkRules => Some(CLOSED_ERROR),
                    End::TakenOver => {
                        s.fatal = Some("taken over by another session".into());
                        Some(CLOSED_SESSION_LOST)
                    }
                };
                if let Some(e) = error {
                    if rejects_the_session(&e) {
                        s.refused_with = Some(s.opened_with);
                        self.shared.rejected.notify_waiters();
                    }
                    if refuses_the_protocol(&e) {
                        s.fatal = Some(OUT_OF_DATE.into());
                        self.shared.outdated.store(true, Ordering::SeqCst);
                    }
                    eprintln!("fastrsc-bots: {}: {}", s.character, e.message());
                }
                self.gather.forget(id);
                self.views.forget(id);
                // After any CLOSED its channel gave, which the fleet takes first.
                if let Some(code) = code {
                    self.gather.control(Control { kind: CLOSED, seat: id, code });
                }
            }
            Event::Run(w, program) => {
                let id = match self.seats.iter().find(|(_, s)| s.character.eq_ignore_ascii_case(&w.character)) {
                    Some((&id, _)) => id,
                    None => {
                        let id = self.next_seat;
                        self.next_seat += 1;
                        let s = Seat {
                            character: w.character.clone(),
                            round: 0,
                            channel: None,
                            handled: false,
                            tries: Tries::default(),
                            entered: None,
                            due: None,
                            fatal: None,
                            spec: None,
                            idle_ms: None,
                            opened_with: 0,
                            refused_with: None,
                        };
                        self.seats.insert(id, s);
                        id
                    }
                };
                let s = self.seats.get_mut(&id).expect("its seat");
                s.due = None;
                s.handled = false;
                s.fatal = None;
                s.refused_with = None;
                s.tries = Tries::default();
                if self.fleet.bot(id).is_none_or(|b| matches!(b.life, Life::Gone(_))) {
                    let kept = self.shared.keep.bot_memory(&w.character).map(|b| b.map(|b| Image::from_bytes(&b)));
                    let memory = self.fleet.memory(&self.shared.user);
                    match kept {
                        Ok(Some(Some(img))) => {
                            memory.borrow_mut().set_bot(&w.character, img);
                        }
                        Ok(Some(None)) => eprintln!("fastrsc-bots: {}: its kept bot.memory does not read", w.character),
                        Ok(None) => {}
                        Err(e) => eprintln!("fastrsc-bots: {e}"),
                    }
                }
                let spec = Spec {
                    id: u64::from(id),
                    user: self.shared.user.clone(),
                    name: w.character,
                    token: String::new(),
                    program,
                    mine: Vec::new(),
                };
                s.spec = Some(spec.clone());
                run_watched(&mut self.fleet, &self.shared.hub, self.world, id, spec);
            }
            Event::Stop(character) => {
                if let Some((&id, s)) =
                    self.seats.iter_mut().find(|(_, s)| s.character.eq_ignore_ascii_case(&character))
                {
                    s.due = None;
                    s.handled = true;
                    self.fleet.leave(id);
                }
            }
            Event::AskVars(character) => {
                if let Some((&id, _)) = self.seats.iter().find(|(_, s)| s.character.eq_ignore_ascii_case(&character)) {
                    self.gather.control(Control { kind: ASK_VARS, seat: id, code: 0 });
                }
            }
            Event::SignedIn => {
                let now = Instant::now();
                for s in self.seats.values_mut() {
                    if s.due.is_some() && self.shared.refused_since(s) {
                        s.due = Some(now);
                    }
                }
            }
            Event::Quit => self.begin_quitting(),
        }
    }

    fn name(&self, id: u32) -> String {
        self.seats.get(&id).map_or_else(|| format!("seat {id}"), |s| s.character.clone())
    }

    /// Seat `id`'s channel let go of, its events from here on stale.
    fn end_channel(&mut self, id: u32) {
        if let Some(s) = self.seats.get_mut(&id) {
            s.round += 1;
            if let Some(m) = s.channel.take() {
                m.close();
            }
        }
        self.gather.forget(id);
        self.views.forget(id);
    }

    fn tick(&mut self, mut t: crate::link::Tick) {
        for (id, m) in self.views.ended(t.tick, &mut t.seats) {
            eprintln!("fastrsc-bots: {}: a VIEW record not read: {m}", self.name(id));
            self.end_channel(id);
            self.gather.control(Control { kind: CLOSED, seat: id, code: CLOSED_ERROR });
        }
        self.tick = t.tick;
        let deadline = self.gather.arrived(t.tick).map(|at| self.grid.deadline(t.tick, at));
        let mut frames = Vec::new();
        let mut clock = crate::serve::now_ns;
        self.fleet.tick(&t, &self.views, deadline, &mut clock, false, &mut |f| frames.push(f));
        for f in frames {
            self.route(f);
        }
    }

    /// A fleet's frame to its seats' channels.
    fn route(&mut self, f: ToServer) {
        self.watched(&f);
        let mut out = Vec::new();
        asks(f, &mut |id, a| out.push((id, a)));
        for (id, a) in out {
            let Some(s) = self.seats.get_mut(&id) else { continue };
            match a {
                Ask::Open { username, interests } => {
                    if let Some(c) = s.channel.as_ref().and_then(|m| m.current()).filter(|c| !c.is_ended()) {
                        // Open still: its login stands.
                        opened(&mut self.gather, id, c.code() as u8);
                        continue;
                    }
                    s.round += 1;
                    s.opened_with = self.shared.signins.load(Ordering::SeqCst);
                    let round = s.round;
                    self.open(id, round, username, interests);
                }
                Ask::Send(b) => {
                    if let Some(m) = &s.channel {
                        m.send(&b);
                    }
                }
                Ask::Close => self.end_channel(id),
            }
        }
    }

    /// What a fleet's frame tells of its bots that the local page watches (`Hub`): their notes, turns, lines heard and
    /// variables.
    fn watched(&self, f: &ToServer) {
        let ToServer::Commands { entries, .. } = f else { return };
        let hub = &self.shared.hub;
        for (seat, e) in entries {
            let Some(s) = self.seats.get(seat) else { continue };
            let name = &s.character;
            match e {
                Entry::Notes { status, whole, log } => hub.notes(name, self.tick, status.as_deref(), *whole, log),
                Entry::Cpu { turn, taken, .. } => hub.cpu(name, self.tick, *turn, *taken),
                Entry::Heard(lines) => hub.heard(name, self.tick, lines),
                Entry::Vars(json) => hub.vars(name, self.tick, json),
                _ => {}
            }
        }
    }

    fn open(&self, id: u32, round: u64, username: String, interests: u16) {
        let r = OpenRequest {
            world: i32::from(self.world),
            version: VERSION,
            username,
            uid: 0,
            limits: interests.to_be_bytes().to_vec(),
            reattach_only: false,
        };
        let tx = self.tx.clone();
        let receiver: fastrsc_botlink::client::link::Receiver = Arc::new(move |b: &[u8]| {
            tx.send(Event::Data(id, round, b.to_vec())).map_err(|_| "the world's thread is gone".to_string())
        });
        let listener: Arc<dyn Listener> = Arc::new(Told { tx: Mutex::new(self.tx.clone()), id, round });
        let (pool, tx) = (self.pool.clone(), self.tx.clone());
        self.rt.spawn(async move {
            let r = pool.open_managed(r, receiver, listener).await;
            let _ = tx.send(Event::Opened(id, round, r));
        });
    }

    /// What became of each bot since: in the world, parked (it waits, or stops for good), gone.
    fn review(&mut self) {
        let now = Instant::now();
        let mut leave = Vec::new();
        for (&id, s) in &mut self.seats {
            let Some(b) = self.fleet.bot(id) else { continue };
            if self.quitting.is_some() {
                if matches!(b.life, Life::Gone(_) | Life::Parked(_)) && !s.handled {
                    s.handled = true;
                    self.shared.show(&s.character, "stopped", "The bot engine stopped");
                }
                continue;
            }
            match &b.life {
                Life::Running if b.seat.in_world => {
                    if s.entered.is_none() {
                        s.entered = Some(now);
                        s.refused_with = None;
                        s.tries.entered();
                        self.shared.show(&s.character, "running", "");
                    }
                }
                Life::Parked(p) if !s.handled => {
                    s.handled = true;
                    let stayed = s.entered.take().map_or(0, |t| now.duration_since(t).as_millis() as i64);
                    let next = match s.fatal.take() {
                        Some(why) => Next::Stop(why),
                        None => s.tries.next(*p, i64::from(id), stayed, self.tick_ms, s.idle_ms.unwrap_or(IDLE_MS)),
                    };
                    match next {
                        Next::Stop(why) => {
                            self.shared.stopped(&s.character, &why);
                            leave.push(id);
                        }
                        Next::After(d) => {
                            // Signed in again since the refused open: no wait.
                            let d = if self.shared.refused_since(s) { Duration::ZERO } else { d };
                            s.due = Some(now + d);
                            self.shared.show(&s.character, "waiting", format!("{p}: again in {} s", d.as_secs()));
                        }
                    }
                }
                Life::Gone(g) if !s.handled => {
                    s.handled = true;
                    let stayed = s.entered.take().map_or(0, |t| now.duration_since(t).as_millis() as i64);
                    match b.fault.clone() {
                        // The engine's own fault, not its script's: it runs afresh after a wait, as the hosted
                        // engine's do (`fastrsc_engine_link::engine_fault`).
                        Some(why) if fastrsc_engine_link::engine_fault(&why) => {
                            let p = crate::fleet::Parked::Closed(CLOSED_ERROR);
                            let idle = s.idle_ms.unwrap_or(IDLE_MS);
                            if let Next::After(d) = s.tries.next(p, i64::from(id), stayed, self.tick_ms, idle) {
                                s.due = Some(now + d);
                                self.shared.show(&s.character, "waiting", format!("{why}: again in {} s", d.as_secs()));
                            }
                        }
                        Some(why) => self.shared.faulted(&s.character, &why),
                        None => self.shared.stopped(&s.character, &g.to_string()),
                    }
                }
                _ => {}
            }
        }
        for id in leave {
            self.fleet.leave(id);
        }
        self.fleet.prune();
    }

    /// The memory changed written.
    fn save(&mut self) {
        let user = self.shared.user.clone();
        let memory = self.fleet.memory(&user);
        let changed = memory.borrow_mut().take_changed();
        for name in changed.bots {
            if let Some(img) = memory.borrow().bot(&name)
                && let Err(e) = self.shared.keep.save_bot_memory(&name, &img.to_bytes())
            {
                eprintln!("fastrsc-bots: {e}");
            }
        }
        if changed.world
            && let Err(e) =
                self.shared.keep.save_world_memory(&self.realm, self.world, &memory.borrow().world().to_bytes())
        {
            eprintln!("fastrsc-bots: {e}");
        }
        self.shared.save_user();
    }
}

/// Seat `id` runs `spec` afresh: its notes begin anew on the page.
fn run_watched(fleet: &mut Fleet<'static>, hub: &Hub, world: u16, id: u32, spec: Spec) {
    hub.started(&spec.name, world, spec.program.templates());
    fleet.run(id, spec);
}

/// Seat `id`'s login opened, `code` its channel's: its bot watched by its page and its list from then on, each login
/// afresh (a login again forgets its watch, `Fleet::relog`), so its notes, turns, lines and variables come in the
/// fleet's frames for the page (`World::watched`).
fn opened(gather: &mut Gather, id: u32, code: u8) {
    gather.control(Control { kind: OPENED, seat: id, code });
    gather.control(Control { kind: WATCH, seat: id, code: WATCH_PAGE | WATCH_LIST });
}

/// A managed channel's news, to its world's thread.
struct Told {
    tx: Mutex<Sender<Event>>,
    id: u32,
    round: u64,
}

impl Listener for Told {
    fn lost(&self) {
        let _ = self.tx.lock().unwrap_or_else(|e| e.into_inner()).send(Event::Lost(self.id, self.round));
    }

    fn reattached(&self, _c: &Arc<Channel>) {}

    fn ended(&self, why: End, error: Option<LinkErr>) {
        let _ = self.tx.lock().unwrap_or_else(|e| e.into_inner()).send(Event::Ended(self.id, self.round, why, error));
    }
}
