//! `fastrsc.server.net.BotWatch`: the worlds' hosted bots as their owners watch them (docs/hosted-engine.md §13): a
//! watcher is a map page's, of one character's bot; each tick the game thread takes each watched bot's part, its state,
//! its turn of the tick, the lines its player was shown, its notes (its status and its log, [`bot_notes`]) and its
//! variables when asked, and the watch's thread writes it to the bot's watchers as JSON. An owner's list of bots
//! watches its bots' statuses alone ([`BotWatch::watch_list`]). A deliberate deviation (design §2, D-hosted-engine).

use super::bot_notes;
use super::engine_frames;
use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicBool, AtomicI64, Ordering};
use std::sync::mpsc::{Receiver, SyncSender, TrySendError};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError, RwLock};
use std::time::Instant;

/// The most bots one login watches at once.
pub const PER_LOGIN: usize = 8;
/// The most watchers on the JVM.
pub const MOST: usize = 512;
/// The most lines of a bot's part of a tick.
pub const LINES_A_TICK: usize = 32;
/// The most characters of a line.
pub const LINE_MOST: usize = 240;
/// The least time between two asks of a bot's variables.
pub const VARS_EVERY_NANOS: i64 = 1_000_000_000;
/// The ticks of parts waiting for the writer.
pub const QUEUE: usize = 256;

/// [`BotWatch::take`]'s bits: a watcher is new to the bot; its variables are to be asked for.
pub const FRESH: i32 = 1;
pub const ASK: i32 = 2;

/// Where a watcher's parts go: an event and its JSON, from the watch's thread, never blocking.
pub trait Viewer: Send + Sync {
    fn event(&self, event: &str, json: &str);
}

/// A watcher of the bot of character `name`, as [`fold`] folds it, for login `login`.
pub struct Watcher {
    viewer: Arc<dyn Viewer>,
    login: String,
    name: String,
    /// A part of every kind is to go next, as to a watcher new to the bot.
    fresh: AtomicBool,
    /// Its page asked for the bot's variables.
    vars_asked: AtomicBool,
    /// A list's watcher: the names of its bots, each sent its status alone; None for a page's.
    names: Option<Vec<String>>,
    /// Of a list's bots, those it is new to. Taken under the watch's lock.
    new_to: Mutex<HashSet<String>>,
}

impl Watcher {
    fn new_to(&self) -> MutexGuard<'_, HashSet<String>> {
        self.new_to.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// A bot's parts of one tick, as the game thread took them: its notes' `status` where it changed or the part is full,
/// None else; its log's entries since the last part, or all its ring with `log_whole`, None for none; its program's
/// SHA-256 and `templates` where the part is full or its program changed, None else.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Part {
    pub name: String,
    pub world: i32,
    pub tick: i32,
    pub full: bool,
    pub state: i32,
    pub why: String,
    pub turn: i32,
    pub taken: i64,
    pub bucket: i64,
    /// Each `[kind, from, text]`.
    pub lines: Vec<[String; 3]>,
    pub vars: Option<String>,
    pub status: Option<String>,
    pub log_whole: bool,
    pub log: Option<Vec<String>>,
    pub program: Option<String>,
    pub templates: Option<String>,
}

#[derive(Default)]
struct Watchers {
    by_name: HashMap<String, Vec<Arc<Watcher>>>,
    /// The lists watching each bot.
    lists: HashMap<String, Vec<Arc<Watcher>>>,
    per_login: HashMap<String, usize>,
    count: usize,
    writer: Option<SyncSender<Vec<Part>>>,
    closed: bool,
}

pub struct BotWatch {
    inner: Arc<Mutex<Watchers>>,
    any: AtomicBool,
    /// The names watched, read by the game threads: a copy made at each change.
    names: RwLock<Arc<HashSet<String>>>,
    listed: RwLock<Arc<HashSet<String>>>,
    log: Arc<dyn Fn(&str) + Send + Sync>,
    epoch: Instant,
    /// The parts written, their bytes, and the time the game threads and the writer spent on them.
    pub parts: Arc<AtomicI64>,
    pub bytes: Arc<AtomicI64>,
    pub game_nanos: AtomicI64,
    pub write_nanos: Arc<AtomicI64>,
}

fn lock(m: &Mutex<Watchers>) -> MutexGuard<'_, Watchers> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

/// A character's name as the watch keys it: lower case, its spaces and underscores one.
pub fn fold(name: &str) -> String {
    fastrsc_bot_transport::bot_transport::BotTransport::sanitize(name).to_lowercase().replace('_', " ")
}

