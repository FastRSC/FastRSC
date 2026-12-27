//! One connection to a fastrsc server JVM's bot transport (bot-link's `BotLink` and `Channel`): many characters of the
//! worlds it runs as channels, signed in by one session token sent once in HELLO. A link lost is done: every channel on
//! it ends `LinkLost`; one closed ends them `Closed`. The server's bytes after WELCOME are one zstd stream when the link
//! offered zstd; this side's are never compressed.

use super::pipe::{self, Why};
use super::sync::Locked;
use super::tick::{RoundTrip, TickGrid};
use super::url::Url;
use crate::wire::{self, In, Out};
use std::collections::{BTreeMap, HashMap};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};
use tokio::sync::{Notify, Semaphore, mpsc, oneshot, watch};

/// How long without a byte from the server before the link is taken for lost.
pub const SILENCE: Duration = Duration::from_secs(45);
/// Frames held past this many bytes go at once: well within a WebSocket message the server takes.
pub const HELD_MAX: usize = 32 * 1024;
/// A deadline this near is now.
const NEAR: Duration = Duration::from_millis(2);
/// How long a frame is held with no tick period known, as bot-link holds every frame.
pub const FALLBACK_HOLD: Duration = Duration::from_millis(5);

/// When this side's frames go (docs/bot-transport.md §3.7): each as written, or held and sent together, ended by a BATCH.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Batching {
    /// Each as it is written.
    Off,
    /// At the server's next BATCH, or this long after the first held.
    Fixed(Duration),
    /// Just before the next tick of each held frame's world reads its input, from the world's tick period (`tick`) and
    /// its batches' arrivals (`tick::TickGrid`). A world not yet placed is not held; with no period known, `Fixed`'s
    /// `FALLBACK_HOLD`.
    Predicted,
}

impl Batching {
    /// `off`, `fixed` (5 ms), `fixed:<ms>` or `predicted`.
    pub fn parse(s: &str) -> Option<Batching> {
        match s.trim() {
            "off" => Some(Batching::Off),
            "fixed" => Some(Batching::Fixed(FALLBACK_HOLD)),
            "predicted" => Some(Batching::Predicted),
            other => other.strip_prefix("fixed:")?.parse().ok().map(|ms| Batching::Fixed(Duration::from_millis(ms))),
        }
    }
}

pub type Log = Arc<dyn Fn(&str) + Send + Sync>;
/// Where a raw channel's bytes go, on the link's reader, in order; an error ends the link as a frame it cannot read.
pub type Receiver = Arc<dyn Fn(&[u8]) -> Result<(), String> + Send + Sync>;

static NUMBERS: AtomicU32 = AtomicU32::new(0);

/// For the tests alone (`tests/unwind.rs`): the link's reader panics on a control frame of a kind it does not know whose
/// kind and payload this takes, as a bug would make it panic.
#[doc(hidden)]
pub static PANIC_ON: OnceLock<fn(u64, &[u8]) -> bool> = OnceLock::new();

#[derive(Clone, Debug)]
pub struct Liveness {
    pub probe: Duration,
    pub round_trip: Duration,
    pub data_silence: Duration,
    pub opened_silence: Duration,
}

impl Default for Liveness {
    fn default() -> Liveness {
        Liveness {
            probe: Duration::from_secs(5),
            round_trip: Duration::from_secs(15),
            data_silence: Duration::from_secs(15),
            opened_silence: Duration::from_secs(30),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Compression {
    Auto,
    On,
    Off,
}

#[derive(Clone)]
pub struct Options {
    pub client: String,
    pub connect_timeout: Duration,
    pub open_timeout: Duration,
    pub batching: Batching,
    /// The worlds' tick period, their realm's; None where it is not known.
    pub tick: Option<Duration>,
    pub log: Log,
    pub compression: Compression,
    pub liveness: Liveness,
    pub plaintext_anywhere: bool,
    pub wait_out_throttled: bool,
}

impl Options {
    pub fn defaults(client: &str) -> Options {
        Options {
            client: client.into(),
            connect_timeout: Duration::from_secs(15),
            open_timeout: Duration::from_secs(120),
            batching: Batching::Fixed(FALLBACK_HOLD),
            tick: None,
            log: Arc::new(|_| {}),
            compression: Compression::Auto,
            liveness: Liveness::default(),
            plaintext_anywhere: false,
            wait_out_throttled: true,
        }
    }
}

/// `Duration.toString`, as bot-link's messages give a time.
pub fn java_duration(d: Duration) -> String {
    let s = d.as_secs();
    let (h, m, s) = (s / 3600, s % 3600 / 60, s % 60);
    let mut out = String::from("PT");
    if h > 0 {
        out.push_str(&format!("{}H", h));
    }
    if m > 0 {
        out.push_str(&format!("{}M", m));
    }
    if s > 0 || (h == 0 && m == 0) {
        out.push_str(&format!("{}S", s));
    }
    out
}

#[derive(Clone, Debug)]
pub struct Welcome {
    pub protocol: i32,
    pub capabilities: i32,
    pub realm: String,
    pub worlds: Vec<i32>,
    pub max_channels: i32,
    pub max_frame: i32,
    pub opens_in_flight: i32,
    pub heartbeat_s: i32,
    pub hold_s: i32,
    pub configs: Vec<u8>,
}

/// One character to open on `world`.
#[derive(Clone, Debug)]
pub struct OpenRequest {
    pub world: i32,
    pub version: i32,
    pub username: String,
    pub uid: i64,
    pub limits: Vec<u8>,
    pub reattach_only: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Status {
    Ok,
    Refused,
    NotYours,
    BotLimit,
    Throttled,
    NotTaken,
    NoWorld,
}

impl Status {
    fn of(w: u8) -> Result<Status, String> {
        Ok(match w {
            0 => Status::Ok,
            1 => Status::Refused,
            2 => Status::NotYours,
            3 => Status::BotLimit,
            4 => Status::Throttled,
            5 => Status::NotTaken,
            6 => Status::NoWorld,
            _ => return Err(format!("unknown OPENED status {}", w)),
        })
    }
    fn name(&self) -> &'static str {
        match self {
            Status::Ok => "OK",
            Status::Refused => "REFUSED",
            Status::NotYours => "NOT_YOURS",
            Status::BotLimit => "BOT_LIMIT",
            Status::Throttled => "THROTTLED",
            Status::NotTaken => "NOT_TAKEN",
            Status::NoWorld => "NO_WORLD",
        }
    }
}

/// Why something of a link failed, as bot-link's exceptions tell it.
#[derive(Clone, Debug)]
pub enum LinkErr {
    /// An `IOException`; `refused` when a connect found nothing listening.
    Io {
        message: String,
        refused: bool,
    },
    /// The server ended the link with ERROR (`LinkError`).
    Server {
        code: i64,
        text: String,
    },
    /// An open answered with anything but OK (`OpenRefused`).
    Refused {
        username: String,
        status: Status,
        code: i32,
        retry_after_ms: i64,
    },
    ClosedByUs,
}

impl LinkErr {
    pub fn io(m: impl Into<String>) -> LinkErr {
        LinkErr::Io { message: m.into(), refused: false }
    }
    pub fn message(&self) -> String {
        match self {
            LinkErr::Io { message, .. } => message.clone(),
            LinkErr::Server { code, text } => format!("bot link error {}: {}", code, text),
            LinkErr::Refused { username, status, code, .. } => {
                format!("{}: {} (login code {})", username, status.name(), code)
            }
            LinkErr::ClosedByUs => "closed by this side".into(),
        }
    }
    /// Whether every link this side connects meets it again: a session rejected, a protocol not spoken.
    pub fn refuses_every_link(&self) -> bool {
        matches!(self, LinkErr::Server { code, .. } if *code == wire::SESSION_REJECTED as i64 || *code == wire::UNSUPPORTED as i64)
    }
    /// A connect the host refused outright.
    pub fn refused_connect(&self) -> bool {
        matches!(self, LinkErr::Io { refused: true, .. })
    }
}

impl std::fmt::Display for LinkErr {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.message())
    }
}

/// Why a channel ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum End {
    ClosedByServer,
    Closed,
    LinkRules,
    TakenOver,
    LinkLost,
}

