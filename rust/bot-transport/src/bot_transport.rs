//! A JVM's bot transport for one realm (docs/bot-transport.md, docs/launcher-tunnel.md §6).

use crate::bot_channel::{Asked, BotChannel, Carrier};
use crate::bot_link::BotLink;
use crate::bot_settings::BotSettings;
use crate::family::Family;
use crate::map::{MapLinks, NotBuilt};
use crate::memory_link::MemoryLink;
use crate::pipes::{ConnPipe, Feed};
use crate::session::{Kind, Opens};
use crate::timers::Timers;
use crate::web_sockets::{Listener, Opening, WebSockets};
use crate::{Locked, wire};
use fastrsc_botlink::wire::{In, ProtocolError};
use fastrsc_engine_link::waits::{Slots, Waiter};
use fastrsc_engine_link::{Hold, hosted_family};
use fastrsc_java::ConcurrentHashMap;
use fastrsc_net::Log;
use fastrsc_net::client_addresses;
use fastrsc_net::conn::{self, Conn};
use fastrsc_net::event::{Connection, Sink};
use fastrsc_net::frame::Frame;
use fastrsc_net::shard::{self, Shard};
use fastrsc_net::socket::{BotLinks, PendingLink, Prefixed, Stream};
use fastrsc_net::trusted::{self, TrustedPeers};
use fastrsc_net::ws::{self, Permits, Route};
use fastrsc_prelogin::codes;
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::io;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr};
use std::sync::atomic::{AtomicBool, AtomicI32, AtomicI64, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, OnceLock, Weak, mpsc};
use std::time::{Duration, Instant};
use tokio::io::AsyncReadExt;

/// A clock that only goes forward, in nanoseconds, never 0.
pub(crate) fn nanos() -> i64 {
    static EPOCH: OnceLock<Instant> = OnceLock::new();
    EPOCH.get_or_init(Instant::now).elapsed().as_nanos() as i64 + 1_000_000_000
}

const SECOND: i64 = 1_000_000_000;

/// What a map token key's lookup tells: the key's secret, none for none, or why the store could not be asked.
pub type KeyThen = Box<dyn FnOnce(Result<Option<Vec<u8>>, String>) + Send>;

/// What the transport asks of a world.
pub trait Hooks: Send + Sync {
    fn world(&self) -> i32;

    /// The custom configs frame, as the config request is answered: WELCOME's `configs`.
    fn config_frame(&self) -> Vec<u8>;

    /// Between ticks on the game thread: the player of `c`, held or stalled, sent the full login state with its
    /// views emptied; `done` with whether it was, false for a player leaving or gone.
    fn reattach(&self, c: Arc<dyn Connection>, done: Box<dyn FnOnce(bool) + Send>);

    /// What the login token whose SHA-256 is `hash` opens now, and for whom, told to `then` on any thread, at once or
    /// later; an error when the store could not be asked.
    fn token_kind(&self, hash: &[u8], then: Box<dyn FnOnce(Result<Opens, String>) + Send>);

    /// Between ticks on the game thread: the player of `c` sent an ordinary logout request, then `c` closed once the
    /// logout phase has passed, as its client going away would close it; `c` closed at once without one.
    fn log_out(&self, c: Arc<dyn Connection>);

    /// A line of the world's log.
    fn log(&self, line: &str);

    /// The custom client's version a hosted-family channel's player logs in at. D-hosted-family.
    fn hosted_client_version(&self) -> i32 {
        self.client_version()
    }

    /// The world's `idle_timer`, in ms: a hosted-family channel's RULES (D-hosted-family).
    fn idle_ms(&self) -> i32;

    /// The world's `client_version`: the custom client's version a map control logs in at
    /// (docs/2026-11-24-world-map.md §7.8). A deliberate deviation (design §2, D-map-control).
    fn client_version(&self) -> i32;

    /// The limitations a map control's login carries, as the custom client at [`Hooks::client_version`] sends them
    /// after its login (mudclient.java:15581-15605): those of a client built on the world's own definitions.
    fn map_limits(&self) -> Vec<u8>;

    /// `r` on the world's game thread, after what its inbox holds: how a map control reaches the world.
    fn on_game_thread(&self, r: Box<dyn FnOnce() + Send>);

    /// The connection of the session of the character of `hash` in the world, a player logged in and not leaving;
    /// none for none. Game thread.
    fn online(&self, hash: i64) -> Option<Arc<dyn Connection>>;

    /// `f`, a map control's command, into `c`'s inbound path as a read of its own would go. Game thread.
    fn queue(&self, c: Arc<dyn Connection>, f: Frame);

    /// The secret of map token key `id` (docs/2026-11-24-world-map.md §7.2), none for none; an error when the store
    /// could not be asked.
    fn map_key(&self, _id: i64, then: KeyThen) {
        then(Ok(None));
    }

    /// The world's certificate for the TCP port, none while it has none: plaintext from loopback alone.
    fn tls(&self) -> Option<Arc<rustls::ServerConfig>>;

    /// Whether a peer is a trusted proxy (D-trusted-proxies), whose links count as over TLS: it terminated it.
    fn trusted_peer(&self, peer: IpAddr) -> bool;
}

/// The bot transports of a JVM's worlds, one a realm, which the first world of each makes.
#[derive(Default)]
pub struct Shared {
    by_realm: Mutex<HashMap<String, Arc<BotTransport>>>,
}

impl Shared {
    /// The realm's transport, made by `make` for the first world asking.
    pub fn get(&self, realm: &str, make: impl FnOnce() -> Arc<BotTransport>) -> Arc<BotTransport> {
        self.by_realm.locked().entry(realm.to_string()).or_insert_with(make).clone()
    }

    pub fn close(&self) {
        for (_, t) in self.by_realm.locked().drain() {
            t.close();
        }
    }
}

/// What a world's flush point asks of its game for each hosted-family channel, by the channel's ordinal, on the game
/// thread (`BotTransport.Hooks.self`, `interests`). D-hosted-family.
pub trait Seats {
    /// The channel's player as its SEAT names it, `index, x, y, flags` (WALKING); false while it is not in the world.
    fn self_of(&mut self, ordinal: u32, out: &mut [i32; 4]) -> bool;

    /// The channel's records those of `interests` from now on.
    fn interests(&mut self, ordinal: u32, interests: i32);

    /// The slots of the world a login may take now. A world with no limit has every one free.
    fn free_slots(&mut self) -> i64 {
        i64::MAX
    }
}

/// A world with no game behind it: no channel's player is in it.
struct NoSeats;

impl Seats for NoSeats {
    fn self_of(&mut self, _: u32, _: &mut [i32; 4]) -> bool {
        false
    }

    fn interests(&mut self, _: u32, _: i32) {}
}

