//! `fastrsc.server.net.EngineWorld`: one world as the hosted engine's links serve it (docs/hosted-engine.md §2): its
//! seats by link, and the frame each link is sent as each tick ends ([`EngineWorld::tick_end`]), on the game thread. A
//! link's commands come in on its reader's thread, and become the world's own events. Each seat's bot's memory is held
//! here as its engine sends it, its user's on the world too, for its player's saves to write (docs/hosted-engine.md
//! §10). A deliberate deviation (design §2, D-hosted-engine).

use super::bot_watch::{self, BotWatch, Part};
use super::engine_frames::{self as ef, In, Malformed, Out, el};
use super::engine_link::EngineLink;
use super::engine_links::{EngineLinks, Status};
use super::hosted_engine::{HostedEngine, TickHooks};
use super::hosted_seat::{HostedSeat, Memory, SeatState, State};
use super::hosted_users::{HeldRef, HostedUsers, held};
use crate::feed::engine_wire::EngineWire;
use crate::persist::hosted_memory::{self, Loaded, Saved, User as KeptUser};
use crate::protocol::hosted_generator as hg;
use fastrsc_bot_transport::bot_transport::BotTransport;
use fastrsc_net::event::{Connection as _, NetEvent, Sink};
use fastrsc_net::frame::Frame;
use std::collections::{BTreeMap, HashMap, VecDeque};
use std::sync::atomic::Ordering;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError, Weak};

/// The most of its seats' kept memory a link is sent a tick: many seats' at once go over several ticks.
pub const MEMORY_A_TICK: i64 = 4 << 20;
/// The address of a seat whose user's address is not known: one that names no host.
pub const NO_ADDRESS: &str = "0.0.0.0";
/// The most of a store the world holds, a part as it comes or a log: what an engine sends never comes near it.
pub const MOST_HELD: usize = 2 << 20;
/// Ticks before a memory whose read failed is read again.
pub const MEMORY_AGAIN: i32 = 16;
/// The most saves taken and not yet stored that are kept, the oldest dropped past it.
const TAKEN_MOST: usize = 4096;

/// What the world tells its links, off the game thread.
pub trait Hooks: Send + Sync {
    /// The custom client version a seat logs in as.
    fn client_version(&self) -> i32;

    /// The custom client's limits a seat's login carries (`LoginRequest.worldLimits`).
    fn limits(&self) -> Vec<u8>;

    /// The player of `seat`, held since its seat was let go of, is taken up by a new OPEN (a reattach): on the game
    /// thread, the login state sent again as a reattached bot channel's is; `done` told whether the player could be,
    /// false for one leaving or gone.
    fn reattach(&self, seat: u32, done: Box<dyn FnOnce(bool) + Send>) {
        let _ = seat;
        done(false);
    }

    /// A def's name, by its kind's number as the engine's notes give it ([`super::bot_notes`]) and its id; None for none.
    fn def_name(&self, kind: i32, id: i32) -> Option<String> {
        let _ = (kind, id);
        None
    }

    /// The world's `idle_timer`, in ms: a hosted bot it logs out idle waits a back-off of it before it starts again.
    fn idle_ms(&self) -> i64 {
        300_000
    }

    fn log(&self, line: &str);
}

/// A link's side of the world: its seats by the engine's numbers, and the controls waiting for the next frame.
struct Side {
    link: Arc<EngineLink>,
    seats: BTreeMap<i32, Arc<HostedSeat>>,
    controls: Vec<el::Control>,
    /// Sent a snapshot of the world since it came, or since it last asked for one: its deltas follow.
    synced: bool,
    /// The accept ordinals a host took for seats not opened yet, by the engine's numbers (the relabel replay).
    pinned: HashMap<i32, u32>,
}

/// What a save took ([`EngineWorld::take`]), until it is stored.
struct Taken {
    saved: Saved,
    name: Option<String>,
    bot: HeldRef,
    bot_changes: i64,
    world: Option<HeldRef>,
    world_changes: i64,
    user_id: i64,
    user_version: i64,
}

/// A watched seat's bot ([`BotWatch`]): whether its engine was told, what of it came since its last part, and when
/// its variables were last asked for.
struct Watched {
    name: String,
    /// The watch its engine was told of ([`ef::WATCH`]'s code).
    told: i32,
    state: i32,
    why: String,
    state_new: bool,
    turn: i32,
    taken: i64,
    bucket: i64,
    vars: Option<String>,
    heard: Option<Vec<[String; 3]>>,
    vars_at: i64,
    /// Its status, as last told, None for not yet; whether it changed since the last part.
    status: Option<String>,
    status_new: bool,
    /// Its log's last entries, as its engine keeps them, and those since the last part; whether those are the whole.
    ring: VecDeque<String>,
    log: Option<Vec<String>>,
    log_whole: bool,
    /// The program whose templates went with its last part that held them.
    program: Option<String>,
}

/// The log entries a bot's engine keeps (bot_lang's api.rs `LOG_ENTRIES`).
pub const LOG_ENTRIES: usize = 50;

impl Watched {
    fn new(name: String) -> Watched {
        Watched {
            name,
            told: 0,
            state: 0,
            why: String::new(),
            state_new: false,
            turn: 0,
            taken: 0,
            bucket: 0,
            vars: None,
            heard: None,
            vars_at: i64::MIN,
            status: None,
            status_new: false,
            ring: VecDeque::new(),
            log: None,
            log_whole: false,
            program: None,
        }
    }
}

#[derive(Default)]
struct Inner {
    sides: Vec<Side>,
    /// The seats let go of with their players in the world, by the name a reattach finds.
    held: HashMap<String, Arc<HostedSeat>>,
    /// Closed: its seats hold nothing of the hub's from now on.
    closed: bool,
    /// The saves taken and not yet stored, oldest first: one that failed is taken again.
    taken: VecDeque<Taken>,
    /// The seats that ended with changes of their bot's memory no save stored, by name, their bots' stores, until one
    /// is: a final save of each is to come.
    unsaved: HashMap<String, HeldRef>,
    /// The last take's number ([`Saved::taken`]).
    takes: u64,
    /// The seats watched, by ordinal.
    watched: HashMap<u32, Watched>,
    /// The last state each seat's bot was in, which a watcher new to it is sent.
    states: HashMap<u32, i32>,
    /// Each open seat's character name as the watch keys it, folded once.
    folded: HashMap<u32, String>,
    hidden_now: Vec<i32>,
}

impl Inner {
    fn side(&mut self, l: &Arc<EngineLink>) -> Option<&mut Side> {
        self.sides.iter_mut().find(|s| Arc::ptr_eq(&s.link, l))
    }
}

pub struct EngineWorld {
    me: Weak<EngineWorld>,
    pub number: i32,
    pub tick_ms: i32,
    pub sink: Sink,
    ordinals: Box<dyn Fn() -> u32 + Send + Sync>,
    pub hooks: Box<dyn Hooks>,
    links: Weak<EngineLinks>,
    /// The users' memory beside their bots', the hub's.
    users: Arc<HostedUsers>,
    watch: Arc<BotWatch>,
    inner: Mutex<Inner>,
}

