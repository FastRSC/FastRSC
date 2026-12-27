//! `fastrsc.server.net.MapLink`: a page's live map of the JVM's worlds (docs/2026-11-24-world-map.md §7.1): the bot
//! transport's framing, signed in by a map token the website minted, sent the map hub's frames and events of the world
//! it watches as its token's audience is sent them. It opens no channel, and what it sends reaches no world: OPEN,
//! DATA and BATCH are protocol errors. A deliberate deviation (design §2, D-map-link). The characters its token's `ctl`
//! names it may play, each a control ([`MapControl`], §7.8): CONTROL, COMMAND and CONTROLLED.
//! A deliberate deviation (design §2, D-map-control).
//!
//! It is read on the I/O threads ([`link_io`]), a frame that waits on the store on a blocking one; its writer is its
//! connection's task. What it is sent waits as whole WebSocket
//! frames, a frame of the hub's made once for every link it goes to ([`MapLink::frame`]), in a queue of at most
//! [`QUEUE_BYTES`]; an offer past it drops what waits and every offer after it until the connection has written the
//! rest, which then has the hub seed the link afresh, so a slow page costs the hub, the world and the other links
//! nothing.

use super::bot_watch::{self, BotWatch};
use super::map_control::{self, MapControl};
use super::map_links::MapLinks;
use fastrsc_bot_transport::link_io::{self, Inlet, Read, Reads, Sched, Served};
use fastrsc_bot_transport::pipes::Feed;
use fastrsc_bot_transport::wire::{self, Frame, In, Out, ProtocolError, ReadError};
use fastrsc_bot_transport::{BotTransport, Bucket, Fed};
use fastrsc_map::chat_line;
use fastrsc_map::json::{Node, Value};
use fastrsc_map::map_hub::{self, Sink, Thrown, WatcherId};
use fastrsc_map::map_token::{self, Audience, MapToken, TokenError};
use fastrsc_map::own::{self, Viewer};
use fastrsc_map::view_scope::{StaffScope, ViewScope};
use fastrsc_net::conn::Conn;
use fastrsc_net::socket::PendingLink;
use fastrsc_net::ws::{self, Handshake};
use std::cell::RefCell;
use std::sync::atomic::{AtomicBool, AtomicI32, AtomicI64, AtomicU32, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock, PoisonError, Weak};
use std::time::{Duration, Instant};

/// The control frames of a map link, past the bot transport's.
pub const WATCH: u64 = 16;
pub const MAP: u64 = 17;
pub const MSG: u64 = 18;
pub const INTEREST: u64 = 19;
pub const OWN: u64 = 20;
pub const TOKEN: u64 = 21;
/// A MAP frame's kinds: a world frame (`WorldWire`), and an event.
pub const MAP_FRAME: u8 = 0;
pub const MAP_EVENT: u8 = 1;
/// The map protocol WELCOME names.
pub const PROTOCOL: u64 = 1;
/// The most a link has waiting to be written.
pub const QUEUE_BYTES: u64 = 2 << 20;
/// The largest frame a page sends.
pub const MAX_FRAME: usize = 64 * 1024;
/// A page's control frames: a bucket of this many, refilled at [`CONTROL_REFILL`] a second.
pub const CONTROL_BURST: i32 = 32;
pub const CONTROL_REFILL: i32 = 4;
/// The most names one INTEREST gives.
pub const INTEREST_NAMES: i32 = 16;
/// How long an OWN frame waits for the tick's world frame, to go in one write with it: the taps hand a tick's streams
/// over as the tick ends, the hub its frame once the feed has read the tick, a few milliseconds on.
pub const OWN_WAIT: Duration = Duration::from_millis(50);

const STREAM_NONE: u8 = 0;
const STREAM_SEEDED: u8 = 1;
const STREAM_BROKEN: u8 = 2;

static IDS: AtomicU32 = AtomicU32::new(0);

/// `System.nanoTime()`: a clock that only goes forward.
pub(crate) fn nanos() -> i64 {
    static EPOCH: OnceLock<Instant> = OnceLock::new();
    EPOCH.get_or_init(Instant::now).elapsed().as_nanos() as i64 + 1_000_000_000
}

/// What is sent, under the link's lock, so that the queue's order is the offers'.
struct Sent {
    /// The world whose OWN frames it takes.
    own_world: i32,
    /// Each slot's stream as the page holds it: none, seeded, or broken by a frame dropped.
    streams: [u8; own::SLOTS],
    /// The connection has run dry after a drop, and the link's seed is under way.
    seeding: bool,
    failing: bool,
}

/// Why the reader stopped.
enum ReadEnd {
    /// Answered with ERROR.
    Protocol(ProtocolError),
    /// A close by either side, or a failure: `read failed: ...`.
    Failed(String),
    /// Named already.
    Ended,
}

impl From<ProtocolError> for ReadEnd {
    fn from(e: ProtocolError) -> ReadEnd {
        ReadEnd::Protocol(e)
    }
}

/// What the hub throws, as the read loop's catch takes a `RuntimeException`.
impl From<Thrown> for ReadEnd {
    fn from(e: Thrown) -> ReadEnd {
        ReadEnd::Failed(e.0)
    }
}

impl From<ReadError> for ReadEnd {
    fn from(e: ReadError) -> ReadEnd {
        match e {
            ReadError::Protocol(e) => ReadEnd::Protocol(e),
            other => ReadEnd::Failed(other.to_string()),
        }
    }
}