/// One world of the JVM, as the transport serves it: its channels, its clock, and its slot in each link's batches.
pub struct World {
    me: Weak<World>,
    transport: Arc<BotTransport>,
    pub hooks: Arc<dyn Hooks>,
    pub sink: Sink,
    pub(crate) ordinals: Box<dyn Fn() -> u32 + Send + Sync>,
    pub number: i32,
    /// Its batch's place in each link, taken from the transport's while attached.
    pub slot: usize,
    /// The channels by account, each the newest opened for it, ended or not.
    pub(crate) by_name: Mutex<ConcurrentHashMap<String, Arc<BotChannel>>>,
    /// Its hosted-family channels, each sent its SEAT at the flush point (D-hosted-family).
    pub(crate) hosted: Mutex<Vec<Arc<BotChannel>>>,
    /// The world's tick, as it last told it.
    tick: AtomicI32,
    in_tick: AtomicBool,
    /// The links with frames of the world waiting for its flush point, written while it ticks; its tick's flag read
    /// and its flush point's taken under its lock.
    pub(crate) waiting: Mutex<Vec<Weak<BotLink>>>,
    /// `public_clients_only`: which links may take a held channel up.
    public_only: AtomicBool,
    /// The waits its held OPENs wait in: its own, or its realm's hub's, shared with our engine's bots waiting there
    /// ([`World::share_slots`]).
    slots: Mutex<Arc<Slots>>,
    /// Its hosted-family channels whose OPEN found it full, each waiting for a slot, by the number it waits as.
    held: Mutex<HashMap<u64, Arc<BotChannel>>>,
}

impl World {
    pub fn transport(&self) -> Arc<BotTransport> {
        self.transport.clone()
    }

    fn me(&self) -> Arc<World> {
        self.me.upgrade().expect("a world in use is held")
    }

    /// Under `public_clients_only` a link takes up only a channel whose login's address stood as its own does: one
    /// not public no channel of a public login, which its login would not be let into, and a public one no
    /// operator-local channel, whose player's address is recorded nowhere. Its open is refused, answered as the world
    /// answers a refused login, SERVER_REJECT: a deliberate deviation (design §2, D-public-clients).
    pub fn public_clients_only(&self, on: bool) {
        self.public_only.store(on, Ordering::SeqCst);
    }

    /// The world's tick has started: what it writes now waits for its flush point.
    pub fn tick_started(&self) {
        self.in_tick.store(true, Ordering::SeqCst);
    }

    /// The world's tick is `tick` from now on.
    pub fn at_tick(&self, tick: i32) {
        self.tick.store(tick, Ordering::SeqCst);
    }

    pub fn tick(&self) -> i32 {
        self.tick.load(Ordering::SeqCst)
    }

    /// [`World::flush_point_with`] for a world with no game behind it.
    pub fn flush_point(&self) {
        self.flush_point_with(&mut NoSeats);
    }

    /// After the world's update phase: each hosted-family channel sent its SEAT, of what `seats` says of its player;
    /// then every link sends what the world wrote as one batch, one write each. The JVM's worlds tick on threads of
    /// their own (design §5), so a batch holds one world's frames.
    pub fn flush_point_with(&self, seats: &mut dyn Seats) {
        let hosted = self.hosted.locked().clone();
        for c in hosted {
            c.tick_end(self.tick(), seats);
        }
        self.reopen_woken(seats.free_slots());
        let waiting = {
            let mut waiting = self.waiting.locked();
            self.in_tick.store(false, Ordering::SeqCst);
            std::mem::take(&mut *waiting)
        };
        let me = self.me();
        for l in waiting.iter().filter_map(Weak::upgrade) {
            l.flush_point(&me);
        }
    }

    pub(crate) fn in_tick(&self) -> bool {
        self.in_tick.load(Ordering::SeqCst)
    }

    /// Its held OPENs wait in `slots` from now on, in one order with whatever else waits there: the realm hub's, whose
    /// bots of our engine take this world's slots alike. Before any OPEN is held.
    pub fn share_slots(&self, slots: Arc<Slots>) {
        *self.slots.locked() = slots;
    }

    pub fn slots(&self) -> Arc<Slots> {
        self.slots.locked().clone()
    }

    /// The hosted-family channels held for a slot, for a test.
    pub fn held(&self) -> usize {
        self.held.locked().len()
    }

    /// `c`, a hosted-family channel whose OPEN found the world full, waits for a slot as its user's, its OPEN
    /// unanswered: one woken and held again keeps its place. Game thread.
    /// A deliberate deviation (design §2, D-hosted-family).
    pub(crate) fn hold(&self, c: &Arc<BotChannel>, user: i64) {
        let n = match c.waiter.load(Ordering::SeqCst) {
            0 => {
                let n = self.transport.next_held.fetch_add(1, Ordering::SeqCst) + 1;
                c.waiter.store(n, Ordering::SeqCst);
                n
            }
            n => n,
        };
        self.held.locked().insert(n, c.clone());
        self.slots().lock().wait(Waiter::Open(n), self.number, &format!("u{user}"), Hold::Full, self.tick());
    }

    /// Waiter `n` waits no more: let in, refused, or gone with its link.
    pub(crate) fn unhold(&self, n: u64) {
        if n == 0 {
            return;
        }
        self.held.locked().remove(&n);
        self.slots().lock().done(Waiter::Open(n));
    }

    /// The held OPENs woken at this tick's end, `free` the slots a login may take: each opened again, logged in as
    /// a new connection.
    fn reopen_woken(&self, free: i64) {
        let woken = self.slots().woken(self.number, self.tick(), free, Waiter::is_open);
        for w in woken {
            let Waiter::Open(n) = w else { continue };
            let c = self.held.locked().remove(&n);
            match c {
                Some(c) => self.transport.reopen(&self.me(), &c),
                None => self.unhold(n),
            }
        }
    }

    /// The channel `name` is looked up by, for a test.
    pub fn channel(&self, name: &str) -> Option<Arc<BotChannel>> {
        self.by_name.locked().get(&name.to_string()).cloned()
    }

    /// The world stops: its channels closed by the server, and opens of it answered NO_WORLD from now on.
    pub fn close(&self) {
        let me = self.me();
        {
            let mut worlds = self.transport.worlds.locked();
            if worlds.get(&self.number).is_some_and(|w| Arc::ptr_eq(w, &me)) {
                worlds.remove(&self.number);
            }
        }
        let channels: Vec<Arc<BotChannel>> = self.by_name.locked().values().cloned().collect();
        for c in channels {
            Connection::close(c.as_ref());
        }
        // Its held OPENs answered as an OPEN of a world not up: the client opens them again once it is.
        let held: Vec<Arc<BotChannel>> = self.held.locked().drain().map(|(_, c)| c).collect();
        for c in held {
            c.let_go(wire::NO_WORLD, 24);
        }
        self.slots().world_gone(self.number);
        for l in self.transport.link_list() {
            l.forget_world(&me);
        }
        self.transport.counts.locked().slots.remove(&self.slot);
    }
}

/// What opens channels (§4): a launcher link, or a host's link in memory ([`MemoryLink`]), each signed in by a
/// session.
pub trait Opener: Carrier {
    /// An OPEN of `channel`: what comes for the id from now on is the new channel's.
    fn reopened(&self, channel: i32);

    /// Whether `channel` is open.
    fn has(&self, channel: i32) -> bool;

    /// Its channels open now.
    fn channels(&self) -> usize;

    /// Its opens handed to a world, their answer not yet come.
    fn opens_in_flight(&self) -> i32;

    /// Whether its session opens nothing now.
    fn signing_out(&self) -> bool;

    /// The session token it was signed in with, and its digest.
    fn session_token(&self) -> Option<String>;

    fn session_hash(&self) -> Option<Vec<u8>>;

    /// The user whose session signed it in; 0 for none.
    fn user(&self) -> i64;

    /// Itself as its channels' carrier.
    fn carrier(&self) -> Arc<dyn Carrier>;
}

