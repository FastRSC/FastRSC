//! One channel of a bot transport link (docs/bot-transport.md §2, §12.2).

use crate::Locked;
use crate::bot_transport::{BotTransport, Seats, World};
use crate::family::{self, Family};
use crate::monitor::Monitor;
use fastrsc_botlink::wire;
use fastrsc_engine_link::hosted_family;
use fastrsc_net::event::{Connection, NetEvent};
use fastrsc_net::frame::{Frame, FrameDecoder};
use fastrsc_net::ws::Handshake;
use fastrsc_prelogin::families::OpcodeCheck;
use fastrsc_prelogin::frame_reader::{Client, Framing};
use fastrsc_prelogin::isaac::Isaac;
use std::sync::atomic::{AtomicBool, AtomicI32, AtomicU8, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, Weak};
use std::time::Instant;

/// What a channel needs of what carries it to its client: the opens in flight, its id in the carrier's table, the
/// answer to its open, its bytes and its end. Each call may come from any thread; none blocks.
pub trait Carrier: Send + Sync {
    /// An open handed to a world, its answer not yet come.
    fn open_sent(&self);

    /// An open answered.
    fn open_answered(&self);

    /// `c` is the carrier's channel `id` from now on.
    fn put(&self, id: i32, c: &Arc<BotChannel>);

    /// Channel `id` free again, if it still names `c`.
    fn forget(&self, id: i32, c: &Arc<BotChannel>);

    /// The server ends channel `id`, if it still names `c`, for `reason` ([`wire::CLOSED`]'s).
    fn close_channel(&self, id: i32, c: &Arc<BotChannel>, reason: u8);

    /// Channel `id`'s open answered: OPENED's status, the family's code, and how long to wait before another.
    fn opened(&self, w: Option<&Arc<World>>, id: i32, status: u8, code: i32, retry_after_ms: i32);

    /// Channel `id`'s open held in `w`'s queue for a slot, its OPENED to come ([`wire::HELD`]).
    fn held(&self, w: &Arc<World>, id: i32);

    /// `c`'s bytes, written by its world, for channel `id`. Under `c`.
    fn data(&self, c: &Arc<BotChannel>, id: i32, b: &[u8]);

    /// The carrier as the log names it.
    fn label(&self) -> String;

    /// The client's address, as the transport resolved it.
    fn host(&self) -> String;

    /// Whether the carrier came over TLS, or from a trusted proxy that ended it.
    fn tls(&self) -> bool;

    /// The client's name, as its HELLO gave it.
    fn client(&self) -> String;

    /// Whether it is the browser client's link: a deliberate deviation (design §2, D-browser-link).
    fn browser(&self) -> bool {
        false
    }

    /// Whether it is a map link's: a deliberate deviation (design §2, D-map-control).
    fn map(&self) -> bool {
        false
    }

    /// What its WebSocket upgrade said of the client, a browser link's or a map link's; none otherwise.
    fn upgrade(&self) -> Option<Arc<Handshake>> {
        None
    }

    /// An open of its was refused NOT_YOURS: whatever signed the carrier in checked again.
    fn not_yours(&self) {}
}

/// The login's answer for a full world (`Logins`' WORLD_IS_FULL).
const WORLD_IS_FULL: i32 = 14;