impl BotWatch {
    pub fn new(log: Arc<dyn Fn(&str) + Send + Sync>) -> BotWatch {
        BotWatch {
            inner: Arc::new(Mutex::new(Watchers::default())),
            any: AtomicBool::new(false),
            names: RwLock::new(Arc::new(HashSet::new())),
            listed: RwLock::new(Arc::new(HashSet::new())),
            log,
            epoch: Instant::now(),
            parts: Arc::new(AtomicI64::new(0)),
            bytes: Arc::new(AtomicI64::new(0)),
            game_nanos: AtomicI64::new(0),
            write_nanos: Arc::new(AtomicI64::new(0)),
        }
    }

    /// `System.nanoTime()` as the watch counts it.
    pub fn nanos(&self) -> i64 {
        self.epoch.elapsed().as_nanos() as i64
    }

    /// Whether any bot is watched.
    pub fn any(&self) -> bool {
        self.any.load(Ordering::SeqCst)
    }

    fn renamed(&self, w: &Watchers) {
        *self.names.write().unwrap_or_else(PoisonError::into_inner) = Arc::new(w.by_name.keys().cloned().collect());
    }

    /// `viewer` watches the bot of character `name` for `login` from now on; none where the login or the JVM watches
    /// as many as it may.
    pub fn watch(&self, viewer: Arc<dyn Viewer>, login: &str, name: &str) -> Option<Arc<Watcher>> {
        let mut w = lock(&self.inner);
        if w.count >= MOST || w.per_login.get(login).copied().unwrap_or(0) >= PER_LOGIN {
            return None;
        }
        let watcher = Arc::new(Watcher {
            viewer,
            login: login.to_string(),
            name: fold(name),
            fresh: AtomicBool::new(true),
            vars_asked: AtomicBool::new(false),
            names: None,
            new_to: Mutex::new(HashSet::new()),
        });
        w.by_name.entry(watcher.name.clone()).or_default().push(watcher.clone());
        *w.per_login.entry(login.to_string()).or_insert(0) += 1;
        w.count += 1;
        self.any.store(true, Ordering::SeqCst);
        self.renamed(&w);
        self.start(&mut w);
        Some(watcher)
    }

    fn relisted(&self, w: &Watchers) {
        *self.listed.write().unwrap_or_else(PoisonError::into_inner) = Arc::new(w.lists.keys().cloned().collect());
    }

    /// `viewer` watches the statuses of the bots of characters `characters`, an owner's list of them, for `login` from
    /// now on: a `botStatus` event of each as it changes ([`status_json`]). It counts as one bot watched; None where
    /// the login or the JVM watches as many as it may.
    pub fn watch_list(&self, viewer: Arc<dyn Viewer>, login: &str, characters: &[String]) -> Option<Arc<Watcher>> {
        let mut w = lock(&self.inner);
        if w.count >= MOST || w.per_login.get(login).copied().unwrap_or(0) >= PER_LOGIN {
            return None;
        }
        let mut folded: Vec<String> = Vec::new();
        for c in characters {
            let f = fold(c);
            if !folded.contains(&f) {
                folded.push(f);
            }
        }
        let watcher = Arc::new(Watcher {
            viewer,
            login: login.to_string(),
            name: String::new(),
            fresh: AtomicBool::new(false),
            vars_asked: AtomicBool::new(false),
            new_to: Mutex::new(folded.iter().cloned().collect()),
            names: Some(folded),
        });
        for n in watcher.names.as_deref().unwrap_or_default() {
            w.lists.entry(n.clone()).or_default().push(watcher.clone());
        }
        *w.per_login.entry(login.to_string()).or_insert(0) += 1;
        w.count += 1;
        self.any.store(true, Ordering::SeqCst);
        self.relisted(&w);
        self.start(&mut w);
        Some(watcher)
    }

    /// `watcher` watches no more.
    pub fn unwatch(&self, watcher: &Arc<Watcher>) {
        let mut w = lock(&self.inner);
        if let Some(names) = &watcher.names {
            let mut was = false;
            for n in names {
                if let Some(l) = w.lists.get_mut(n)
                    && let Some(at) = l.iter().position(|x| Arc::ptr_eq(x, watcher))
                {
                    l.remove(at);
                    was = true;
                    if l.is_empty() {
                        w.lists.remove(n);
                    }
                }
            }
            if was {
                self.relisted(&w);
                if let Some(n) = w.per_login.get_mut(&watcher.login) {
                    if *n > 1 {
                        *n -= 1;
                    } else {
                        w.per_login.remove(&watcher.login);
                    }
                }
                w.count -= 1;
                self.any.store(w.count > 0, Ordering::SeqCst);
            }
            return;
        }
        let Some(l) = w.by_name.get_mut(&watcher.name) else { return };
        let Some(at) = l.iter().position(|x| Arc::ptr_eq(x, watcher)) else { return };
        l.remove(at);
        if l.is_empty() {
            w.by_name.remove(&watcher.name);
            self.renamed(&w);
        }
        if let Some(n) = w.per_login.get_mut(&watcher.login) {
            if *n > 1 {
                *n -= 1;
            } else {
                w.per_login.remove(&watcher.login);
            }
        }
        w.count -= 1;
        self.any.store(w.count > 0, Ordering::SeqCst);
    }

