//! `fastrsc.server.net.MapControls`: a world's map controls (docs/2026-11-24-world-map.md §7.8), by character: the map
//! links' controls of each character's one session on the world, and the sessions the map started. A control binds to
//! the character on the world, not to a connection: a reattach keeps the player, and a direct login's takeover of a
//! session the map started hands every control to the session that follows. Game thread alone, which every change
//! reaches through the world's inbox, in order with the session's own reads. A deliberate deviation (design §2,
//! D-map-control).

use super::map_control::{self, Control};
use super::map_link::nanos;
use super::map_started::MapStarted;
use fastrsc_bot_transport::World;
use fastrsc_net::frame::Frame;
use std::collections::HashMap;
use std::sync::atomic::Ordering;
use std::sync::{Arc, Mutex, PoisonError, Weak};
use std::time::Duration;

/// How long the controls of a session the map started wait for the direct login that takes it over to join:
/// `Logins.YIELD_MS` (10 s) and 5 s more.
pub const TAKEOVER_MS: i64 = 10_000 + 5_000;

/// A character's controls on the world, and the session the map started for it, if one.
#[derive(Default)]
struct Entry {
    /// In the order they came.
    controls: Vec<Arc<Control>>,
    started: Option<Arc<MapStarted>>,
    /// Until when its controls wait for a direct login's takeover to join, a clock's ns; 0 for none under way.
    taken_over_until: i64,
    /// Whether its session is leaving for another world's login.
    elsewhere: bool,
}

impl Entry {
    fn holds(&self, c: &Arc<Control>) -> bool {
        self.controls.iter().any(|x| Arc::ptr_eq(x, c))
    }

    fn take(&mut self, c: &Arc<Control>) -> bool {
        match self.controls.iter().position(|x| Arc::ptr_eq(x, c)) {
            Some(at) => {
                self.controls.remove(at);
                true
            }
            None => false,
        }
    }

    fn add(&mut self, c: &Arc<Control>) {
        if !self.holds(c) {
            self.controls.push(c.clone());
        }
    }
}

