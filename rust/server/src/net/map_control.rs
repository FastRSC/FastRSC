//! `fastrsc.server.net.MapControl`: a map link's controls (docs/2026-11-24-world-map.md §7.8): the characters its page
//! plays from the map, each one more controller of the character's one session on its world ([`MapControls`]).
//! CONTROL asks for one, COMMAND hands it the custom client's packets, and CONTROLLED tells the page what became of it.
//! A deliberate deviation (design §2, D-map-control).
//!
//! A control is the link's only while the link holds its id: once it ends, the link's later COMMANDs for the id reach
//! no session.

use super::map_controls::MapControls;
use super::map_link::MapLink;
use crate::protocol::names::username_to_hash;
use fastrsc_bot_transport::wire::{self, ProtocolError};
use fastrsc_bot_transport::{BotTransport, World};
use fastrsc_map::map_token::MapToken;
use fastrsc_net::frame::{self, Frame};
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError, Weak};

/// The control frames of a map link's gameplay, past [`MapLink`]'s.
pub const CONTROL: u64 = 22;
pub const COMMAND: u64 = 23;
pub const CONTROLLED: u64 = 24;
/// CONTROLLED's states.
pub const GRANTED: i32 = 0;
pub const REFUSED: i32 = 1;
pub const ENDED: i32 = 2;
/// An ended control's causes.
pub const LOGGED_OUT: i32 = 0;
pub const LEFT_WORLD: i32 = 1;
pub const SIGNED_OUT: i32 = 2;
pub const LINK_RULES: i32 = 3;
/// The most controls a link holds at once.
pub const MAX_IDS: usize = 16;
/// The custom client's answer to a login its credentials do not open (LoginResponse's INVALID_CREDENTIALS).
pub const INVALID_CREDENTIALS: i32 = 3;
/// The custom client's answer to a login of a character already logged in (LoginResponse's ACCOUNT_LOGGEDIN).
pub const ACCOUNT_LOGGEDIN: i32 = 4;
/// What the login history names a session the map started's client.
pub const CLIENT: &str = "fastrsc-map";

/// One of a link's controls: the page's id for it, and the character it plays on its world.
pub struct Control {
    pub link: Arc<MapLink>,
    pub id: i32,
    pub world: Arc<World>,
    /// The name as the page gave it, which a login the map starts types.
    pub name: String,
    /// The account's name as the world keys it.
    pub account: String,
    pub hash: i64,
    pub granted: AtomicBool,
    pub ended: AtomicBool,
}

impl std::fmt::Display for Control {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "control {} of {} ({})", self.id, self.link.control.label(), self.account)
    }
}

impl Control {
    fn ended(&self) -> bool {
        self.ended.load(Ordering::SeqCst)
    }

    /// Its world's map controls.
    fn controls(&self) -> Arc<Mutex<MapControls>> {
        self.link.links().controls(&self.world)
    }

    /// `then` with its world's map controls, on the world's game thread.
    fn on_game_thread(self: &Arc<Control>, then: impl FnOnce(&mut MapControls, &Arc<Control>) + Send + 'static) {
        let c = self.clone();
        let controls = self.controls();
        self.world.hooks.on_game_thread(Box::new(move || {
            super::map_controls::with_controls(&controls, |controls| then(controls, &c));
        }));
    }
}

pub struct MapControl {
    link: Weak<MapLink>,
    /// The link's controls, by the page's id.
    ids: Mutex<HashMap<i32, Arc<Control>>>,
    /// Whether its session's end has ended its controls: no CONTROL is taken after it.
    signed_out: AtomicBool,
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

impl MapControl {
    pub(crate) fn new(link: Weak<MapLink>) -> MapControl {
        MapControl { link, ids: Mutex::new(HashMap::new()), signed_out: AtomicBool::new(false) }
    }

    fn link(&self) -> Arc<MapLink> {
        self.link.upgrade().expect("a control's link in use is held")
    }

    pub fn label(&self) -> String {
        format!("map link {}", self.link.upgrade().map_or(0, |l| l.id))
    }

    /// Removes `c` where it is still the link's id `c.id`.
    fn remove(&self, c: &Arc<Control>) -> bool {
        let mut ids = lock(&self.ids);
        if ids.get(&c.id).is_some_and(|x| Arc::ptr_eq(x, c)) {
            ids.remove(&c.id);
            true
        } else {
            false
        }
    }

    /// CONTROL: the page's id `id` plays `name` on world `number`. A world the JVM has not, an id the link holds, or
    /// more than [`MAX_IDS`] are protocol errors; a name the token gives no right to is refused as the login refuses a
    /// wrong password, CONTROLLED 1, 3. Otherwise the world attaches it, or starts a session. Link reader.
    pub(crate) fn control(&self, id: i32, number: i32, name: &str, t: &MapToken) -> Result<(), ProtocolError> {
        let link = self.link();
        let Some(w) = link.transport().and_then(|tr| tr.world(number)) else {
            return Err(ProtocolError::new(wire::PROTOCOL_ERROR, format!("no world {number} here")));
        };
        let c = {
            let mut ids = lock(&self.ids);
            if ids.contains_key(&id) {
                return Err(ProtocolError::new(wire::PROTOCOL_ERROR, format!("a second CONTROL of id {id}")));
            }
            if ids.len() >= MAX_IDS {
                return Err(ProtocolError::new(wire::PROTOCOL_ERROR, format!("at most {MAX_IDS} controls a link")));
            }
            let account = BotTransport::sanitize(name);
            if self.signed_out.load(Ordering::SeqCst)
                || account.is_empty()
                || fastrsc_java::string::length(&account) > 20
                || !t.may_control(name)
            {
                drop(ids);
                link.controlled(id, REFUSED, INVALID_CREDENTIALS);
                return Ok(());
            }
            let c = Arc::new(Control {
                link: link.clone(),
                id,
                world: w,
                name: name.to_string(),
                hash: username_to_hash(&account),
                account,
                granted: AtomicBool::new(false),
                ended: AtomicBool::new(false),
            });
            ids.insert(id, c.clone());
            c
        };
        c.on_game_thread(|controls, c| controls.control(c));
        Ok(())
    }