/// Links not yet past HELLO, whose kind is not known.
pub(crate) const PENDING: usize = 0;
/// Links past HELLO signed in by a sign-in's session.
const BOT_LINKS: usize = 1;
/// Links past HELLO signed in by a browser token.
const BROWSER_LINKS: usize = 2;
/// Bot links' channels open or held.
const BOT_CHANNELS: usize = 3;

#[derive(Default)]
struct Counts {
    /// The batch slots the worlds attached hold.
    slots: BTreeSet<usize>,
    /// By host, each count at its index above.
    per_host: HashMap<String, [i32; 4]>,
}

impl Counts {
    fn forget_if_none(&mut self, host: &str) {
        if self.per_host.get(host).is_some_and(|c| c.iter().all(|n| *n <= 0)) {
            self.per_host.remove(host);
        }
    }
}

/// The TCP port, while it listens.
struct Listening {
    port: u16,
    accepting: tokio::task::AbortHandle,
}

/// One of the transport's WebSocket endpoints: its path on a port of the process's.
struct Endpoint {
    listener: Arc<Listener>,
    name: String,
}

/// Links over the JVM's WebSocket endpoint (`fastrsc_websocket_port`, the subprotocol `fastrsc-bot.1` on
/// `/ws/<fastrsc_websocket_name>`), and over `bot_transport_port`'s TCP, each carrying many characters as channels,
/// every channel a [`Connection`] of its own to the world its OPEN names ([`BotChannel`]). The JVM's worlds of the
/// realm [`BotTransport::attach`] to it; it holds no game state: each world sees accepted connections, their frames
/// and their ends, as from its sockets. A deliberate deviation (design §2, D-bot-transport).
///
/// A link is signed in once, by HELLO's session token, and is that token's user's: a channel opens with an account's
/// name alone, and the world's login takes the session token in the password's place, so only the user's characters
/// open. A browser link, signed in by the website's browser token of one character, is the browser client's: a
/// player's link, held to a cap of its own per host, taken uncompressed, its player counted as a socket's, a
/// deliberate deviation (design §2, D-browser-link).
pub struct BotTransport {
    me: Weak<BotTransport>,
    pub settings: BotSettings,
    pub realm: String,
    /// The log of a world attached, the first by number, which outlives none of them.
    pub(crate) log: Log,
    pub(crate) timers: Timers,
    /// The links of every WebSocket port of the transport that may hold a `permessage-deflate` compressor, one permit
    /// each (§12.9). A deliberate deviation (design §2, D-browser-link).
    pub deflates: Arc<Permits>,

    links: Mutex<BTreeMap<u32, Arc<BotLink>>>,
    /// The worlds attached, by number.
    worlds: Mutex<BTreeMap<i32, Arc<World>>>,
    counts: Mutex<Counts>,
    opens: Mutex<HashMap<String, Arc<Bucket>>>,
    handshakes: Mutex<HashMap<String, Arc<Bucket>>>,
    jvm_handshakes: Bucket,
    closing: AtomicBool,
    server: Mutex<Option<Listening>>,
    /// Its WebSocket endpoints, as [`BotTransport::listen_web_socket`] opened them.
    endpoints: Mutex<Vec<Endpoint>>,
    /// The process's WebSocket ports its endpoints are opened on: its own unless [`BotTransport::web_sockets`] set
    /// the process's.
    web_sockets: Mutex<Arc<WebSockets>>,
    /// Whether it holds the shards its links' connections run on.
    holds_shards: AtomicBool,
    /// The transport's map links and their hub (docs/2026-11-24-world-map.md §7).
    maps: Mutex<Arc<dyn MapLinks>>,
    swept: AtomicI64,
    /// Bytes every link has read and written, as sent, since the world started.
    pub(crate) read_bytes: AtomicU64,
    pub(crate) written_bytes: AtomicU64,
    /// The last number a held OPEN waits as.
    pub(crate) next_held: AtomicU64,
}

/// How often a link's session token is checked again while it is up.
pub const SESSION_CHECK_SECONDS: i64 = 60;

/// How long a signed-out link waits for its worlds to close its channels before it ends regardless, a world stuck.
pub const SIGN_OUT_BACKSTOP_MS: i64 = 5_000;

/// Why a link's session could not be told.
pub(crate) enum Unchecked {
    Protocol(ProtocolError),
    Failed(String),
}

/// A token bucket: `burst` at most, refilled at `refill` a second.
pub struct Bucket {
    burst: f64,
    refill: f64,
    state: Mutex<(f64, i64)>,
}

impl Bucket {
    pub fn new(burst: f64, refill: f64) -> Bucket {
        Bucket::at(burst, refill, nanos())
    }

    /// Made at `now`, a clock's nanoseconds.
    pub fn at(burst: f64, refill: f64, now: i64) -> Bucket {
        Bucket { burst, refill, state: Mutex::new((burst, now)) }
    }

    fn fill(&self, state: &mut (f64, i64), now: i64) {
        state.0 = self.burst.min(state.0 + (now - state.1) as f64 / 1e9 * self.refill);
        state.1 = now;
    }

    /// Takes one: 0, or how many ms until one is there.
    pub fn take(&self) -> i64 {
        self.take_at(nanos())
    }

    pub fn take_at(&self, now: i64) -> i64 {
        let mut state = self.state.locked();
        self.fill(&mut state, now);
        if state.0 >= 1.0 {
            state.0 -= 1.0;
            return 0;
        }
        ((1.0 - state.0) / self.refill * 1000.0).ceil() as i64
    }

    /// Full again: a new bucket is the same, so nothing is lost by forgetting it.
    pub fn idle(&self) -> bool {
        self.idle_at(nanos())
    }

    pub fn idle_at(&self, now: i64) -> bool {
        let mut state = self.state.locked();
        self.fill(&mut state, now);
        state.0 >= self.burst
    }

    pub fn give(&self) {
        self.give_at(nanos());
    }

    pub fn give_at(&self, now: i64) {
        let mut state = self.state.locked();
        self.fill(&mut state, now);
        state.0 = self.burst.min(state.0 + 1.0);
    }
}

/// One open link: its channels and opens not yet answered, the most it has had waiting to be written, its bytes read
/// and written, how long the write under way has taken (0 for none), and how long since a write ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LinkStats {
    pub id: u32,
    pub channels: usize,
    pub opens_in_flight: i32,
    pub queue_peak: u64,
    pub bytes_in: u64,
    pub bytes_out: u64,
    pub writing_nanos: i64,
    pub since_write_nanos: i64,
}

/// The open links together, for the metrics, which label no series by link: links come and go by the hundred, each
/// with an id of its own. Channels and opens in flight summed and the most channels on one link; the rest the most of
/// any link; bytes every link's since the world started.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LinkTotals {
    pub links: usize,
    pub channels: usize,
    pub channels_max: usize,
    pub opens_in_flight: i32,
    pub queue_peak_max: u64,
    pub writing_nanos_max: i64,
    pub since_write_nanos_max: i64,
    pub read_bytes: u64,
    pub written_bytes: u64,
}

/// The endpoint's links, handed over as they upgrade.
struct Taker(Weak<BotTransport>);

impl BotLinks for Taker {
    fn take(&self, link: PendingLink, host: String) {
        if let Some(t) = self.0.upgrade() {
            t.take_web_socket(link, host);
        }
    }
}

impl BotTransport {
    /// Whether a link from `link_host` may take up a held channel whose login came from `channel_host`.
    pub fn may_take_up(public_only: bool, link_host: &str, channel_host: &str) -> bool {
        !public_only || client_addresses::is_public(link_host) == client_addresses::is_public(channel_host)
    }

