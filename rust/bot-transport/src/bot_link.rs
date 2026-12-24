//! One bot transport link (docs/bot-transport.md §3, §12.2).

use crate::bot_channel::{BotChannel, Carrier};
use crate::bot_transport::{self, BotTransport, LinkStats, Unchecked, World, nanos};
use crate::bot_zstd::BotZstd;
use crate::session::{self, Kind};
use crate::{Locked, wire};
use fastrsc_botlink::wire::{Frame, In, Out, ProtocolError, ReadError};
use fastrsc_java::ConcurrentHashMap;
use fastrsc_net::conn::MAX_QUEUED;
use fastrsc_net::ws::{self, Handshake};
use std::collections::HashSet;
use std::io::{self, BufReader, Read};
use std::panic::{AssertUnwindSafe, catch_unwind, resume_unwind};
use std::sync::atomic::{AtomicBool, AtomicI32, AtomicI64, AtomicU32, AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, Weak};
use std::time::Duration;

/// The link's byte stream, whichever wire carries it.
pub trait Pipe: Send + Sync {
    /// Some bytes into `buf`, waiting for them; 0 at the end.
    fn read(&self, buf: &mut [u8]) -> io::Result<usize>;

    fn write(&self, b: &[u8]) -> io::Result<()>;

    /// [`Pipe::write`] of `buf[from..to]`, `buf` lent: given to `sent` once written, on any thread.
    fn write_lent(
        &self,
        buf: Vec<u8>,
        from: usize,
        to: usize,
        sent: Box<dyn FnOnce(Vec<u8>) + Send>,
    ) -> io::Result<()> {
        let wrote = self.write(&buf[from..to]);
        sent(buf);
        wrote
    }

    fn flush(&self) -> io::Result<()>;

    /// Closes at once: the peer is gone, or does not keep up.
    fn close(&self);

    /// Ends as the wire ends a link it closes in order: a WebSocket's Close of `status` (RFC 6455 §7.4.1), the socket
    /// closed once the client's answers it; TCP's socket closed at once.
    fn close_with(&self, _status: u16) {
        self.close();
    }

    /// What is written from now goes uncompressed by the wire: the link's own zstd compresses it (§7.3).
    fn stop_deflating(&self) {}
}

/// The most of a batch written as one WebSocket message: a peer's message limit is never met by a crowded tick.
pub const CHUNK: usize = 256 * 1024;
const BETWEEN_TICKS_NANOS: i64 = 5_000_000;

static IDS: AtomicU32 = AtomicU32::new(0);

/// What waits to be written of one world, or of none: its frames, when the first came, whether its flush point asked
/// for it, and how many batches of it have gone (a channel's 4 MiB is counted within one). Under the link's lock.
struct Pending {
    /// Its world; none for the link's own.
    world: Option<Arc<World>>,
    out: Out,
    first: i64,
    flush_asked: bool,
    generation: u64,
    /// Whether the writer was woken for what waits.
    woke: bool,
    /// Where WELCOME ends, in the link's own: the bytes before it go uncompressed.
    plain_until: usize,
}

impl Pending {
    fn new(world: Option<Arc<World>>) -> Pending {
        Pending {
            world,
            out: Out::with_capacity(4096),
            first: 0,
            flush_asked: false,
            generation: 0,
            woke: false,
            plain_until: 0,
        }
    }

    fn due(&self, now: i64) -> bool {
        self.out.size() > 0
            && (self.flush_asked
                || self.world.as_ref().is_none_or(|w| !w.in_tick()) && now - self.first >= BETWEEN_TICKS_NANOS)
    }

    fn of(&self, w: &Arc<World>) -> bool {
        self.world.as_ref().is_some_and(|x| Arc::ptr_eq(x, w))
    }
}

/// Which buffer: the link's own, or a world's by its slot.
#[derive(Clone, Copy, PartialEq)]
enum Which {
    Own,
    World(usize),
}

/// What the link's lock guards; the writer waits on the link's `wake`.
struct Guarded {
    /// The link's own frames: WELCOME, PING, PONG, ERROR, and OPENED refusals of no world.
    own: Pending,
    /// Each attached world's, by its slot.
    by_world: Vec<Option<Pending>>,
    spare: Out,
    seq: u64,
    /// Whether what follows WELCOME is compressed.
    zstd_on: bool,
    failing: bool,
    /// The ERROR's code, once `failing`.
    fail_code: u64,
    last_sent: i64,
}

impl Guarded {
    fn pending(&mut self, which: Which) -> &mut Pending {
        match which {
            Which::Own => &mut self.own,
            Which::World(slot) => self.by_world[slot].as_mut().expect("a world's buffer, made before it is named"),
        }
    }

    /// `w`'s buffer, made when its slot is new or held a world since detached.
    fn of(&mut self, w: &Arc<World>) -> Which {
        if w.slot >= self.by_world.len() {
            self.by_world.resize_with(w.slot + 1, || None);
        }
        if !self.by_world[w.slot].as_ref().is_some_and(|p| p.of(w)) {
            self.by_world[w.slot] = Some(Pending::new(Some(w.clone())));
        }
        Which::World(w.slot)
    }

    fn which(&mut self, w: Option<&Arc<World>>) -> Which {
        match w {
            Some(w) => self.of(w),
            None => Which::Own,
        }
    }

