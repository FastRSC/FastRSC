//! What the bot transport's tests share: a test world's hooks, and pipes a test feeds and reads.

#![allow(dead_code)]

use fastrsc_bot_transport::session::{Kind, Opens};
use fastrsc_bot_transport::wire::{self, Frame, Out};
use fastrsc_bot_transport::{BotChannel, BotLink, BotSettings, Carrier, Fed, Hooks, Pipe, World};
use fastrsc_net::event::Connection;
use std::collections::VecDeque;
use std::io;
use std::net::IpAddr;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex, Weak};
use std::time::{Duration, Instant};

/// A session token of a login token's shape, for a transport whose hooks take every one.
pub const SESSION: &str = "Abcdefghij0123456789";

pub type Reattach = Box<dyn Fn(Arc<dyn Connection>, Box<dyn FnOnce(bool) + Send>) + Send + Sync>;

/// A test world's hooks into a bot transport: every session token a sign-in's, no certificate, no trusted proxy.
pub struct TestHooks {
    pub number: i32,
    pub config: Vec<u8>,
    pub log: Box<dyn Fn(&str) + Send + Sync>,
    pub reattach: Reattach,
}

impl TestHooks {
    /// A world whose reattaches are refused.
    pub fn new(number: i32, config: &[u8], log: impl Fn(&str) + Send + Sync + 'static) -> Arc<TestHooks> {
        Arc::new(TestHooks {
            number,
            config: config.to_vec(),
            log: Box::new(log),
            reattach: Box::new(|_, done| done(false)),
        })
    }
}

impl Hooks for TestHooks {
    fn world(&self) -> i32 {
        self.number
    }

    fn config_frame(&self) -> Vec<u8> {
        self.config.clone()
    }

    fn reattach(&self, c: Arc<dyn Connection>, done: Box<dyn FnOnce(bool) + Send>) {
        (self.reattach)(c, done);
    }

    /// Every token a session's, its user numbered by its digest's first bytes: a token a user.
    fn token_kind(&self, hash: &[u8], then: Box<dyn FnOnce(Result<Opens, String>) + Send>) {
        let user = i64::from_be_bytes(hash[..8].try_into().expect("a digest's 32 bytes")) & i64::MAX;
        then(Ok(Opens { kind: Kind::Session, user }));
    }

    /// No player to ask: the connection closed.
    fn log_out(&self, c: Arc<dyn Connection>) {
        c.close();
    }

    fn log(&self, line: &str) {
        (self.log)(line);
    }

    fn client_version(&self) -> i32 {
        10009
    }

    fn idle_ms(&self) -> i32 {
        300_000
    }

    fn map_limits(&self) -> Vec<u8> {
        Vec::new()
    }

    fn on_game_thread(&self, r: Box<dyn FnOnce() + Send>) {
        r();
    }

    fn online(&self, _hash: i64) -> Option<Arc<dyn Connection>> {
        None
    }

    fn queue(&self, _c: Arc<dyn Connection>, _f: fastrsc_net::frame::Frame) {}

    fn tls(&self) -> Option<Arc<rustls::ServerConfig>> {
        None
    }

    fn trusted_peer(&self, _peer: IpAddr) -> bool {
        false
    }
}

/// The tests' switches: on, no ports, `kib` a channel of queue, zstd `required` or off.
pub fn settings(kib: i32, compression: bool) -> BotSettings {
    BotSettings {
        enabled: true,
        queue_kib_per_player: kib,
        compression,
        upstream_web_socket: false,
        ..BotSettings::off()
    }
}

/// Lines a world logged.
#[derive(Clone, Default)]
pub struct Lines(pub Arc<Mutex<Vec<String>>>);

impl Lines {
    pub fn add(&self) -> impl Fn(&str) + Send + Sync + 'static {
        let lines = self.0.clone();
        move |line: &str| lines.lock().unwrap().push(line.to_string())
    }

    pub fn all(&self) -> Vec<String> {
        self.0.lock().unwrap().clone()
    }
}

/// Set once; a thread may wait for it.
#[derive(Default)]
pub struct Flag {
    set: Mutex<bool>,
    told: Condvar,
}

impl Flag {
    pub fn set(&self) {
        *self.set.lock().unwrap() = true;
        self.told.notify_all();
    }

    pub fn is_set(&self) -> bool {
        *self.set.lock().unwrap()
    }

    /// Whether it was set within `within`.
    pub fn wait(&self, within: Duration) -> bool {
        let deadline = Instant::now() + within;
        let mut set = self.set.lock().unwrap();
        while !*set {
            let now = Instant::now();
            if now >= deadline {
                return false;
            }
            set = self.told.wait_timeout(set, deadline - now).unwrap().0;
        }
        true
    }

    pub fn wait_for_ever(&self) {
        let mut set = self.set.lock().unwrap();
        while !*set {
            set = self.told.wait(set).unwrap();
        }
    }
}

/// Things handed from one thread to another, in order.
pub struct Queue<T> {
    items: Mutex<VecDeque<T>>,
    more: Condvar,
}

impl<T> Default for Queue<T> {
    fn default() -> Queue<T> {
        Queue { items: Mutex::new(VecDeque::new()), more: Condvar::new() }
    }
}

impl<T> Queue<T> {
    pub fn add(&self, item: T) {
        self.items.lock().unwrap().push_back(item);
        self.more.notify_all();
    }