    /// `settings`: the switches of the first world of the realm to boot on the JVM. `realm`: the realm whose worlds
    /// attach, which WELCOME names.
    pub fn new(settings: BotSettings, realm: &str) -> Arc<BotTransport> {
        let timers = Timers::start();
        let t = Arc::new_cyclic(|me: &Weak<BotTransport>| {
            let logs = me.clone();
            let log: Log = Arc::new(move |line: &str| {
                if let Some(w) = logs.upgrade().and_then(|t| t.first()) {
                    w.hooks.log(line);
                }
            });
            BotTransport {
                me: me.clone(),
                realm: realm.to_string(),
                timers: timers.clone(),
                deflates: Arc::new(Permits::new(settings.max_deflate_links as usize)),
                links: Mutex::new(BTreeMap::new()),
                worlds: Mutex::new(BTreeMap::new()),
                counts: Mutex::new(Counts::default()),
                opens: Mutex::new(HashMap::new()),
                handshakes: Mutex::new(HashMap::new()),
                jvm_handshakes: Bucket::new(
                    f64::from(settings.handshakes_per_second),
                    f64::from(settings.handshakes_per_second),
                ),
                closing: AtomicBool::new(false),
                server: Mutex::new(None),
                endpoints: Mutex::new(Vec::new()),
                web_sockets: Mutex::new(WebSockets::new()),
                holds_shards: AtomicBool::new(false),
                maps: Mutex::new(Arc::new(NotBuilt { log: log.clone() })),
                swept: AtomicI64::new(nanos()),
                read_bytes: AtomicU64::new(0),
                written_bytes: AtomicU64::new(0),
                next_held: AtomicU64::new(0),
                log,
                settings,
            }
        });
        let watched = Arc::downgrade(&t);
        timers.every(Duration::from_secs(1), move || match watched.upgrade() {
            Some(t) => {
                t.watch();
                true
            }
            None => false,
        });
        t
    }

    fn me(&self) -> Arc<BotTransport> {
        self.me.upgrade().expect("a transport in use is held")
    }

    /// The transport's log: its first world's.
    pub fn log(&self) -> Log {
        self.log.clone()
    }

    /// `task` on the transport's timer thread once `after` has passed.
    pub fn schedule(&self, after: Duration, task: impl FnOnce() + Send + 'static) {
        self.timers.schedule(after, task);
    }

    /// `task` on the transport's timer thread every `every`, until it says to stop.
    pub fn every(&self, every: Duration, task: impl FnMut() -> bool + Send + 'static) {
        self.timers.every(every, task);
    }

    /// `n` bytes a map link read, counted with every link's.
    pub fn count_read(&self, n: u64) {
        self.read_bytes.fetch_add(n, Ordering::Relaxed);
    }

    pub fn maps(&self) -> Arc<dyn MapLinks> {
        self.maps.locked().clone()
    }

    /// The map links' hub in place of the stand-in that refuses each.
    pub fn set_maps(&self, maps: Arc<dyn MapLinks>) {
        *self.maps.locked() = maps;
    }

    /// A world of the realm served from now on: its channels' connections handed to `sink`, their ordinals from
    /// `ordinals`, the accept ordinals every port of the world shares.
    pub fn attach(
        &self,
        hooks: Arc<dyn Hooks>,
        sink: Sink,
        ordinals: Box<dyn Fn() -> u32 + Send + Sync>,
    ) -> Arc<World> {
        let slot = {
            let mut counts = self.counts.locked();
            let slot = (0..).find(|s| !counts.slots.contains(s)).expect("a free slot");
            counts.slots.insert(slot);
            slot
        };
        let number = hooks.world();
        let w = Arc::new_cyclic(|me| World {
            me: me.clone(),
            transport: self.me(),
            hooks,
            sink,
            ordinals,
            number,
            slot,
            by_name: Mutex::new(ConcurrentHashMap::new()),
            hosted: Mutex::new(Vec::new()),
            tick: AtomicI32::new(0),
            in_tick: AtomicBool::new(false),
            waiting: Mutex::new(Vec::new()),
            public_only: AtomicBool::new(false),
            slots: Mutex::new(Arc::default()),
            held: Mutex::new(HashMap::new()),
        });
        let mut worlds = self.worlds.locked();
        if worlds.contains_key(&number) {
            drop(worlds);
            self.counts.locked().slots.remove(&slot);
            panic!("world {number} is attached to the bot transport already");
        }
        worlds.insert(number, w.clone());
        w
    }

    /// The worlds attached, by number.
    pub fn worlds(&self) -> Vec<Arc<World>> {
        self.worlds.locked().values().cloned().collect()
    }

    /// World `number`, attached; none for none.
    pub fn world(&self, number: i32) -> Option<Arc<World>> {
        self.worlds.locked().get(&number).cloned()
    }

    /// The first world attached, by number, none for none: whose store, log, certificate and trusted proxies the
    /// transport uses for what is no one world's. A JVM's worlds of a realm share them.
    fn first(&self) -> Option<Arc<World>> {
        self.worlds.locked().values().next().cloned()
    }

    pub fn first_world(&self) -> Option<Arc<World>> {
        self.first()
    }

    fn link_list(&self) -> Vec<Arc<BotLink>> {
        self.links.locked().values().cloned().collect()
    }

    fn add(&self, l: &Arc<BotLink>) {
        self.links.locked().insert(l.id, l.clone());
    }

    fn closing(&self) -> bool {
        self.closing.load(Ordering::SeqCst)
    }

    /// The shards its links' connections run on, held from its first port until it has closed.
    fn hold_shards(&self) {
        if !self.holds_shards.swap(true, Ordering::SeqCst) {
            shard::hold();
        }
    }

    // ---- accepting ----

    /// `bot_transport_port`: links over TCP, TLS sniffed on the first five bytes, on `address` alone
    /// (`bind_address`), every interface for none. The port it took.
    pub fn listen(&self, address: Option<IpAddr>, port: u16) -> io::Result<u16> {
        let mut server = self.server.locked();
        if let Some(s) = server.as_ref() {
            return Ok(s.port);
        }
        let listener = match address {
            Some(a) => std::net::TcpListener::bind(SocketAddr::new(a, port))?,
            None => std::net::TcpListener::bind(SocketAddr::new(IpAddr::V6(Ipv6Addr::UNSPECIFIED), port))
                .or_else(|_| std::net::TcpListener::bind(SocketAddr::new(IpAddr::V4(Ipv4Addr::UNSPECIFIED), port)))?,
        };
        listener.set_nonblocking(true)?;
        let took = listener.local_addr()?.port();
        self.hold_shards();
        let t = self.me();
        let accepting = shard::next()?.spawn(async move {
            let Ok(listener) = tokio::net::TcpListener::from_std(listener) else { return };
            while !t.closing() {
                match listener.accept().await {
                    Ok((stream, peer)) => t.accepted(stream, peer),
                    Err(_) => tokio::time::sleep(Duration::from_millis(10)).await,
                }
            }
        });
        *server = Some(Listening { port: took, accepting: accepting.abort_handle() });
        Ok(took)
    }

    /// The TCP port; none while none listens.
    pub fn port(&self) -> Option<u16> {
        self.server.locked().as_ref().map(|s| s.port)
    }