    /// The bytes waiting in every buffer.
    fn waiting(&self) -> u64 {
        (self.own.out.size() + self.by_world.iter().flatten().map(|p| p.out.size()).sum::<usize>()) as u64
    }

    /// Whether a world's buffer holds frames.
    fn worlds_waiting(&self) -> bool {
        self.by_world.iter().flatten().any(|p| p.out.size() > 0)
    }

    /// The buffer to write next: the link's own first, then the worlds' in slot order; none for none due. Once the
    /// link is failing, the worlds' first, as what they hold was queued before the ERROR in its own.
    fn due(&self, now: i64) -> Option<Which> {
        if self.own.due(now) && !(self.failing && self.worlds_waiting()) {
            return Some(Which::Own);
        }
        self.by_world.iter().position(|p| p.as_ref().is_some_and(|p| p.due(now))).map(Which::World)
    }

    /// How long until a buffer not yet due is due by its 5 ms, at least 1 ms; `otherwise` with none waiting.
    fn until_due(&self, now: i64, otherwise: i64) -> i64 {
        let mut least = i64::MAX;
        if self.own.out.size() > 0 {
            least = BETWEEN_TICKS_NANOS - (now - self.own.first);
        }
        for p in self.by_world.iter().flatten() {
            if p.out.size() > 0 {
                least = least.min(BETWEEN_TICKS_NANOS - (now - p.first));
            }
        }
        if least == i64::MAX { otherwise } else { least.max(1_000_000) }
    }
}

/// Called with a channel's id once the link's table has let it go by its conditional removal; for a test.
pub type Removed = Box<dyn Fn(i32) + Send + Sync>;

/// A connection's preamble and HELLO, its session token checked, then its frames demultiplexed to its channels on the
/// JVM's worlds. What it sends for a world waits in that world's buffer, written as one batch ended by BATCH at the
/// world's flush point (after its tick's update phase), or 5 ms after the world's first write between ticks (§3.7); a
/// frame of no world waits in the link's own. The worlds' game threads write into their buffers at once, under one
/// lock. With zstd granted, every byte after WELCOME is one zstd stream, compressed and flushed a batch at a time on
/// the writer's thread (§7).
pub struct BotLink {
    me: Weak<BotLink>,
    pub id: u32,
    transport: Arc<BotTransport>,
    pipe: Box<dyn Pipe>,
    pub host: String,
    pub tls: bool,
    pub web_socket: bool,
    client: Mutex<String>,
    channels: Mutex<ConcurrentHashMap<i32, Arc<BotChannel>>>,
    removed: Option<Removed>,
    opens_in_flight: AtomicI32,
    /// The ids the server has sent CLOSED for and the client has not opened again: what it still sends for one, DATA
    /// or CLOSE written before the CLOSED reached it, is dropped (§3.6).
    closed_by_server: Mutex<HashSet<i32>>,

    lock: Mutex<Guarded>,
    wake: Condvar,
    /// The window zstd was granted with, as a log.
    zstd_window_log: AtomicI32,
    last_read: AtomicI64,
    pub(crate) opened: i64,
    welcomed: AtomicBool,
    /// HELLO's session token and its SHA-256, which every channel of the link logs in with; set before WELCOME.
    session_token: Mutex<Option<String>>,
    session_hash: Mutex<Option<Vec<u8>>>,
    /// When the session token was last checked.
    pub(crate) session_checked: AtomicI64,
    /// A check of the session asked within 5 s of the last, which the transport's watch makes once they have passed.
    pub(crate) recheck_due: AtomicBool,
    /// Its session token found to open nothing: its channels being logged out before it ends.
    pub(crate) signing_out: AtomicBool,
    /// Whether the transport counted it against its host's links; a link refused at once is not.
    pub(crate) counted: AtomicBool,
    /// Which of its host's counts holds it: pending until HELLO is taken.
    pub(crate) counted_as: AtomicUsize,
    /// Whether HELLO's token is a browser token the website minted (one character's): the browser client's link.
    /// A deliberate deviation (design §2, D-browser-link).
    browser: AtomicBool,
    /// What its WebSocket upgrade said of the client; none over TCP.
    pub(crate) upgrade: Mutex<Option<Arc<Handshake>>>,

    lost: AtomicBool,
    dead: AtomicBool,
    /// The most this link has had waiting to be written, for the metrics.
    queue_peak: AtomicU64,
    /// Why the link ended, the first cause named; logged once it has.
    ended_by: Mutex<Option<String>>,
    /// The reader's and the writer's alone; read for the metrics and the end's line.
    bytes_in: AtomicU64,
    bytes_out: AtomicU64,
    /// When the write under way began, 0 for none; and when the last one ended.
    write_started: AtomicI64,
    last_written: AtomicI64,
}

/// Why the reader stopped.
enum ReadEnd {
    /// Answered with ERROR.
    Protocol(ProtocolError),
    /// A close by either side.
    Failed(String),
    /// Named already.
    Ended,
}