    /// `watcher`'s page asks for its bot's variables: asked of the engine at the next tick no sooner than a second on.
    pub fn ask_vars(&self, watcher: &Watcher) {
        watcher.vars_asked.store(true, Ordering::SeqCst);
    }

    /// Whether the bot of `name`, folded, is watched by a page of it.
    pub fn watched(&self, name: &str) -> bool {
        self.names.read().unwrap_or_else(PoisonError::into_inner).contains(name)
    }

    /// Whether the bot of `name`, folded, is watched by its owner's list.
    pub fn listed(&self, name: &str) -> bool {
        self.listed.read().unwrap_or_else(PoisonError::into_inner).contains(name)
    }

    /// Of the watchers of `name`, folded: whether any is new to it (each now not), and whether its variables are to
    /// be asked of the engine at `nanos` (`asked_at` the last ask's time, the asks taken where they are).
    pub fn take(&self, name: &str, nanos: i64, asked_at: i64) -> i32 {
        let w = lock(&self.inner);
        let mut out = 0;
        for x in w.lists.get(name).map(Vec::as_slice).unwrap_or_default() {
            if x.new_to().remove(name) {
                out |= FRESH;
            }
        }
        let Some(l) = w.by_name.get(name) else { return out };
        let due = nanos.wrapping_sub(asked_at) >= VARS_EVERY_NANOS || asked_at == i64::MIN;
        for x in l {
            if x.fresh.swap(false, Ordering::SeqCst) {
                out |= FRESH;
            }
            if due && x.vars_asked.swap(false, Ordering::SeqCst) {
                out |= ASK;
            }
        }
        out
    }

    /// A tick's parts from a game thread, written on the watch's thread; past [`QUEUE`] dropped, their bots' watchers
    /// sent all afresh.
    pub fn post(&self, tick: Vec<Part>) {
        if tick.is_empty() {
            return;
        }
        let sender = lock(&self.inner).writer.clone();
        let refused = match sender {
            Some(s) => match s.try_send(tick) {
                Ok(()) => return,
                Err(TrySendError::Full(t) | TrySendError::Disconnected(t)) => t,
            },
            None => tick,
        };
        let w = lock(&self.inner);
        for p in &refused {
            for x in w.by_name.get(&p.name).map(Vec::as_slice).unwrap_or_default() {
                x.fresh.store(true, Ordering::SeqCst);
            }
            for x in w.lists.get(&p.name).map(Vec::as_slice).unwrap_or_default() {
                x.new_to().insert(p.name.clone());
            }
        }
    }

    fn start(&self, w: &mut Watchers) {
        if w.writer.is_some() || w.closed {
            return;
        }
        let (tx, rx) = std::sync::mpsc::sync_channel(QUEUE);
        w.writer = Some(tx);
        let inner = self.inner.clone();
        let log = self.log.clone();
        let (parts, bytes, write_nanos) = (self.parts.clone(), self.bytes.clone(), self.write_nanos.clone());
        let started = std::thread::Builder::new()
            .name("bot-watch".to_string())
            .spawn(move || write(rx, &inner, &*log, &parts, &bytes, &write_nanos));
        if let Err(e) = started {
            (self.log)(&format!("the bot watch's writer did not start: {e}"));
            w.writer = None;
        }
    }

    pub fn close(&self) {
        let mut w = lock(&self.inner);
        w.closed = true;
        w.writer = None;
    }
}

fn write(
    rx: Receiver<Vec<Part>>,
    inner: &Mutex<Watchers>,
    log: &(dyn Fn(&str) + Send + Sync),
    parts: &AtomicI64,
    bytes: &AtomicI64,
    write_nanos: &AtomicI64,
) {
    while let Ok(tick) = rx.recv() {
        let t0 = Instant::now();
        for mut p in tick {
            let (to, listing): (Vec<Arc<Watcher>>, Vec<Arc<Watcher>>) = {
                let w = lock(inner);
                (w.by_name.get(&p.name).cloned().unwrap_or_default(), w.lists.get(&p.name).cloned().unwrap_or_default())
            };
            if !listing.is_empty() && (p.status.is_some() || p.templates.is_some()) {
                let json = status_json(&p);
                parts.fetch_add(1, Ordering::Relaxed);
                bytes.fetch_add(json.len() as i64 * listing.len() as i64, Ordering::Relaxed);
                for w in &listing {
                    w.viewer.event("botStatus", &json);
                }
            }
            if to.is_empty() {
                continue;
            }
            if let Some(v) = &p.vars
                && !object(v)
            {
                log(&format!("world {}: {}'s variables not a JSON object: not sent", p.world, p.name));
                p.vars = None;
            }
            let json = json(&p);
            parts.fetch_add(1, Ordering::Relaxed);
            bytes.fetch_add(json.len() as i64 * to.len() as i64, Ordering::Relaxed);
            for w in &to {
                w.viewer.event("bot", &json);
            }
        }
        write_nanos.fetch_add(t0.elapsed().as_nanos() as i64, Ordering::Relaxed);
        if lock(inner).closed {
            return;
        }
    }
}