pub struct MapLink {
    me: Weak<MapLink>,
    pub id: u32,
    links: Arc<MapLinks>,
    conn: Arc<Conn>,
    feed: Arc<Feed>,
    sched: Sched,
    inlet: Inlet,
    /// Its first frame read, which its HELLO is to be.
    hello_read: AtomicBool,
    upgrade: Arc<Handshake>,
    pub host: String,
    pub opened: i64,
    last_read: AtomicI64,
    welcomed: AtomicBool,
    /// Whether it holds a place of [`MapLinks`]'s counts.
    placed: AtomicBool,
    /// Whether its host's count holds it; false for one past its host's cap, which only the site's token may keep.
    host_counted: AtomicBool,
    token: Mutex<Option<Arc<MapToken>>>,
    /// The hub's viewer, from the first WATCH or follow on; before a WATCH one of no world (nothing), which only
    /// follows. Read by a reseed.
    watcher: Mutex<Option<WatcherId>>,
    /// The world it watches, -1 before the first WATCH.
    world: AtomicI32,
    /// The character the page follows (`follow`); none for none. Written by the reader.
    following: Mutex<Option<String>>,
    /// The hosted bot the page watches (`bot`), none for none. Written by the reader.
    bot: Mutex<Option<Arc<bot_watch::Watcher>>>,
    /// What stops the page's watch of its login's hosted bots (`hosted`), none for none. Written by the reader.
    hosted: Mutex<Option<Box<dyn FnOnce() + Send>>>,
    /// The names of its characters the page draws, as its last INTEREST gave them.
    interest: Mutex<Vec<String>>,
    /// What it asks of its world's owner taps (§7.5).
    pub viewer: Arc<Viewer>,
    /// The characters it plays (§7.8).
    pub control: MapControl,
    sent: Mutex<Sent>,
    /// An offer went past the queue's bound: everything is dropped until the connection has run dry and the link is
    /// seeded afresh.
    reseed: AtomicBool,
    dead: AtomicBool,
    ended_by: Mutex<Option<String>>,
    controls: Bucket,
}

/// The link as its taps' [`own::Out`] and its watch's viewer, held weakly: the link's ends let it go.
struct Weakly(Weak<MapLink>);

impl own::Out for Weakly {
    fn own(&self, world: i32, slot: usize, kind: i32, payload: &[u8]) {
        if let Some(l) = self.0.upgrade() {
            l.own(world, slot, kind, payload);
        }
    }
}

impl bot_watch::Viewer for Weakly {
    fn event(&self, event: &str, json: &str) {
        if let Some(l) = self.0.upgrade() {
            Sink::event(l.as_ref(), event, json);
        }
    }
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

/// The WebSocket message of control frame `kind`: `head`'s bytes, then `body`.
fn message(kind: u64, head: &[u8], body: &[u8]) -> Arc<[u8]> {
    let h = Out::with_capacity(head.len() + 12).uv(wire::control(kind)).uv((head.len() + body.len()) as u64).raw(head);
    ws::binary(h.array(), body).into()
}

fn own_frame(slot: usize, kind: i32, payload: &[u8]) -> Arc<[u8]> {
    let head = Out::with_capacity(16).uv(slot as u64).u8(kind as u8);
    message(OWN, head.array(), payload)
}

/// A world frame and its MAP message.
type Framed = (Arc<[u8]>, Arc<[u8]>);

thread_local! {
    /// Each thread's last frame of the hub's and its message: the hub sends an audience's frame to each of its links
    /// in turn.
    static FRAMED: RefCell<Option<Framed>> = const { RefCell::new(None) };
}

impl MapLink {
    pub(crate) fn new(links: &Arc<MapLinks>, pending: PendingLink, host: String) -> Arc<MapLink> {
        let upgrade = pending.handshake().clone();
        let feed = Arc::new(Feed::default());
        let (reads, ends) = (feed.clone(), feed.clone());
        let conn = pending.start(Box::new(move |b| reads.push(b)), Box::new(move || ends.end()));
        let opened = nanos();
        let l = Arc::new_cyclic(|me: &Weak<MapLink>| MapLink {
            me: me.clone(),
            id: IDS.fetch_add(1, Ordering::SeqCst) + 1,
            links: links.clone(),
            conn: conn.clone(),
            feed,
            sched: Sched::default(),
            inlet: Inlet::default(),
            hello_read: AtomicBool::new(false),
            upgrade,
            host,
            opened,
            last_read: AtomicI64::new(opened),
            welcomed: AtomicBool::new(false),
            placed: AtomicBool::new(false),
            host_counted: AtomicBool::new(false),
            token: Mutex::new(None),
            watcher: Mutex::new(None),
            world: AtomicI32::new(-1),
            following: Mutex::new(None),
            bot: Mutex::new(None),
            hosted: Mutex::new(None),
            interest: Mutex::new(Vec::new()),
            viewer: Arc::new(Viewer::new(Arc::new(Weakly(me.clone())))),
            control: MapControl::new(me.clone()),
            sent: Mutex::new(Sent {
                own_world: -1,
                streams: [STREAM_NONE; own::SLOTS],
                seeding: false,
                failing: false,
            }),
            reseed: AtomicBool::new(false),
            dead: AtomicBool::new(false),
            ended_by: Mutex::new(None),
            controls: Bucket::new(f64::from(CONTROL_BURST), f64::from(CONTROL_REFILL)),
        });
        let drained = Arc::downgrade(&l);
        conn.on_drained(Arc::new(move || {
            if let Some(l) = drained.upgrade() {
                l.drained();
            }
        }));
        l
    }

    fn me(&self) -> Arc<MapLink> {
        self.me.upgrade().expect("a link in use is held")
    }

    /// A link refused before it is read: its ERROR and Close sent as [`MapLink::fail`] sends them, with no reader,
    /// what the page sends let go as it comes, as a reader of a failed link takes it and does nothing with it.
    pub(crate) fn refuse_unread(&self, code: u64, text: &str) {
        self.inlet.discard();
        self.start();
        self.fail(code, text);
        self.lost();
    }