impl From<ProtocolError> for ReadEnd {
    fn from(e: ProtocolError) -> ReadEnd {
        ReadEnd::Protocol(e)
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

impl From<Unchecked> for ReadEnd {
    fn from(e: Unchecked) -> ReadEnd {
        match e {
            Unchecked::Protocol(e) => ReadEnd::Protocol(e),
            Unchecked::Failed(e) => ReadEnd::Failed(e),
        }
    }
}

/// Every character of `s` outside printable ASCII as `?`.
fn printable(s: &str) -> String {
    s.chars().map(|c| if (' '..='~').contains(&c) { c } else { '?' }).collect()
}

/// The link's bytes as its reader takes them, counted.
struct Counted<'a>(&'a BotLink);

impl Read for Counted<'_> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        if buf.is_empty() {
            return Ok(0);
        }
        let n = self.0.pipe.read(buf)?;
        self.0.bytes_in.fetch_add(n as u64, Ordering::SeqCst);
        self.0.transport.read_bytes.fetch_add(n as u64, Ordering::SeqCst);
        Ok(n)
    }
}

/// Tells the link lost when its reader ends, however it does.
struct Lost<'a>(&'a BotLink);

impl Drop for Lost<'_> {
    fn drop(&mut self) {
        self.0.lost();
    }
}

impl BotLink {
    pub fn new(
        transport: &Arc<BotTransport>,
        pipe: Box<dyn Pipe>,
        host: &str,
        tls: bool,
        web_socket: bool,
    ) -> Arc<BotLink> {
        BotLink::with_removed(transport, pipe, host, tls, web_socket, None)
    }

    /// With `removed` told of each channel its table lets go by a conditional removal, for a test.
    pub fn with_removed(
        transport: &Arc<BotTransport>,
        pipe: Box<dyn Pipe>,
        host: &str,
        tls: bool,
        web_socket: bool,
        removed: Option<Removed>,
    ) -> Arc<BotLink> {
        let now = nanos();
        Arc::new_cyclic(|me| BotLink {
            me: me.clone(),
            id: IDS.fetch_add(1, Ordering::SeqCst) + 1,
            transport: transport.clone(),
            pipe,
            host: host.to_string(),
            tls,
            web_socket,
            client: Mutex::new(String::new()),
            channels: Mutex::new(ConcurrentHashMap::new()),
            removed,
            opens_in_flight: AtomicI32::new(0),
            closed_by_server: Mutex::new(HashSet::new()),
            lock: Mutex::new(Guarded {
                own: Pending::new(None),
                by_world: Vec::new(),
                spare: Out::with_capacity(4096),
                seq: 0,
                zstd_on: false,
                failing: false,
                fail_code: 0,
                last_sent: now,
            }),
            wake: Condvar::new(),
            zstd_window_log: AtomicI32::new(0),
            last_read: AtomicI64::new(now),
            opened: now,
            welcomed: AtomicBool::new(false),
            session_token: Mutex::new(None),
            session_hash: Mutex::new(None),
            session_checked: AtomicI64::new(now),
            recheck_due: AtomicBool::new(false),
            signing_out: AtomicBool::new(false),
            counted: AtomicBool::new(true),
            counted_as: AtomicUsize::new(bot_transport::PENDING),
            browser: AtomicBool::new(false),
            upgrade: Mutex::new(None),
            lost: AtomicBool::new(false),
            dead: AtomicBool::new(false),
            queue_peak: AtomicU64::new(0),
            ended_by: Mutex::new(None),
            bytes_in: AtomicU64::new(0),
            bytes_out: AtomicU64::new(0),
            write_started: AtomicI64::new(0),
            last_written: AtomicI64::new(now),
        })
    }

    fn me(&self) -> Arc<BotLink> {
        self.me.upgrade().expect("a link in use is held")
    }

    pub(crate) fn carrier(&self) -> Arc<dyn Carrier> {
        self.me()
    }

    /// Its reader and its writer, a thread each.
    pub fn start(&self) {
        let (reader, writer) = (self.me(), self.me());
        let spawn = |name: String, run: Box<dyn FnOnce() + Send>| {
            std::thread::Builder::new().name(name).stack_size(256 * 1024).spawn(run).expect("a bot link's thread")
        };
        spawn(format!("bot-link-{}-read", self.id), Box::new(move || reader.read_loop()));
        spawn(format!("bot-link-{}-write", self.id), Box::new(move || writer.write_loop()));
    }