type OnEnd = Box<dyn FnOnce(End) + Send>;

struct EndState {
    ended: Option<End>,
    callback: Option<OnEnd>,
}

/// One character on a link, from its OPENED OK on: its family's stream after the login answer, both ways.
pub struct Channel {
    link: Arc<BotLink>,
    id: i32,
    world: i32,
    username: String,
    code: i32,
    receiver: Option<Receiver>,
    inner: Mutex<(Vec<u8>, bool)>,
    end: Mutex<EndState>,
}

impl Channel {
    pub fn id(&self) -> i32 {
        self.id
    }
    pub fn world(&self) -> i32 {
        self.world
    }
    pub fn username(&self) -> &str {
        &self.username
    }
    /// The login code OPENED carried.
    pub fn code(&self) -> i32 {
        self.code
    }
    pub fn link(&self) -> &Arc<BotLink> {
        &self.link
    }
    pub fn is_ended(&self) -> bool {
        self.end.locked().ended.is_some()
    }

    /// `n` bytes for the server, with the next batch; an error once the channel has ended or was closed.
    pub fn send(self: &Arc<Self>, b: &[u8]) -> Result<(), String> {
        let ended = self.end.locked().ended;
        {
            let mut i = self.inner.locked();
            if let Some(e) = ended {
                return Err(format!("channel {} ({}) ended: {:?}", self.id, self.username, e));
            }
            if i.1 {
                return Err(format!("channel {} ({}) closed", self.id, self.username));
            }
            i.0.extend_from_slice(b);
        }
        self.link.dirty(self, b.len());
        Ok(())
    }

    /// CLOSE after what was written: the server treats it as a lost connection and holds the player.
    pub fn close(self: &Arc<Self>) {
        if self.mark_closing() {
            self.link.close_channel(self);
        }
    }

    fn mark_closing(&self) -> bool {
        let mut i = self.inner.locked();
        if i.1 {
            return false;
        }
        i.1 = true;
        true
    }

    fn take_pending(&self) -> Vec<u8> {
        std::mem::take(&mut self.inner.locked().0)
    }

    /// The server's bytes to the receiver; a panic in it closes this channel alone, as its client's leaving would.
    fn received(self: &Arc<Self>, data: &[u8]) -> Result<(), String> {
        if let Some(r) = &self.receiver {
            if !self.is_ended() && !data.is_empty() {
                let panicked = |m: String| {
                    (self.link.options.log)(&format!(
                        "bot link: channel {} ({}) closed, its receiver failed: {}",
                        self.id, self.username, m
                    ));
                    self.close();
                    self.end(End::Closed);
                };
                return super::sync::call(|| r(data), panicked).unwrap_or(Ok(()));
            }
        }
        Ok(())
    }

    fn end(&self, why: End) {
        let cb = {
            let mut e = self.end.locked();
            if e.ended.is_some() {
                return;
            }
            e.ended = Some(why);
            e.callback.take()
        };
        if let Some(cb) = cb {
            cb(why);
        }
    }

    /// `f` once the channel has ended, at once when it has.
    pub fn on_end(&self, f: OnEnd) {
        let now = {
            let mut e = self.end.locked();
            match e.ended {
                Some(w) => Some(w),
                None => {
                    e.callback = Some(f);
                    return;
                }
            }
        };
        if let Some(w) = now {
            f(w);
        }
    }
}

struct Answer {
    status: u8,
    code: u8,
    retry: u64,
    channel: Option<Arc<Channel>>,
}

enum Item {
    Bytes(Vec<u8>),
    Stop,
}

#[derive(Default)]
struct St {
    channels: BTreeMap<i32, Arc<Channel>>,
    opening: HashMap<i32, oneshot::Sender<Result<Answer, LinkErr>>>,
    opening_req: HashMap<i32, (String, Option<Receiver>, i32)>,
    open_since: HashMap<i32, Instant>,
    /// Each open's place among the link's opens in flight, until its OPENED, or its HELD: a held open waits in its
    /// world's queue, which the server no longer counts against the link's.
    in_flight: HashMap<i32, tokio::sync::OwnedSemaphorePermit>,
    ids: Vec<bool>,
    dirty: Vec<Arc<Channel>>,
    /// Bytes held in `dirty`'s channels.
    held: usize,
    /// When what is held goes.
    flush_at: Option<Instant>,
    /// Whether something held waits for the server's next BATCH, its world's ticks not known.
    unplaced: bool,
    batch_seq: u64,
    /// Each world's ticks, from its batches.
    grids: HashMap<i32, TickGrid>,
    /// DATA frames read since the server's last BATCH, by world.
    inbound: Vec<(i32, u32)>,
    rtt: RoundTrip,
    /// The batch that asked for an ACK not yet come: its number and when it went.
    timing: Option<(u64, Instant)>,
}