    pub fn poll(&self) -> Option<T> {
        self.items.lock().unwrap().pop_front()
    }

    pub fn take(&self) -> T {
        let mut items = self.items.lock().unwrap();
        loop {
            if let Some(item) = items.pop_front() {
                return item;
            }
            items = self.more.wait(items).unwrap();
        }
    }

    pub fn poll_within(&self, within: Duration) -> Option<T> {
        let deadline = Instant::now() + within;
        let mut items = self.items.lock().unwrap();
        loop {
            if let Some(item) = items.pop_front() {
                return Some(item);
            }
            let now = Instant::now();
            if now >= deadline {
                return None;
            }
            items = self.more.wait_timeout(items, deadline - now).unwrap().0;
        }
    }
}

/// One link's pipe: what the test hands it to read, handed to the link, and each write the link made.
#[derive(Default)]
pub struct FakePipe {
    pub writes: Queue<Vec<u8>>,
    to: Mutex<Option<Weak<dyn Fed>>>,
    /// What was sent before the link started, an empty piece its end.
    early: Mutex<Vec<Vec<u8>>>,
    pub closed: AtomicBool,
}

impl FakePipe {
    pub fn new() -> Arc<FakePipe> {
        Arc::new(FakePipe::default())
    }

    pub fn is_closed(&self) -> bool {
        self.closed.load(Ordering::SeqCst)
    }

    pub fn next_write(&self) -> Vec<u8> {
        self.writes.poll_within(Duration::from_secs(5)).expect("a write in time")
    }

    fn link(&self) -> Option<Arc<dyn Fed>> {
        self.to.lock().unwrap().as_ref().and_then(Weak::upgrade)
    }

    /// Hands `b` to the link, an empty piece the stream's end, not waiting for it to be read.
    pub fn send(&self, b: Vec<u8>) {
        match self.link() {
            Some(l) if b.is_empty() => l.input_ended(),
            Some(l) => {
                l.input(&b);
            }
            None => self.early.lock().unwrap().push(b),
        }
    }

    /// The stream's end.
    pub fn end(&self) {
        self.send(Vec::new());
    }

    /// Whether the link had read all it was handed within `within`.
    pub fn await_idle(&self, within: Duration) -> bool {
        until(within, || self.link().is_none_or(|l| l.idle()))
    }

    /// Hands `b` to the link; true once it has read it all.
    pub fn feed(&self, b: Vec<u8>) -> bool {
        self.send(b);
        self.await_idle(Duration::from_secs(10))
    }
}

/// A link's handle on a pipe the test keeps.
pub struct Piped(pub Arc<FakePipe>);

impl Pipe for Piped {
    fn start(&self, to: Weak<dyn Fed>) {
        *self.0.to.lock().unwrap() = Some(to);
        for b in std::mem::take(&mut *self.0.early.lock().unwrap()) {
            self.0.send(b);
        }
    }

    fn write(&self, b: &[u8]) -> io::Result<()> {
        self.0.writes.add(b.to_vec());
        Ok(())
    }

    fn close(&self) {
        self.0.closed.store(true, Ordering::SeqCst);
        self.0.end();
    }
}

/// Every frame of `b`.
pub fn frames(b: &[u8]) -> Vec<Frame> {
    let mut input = b;
    let mut out = Vec::new();
    while let Some(f) = wire::read(&mut input, i32::MAX as usize).expect("whole frames") {
        out.push(f);
    }
    out
}

/// Each frame's type, a DATA frame's as none.
pub fn kinds(frames: &[Frame]) -> Vec<Option<u64>> {
    frames.iter().map(|f| (!f.data()).then(|| f.kind())).collect()
}

/// The preamble and a HELLO offering `capabilities`, with `window_log` when it offers zstd.
pub fn hello(client: &str, session: &str, capabilities: u64, window_log: u8) -> Vec<u8> {
    let mut body = Out::with_capacity(48).str(client).str(session).uv(capabilities);
    if capabilities & wire::ZSTD != 0 {
        body = body.u8(window_log);
    }
    let mut o = Out::with_capacity(64).raw(&wire::PREAMBLE);
    o.frame(wire::control(wire::HELLO), &body);
    o.array().to_vec()
}

pub fn control(kind: u64, body: Out) -> Vec<u8> {
    let mut o = Out::with_capacity(16);
    o.frame(wire::control(kind), &body);
    o.array().to_vec()
}

pub fn data(channel: i32, b: &[u8]) -> Vec<u8> {
    let mut o = Out::with_capacity(16);
    o.data(channel, b);
    o.array().to_vec()
}

/// A channel of `w` opened on `l` as `id` with `ordinal`, answered OK and joined.
pub fn open(w: &Arc<World>, l: &Arc<BotLink>, ordinal: u32, id: i32, name: &str) -> Arc<BotChannel> {
    let c = BotChannel::new(w, ordinal, l.clone(), id, name, vec![0; 32], 10010);
    l.put(id, &c);
    l.open_sent();
    c.write(vec![0x40]);
    c.joined(true);
    c
}

/// Until `done`, or `within`: whether it came.
pub fn until(within: Duration, mut done: impl FnMut() -> bool) -> bool {
    let deadline = Instant::now() + within;
    while !done() {
        if Instant::now() >= deadline {
            return false;
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    true
}