    fn locked(&self) -> MutexGuard<'_, Guarded> {
        self.lock.locked()
    }

    pub fn channels(&self) -> usize {
        self.channels.locked().len()
    }

    /// The link's channels now.
    pub fn channel_list(&self) -> Vec<Arc<BotChannel>> {
        self.channels.locked().values().cloned().collect()
    }

    pub fn queue_peak(&self) -> u64 {
        self.queue_peak.load(Ordering::SeqCst)
    }

    pub fn welcomed(&self) -> bool {
        self.welcomed.load(Ordering::SeqCst)
    }

    pub(crate) fn last_read(&self) -> i64 {
        self.last_read.load(Ordering::SeqCst)
    }

    pub(crate) fn session_hash(&self) -> Option<Vec<u8>> {
        self.session_hash.locked().clone()
    }

    pub(crate) fn session_token(&self) -> Option<String> {
        self.session_token.locked().clone()
    }

    pub(crate) fn is_browser(&self) -> bool {
        self.browser.load(Ordering::SeqCst)
    }

    /// What the metrics show of the link at `now`.
    pub fn stats(&self, now: i64) -> LinkStats {
        let started = self.write_started.load(Ordering::SeqCst);
        LinkStats {
            id: self.id,
            channels: self.channels(),
            opens_in_flight: self.opens_in_flight(),
            queue_peak: self.queue_peak(),
            bytes_in: self.bytes_in.load(Ordering::SeqCst),
            bytes_out: self.bytes_out.load(Ordering::SeqCst),
            writing_nanos: if started == 0 { 0 } else { now - started },
            since_write_nanos: now - self.last_written.load(Ordering::SeqCst),
        }
    }

    /// Names why the link ends, unless a cause already has.
    fn ended_by(&self, why: impl Into<String>) {
        self.ended_by.locked().get_or_insert_with(|| why.into());
    }

    /// What waits to be written for `w`, or of no world for none, for a test.
    pub fn pending_bytes(&self, w: Option<&Arc<World>>) -> Vec<u8> {
        let mut g = self.locked();
        let which = g.which(w);
        g.pending(which).out.array().to_vec()
    }

    /// `w` detached: what waits of it dropped.
    pub(crate) fn forget_world(&self, w: &Arc<World>) {
        let mut g = self.locked();
        if g.by_world.get(w.slot).and_then(Option::as_ref).is_some_and(|p| p.of(w)) {
            g.by_world[w.slot] = None;
        }
    }

    pub fn opens_in_flight(&self) -> i32 {
        self.opens_in_flight.load(Ordering::SeqCst)
    }

    pub fn has(&self, channel: i32) -> bool {
        self.channels.locked().contains_key(&channel)
    }

    /// Whether `c` is still one of its channels.
    pub fn holds(&self, c: &Arc<BotChannel>) -> bool {
        self.names(c.id(), c)
    }

    fn names(&self, channel: i32, c: &Arc<BotChannel>) -> bool {
        self.channels.locked().get(&channel).is_some_and(|x| Arc::ptr_eq(x, c))
    }

    /// `channel` out of the table if it still names `c`; whether it did.
    fn remove(&self, channel: i32, c: &Arc<BotChannel>) -> bool {
        let out = {
            let mut channels = self.channels.locked();
            let names = channels.get(&channel).is_some_and(|x| Arc::ptr_eq(x, c));
            if names {
                channels.remove(&channel);
            }
            names
        };
        if out && let Some(removed) = &self.removed {
            removed(channel);
        }
        out
    }

    /// Whether it has ended: its socket closed.
    pub fn dead(&self) -> bool {
        self.dead.load(Ordering::SeqCst)
    }

    /// An OPEN of `channel`: the client has its CLOSED, so what comes for the id from now on is the new channel's.
    pub(crate) fn reopened(&self, channel: i32) {
        self.closed_by_server.locked().remove(&channel);
    }

    fn closed_by_server(&self, channel: i32) -> bool {
        self.closed_by_server.locked().contains(&channel)
    }

    // ---- reading ----

    fn read_loop(&self) {
        let _lost = Lost(self);
        match self.read() {
            Err(ReadEnd::Protocol(e)) => self.fail(e.code, &e.message),
            // A close by either side; the server's names its cause first.
            Err(ReadEnd::Failed(e)) => self.ended_by(format!("read failed: {e}")),
            Err(ReadEnd::Ended) | Ok(()) => {}
        }
    }

    fn read(&self) -> Result<(), ReadEnd> {
        let mut input = BufReader::with_capacity(16 * 1024, Counted(self));
        let mut preamble = [0u8; 5];
        let mut got = 0;
        while got < 5 {
            match input.read(&mut preamble[got..]) {
                Ok(0) => break,
                Ok(n) => got += n,
                Err(e) if e.kind() == io::ErrorKind::Interrupted => {}
                Err(e) => return Err(ReadEnd::Failed(format!("java.io.IOException: {e}"))),
            }
        }
        if got < 5 {
            self.ended_by("closed by the client before its preamble");
            return Err(ReadEnd::Ended);
        }
        if preamble[..4] != wire::PREAMBLE[..4] {
            return Err(ProtocolError::new(wire::BAD_PREAMBLE, "not a bot transport link").into());
        }
        if preamble[4] != wire::PROTOCOL {
            return Err(ProtocolError::new(
                wire::UNSUPPORTED,
                format!("protocol {} is not served; {} is: update the launcher", preamble[4] as i8, wire::PROTOCOL),
            )
            .into());
        }
        let Some(hello) = wire::read(&mut input, wire::MAX_FRAME)? else {
            self.ended_by("closed by the client before its HELLO");
            return Err(ReadEnd::Ended);
        };
        if hello.data() || hello.kind() != wire::HELLO {
            return Err(ProtocolError::new(wire::PROTOCOL_ERROR, "HELLO first").into());
        }
        let mut h = In::new(&hello.payload);
        *self.client.locked() = printable(&h.str(256)?);
        let session = h.str(64)?;
        let capabilities = if h.more() { h.uv()? } else { 0 };
        let offered = capabilities & wire::ZSTD != 0;
        let mut window = 0;
        if offered {
            window = h.u8()?;
            if window < wire::MIN_WINDOW_LOG {
                return Err(ProtocolError::new(
                    wire::PROTOCOL_ERROR,
                    format!("zstd_max_window_log {window}, below zstd's least, {}", wire::MIN_WINDOW_LOG),
                )
                .into());
            }
        }
        let hash = session::digest(&session);
        let kind = if session::shaped(&session) { self.transport.session_kind(&hash)? } else { Kind::None };
        // A browser has no zstd: its link, one player's, is taken without it from anywhere, compressed by its
        // WebSocket's permessage-deflate, and is held to a cap of its own per host: a deliberate deviation (design
        // §2, D-browser-link).
        if !offered && kind != Kind::Browser && self.transport.settings.compression_required(&self.host) {
            // zstd required from any host but loopback: a deliberate deviation (design §2, D-bot-transport).
            return Err(ProtocolError::new(
                wire::COMPRESSION_REQUIRED,
                "zstd required: offer it in HELLO (capabilities bit 0 and zstd_max_window_log); only a link from \
                 loopback may go uncompressed",
            )
            .into());
        }
        if kind == Kind::None {
            return Err(ProtocolError::new(
                wire::SESSION_REJECTED,
                "the session token is unknown, lapsed or revoked: sign in again",
            )
            .into());
        }
        let browser = kind == Kind::Browser;
        self.browser.store(browser, Ordering::SeqCst);
        if !self.transport.admit(self, browser) {
            return Err(ProtocolError::new(
                wire::TOO_MANY,
                if browser {
                    "too many browser links from your address"
                } else {
                    "too many links from your address: open your bots as channels of one link per JVM"
                },
            )
            .into());
        }
        *self.session_token.locked() = Some(session);
        *self.session_hash.locked() = Some(hash);
        self.session_checked.store(nanos(), Ordering::SeqCst);
        let zstd = offered && self.transport.settings.compression;
        if zstd {
            self.pipe.stop_deflating();
        }
        self.welcome(if zstd { i32::from(window.min(wire::MAX_WINDOW_LOG)) } else { 0 });
        loop {
            let Some(f) = wire::read(&mut input, wire::MAX_FRAME)? else {
                self.ended_by("closed by the client");
                return Err(ReadEnd::Ended);
            };
            self.last_read.store(nanos(), Ordering::SeqCst);
            self.frame(&f)?;
            if !f.data() && f.kind() == wire::ERROR {
                return Err(ReadEnd::Ended);
            }
        }
    }

    /// One frame of a welcomed link's client.
    fn frame(&self, f: &Frame) -> Result<(), ReadEnd> {
        if f.data() {
            let channel = f.channel();
            let c = self.channels.locked().get(&channel).cloned();
            if c.is_none() && self.closed_by_server(channel) {
                return Ok(());
            }
            if !c.is_some_and(|c| c.received(self, channel, &f.payload)) {
                return Err(
                    ProtocolError::new(wire::PROTOCOL_ERROR, format!("DATA on channel {channel}, not open")).into()
                );
            }
            return Ok(());
        }
        let mut p = In::new(&f.payload);
        match f.kind() {
            wire::OPEN => self.transport.open(self, &mut p)?,
            wire::CLOSE => {
                let channel = p.uv_int(i32::MAX)?;
                let c = self.channels.locked().remove(&channel);
                let Some(c) = c else {
                    if self.closed_by_server(channel) {
                        // Crossed the server's CLOSED, which answers it.
                        return Ok(());
                    }
                    return Err(ProtocolError::new(
                        wire::PROTOCOL_ERROR,
                        format!("CLOSE of channel {channel}, not open"),
                    )
                    .into());
                };
                c.detach(self, true);
                self.control(Some(&c.world), wire::CLOSED, Out::with_capacity(8).uv(channel as u64).u8(wire::ANSWER));
            }
            wire::PING => self.answer(wire::PONG, Out::with_capacity(10).uv(p.uv()?)),
            wire::BATCH => {
                let seq = p.uv()?;
                // Answered here, on the link's reader, never by a world's tick: an echo, as PONG is.
                if p.more() && p.uv()? & wire::ACK_WANTED != 0 {
                    self.answer(wire::ACK, Out::with_capacity(10).uv(seq));
                }
            }
            wire::PONG => {}
            wire::ERROR => {
                let code = p.uv()? as i64;
                self.ended_by(format!("ended by its client: ERROR {code} {}", printable(&p.str(1024)?)));
            }
            _ => {
                return Err(ProtocolError::new(
                    wire::PROTOCOL_ERROR,
                    format!("control frame {} from a client", f.kind_int()),
                )
                .into());
            }
        }
        Ok(())
    }

    /// WELCOME, uncompressed; with a `zstd_window_log` other than 0, every byte after it compressed with that window.
    fn welcome(&self, zstd_window_log: i32) {
        let s = &self.transport.settings;
        let worlds = self.transport.worlds();
        let mut w = Out::with_capacity(512)
            .uv(u64::from(wire::PROTOCOL))
            .uv(if zstd_window_log > 0 { wire::ZSTD } else { 0 })
            .str(&self.transport.realm)
            .uv(worlds.len() as u64);
        for x in &worlds {
            w = w.uv(x.number as i64 as u64);
        }
        // The JVM's worlds are one realm's, whose configs are one (docs/launcher-tunnel.md §6). The hold is the
        // activity time-out, the most a lost channel's player stays with no packet.
        let w = w
            .uv(s.max_channels as u64)
            .uv(wire::MAX_FRAME as u64)
            .uv(s.opens_in_flight as u64)
            .uv(s.heartbeat_seconds as u64)
            .uv(session::CLIENT_TIMEOUT_MS / 1000)
            .bytes(&worlds.first().map(|x| x.hooks.config_frame()).unwrap_or_default());
        self.welcomed.store(true, Ordering::SeqCst);
        self.zstd_window_log.store(zstd_window_log, Ordering::SeqCst);
        (self.transport.log)(&format!(
            "{} from {} up: {}{}",
            self.label(),
            self.host,
            self.client(),
            if zstd_window_log > 0 { ", zstd" } else { ", plain" }
        ));
        let mut g = self.locked();
        if self.dead() {
            return;
        }
        g.own.out.frame(wire::control(wire::WELCOME), &w);
        if zstd_window_log > 0 {
            g.zstd_on = true;
            g.own.plain_until = g.own.out.size();
        }
        self.queued(&mut g, Which::Own);
        g.own.flush_asked = true;
        self.wake.notify_all();
    }

    /// Whether the link's bytes after WELCOME are compressed, for a test.
    pub fn compressed(&self) -> bool {
        self.zstd_window_log.load(Ordering::SeqCst) > 0
    }

    /// Ends the link with ERROR: what was queued for it before, its worlds' frames among them, written first, then
    /// the ERROR, then the link closed; anything queued after is dropped, so the ERROR is its last frame. Any thread.
    pub fn fail(&self, code: u64, text: &str) {
        {
            let mut g = self.locked();
            if g.failing || self.dead() {
                return;
            }
            g.failing = true;
            g.fail_code = code;
            for p in g.by_world.iter_mut().flatten() {
                if p.out.size() > 0 {
                    p.flush_asked = true;
                }
            }
            let e = Out::with_capacity(64 + text.len()).uv(code).str(text);
            if g.own.out.size() == 0 {
                g.own.first = nanos();
            }
            g.own.out.frame(wire::control(wire::ERROR), &e);
            g.own.flush_asked = true;
            self.wake.notify_all();
        }
        self.ended_by(format!("ERROR {code} {text}"));
        let link = self.me();
        self.transport.timers.schedule(Duration::from_secs(5), move || link.kill());
    }

    /// The socket closed for `why`: the reader ends, and with it the link.
    pub fn kill_for(&self, why: &str) {
        self.ended_by(why);
        self.kill();
    }

    /// The socket closed: the reader ends, and with it the link.
    pub fn kill(&self) {
        self.end(None);
    }

    /// Ended in order, the wire's close saying `status`, or at once for none: the reader ends, and with it the link.
    fn end(&self, status: Option<u16>) {
        self.dead.store(true, Ordering::SeqCst);
        match status {
            None => self.pipe.close(),
            Some(status) => self.pipe.close_with(status),
        }
        let _g = self.locked();
        self.wake.notify_all();
    }

    /// The link has ended: its channels detached in id order, as every socket lost at once.
    fn lost(&self) {
        if self.lost.swap(true, Ordering::SeqCst) {
            return;
        }
        let erring = self.locked().failing;
        // A failing link closes once its writer has written the ERROR, or at fail's timer: not before.
        if !erring {
            self.kill();
        }
        let mut held: Vec<(i32, Arc<BotChannel>)> = {
            let mut channels = self.channels.locked();
            let held = channels.iter().map(|(id, c)| (*id, c.clone())).collect();
            channels.clear();
            held
        };
        held.sort_by_key(|(id, _)| *id);
        for (_, c) in &held {
            c.detach(self, false);
        }
        self.transport.link_lost(self);
        let now = nanos();
        let started = self.write_started.load(Ordering::SeqCst);
        let why = self.ended_by.locked().clone().unwrap_or_else(|| "lost".into());
        (self.transport.log)(&format!(
            "{} from {} ended after {} s: {}; {} channels, {} KiB out, {} KiB in, last write {} ms ago{}",
            self.label(),
            self.host,
            (now - self.opened) / 1_000_000_000,
            why,
            held.len(),
            self.bytes_out.load(Ordering::SeqCst) / 1024,
            self.bytes_in.load(Ordering::SeqCst) / 1024,
            (now - self.last_written.load(Ordering::SeqCst)) / 1_000_000,
            if started == 0 {
                String::new()
            } else {
                format!(", a write under way {} ms", (now - started) / 1_000_000)
            }
        ));
    }

    // ---- writing ----

    /// A control frame in `w`'s batch, or the link's own for none, in order with every frame before it there.
    pub fn control(&self, w: Option<&Arc<World>>, kind: u64, body: Out) {
        let mut g = self.locked();
        if self.dead() || g.failing {
            return;
        }
        let which = g.which(w);
        let p = g.pending(which);
        if p.out.size() == 0 {
            p.first = nanos();
        }
        p.out.frame(wire::control(kind), &body);
        self.queued(&mut g, which);
    }

    /// A control frame of the link's own, written at once after what waits there: an answer the client times.
    fn answer(&self, kind: u64, body: Out) {
        let mut g = self.locked();
        if self.dead() || g.failing {
            return;
        }
        if g.own.out.size() == 0 {
            g.own.first = nanos();
        }
        g.own.out.frame(wire::control(kind), &body);
        g.own.flush_asked = true;
        self.queued(&mut g, Which::Own);
        self.wake.notify_all();
    }

    /// `which` written to; the writer woken for its first frame. Under the lock.
    fn queued(&self, g: &mut MutexGuard<'_, Guarded>, which: Which) {
        let p = g.pending(which);
        if !p.woke {
            p.woke = true;
            self.wake.notify_all();
        }
        let waiting = g.waiting();
        self.queue_peak.fetch_max(waiting, Ordering::SeqCst);
        let bound =
            (4u64 << 20).max(self.transport.settings.queue_kib_per_player as u64 * 1024 * self.channels() as u64);
        if waiting > bound && !self.dead() {
            // A link's worth of U7's bound: the link goes, every channel as lost.
            self.ended_by(format!("{waiting} bytes queued, past {bound}: dropped"));
            self.dead.store(true, Ordering::SeqCst);
            g.own.out.reset();
            for x in g.by_world.iter_mut().flatten() {
                x.out.reset();
            }
            let link = self.me();
            std::thread::Builder::new()
                .name(format!("bot-link-{}-drop", self.id))
                .stack_size(256 * 1024)
                .spawn(move || {
                    link.pipe.close();
                    link.lost();
                })
                .expect("a bot link's thread");
        }
    }

    /// `w`'s flush point: what waits of it goes as one batch.
    pub fn flush_point(&self, w: &Arc<World>) {
        let mut g = self.locked();
        if let Some(p) = g.by_world.get_mut(w.slot).and_then(Option::as_mut)
            && p.of(w)
            && p.out.size() > 0
        {
            p.flush_asked = true;
            self.wake.notify_all();
        }
    }

    fn write_loop(&self) {
        match catch_unwind(AssertUnwindSafe(|| self.write())) {
            Ok(Ok(())) => {}
            Ok(Err(e)) => self.kill_for(&format!("write failed: {e}")),
            Err(panic) => {
                // Whatever ends the writer ends the link: a link that reads on and never writes holds its players
                // unseen.
                let what = panic
                    .downcast_ref::<&str>()
                    .map(|s| s.to_string())
                    .or_else(|| panic.downcast_ref::<String>().cloned())
                    .unwrap_or_else(|| "a panic".into());
                self.ended_by(format!("the writer failed: {what}"));
                self.end(Some(ws::INTERNAL_ERROR));
                resume_unwind(panic);
            }
        }
    }

    fn write(&self) -> io::Result<()> {
        let heartbeat = i64::from(self.transport.settings.heartbeat_seconds) * 1_000_000_000;
        let mut zstd: Option<BotZstd> = None;
        let mut compressed = Out::with_capacity(4096);
        loop {
            let (mut out, close_after, plain, fail_code) = {
                let mut g = self.locked();
                let which = loop {
                    if self.dead() {
                        return Ok(());
                    }
                    let now = nanos();
                    if let Some(which) = g.due(now) {
                        break which;
                    }
                    if g.waiting() == 0 && self.welcomed() && now - g.last_sent >= heartbeat {
                        let ping = Out::with_capacity(10).uv((now & 0x7FFF_FFFF) as u64);
                        g.own.out.frame(wire::control(wire::PING), &ping);
                        break Which::Own;
                    }
                    let wait_nanos = g.until_due(now, heartbeat - (now - g.last_sent));
                    let wait = Duration::from_millis((wait_nanos / 1_000_000).max(1) as u64);
                    g = self.wake.wait_timeout(g, wait).unwrap_or_else(std::sync::PoisonError::into_inner).0;
                };
                let batch = Out::with_capacity(10).uv(g.seq);
                g.seq += 1;
                let spare = std::mem::take(&mut g.spare);
                let zstd_on = g.zstd_on;
                // An ERROR is the link's last frame, in its own buffer.
                let close_after = g.failing && which == Which::Own;
                let fail_code = g.fail_code;
                let p = g.pending(which);
                p.out.frame(wire::control(wire::BATCH), &batch);
                let out = std::mem::replace(&mut p.out, spare);
                p.flush_asked = false;
                p.woke = false;
                p.generation += 1;
                let plain = zstd_on.then_some(p.plain_until);
                p.plain_until = 0;
                g.last_sent = nanos();
                (out, close_after, plain, fail_code)
            };
            let zstd_on = plain.is_some();
            let b = match plain {
                Some(plain) => {
                    let z = match &mut zstd {
                        Some(z) => z,
                        None => zstd.insert(BotZstd::new(
                            self.transport.settings.zstd_level,
                            self.zstd_window_log.load(Ordering::SeqCst),
                        )?),
                    };
                    compressed.reset();
                    compressed.extend(&out.array()[..plain]);
                    z.compress(&out.array()[plain..], &mut compressed)?;
                    compressed.array()
                }
                None => out.array(),
            };
            let size = b.len();
            self.write_started.store(nanos(), Ordering::SeqCst);
            if self.web_socket && size > CHUNK {
                for chunk in b.chunks(CHUNK) {
                    self.pipe.write(chunk)?;
                    self.pipe.flush()?;
                }
            } else {
                // The batch's buffer is lent to the connection, which writes it as it is, and comes back once written:
                // one buffer from the batch to the socket.
                let back: Arc<Mutex<Option<Vec<u8>>>> = Arc::default();
                let given = back.clone();
                let lent = if zstd_on { compressed.take() } else { out.take() };
                self.pipe.write_lent(
                    lent,
                    0,
                    size,
                    Box::new(move |b| *given.lock().unwrap_or_else(std::sync::PoisonError::into_inner) = Some(b)),
                )?;
                self.pipe.flush()?;
                let b = back.lock().unwrap_or_else(std::sync::PoisonError::into_inner).take();
                let b = b.map_or_else(|| Out::with_capacity(4096), Out::of);
                if zstd_on {
                    compressed = b;
                } else {
                    out = b;
                }
            }
            self.last_written.store(nanos(), Ordering::SeqCst);
            self.write_started.store(0, Ordering::SeqCst);
            self.bytes_out.fetch_add(size as u64, Ordering::SeqCst);
            self.transport.written_bytes.fetch_add(size as u64, Ordering::SeqCst);
            out.reset();
            if compressed.capacity() > 1 << 20 {
                compressed = Out::with_capacity(4096);
            }
            self.locked().spare = if out.capacity() > 1 << 20 { Out::with_capacity(4096) } else { out };
            if close_after {
                self.ended_by("its ERROR written");
                self.end(Some(if fail_code == wire::STOPPING { ws::GOING_AWAY } else { ws::NORMAL }));
                return Ok(());
            }
        }
    }
}