struct Live {
    last_received: Instant,
    last_data: Instant,
    last_opened: Instant,
    last_probe: Instant,
    probe_sent: Option<Instant>,
    probe_nonce: u64,
    bytes_received: u64,
}

pub struct BotLink {
    uri: String,
    options: Options,
    number: u32,
    started: Instant,
    st: Mutex<St>,
    sends: mpsc::UnboundedSender<Item>,
    welcome: watch::Sender<Option<Result<Welcome, LinkErr>>>,
    lost: Mutex<Option<LinkErr>>,
    lost_signal: watch::Sender<bool>,
    ending: Mutex<Option<Why>>,
    close_pipe: watch::Sender<Option<Why>>,
    writer_done: Mutex<Option<oneshot::Receiver<()>>>,
    open_slots: OnceLock<Arc<Semaphore>>,
    zstd_window_log: u8,
    live: Mutex<Live>,
    flush_wake: Notify,
}

/// `retryWaitMs`: `hint`, and up to as long again at random, the random part at most half of what the hint leaves.
pub fn retry_wait_ms(hint: i64, left: i64) -> i64 {
    let jitter = std::cmp::min(hint, (left - hint) / 2);
    hint + if jitter > 0 { (super::random_u64() % jitter as u64) as i64 } else { 0 }
}

impl BotLink {
    /// Connects to `uri`, signed in with `session`, once WELCOME is in.
    pub async fn connect(uri: &str, session: &str, options: Options) -> Result<Arc<BotLink>, LinkErr> {
        let u = Url::parse(uri).map_err(LinkErr::io)?;
        let loopback = pipe::loopback(&u).await;
        if !options.plaintext_anywhere && pipe::plaintext(&u) && !loopback {
            return Err(LinkErr::io(format!(
                "{} would carry the session token in the clear to a host off this machine: use wss:// or tls://",
                uri
            )));
        }
        let zstd = match options.compression {
            Compression::On => true,
            Compression::Off => false,
            Compression::Auto => !loopback,
        };
        let (writer, reader) = pipe::open(uri, options.connect_timeout)
            .await
            .map_err(|e| LinkErr::Io { message: e.message, refused: e.refused })?;
        let (tx, rx) = mpsc::unbounded_channel();
        let (done_tx, done_rx) = oneshot::channel();
        let link = Arc::new(BotLink::new(uri, &options, zstd, tx, done_rx));
        link.spawn(write_loop(link.clone(), writer, rx, done_tx));
        link.spawn(read_loop(link.clone(), reader));
        link.spawn(watch_loop(link.clone()));
        link.spawn(flush_loop(link.clone()));
        let mut hello = wire::preamble().to_vec();
        let mut h = Out::new().str(&options.client).str(session);
        h = if zstd { h.uv(wire::ZSTD).u8(wire::ZSTD_WINDOW_LOG) } else { h.uv(0) };
        hello.extend_from_slice(&h.control(wire::HELLO));
        let hello_sent = Instant::now();
        link.enqueue(hello);
        let welcome = {
            let mut w = link.welcome.subscribe();
            let got = tokio::time::timeout(options.connect_timeout, w.wait_for(|v| v.is_some())).await;
            match got {
                Ok(Ok(v)) => v.clone().expect("some"),
                Ok(Err(_)) => Err(LinkErr::io("the link went")),
                Err(_) => {
                    Err(LinkErr::io(format!("no WELCOME from {} in {}", uri, java_duration(options.connect_timeout))))
                }
            }
        };
        match welcome {
            Ok(w) => {
                link.st.locked().rtt.handshake(hello_sent.elapsed());
                let _ = link.open_slots.set(Arc::new(Semaphore::new(std::cmp::max(1, w.opens_in_flight) as usize)));
                (options.log)(&format!(
                    "bot link #{} to {} up: {} worlds [{}], {} channels, hold {} s, {}",
                    link.number,
                    uri,
                    w.realm,
                    w.worlds.iter().map(|x| x.to_string()).collect::<Vec<_>>().join(", "),
                    w.max_channels,
                    w.hold_s,
                    if w.capabilities as u64 & wire::ZSTD != 0 { "zstd" } else { "uncompressed" }
                ));
                Ok(link)
            }
            Err(e) => {
                link.close().await;
                Err(e)
            }
        }
    }

    fn new(
        uri: &str,
        options: &Options,
        zstd: bool,
        sends: mpsc::UnboundedSender<Item>,
        writer_done: oneshot::Receiver<()>,
    ) -> BotLink {
        let now = Instant::now();
        BotLink {
            uri: uri.to_string(),
            options: options.clone(),
            number: NUMBERS.fetch_add(1, Ordering::SeqCst) + 1,
            started: now,
            st: Mutex::new(St::default()),
            sends,
            welcome: watch::channel(None).0,
            lost: Mutex::new(None),
            lost_signal: watch::channel(false).0,
            ending: Mutex::new(None),
            close_pipe: watch::channel(None).0,
            writer_done: Mutex::new(Some(writer_done)),
            open_slots: OnceLock::new(),
            zstd_window_log: if zstd { wire::ZSTD_WINDOW_LOG } else { 0 },
            live: Mutex::new(Live {
                last_received: now,
                last_data: now,
                last_opened: now,
                last_probe: now,
                probe_sent: None,
                probe_nonce: 0,
                bytes_received: 0,
            }),
            flush_wake: Notify::new(),
        }
    }

    /// `f` on a task of its own; a panic in it loses the link, whose channels reopen on another as from any lost link.
    fn spawn(self: &Arc<Self>, f: impl std::future::Future<Output = ()> + Send + 'static) {
        let link = self.clone();
        super::sync::spawn(f, move |m| link.lose(LinkErr::io(format!("the link's task failed: {}", m)), Why::Failed));
    }