    /// The process's WebSocket ports, which its endpoints open on or join, shared with whatever else serves paths
    /// there. Set before the first [`BotTransport::listen_web_socket`].
    pub fn web_sockets(&self, sockets: Arc<WebSockets>) {
        *self.web_sockets.locked() = sockets;
    }

    /// `fastrsc_websocket_port` and `fastrsc_websocket_name`: the transport's links served on the path `/ws/<name>`
    /// of the process's WebSocket port `port`, opened now on `address` alone (`bind_address`, every interface for
    /// none) unless the process has it open already, every world of the transport served there. The path takes the
    /// subprotocols `fastrsc-bot.1` and `fastrsc-map.1` alone, every other upgrade refused 403; TLS where a connection
    /// opens with a TLS record, by the first world's certificate, else plain. `peers` and `origins` are the opening
    /// world's `trusted_proxies` with `client_address_headers`, and `ws_origins`: a port's first opener's hold for
    /// every path on it. A transport serves any number of names; the same name again is the endpoint already open, on
    /// another port refused, as is a path another transport serves. The port it is served on.
    pub fn listen_web_socket(
        &self,
        address: Option<IpAddr>,
        port: u16,
        name: &str,
        peers: Arc<dyn TrustedPeers>,
        headers: &[String],
        origins: &[String],
    ) -> io::Result<u16> {
        let mut endpoints = self.endpoints.locked();
        if let Some(e) = endpoints.iter().find(|e| e.name == name) {
            let on = e.listener.port();
            return if port == 0 || port == on {
                Ok(on)
            } else {
                Err(io::Error::other(format!("{} is served on port {on} already", BotSettings::endpoint_path(name))))
            };
        }
        self.hold_shards();
        let certified = self.me.clone();
        let tls = Arc::new(move || certified.upgrade().and_then(|t| t.first()).and_then(|w| w.hooks.tls()));
        let sockets = self.web_sockets.locked().clone();
        let listener = sockets.listen(Opening {
            address,
            port,
            tls,
            peers,
            headers: headers.to_vec(),
            origins: origins.to_vec(),
            log: self.log.clone(),
        })?;
        let route = Route::bot_transport(Some(self.deflates.clone()), Arc::new(Taker(self.me.clone())));
        listener.route(&BotSettings::endpoint_path(name), route).map_err(io::Error::other)?;
        let on = listener.port();
        endpoints.push(Endpoint { listener, name: name.to_string() });
        Ok(on)
    }

    /// The port of the transport's first WebSocket endpoint; none while none is open.
    pub fn web_socket_port(&self) -> Option<u16> {
        self.endpoints.locked().first().map(|e| e.listener.port())
    }

    /// The name of the transport's first WebSocket endpoint (`fastrsc_websocket_name`); none while none is open.
    pub fn endpoint_name(&self) -> Option<String> {
        self.endpoints.locked().first().map(|e| e.name.clone())
    }

    /// The port the endpoint `name` is served on; none for a name the transport does not serve.
    pub fn endpoint_port(&self, name: &str) -> Option<u16> {
        self.endpoints.locked().iter().find(|e| e.name == name).map(|e| e.listener.port())
    }

    fn bucket(buckets: &Mutex<HashMap<String, Arc<Bucket>>>, host: &str, make: impl FnOnce() -> Bucket) -> Arc<Bucket> {
        buckets.locked().entry(host.to_string()).or_insert_with(|| Arc::new(make())).clone()
    }

    /// A TCP connect: rated and counted before any TLS work, then opened on a task of its own (§3.13).
    fn accepted(&self, stream: tokio::net::TcpStream, peer: SocketAddr) {
        let address = trusted::of_peer(peer.ip());
        let host = trusted::host(address);
        let exempt = self.settings.exempt(&host);
        if !exempt
            && (BotTransport::bucket(&self.handshakes, &host, || {
                Bucket::new(f64::from(self.settings.handshake_burst), 1.0)
            })
            .take()
                > 0
                || self.jvm_handshakes.take() > 0)
        {
            return;
        }
        if !self.reserve(&host, false) {
            return;
        }
        let Ok(shard) = shard::next() else {
            self.release(&host, PENDING);
            return;
        };
        let t = self.me();
        let on = shard.clone();
        shard.spawn(async move { t.open_tcp(stream, peer, address, host, on).await });
    }

    /// The first five bytes of a TCP connect, and its TLS handshake where they open one, within 10 s; then its link.
    async fn open_tcp(
        self: Arc<Self>,
        mut stream: tokio::net::TcpStream,
        peer: SocketAddr,
        address: IpAddr,
        host: String,
        shard: Arc<Shard>,
    ) {
        let _ = stream.set_nodelay(true);
        let opened = tokio::time::timeout(Duration::from_secs(10), async {
            let mut first = Vec::with_capacity(5);
            while first.len() < 5 {
                let mut b = [0u8; 5];
                let n = stream.read(&mut b[..5 - first.len()]).await?;
                if n == 0 {
                    break;
                }
                first.extend_from_slice(&b[..n]);
            }
            if first.len() == 5 && ws::is_tls(&first) {
                let config =
                    self.first().and_then(|w| w.hooks.tls()).ok_or_else(|| io::Error::other("no certificate"))?;
                let tls = tokio_rustls::TlsAcceptor::from(config).accept(Prefixed::new(first, stream)).await?;
                Ok::<_, io::Error>((Stream::Tls(Box::new(tls)), Vec::new(), true))
            } else {
                Ok((Stream::Plain(stream), first, false))
            }
        })
        .await;
        let Ok(Ok((stream, first, over_tls))) = opened else {
            self.release(&host, PENDING);
            return;
        };
        let conn = Arc::new(Conn::on_shard(0, peer.port(), trusted::host_address(address), self.log.clone(), shard));
        let feed = Arc::new(Feed::default());
        let pipe = Box::new(ConnPipe::new(conn.clone(), feed.clone(), false));
        let l = BotLink::new(&self, pipe, &host, over_tls, false);
        self.add(&l);
        l.start();
        if !over_tls && !trusted::is_loopback(address) {
            l.fail(wire::TLS_REQUIRED, "TLS required: connect with TLS, or over WebSocket (wss://)");
        }
        drop(l);
        let reads = feed.clone();
        conn::drive(stream, &conn, None, &first, move |b| reads.push(b)).await;
        feed.end();
    }

    /// A WebSocket the JVM's endpoint upgraded with the subprotocol `fastrsc-bot.1` or `fastrsc-map.1`, its client
    /// `host` as the transport resolved it. Over TLS (a bot link's alone), or from a trusted proxy that terminated
    /// it, or from loopback; else refused. The link's shard.
    pub fn take_web_socket(&self, link: PendingLink, host: String) {
        let h = link.handshake().clone();
        let peer = trusted::of_peer(link.peer().ip());
        let secure = h.tls || self.first().is_some_and(|w| w.hooks.trusted_peer(peer)) || trusted::is_loopback(peer);
        if self.closing() {
            return;
        }
        if link.subprotocol() == Some(ws::MAP_SUBPROTOCOL) {
            self.maps().take(link, host, secure);
            return;
        }
        let feed = Arc::new(Feed::default());
        let (reads, ends) = (feed.clone(), feed.clone());
        let conn = link.start(Box::new(move |b| reads.push(b)), Box::new(move || ends.end()));
        let pipe = Box::new(ConnPipe::new(conn, feed, true));
        if !self.reserve(&host, true) {
            let refused = BotLink::new(&self.me(), pipe, &host, secure, true);
            refused.counted.store(false, Ordering::SeqCst);
            self.add(&refused);
            refused.start();
            refused.fail(wire::TOO_MANY, "too many links from your address");
            return;
        }
        let l = BotLink::new(&self.me(), pipe, &host, secure, true);
        *l.upgrade.locked() = Some(h);
        self.add(&l);
        l.start();
        if !secure {
            l.fail(wire::TLS_REQUIRED, "TLS required: connect with wss://");
        }
    }