fn same(a: &Option<Arc<EngineLink>>, b: &Arc<EngineLink>) -> bool {
    a.as_ref().is_some_and(|a| Arc::ptr_eq(a, b))
}

/// The lines of `records` the player was sent, messages, private messages and its own sent, then the players' chat
/// its engine says it was shown (`heard`): at most [`bot_watch::LINES_A_TICK`].
pub fn lines(records: &[u8], heard: Option<&[[String; 3]]>) -> Vec<[String; 3]> {
    let mut out = Vec::new();
    let mut r = In::new(records);
    let read = |r: &mut In<'_>, out: &mut Vec<[String; 3]>| -> Result<bool, Malformed> {
        let size = r.u16()? as usize;
        let kind = r.u8()?;
        if size < 3 || size - 3 > r.left() {
            return Ok(false);
        }
        if kind != hg::MESSAGE && kind != hg::PRIVATE_MESSAGE && kind != hg::PRIVATE_MESSAGE_SENT {
            r.skip(size - 3)?;
            return Ok(true);
        }
        let body = r.bytes(size - 3)?;
        if out.len() >= bot_watch::LINES_A_TICK {
            return Ok(true);
        }
        let mut b = In::new(&body);
        out.push(match kind {
            hg::MESSAGE => {
                b.u32()?;
                b.u8()?;
                b.u8()?;
                let text = b.str()?;
                ["game".to_string(), b.str()?, cut(&text)]
            }
            hg::PRIVATE_MESSAGE => {
                let from = b.str()?;
                b.str()?;
                b.u32()?;
                ["pm".to_string(), from, cut(&b.str()?)]
            }
            _ => {
                let to = b.str()?;
                ["pmSent".to_string(), to, cut(&b.str()?)]
            }
        });
        Ok(true)
    };
    while r.left() >= 3 {
        match read(&mut r, &mut out) {
            Ok(true) => {}
            _ => break,
        }
    }
    for h in heard.unwrap_or_default() {
        if out.len() >= bot_watch::LINES_A_TICK {
            break;
        }
        out.push([h[0].clone(), h[1].clone(), cut(&h[2])]);
    }
    out
}

/// At most [`bot_watch::LINE_MOST`] UTF-16 units of `s`, as `String.substring` cuts it.
fn cut(s: &str) -> String {
    let units: Vec<u16> = s.encode_utf16().collect();
    if units.len() <= bot_watch::LINE_MOST {
        return s.to_string();
    }
    String::from_utf16_lossy(&units[..bot_watch::LINE_MOST])
}

/// `bytes`, part `part` of store `store`, as MEMORY records, a chunk each, onto `out`.
pub fn memory_records(out: &mut VecDeque<Vec<u8>>, store: i32, part: i32, bytes: &[u8]) {
    let mut at = 0;
    loop {
        let n = ef::MEMORY_CHUNK.min(bytes.len() - at);
        let mut r = Out::with_capacity(6 + n);
        r.u16(6 + n as i32).u8(hg::MEMORY).u8(store).u8(part).u8(i32::from(at + n == bytes.len()));
        r.bytes(&bytes[at..at + n]);
        out.push_back(r.into_bytes());
        at += n;
        if at >= bytes.len() {
            break;
        }
    }
}

/// The SAVE record of a save of `kind`, onto `out`.
pub fn save_record(out: &mut Out, kind: i32) {
    out.u16(4).u8(hg::SAVE).u8(kind);
}

fn control(side: &mut Side, kind: i32, seat: i32, code: i32) {
    side.controls.push(el::Control { kind: kind as u8, seat: seat as u32, code: code as u8 });
}

/// Whether the world is yet to hear that `s` closed; it has from now on.
fn tell(s: &HostedSeat) -> bool {
    !s.told.swap(true, Ordering::SeqCst)
}

/// Who holds a store of kept memory on a world ([`EngineWorld::holder`]), to whom an edit of it goes.
#[derive(Clone)]
pub enum Owner {
    /// A seat's fleet, on its link: the engine changes the store live.
    Fleet { link: Arc<EngineLink>, seat: i32, world: i32 },
    /// A seat let go of.
    Copy(Copy),
    /// The store is passing from one owner to another: a seat logging in, or a save of it being stored.
    Wait,
}

/// A seat let go of ([`State::Detached`]) holds the store in this world, which its next save writes: the seat's bot's
/// (`store` [`ef::STORE_BOT`]), its user's on this world, or its user's.
#[derive(Clone)]
pub struct Copy {
    pub world: Arc<EngineWorld>,
    pub seat: Arc<HostedSeat>,
    pub store: i32,
}

/// What a [`Copy`] holds: its base and log (the user's: their row, its version first), and the mark it is at.
pub struct Snapshot {
    pub base: Vec<u8>,
    pub log: Vec<u8>,
    pub mark: i64,
}

/// A user's memory as the engine takes it: its version, then its bytes; none for none kept.
pub fn user_row(u: &KeptUser) -> Vec<u8> {
    if u.version == 0 {
        return Vec::new();
    }
    let mut out = Vec::with_capacity(8 + u.bytes.len());
    out.extend_from_slice(&u.version.to_be_bytes());
    out.extend_from_slice(&u.bytes);
    out
}

/// [`user_row`]'s bytes read back; [`Malformed`] for fewer than its version.
pub fn user(row: &[u8]) -> Result<KeptUser, Malformed> {
    if row.len() < 8 {
        return Err(Malformed(format!("a user's memory of {} bytes", row.len())));
    }
    Ok(KeptUser { version: i64::from_be_bytes(row[..8].try_into().expect("8 bytes")), bytes: row[8..].to_vec() })
}

impl EngineWorld {
    pub(super) fn new(
        links: &Arc<EngineLinks>,
        number: i32,
        tick_ms: i32,
        sink: Sink,
        ordinals: Box<dyn Fn() -> u32 + Send + Sync>,
        hooks: Box<dyn Hooks>,
    ) -> Arc<EngineWorld> {
        Arc::new_cyclic(|me| EngineWorld {
            me: me.clone(),
            number,
            tick_ms,
            sink,
            ordinals,
            hooks,
            links: Arc::downgrade(links),
            users: links.users().clone(),
            watch: links.watch().clone(),
            inner: Mutex::new(Inner::default()),
        })
    }

    fn lock(&self) -> MutexGuard<'_, Inner> {
        self.inner.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn arc(&self) -> Arc<EngineWorld> {
        self.me.upgrade().expect("a world in use is held")
    }

    /// The links this world serves, for the host's fences.
    pub fn links(&self) -> Vec<Arc<EngineLink>> {
        self.lock().sides.iter().map(|s| s.link.clone()).collect()
    }