    pub fn uri(&self) -> &str {
        &self.uri
    }

    /// The WELCOME; None when none came.
    pub fn welcome(&self) -> Option<Welcome> {
        match &*self.welcome.borrow() {
            Some(Ok(w)) => Some(w.clone()),
            _ => None,
        }
    }

    pub fn alive(&self) -> bool {
        self.lost.locked().is_none()
    }

    /// The cause once the link is lost or closed.
    pub fn lost(&self) -> Option<LinkErr> {
        self.lost.locked().clone()
    }

    /// Channels open, and opens waiting for their answer.
    pub fn load(&self) -> usize {
        self.st.locked().ids.iter().filter(|x| **x).count()
    }

    /// Opens a raw channel for `r`, the server's bytes to `receiver`. A THROTTLED is waited out up to the open timeout
    /// unless the options leave it to the caller.
    pub async fn open(self: &Arc<Self>, r: &OpenRequest, receiver: Option<Receiver>) -> Result<Arc<Channel>, LinkErr> {
        let deadline = Instant::now() + self.options.open_timeout;
        let Some(slots) = self.open_slots.get().cloned() else { return Err(LinkErr::io("link not welcomed")) };
        loop {
            self.check_alive()?;
            let left = deadline.saturating_duration_since(Instant::now()).max(Duration::from_nanos(1));
            let permit = match tokio::time::timeout(left, slots.clone().acquire_owned()).await {
                Ok(Ok(p)) => p,
                _ => {
                    return Err(LinkErr::io(format!(
                        "{}: no open slot on the link in {}",
                        r.username,
                        java_duration(self.options.open_timeout)
                    )));
                }
            };
            let a = self.open_once(r, receiver.clone(), deadline, permit).await?;
            let s = Status::of(a.status).map_err(LinkErr::io)?;
            if s == Status::Ok {
                return Ok(a.channel.expect("an OK's channel"));
            }
            let refused = LinkErr::Refused {
                username: r.username.clone(),
                status: s,
                code: a.code as i32,
                retry_after_ms: a.retry as i64,
            };
            if s != Status::Throttled || !self.options.wait_out_throttled {
                return Err(refused);
            }
            let hint = std::cmp::max(50, a.retry as i64);
            let left = deadline.saturating_duration_since(Instant::now()).as_millis() as i64;
            if hint > left {
                return Err(refused);
            }
            tokio::time::sleep(Duration::from_millis(retry_wait_ms(hint, left) as u64)).await;
        }
    }

    async fn open_once(
        self: &Arc<Self>,
        r: &OpenRequest,
        receiver: Option<Receiver>,
        deadline: Instant,
        permit: tokio::sync::OwnedSemaphorePermit,
    ) -> Result<Answer, LinkErr> {
        let (tx, mut rx) = oneshot::channel();
        let id = {
            let mut st = self.st.locked();
            let id = match st.ids.iter().position(|x| !*x) {
                Some(i) => i,
                None => {
                    st.ids.push(false);
                    st.ids.len() - 1
                }
            };
            st.ids[id] = true;
            st.opening.insert(id as i32, tx);
            st.opening_req.insert(id as i32, (r.username.clone(), receiver, r.world));
            st.open_since.insert(id as i32, Instant::now());
            st.in_flight.insert(id as i32, permit);
            id as i32
        };
        if let Some(cause) = self.lost() {
            self.forget_open(id);
            return Err(cause);
        }
        let mut open = Out::new()
            .uv(id as u64)
            .uv(r.world as u64)
            .uv(r.version as u64)
            .str(&r.username)
            .i64(r.uid)
            .bytes(&r.limits);
        if r.reattach_only {
            open = open.uv(wire::REATTACH_ONLY);
        }
        self.send_control(open.control(wire::OPEN), false);
        let left = deadline.saturating_duration_since(Instant::now()).max(Duration::from_nanos(1));
        let got = tokio::time::timeout(left, &mut rx).await;
        self.forget_open(id);
        let a = match got {
            Ok(Ok(Ok(a))) => a,
            Ok(Ok(Err(e))) => return Err(e),
            Ok(Err(_)) => return Err(self.lost().unwrap_or_else(|| LinkErr::io("the link went"))),
            Err(_) => match rx.try_recv() {
                Ok(Ok(a)) => a,
                Ok(Err(e)) => return Err(e),
                Err(_) => {
                    return Err(LinkErr::io(format!(
                        "{}: no OPENED in {}",
                        r.username,
                        java_duration(self.options.open_timeout)
                    )));
                }
            },
        };
        if a.status != 0 {
            self.free(id);
        }
        Ok(a)
    }

    fn forget_open(&self, id: i32) {
        let mut st = self.st.locked();
        st.opening.remove(&id);
        st.opening_req.remove(&id);
        st.open_since.remove(&id);
        st.in_flight.remove(&id);
    }

    fn check_alive(&self) -> Result<(), LinkErr> {
        match self.lost() {
            Some(e) => Err(e),
            None => Ok(()),
        }
    }

    fn free(&self, id: i32) {
        let mut st = self.st.locked();
        if let Some(x) = st.ids.get_mut(id as usize) {
            *x = false;
        }
    }

    fn close_channel(&self, c: &Channel) {
        if c.is_ended() || !self.alive() {
            return;
        }
        self.send_control(Out::new().uv(c.id as u64).control(wire::CLOSE), true);
    }

    /// `c` has `n` more bytes to send: they go when the batching says, with whatever else is held then.
    fn dirty(self: &Arc<Self>, c: &Arc<Channel>, n: usize) {
        let now = Instant::now();
        let mut st = self.st.locked();
        if !st.dirty.iter().any(|d| Arc::ptr_eq(d, c)) {
            st.dirty.push(c.clone());
        }
        st.held += n;
        if st.held >= HELD_MAX {
            let b = self.drain_dirty(&mut st, true);
            self.enqueue(b);
            return;
        }
        let (at, placed) = self.flush_time(&st, c.world, now);
        if !placed {
            st.unplaced = true;
        }
        if st.flush_at.map(|f| at < f).unwrap_or(true) {
            st.flush_at = Some(at);
            self.flush_wake.notify_one();
        }
    }