    /// Read from now: its connection hands it what it reads, and the I/O threads read it.
    pub(crate) fn start(&self) {
        let me: Weak<dyn Fed> = self.me.clone();
        self.feed.attach(me);
    }

    pub(crate) fn transport(&self) -> Option<Arc<BotTransport>> {
        self.links.transport()
    }

    pub(crate) fn links(&self) -> &Arc<MapLinks> {
        &self.links
    }

    /// What its WebSocket upgrade said of the page's browser.
    pub fn handshake(&self) -> Arc<Handshake> {
        self.upgrade.clone()
    }

    pub fn token(&self) -> Option<Arc<MapToken>> {
        lock(&self.token).clone()
    }

    pub(crate) fn welcomed(&self) -> bool {
        self.welcomed.load(Ordering::SeqCst)
    }

    pub(crate) fn last_read(&self) -> i64 {
        self.last_read.load(Ordering::SeqCst)
    }

    pub(crate) fn placed(&self) -> bool {
        self.placed.load(Ordering::SeqCst)
    }

    pub(crate) fn set_placed(&self) {
        self.placed.store(true, Ordering::SeqCst);
    }

    pub(crate) fn host_counted(&self) -> bool {
        self.host_counted.load(Ordering::SeqCst)
    }

    pub(crate) fn set_host_counted(&self, on: bool) {
        self.host_counted.store(on, Ordering::SeqCst);
    }

    /// The names its last INTEREST gave.
    pub fn interest(&self) -> Vec<String> {
        lock(&self.interest).clone()
    }

    fn watcher(&self) -> Option<WatcherId> {
        *lock(&self.watcher)
    }

    fn world(&self) -> i32 {
        self.world.load(Ordering::SeqCst)
    }

    fn following(&self) -> Option<String> {
        lock(&self.following).clone()
    }

    fn hub(&self) -> &map_hub::MapHub {
        self.links.hub()
    }

    /// CONTROLLED: what became of control `id`, queued whatever the bound.
    /// A deliberate deviation (design §2, D-map-control).
    pub(crate) fn controlled(&self, id: i32, state: i32, code: i32) {
        self.control_frame(map_control::CONTROLLED, Out::with_capacity(8).uv(id as u64).u8(state as u8).u8(code as u8));
    }

    // ---- the hub's side: any thread, never blocking ----

    /// What waits is dropped and the link seeded afresh once the connection has run dry; every stream it held
    /// broken. Under the lock.
    fn drop_queue(&self, s: &mut Sent) {
        self.reseed.store(true, Ordering::SeqCst);
        self.conn.drop_frames();
        for st in &mut s.streams {
            if *st == STREAM_SEEDED {
                *st = STREAM_BROKEN;
            }
        }
    }

    /// An owner tap's OWN frame (§7.1, §7.5): `uv slot`, `u8 kind`, the payload. Bytes go only on a stream seeded
    /// since its last break, and an end only for a stream the page holds; a seed or bytes past the queue's bound
    /// break the stream, which the link's reseed ends and seeds again. A deliberate deviation (design §2, D-map-link).
    pub fn own(&self, world: i32, slot: usize, kind: i32, payload: &[u8]) {
        let f = (kind != own::ENDED).then(|| own_frame(slot, kind, payload));
        let mut s = lock(&self.sent);
        if self.dead.load(Ordering::SeqCst) || s.failing || world != s.own_world {
            return;
        }
        let st = s.streams[slot];
        if kind == own::ENDED {
            if st != STREAM_NONE {
                s.streams[slot] = STREAM_NONE;
                self.queue_ended(slot);
            }
            return;
        }
        if kind == own::BYTES && st != STREAM_SEEDED {
            return;
        }
        if self.reseed.load(Ordering::SeqCst) {
            s.streams[slot] = STREAM_BROKEN;
            return;
        }
        let f = f.expect("a frame");
        if self.conn.queued() + f.len() as u64 > QUEUE_BYTES {
            self.drop_queue(&mut s);
            s.streams[slot] = STREAM_BROKEN;
            return;
        }
        s.streams[slot] = STREAM_SEEDED;
        self.conn.frame_within(f, OWN_WAIT);
    }

    /// OWN kind 2 for `slot`, queued whatever the bound: a few bytes. Under the lock.
    fn queue_ended(&self, slot: usize) {
        self.conn.frame(own_frame(slot, own::ENDED, &[]));
    }

    /// Every stream the page holds ended. Under the lock.
    fn end_streams(&self, s: &mut Sent) {
        for slot in 0..own::SLOTS {
            if s.streams[slot] != STREAM_NONE {
                s.streams[slot] = STREAM_NONE;
                self.queue_ended(slot);
            }
        }
    }

    /// The owner taps' viewer told what the page asks now, and the taps of `worlds` told it changed.
    fn asked(&self, worlds: &[i32]) {
        let names = own_names(self.token().as_deref(), &self.interest());
        self.viewer.set(self.world(), &names);
        for &w in worlds {
            if let Some(t) = if w < 0 { None } else { self.links.taps(w) } {
                t.due(&self.viewer);
            }
        }
    }

    /// `f`, a whole message, queued within the bound.
    fn offer(&self, f: Arc<[u8]>) {
        let mut s = lock(&self.sent);
        if self.dead.load(Ordering::SeqCst) || s.failing || self.reseed.load(Ordering::SeqCst) {
            return;
        }
        if self.conn.queued() + f.len() as u64 > QUEUE_BYTES {
            self.drop_queue(&mut s);
            return;
        }
        self.conn.frame(f);
    }