    pub(super) fn serve(&self, l: &Arc<EngineLink>) {
        let mut w = self.lock();
        if w.side(l).is_none() {
            w.sides.push(Side {
                link: l.clone(),
                seats: BTreeMap::new(),
                controls: Vec::new(),
                synced: false,
                pinned: HashMap::new(),
            });
        }
    }

    /// The engine of `l` checks the views of seat `seat`; none open is nothing.
    pub(super) fn check_views(&self, l: &Arc<EngineLink>, seat: i32) {
        let mut w = self.lock();
        if let Some(s) = w.side(l).and_then(|side| side.seats.get(&seat))
            && !s.st().gone
        {
            s.check_views.store(true, Ordering::SeqCst);
        }
    }

    /// The bot of seat `seat` of `l` cares about `interests` from the next tick on; none open is nothing.
    pub(super) fn interests(&self, l: &Arc<EngineLink>, seat: i32, interests: i32) {
        let mut w = self.lock();
        if let Some(s) = w.side(l).and_then(|side| side.seats.get(&seat))
            && !s.st().gone
        {
            s.interests.store(interests, Ordering::SeqCst);
        }
    }

    /// What became of bot `bot` the world asked for, on seat `seat` of `l` (0 for none opened): handed to the hub's
    /// statuses, and to the seat's watchers.
    pub(super) fn status(&self, l: &Arc<EngineLink>, seat: i32, status: Status, last: &[u8]) -> Result<(), Malformed> {
        {
            let mut w = self.lock();
            let ordinal = w.side(l).and_then(|side| side.seats.get(&seat)).map(|s| s.ordinal());
            if let Some(o) = ordinal {
                w.states.insert(o, status.state);
                if let Some(x) = w.watched.get_mut(&o) {
                    x.state = if ef::holds(status.state, status.end, status.code, &status.why).is_some() {
                        bot_watch::STATE_WAITING
                    } else {
                        status.state
                    };
                    x.why = status.reason();
                    x.state_new = true;
                }
            }
        }
        match self.links.upgrade() {
            Some(links) => links.status(status, last, &|kind, id| self.def_name(kind, id)),
            None => Ok(()),
        }
    }

    /// A def's name as the world's defs have it ([`Hooks::def_name`]).
    pub fn def_name(&self, kind: i32, id: i32) -> Option<String> {
        self.hooks.def_name(kind, id)
    }

    /// The notes of the watched seat `seat`'s bot ([`super::bot_notes`]): its status where it came (None where not),
    /// and its log's entries, `whole` for its ring entire, for its next part; one not watched is nothing.
    pub(super) fn notes(&self, l: &Arc<EngineLink>, seat: i32, status: Option<String>, whole: bool, log: Vec<String>) {
        let mut w = self.lock();
        let Some(o) = self.watched_of(&mut w, l, seat) else { return };
        let x = w.watched.get_mut(&o).expect("watched");
        if let Some(status) = status {
            x.status = Some(status);
            x.status_new = true;
        }
        if whole {
            x.ring.clear();
            x.log = Some(log.clone());
            x.log_whole = true;
        } else if !log.is_empty() {
            x.log.get_or_insert_with(Vec::new).extend(log.iter().cloned());
        }
        for e in log {
            x.ring.push_back(e);
            if x.ring.len() > LOG_ENTRIES {
                x.ring.pop_front();
            }
        }
    }

    fn watched_of(&self, w: &mut Inner, l: &Arc<EngineLink>, seat: i32) -> Option<u32> {
        let o = w.side(l).and_then(|side| side.seats.get(&seat)).map(|s| s.ordinal())?;
        w.watched.contains_key(&o).then_some(o)
    }

    /// The turn of the watched seat `seat`'s bot this tick, for its next part; one not watched is nothing.
    pub(super) fn cpu(&self, l: &Arc<EngineLink>, seat: i32, turn: i32, taken: i64, bucket: i64) {
        let mut w = self.lock();
        if let Some(o) = self.watched_of(&mut w, l, seat) {
            let x = w.watched.get_mut(&o).expect("watched");
            x.turn = turn;
            x.taken = taken;
            x.bucket = bucket;
        }
    }

    /// The players' chat the watched seat `seat`'s bot was shown this tick, each `["public", from, text]`, for its
    /// next part; one not watched is nothing.
    pub(super) fn heard(&self, l: &Arc<EngineLink>, seat: i32, lines: Vec<[String; 3]>) {
        let mut w = self.lock();
        if let Some(o) = self.watched_of(&mut w, l, seat) {
            w.watched.get_mut(&o).expect("watched").heard = Some(lines);
        }
    }

    /// The variables of seat `seat`'s bot, a JSON object, for its next part; one not watched is nothing.
    pub(super) fn vars(&self, l: &Arc<EngineLink>, seat: i32, json: String) {
        let mut w = self.lock();
        if let Some(o) = self.watched_of(&mut w, l, seat) {
            w.watched.get_mut(&o).expect("watched").vars = Some(json);
        }
    }

    /// The engine of `l` lost its mirror of the world: its deltas stop until the next snapshot.
    pub(super) fn snapshot(&self, l: &Arc<EngineLink>) {
        if let Some(side) = self.lock().side(l) {
            side.synced = false;
        }
    }

    /// Logs `username` in on seat `seat` of `l`, its password `token`, as a bot channel's login is made: the world
    /// sees a connection accepted and its one login packet.
    pub(super) fn open(
        &self,
        l: &Arc<EngineLink>,
        seat: i32,
        username: &str,
        token: &str,
        address: &str,
        interests: i32,
    ) -> Result<(), Malformed> {
        let name = BotTransport::sanitize(username);
        let digest = crate::login::session_tokens::digest(token);
        // A seat is its user's: it logs in from the address its OPEN names, else from the one the website recorded of the
        // user's request that started or assigned its bot, else from 0.0.0.0, an address that names no host, which no IP
        // sanction holds and no per-address count shares with anyone. A deliberate deviation (design §2, D-hosted-engine).
        let from = if !address.is_empty() {
            address.to_string()
        } else {
            self.links.upgrade().map(|links| links.seat_address(self.number, token)).unwrap_or_default()
        };
        let s;
        let reattach;
        {
            let mut w = self.lock();
            let number = self.number;
            let side = w.side(l).expect("a link serving the world");
            if let Some(was) = side.seats.get(&seat) {
                if !was.st().gone {
                    return Err(Malformed(format!("seat {seat} of world {number} is open")));
                }
                // Its number taken again before the frame that ends it: what it was written last goes now.
                side.seats.remove(&seat);
            }
            let h = w.held.get(&name).cloned();
            reattach = h.as_ref().is_some_and(|h| !h.told.load(Ordering::SeqCst) && h.st().token == digest);
            if reattach {
                // The player of a seat let go of, by the same token: taken up, with no login and no second session.
                let h = w.held.remove(&name).expect("held");
                {
                    let mut st = h.st();
                    h.reattaching(&mut st, l.clone(), seat, interests);
                }
                s = h;
            } else {
                let pin = w.side(l).expect("served").pinned.remove(&seat);
                // The relabel replay's seat stands for a socket recorded from loopback.
                let host = if !from.is_empty() {
                    from
                } else if pin.is_some() {
                    "127.0.0.1".to_string()
                } else {
                    NO_ADDRESS.to_string()
                };
                let ordinal = pin.unwrap_or_else(|| (self.ordinals)());
                s = HostedSeat::new(&self.arc(), l.clone(), seat, ordinal, host, false);
                s.interests.store(interests, Ordering::SeqCst);
                let mut st = s.st();
                st.name = Some(name);
                st.token = digest;
            }
            w.side(l).expect("served").seats.insert(seat, s.clone());
        }
        if reattach {
            let (world, link, taken) = (self.arc(), l.clone(), s.clone());
            self.hooks.reattach(s.ordinal(), Box::new(move |ok| world.reattached(&link, seat, &taken, ok)));
            return Ok(());
        }
        let frame = self.seat_login(username, token);
        (self.sink)(NetEvent::Accepted(s.connection()));
        let payload = frame[3..].to_vec();
        let mut f = Frame::new(i32::from(frame[2]), payload, frame.len(), false);
        f.length = f.payload.len() as i32;
        (self.sink)(NetEvent::Read(s.connection(), f));
        Ok(())
    }