    /// When a frame for `world` written at `now` goes, and whether its world's ticks placed it.
    fn flush_time(&self, st: &St, world: i32, now: Instant) -> (Instant, bool) {
        match self.options.batching {
            Batching::Off => (now, true),
            Batching::Fixed(d) => (now + d, false),
            Batching::Predicted if self.options.tick.is_none() => (now + FALLBACK_HOLD, false),
            // A world whose first few batches have not come yet is not held.
            Batching::Predicted if self.options.tick.is_some_and(|p| st.rtt.unsteady(p)) => (now, true),
            Batching::Predicted => match st.grids.get(&world).and_then(|g| g.send_by(st.rtt.round_trip())) {
                Some(by) if by > now + NEAR => (by, true),
                _ => (now, true),
            },
        }
    }

    /// What is held, if its time has come.
    fn flush_due(&self) {
        let mut st = self.st.locked();
        if st.flush_at.map(|f| f <= Instant::now()).unwrap_or(false) {
            let b = self.drain_dirty(&mut st, true);
            self.enqueue(b);
        }
    }

    /// A control frame now: after what is held where `drain` (a CLOSE after its channel's DATA), alone otherwise.
    fn send_control(&self, frame: Vec<u8>, drain: bool) {
        let mut st = self.st.locked();
        let mut b = if drain { self.drain_dirty(&mut st, true) } else { Vec::new() };
        b.extend_from_slice(&frame);
        self.enqueue(b);
    }

    /// The server's BATCH came at `now`: each world whose tick it ended placed by it, and what is held sent unless
    /// every held frame's world is placed (each then goes before its world's next tick reads).
    fn server_batch(&self, now: Instant) {
        let mut st = self.st.locked();
        let inbound = std::mem::take(&mut st.inbound);
        if let Some(period) = self.options.tick {
            for (world, frames) in inbound {
                // A tick's batch writes to every channel of its world; a login's answer or a logout between ticks to one.
                let channels = st.channels.values().filter(|c| c.world == world).count();
                if (frames as usize) * 2 >= channels {
                    st.grids.entry(world).or_insert_with(|| TickGrid::new(period, now)).observe(now);
                }
            }
        }
        if self.options.batching != Batching::Predicted || st.unplaced {
            let b = self.drain_dirty(&mut st, true);
            self.enqueue(b);
        }
    }

    fn drain_dirty(&self, st: &mut St, batch: bool) -> Vec<u8> {
        st.flush_at = None;
        st.held = 0;
        st.unplaced = false;
        let mut b = Vec::new();
        let mut any = false;
        let max = self.max_frame();
        for c in std::mem::take(&mut st.dirty) {
            let data = c.take_pending();
            if c.is_ended() {
                continue;
            }
            for chunk in data.chunks(max) {
                b.extend_from_slice(&wire::frame(wire::data_head(c.id), chunk));
                any = true;
            }
        }
        if any && batch {
            let seq = st.batch_seq;
            st.batch_seq += 1;
            // While no ACK is out, the batch asks for one, which times its round trip, a full uplink's queue included.
            if st.timing.is_none() {
                st.timing = Some((seq, Instant::now()));
                b.extend_from_slice(&Out::new().uv(seq).uv(wire::ACK_WANTED).control(wire::BATCH));
            } else {
                b.extend_from_slice(&Out::new().uv(seq).control(wire::BATCH));
            }
        }
        b
    }

    fn max_frame(&self) -> usize {
        match self.welcome() {
            Some(w) => std::cmp::min(wire::MAX_FRAME, std::cmp::max(1, w.max_frame) as usize),
            None => wire::MAX_FRAME,
        }
    }

    fn enqueue(&self, bytes: Vec<u8>) {
        if !bytes.is_empty() && self.alive() {
            let _ = self.sends.send(Item::Bytes(bytes));
        }
    }

    /// The watch's check at `now`: lost when silent or broken.
    fn watch(&self, now: Instant) {
        let l = self.options.liveness.clone();
        let (silent, sent, last_data, last_opened, last_probe, nonce) = {
            let v = self.live.locked();
            (
                now.duration_since(v.last_received) > SILENCE,
                v.probe_sent,
                v.last_data,
                v.last_opened,
                v.last_probe,
                v.probe_nonce,
            )
        };
        if silent {
            self.lose(LinkErr::io(format!("nothing from the server in {} s", SILENCE.as_secs())), Why::Failed);
            return;
        }
        let Some(w) = self.welcome() else { return };
        if let Some(sent) = sent {
            if now.duration_since(sent) > l.round_trip {
                self.lose(LinkErr::io(format!("no PONG in {} s", l.round_trip.as_secs())), Why::Failed);
                return;
            }
        }
        let (channels, waiting): (usize, Vec<Instant>) = {
            let st = self.st.locked();
            (st.channels.len(), st.open_since.values().copied().collect())
        };
        if channels > 0 && now.duration_since(last_data) > l.data_silence {
            self.lose(
                LinkErr::io(format!("no DATA on any of {} channels in {} s", channels, l.data_silence.as_secs())),
                Why::Failed,
            );
            return;
        }
        if channels == 0 && now.duration_since(last_opened) > l.opened_silence {
            if waiting.iter().any(|since| now.duration_since(*since) > l.opened_silence) {
                self.lose(
                    LinkErr::io(format!(
                        "no OPENED in {} s, {} opens waiting",
                        l.opened_silence.as_secs(),
                        waiting.len()
                    )),
                    Why::Failed,
                );
                return;
            }
        }
        let every = std::cmp::min(l.probe, Duration::from_secs(std::cmp::max(1, w.heartbeat_s) as u64));
        if sent.is_none() && now.duration_since(last_probe) >= every {
            let n = nonce + 1;
            {
                let mut v = self.live.locked();
                v.probe_nonce = n;
                v.probe_sent = Some(now);
                v.last_probe = now;
            }
            self.send_control(Out::new().uv(n).control(wire::PING), false);
        }
    }