    /// A control frame of the link's own, queued whatever the bound: few and small.
    fn control_frame(&self, kind: u64, body: Out) {
        let mut out = Out::with_capacity(body.size() + 8);
        out.frame(wire::control(kind), &body);
        let s = lock(&self.sent);
        if self.dead.load(Ordering::SeqCst) || s.failing {
            return;
        }
        self.conn.frame(ws::binary(out.array(), &[]).into());
    }

    // ---- the reader ----

    /// One step of the page's stream: whether it reads on. Its last ends the link, as its reader's end did.
    fn step(&self, r: Read) -> Result<bool, ReadEnd> {
        match r {
            Read::Preamble(p) => self.preamble(&p).map(|()| true),
            Read::Short => {
                self.ended_by("closed by the page before its preamble".into());
                Err(ReadEnd::Ended)
            }
            Read::Frame(f) if !self.hello_read.swap(true, Ordering::SeqCst) => self.hello(&f).map(|()| true),
            Read::Frame(f) => {
                self.last_read.store(nanos(), Ordering::SeqCst);
                self.frame(&f).map(|()| true)
            }
            Read::End if self.hello_read.load(Ordering::SeqCst) => {
                self.ended_by("closed by the page".into());
                Err(ReadEnd::Ended)
            }
            Read::End => {
                self.ended_by("closed by the page before its HELLO".into());
                Err(ReadEnd::Ended)
            }
            Read::Broken(e) => Err(e.into()),
        }
    }

    fn preamble(&self, preamble: &[u8; 5]) -> Result<(), ReadEnd> {
        if preamble[..4] != wire::PREAMBLE[..4] {
            return Err(ProtocolError::new(wire::BAD_PREAMBLE, "not a bot transport link").into());
        }
        if preamble[4] != wire::PROTOCOL {
            return Err(ProtocolError::new(
                wire::UNSUPPORTED,
                format!("protocol {} is not served; {} is: reload the page", preamble[4] as i8, wire::PROTOCOL),
            )
            .into());
        }
        Ok(())
    }

    /// The page's first frame, its HELLO: its token verified, which may wait on the store.
    fn hello(&self, hello: &Frame) -> Result<(), ReadEnd> {
        if hello.data() || hello.kind() != wire::HELLO {
            return Err(ProtocolError::new(wire::PROTOCOL_ERROR, "HELLO first").into());
        }
        let mut h = In::new(&hello.payload);
        h.str(256)?;
        let t = self.verify(&h.str(map_token::MAX_LENGTH as i32)?)?;
        if let Some(refused) = self.links.admit(self, &t) {
            return Err(ProtocolError::new(wire::TOO_MANY, refused).into());
        }
        let t = Arc::new(t);
        *lock(&self.token) = Some(t.clone());
        self.refuse(&t)?;
        self.welcome();
        Ok(())
    }

    /// One frame of a welcomed page's.
    fn frame(&self, f: &Frame) -> Result<(), ReadEnd> {
        {
            if f.data() {
                return Err(ProtocolError::new(wire::PROTOCOL_ERROR, "DATA on a map link").into());
            }
            let mut p = In::new(&f.payload);
            let kind = f.kind();
            // A COMMAND is the game's to limit, as a channel's DATA is.
            // The website's own link carries every user's memory asks, which it limits per user and the JVM bounds.
            let site = kind == MSG && self.token().is_some_and(|t| t.audience == Audience::Site);
            if kind != wire::PING
                && kind != wire::PONG
                && kind != map_control::COMMAND
                && !site
                && self.controls.take() > 0
            {
                return Err(ProtocolError::new(
                    wire::TOO_MANY,
                    format!("too many frames: at most {CONTROL_REFILL} a second, {CONTROL_BURST} at once"),
                )
                .into());
            }
            match kind {
                WATCH => {
                    let n = p.uv_int(i32::MAX)?;
                    self.watch(n)?;
                }
                MSG => self.msg(&f.payload)?,
                INTEREST => self.interest_frame(&mut p)?,
                TOKEN => {
                    let raw = p.str(map_token::MAX_LENGTH as i32)?;
                    let t = self.verify(&raw)?;
                    self.renew(t)?;
                }
                map_control::CONTROL => {
                    let id = p.uv_int(i32::MAX >> 1)?;
                    let number = p.uv_int(i32::MAX)?;
                    let name = p.str(64)?;
                    let t = self.token().expect("a welcomed link's token");
                    self.control.control(id, number, &name, &t)?;
                }
                map_control::COMMAND => {
                    let id = p.uv_int(i32::MAX >> 1)?;
                    self.control.command(id, p.rest());
                }
                wire::PING => {
                    let v = p.uv()?;
                    self.control_frame(wire::PONG, Out::with_capacity(10).uv(v));
                }
                wire::PONG => {}
                wire::ERROR => {
                    let code = p.uv()?;
                    self.ended_by(format!("ended by its page: ERROR {}", code as i64));
                    return Err(ReadEnd::Ended);
                }
                _ => {
                    return Err(ProtocolError::new(
                        wire::PROTOCOL_ERROR,
                        format!("control frame {} on a map link", f.kind_int()),
                    )
                    .into());
                }
            }
        }
        Ok(())
    }

    /// Ends the link when its session's news came as `t` was verified ([`MapLinks::refusal`]).
    fn refuse(&self, t: &MapToken) -> Result<(), ProtocolError> {
        match self.links.refusal(t) {
            Some(refused) => Err(ProtocolError::new(wire::SESSION_REJECTED, refused)),
            None => Ok(()),
        }
    }