    /// COMMAND: `bytes`, whole custom client packets, for the control the link holds as `id`; dropped for an id it
    /// does not hold, or not yet granted. Bytes that are not whole packets end the control, CONTROLLED 2, 3. Link
    /// reader.
    pub(crate) fn command(&self, id: i32, bytes: Vec<u8>) {
        let Some(c) = lock(&self.ids).get(&id).cloned() else { return };
        if !c.granted.load(Ordering::SeqCst) {
            return;
        }
        let Some(frames) = frames(&bytes) else {
            if self.remove(&c) {
                c.ended.store(true, Ordering::SeqCst);
                self.link().controlled(id, ENDED, LINK_RULES);
                c.on_game_thread(|controls, c| controls.release(c, false));
            }
            return;
        };
        c.on_game_thread(move |controls, c| controls.command(c, frames));
    }

    /// Whether `c` is still one of the link's controls.
    pub fn holds(&self, c: &Arc<Control>) -> bool {
        lock(&self.ids).get(&c.id).is_some_and(|x| Arc::ptr_eq(x, c))
    }

    /// How many controls the link holds.
    pub fn size(&self) -> usize {
        lock(&self.ids).len()
    }

    /// The controls whose character `keep` no longer names ended, CONTROLLED 2, 2: a session ended, or a token
    /// renewed without the right. A session the map started that no other link then controls is logged out. Any
    /// thread.
    pub fn sign_out(&self, keep: &dyn Fn(&str) -> bool) {
        let held: Vec<Arc<Control>> = lock(&self.ids).values().cloned().collect();
        for c in held {
            if !keep(&c.name) && self.remove(&c) {
                c.ended.store(true, Ordering::SeqCst);
                self.link().controlled(c.id, ENDED, SIGNED_OUT);
                c.on_game_thread(|controls, c| controls.release(c, true));
            }
        }
    }

    /// Every control ended by its session's end, and none taken after.
    pub fn sign_out_all(&self) {
        self.signed_out.store(true, Ordering::SeqCst);
        self.sign_out(&|_| false);
    }

    /// The link ended, closed by its page or lost: each control let go as a lost link's channels are, in id order.
    pub(crate) fn lost(&self) {
        let mut held: Vec<(i32, Arc<Control>)> = lock(&self.ids).iter().map(|(k, v)| (*k, v.clone())).collect();
        held.sort_by_key(|(k, _)| *k);
        for (_, c) in held {
            if self.remove(&c) {
                c.ended.store(true, Ordering::SeqCst);
                c.on_game_thread(|controls, c| controls.release(c, false));
            }
        }
    }

    /// The world granted `c`: CONTROLLED 0 with `code`, should the link still hold it.
    pub(crate) fn granted(&self, c: &Arc<Control>, code: i32) {
        if self.holds(c) && !c.ended() {
            c.granted.store(true, Ordering::SeqCst);
            c.link.controlled(c.id, GRANTED, code);
        }
    }

    /// The world refused `c`: CONTROLLED 1 with the login's answer `code`.
    pub(crate) fn refused(&self, c: &Arc<Control>, code: i32) {
        if self.remove(c) {
            c.ended.store(true, Ordering::SeqCst);
            c.link.controlled(c.id, REFUSED, code);
        }
    }

    /// The world ended `c`: CONTROLLED 2 with `code`.
    pub(crate) fn ended(&self, c: &Arc<Control>, code: i32) {
        if self.remove(c) {
            c.ended.store(true, Ordering::SeqCst);
            c.link.controlled(c.id, ENDED, code);
        }
    }
}

/// The custom client's packets as a bot channel's DATA carries them: a u16 length counting the opcode, the opcode, the
/// payload, one or more; none for bytes that are not whole packets.
pub fn frames(b: &[u8]) -> Option<Vec<Frame>> {
    let mut out = Vec::with_capacity(1);
    let mut at = 0;
    while at < b.len() {
        if b.len() - at < 3 {
            return None;
        }
        let length = usize::from(b[at]) << 8 | usize::from(b[at + 1]);
        if !(1..=frame::MAX_FRAME).contains(&length) || b.len() - at - 2 < length {
            return None;
        }
        let payload = b[at + 3..at + 2 + length].to_vec();
        let mut f = Frame::new(i32::from(b[at + 2]), payload, 2 + length, true);
        f.map = true;
        out.push(f);
        at += 2 + length;
    }
    if out.is_empty() { None } else { Some(out) }
}