    // ---- per-host counts ----

    /// A link from `host` counted as pending, unless past the host's pending links or past the links its kind could
    /// be: over TCP a bot link's cap, every link pending counted as one; over WebSocket, where a browser's link comes
    /// too, both caps together. Its kind is known at HELLO ([`BotTransport::admit`]).
    fn reserve(&self, host: &str, web_socket: bool) -> bool {
        let s = &self.settings;
        let mut counts = self.counts.locked();
        let c = counts.per_host.entry(host.to_string()).or_default();
        let room = if web_socket { s.max_links_per_ip + s.max_browser_links_per_ip } else { s.max_links_per_ip };
        let held = c[PENDING] + c[BOT_LINKS] + if web_socket { c[BROWSER_LINKS] } else { 0 };
        if !s.exempt(host) && (held >= room || c[PENDING] >= s.max_pending_per_ip) {
            counts.forget_if_none(host);
            return false;
        }
        c[PENDING] += 1;
        true
    }

    /// A link's HELLO taken: counted as a browser link or a bot link from here, unless its host holds as many of that
    /// kind as it may; false, and the link still pending, when it does.
    pub(crate) fn admit(&self, l: &BotLink, browser: bool) -> bool {
        let s = &self.settings;
        let mut counts = self.counts.locked();
        if !l.counted.load(Ordering::SeqCst) {
            return true;
        }
        let c = counts.per_host.entry(l.host.clone()).or_default();
        let kind = if browser { BROWSER_LINKS } else { BOT_LINKS };
        if !s.exempt(&l.host) && c[kind] >= if browser { s.max_browser_links_per_ip } else { s.max_links_per_ip } {
            return false;
        }
        c[PENDING] -= 1;
        c[kind] += 1;
        l.counted_as.store(kind, Ordering::SeqCst);
        true
    }

    fn release(&self, host: &str, kind: usize) {
        let mut counts = self.counts.locked();
        if let Some(c) = counts.per_host.get_mut(host) {
            c[kind] -= 1;
            counts.forget_if_none(host);
        }
    }

    pub(crate) fn link_lost(&self, l: &BotLink) {
        if self.links.locked().remove(&l.id).is_some() && l.counted.load(Ordering::SeqCst) {
            self.release(&l.host, l.counted_as.load(Ordering::SeqCst));
        }
    }

    fn bot_channels(&self, host: &str) -> i32 {
        self.counts.locked().per_host.get(host).map_or(0, |c| c[BOT_CHANNELS])
    }

    fn channel_counted(&self, host: &str, delta: i32) {
        let mut counts = self.counts.locked();
        counts.per_host.entry(host.to_string()).or_default()[BOT_CHANNELS] += delta;
        counts.forget_if_none(host);
    }

    /// A channel ended: its host's count down, and it no longer the one its account is looked up by.
    pub(crate) fn ended(&self, c: &Arc<BotChannel>) {
        {
            let mut by_name = c.world.by_name.locked();
            if by_name.get(&c.name).is_some_and(|x| Arc::ptr_eq(x, c)) {
                by_name.remove(&c.name);
            }
        }
        c.world.hosted.locked().retain(|x| !Arc::ptr_eq(x, c));
        if c.counted.swap(false, Ordering::SeqCst) {
            self.channel_counted(&c.host, -1);
        }
    }

    /// A refused open's bucket token given back, so a swarm's refusals cost its host nothing (§5.1).
    pub(crate) fn refund(&self, host: &str) {
        let bucket = self.opens.locked().get(host).cloned();
        if let Some(b) = bucket {
            b.give();
        }
    }

    /// Hellos overdue and links silent too long, closed, once a second; full buckets forgotten, once a minute.
    fn watch(&self) {
        let now = nanos();
        if now - self.swept.load(Ordering::SeqCst) > 60 * SECOND {
            self.swept.store(now, Ordering::SeqCst);
            self.opens.locked().retain(|_, b| !b.idle());
            self.handshakes.locked().retain(|_, b| !b.idle());
        }
        let silence = 3 * i64::from(self.settings.heartbeat_seconds) * SECOND;
        for l in self.link_list() {
            if !l.welcomed() && now - l.opened > 10 * SECOND {
                l.kill_for("no HELLO in 10 s");
            } else if now - l.last_read() > silence {
                l.kill_for(&format!("nothing read in {} s", silence / SECOND));
            } else if l.welcomed()
                && (l.recheck_due.load(Ordering::SeqCst)
                    || now - l.session_checked.load(Ordering::SeqCst) > SESSION_CHECK_SECONDS * SECOND)
            {
                self.recheck(&l);
            }
        }
    }

    /// What the session token whose SHA-256 is `hash` opens now, asked of an attached world's store. Blocks: a link's
    /// HELLO alone asks it so, read on a blocking thread ([`crate::link_io::blocking`]).
    pub(crate) fn session_kind(&self, hash: &[u8]) -> Result<Opens, Unchecked> {
        let Some(w) = self.first() else {
            return Err(Unchecked::Protocol(ProtocolError::new(wire::STOPPING, "no world is up on this JVM")));
        };
        let (tell, told) = mpsc::channel();
        w.hooks.token_kind(
            hash,
            Box::new(move |kind| {
                let _ = tell.send(kind);
            }),
        );
        let failed = |why: &str| Unchecked::Failed(format!("the session token could not be checked: {why}"));
        match told.recv_timeout(Duration::from_secs(10)) {
            Ok(Ok(kind)) => Ok(kind),
            Ok(Err(e)) => Err(failed(&e)),
            Err(mpsc::RecvTimeoutError::Timeout) => Err(failed("no answer in 10 s")),
            Err(mpsc::RecvTimeoutError::Disconnected) => Err(failed("never answered")),
        }
    }