    fn verify(&self, raw: &str) -> Result<MapToken, ReadEnd> {
        match self.links.verify(raw) {
            Ok(t) => Ok(t),
            Err(TokenError::Refused(why)) => Err(ProtocolError::new(wire::SESSION_REJECTED, why).into()),
            Err(TokenError::Failed(why)) => Err(ReadEnd::Failed(why)),
        }
    }

    /// WELCOME: the protocol, the realm, the JVM's worlds, the heartbeat and how often the token is renewed.
    fn welcome(&self) {
        let worlds = self.hub().worlds();
        let mut w = Out::with_capacity(64).uv(PROTOCOL).str(&self.links.realm).uv(worlds.len() as u64);
        for n in worlds {
            w = w.uv(n as u64);
        }
        let heartbeat = self.transport().map_or(15, |t| t.settings.heartbeat_seconds);
        w = w.uv(heartbeat as u64).uv((super::map_links::TOKEN_SECONDS / 2) as u64);
        self.welcomed.store(true, Ordering::SeqCst);
        self.control_frame(wire::WELCOME, w);
    }

    /// WATCH: the world the page shows, seeded; one the JVM has not is refused. What the hub throws ends the link
    /// as the read's failure (MapLink.java:415-419).
    fn watch(&self, number: i32) -> Result<(), ReadEnd> {
        if !self.hub().has_world(number) {
            return Err(ProtocolError::new(wire::PROTOCOL_ERROR, format!("no world {number} here")).into());
        }
        let was = self.world.swap(number, Ordering::SeqCst);
        if was != number {
            {
                let mut s = lock(&self.sent);
                s.own_world = number;
                self.end_streams(&mut s);
            }
            self.asked(&[was, number]);
        }
        let watcher = self.watcher();
        match watcher {
            None => {
                let w = self.join(number)?;
                *lock(&self.watcher) = Some(w);
            }
            Some(_) if was < 0 => self.rejoin()?,
            Some(w) => {
                self.hub().watch(w, number)?;
            }
        }
        Ok(())
    }

    /// The hub's viewer made again for the link's token as it stands: of the world it watches, else of none, its
    /// follow kept while the token names it. A throw of the hub's leaves the viewer it left the link's.
    fn rejoin(&self) -> Result<(), Thrown> {
        if let Some(was) = self.watcher() {
            self.hub().leave(was);
        }
        let t = self.token().expect("a welcomed link's token");
        let world = self.world();
        let w = if world >= 0 { self.join(world)? } else { self.join_nothing() };
        *lock(&self.watcher) = Some(w);
        if let Some(f) = self.following() {
            if self.may_keep(&t, &f) {
                self.hub().follow(w, Some(&f), i64::from(t.group));
            } else {
                self.denied(&f);
                *lock(&self.following) = None;
            }
        }
        Ok(())
    }

    fn sink(&self) -> Arc<dyn Sink> {
        self.me()
    }

    fn join_nothing(&self) -> WatcherId {
        self.hub().join(self.sink(), ViewScope::Nothing, map_hub::FIRST).expect("a viewer of nothing watches no world")
    }

    fn denied(&self, name: &str) {
        // `Map.of("name", name, "denied", true)`: an immutable map's order is the JVM's pick; the name first here.
        let data = Value::object(vec![("name", Value::str(name)), ("denied", Value::Bool(true))]).to_json();
        Sink::event(self, "character", &data);
    }

    /// The hub's viewer of the link's token, seeded with world `number`.
    fn join(&self, number: i32) -> Result<WatcherId, Thrown> {
        let t = self.token().expect("a welcomed link's token");
        match t.audience {
            Audience::Public => self.hub().join_anonymous(self.sink(), number),
            // The website's own reader: the world's rows whole, which it scopes as the public's itself (its cards).
            Audience::Site => self.hub().join(self.sink(), ViewScope::Everything, number),
            Audience::Owner => self.hub().join_owner(self.sink(), &t.characters, number),
            Audience::Staff => self.hub().join(self.sink(), staff_scope(&t), number),
        }
    }