impl Carrier for BotLink {
    fn open_sent(&self) {
        self.opens_in_flight.fetch_add(1, Ordering::SeqCst);
    }

    fn open_answered(&self) {
        self.opens_in_flight.fetch_sub(1, Ordering::SeqCst);
    }

    fn put(&self, channel: i32, c: &Arc<BotChannel>) {
        self.channels.locked().put(channel, c.clone());
    }

    /// The channel's id free again on this link, if it still names `c`.
    fn forget(&self, channel: i32, c: &Arc<BotChannel>) {
        self.remove(channel, c);
    }

    /// The server ends channel `channel`, if it still names `c`: CLOSED with `reason`, after what was written.
    fn close_channel(&self, channel: i32, c: &Arc<BotChannel>, reason: u8) {
        if !self.names(channel, c) {
            return;
        }
        // Marked before it goes: the reader, which looks the id up without a lock, never finds it neither open nor
        // closed.
        self.closed_by_server.locked().insert(channel);
        if self.remove(channel, c) {
            self.control(Some(&c.world), wire::CLOSED, Out::with_capacity(8).uv(channel as u64).u8(reason));
        }
    }

    fn opened(&self, w: Option<&Arc<World>>, channel: i32, status: u8, code: i32, retry_after_ms: i32) {
        self.control(
            w,
            wire::OPENED,
            Out::with_capacity(16).uv(channel as u64).u8(status).u8(code as u8).uv(retry_after_ms as u64),
        );
    }