    /// One frame of the server's; `zstd_on` while its bytes are the zstd stream's, `fresh` the stream WELCOME grants.
    fn frame(
        self: &Arc<Self>,
        f: wire::Frame,
        zstd_on: bool,
        fresh: &mut Option<ZstdIn>,
        reader: &mut wire::Reader,
    ) -> Result<(), LinkErr> {
        fn proto(m: impl Into<String>) -> LinkErr {
            LinkErr::io(m)
        }
        if f.data() {
            self.live.locked().last_data = Instant::now();
            let c = {
                let mut st = self.st.locked();
                let c = st.channels.get(&f.channel()).cloned();
                if let Some(c) = &c {
                    match st.inbound.iter_mut().find(|(w, _)| *w == c.world) {
                        Some(t) => t.1 += 1,
                        None => st.inbound.push((c.world, 1)),
                    }
                }
                c
            };
            if let Some(c) = c {
                c.received(&f.payload).map_err(proto)?;
            }
            return Ok(());
        }
        let mut i = In::new(&f.payload);
        match f.kind() {
            wire::WELCOME => {
                let protocol = i.uv_int(i32::MAX).map_err(proto)?;
                let capabilities = i.uv_int(i32::MAX).map_err(proto)?;
                let realm = i.str(i32::MAX).map_err(proto)?;
                let count = i.uv_int(i32::MAX).map_err(proto)?;
                if count as usize > f.payload.len() {
                    return Err(proto(format!("WELCOME names {} worlds", count)));
                }
                let mut worlds = Vec::new();
                for _ in 0..count {
                    worlds.push(i.uv_int(i32::MAX).map_err(proto)?);
                }
                let w = Welcome {
                    protocol,
                    capabilities,
                    realm,
                    worlds,
                    max_channels: i.uv_int(i32::MAX).map_err(proto)?,
                    max_frame: i.uv_int(i32::MAX).map_err(proto)?,
                    opens_in_flight: i.uv_int(i32::MAX).map_err(proto)?,
                    heartbeat_s: i.uv_int(i32::MAX).map_err(proto)?,
                    hold_s: i.uv_int(i32::MAX).map_err(proto)?,
                    configs: i.bytes(i32::MAX).map_err(proto)?,
                };
                if w.capabilities as u64 & wire::ZSTD != 0 {
                    if zstd_on || fresh.is_some() {
                        return Err(proto("a second WELCOME".to_string()));
                    }
                    if self.zstd_window_log == 0 {
                        return Err(proto("zstd granted, not offered".to_string()));
                    }
                    *fresh = Some(ZstdIn::new(self.zstd_window_log).map_err(proto)?);
                    reader.pause();
                }
                self.welcome.send_modify(|v| {
                    if v.is_none() {
                        *v = Some(Ok(w));
                    }
                });
            }
            wire::OPENED => {
                let id = i.uv_int(i32::MAX).map_err(proto)?;
                let status = i.u8().map_err(proto)?;
                let code = i.u8().map_err(proto)?;
                let retry = i.uv().map_err(proto)?;
                let now = Instant::now();
                self.live.locked().last_opened = now;
                let mut c = None;
                let sender = {
                    let mut st = self.st.locked();
                    if status == 0 {
                        let (username, receiver, world) = match st.opening_req.get(&id) {
                            Some((u, r, w)) => (u.clone(), r.clone(), *w),
                            None => ("?".to_string(), None, 0),
                        };
                        let ch = Arc::new(Channel {
                            link: self.clone(),
                            id,
                            world,
                            username,
                            code: code as i32,
                            receiver,
                            inner: Mutex::new((Vec::new(), false)),
                            end: Mutex::new(EndState { ended: None, callback: None }),
                        });
                        if st.channels.is_empty() {
                            self.live.locked().last_data = now;
                        }
                        st.channels.insert(id, ch.clone());
                        c = Some(ch);
                    }
                    st.opening.remove(&id)
                };
                let answered = match sender {
                    Some(s) => s.send(Ok(Answer { status, code, retry, channel: c.clone() })).is_ok(),
                    None => false,
                };
                if !answered {
                    match c {
                        // An OK for an open given up on: the character is let go as a lost connection, and the server's
                        // CLOSED frees the id.
                        Some(ch) => self.close_channel(&ch),
                        None => self.free(id),
                    }
                }
            }
            wire::HELD => {
                let id = i.uv_int(i32::MAX).map_err(proto)?;
                self.st.locked().in_flight.remove(&id);
            }
            wire::CLOSED => {
                let id = i.uv_int(i32::MAX).map_err(proto)?;
                let reason = i.u8().map_err(proto)?;
                let c = self.st.locked().channels.remove(&id);
                if let Some(c) = c {
                    let why = match reason {
                        wire::ANSWER => End::Closed,
                        wire::LINK_RULES => End::LinkRules,
                        wire::TAKEN_OVER => End::TakenOver,
                        _ => End::ClosedByServer,
                    };
                    if why == End::TakenOver {
                        (self.options.log)(&format!(
                            "bot link: {} was taken over by another open of the account; not reopening it",
                            c.username
                        ));
                    }
                    c.end(why);
                }
                // After the end: no bytes of the old channel may go out on the id once it is reused.
                self.free(id);
            }
            wire::BATCH => self.server_batch(Instant::now()),
            wire::PING => {
                let n = i.uv().map_err(proto)?;
                self.send_control(Out::new().uv(n).control(wire::PONG), false);
            }
            wire::PONG => {
                let n = i.uv().map_err(proto)?;
                let sent = {
                    let mut v = self.live.locked();
                    if n == v.probe_nonce { v.probe_sent.take() } else { None }
                };
                if let Some(sent) = sent {
                    self.st.locked().rtt.sample(sent.elapsed());
                }
            }
            wire::ACK => {
                let seq = i.uv().map_err(proto)?;
                let now = Instant::now();
                let mut st = self.st.lock().expect("link");
                if let Some((asked, sent)) = st.timing {
                    if asked == seq {
                        st.timing = None;
                        st.rtt.sample_at(now, now.duration_since(sent));
                    }
                }
            }
            wire::HELLO => {}
            wire::ERROR => {
                let code = i.uv_int(i32::MAX).map_err(proto)? as i64;
                let text = i.str(i32::MAX).map_err(proto)?;
                (self.options.log)(&format!("bot link to {} ended by the server: error {}: {}", self.uri, code, text));
                return Err(LinkErr::Server { code, text });
            }
            kind => {
                if PANIC_ON.get().is_some_and(|p| p(kind, &f.payload)) {
                    panic!("a link's panic, as the test asked");
                }
            }
        }
        Ok(())
    }