    /// MSG: a page's ask, a JSON object: `{"op": "inspect", "key"}`, `{"op": "inspectNamed", "name"}`, `{"op": "peek",
    /// "key"}`, each after a WATCH, or a staff page's `{"op": "follow", "name"}`, a null name for none, which needs no
    /// WATCH: the hub follows the name across the JVM's worlds. An owner's or a staff page's `{"op": "bot", "name"}`
    /// follows the character as `follow` does and watches its hosted bot ([`BotWatch`]), a null name for none, and
    /// `{"op": "botVars"}` asks for its variables; `{"op": "hosted"}` watches the login's own hosted bots of the realm
    /// ([`MapLink::watch_hosted`]). The website's `{"op": "memory", …}` shows or edits a user's kept memory
    /// ([`super::map_links::Memory`], docs/hosted-engine.md §10.1), answered by a `memory` event.
    /// A deliberate deviation (design §2, D-map-link).
    fn msg(&self, payload: &[u8]) -> Result<(), ReadEnd> {
        let m =
            Node::parse_bytes(payload).map_err(|_| ProtocolError::new(wire::PROTOCOL_ERROR, "MSG is a JSON object"))?;
        let op = m.path("op").as_string_or("");
        let t = self.token().expect("a welcomed link's token");
        if op == "memory" {
            if t.audience != Audience::Site {
                return Err(ProtocolError::new(wire::PROTOCOL_ERROR, "MSG memory is the website's").into());
            }
            let me = self.me.clone();
            self.links.memory_now().ask(
                &m,
                Box::new(move |answer| {
                    if let Some(l) = me.upgrade() {
                        Sink::event(l.as_ref(), "memory", &answer);
                    }
                }),
            );
            return Ok(());
        }
        // `get("name").asString()`: a container's fails as Jackson's does.
        let name_of = |m: &Node| -> Result<Option<String>, ReadEnd> {
            if !m.has_non_null("name") {
                return Ok(None);
            }
            m.path("name").as_string().map(Some).map_err(|e| ReadEnd::Failed(e.0.to_string()))
        };
        if op == "bot" {
            self.watch_bot(name_of(&m)?);
            return Ok(());
        }
        if op == "hosted" {
            self.watch_hosted();
            return Ok(());
        }
        if op == "botVars" {
            if let Some(b) = lock(&self.bot).clone() {
                self.links.bots_now().ask_vars(&b);
            }
            return Ok(());
        }
        if op == "follow" {
            let name = name_of(&m)?;
            if let Some(b) = lock(&self.bot).take() {
                self.links.bots_now().unwatch(&b);
            }
            if let Some(n) = &name
                && !t.may_follow(n)
            {
                self.denied(n);
                return Ok(());
            }
            *lock(&self.following) = name.clone();
            let w = match self.watcher() {
                Some(w) => w,
                None => {
                    if name.is_none() {
                        return Ok(());
                    }
                    let w = self.join_nothing();
                    *lock(&self.watcher) = Some(w);
                    w
                }
            };
            self.hub().follow(w, name.as_deref(), i64::from(t.group));
            return Ok(());
        }
        let w = match self.watcher() {
            Some(w) if self.world() >= 0 => w,
            _ => return Err(ProtocolError::new(wire::PROTOCOL_ERROR, "MSG before WATCH").into()),
        };
        match op.as_str() {
            "inspect" => self.hub().inspect(w, m.path("key").as_long_or(-1)),
            "inspectNamed" => self.hub().inspect_named(w, &m.path("name").as_string_or("")),
            "peek" => self.hub().peek(w, m.path("key").as_long_or(-1)),
            _ => {
                return Err(
                    ProtocolError::new(wire::PROTOCOL_ERROR, format!("no MSG op {}", m.path("op").to_json())).into()
                );
            }
        }
        Ok(())
    }

    /// The page watches the hosted bot of `name`, the token's own character or one a staff token may follow, and
    /// follows the character; none for none. A name it may not, or one past the watch's bounds, is denied.
    /// A deliberate deviation (design §2, D-hosted-engine).
    fn watch_bot(&self, name: Option<String>) {
        let t = self.token().expect("a welcomed link's token");
        let bots: Arc<BotWatch> = self.links.bots_now();
        if let Some(was) = lock(&self.bot).take() {
            bots.unwatch(&was);
        }
        let Some(name) = name else {
            if let Some(w) = self.watcher()
                && self.following().is_some()
            {
                self.hub().follow(w, None, i64::from(t.group));
                *lock(&self.following) = None;
            }
            return;
        };
        if !may_watch(&t, &name) {
            self.denied(&name);
            return;
        }
        let viewer: Arc<dyn bot_watch::Viewer> = Arc::new(Weakly(self.me.clone()));
        let Some(w) = bots.watch(viewer, t.login.as_deref().unwrap_or(""), &name) else {
            // `Map.of(...)` of three: the JVM's pick of order; the name first here.
            let data = Value::object(vec![
                ("name", Value::str(bot_watch::fold(&name))),
                ("denied", Value::Bool(true)),
                ("why", Value::str("too many bots watched")),
            ])
            .to_json();
            Sink::event(self, "bot", &data);
            return;
        };
        *lock(&self.bot) = Some(w);
        *lock(&self.following) = Some(name.clone());
        let watcher = match self.watcher() {
            Some(w) => w,
            None => {
                let w = self.join_nothing();
                *lock(&self.watcher) = Some(w);
                w
            }
        };
        self.hub().follow(watcher, Some(&name), i64::from(t.group));
    }

    /// The page watches its login's hosted bots of the realm, an owner's or a staff member's own
    /// ([`super::map_links::Owners`]): each `hosted` event the bots of the token's characters, all of them, sent at
    /// once and again at each change; and each running bot's status ([`BotWatch::watch_list`]), a `botStatus` event as
    /// it changes. A token of no login watches none. A deliberate deviation (design §2, D-hosted-engine).
    fn watch_hosted(&self) {
        let t = self.token().expect("a welcomed link's token");
        let was = lock(&self.hosted).take();
        if let Some(stop) = was {
            stop();
        }
        if t.login.is_none() || t.audience != Audience::Owner && t.audience != Audience::Staff {
            return;
        }
        let me = self.me.clone();
        let rows = self.links.owners_now().watch(
            t.characters.clone(),
            Arc::new(move |data: Value| {
                if let Some(l) = me.upgrade() {
                    Sink::event(l.as_ref(), "hosted", &data.to_json());
                }
            }),
        );
        let bots = self.links.bots_now();
        let viewer: Arc<dyn bot_watch::Viewer> = Arc::new(Weakly(self.me.clone()));
        let login = t.login.as_deref().expect("a login's token");
        let statuses = bots.watch_list(viewer, login, &t.characters);
        *lock(&self.hosted) = Some(Box::new(move || {
            rows();
            if let Some(w) = statuses {
                bots.unwatch(&w);
            }
        }));
    }

    /// Whether the page's follow of `name` stands under `t`: a bot's watch's as [`may_watch`] has it.
    fn may_keep(&self, t: &MapToken, name: &str) -> bool {
        if lock(&self.bot).is_some() { may_watch(t, name) } else { t.may_follow(name) }
    }