    /// `c`'s bytes as DATA on `channel`; past a socket's 4 MiB queued, the channel dropped instead. Under `c`.
    fn data(&self, c: &Arc<BotChannel>, channel: i32, b: &[u8]) {
        let mut drop = false;
        {
            let mut g = self.locked();
            if self.dead() || g.failing {
                return;
            }
            let which = g.of(&c.world);
            let p = g.pending(which);
            if p.out.size() == 0 {
                p.first = nanos();
            }
            let mut queued = c.queued.locked();
            if queued.on != self.id || queued.batch != p.generation {
                queued.on = self.id;
                queued.batch = p.generation;
                queued.bytes = 0;
            }
            queued.bytes += b.len() as u64;
            // U7's bound on one socket (the 4 MiB a socket may queue): the channel goes as a lost connection, what it
            // had waiting with it, and the link's other channels play on.
            if queued.bytes > MAX_QUEUED && self.names(channel, c) {
                // Marked before it goes, as in close_channel.
                self.closed_by_server.locked().insert(channel);
                drop = self.remove(channel, c);
            }
            if drop {
                let dropped = p.out.drop_data(channel);
                (self.transport.log)(&format!(
                    "{} from {} channel {}: {} bytes queued, past {}: dropped as lost, {} bytes with it",
                    self.label(),
                    self.host,
                    channel,
                    queued.bytes,
                    MAX_QUEUED,
                    dropped
                ));
                queued.bytes = 0;
                let closed = Out::with_capacity(8).uv(channel as u64).u8(wire::LINK_RULES);
                p.out.frame(wire::control(wire::CLOSED), &closed);
            } else {
                p.out.data(channel, b);
            }
            std::mem::drop(queued);
            self.queued(&mut g, which);
        }
        if drop {
            c.detach(self, false);
        }
    }

    /// The link as the log names it.
    fn label(&self) -> String {
        format!("{} {}", if self.is_browser() { "browser link" } else { "bot link" }, self.id)
    }

    fn host(&self) -> String {
        self.host.clone()
    }

    fn tls(&self) -> bool {
        self.tls
    }

    fn client(&self) -> String {
        self.client.locked().clone()
    }

    fn browser(&self) -> bool {
        self.is_browser()
    }

    fn upgrade(&self) -> Option<Arc<Handshake>> {
        self.upgrade.locked().clone()
    }

    /// Its session token checked again.
    fn not_yours(&self) {
        self.transport.recheck(&self.me());
    }
}