fn quoted(s: &str) -> String {
    serde_json::to_string(s).expect("a string's JSON")
}

/// A part's state for a bot held back (`engine_frames::holds`), waiting to log in again: shown as starting.
pub const STATE_WAITING: i32 = -1;

/// A part's JSON: `{"name", "world", "tick"}`, `"full": true` where it holds every kind, and those it holds of
/// `"state"` (`running`, `starting` for one waiting, `faulted`, `stopped`) with `"why"`, `"cpu"` (`{"turn": "ran" |
/// "satOut" | "late", "taken", "bucket"}`), `"lines"` (each `{"kind", "from", "text"}`), `"status"`
/// ([`bot_notes::status`]), `"log"` (`{"whole", "entries"}`, each [`bot_notes::entry`]), `"program"` and `"templates"`
/// (its program's, [`bot_notes::templates`]), and `"vars"`, the engine's object as it came.
pub fn json(p: &Part) -> String {
    let mut o = format!("{{\"name\":{},\"world\":{},\"tick\":{}", quoted(&p.name), p.world, p.tick);
    if p.full {
        o.push_str(",\"full\":true");
    }
    if p.state != 0 {
        let state = match p.state {
            engine_frames::STATE_RUNNING => "running",
            STATE_WAITING => "starting",
            engine_frames::STATE_FAULTED => "faulted",
            _ => "stopped",
        };
        o.push_str(&format!(",\"state\":\"{state}\",\"why\":{}", quoted(&p.why)));
    }
    if p.turn != 0 {
        let turn = match p.turn {
            engine_frames::TURN_RAN => "ran",
            engine_frames::TURN_SAT_OUT => "satOut",
            _ => "late",
        };
        o.push_str(&format!(",\"cpu\":{{\"turn\":\"{turn}\",\"taken\":{},\"bucket\":{}}}", p.taken, p.bucket));
    }
    if !p.lines.is_empty() {
        let lines: Vec<String> = p
            .lines
            .iter()
            .map(|l| format!("{{\"kind\":{},\"from\":{},\"text\":{}}}", quoted(&l[0]), quoted(&l[1]), quoted(&l[2])))
            .collect();
        o.push_str(&format!(",\"lines\":[{}]", lines.join(",")));
    }
    notes(&mut o, p);
    if let Some(log) = &p.log {
        o.push_str(",\"log\":{\"whole\":");
        o.push_str(if p.log_whole { "true" } else { "false" });
        o.push_str(",\"entries\":[");
        o.push_str(&log.join(","));
        o.push_str("]}");
    }
    if let Some(v) = &p.vars {
        o.push_str(",\"vars\":");
        o.push_str(v);
    }
    o.push('}');
    o
}

/// The notes a list and a page both read of `p` onto `o`, an object's members so far: its status, its program and its
/// templates, those it holds, each JSON as [`bot_notes`] made it.
fn notes(o: &mut String, p: &Part) {
    if let Some(status) = &p.status {
        o.push_str(",\"status\":");
        o.push_str(status);
    }
    if let Some(templates) = &p.templates {
        o.push_str(",\"program\":");
        bot_notes::quote(o, p.program.as_deref().unwrap_or_default());
        o.push_str(",\"templates\":");
        o.push_str(templates);
    }
}

/// A part's JSON for a list of bots, a `botStatus` event: `{"name", "world"}` and those of `"status"`
/// ([`bot_notes::status`], `null` for none), `"program"` and `"templates"` it holds.
pub fn status_json(p: &Part) -> String {
    let mut o = String::from("{\"name\":");
    bot_notes::quote(&mut o, &p.name);
    o.push_str(",\"world\":");
    o.push_str(&p.world.to_string());
    notes(&mut o, p);
    o.push('}');
    o
}

fn object(json: &str) -> bool {
    serde_json::from_str::<serde_json::Value>(json).is_ok_and(|v| v.is_object())
}