    /// INTEREST: the names of the token's characters the page draws now, at most [`INTEREST_NAMES`], each at its
    /// slot; an empty name keeps a slot free. The world's owner taps follow it at their next cleanup; a name the token
    /// does not name is none.
    fn interest_frame(&self, p: &mut In<'_>) -> Result<(), ProtocolError> {
        let n = p.uv_int(INTEREST_NAMES)?;
        let mut names = Vec::with_capacity(n as usize);
        for _ in 0..n {
            names.push(p.str(64)?);
        }
        *lock(&self.interest) = names;
        self.asked(&[self.world()]);
        Ok(())
    }

    /// TOKEN: the link's token renewed. It must be the same login's of the same audience; when what the hub sends the
    /// link changed with it (its characters, its reads), the link is seeded afresh in its new scope.
    fn renew(&self, t: MapToken) -> Result<(), ReadEnd> {
        let was = self.token().expect("a welcomed link's token");
        if t.audience != was.audience || t.login != was.login {
            return Err(ProtocolError::new(wire::SESSION_REJECTED, "a token of another login").into());
        }
        let t = Arc::new(t);
        *lock(&self.token) = Some(t.clone());
        self.refuse(&t)?;
        // A character the renewed token no longer names is controlled no more:
        // a deliberate deviation (design §2, D-map-control).
        self.control.sign_out(&|n| t.may_control(n));
        let scope = t.characters != was.characters
            || t.group != was.group
            || t.chat != was.chat
            || t.pms != was.pms
            || t.details != was.details;
        if t.characters != was.characters {
            self.asked(&[self.world()]);
        }
        let following = self.following();
        if scope && self.watcher().is_some() {
            self.rejoin()?;
        } else if let (Some(f), Some(w)) = (&following, self.watcher())
            && !self.may_keep(&t, f)
        {
            self.hub().follow(w, None, i64::from(t.group));
            self.denied(f);
            *lock(&self.following) = None;
        }
        if self.following().is_none()
            && let Some(b) = lock(&self.bot).take()
        {
            self.links.bots_now().unwatch(&b);
        }
        if lock(&self.hosted).is_some() && t.characters != was.characters {
            self.watch_hosted();
        }
        Ok(())
    }

    // ---- the writer: the connection's ----

    /// The connection has written everything queued: a link whose queue was dropped is seeded afresh, on a thread of
    /// its own, since the hub's seed is no connection task's work.
    fn drained(&self) {
        if !self.reseed.load(Ordering::SeqCst) {
            return;
        }
        {
            let mut s = lock(&self.sent);
            if !self.reseed.load(Ordering::SeqCst)
                || s.seeding
                || s.failing
                || self.dead.load(Ordering::SeqCst)
                || self.conn.queued() > 0
            {
                return;
            }
            s.seeding = true;
        }
        let me = self.me();
        link_io::blocking(move || me.seed());
    }

    /// The link seeded afresh: the streams the drop broke ended, its world's hello and seed, its owner taps' streams,
    /// a follow's records. Offers are taken again under the lock the hub publishes under, so that no frame of the
    /// world comes between the drop and the hello.
    fn seed(&self) {
        let w = self.watcher();
        let at = self.world();
        match w {
            Some(w) if at >= 0 && self.hub().has_world(at) => {
                if let Err(e) = self.hub().watch_after(w, at, || self.resume()) {
                    // The seed's virtual thread ends with the throw, its uncaught exception printed by the JVM's
                    // default handler (ThreadGroup.uncaughtException): the rest of the seed is not done.
                    eprintln!("Exception in thread \"map-link-{}-seed\" {e}", self.id);
                    return;
                }
                self.viewer.reseed();
                if let Some(t) = self.links.taps(at) {
                    t.due(&self.viewer);
                }
            }
            _ => self.resume(),
        }
        if let (Some(w), Some(f)) = (w, self.following()) {
            // The follow's records sent afresh: the changes dropped with the queue are not sent again.
            let group = self.token().map_or(-1, |t| t.group);
            self.hub().follow(w, Some(&f), i64::from(group));
        }
    }

    /// Offers taken again after a drop, the streams it broke ended.
    fn resume(&self) {
        let mut s = lock(&self.sent);
        self.reseed.store(false, Ordering::SeqCst);
        s.seeding = false;
        for slot in 0..own::SLOTS {
            if s.streams[slot] == STREAM_BROKEN {
                s.streams[slot] = STREAM_NONE;
                self.queue_ended(slot);
            }
        }
    }

    // ---- ending ----

    fn ended_by(&self, why: String) {
        let mut e = lock(&self.ended_by);
        if e.is_none() {
            *e = Some(why);
        }
    }

    /// Why it ended, the first cause named; for a test.
    pub fn ended_why(&self) -> Option<String> {
        lock(&self.ended_by).clone()
    }

    /// Ends the link with ERROR, after what waits for it, then the WebSocket's Close, as a bot link ends: the socket
    /// closed once the page answers it, or the close's wait on. No other frame of the link's follows the ERROR. Any
    /// thread.
    pub fn fail(&self, code: u64, text: &str) {
        {
            let mut s = lock(&self.sent);
            if s.failing || self.dead.load(Ordering::SeqCst) {
                return;
            }
            s.failing = true;
            self.reseed.store(false, Ordering::SeqCst);
            let e = Out::with_capacity(16 + text.len()).uv(code).str(text);
            let mut f = Out::with_capacity(e.size() + 8);
            f.frame(wire::control(wire::ERROR), &e);
            self.conn.frame(ws::binary(f.array(), &[]).into());
            // A Close, where a socket closed straight after the ERROR could lose it: a client that reads the end of
            // the stream as soon as the last message may drop that message.
            self.conn.close_with(if code == wire::STOPPING { ws::GOING_AWAY } else { ws::NORMAL });
        }
        self.ended_by(format!("ERROR {code} {text}"));
        let me = self.me.clone();
        if let Some(t) = self.transport() {
            t.schedule(Duration::from_secs(5), move || {
                if let Some(l) = me.upgrade() {
                    l.end();
                }
            });
        }
    }