    /// `l`'s session token checked again, at most once in 5 s, one asked sooner made once those have passed: a link
    /// whose token no longer opens anything (revoked by its user, its sign-out, "log out everywhere", or lapsed) is
    /// signed out. Each of its channels' players is sent an ordinary logout request and its connection closed two
    /// ticks later, as a client's logout button and then its going away would ([`Hooks::log_out`]), never kicked: no
    /// way out of a fight. The link ends with ERROR 11 once each of those channels has closed, so the logout or the
    /// refusal its world sent, and its CLOSED, go first; or after [`SIGN_OUT_BACKSTOP_MS`] with a world that never
    /// closed one. It waits neither for a fight nor for the unregister, which a closed connection's player goes
    /// through on its own. While it waits an OPEN is refused NOT_YOURS, as the world's login refuses the token.
    /// Revoking a token logs out the characters it logged in the same way (the store's `game_sessions.token_hash`);
    /// this ends the link that would open them again.
    /// A deliberate deviation (design §2, D-self-service-logout).
    pub(crate) fn recheck(&self, l: &Arc<BotLink>) {
        let now = nanos();
        let Some(hash) = l.session_hash() else { return };
        if l.signing_out.load(Ordering::SeqCst) {
            return;
        }
        if now - l.session_checked.load(Ordering::SeqCst) < 5 * SECOND {
            l.recheck_due.store(true, Ordering::SeqCst);
            return;
        }
        l.recheck_due.store(false, Ordering::SeqCst);
        l.session_checked.store(now, Ordering::SeqCst);
        let Some(w) = self.first() else { return };
        let (t, l) = (self.me(), l.clone());
        w.hooks.token_kind(
            &hash,
            Box::new(move |kind| {
                if kind.map(|o| o.kind) == Ok(Kind::None) && !l.signing_out.swap(true, Ordering::SeqCst) {
                    let open = l.channel_list();
                    for c in &open {
                        if c.held() {
                            // A held OPEN has no player to log out: refused as the login now refuses the token.
                            c.let_go(wire::NOT_YOURS, 3);
                        } else {
                            c.world.hooks.log_out(c.clone());
                        }
                    }
                    t.fail_once_closed(l, open, nanos() + SIGN_OUT_BACKSTOP_MS * 1_000_000);
                }
            }),
        );
    }

    /// `l` ended with ERROR 11 once none of `open` is its channel, or at `deadline`; looked at every 20 ms.
    fn fail_once_closed(self: Arc<Self>, l: Arc<BotLink>, open: Vec<Arc<BotChannel>>, deadline: i64) {
        if l.dead() {
            return;
        }
        if !open.iter().any(|c| l.holds(c)) || nanos() - deadline >= 0 {
            l.fail(wire::SESSION_REJECTED, "the session token no longer opens anything: sign in again");
            return;
        }
        let timers = self.timers.clone();
        timers.schedule(Duration::from_millis(20), move || self.fail_once_closed(l, open, deadline));
    }

    // ---- opening ----

    /// The byte a client of `version` is answered `response` with, as the login's answer translates it
    /// (LoginRequest.java:133-135): `translateNewToOld` from 93 to 204, its retro table below 93, else as it is.
    pub fn code(version: i32, response: i32) -> i32 {
        codes::for_version(version, response)
    }

    /// An OPEN on `l`: refused, reattached, or handed to its world as its login. Link reader.
    pub(crate) fn open(&self, l: &dyn Opener, p: &mut In<'_>) -> Result<(), ProtocolError> {
        let channel = p.uv_int(i32::MAX >> 1)?;
        let number = p.uv_int(i32::MAX)?;
        let version = p.uv_int(i32::MAX)?;
        let username = p.str(64)?;
        let uid = p.i64()?;
        let limits = p.bytes(1024)?;
        let reattach_only = p.more() && p.uv()? & wire::REATTACH_ONLY != 0;
        l.reopened(channel);
        if l.has(channel) {
            return Err(ProtocolError::new(wire::PROTOCOL_ERROR, format!("a second OPEN of channel {channel}")));
        }
        // A hosted-family channel's limits are its u16 interests, and no more: a trusted seat's token or address, which
        // a launcher link never carries, breaks the link's protocol (D-hosted-family).
        let hosted = version == hosted_family::VERSION;
        let interests = match (hosted, &limits[..]) {
            (false, _) => 0,
            (true, [hi, lo]) => i32::from(u16::from_be_bytes([*hi, *lo])),
            (true, l) => {
                return Err(ProtocolError::new(
                    wire::PROTOCOL_ERROR,
                    format!("a hosted-family OPEN with {} bytes of limits", l.len()),
                ));
            }
        };
        let Some(family) = (if hosted { Some(Family::Custom) } else { Family::of(version) }) else {
            l.opened(None, channel, wire::NOT_TAKEN, 5, 0);
            return Ok(());
        };
        let Some(w) = self.world(number) else {
            // WORLD_DOES_NOT_ACCEPT_NEW_PLAYERS (LoginResponse.java).
            l.opened(None, channel, wire::NO_WORLD, BotTransport::code(version, 24), 0);
            return Ok(());
        };
        let world = Some(&w);
        if l.signing_out() {
            // Its token opens nothing now (recheck): refused as the world's login refuses it.
            l.opened(world, channel, wire::NOT_YOURS, BotTransport::code(version, 3), 0);
            return Ok(());
        }
        if l.channels() as i64 >= i64::from(self.settings.max_channels) {
            l.opened(world, channel, wire::BOT_LIMIT, BotTransport::code(version, 6), 0);
            return Ok(());
        }
        let name = BotTransport::sanitize(&username);
        if name.is_empty() || name.len() > 20 {
            l.opened(world, channel, wire::NOT_YOURS, BotTransport::code(version, 3), 0);
            return Ok(());
        }
        if l.opens_in_flight() >= self.settings.opens_in_flight {
            l.opened(world, channel, wire::THROTTLED, BotTransport::code(version, 7), 50);
            return Ok(());
        }
        let exempt = self.settings.exempt(&l.host());
        if !exempt {
            let wait = BotTransport::bucket(&self.opens, &l.host(), || {
                Bucket::new(f64::from(self.settings.open_burst), f64::from(self.settings.open_refill))
            })
            .take();
            if wait > 0 {
                let retry = wait.min(i64::from(i32::MAX)) as i32;
                l.opened(world, channel, wire::THROTTLED, BotTransport::code(version, 7), retry);
                return Ok(());
            }
        }
        let held = w.by_name.locked().get(&name).cloned();
        if let Some(held) = &held
            && !BotTransport::may_take_up(w.public_only.load(Ordering::SeqCst), &l.host(), &held.host)
        {
            // Refused as the login would be, and the held channel left the one a reattach finds.
            self.refund(&l.host());
            (self.log)(&format!(
                "{} from {}: refusing the reattach of {}, whose login was from {} (public_clients_only)",
                l.label(),
                l.host(),
                name,
                if client_addresses::is_public(&held.host) { "a public address" } else { "an address not public" }
            ));
            l.opened(world, channel, wire::REFUSED, BotTransport::code(version, 8), 0);
            return Ok(());
        }
        let carrier = l.carrier();
        let hash = l.session_hash().unwrap_or_default();
        if held.is_some_and(|held| held.try_reattach(&carrier, channel, &hash, family, hosted, interests)) {
            return Ok(());
        }
        if reattach_only {
            // No player of the link's to take up: the JVM that held it is gone, or the world let it go at the
            // activity time-out. A direct client's connection would have ended with it, so its relay ends rather than
            // logging in afresh; a code other than 4, which a reopen waits out as the player leaving.
            self.refund(&l.host());
            l.opened(world, channel, wire::REFUSED, BotTransport::code(version, 0), 0);
            return Ok(());
        }
        // A browser link's player is held to max_players_per_ip as a socket's is, by the world's login, not to the
        // bot cap.
        if !l.browser() && !exempt && self.bot_channels(&l.host()) >= self.settings.max_players_per_ip {
            self.refund(&l.host());
            l.opened(world, channel, wire::BOT_LIMIT, BotTransport::code(version, 6), 0);
            return Ok(());
        }
        let c = BotChannel::new(&w, (w.ordinals)(), carrier, channel, &name, hash, version);
        c.opened_with(interests);
        let token = l.session_token().unwrap_or_default();
        if hosted {
            c.asked(Asked { username: username.clone(), token: token.clone(), uid, interests, user: l.user() });
        }
        l.open_sent();
        l.put(channel, &c);
        if hosted {
            w.hosted.locked().push(c.clone());
        }
        // An older channel of the account stays until it leaves; the newer is what a reattach finds, and the world
        // answers it as a second login of the account.
        w.by_name.locked().put(name, c.clone());
        if l.browser() {
            c.counted.store(false, Ordering::SeqCst);
        } else {
            self.channel_counted(&l.host(), 1);
        }
        c.start(&if hosted {
            // Its player the custom client's at the world's own limits, as a trusted seat's (D-hosted-family).
            BotTransport::login_frame(w.hooks.hosted_client_version(), &username, &token, uid, &w.hooks.map_limits())
        } else {
            BotTransport::login_frame(
                version,
                &username,
                &token,
                uid,
                if family == Family::Custom { &limits } else { &[] },
            )
        });
        Ok(())
    }