    /// The login packet a seat's OPEN of `username` with `token` makes, framed as the custom client frames it.
    pub fn seat_login(&self, username: &str, token: &str) -> Vec<u8> {
        BotTransport::login_frame(self.hooks.client_version(), username, token, 0, &self.hooks.limits())
    }

    /// The engine's close of seat `seat` of `l`, as a client closes its socket; none open is nothing.
    pub(super) fn close_seat(&self, l: &Arc<EngineLink>, seat: i32) {
        let s;
        {
            let mut w = self.lock();
            let Some(found) = w.side(l).and_then(|side| side.seats.get(&seat)).cloned() else { return };
            let mut st = found.st();
            if st.gone {
                return;
            }
            self.ended(&mut w, &mut st);
            drop(st);
            if !tell(&found) {
                return;
            }
            s = found;
        }
        (self.sink)(NetEvent::Closed(s.connection()));
    }

    /// The engine lets seat `seat` of `l` go (DETACH): one open stands as a lost connection, held for a reattach until
    /// its player leaves; one still logging in ends as a lost connection. None open is nothing.
    pub(super) fn detach(&self, l: &Arc<EngineLink>, seat: i32) {
        let s;
        {
            let mut w = self.lock();
            let Some(side) = w.side(l) else { return };
            let Some(found) = side.seats.get(&seat).cloned() else { return };
            if found.st().gone {
                return;
            }
            side.seats.remove(&seat);
            if !self.let_go(&mut w, &found) {
                return;
            }
            s = found;
        }
        (self.sink)(NetEvent::Closed(s.connection()));
    }

    /// `s` let go of by its link: open or taking up a player, it is held, silent, for a reattach; still logging in,
    /// it ends, and true where the world is then to hear of its close.
    fn let_go(&self, w: &mut Inner, s: &Arc<HostedSeat>) -> bool {
        let mut st = s.st();
        st.link = None;
        st.records.reset();
        st.memory_out.clear();
        st.parts = Default::default();
        if st.state == State::Open || st.state == State::Reattaching {
            st.state = State::Detached;
            if let Some(name) = st.name.clone() {
                w.held.insert(name, s.clone());
            }
            return false;
        }
        if st.state == State::Login {
            // A login no one will hear the answer to ends as a lost connection.
            self.ended(w, &mut st);
            drop(st);
            return tell(s);
        }
        false
    }

    /// The world's answer to the reattach of `s` as seat `seat` of `l`: OPENED with its login's own answer; or REFUSED
    /// as already logged in (4), the seat then ending as a lost connection. Nothing where the seat has moved on since.
    /// Game thread.
    fn reattached(&self, l: &Arc<EngineLink>, seat: i32, s: &Arc<HostedSeat>, ok: bool) {
        {
            let mut w = self.lock();
            let mut st = s.st();
            if w.side(l).is_none() || !same(&st.link, l) || st.id != seat || st.state != State::Reattaching {
                return;
            }
            if ok {
                st.state = State::Open;
                let answer = st.answer;
                control(w.side(l).expect("served"), ef::OPENED, seat, answer);
                if st.memory == Memory::Held {
                    self.send(&mut st);
                }
                drop(st);
                self.hooks.log(&format!("the hosted engine's {l} reattached {s} as seat {seat}"));
                return;
            }
            self.ended(&mut w, &mut st);
            control(w.side(l).expect("served"), ef::REFUSED, seat, 4);
            drop(st);
            if !tell(s) {
                return;
            }
        }
        (self.sink)(NetEvent::Closed(s.connection()));
    }