    /// The socket closed for `why`.
    pub fn kill(&self, why: &str) {
        self.ended_by(why.to_string());
        self.end();
    }

    fn end(&self) {
        self.dead.store(true, Ordering::SeqCst);
        self.conn.abort();
        self.feed.end();
    }

    /// The link's session ended (§7.2): its controls ended, CONTROLLED 2, 2, a session the map started that no other
    /// link controls logged out, and the link ended with ERROR 11. A deliberate deviation (design §2, D-map-control).
    pub fn sign_out(&self, why: &str) {
        self.control.sign_out_all();
        self.fail(wire::SESSION_REJECTED, why);
    }

    /// The reader is done: the hub lets the link go, and so do the counts; its controls held as a lost link's.
    fn lost(&self) {
        self.control.lost();
        if let Some(b) = lock(&self.bot).take() {
            self.links.bots_now().unwatch(&b);
        }
        let hosted = lock(&self.hosted).take();
        if let Some(stop) = hosted {
            stop();
        }
        if let Some(w) = self.watcher() {
            self.hub().leave(w);
        }
        self.viewer.gone();
        let world = self.world();
        if let Some(t) = if world < 0 { None } else { self.links.taps(world) } {
            t.due(&self.viewer);
        }
        if !lock(&self.sent).failing {
            self.end();
        }
        self.links.lost(self);
    }
}

impl Sink for MapLink {
    fn event(&self, event: &str, data: &str) {
        let json = format!("{{\"e\":{},\"d\":{data}}}", fastrsc_map::json::quote(event));
        self.offer(message(MAP, &[MAP_EVENT], json.as_bytes()));
    }

    fn frame(&self, frame: &Arc<[u8]>) {
        let m = FRAMED.with(|last| {
            let mut last = last.borrow_mut();
            match &*last {
                Some((f, m)) if Arc::ptr_eq(f, frame) => m.clone(),
                _ => {
                    let m = message(MAP, &[MAP_FRAME], frame);
                    *last = Some((frame.clone(), m.clone()));
                    m
                }
            }
        });
        self.offer(m);
    }

    fn end(&self, code: i32, msg: &str) {
        if code == 503 {
            // The hub dropped the link's audience: the link is seeded afresh as its queue's are.
            let mut s = lock(&self.sent);
            if !s.failing && !self.dead.load(Ordering::SeqCst) {
                self.drop_queue(&mut s);
            }
            return;
        }
        self.fail(wire::STOPPING, msg);
    }
}

impl Served for MapLink {
    fn sched(&self) -> &Sched {
        &self.sched
    }

    fn serve(self: Arc<Self>) {
        Inlet::pump(&self, MAX_FRAME);
    }
}

impl Reads for MapLink {
    fn inlet(&self) -> &Inlet {
        &self.inlet
    }

    fn read(&self, r: Read) -> bool {
        match self.step(r) {
            Ok(true) => true,
            ended => {
                match ended {
                    Err(ReadEnd::Protocol(e)) => self.fail(e.code, &e.message),
                    Err(ReadEnd::Failed(e)) => self.ended_by(format!("read failed: {e}")),
                    Err(ReadEnd::Ended) | Ok(_) => {}
                }
                self.lost();
                false
            }
        }
    }

    /// HELLO and TOKEN verify a token, whose key may be asked of the store.
    fn blocks(&self, f: &Frame) -> bool {
        !self.hello_read.load(Ordering::SeqCst) || !f.data() && f.kind() == TOKEN
    }
}

/// The link's bytes as its connection reads them, counted as the transport's read.
impl Fed for MapLink {
    fn input(&self, b: &[u8]) -> bool {
        if let Some(t) = self.transport() {
            t.count_read(b.len() as u64);
        }
        let reads_on = self.inlet.push(b);
        link_io::schedule(&self.me());
        reads_on
    }

    fn input_ended(&self) {
        self.inlet.end();
        link_io::schedule(&self.me());
    }

    /// Its connection tells it of a drain itself ([`MapLink::new`]).
    fn drained(&self) {}

    fn idle(&self) -> bool {
        self.inlet.idle()
    }
}

fn staff_scope(t: &MapToken) -> ViewScope {
    let s = StaffScope::of(i64::from(t.group), t.chat, t.pms, t.details);
    if t.characters.is_empty() { s } else { ViewScope::staff(s, t.characters.iter()) }
}

/// `interest`'s names in their slots, each that `t` names; none for any other.
pub fn own_names(t: Option<&MapToken>, interest: &[String]) -> Vec<Option<String>> {
    let mine: std::collections::HashSet<String> =
        t.map(|t| t.characters.iter().map(|c| chat_line::name(c)).collect()).unwrap_or_default();
    interest.iter().map(|n| mine.contains(&chat_line::name(n)).then(|| n.clone())).collect()
}

/// Whether a page of `t` may watch the bot of `name`: one of the login's own characters, an owner's or a staff
/// member's, or one staff may follow.
pub fn may_watch(t: &MapToken, name: &str) -> bool {
    if t.may_follow(name) {
        return true;
    }
    owns(t, name)
}

/// Whether `name` is one of the characters of `t`'s login: an owner's or a staff member's own.
pub fn owns(t: &MapToken, name: &str) -> bool {
    if t.audience != Audience::Owner && t.audience != Audience::Staff || t.login.is_none() {
        return false;
    }
    let folded = chat_line::name(name);
    t.characters.iter().any(|c| chat_line::name(c) == folded)
}