/// Whether `a` is the carrier `b`.
fn same(a: &Arc<dyn Carrier>, b: &dyn Carrier) -> bool {
    std::ptr::addr_eq(Arc::as_ptr(a), b as *const dyn Carrier)
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum State {
    /// The login handed to the world, its answer not yet written.
    Login,
    /// Answered OK: the world's bytes go out as DATA.
    Open,
    /// Its link lost, its player in the world until the world closes it: writes dropped.
    Detached,
    /// Taken up by an OPEN on a link, the world asked to send the full login state: writes dropped until it has.
    Reattaching,
    /// Ended: the world told.
    Ended,
    /// A hosted-family channel whose OPEN found its world full: its login's connection gone, the OPEN unanswered and
    /// its id the link's, waiting in its world's queue for a slot (D-hosted-family).
    Held,
}

/// What a hosted-family channel's OPEN asked for, which a held one logs in with again.
#[derive(Clone)]
pub(crate) struct Asked {
    pub username: String,
    pub token: String,
    pub uid: i64,
    pub interests: i32,
    /// Its link's user, whose turn it waits for.
    pub user: i64,
}

/// A hosted-family channel's messages coming in, what the world wrote it since its last SEAT, the interests its
/// records were last written for, and what its close is for.
#[derive(Default)]
struct Seat {
    reader: hosted_family::Reader,
    records: Vec<u8>,
    applied: i32,
    closing_for: i32,
    closes_with: Option<Arc<AtomicI32>>,
}

const STATES: [State; 6] = [State::Login, State::Open, State::Detached, State::Reattaching, State::Ended, State::Held];

/// What waits for a link to write of a channel, in one of its batches: the DATA bytes, the 4 MiB a socket may queue
/// (U7) counted against them. Under that link's lock.
#[derive(Default)]
pub(crate) struct Queued {
    /// The link's id; 0 for none.
    pub(crate) on: u32,
    pub(crate) batch: u64,
    pub(crate) bytes: u64,
}

/// A [`Connection`] of its own to its world, with its own ordinal, frame decoder, session and player, which never
/// sees the link. Its family's stream runs inside it, as on a socket after the login's answer but with no ISAAC: the
/// login itself is the transport's OPEN, handed to the world as the custom login packet its plain mode sends whatever
/// the family, and the answer byte the world writes back is turned into OPENED.
///
/// The channel outlives its link: a lost link leaves a joined channel's player in the world as a connection cut where
/// the world sees nothing leaves it, writes to it dropped, until the world's own rules take it out, the 30 s with no
/// packet (GameStateUpdater.java:116-118) or a logout, and meanwhile an OPEN of the same account and family with the
/// same session token on any link of the JVM reattaches the channel there (§3.10).
/// A deliberate deviation (design §2, D-bot-reattach). A CLOSE is its client's leaving, as a socket its client closes:
/// the world told at once, with no hold.
///
/// What carries it is a [`Carrier`]: a bot link, or a session the map started, held by the map links that control it,
/// a deliberate deviation (design §2, D-map-control).
pub struct BotChannel {
    me: Weak<BotChannel>,
    transport: Arc<BotTransport>,
    pub world: Arc<World>,
    ordinal: u32,
    /// The version OPEN named, whose family the channel carries.
    pub version: i32,
    /// Its player's family: the custom client's for a hosted-family channel.
    family: Option<Family>,
    /// Whether it is a hosted-family channel ([`hosted_family`]): a deliberate deviation (design §2, D-hosted-family).
    hosted: bool,
    /// A hosted-family channel's seat: what its bot cares about, as OPEN and INTEREST set it.
    interests: AtomicI32,
    seat: Mutex<Seat>,
    pub host: String,
    pub tls: bool,
    pub client: String,
    /// The account's name as the login sanitizes it, lower case: what a reattach is looked up by.
    pub name: String,
    /// Whether its link is a browser link, as a reattach, by the same token, keeps it.
    browser: bool,
    /// Whether the map started it.
    map: bool,
    /// Its opening link's WebSocket upgrade, a browser channel's or a map control's; else none.
    upgrade: Option<Arc<Handshake>>,
    token_hash: Vec<u8>,
    decoder: FrameDecoder,
    handled: AtomicU64,
    written: AtomicU64,
    created: Instant,

    /// Held for what Java's monitor on the channel is: `link` is written under it; `id` and `state` are read by the
    /// link's reader without it.
    monitor: Monitor,
    link: Mutex<Option<Arc<dyn Carrier>>>,
    id: AtomicI32,
    state: AtomicU8,
    success_code: AtomicI32,
    told: AtomicBool,
    pub(crate) queued: Mutex<Queued>,
    /// Whether the transport's count of the host's channels still holds this one.
    pub(crate) counted: AtomicBool,

    joined: AtomicBool,
    closing: AtomicBool,
    closed: AtomicBool,
    player: Mutex<Option<String>>,
    /// A hosted-family channel's OPEN, which a full world holds and opens again.
    asked: Mutex<Option<Asked>>,
    /// The number it waits as in its world's queue, from the first time its OPEN found the world full; 0 for none.
    pub(crate) waiter: AtomicU64,
}

impl BotChannel {
    pub fn new(
        world: &Arc<World>,
        ordinal: u32,
        link: Arc<dyn Carrier>,
        id: i32,
        name: &str,
        token_hash: Vec<u8>,
        version: i32,
    ) -> Arc<BotChannel> {
        let hosted = version == hosted_family::VERSION;
        let browser = link.browser();
        let map = link.map();
        let decoder = FrameDecoder::new();
        decoder.mark_custom();
        Arc::new_cyclic(|me| BotChannel {
            me: me.clone(),
            transport: world.transport(),
            world: world.clone(),
            ordinal,
            version,
            family: if hosted { Some(Family::Custom) } else { Family::of(version) },
            hosted,
            interests: AtomicI32::new(0),
            seat: Mutex::new(Seat::default()),
            host: link.host(),
            tls: link.tls(),
            client: link.client(),
            name: name.to_string(),
            browser,
            map,
            upgrade: if browser || map { link.upgrade() } else { None },
            token_hash,
            decoder,
            handled: AtomicU64::new(0),
            written: AtomicU64::new(0),
            created: Instant::now(),
            monitor: Monitor::default(),
            link: Mutex::new(Some(link)),
            id: AtomicI32::new(id),
            state: AtomicU8::new(State::Login as u8),
            success_code: AtomicI32::new(0),
            told: AtomicBool::new(false),
            queued: Mutex::new(Queued::default()),
            counted: AtomicBool::new(true),
            joined: AtomicBool::new(false),
            closing: AtomicBool::new(false),
            closed: AtomicBool::new(false),
            player: Mutex::new(None),
            asked: Mutex::new(None),
            waiter: AtomicU64::new(0),
        })
    }

    /// A hosted-family channel's OPEN, kept to log it in again should its world be full.
    pub(crate) fn asked(&self, asked: Asked) {
        *self.asked.locked() = Some(asked);
    }

    /// Whether it waits for a slot, its OPEN held.
    pub fn held(&self) -> bool {
        self.state() == State::Held
    }

    /// What carries it while it is held; none once it is not.
    pub(crate) fn held_by(&self) -> Option<Arc<dyn Carrier>> {
        let _held = self.monitor.enter();
        if self.state() != State::Held { None } else { self.carrier() }
    }

    /// A held OPEN's slot come: a new channel for its id, a new connection of its world with the next ordinal, the
    /// carrier's in its place, its OPEN in flight again; this one ended. None for one no longer held. Game thread.
    pub(crate) fn reopened(&self) -> Option<(Arc<BotChannel>, Asked)> {
        let _held = self.monitor.enter();
        if self.state() != State::Held {
            return None;
        }
        let carrier = self.carrier()?;
        let asked = self.asked.locked().clone()?;
        let id = self.id();
        let c = BotChannel::new(
            &self.world,
            (self.world.ordinals)(),
            carrier.clone(),
            id,
            &self.name,
            self.token_hash.clone(),
            self.version,
        );
        c.opened_with(asked.interests);
        c.asked(asked.clone());
        c.waiter.store(self.waiter.swap(0, Ordering::SeqCst), Ordering::SeqCst);
        *self.link.locked() = None;
        self.end();
        carrier.open_sent();
        carrier.put(id, &c);
        Some((c, asked))
    }

    /// A held OPEN answered at last with `status` and the login's `code`, its id the carrier's no more: in the link's
    /// own frames, as its world may be going. Any thread.
    pub(crate) fn let_go(&self, status: u8, code: i32) {
        let _held = self.monitor.enter();
        if self.state() != State::Held {
            return;
        }
        let me = self.me();
        if let Some(l) = self.carrier() {
            l.forget(self.id(), &me);
            l.opened(None, self.id(), status, BotTransport::code(self.version, code), 0);
        }
        *self.link.locked() = None;
        self.unwait();
        self.end();
    }

    /// Waits for a slot no more, if it did.
    fn unwait(&self) {
        self.world.unhold(self.waiter.swap(0, Ordering::SeqCst));
    }

    /// A hosted-family channel's bot cares about `interests` from its open on.
    pub(crate) fn opened_with(&self, interests: i32) {
        self.interests.store(interests, Ordering::SeqCst);
        self.seat.locked().applied = interests;
    }

    fn me(&self) -> Arc<BotChannel> {
        self.me.upgrade().expect("a channel in use is held")
    }

    pub fn id(&self) -> i32 {
        self.id.load(Ordering::SeqCst)
    }

    pub fn state(&self) -> State {
        STATES[self.state.load(Ordering::SeqCst) as usize]
    }

    fn set(&self, state: State) {
        self.state.store(state as u8, Ordering::SeqCst);
    }

    fn carrier(&self) -> Option<Arc<dyn Carrier>> {
        self.link.locked().clone()
    }

    /// What carries it now, which a state with a carrier always has.
    fn carried(&self) -> Arc<dyn Carrier> {
        self.carrier().expect("a channel logging in, open or reattaching has its carrier")
    }

    fn is_joined(&self) -> bool {
        self.joined.load(Ordering::SeqCst)
    }

    fn player(&self) -> String {
        self.player.locked().clone().unwrap_or_else(|| "null".into())
    }

    /// The world told of the channel, then its login packet read, the custom client's; then the family's framing, so
    /// a frame the client sends once it has OPENED is read as its family's whenever the join comes.
    pub fn start(&self, login_frame: &[u8]) {
        (self.world.sink)(NetEvent::Accepted(self.me()));
        self.feed(login_frame);
        if self.family != Some(Family::Custom)
            && let Some(framing) = family::channel_framing(self.version)
        {
            self.decoder.plain(framing);
        }
    }

    /// A DATA frame's bytes on `from`'s channel `channel`, the next of the channel's stream; false, and nothing done,
    /// when the channel is still that one and not open. Link reader of `from`.
    pub fn received(&self, from: &dyn Carrier, channel: i32, b: &[u8]) -> Result<bool, wire::ProtocolError> {
        let _held = self.monitor.enter();
        if !self.carrier().is_some_and(|l| same(&l, from)) || self.id() != channel {
            // Taken over by a reattach or closed by the server since the reader looked it up: bytes crossing its
            // CLOSED.
            return Ok(true);
        }
        if self.state() != State::Open {
            return Ok(false);
        }
        if self.hosted {
            let mut seat = self.seat.locked();
            seat.reader
                .feed(b, hosted_family::MAX_IN, &mut |kind, body| self.message(kind, body))
                .map_err(|e| wire::ProtocolError::new(wire::PROTOCOL_ERROR, e.0))?;
        } else {
            self.feed(b);
        }
        Ok(true)
    }

    /// One of a hosted-family channel's messages from its engine: a command, read once its player is in the world as
    /// a hosted seat's is, or its interests; any other type, the trusted extension's among them, breaks the link's
    /// protocol (docs/self-hosted-bots.md §3.4). A deliberate deviation (design §2, D-hosted-family).
    fn message(&self, kind: u8, body: &[u8]) -> Result<(), fastrsc_engine_link::Malformed> {
        match kind {
            hosted_family::COMMAND => {
                let Some((&command, fields)) = body.split_first() else {
                    return Err(fastrsc_engine_link::Malformed("a hosted COMMAND with no command".into()));
                };
                if !self.is_joined() || self.closing.load(Ordering::SeqCst) {
                    return Ok(());
                }
                let n = fields.len();
                self.handled.fetch_add(n as u64 + 1, Ordering::SeqCst);
                let mut f = Frame::new(i32::from(command), fields.to_vec(), n + 1, true);
                f.length = n as i32 + 1;
                f.hosted = true;
                (self.world.sink)(NetEvent::Read(self.me(), f));
                Ok(())
            }
            hosted_family::INTEREST => {
                let [hi, lo] = body else {
                    return Err(fastrsc_engine_link::Malformed(format!("a hosted INTEREST of {} bytes", body.len())));
                };
                self.interests.store(i32::from(u16::from_be_bytes([*hi, *lo])), Ordering::SeqCst);
                Ok(())
            }
            _ => Err(fastrsc_engine_link::Malformed(format!("a hosted message of type {kind} on a launcher link"))),
        }
    }

    /// A hosted-family channel's tick, at its world's flush point on the game thread: its interests, changed since,
    /// applied to its records from the next tick on; then its SEAT, while its player is in the world or records wait.
    pub(crate) fn tick_end(&self, tick: i32, seats: &mut dyn Seats) {
        let _held = self.monitor.enter();
        if self.state() != State::Open {
            return;
        }
        let mut me = [0; 4];
        let in_world = seats.self_of(self.ordinal, &mut me);
        let interests = self.interests.load(Ordering::SeqCst);
        let mut seat = self.seat.locked();
        if in_world && interests != seat.applied {
            seats.interests(self.ordinal, interests);
            seat.applied = interests;
        }
        if in_world || !seat.records.is_empty() {
            self.send_seat(&mut seat, tick, in_world.then_some(me));
        }
    }

    /// A hosted-family channel's RULES, first after its OPENED OK. Under the channel.
    fn send_rules(&self, l: &dyn Carrier, id: i32) {
        if self.hosted {
            let idle = u32::try_from(self.world.hooks.idle_ms()).unwrap_or(0);
            l.data(&self.me(), id, &hosted_family::rules(idle));
        }
    }

    fn send_seat(&self, seat: &mut Seat, tick: i32, me: Option<[i32; 4]>) {
        let [index, x, y, flags] =
            me.map_or([0; 4], |m| [m[0], m[1], m[2], i32::from(fastrsc_engine_link::IN_WORLD) | m[3]]);
        let m = hosted_family::seat(tick, flags as u8, index, x, y, &seat.records);
        seat.records.clear();
        self.carried().data(&self.me(), self.id(), &m);
    }

    fn feed(&self, b: &[u8]) {
        let me = self.me();
        self.decoder.feed(b, self.is_joined(), &mut |f| {
            let wire_bytes = f.wire_bytes as u64;
            (self.world.sink)(NetEvent::Read(me.clone(), f));
            self.handled.fetch_add(wire_bytes, Ordering::SeqCst);
        });
        if self.decoder.broken() {
            // RSCConnectionHandler.exceptionCaught closes the channel (RSCConnectionHandler.java:217-220).
            Connection::close(self);
        }
    }

    /// An OPEN of `family` with the session token `hash` as `to`'s channel `to_id` takes the channel up, when its
    /// player has joined and is not leaving, the token is the one it opened with and the family its own: the old
    /// link, if still open, told it was taken over; the world asked to send the login state, after which OPENED
    /// answers. False, and nothing done, otherwise. Link reader of `to`.
    pub fn try_reattach(
        &self,
        to: &Arc<dyn Carrier>,
        to_id: i32,
        hash: &[u8],
        family: Family,
        hosted: bool,
        interests: i32,
    ) -> bool {
        let me = self.me();
        {
            let _held = self.monitor.enter();
            let state = self.state();
            if !self.is_joined()
                || self.closing.load(Ordering::SeqCst)
                || !(state == State::Open || state == State::Detached)
                || Some(family) != self.family
                || hosted != self.hosted
                || !same_digest(hash, &self.token_hash)
            {
                return false;
            }
            to.open_sent();
            to.put(to_id, &me);
            if state == State::Open
                && let Some(link) = self.carrier()
            {
                link.close_channel(self.id(), &me, wire::TAKEN_OVER);
                (self.transport.log)(&format!(
                    "{} channel {} ({}) taken over by {}",
                    link.label(),
                    self.id(),
                    self.player(),
                    to.label()
                ));
            }
            self.set(State::Reattaching);
            *self.link.locked() = Some(to.clone());
            self.id.store(to_id, Ordering::SeqCst);
            self.decoder.discard_partial();
            if self.hosted {
                let mut seat = self.seat.locked();
                seat.reader.reset();
                seat.records.clear();
                self.interests.store(interests, Ordering::SeqCst);
            }
        }
        let to = to.clone();
        let c = me.clone();
        self.world.hooks.reattach(me, Box::new(move |ok| c.reattached(&to, to_id, ok)));
        true
    }

    /// The world's answer to a reattach, which always comes, and alone lets the open in flight go. Game thread.
    fn reattached(&self, to: &Arc<dyn Carrier>, to_id: i32, ok: bool) {
        let _held = self.monitor.enter();
        to.open_answered();
        if self.state() != State::Reattaching
            || !self.carrier().is_some_and(|l| same(&l, to.as_ref()))
            || self.id() != to_id
        {
            return;
        }
        if ok {
            self.set(State::Open);
            to.opened(Some(&self.world), to_id, wire::OK, self.success_code.load(Ordering::SeqCst), 0);
            self.send_rules(to.as_ref(), to_id);
            (self.transport.log)(&format!("{} channel {} reattached {}", to.label(), to_id, self.player()));
        } else {
            // The player is leaving or gone: the open is refused as already logged in, which the client retries, and
            // the channel ends as a lost connection.
            to.forget(to_id, &self.me());
            to.opened(Some(&self.world), to_id, wire::REFUSED, BotTransport::code(self.version, 4), 0);
            self.end();
        }
    }

    /// The link the channel is on was lost, or with `leaving` the client closed the channel: a closed channel is a
    /// closed socket, its player asked to leave (RSCConnectionHandler.java:137-151); a lost link's joined player is
    /// told nothing, as a world whose client's connection was cut silently hears nothing, and leaves by the world's
    /// rules, the activity time-out (GameStateUpdater.java:116-118) or a logout, whose close ends the channel. Link
    /// reader.
    pub fn detach(&self, from: &dyn Carrier, leaving: bool) {
        let _held = self.monitor.enter();
        if !self.carrier().is_some_and(|l| same(&l, from)) {
            return;
        }
        *self.link.locked() = None;
        match self.state() {
            State::Login => {
                from.open_answered();
                self.unwait();
                self.end();
            }
            State::Held => {
                self.unwait();
                self.end();
            }
            State::Open => {
                if self.is_joined() && !self.closing.load(Ordering::SeqCst) && !leaving {
                    self.set(State::Detached);
                } else {
                    self.end();
                }
            }
            State::Reattaching => self.end(),
            State::Detached | State::Ended => {}
        }
    }

    /// A session the map started, held since its last control ended, taken up again by `to` as a control attaches:
    /// open on it once more, with nothing sent, as what the world writes to it is dropped. False for one not held so.
    /// A deliberate deviation (design §2, D-map-control).
    pub fn resume(&self, to: &Arc<dyn Carrier>) -> bool {
        let _held = self.monitor.enter();
        if self.state() != State::Detached
            || !self.is_joined()
            || self.closing.load(Ordering::SeqCst)
            || self.carrier().is_some()
        {
            return false;
        }
        *self.link.locked() = Some(to.clone());
        self.set(State::Open);
        true
    }

    /// Ended: the world told its read side ended, once, and the transport's counts let go.
    fn end(&self) {
        self.set(State::Ended);
        let me = self.me();
        self.transport.ended(&me);
        if !self.told.swap(true, Ordering::SeqCst) {
            (self.world.sink)(NetEvent::Closed(me));
            self.closed.store(true, Ordering::SeqCst);
        }
    }

    fn write_bytes(&self, mut b: &[u8]) {
        let _held = self.monitor.enter();
        if b.is_empty() {
            return;
        }
        self.written.fetch_add(b.len() as u64, Ordering::SeqCst);
        if self.state() == State::Login {
            self.answered(i32::from(b[0]));
            b = &b[1..];
        }
        if self.state() == State::Open && !b.is_empty() {
            if self.hosted {
                self.seat.locked().records.extend_from_slice(b);
            } else {
                self.carried().data(&self.me(), self.id(), b);
            }
        }
    }

    /// The login's answer byte, its family's code: from 205 a code with 0x40 joins (LoginPacketHandler.java:198-205,
    /// :545-548), up to 204 a 0 or 1 does (LoginRequest.java:293-296, translateNewToOld's success and reconnect); any
    /// other is a refusal, after which the world closes the connection.
    fn answered(&self, code: i32) {
        let l = self.carried();
        let id = self.id();
        l.open_answered();
        if self.hosted && code == WORLD_IS_FULL && !self.map {
            // Held, not refused: its OPEN waits in its world's queue for a slot, its id the link's, and is answered
            // once it is let in. A deliberate deviation (design §2, D-hosted-family).
            self.transport.refund(&self.host);
            self.set(State::Held);
            let user = self.asked.locked().as_ref().map_or(0, |a| a.user);
            self.world.hold(&self.me(), user);
            l.held(&self.world, id);
            return;
        }
        self.unwait();
        if if self.version > 204 { code & 0x40 != 0 } else { code == 0 || code == 1 } {
            self.success_code.store(code, Ordering::SeqCst);
            self.set(State::Open);
            l.opened(Some(&self.world), id, wire::OK, code, 0);
            self.send_rules(l.as_ref(), id);
            return;
        }
        // 3, 5 and 7 are each family's own for a wrong password, a client to update and too many logins, but below
        // 93, where 7 is 100 (RegisterLoginResponse.java:81-119).
        let status = match code {
            3 => wire::NOT_YOURS,
            7 => wire::THROTTLED,
            5 => wire::NOT_TAKEN,
            _ => wire::REFUSED,
        };
        l.forget(id, &self.me());
        l.opened(Some(&self.world), id, status, code, if status == wire::THROTTLED { 1000 } else { 0 });
        if status != wire::THROTTLED && !self.map {
            self.transport.refund(&self.host);
        }
        if status == wire::NOT_YOURS {
            l.not_yours();
        }
        self.set(State::Detached);
        *self.link.locked() = None;
    }
}

impl Connection for BotChannel {
    fn ordinal(&self) -> u32 {
        self.ordinal
    }

    fn describe(&self) -> String {
        self.to_string()
    }

    fn client_port(&self) -> u16 {
        0
    }

    fn host_address(&self) -> String {
        self.host.clone()
    }

    /// When its OPEN made it: it has no socket of its own, and is sent no session id.
    fn accepted(&self) -> Instant {
        self.created
    }

    fn bytes_handled(&self) -> u64 {
        self.handled.load(Ordering::SeqCst)
    }

    fn closed(&self) -> bool {
        self.closed.load(Ordering::SeqCst)
    }

    fn write(&self, bytes: Vec<u8>) {
        self.write_bytes(&bytes);
    }

    fn write_lent(&self, buf: Vec<u8>, length: usize, sent: Box<dyn FnOnce(Vec<u8>) + Send>) {
        self.write_bytes(&buf[..length]);
        sent(buf);
    }

    fn bytes_written(&self) -> u64 {
        self.written.load(Ordering::SeqCst)
    }

    fn closing(&self) -> bool {
        self.closing.load(Ordering::SeqCst)
    }

    fn close(&self) {
        let _held = self.monitor.enter();
        let me = self.me();
        if self.state() == State::Held {
            // The world closes the connection its full answer went to: the world told, the OPEN held on.
            self.transport.ended(&me);
            if !self.told.swap(true, Ordering::SeqCst) {
                (self.world.sink)(NetEvent::Closed(me));
                self.closed.store(true, Ordering::SeqCst);
            }
            return;
        }
        self.closing.store(true, Ordering::SeqCst);
        let id = self.id();
        match self.state() {
            State::Login => {
                // Closed with its login unanswered, as the world closes a connection whose login it will not read:
                // the client retries.
                self.unwait();
                let link = self.carried();
                link.open_answered();
                link.forget(id, &me);
                link.opened(Some(&self.world), id, wire::THROTTLED, BotTransport::code(self.version, 7), 1000);
            }
            State::Open => {
                let link = self.carried();
                if self.hosted {
                    // What the world wrote last, its logout's, then why it closed, as a seat's TICK carries them.
                    let mut seat = self.seat.locked();
                    if !seat.records.is_empty() {
                        self.send_seat(&mut seat, self.world.tick(), None);
                    }
                    let code = match seat.closing_for {
                        0 => seat.closes_with.as_ref().map_or(0, |c| c.load(Ordering::SeqCst)),
                        code => code,
                    };
                    link.data(&me, id, &hosted_family::control(fastrsc_engine_link::CLOSED, code as u8));
                }
                link.close_channel(id, &me, wire::BY_SERVER);
            }
            State::Reattaching => {
                let link = self.carried();
                link.forget(id, &me);
                link.opened(Some(&self.world), id, wire::REFUSED, BotTransport::code(self.version, 4), 0);
            }
            State::Detached | State::Ended | State::Held => {}
        }
        if self.state() != State::Ended {
            *self.link.locked() = None;
            self.end();
        }
    }

    fn close_after_writes(&self) {
        Connection::close(self);
    }

    fn joined(&self, joined: bool) {
        self.joined.store(joined, Ordering::SeqCst);
    }

    fn named(&self, player: &str) {
        *self.player.locked() = Some(player.to_string());
    }

    fn authentic(&self, _isaac: Isaac, _check: Option<OpcodeCheck>) {
        panic!("a bot channel carries no ISAAC: its family's frames go in the clear");
    }

    fn plain(&self, framing: Framing) {
        self.decoder.plain(framing);
    }

    fn client(&self) -> Client {
        self.decoder.client()
    }

    fn bot_channel(&self) -> bool {
        true
    }

    /// A deliberate deviation (design §2, D-hosted-family).
    fn hosted(&self) -> bool {
        self.hosted
    }

    fn interests(&self) -> i32 {
        if self.hosted { self.interests.load(Ordering::SeqCst) } else { 0xFF }
    }

    fn closing_for(&self, code: i32) {
        self.seat.locked().closing_for = code;
    }

    fn closes_with(&self, code: Arc<AtomicI32>) {
        self.seat.locked().closes_with = Some(code);
    }

    fn browser_channel(&self) -> bool {
        self.browser
    }

    /// A deliberate deviation (design §2, D-map-control).
    fn map_channel(&self) -> bool {
        self.map
    }

    /// A browser channel's is its link's WebSocket upgrade's, the browser's own, as its game WebSocket's would be; a
    /// bot channel's names the link's client. A deliberate deviation (design §2, D-browser-link).
    fn handshake(&self) -> Option<Arc<Handshake>> {
        Some(Arc::new(match &self.upgrade {
            Some(up) => Handshake {
                tls: up.tls,
                user_agent: up.user_agent.clone(),
                origin: up.origin.clone(),
                forwarded_for: up.forwarded_for.clone(),
                ..Handshake::default()
            },
            None => Handshake {
                tls: self.tls,
                user_agent: Some(format!("fastrsc-bot {}", self.client)),
                ..Handshake::default()
            },
        }))
    }
}

impl std::fmt::Display for BotChannel {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{} {} ({})", if self.map { "map control" } else { "bot channel" }, self.ordinal, self.name)
    }
}

/// Whether two digests are the same, in time that does not tell where they differ.
fn same_digest(a: &[u8], b: &[u8]) -> bool {
    a.len() == b.len() && a.iter().zip(b).fold(0u8, |d, (x, y)| d | (x ^ y)) == 0
}