    /// Part `part` of store `store` of the memory of the bot of seat `seat` of `l`, its last chunk or not (MEMORY):
    /// held once its last chunk came. None open is nothing.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn memory(
        &self,
        l: &Arc<EngineLink>,
        seat: i32,
        store: i32,
        part: i32,
        last: bool,
        bytes: &[u8],
    ) -> Result<(), Malformed> {
        let mut w = self.lock();
        let Some(s) = w.side(l).and_then(|side| side.seats.get(&seat)).cloned() else { return Ok(()) };
        let mut st = s.st();
        if st.state != State::Open {
            return Ok(());
        }
        if st.memory != Memory::Held {
            return Err(Malformed(format!("the memory of seat {seat} before the world sent it its own")));
        }
        if store > ef::STORE_USER || part > ef::PART_LOG || store == ef::STORE_USER && part != ef::PART_BASE {
            return Err(Malformed(format!("a memory's store {store} part {part}")));
        }
        let k = (store * 2 + part) as usize;
        let p = st.parts[k].get_or_insert_with(Vec::new);
        if p.len() + bytes.len() > MOST_HELD {
            return Err(Malformed(format!("a memory's part past {MOST_HELD} bytes")));
        }
        p.extend_from_slice(bytes);
        if !last {
            return Ok(());
        }
        let got = st.parts[k].take().expect("a part");
        if store == ef::STORE_USER {
            if got.len() < 8 {
                return Err(Malformed(format!("a user's memory of {} bytes", got.len())));
            }
            let version = i64::from_be_bytes(got[..8].try_into().expect("8 bytes"));
            self.users.lock().sent(st.user_id, KeptUser { version, bytes: got[8..].to_vec() });
            return Ok(());
        }
        // Under the hub's lock: whether a user's world store is all written is read on its other worlds' threads.
        let users = self.users.lock();
        let h = if store == ef::STORE_BOT {
            st.bot.clone()
        } else {
            users.world(st.user_id, self.number).expect("a seat's held user")
        };
        let mut h = held(&h);
        if part == ef::PART_BASE {
            h.base = got;
            h.log.clear();
        } else {
            if h.log.len() + got.len() > MOST_HELD {
                return Err(Malformed(format!("a memory's log past {MOST_HELD} bytes")));
            }
            h.log.extend_from_slice(&got);
        }
        h.changes += 1;
        Ok(())
    }

    /// `m`, the memory of the bot of `s` as kept, read: held, its user's too where the hub holds none of it, and sent
    /// to its engine where it is open; none, read again later. Game thread.
    pub fn loaded(&self, s: &Arc<HostedSeat>, m: Option<Loaded>, tick: i32) {
        let w = self.lock();
        let mut st = s.st();
        let mark = st.reading;
        st.reading = 0;
        self.hold(&w, &mut st, m, tick, mark);
        // After the hold: a user this read may have found stale is freed only once it is back.
        if mark != 0 {
            self.users.lock().back(mark);
        }
    }

    fn hold(&self, w: &Inner, st: &mut SeatState, m: Option<Loaded>, tick: i32, mark: i64) {
        if st.gone || w.closed || st.memory != Memory::Asked {
            return;
        }
        // A read that may have run before an edit of the user's rows committed is read again (docs/hosted-engine.md
        // §10.1).
        let m = match m {
            Some(m) if !self.users.lock().stale(m.user_id, mark) => m,
            _ => {
                st.memory = Memory::Wanted;
                st.memory_again_at = tick.wrapping_add(MEMORY_AGAIN);
                return;
            }
        };
        st.user_id = m.user_id;
        held(&st.bot).load(&m.bot);
        self.users.lock().seated(&m, self.number);
        st.memory = Memory::Held;
        if st.state == State::Open && st.link.is_some() {
            self.send(st);
        }
    }

    /// Who holds store `store` of user `user_id` on this world, its world `world`'s or character `character`'s: an open
    /// seat whose memory is held; else a seat of it let go of; [`Owner::Wait`] where a seat of the character is yet to
    /// hold it or a save of its bot's memory is yet to be stored; none where nothing of it is here.
    pub fn holder(&self, store: i32, user_id: i64, world: i32, character: &str) -> Option<Owner> {
        let w = self.lock();
        let name = (store == ef::STORE_BOT).then(|| BotTransport::sanitize(character));
        if store == ef::STORE_WORLD && world != self.number {
            return None;
        }
        let mut settling = false;
        for side in &w.sides {
            for s in side.seats.values() {
                let st = s.st();
                if st.gone {
                    continue;
                }
                let mine = match &name {
                    Some(n) => st.name.as_ref() == Some(n),
                    None => st.memory == Memory::Held && st.user_id == user_id,
                };
                if !mine {
                    continue;
                }
                if st.state == State::Open && st.memory == Memory::Held && st.link.is_some() {
                    return Some(Owner::Fleet {
                        link: st.link.clone().expect("linked"),
                        seat: st.id,
                        world: self.number,
                    });
                }
                settling |= name.is_some();
            }
        }
        // The held seats in the order Java's HashMap of them gives: one each name, so at most one matches a name, and a
        // user's are alike to an ask of their memory.
        for d in w.held.values() {
            let st = d.st();
            let matches = match &name {
                Some(n) => st.name.as_ref() == Some(n),
                None => st.user_id == user_id && st.memory == Memory::Held,
            };
            if matches {
                if st.memory != Memory::Held {
                    return Some(Owner::Wait);
                }
                return Some(Owner::Copy(Copy { world: self.arc(), seat: d.clone(), store }));
            }
        }
        if let Some(n) = &name {
            if let Some(ended) = w.unsaved.get(n) {
                let b = held(ended);
                if b.changes > b.written {
                    settling = true;
                }
            }
            settling |= w.taken.iter().any(|t| t.name.as_ref() == Some(n));
        }
        settling.then_some(Owner::Wait)
    }

    /// What `c` holds now (`EngineWorld.snapshot(Copy)`); none where its seat no longer stands let go of.
    pub fn snapshot_of(&self, c: &Copy) -> Option<Snapshot> {
        let w = self.lock();
        if !self.stands(&w, c) {
            return None;
        }
        let st = c.seat.st();
        let users = self.users.lock();
        match c.store {
            ef::STORE_BOT => {
                let b = held(&st.bot);
                Some(Snapshot { base: b.base.clone(), log: b.log.clone(), mark: b.changes })
            }
            ef::STORE_WORLD => users.world(st.user_id, self.number).map(|h| {
                let h = held(&h);
                Snapshot { base: h.base.clone(), log: h.log.clone(), mark: h.changes }
            }),
            _ => {
                let u = users.of(st.user_id);
                Some(Snapshot { base: user_row(&u), log: Vec::new(), mark: u.version })
            }
        }
    }

    /// An edit's result, `bytes` of `part` ([`ef::PART_BASE`], [`ef::PART_LOG`], [`ef::MEMORY_LIVE`]), put in `c` where
    /// it still stands as it did at `mark`, as a change its engine sent: written with the seat's next save. Whether it
    /// was; a user's memory the engine changed live is taken where it is past what `c` holds, and it is done either
    /// way.
    pub fn edited(&self, c: &Copy, mark: i64, part: i32, bytes: &[u8]) -> Result<bool, Malformed> {
        let w = self.lock();
        if !self.stands(&w, c) {
            return Ok(part == ef::MEMORY_LIVE);
        }
        let st = c.seat.st();
        let mut users = self.users.lock();
        if c.store == ef::STORE_USER {
            return Ok(users.edited(st.user_id, mark, user(bytes)?, part == ef::MEMORY_LIVE));
        }
        let h = if c.store == ef::STORE_BOT { Some(st.bot.clone()) } else { users.world(st.user_id, self.number) };
        let Some(h) = h else { return Ok(false) };
        let mut h = held(&h);
        if h.changes != mark {
            return Ok(false);
        }
        if part == ef::PART_LOG {
            h.log.extend_from_slice(bytes);
        } else {
            h.base = bytes.to_vec();
            h.log.clear();
        }
        h.changes += 1;
        Ok(true)
    }

    fn stands(&self, w: &Inner, c: &Copy) -> bool {
        if !std::ptr::eq(&*c.world, self) {
            return false;
        }
        let st = c.seat.st();
        st.state == State::Detached
            && st.memory == Memory::Held
            && st.name.as_ref().and_then(|n| w.held.get(n)).is_some_and(|h| Arc::ptr_eq(h, &c.seat))
    }

    /// The memory held for `s`'s bot, as MEMORY records to its engine: its own, its user's, then the END.
    fn send(&self, st: &mut SeatState) {
        st.memory_out.clear();
        let (world_base, world_log, mine) = {
            let users = self.users.lock();
            let world = users.world(st.user_id, self.number).expect("a seat's held user");
            let world = held(&world);
            (world.base.clone(), world.log.clone(), users.of(st.user_id))
        };
        let (bot_base, bot_log) = {
            let b = held(&st.bot);
            (b.base.clone(), b.log.clone())
        };
        memory_records(&mut st.memory_out, ef::STORE_BOT, ef::PART_BASE, &bot_base);
        memory_records(&mut st.memory_out, ef::STORE_BOT, ef::PART_LOG, &bot_log);
        memory_records(&mut st.memory_out, ef::STORE_WORLD, ef::PART_BASE, &world_base);
        memory_records(&mut st.memory_out, ef::STORE_WORLD, ef::PART_LOG, &world_log);
        memory_records(&mut st.memory_out, ef::STORE_USER, ef::PART_BASE, &user_row(&mine));
        memory_records(&mut st.memory_out, ef::STORE_END, ef::PART_BASE, &[]);
    }

    /// A save of the player of `s` is taken, of `kind`: a SAVE record to its engine where it is open, and what of its
    /// memory changed since last written, none for nothing ([`hosted_memory::Source::take`]). A durable save takes
    /// none: the memory goes with the periodic and final saves alone, whose spread bounds its writes whatever a script
    /// makes durable saves of (docs/hosted-engine.md §10).
    pub fn take(&self, s: &HostedSeat, kind: i32) -> Option<Saved> {
        let mut w = self.lock();
        let mut st = s.st();
        if st.link.is_some() && st.state == State::Open {
            save_record(&mut st.records, kind);
        }
        if st.memory != Memory::Held || kind == hosted_memory::DURABLE {
            return None;
        }
        let (bot, bot_changes) = {
            let b = held(&st.bot);
            ((b.changes > b.written).then(|| b.kept()), b.changes)
        };
        // A seat ended may take after its user was freed, all of it written: nothing of theirs to take then.
        let (world_held, world, world_changes, user) = {
            let users = self.users.lock();
            let wh = users.world(st.user_id, self.number);
            let (world, changes) = match &wh {
                Some(h) => {
                    let h = held(h);
                    ((h.changes > h.written).then(|| h.kept()), h.changes)
                }
                None => (None, 0),
            };
            (wh, world, changes, users.unwritten(st.user_id))
        };
        // The saves taken are keyed as Java's records are, a kept memory by the copy the take made
        // (EngineWorld.java:135, :756-757).
        let taken = if bot.is_some() || world.is_some() {
            w.takes += 1;
            w.takes
        } else {
            0
        };
        let saved = Saved { user_id: st.user_id, world: self.number, bot, world_memory: world, user, taken };
        if saved.is_empty() {
            return None;
        }
        let t = Taken {
            saved: saved.clone(),
            name: st.name.clone(),
            bot: st.bot.clone(),
            bot_changes,
            world: world_held,
            world_changes,
            user_id: st.user_id,
            user_version: saved.user.as_ref().map_or(0, |u| u.version),
        };
        // A save equal to one taken and not yet stored takes its place, where it stands.
        match w.taken.iter_mut().find(|o| o.saved == saved) {
            Some(o) => *o = t,
            None => {
                w.taken.push_back(t);
                if w.taken.len() > TAKEN_MOST {
                    w.taken.pop_front();
                }
            }
        }
        Some(saved)
    }

    /// `saved`, which [`EngineWorld::take`] gave, is committed: what it holds is written.
    pub fn stored(&self, saved: &Saved) {
        let mut w = self.lock();
        let Some(at) = w.taken.iter().position(|t| t.saved == *saved) else { return };
        let t = w.taken.remove(at).expect("found");
        {
            let mut b = held(&t.bot);
            b.written = b.written.max(t.bot_changes);
        }
        w.unsaved.retain(|_, e| {
            let e = held(e);
            e.changes > e.written
        });
        self.users.lock().written(t.user_id, t.user_version, t.world.as_ref(), t.world_changes);
    }

    /// The engine's command `kind` with `body` for seat `seat` of `l`; none open is nothing.
    pub(super) fn command(&self, l: &Arc<EngineLink>, seat: i32, kind: i32, body: Vec<u8>) {
        let s = {
            let mut w = self.lock();
            match w.side(l).and_then(|side| side.seats.get(&seat)).cloned() {
                Some(s) if s.st().state == State::Open => s,
                _ => return,
            }
        };
        s.command(kind, body);
    }

    /// Takes the next accept ordinal now for seat `seat` of `l`: a replay that plays a recorded connection as a seat
    /// (the relabel replay) takes it where the connection was accepted, so every later connection keeps its own. Its
    /// OPEN gets it; or, where `socket_login`, the seat is accepted now, as the socket was, and logs in with the
    /// socket's own login packet ([`EngineWorld::relabelled`]) instead of an OPEN. Needs the test capability (the
    /// host's).
    pub fn pin(&self, l: &Arc<EngineLink>, seat: i32, socket_login: bool) -> Result<u32, String> {
        let s = {
            let mut w = self.lock();
            let number = self.number;
            let Some(side) = w.side(l) else { return Err(format!("the link is not served world {number}")) };
            if side.seats.get(&seat).is_some_and(|was| !was.st().gone) || side.pinned.contains_key(&seat) {
                return Err(format!("seat {seat} of world {number} is taken"));
            }
            let ordinal = (self.ordinals)();
            if !socket_login {
                side.pinned.insert(seat, ordinal);
                return Ok(ordinal);
            }
            let s = HostedSeat::new(&self.arc(), l.clone(), seat, ordinal, "127.0.0.1".to_string(), true);
            w.side(l).expect("served").seats.insert(seat, s.clone());
            s
        };
        (self.sink)(NetEvent::Accepted(s.connection()));
        Ok(s.ordinal())
    }

    /// A recorded custom client's packet for seat `seat` of `l`, read when it is handled (the relabel replay); false
    /// where the seat has no player in the world to take it, which drops it, as a command.
    pub fn relabelled(&self, l: &Arc<EngineLink>, seat: i32, opcode: i32, payload: Vec<u8>) -> bool {
        let s = {
            let mut w = self.lock();
            let Some(s) = w.side(l).and_then(|side| side.seats.get(&seat)).cloned() else { return false };
            let state = s.st().state;
            if state != State::Open && !(s.socket_login && state == State::Login) {
                return false;
            }
            s
        };
        s.relabelled(opcode, payload)
    }

    /// `l` is gone: its seats stay as silent connections, their players held to the activity time-out.
    pub(super) fn lost(&self, l: &Arc<EngineLink>) {
        let mut unanswered = Vec::new();
        {
            let mut w = self.lock();
            let Some(at) = w.sides.iter().position(|s| Arc::ptr_eq(&s.link, l)) else { return };
            let side = w.sides.remove(at);
            for s in side.seats.values() {
                if !s.st().gone && self.let_go(&mut w, s) {
                    unanswered.push(s.clone());
                }
            }
        }
        for s in unanswered {
            (self.sink)(NetEvent::Closed(s.connection()));
        }
    }

    /// What the world wrote to `s`: in its login, the first byte is the answer, a success from 0x40 on (as the custom
    /// client's from 205, `BotChannel`); after it, records for its engine.
    pub(super) fn written(&self, s: &HostedSeat, b: &[u8]) {
        let mut w = self.lock();
        let mut st = s.st();
        let Some(link) = st.link.clone() else { return };
        if st.state == State::Ended || st.state == State::Detached {
            return;
        }
        let mut b = b;
        if st.state == State::Login {
            if s.socket_login && b.len() != 1 {
                // Its session id, which a socket is sent before its login's one-byte answer: the engine has no use
                // for it.
                return;
            }
            let code = i32::from(b[0]);
            b = &b[1..];
            let id = st.id;
            if code & 0x40 != 0 {
                st.state = State::Open;
                st.answer = code;
                control(w.side(&link).expect("served"), ef::OPENED, id, code);
            } else {
                self.ended(&mut w, &mut st);
                control(w.side(&link).expect("served"), ef::REFUSED, id, code);
                return;
            }
        }
        if !b.is_empty() {
            st.records.bytes(b);
        }
    }

    /// The world closes `s`: its engine is told, unless the seat had ended already; true the first time the world is
    /// to hear of the close.
    pub(super) fn closed(&self, s: &HostedSeat) -> bool {
        let code = s.close_code();
        let mut w = self.lock();
        let mut st = s.st();
        if let Some(link) = st.link.clone()
            && matches!(st.state, State::Open | State::Login | State::Reattaching)
        {
            let id = st.id;
            if let Some(side) = w.side(&link) {
                control(side, ef::CLOSED, id, code);
            }
        }
        if let Some(name) = st.name.clone()
            && w.held.get(&name).is_some_and(|h| std::ptr::eq(&**h, s))
        {
            w.held.remove(&name);
        }
        self.ended(&mut w, &mut st);
        drop(st);
        tell(s)
    }

    /// The seat ends ([`EngineWorld::release`]); one with changes of its bot's memory no save stored is kept in
    /// `unsaved` until one is.
    fn ended(&self, w: &mut Inner, st: &mut SeatState) {
        st.state = State::Ended;
        st.gone = true;
        if let Some(name) = &st.name
            && st.memory == Memory::Held
        {
            let unsaved = {
                let b = held(&st.bot);
                b.changes > b.written
            };
            if unsaved {
                w.unsaved.insert(name.clone(), st.bot.clone());
            }
        }
        self.release(st);
    }

    /// `s`'s read let go of, and its user's memory no longer held for it.
    fn release(&self, st: &mut SeatState) {
        let mut users = self.users.lock();
        if st.reading != 0 {
            users.back(st.reading);
            st.reading = 0;
        }
        if st.memory == Memory::Held && !st.unseated {
            st.unseated = true;
            users.unseated(st.user_id);
        }
    }

    /// The seat's HIDDEN_NPCS record, when the set changed.
    fn hidden(&self, now: &[i32], st: &mut SeatState) {
        if now == st.hidden.as_slice() {
            return;
        }
        st.hidden = now.to_vec();
        let n = now.len() as i32;
        st.records.u16(5 + 2 * n).u8(hg::HIDDEN_NPCS).u16(n);
        for &i in now {
            st.records.u16(i);
        }
    }

    /// Each seat's watch brought up to date as the tick ends, under the world: the engine told of a seat watched or no
    /// more (WATCH), its variables asked for (ASK_VARS), and each watched seat's part taken onto `parts`, the lines
    /// from its records as the tick left them.
    #[allow(clippy::too_many_arguments)]
    fn watch_seat(
        &self,
        w: &mut Inner,
        side_at: usize,
        s: &HostedSeat,
        st: &SeatState,
        tick: i32,
        nanos: i64,
        parts: &mut Vec<Part>,
    ) {
        let o = s.ordinal();
        let name = match &st.name {
            Some(n) if !st.gone && st.state == State::Open => {
                Some(w.folded.entry(o).or_insert_with(|| bot_watch::fold(n)).clone())
            }
            _ => None,
        };
        let page = name.as_ref().is_some_and(|n| self.watch.watched(n));
        let list = name.as_ref().is_some_and(|n| self.watch.listed(n));
        if !page && !list {
            if let Some(x) = w.watched.remove(&o)
                && !st.gone
                && x.told != 0
            {
                control(&mut w.sides[side_at], ef::WATCH, st.id, 0);
            }
            return;
        }
        let name = name.expect("watched");
        if !w.watched.contains_key(&o) {
            let mut x = Watched::new(name.clone());
            if let Some(&state) = w.states.get(&o) {
                x.state = state;
                x.state_new = true;
            }
            w.watched.insert(o, x);
        }
        let code = (if page { ef::WATCH_PAGE } else { 0 }) | (if list { ef::WATCH_LIST } else { 0 });
        if w.watched[&o].told != code {
            control(&mut w.sides[side_at], ef::WATCH, st.id, code);
            w.watched.get_mut(&o).expect("watched").told = code;
        }
        let vars_at = w.watched[&o].vars_at;
        let taken = self.watch.take(&name, nanos, vars_at);
        if taken & bot_watch::ASK != 0 {
            control(&mut w.sides[side_at], ef::ASK_VARS, st.id, 0);
            w.watched.get_mut(&o).expect("watched").vars_at = nanos;
        }
        let x = w.watched.get_mut(&o).expect("watched");
        let full = taken & bot_watch::FRESH != 0;
        let lines = lines(st.records.as_slice(), x.heard.as_deref());
        let noted = x.status_new || x.log.is_some();
        if full || x.state_new || x.turn != 0 || !lines.is_empty() || x.vars.is_some() || noted {
            let state = full || x.state_new;
            let status = if full || x.status_new { x.status.clone() } else { None };
            let log = if full { Some(x.ring.iter().cloned().collect()) } else { x.log.clone() };
            let mut program = None;
            let mut templates = None;
            if (full || noted)
                && let Some(links) = self.links.upgrade()
                && let Some((p, t)) = links.program(self.number, &name)
                && (full || x.program.as_ref() != Some(&p))
            {
                x.program = Some(p.clone());
                program = Some(p);
                templates = Some(t);
            }
            parts.push(Part {
                name: x.name.clone(),
                world: self.number,
                tick,
                full,
                state: if state { x.state } else { 0 },
                why: if state { x.why.clone() } else { String::new() },
                turn: x.turn,
                taken: x.taken,
                bucket: x.bucket,
                lines,
                vars: x.vars.clone(),
                status,
                log_whole: full || x.log_whole,
                log,
                program,
                templates,
            });
        }
        x.status_new = false;
        x.log = None;
        x.log_whole = false;
        x.state_new = false;
        x.turn = 0;
        x.vars = None;
        x.heard = None;
    }

    /// Tick `tick` ends: each link is sent the world's frame, its seats' players and what the world wrote to each,
    /// then its controls, in the seats' order, then the tick's WORLD section from `world` (none for none): its delta
    /// to each link sent a snapshot since it came or asked for one, else its snapshot, else none. A seat gone is
    /// dropped once its frame carried it.
    pub fn tick_end(&self, tick: i32, world: Option<&mut EngineWire>, hooks: &mut dyn TickHooks) {
        let delta = world.as_ref().is_some_and(|w| w.has_delta());
        let snapshot = world.as_ref().is_some_and(|w| w.has_snapshot());
        let mut to = Vec::new();
        let mut ticks = Vec::new();
        // The tick's sections, made once and shared by the links they go to.
        let (mut delta_section, mut snapshot_section): (Option<el::Section>, Option<el::Section>) = (None, None);
        let mut me = [0i32; 4];
        // Each open seat whose player is in the world has its bot's memory read, once (docs/hosted-engine.md §10).
        let mut read = Vec::new();
        {
            let w = self.lock();
            for side in &w.sides {
                for s in side.seats.values() {
                    let mut st = s.st();
                    if st.state == State::Open
                        && st.memory == Memory::Wanted
                        && tick.wrapping_sub(st.memory_again_at) >= 0
                        && hooks.self_of(s.ordinal(), &mut me)
                    {
                        st.memory = Memory::Asked;
                        st.reading = self.users.lock().asking();
                        read.push(s.clone());
                    }
                }
            }
        }
        for s in read {
            let world = self.arc();
            hooks.load_memory(s.ordinal(), Box::new(move |m| world.loaded(&s, m, tick)));
        }
        let mut watch_nanos = 0i64;
        let mut parts: Option<Vec<Part>> = None;
        let now = self.watch.nanos();
        {
            let mut guard = self.lock();
            let w = &mut *guard;
            if self.watch.any() || !w.watched.is_empty() {
                parts = Some(Vec::new());
            }
            for side_at in 0..w.sides.len() {
                let mut memory_left = MEMORY_A_TICK;
                let mut t = el::Tick { world: self.number as u16, tick: tick as u32, ..el::Tick::default() };
                let seats: Vec<(i32, Arc<HostedSeat>)> =
                    w.sides[side_at].seats.iter().map(|(k, s)| (*k, s.clone())).collect();
                for (key, s) in seats {
                    let mut st = s.st();
                    let o = s.ordinal();
                    let inside = st.state == State::Open && hooks.self_of(o, &mut me);
                    if inside {
                        let interests = s.interests();
                        if interests != st.applied {
                            hooks.interests(o, interests);
                            st.applied = interests;
                        }
                        w.hidden_now.clear();
                        hooks.hidden_npcs(o, &mut w.hidden_now);
                        let now_hidden = std::mem::take(&mut w.hidden_now);
                        self.hidden(&now_hidden, &mut st);
                        w.hidden_now = now_hidden;
                        if s.views_checked() {
                            hooks.check_view(o, &mut st.records);
                        }
                    }
                    if let Some(parts) = parts.as_mut() {
                        let t0 = self.watch.nanos();
                        self.watch_seat(w, side_at, &s, &st, tick, now, parts);
                        watch_nanos += self.watch.nanos() - t0;
                    }
                    while memory_left > 0 && st.state == State::Open {
                        let Some(r) = st.memory_out.pop_front() else { break };
                        st.records.bytes(&r);
                        memory_left -= r.len() as i64;
                    }
                    if inside || st.records.size() > 0 {
                        let at = |v: i32| if inside { v as u16 } else { 0 };
                        t.seats.push(el::SeatTick {
                            seat: st.id as u32,
                            flags: if inside { (ef::IN_WORLD | me[3]) as u8 } else { 0 },
                            index: at(me[0]),
                            x: at(me[1]),
                            y: at(me[2]),
                            records: st.records.take(),
                        });
                    }
                    if st.gone {
                        w.sides[side_at].seats.remove(&key);
                        w.states.remove(&o);
                        w.watched.remove(&o);
                        w.folded.remove(&o);
                    }
                }
                assert!(t.seats.len() <= 0xFFFF, "{} seats in one frame", t.seats.len());
                let side = &mut w.sides[side_at];
                t.controls = std::mem::take(&mut side.controls);
                t.section = match world.as_deref() {
                    Some(wire) if side.synced && delta => {
                        Some(delta_section.get_or_insert_with(|| el::Section::from(wire.delta())).clone())
                    }
                    Some(wire) if snapshot => {
                        side.synced = true;
                        Some(snapshot_section.get_or_insert_with(|| el::Section::from(wire.snapshot())).clone())
                    }
                    _ => None,
                };
                to.push(side.link.clone());
                ticks.push(Box::new(t));
            }
        }
        if let Some(wire) = world {
            wire.sent();
        }
        if let Some(parts) = parts {
            let t0 = self.watch.nanos();
            self.watch.post(parts);
            self.watch.game_nanos.fetch_add(watch_nanos + self.watch.nanos() - t0, Ordering::Relaxed);
        }
        let me = self.arc();
        for (l, t) in to.iter().zip(ticks) {
            l.tick(&me, t);
        }
        // The bots waiting to log in again whose wait is over, after the tick's frame (docs/hosted-engine.md §12.5).
        if let Some(links) = self.links.upgrade() {
            links.wake(self.number, tick, hooks.free_slots());
        }
    }

    /// Whether any link is served: the world's feed is then wanted for its WORLD sections.
    pub fn served(&self) -> bool {
        !self.lock().sides.is_empty()
    }

    /// Whether a link waits for a snapshot of the world: the next sample is to be a full one.
    pub fn wants_snapshot(&self) -> bool {
        self.lock().sides.iter().any(|s| !s.synced)
    }

    /// Whether a seat's bot cares about chat (CHAT): the WORLD sections carry it.
    pub fn wants_chat(&self) -> bool {
        let w = self.lock();
        w.sides.iter().any(|side| side.seats.values().any(|s| !s.st().gone && s.interests() & hg::CHAT != 0))
    }

    /// Leaves the links: the world is closing.
    pub fn close(&self) {
        {
            let mut w = self.lock();
            w.closed = true;
            for side in &w.sides {
                for s in side.seats.values() {
                    self.release(&mut s.st());
                }
            }
            for s in w.held.values() {
                self.release(&mut s.st());
            }
        }
        if let Some(links) = self.links.upgrade() {
            links.detach(&self.arc());
        }
    }
}

impl HostedEngine for EngineWorld {
    fn served(&self) -> bool {
        EngineWorld::served(self)
    }

    fn wants_snapshot(&self) -> bool {
        EngineWorld::wants_snapshot(self)
    }

    fn wants_chat(&self) -> bool {
        EngineWorld::wants_chat(self)
    }

    fn tick_end(&self, tick: i32, world: Option<&mut EngineWire>, hooks: &mut dyn TickHooks) {
        EngineWorld::tick_end(self, tick, world, hooks);
    }

    fn close(&self) {
        EngineWorld::close(self);
    }
}