    /// A launcher link in memory, numbered `number`, for a host (bot-transport §6.5).
    pub fn memory_link(&self, number: u32) -> Arc<MemoryLink> {
        MemoryLink::new(&self.me(), number)
    }

    /// A held OPEN of `w` woken by a free slot: opened again as a new connection of its world, a new ordinal its own,
    /// logged in as its OPEN asked, each try counted as an open in flight and against its host's bot players. Answered
    /// BOT_LIMIT where its host has taken its bot players meanwhile. Game thread.
    /// A deliberate deviation (design §2, D-hosted-family).
    pub(crate) fn reopen(&self, w: &Arc<World>, held: &Arc<BotChannel>) {
        let Some(carrier) = held.held_by() else { return };
        let browser = carrier.browser();
        if !browser
            && !self.settings.exempt(&held.host)
            && self.bot_channels(&held.host) >= self.settings.max_players_per_ip
        {
            held.let_go(wire::BOT_LIMIT, 6);
            return;
        }
        let Some((c, asked)) = held.reopened() else { return };
        w.hosted.locked().push(c.clone());
        w.by_name.locked().put(c.name.clone(), c.clone());
        if browser {
            c.counted.store(false, Ordering::SeqCst);
        } else {
            self.channel_counted(&c.host, 1);
        }
        c.start(&BotTransport::login_frame(
            w.hooks.hosted_client_version(),
            &asked.username,
            &asked.token,
            asked.uid,
            &w.hooks.map_limits(),
        ));
    }

    /// A session the map starts (docs/2026-11-24-world-map.md §7.8): a channel carried by `m`, logged in as the
    /// custom client at the world's `client_version` with no credential of its own (the login's map login), counted
    /// in no host's bot channels. None for a world whose `client_version` is no custom client's.
    /// A deliberate deviation (design §2, D-map-control).
    pub fn start_map(w: &Arc<World>, m: Arc<dyn Carrier>, name: &str, account: &str) -> Option<Arc<BotChannel>> {
        let version = w.hooks.client_version();
        if Family::of(version) != Some(Family::Custom) {
            return None;
        }
        let c = BotChannel::new(w, (w.ordinals)(), m, 0, account, Vec::new(), version);
        c.counted.store(false, Ordering::SeqCst);
        c.start(&BotTransport::login_frame(version, name, "", 0, &w.hooks.map_limits()));
        Some(c)
    }

    /// The custom client's login packet in its plain mode (LoginPacketHandler.java:476-535), whatever the family: not
    /// reconnecting, the version, the name, the session token in the password's place, the uid, then a custom
    /// client's limitations as it sent them; framed as the custom client frames it, a u16 length counting the opcode.
    /// The world's login reads a bot channel's login so whatever its version.
    pub fn login_frame(version: i32, username: &str, token: &str, uid: i64, limits: &[u8]) -> Vec<u8> {
        let latin1 = |s: &str, out: &mut Vec<u8>| out.extend(s.chars().map(|c| u8::try_from(c as u32).unwrap_or(b'?')));
        let mut b = Vec::with_capacity(64 + limits.len());
        b.push(0);
        b.extend_from_slice(&version.to_be_bytes());
        latin1(username, &mut b);
        b.push(b'\n');
        if version >= 10010 && version != 10069 {
            b.push(0);
        }
        latin1(token, &mut b);
        b.push(b'\n');
        b.extend_from_slice(&uid.to_be_bytes());
        b.extend_from_slice(limits);
        let length = 1 + b.len();
        let mut frame = Vec::with_capacity(3 + b.len());
        frame.push((length >> 8) as u8);
        frame.push(length as u8);
        frame.push(0);
        frame.extend_from_slice(&b);
        frame
    }

    /// The login's sanitizing, lower case: an account's one name for a reattach. Every unit that is not `=`, `,`, a
    /// digit, an ASCII letter or a blank becomes a space, as does a blank not after a comma; then trimmed.
    pub fn sanitize(username: &str) -> String {
        if username.contains('\n') || username.contains('\r') {
            return String::new();
        }
        let blank = |u: u16| matches!(u, 0x20 | 0x09 | 0x0A | 0x0B | 0x0C | 0x0D);
        let mut out = String::new();
        let mut before = None;
        for u in username.encode_utf16() {
            let kept = u < 0x80 && (u == u16::from(b'=') || u == u16::from(b',') || (u as u8).is_ascii_alphanumeric());
            out.push(if kept || blank(u) && before == Some(u16::from(b',')) { u as u8 as char } else { ' ' });
            before = Some(u);
        }
        fastrsc_java::string::trim(&out).to_ascii_lowercase()
    }

    /// Links open, for a test and the metrics.
    pub fn links(&self) -> usize {
        self.links.locked().len()
    }

    pub fn link_totals(&self) -> LinkTotals {
        let now = nanos();
        let mut t = LinkTotals {
            links: 0,
            channels: 0,
            channels_max: 0,
            opens_in_flight: 0,
            queue_peak_max: 0,
            writing_nanos_max: 0,
            since_write_nanos_max: 0,
            read_bytes: self.read_bytes.load(Ordering::SeqCst),
            written_bytes: self.written_bytes.load(Ordering::SeqCst),
        };
        for l in self.link_list() {
            let s = l.stats(now);
            t.links += 1;
            t.channels += s.channels;
            t.channels_max = t.channels_max.max(s.channels);
            t.opens_in_flight += s.opens_in_flight;
            t.queue_peak_max = t.queue_peak_max.max(s.queue_peak);
            t.writing_nanos_max = t.writing_nanos_max.max(s.writing_nanos);
            t.since_write_nanos_max = t.since_write_nanos_max.max(s.since_write_nanos);
        }
        t
    }

    /// The ports closed, every link told the server is stopping, then closed 2 s on; its timers end a second later.
    pub fn close(&self) {
        self.closing.store(true, Ordering::SeqCst);
        if let Some(server) = self.server.locked().as_ref() {
            server.accepting.abort();
        }
        for e in std::mem::take(&mut *self.endpoints.locked()) {
            e.listener.unroute(&BotSettings::endpoint_path(&e.name));
        }
        self.maps().close();
        for l in self.link_list() {
            l.fail(wire::STOPPING, "the server is stopping");
        }
        let t = self.me();
        self.timers.schedule(Duration::from_secs(2), move || {
            for l in t.link_list() {
                l.kill();
            }
        });
        let t = self.me();
        self.timers.schedule(Duration::from_secs(3), move || {
            t.timers.shutdown();
            if t.holds_shards.swap(false, Ordering::SeqCst) {
                shard::release();
            }
        });
    }
}