thread_local! {
    /// Whether this thread holds a world's map controls.
    static HELD: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// Lets go of [`HELD`] as the controls' guard goes.
struct Held;

impl Drop for Held {
    fn drop(&mut self) {
        HELD.set(false);
    }
}

/// `work` on `controls`, held for it. Java's controls are the game thread's alone and need no lock; here a mutex
/// stands in, which nothing within `work` may take again: every way back into the controls from what they call (a
/// session's start or its login's answer, a channel's end, a link's control ended, the takeover's timer) goes through
/// the world's `Hooks::on_game_thread`, which the daemon's world thread queues as an item of its own and never runs
/// in place. A way back in place would deadlock the game thread; it panics instead, the world failing fast.
pub fn with_controls<T>(controls: &Mutex<MapControls>, work: impl FnOnce(&mut MapControls) -> T) -> T {
    assert!(!HELD.get(), "the map controls were taken again within their own work");
    let mut c = controls.lock().unwrap_or_else(PoisonError::into_inner);
    HELD.set(true);
    let _held = Held;
    work(&mut c)
}

pub struct MapControls {
    me: Weak<Mutex<MapControls>>,
    world: Weak<World>,
    by_hash: HashMap<i64, Entry>,
}

impl MapControls {
    pub(crate) fn new(world: &Arc<World>) -> Arc<Mutex<MapControls>> {
        Arc::new_cyclic(|me| {
            Mutex::new(MapControls { me: me.clone(), world: Arc::downgrade(world), by_hash: HashMap::new() })
        })
    }

    fn world(&self) -> Option<Arc<World>> {
        self.world.upgrade()
    }

    /// CONTROL of a character: attached at once to its session in the world, else to the session the map is starting
    /// for it, else a session the map starts. Refused 4 while its session is being taken over or is leaving.
    pub(crate) fn control(&mut self, c: &Arc<Control>) {
        if c.ended.load(Ordering::SeqCst) {
            return;
        }
        let Some(world) = self.world() else { return };
        let handle = self.controls_handle();
        let e = self.by_hash.entry(c.hash).or_default();
        if e.taken_over_until == 0 && world.hooks.online(c.hash).is_some() {
            e.add(c);
            if let Some(s) = &e.started {
                s.resume();
            }
            c.link.control.granted(c, 0);
            return;
        }
        if e.taken_over_until != 0 || e.started.as_ref().is_some_and(|s| s.leaving()) {
            c.link.control.refused(c, map_control::ACCOUNT_LOGGEDIN);
            self.drop_if_none(c.hash);
            return;
        }
        e.add(c);
        if let Some(s) = &e.started {
            if s.answered() {
                c.link.control.granted(c, s.code());
            }
            return;
        }
        match MapStarted::start(c, &handle) {
            Some(s) => e.started = Some(s),
            None => {
                e.take(c);
                c.link.control.refused(c, 5);
                self.drop_if_none(c.hash);
            }
        }
    }

    /// This world's controls as [`MapLinks::controls`](super::map_links::MapLinks::controls) hands them out.
    fn controls_handle(&self) -> Weak<Mutex<MapControls>> {
        self.me.clone()
    }

    /// `s`'s login answered: every control waiting on it granted, or each refused with the answer.
    pub(crate) fn opened(&mut self, s: &Arc<MapStarted>, ok: bool, code: i32) {
        let Some(e) = self.by_hash.get_mut(&s.hash) else { return };
        if !e.started.as_ref().is_some_and(|x| Arc::ptr_eq(x, s)) {
            return;
        }
        if ok {
            for c in &e.controls {
                c.link.control.granted(c, code);
            }
            return;
        }
        e.started = None;
        for c in e.controls.clone() {
            if !c.granted.load(Ordering::SeqCst) {
                e.take(&c);
                c.link.control.refused(&c, code);
            }
        }
        self.drop_if_none(s.hash);
    }

    /// `s`'s channel closed by the world: its player leaving or gone.
    pub(crate) fn closed(&mut self, s: &Arc<MapStarted>) {
        if let Some(e) = self.by_hash.get_mut(&s.hash)
            && e.started.as_ref().is_some_and(|x| Arc::ptr_eq(x, s))
        {
            e.started = None;
            self.drop_if_none(s.hash);
        }
    }

    /// COMMAND: `frames` into the inbound path of the session `c` controls, as its own client's packets go, after
    /// every read before them; dropped once the control is no longer the character's, or while its session is being
    /// taken over.
    pub(crate) fn command(&mut self, c: &Arc<Control>, frames: Vec<Frame>) {
        let Some(e) = self.by_hash.get(&c.hash) else { return };
        if e.taken_over_until != 0 || !e.holds(c) {
            return;
        }
        let Some(world) = self.world() else { return };
        let Some(session) = world.hooks.online(c.hash) else { return };
        for f in frames {
            world.hooks.queue(session.clone(), f);
        }
    }

    /// `c` let go by its link: lost or closed, or with `revoked` its right gone. A session the map started that no
    /// control is left on is held as a lost bot link's is, or with `revoked` logged out as its own logout and a lost
    /// connection would (D-self-service-logout).
    pub(crate) fn release(&mut self, c: &Arc<Control>, revoked: bool) {
        let Some(e) = self.by_hash.get_mut(&c.hash) else { return };
        if !e.take(c) {
            return;
        }
        if e.controls.is_empty()
            && let Some(s) = &e.started
        {
            if revoked {
                s.log_out();
            } else {
                s.detach();
            }
        }
        self.drop_if_none(c.hash);
    }

    /// The player of `hash` left the world: its controls ended, logged out (CONTROLLED 2, 0), or for a session
    /// leaving for another world's login 1; but for a takeover here, whose controls wait for the session that
    /// follows.
    pub fn left(&mut self, hash: i64) {
        let Some(e) = self.by_hash.get_mut(&hash) else { return };
        e.started = None;
        if e.taken_over_until != 0 && !e.elsewhere {
            return;
        }
        let code = if e.elsewhere { map_control::LEFT_WORLD } else { map_control::LOGGED_OUT };
        self.end(hash, code);
    }

    /// A player of `hash` joined the world: a takeover's controls now control it.
    pub fn joined(&mut self, hash: i64) {
        if let Some(e) = self.by_hash.get_mut(&hash) {
            e.taken_over_until = 0;
            e.elsewhere = false;
        }
    }

    /// The session the map started for `hash` is being logged out for a direct login of the character: here, whose
    /// session its controls then control, or with `elsewhere` on another world.
    pub fn taken_over(&mut self, hash: i64, elsewhere: bool) {
        let Some(e) = self.by_hash.get_mut(&hash) else { return };
        if elsewhere {
            e.elsewhere = true;
            return;
        }
        let until = nanos() + TAKEOVER_MS * 1_000_000;
        e.taken_over_until = until;
        let Some(world) = self.world() else { return };
        let (w, me) = (Arc::downgrade(&world), self.me.clone());
        world.transport().schedule(Duration::from_millis(TAKEOVER_MS as u64), move || {
            let (Some(world), Some(controls)) = (w.upgrade(), me.upgrade()) else { return };
            world.hooks.on_game_thread(Box::new(move || with_controls(&controls, |c| c.lapsed(hash, until))));
        });
    }

    /// A takeover whose login never joined: its controls ended as a logout's.
    fn lapsed(&mut self, hash: i64, until: i64) {
        let Some(e) = self.by_hash.get_mut(&hash) else { return };
        if e.taken_over_until != until {
            return;
        }
        if self.world.upgrade().is_some_and(|w| w.hooks.online(hash).is_none()) {
            self.end(hash, map_control::LOGGED_OUT);
        } else if let Some(e) = self.by_hash.get_mut(&hash) {
            e.taken_over_until = 0;
        }
    }

    /// How many map links control the character of `hash` here: for a test.
    pub fn controllers(&self, hash: i64) -> usize {
        self.by_hash.get(&hash).map_or(0, |e| e.controls.len())
    }

    fn end(&mut self, hash: i64, code: i32) {
        let Some(e) = self.by_hash.get_mut(&hash) else { return };
        let ending = std::mem::take(&mut e.controls);
        e.taken_over_until = 0;
        e.elsewhere = false;
        for c in &ending {
            c.link.control.ended(c, code);
        }
        self.drop_if_none(hash);
    }

    fn drop_if_none(&mut self, hash: i64) {
        if self
            .by_hash
            .get(&hash)
            .is_some_and(|e| e.controls.is_empty() && e.started.is_none() && e.taken_over_until == 0)
        {
            self.by_hash.remove(&hash);
        }
    }
}