    fn lose(&self, cause: LinkErr, how: Why) {
        {
            let mut e = self.ending.locked();
            if e.is_some() {
                return;
            }
            *e = Some(how);
        }
        *self.lost.locked() = Some(cause.clone());
        let _ = self.lost_signal.send(true);
        let _ = self.close_pipe.send(Some(how));
        self.welcome.send_modify(|v| {
            if v.is_none() {
                *v = Some(Err(cause.clone()));
            }
        });
        let _ = self.sends.send(Item::Stop);
        let closed = matches!(cause, LinkErr::ClosedByUs);
        let io = match &cause {
            LinkErr::ClosedByUs => cause.clone(),
            other => other.clone(),
        };
        let (open, waiting, channels_open, opens_waiting) = {
            let mut st = self.st.locked();
            let channels_open = st.channels.len();
            let opens_waiting = st.opening.len();
            let waiting: Vec<_> = st.opening.drain().map(|(_, s)| s).collect();
            let open: Vec<_> = std::mem::take(&mut st.channels).into_values().collect();
            st.ids.clear();
            st.dirty.clear();
            st.held = 0;
            st.flush_at = None;
            (open, waiting, channels_open, opens_waiting)
        };
        for s in waiting {
            let _ = s.send(Err(io.clone()));
        }
        let why = if closed { End::Closed } else { End::LinkLost };
        for c in open {
            c.end(why);
        }
        if !closed {
            let (up, kib) = {
                let v = self.live.locked();
                (self.started.elapsed().as_secs(), v.bytes_received / 1024)
            };
            (self.options.log)(&format!(
                "bot link #{} to {} lost after {} s ({} channels, {} opens waiting, {} KiB in): {}",
                self.number,
                self.uri,
                up,
                channels_open,
                opens_waiting,
                kib,
                cause.message()
            ));
        }
    }

    /// Ends the link as a client's leaving would: what was written goes, then a CLOSE for each open channel, and the link
    /// closes without waiting for the answers.
    pub async fn close(&self) {
        {
            let mut st = self.st.locked();
            let mut b = self.drain_dirty(&mut st, true);
            if self.alive() {
                let open: Vec<Arc<Channel>> = st.channels.values().cloned().collect();
                for c in open {
                    if c.mark_closing() {
                        b.extend_from_slice(&Out::new().uv(c.id as u64).control(wire::CLOSE));
                    }
                }
            }
            self.enqueue(b);
        }
        let _ = self.sends.send(Item::Stop);
        let done = self.writer_done.locked().take();
        if let Some(d) = done {
            let _ = tokio::time::timeout(Duration::from_secs(1), d).await;
        }
        self.lose(LinkErr::ClosedByUs, Why::Done);
    }
}

async fn write_loop(
    link: Arc<BotLink>,
    mut w: pipe::Writer,
    mut rx: mpsc::UnboundedReceiver<Item>,
    done: oneshot::Sender<()>,
) {
    let mut closing = link.close_pipe.subscribe();
    loop {
        let item = tokio::select! {
            biased;
            _ = closing.wait_for(|w| *w == Some(Why::Failed)) => break,
            item = rx.recv() => item,
        };
        match item {
            Some(Item::Bytes(mut b)) => {
                if !link.alive() {
                    break;
                }
                // What else is queued goes in the same write.
                let mut stop = false;
                while b.len() < HELD_MAX {
                    match rx.try_recv() {
                        Ok(Item::Bytes(more)) => b.extend_from_slice(&more),
                        Ok(Item::Stop) => {
                            stop = true;
                            break;
                        }
                        Err(_) => break,
                    }
                }
                let r = tokio::select! {
                    biased;
                    _ = closing.wait_for(|w| *w == Some(Why::Failed)) => break,
                    r = w.send(&b) => r,
                };
                if let Err(e) = r {
                    link.lose(LinkErr::io(e), Why::Failed);
                    break;
                }
                if stop {
                    break;
                }
            }
            Some(Item::Stop) | None => break,
        }
    }
    let _ = done.send(());
    let why = match closing.wait_for(|w| w.is_some()).await {
        Ok(w) => w.expect("some"),
        Err(_) => Why::Failed,
    };
    if why != Why::Failed {
        w.close(why).await;
        tokio::time::sleep(pipe::CLOSE_WAIT).await;
    }
}

async fn read_loop(link: Arc<BotLink>, mut r: pipe::Reader) {
    let mut closing = link.close_pipe.subscribe();
    let mut buf = vec![0u8; 16384];
    let mut reader = wire::Reader::new(wire::MAX_FRAME);
    let mut zstd: Option<ZstdIn> = None;
    let mut deadline: Option<tokio::time::Instant> = None;
    loop {
        let read = tokio::select! {
            biased;
            w = closing.wait_for(|w| w.is_some()), if deadline.is_none() => {
                match w.map(|w| w.expect("some")) {
                    Ok(Why::Failed) | Err(_) => break,
                    Ok(_) => {
                        deadline = Some(tokio::time::Instant::now() + pipe::CLOSE_WAIT);
                        continue;
                    }
                }
            }
            _ = async { tokio::time::sleep_until(deadline.expect("deadline")).await }, if deadline.is_some() => break,
            read = r.read(&mut buf) => read,
        };
        match read {
            pipe::Read::Bytes(b) => {
                if deadline.is_some() || !link.alive() {
                    continue;
                }
                if let Err(e) = received(&link, &b, &mut reader, &mut zstd) {
                    if matches!(e, LinkErr::Server { .. }) {
                        link.lose(e, Why::Done);
                    } else {
                        link.send_control(
                            Out::new().uv(wire::PROTOCOL_ERROR).str(&e.message()).control(wire::ERROR),
                            true,
                        );
                        link.lose(e, Why::Protocol);
                    }
                }
            }
            pipe::Read::End(cause) => {
                let ws_text = cause.as_deref().map(|c| c.starts_with("a text message")).unwrap_or(false);
                if ws_text {
                    link.lose(LinkErr::io(cause.clone().expect("some")), Why::Protocol);
                } else {
                    link.lose(LinkErr::io(cause.unwrap_or_else(|| "the server closed the link".into())), Why::Failed);
                }
                break;
            }
        }
    }
}

