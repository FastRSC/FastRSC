//! One channel of a bot transport link (docs/bot-transport.md §2, §12.2).

use crate::Locked;
use crate::bot_transport::{BotTransport, World};
use crate::family::{self, Family};
use crate::monitor::Monitor;
use fastrsc_botlink::wire;
use fastrsc_net::event::{Connection, NetEvent};
use fastrsc_net::frame::FrameDecoder;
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
}

const STATES: [State; 5] = [State::Login, State::Open, State::Detached, State::Reattaching, State::Ended];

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
    family: Option<Family>,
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
            family: Family::of(version),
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
        })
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
    pub fn received(&self, from: &dyn Carrier, channel: i32, b: &[u8]) -> bool {
        let _held = self.monitor.enter();
        if !self.carrier().is_some_and(|l| same(&l, from)) || self.id() != channel {
            // Taken over by a reattach or closed by the server since the reader looked it up: bytes crossing its
            // CLOSED.
            return true;
        }
        if self.state() != State::Open {
            return false;
        }
        self.feed(b);
        true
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
    pub fn try_reattach(&self, to: &Arc<dyn Carrier>, to_id: i32, hash: &[u8], family: Family) -> bool {
        let me = self.me();
        {
            let _held = self.monitor.enter();
            let state = self.state();
            if !self.is_joined()
                || self.closing.load(Ordering::SeqCst)
                || !(state == State::Open || state == State::Detached)
                || Some(family) != self.family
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
            self.carried().data(&self.me(), self.id(), b);
        }
    }

    /// The login's answer byte, its family's code: from 205 a code with 0x40 joins (LoginPacketHandler.java:198-205,
    /// :545-548), up to 204 a 0 or 1 does (LoginRequest.java:293-296, translateNewToOld's success and reconnect); any
    /// other is a refusal, after which the world closes the connection.
    fn answered(&self, code: i32) {
        let l = self.carried();
        let id = self.id();
        l.open_answered();
        if if self.version > 204 { code & 0x40 != 0 } else { code == 0 || code == 1 } {
            self.success_code.store(code, Ordering::SeqCst);
            self.set(State::Open);
            l.opened(Some(&self.world), id, wire::OK, code, 0);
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
        self.closing.store(true, Ordering::SeqCst);
        let me = self.me();
        let id = self.id();
        match self.state() {
            State::Login => {
                // Closed with its login unanswered, as the world closes a connection whose login it will not read:
                // the client retries.
                let link = self.carried();
                link.open_answered();
                link.forget(id, &me);
                link.opened(Some(&self.world), id, wire::THROTTLED, BotTransport::code(self.version, 7), 1000);
            }
            State::Open => self.carried().close_channel(id, &me, wire::BY_SERVER),
            State::Reattaching => {
                let link = self.carried();
                link.forget(id, &me);
                link.opened(Some(&self.world), id, wire::REFUSED, BotTransport::code(self.version, 4), 0);
            }
            State::Detached | State::Ended => {}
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