fn received(
    link: &Arc<BotLink>,
    b: &[u8],
    reader: &mut wire::Reader,
    zstd: &mut Option<ZstdIn>,
) -> Result<(), LinkErr> {
    {
        let mut v = link.live.locked();
        v.last_received = Instant::now();
        v.bytes_received += b.len() as u64;
    }
    if let Some(z) = zstd.as_mut() {
        let mut fresh = None;
        return z.feed(b, &mut |d| feed_reader(link, reader, d, true, &mut fresh));
    }
    let mut fresh = None;
    feed_reader(link, reader, b, false, &mut fresh)?;
    if let Some(mut z) = fresh {
        let rest = reader.take_rest();
        let mut again = None;
        z.feed(&rest, &mut |d| feed_reader(link, reader, d, true, &mut again))?;
        *zstd = Some(z);
    }
    Ok(())
}

fn feed_reader(
    link: &Arc<BotLink>,
    reader: &mut wire::Reader,
    b: &[u8],
    zstd_on: bool,
    fresh: &mut Option<ZstdIn>,
) -> Result<(), LinkErr> {
    let mut err: Option<LinkErr> = None;
    let r = reader.feed(b, &mut |f, rd| match link.frame(f, zstd_on, fresh, rd) {
        Ok(()) => Ok(()),
        Err(e) => {
            let m = e.message();
            err = Some(e);
            Err(m)
        }
    });
    match (r, err) {
        (Ok(()), _) => Ok(()),
        (Err(_), Some(e)) => Err(e),
        (Err(m), None) => Err(LinkErr::io(m)),
    }
}

/// Sends what is held when its time comes.
async fn flush_loop(link: Arc<BotLink>) {
    let mut lost = link.lost_signal.subscribe();
    loop {
        let at = link.st.locked().flush_at;
        match at {
            Some(t) if t <= Instant::now() => link.flush_due(),
            Some(t) => tokio::select! {
                _ = lost.wait_for(|l| *l) => return,
                _ = link.flush_wake.notified() => {}
                _ = tokio::time::sleep_until(t.into()) => link.flush_due(),
            },
            None => tokio::select! {
                _ = lost.wait_for(|l| *l) => return,
                _ = link.flush_wake.notified() => {}
            },
        }
    }
}

/// The server's bytes, in `chunks`, as a link's reader takes them, on a link of no connection that offered zstd when
/// `zstd`, with an open waiting for its OPENED for each of `opens`, each channel's bytes to `receiver`; what the link
/// would send dropped. Ok at the bytes' end, else the error that ends the link. For the fuzz targets (`fuzz/`).
#[doc(hidden)]
pub fn feed_detached(chunks: &[&[u8]], zstd: bool, opens: &[i32], receiver: Option<Receiver>) -> Result<(), LinkErr> {
    let (tx, _rx) = mpsc::unbounded_channel();
    let (_done, done_rx) = oneshot::channel();
    let link = Arc::new(BotLink::new("tcp://127.0.0.1:1", &Options::defaults("fuzz"), zstd, tx, done_rx));
    let mut answers = Vec::new();
    {
        let mut st = link.st.locked();
        for &id in opens {
            let i = id as usize;
            if st.ids.len() <= i {
                st.ids.resize(i + 1, false);
            }
            st.ids[i] = true;
            let (s, r) = oneshot::channel();
            st.opening.insert(id, s);
            st.opening_req.insert(id, (format!("c{}", id), receiver.clone(), 1));
            answers.push(r);
        }
    }
    let mut reader = wire::Reader::new(wire::MAX_FRAME);
    let mut z = None;
    let mut r = Ok(());
    for c in chunks {
        if let Err(e) = received(&link, c, &mut reader, &mut z) {
            r = Err(e);
            break;
        }
    }
    link.lose(LinkErr::ClosedByUs, Why::Done);
    r
}

async fn watch_loop(link: Arc<BotLink>) {
    let mut lost = link.lost_signal.subscribe();
    let mut tick = tokio::time::interval(Duration::from_millis(200));
    tick.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
    loop {
        tokio::select! {
            _ = lost.wait_for(|l| *l) => return,
            _ = tick.tick() => link.watch(Instant::now()),
        }
    }
}

/// The server's zstd stream, decoded as its bytes arrive; its frames may ask for no more window than the link offered.
pub struct ZstdIn {
    d: zstd::stream::raw::Decoder<'static>,
    out: Vec<u8>,
}

impl ZstdIn {
    pub const CHUNK: usize = 64 * 1024;

    fn new(window_log: u8) -> Result<ZstdIn, String> {
        use zstd::stream::raw::{DParameter, Decoder};
        let mut d = Decoder::new().map_err(|e| e.to_string())?;
        d.set_parameter(DParameter::WindowLogMax(window_log as u32)).map_err(|e| e.to_string())?;
        Ok(ZstdIn { d, out: vec![0u8; Self::CHUNK] })
    }

    fn feed(&mut self, b: &[u8], sink: &mut dyn FnMut(&[u8]) -> Result<(), LinkErr>) -> Result<(), LinkErr> {
        use zstd::stream::raw::{InBuffer, Operation, OutBuffer};
        let mut input = InBuffer::around(b);
        let mut ended;
        loop {
            let before = input.pos();
            let (hint, got) = {
                let mut out = OutBuffer::around(&mut self.out[..]);
                let hint = self.d.run(&mut input, &mut out).map_err(|e| LinkErr::io(e.to_string()))?;
                (hint, out.pos())
            };
            ended = hint == 0;
            if got > 0 {
                let chunk = self.out[..got].to_vec();
                sink(&chunk)?;
            }
            if (got < Self::CHUNK && input.pos() == b.len()) || (got == 0 && input.pos() == before) {
                break;
            }
        }
        if ended {
            return Err(LinkErr::io("the server's zstd stream ended; it never ends while the link runs"));
        }
        Ok(())
    }
}
