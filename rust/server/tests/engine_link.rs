//! The hosted engine's link over a world with no game behind it, against the Java server's EngineLinkTest.java: its
//! frames each way, its seats' logins, records and closes, held to the same bytes, counts and messages, and to the
//! vectors of `engine-link-vectors.txt`, the Java test resource, read in place.
//! A deliberate deviation (design §2, D-hosted-engine).
//!
//! Java's `EngineWorld.Hooks` is two here: the world's own ([`Hooks`]), given at its attach, and what a tick's end asks
//! of the game ([`TickHooks`]), given to each `tick_end`, each seat named by its accept ordinal. The Java test's hooks
//! tell a seat by its engine's number, which a seat's state holds under the world's lock: each tick's hooks take the
//! numbers of the seats as they stand before it.

#![cfg(feature = "host")]
#![forbid(unsafe_code)]

use fastrsc_bot_transport::bot_transport::BotTransport;
use fastrsc_engine_link::wire;
use fastrsc_net::event::{Connection, NetEvent, Sink};
use fastrsc_server::Fault;
use fastrsc_server::login::message_digest;
use fastrsc_server::net::bot_watch::{self, Viewer};
use fastrsc_server::net::engine_frames::{self as ef, FromServer, In, Out, ToServer};
use fastrsc_server::net::engine_link::{EngineLink, Peer};
use fastrsc_server::net::engine_links::{EngineLinks, Status, Wanted};
use fastrsc_server::net::engine_world::{self, EngineWorld, Hooks};
use fastrsc_server::net::hosted_engine::TickHooks;
use fastrsc_server::net::hosted_seat::HostedSeat;
use fastrsc_server::persist::hosted_memory::{self, Kept, Loaded, Source, User};
use fastrsc_server::protocol::codecs::Framing;
use fastrsc_server::protocol::decoder::Decoder;
use fastrsc_server::protocol::hosted_decoder;
use fastrsc_server::protocol::hosted_generator::{self as hg, HostedGenerator};
use fastrsc_server::protocol::inbound::{self, Inbound, Op, Point};
use fastrsc_server::protocol::outbound::{self as ob, Outbound, Shown};
use fastrsc_server::protocol::outbox::Outbox;
use fastrsc_server::protocol::parse_context::ParseContext;
use std::collections::{HashMap, HashSet, VecDeque};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::mpsc::{Receiver, Sender, TryRecvError};
use std::sync::{Arc, Mutex};
use std::time::Duration;

type Done = Box<dyn FnOnce(Option<Loaded>) + Send>;
/// The reads of seats' memory asked for, each answered by the test, once.
type Reads = Arc<Mutex<Vec<Option<Done>>>>;

/// A body built by `f`.
fn out(f: impl FnOnce(&mut Out)) -> Out {
    let mut o = Out::new();
    f(&mut o);
    o
}

/// An OPEN's body: `name`, the token, no address, every interest.
fn open_body(name: &str) -> Out {
    out(|o| {
        o.str(name).str("Token").str("").u16(0xFF);
    })
}

/// Fields read off a body, each read that breaks the body a failure.
struct Rd<'a>(In<'a>);

impl Rd<'_> {
    fn u8(&mut self) -> i32 {
        self.0.u8().expect("a u8")
    }

    fn u16(&mut self) -> i32 {
        self.0.u16().expect("a u16")
    }

    fn u32(&mut self) -> i64 {
        self.0.u32().expect("a u32")
    }

    fn u64(&mut self) -> i64 {
        self.0.u64().expect("a u64")
    }

    fn bytes(&mut self, n: usize) -> Vec<u8> {
        self.0.bytes(n).expect("bytes")
    }

    fn skip(&mut self, n: usize) {
        self.0.skip(n).expect("bytes to skip");
    }

    fn str(&mut self) -> String {
        self.0.str().expect("a str")
    }

    fn left(&self) -> usize {
        self.0.left()
    }
}

fn rd(b: &[u8]) -> Rd<'_> {
    Rd(In::new(b))
}

thread_local! {
    /// Whether the engine's messages reach the link as values ([`EngineLink::take`]), as from an engine in the server's
    /// process, rather than as bytes on the wire ([`EngineLink::feed`]).
    static VALUES: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    /// The engine's end of each link's wire, by the link's address.
    static ENGINES: std::cell::RefCell<HashMap<usize, wire::EngineEnd>> = std::cell::RefCell::new(HashMap::new());
}

/// Test `f` over both of the link's transports: the wire off a stream, then values in the process.
fn both(f: fn()) {
    VALUES.set(false);
    ENGINES.with_borrow_mut(HashMap::clear);
    f();
    VALUES.set(true);
    ENGINES.with_borrow_mut(HashMap::clear);
    f();
}

/// A frame the engine sent, handed to `link` as it would come: on the wire, or as its value where the test runs over
/// values and the frame reads as one (a frame that does not has no value, and comes only on the wire).
fn deliver(link: &EngineLink, kind: i32, body: &[u8], pieces: bool) {
    if VALUES.get()
        && let Ok(m) = ToServer::decode(kind as u8, body)
    {
        link.take(m);
        return;
    }
    let mut f = Vec::new();
    ENGINES.with_borrow_mut(|e| {
        e.entry(link as *const EngineLink as usize)
            .or_default()
            .write(kind as u8, body, &mut f)
            .unwrap_or_else(|e| panic!("a frame of type {kind} that goes on no wire: {e}"));
    });
    if pieces {
        // In two pieces, as a stream may bring it.
        let (a, b) = f.split_at(f.len().min(3));
        link.feed(a);
        link.feed(b);
    } else {
        link.feed(&f);
    }
}

/// What the link told the engine, as the engine reads it: each value's frame read back to it, through the wire where
/// the test runs over it.
fn told(m: &FromServer, wire: &Mutex<(wire::ServerEnd, wire::EngineEnd)>, sent: &Mutex<Vec<ef::Frame>>) {
    let b = m.encode();
    assert_eq!(b.len(), m.size(), "a message's size");
    assert_eq!(FromServer::decode(b[4], &b[5..]).as_ref(), Ok(m), "a message read back from its frame");
    let mut sent = sent.lock().unwrap();
    if VALUES.get() {
        sent.push(ef::Frame { kind: i32::from(b[4]), body: b[5..].to_vec() });
        return;
    }
    let mut w = wire.lock().unwrap();
    let (server, engine) = &mut *w;
    let mut bytes = Vec::new();
    server.encode(m, &mut bytes);
    engine
        .feed(&bytes, &mut |kind, body| sent.push(ef::Frame { kind: i32::from(kind), body }))
        .unwrap_or_else(|e| panic!("the server's wire read back: {e}"));
}

struct TestPeer {
    wire: Mutex<(wire::ServerEnd, wire::EngineEnd)>,
    sent: Arc<Mutex<Vec<ef::Frame>>>,
    closed: Arc<AtomicBool>,
}

impl TestPeer {
    fn new(sent: Arc<Mutex<Vec<ef::Frame>>>, closed: Arc<AtomicBool>) -> TestPeer {
        TestPeer {
            wire: Mutex::new((wire::ServerEnd::new(wire::Trusted::grant()), wire::EngineEnd::new())),
            sent,
            closed,
        }
    }
}

impl Peer for TestPeer {
    fn send(&self, m: FromServer) {
        told(&m, &self.wire, &self.sent);
    }

    fn close(&self) {
        self.closed.store(true, Ordering::SeqCst);
    }
}

/// The world's hooks: a reattach answered at once where `reattach`, never where not.
struct WorldHooks {
    reattach: bool,
}

impl Hooks for WorldHooks {
    fn client_version(&self) -> i32 {
        10009
    }

    fn limits(&self) -> Vec<u8> {
        Vec::new()
    }

    fn reattach(&self, _seat: u32, done: Box<dyn FnOnce(bool) + Send>) {
        if self.reattach {
            done(true);
        }
    }

    fn log(&self, _line: &str) {}
}

/// A tick's hooks: where `reads`, seats 5 and 7 in the world at (130, 650), index 12, walking, and each read of a
/// seat's memory onto `reads`; where none, no seat in the world and no read.
struct Ticks {
    ids: HashMap<u32, i32>,
    reads: Option<Reads>,
    free: i64,
}

impl TickHooks for Ticks {
    fn self_of(&mut self, seat: u32, out: &mut [i32; 4]) -> bool {
        if self.reads.is_none() {
            return false;
        }
        let id = self.ids.get(&seat).copied().expect("a seat accepted");
        if id != 5 && id != 7 {
            return false;
        }
        *out = [12, 130, 650, ef::WALKING];
        true
    }

    fn hidden_npcs(&mut self, _seat: u32, _out: &mut Vec<i32>) {}

    fn check_view(&mut self, _seat: u32, _records: &mut Out) {}

    fn interests(&mut self, _seat: u32, _interests: i32) {}

    fn load_memory(&mut self, _seat: u32, done: Done) {
        if let Some(r) = &self.reads {
            r.lock().unwrap().push(Some(done));
        }
    }

    fn free_slots(&mut self) -> i64 {
        self.free
    }
}

fn seat_of(c: &Arc<dyn Connection>) -> Arc<HostedSeat> {
    c.opened().expect("a hosted seat").downcast::<HostedSeat>().expect("a hosted seat")
}

fn id(s: &HostedSeat) -> i32 {
    s.st().id
}

struct T {
    events: Arc<Mutex<Vec<NetEvent>>>,
    reads: Reads,
    sent: Arc<Mutex<Vec<ef::Frame>>>,
    peer_closed: Arc<AtomicBool>,
    ordinals: Arc<AtomicU32>,
    hub: Arc<EngineLinks>,
    world: Arc<EngineWorld>,
    link: Arc<EngineLink>,
    /// The hub's log lines.
    logged: Arc<Mutex<Vec<String>>>,
}

impl T {
    fn new() -> T {
        let events: Arc<Mutex<Vec<NetEvent>>> = Arc::default();
        let sent: Arc<Mutex<Vec<ef::Frame>>> = Arc::default();
        let peer_closed = Arc::new(AtomicBool::new(false));
        let ordinals = Arc::new(AtomicU32::new(7));
        let logged: Arc<Mutex<Vec<String>>> = Arc::default();
        let to = logged.clone();
        let hub = EngineLinks::new(Arc::new(move |line: &str| to.lock().unwrap().push(line.to_string())));
        let world = attach(&hub, &events, &ordinals, 3, 640, true);
        ENGINES.with_borrow_mut(HashMap::clear);
        let link = hub.open(wire::Trusted::grant(), Box::new(TestPeer::new(sent.clone(), peer_closed.clone())), -1, -1);
        T { events, reads: Arc::default(), sent, peer_closed, ordinals, hub, world, link, logged }
    }

    fn attach(&self, number: i32, tick_ms: i32, reattach: bool) -> Arc<EngineWorld> {
        attach(&self.hub, &self.events, &self.ordinals, number, tick_ms, reattach)
    }

    fn feed_frame(&self, kind: i32, body: &Out) {
        deliver(&self.link, kind, body.as_slice(), true);
    }

    fn feed(&self, frame: &[u8]) {
        deliver(&self.link, i32::from(frame[4]), &frame[5..], false);
    }

    fn entry(&self, kind: i32, seat: i32, body: &Out) {
        self.entry_on(3, kind, seat, body);
    }

    fn entry_on(&self, number: i32, kind: i32, seat: i32, body: &Out) {
        let b = body.as_slice();
        self.feed_frame(
            ef::COMMANDS,
            &out(|o| {
                o.u16(number).u32(1).u32(1).u8(kind).u32(i64::from(seat)).u16(b.len() as i32).bytes(b);
            }),
        );
    }

    fn entries(&self, count: i64, each: impl FnOnce(&mut Out)) {
        let mut body = out(|o| {
            o.u16(3).u32(1).u32(count);
        });
        each(&mut body);
        self.feed_frame(ef::COMMANDS, &body);
    }

    fn hello(&self) {
        self.feed_frame(
            ef::HELLO,
            &out(|o| {
                o.u16(ef::PROTOCOL);
            }),
        );
    }

    fn open(&self, seat: i32) -> Arc<HostedSeat> {
        self.hello();
        self.entry(ef::OPEN, seat, &open_body("alice"));
        self.accepted(0)
    }

    fn events_len(&self) -> usize {
        self.events.lock().unwrap().len()
    }

    /// The seat of event `i`, an accept.
    fn accepted(&self, i: usize) -> Arc<HostedSeat> {
        match &self.events.lock().unwrap()[i] {
            NetEvent::Accepted(c) => seat_of(c),
            _ => panic!("event {i} is no accept"),
        }
    }

    fn is_closed(&self, i: usize) -> bool {
        matches!(self.events.lock().unwrap()[i], NetEvent::Closed(_))
    }

    fn last_closed(&self) -> bool {
        self.is_closed(self.events_len() - 1)
    }

    fn read(&self, i: usize) -> fastrsc_net::frame::Frame {
        match &self.events.lock().unwrap()[i] {
            NetEvent::Read(_, f) => f.clone(),
            _ => panic!("event {i} is no read"),
        }
    }

    fn sent_len(&self) -> usize {
        self.sent.lock().unwrap().len()
    }

    fn sent_at(&self, i: usize) -> ef::Frame {
        self.sent.lock().unwrap()[i].clone()
    }

    fn last(&self) -> ef::Frame {
        self.sent.lock().unwrap().last().expect("a frame sent").clone()
    }

    fn first(&self) -> ef::Frame {
        self.sent_at(0)
    }

    fn peer_closed(&self) -> bool {
        self.peer_closed.load(Ordering::SeqCst)
    }

    /// The engine's numbers of the seats accepted, by ordinal, as they stand.
    fn ids(&self) -> HashMap<u32, i32> {
        let seats: Vec<Arc<HostedSeat>> = self
            .events
            .lock()
            .unwrap()
            .iter()
            .filter_map(|e| match e {
                NetEvent::Accepted(c) => Some(seat_of(c)),
                _ => None,
            })
            .collect();
        seats.iter().map(|s| (s.ordinal(), id(s))).collect()
    }

    /// Tick `tick` of `w` ends with the test's hooks.
    fn tick_of(&self, w: &Arc<EngineWorld>, tick: i32) {
        let mut hooks = Ticks { ids: self.ids(), reads: Some(self.reads.clone()), free: i64::MAX };
        w.tick_end(tick, None, &mut hooks);
    }

    fn tick(&self, tick: i32) {
        self.tick_of(&self.world, tick);
    }

    /// Tick `tick` of `w` ends with the hooks of a world with no player in it.
    fn tick_empty(&self, w: &Arc<EngineWorld>, tick: i32) {
        self.tick_free(w, tick, i64::MAX);
    }

    /// Tick `tick` of `w` ends with no player in it, `free` the slots a hosted login may take.
    fn tick_free(&self, w: &Arc<EngineWorld>, tick: i32, free: i64) {
        w.tick_end(tick, None, &mut Ticks { ids: HashMap::new(), reads: None, free });
    }

    /// The bots run (RUN) in the frames sent from the `from`th on.
    fn runs_since(&self, from: usize) -> Vec<i64> {
        let sent = self.sent.lock().unwrap().clone();
        let mut out = Vec::new();
        for f in sent[from..].iter().filter(|f| f.kind == ef::BOTS) {
            let Ok(FromServer::Bots { bots, .. }) = FromServer::decode(f.kind as u8, &f.body) else {
                panic!("a BOTS frame that reads")
            };
            for b in bots {
                if let ef::el::Wanted::Run { bot, .. } = b {
                    out.push(bot as i64);
                }
            }
        }
        out
    }

    /// The engine tells what became of bot `bot` (STATUS).
    fn told(&self, bot: i64, state: i32, end: i32, code: i32, why: &str) {
        self.entry(
            ef::STATUS,
            0,
            &out(|o| {
                o.u64(bot).u8(state).u8(end).u8(code).str(why).u16(0);
            }),
        );
    }

    /// The first of ticks `from..to` of the test's world, each with `free` slots, after which a RUN of `bot` went;
    /// none for none.
    fn woken_at(&self, bot: i64, from: i32, to: i32, free: i64) -> Option<i32> {
        (from..to).find(|&n| {
            let had = self.sent_len();
            self.tick_free(&self.world, n, free);
            self.runs_since(had).contains(&bot)
        })
    }

    fn reads_len(&self) -> usize {
        self.reads.lock().unwrap().len()
    }

    /// Read `i` answered with `m`.
    fn answer(&self, i: usize, m: Option<Loaded>) {
        let done = self.reads.lock().unwrap()[i].take().expect("a read not answered yet");
        done(m);
    }

    fn answer_last(&self, m: Option<Loaded>) {
        let n = self.reads_len();
        self.answer(n - 1, m);
    }

    /// The controls of the TICK frame last sent, `kind seat code` each.
    fn last_controls(&self) -> Vec<String> {
        let body = self.last().body;
        let mut r = rd(&body);
        r.u16();
        r.u32();
        let seats = r.u16();
        for _ in 0..seats {
            r.u32();
            r.u8();
            r.u16();
            r.u16();
            r.u16();
            let n = r.u32() as usize;
            r.skip(n);
        }
        let mut out = Vec::new();
        for _ in 0..r.u16() {
            out.push(format!("{} {} {}", r.u8(), r.u32(), r.u8()));
        }
        out
    }

    /// The records of seat `seat` in the last frame, each its kind and its fields; none where it has none.
    fn records(&self, seat: i64) -> Vec<Vec<u8>> {
        let body = self.last().body;
        let mut r = rd(&body);
        r.bytes(6);
        let n = r.u16();
        for _ in 0..n {
            let id = r.u32();
            r.bytes(7);
            let size = r.u32() as usize;
            let records = r.bytes(size);
            if id == seat {
                let mut out = Vec::new();
                let mut x = rd(&records);
                while x.left() > 0 {
                    let size = x.u16() as usize;
                    out.push(x.bytes(size - 2));
                }
                return out;
            }
        }
        Vec::new()
    }

    /// Seat `seat` opened, its login answered, and its bot's memory read as `bot` and its user's on the world as
    /// `mine`.
    fn held(&self, seat: i32, bot: Kept, mine: Kept) -> Arc<HostedSeat> {
        self.hello();
        self.entry(ef::OPEN, seat, &open_body("alice"));
        let s = self.accepted(self.events_len() - 2);
        s.write(vec![0x40]);
        s.joined(true);
        self.tick(1);
        self.answer_last(Some(Loaded { user_id: 4, bot, world: mine, user: User::NONE }));
        s
    }

    /// Seat `seat` of world `number` opened and its player in the world; the link welcomed before.
    fn in_world(&self, number: i32, seat: i32) -> Arc<HostedSeat> {
        self.entry_on(number, ef::OPEN, seat, &open_body("alice"));
        let mut s = None;
        for e in self.events.lock().unwrap().iter() {
            if let NetEvent::Accepted(c) = e
                && let Some(h) = c.opened().and_then(|o| o.downcast::<HostedSeat>().ok())
                && id(&h) == seat
            {
                s = Some(h);
            }
        }
        let s = s.expect("the seat accepted");
        s.write(vec![0x40]);
        s.joined(true);
        s
    }
}

fn attach(
    hub: &Arc<EngineLinks>,
    events: &Arc<Mutex<Vec<NetEvent>>>,
    ordinals: &Arc<AtomicU32>,
    number: i32,
    tick_ms: i32,
    reattach: bool,
) -> Arc<EngineWorld> {
    let to = events.clone();
    let sink: Sink = Arc::new(move |e| to.lock().unwrap().push(e));
    let next = ordinals.clone();
    hub.attach(
        number,
        tick_ms,
        sink,
        Box::new(move || next.fetch_add(1, Ordering::SeqCst)),
        Box::new(WorldHooks { reattach }),
    )
    .expect("a world attached")
}

/// The vectors the engine's side is held to as well (bot-lang-rs/engine's link::frames).
fn vector(name: &str) -> Vec<u8> {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../server/src/test/resources/fastrsc/server/net/engine-link-vectors.txt");
    let text = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    for line in text.split('\n') {
        if let Some(hex) = line.strip_prefix(&format!("{name}\t")) {
            return ef::unhex(hex).unwrap_or_else(|e| panic!("vector {name}: {e}"));
        }
    }
    panic!("no vector {name}");
}

/// The hosted decoder reads no parse context: each of its reads a failure.
struct NoContext;

impl ParseContext for NoContext {
    fn logged_in(&self) -> bool {
        panic!("the hosted decoder read the context")
    }

    fn duel_declinable(&self) -> bool {
        panic!("the hosted decoder read the context")
    }

    fn want_bank_notes(&self) -> bool {
        panic!("the hosted decoder read the context")
    }

    fn want_drop_x(&self) -> bool {
        panic!("the hosted decoder read the context")
    }

    fn want_equipment_tab(&self) -> bool {
        panic!("the hosted decoder read the context")
    }

    fn decrypt_rsa(&self, _block: &[u8]) -> Result<Vec<u8>, Fault> {
        panic!("the hosted decoder read the context")
    }
}

fn command(t: &T, i: usize) -> Inbound {
    let f = t.read(i);
    assert!(f.hosted);
    let f = fastrsc_server::net::Frame {
        opcode: f.opcode,
        payload: f.payload,
        length: f.length,
        joined: f.joined,
        hosted: f.hosted,
        relabel: f.relabel,
        map: f.map,
    };
    hosted_decoder::INSTANCE.decode(&f, &NoContext).expect("a command read").expect("a command's record")
}

fn login_payload(token: &str) -> Vec<u8> {
    BotTransport::login_frame(10009, "alice", token, 0, &[])[3..].to_vec()
}

#[test]
fn a_hello_is_welcomed_with_the_worlds_and_their_ticks() {
    both(a_hello_is_welcomed_with_the_worlds_and_their_ticks_on);
}

fn a_hello_is_welcomed_with_the_worlds_and_their_ticks_on() {
    let t = T::new();
    t.hello();
    assert_eq!(1, t.sent_len());
    assert_eq!(ef::WELCOME, t.first().kind);
    assert_eq!(
        out(|o| {
            o.u16(ef::PROTOCOL).u16(1).u16(3).u32(640).u32(1);
        })
        .as_slice(),
        t.first().body
    );
}

#[test]
fn an_open_logs_in_as_a_bot_channel_with_the_token_in_the_passwords_place() {
    both(an_open_logs_in_as_a_bot_channel_with_the_token_in_the_passwords_place_on);
}

fn an_open_logs_in_as_a_bot_channel_with_the_token_in_the_passwords_place_on() {
    let t = T::new();
    let s = t.open(5);
    assert_eq!(7, s.ordinal());
    assert!(s.opened().and_then(|o| o.downcast::<HostedSeat>().ok()).is_some(), "hosted");
    assert!(s.bot_channel());
    assert_eq!("0.0.0.0", s.host_address(), "no address given nor wanted: one that names no host");
    let login = t.read(1);
    assert_eq!(0, login.opcode);
    assert!(!login.joined);
    assert_eq!(login_payload("Token"), login.payload);
}

#[test]
fn the_login_answer_is_a_control_and_what_follows_the_seats_records_with_its_player() {
    both(the_login_answer_is_a_control_and_what_follows_the_seats_records_with_its_player_on);
}

fn the_login_answer_is_a_control_and_what_follows_the_seats_records_with_its_player_on() {
    let t = T::new();
    let s = t.open(5);
    s.write(vec![0x40, 0, 5, 9, 1, 2]);
    t.tick(17);
    let last = t.last();
    let mut r = rd(&last.body);
    assert_eq!(ef::TICK, last.kind);
    assert_eq!(3, r.u16());
    assert_eq!(17, r.u32());
    assert_eq!(1, r.u16());
    assert_eq!(5, r.u32());
    assert_eq!(ef::IN_WORLD | ef::WALKING, r.u8());
    assert_eq!(12, r.u16());
    assert_eq!(130, r.u16());
    assert_eq!(650, r.u16());
    let n = r.u32() as usize;
    assert_eq!(vec![0, 5, 9, 1, 2], r.bytes(n));
    assert_eq!(1, r.u16());
    assert_eq!(ef::OPENED, r.u8());
    assert_eq!(5, r.u32());
    assert_eq!(0x40, r.u8());
    assert_eq!(0, r.u8(), "no WORLD section with no feed");
    assert_eq!(0, r.left());
}

#[test]
fn a_command_is_the_seats_own_packet_once_it_is_in_the_world() {
    both(a_command_is_the_seats_own_packet_once_it_is_in_the_world_on);
}

fn a_command_is_the_seats_own_packet_once_it_is_in_the_world_on() {
    let t = T::new();
    let s = t.open(5);
    t.entry(
        ef::COMMAND,
        5,
        &out(|o| {
            o.u8(1);
        }),
    );
    assert_eq!(2, t.events_len(), "nothing before the login's answer");
    s.write(vec![0x40]);
    s.joined(true);
    t.entry(
        ef::COMMAND,
        5,
        &out(|o| {
            o.u8(2).u16(130).u16(650).u8(0);
        }),
    );
    let r = t.read(t.events_len() - 1);
    assert!(r.hosted);
    assert!(r.joined);
    assert_eq!(2, r.opcode);
    assert_eq!(vec![0, 130, 2, 138, 0], r.payload);
}

#[test]
fn a_refusal_ends_the_seat_and_the_close_after_it_tells_the_engine_nothing_more() {
    both(a_refusal_ends_the_seat_and_the_close_after_it_tells_the_engine_nothing_more_on);
}

fn a_refusal_ends_the_seat_and_the_close_after_it_tells_the_engine_nothing_more_on() {
    let t = T::new();
    let s = t.open(9);
    s.write(vec![4]);
    s.close();
    assert!(t.last_closed());
    t.tick(1);
    let body = t.last().body;
    let mut r = rd(&body);
    r.bytes(6);
    assert_eq!(0, r.u16());
    assert_eq!(1, r.u16());
    assert_eq!(ef::REFUSED, r.u8());
    assert_eq!(9, r.u32());
    assert_eq!(4, r.u8());
    assert_eq!(0, r.u8(), "no WORLD section with no feed");
    assert_eq!(0, r.left());
}

#[test]
fn the_worlds_close_of_an_open_seat_is_told_after_what_it_wrote_last() {
    both(the_worlds_close_of_an_open_seat_is_told_after_what_it_wrote_last_on);
}

fn the_worlds_close_of_an_open_seat_is_told_after_what_it_wrote_last_on() {
    let t = T::new();
    let s = t.open(5);
    s.write(vec![0x40]);
    t.tick(1);
    s.write(vec![0, 3, 10]);
    s.close();
    t.tick(2);
    let body = t.last().body;
    let mut r = rd(&body);
    r.bytes(6);
    assert_eq!(1, r.u16());
    assert_eq!(5, r.u32());
    assert_eq!(0, r.u8(), "out of the world once closed");
    r.bytes(6);
    let n = r.u32() as usize;
    assert_eq!(vec![0, 3, 10], r.bytes(n));
    assert_eq!(1, r.u16());
    assert_eq!(ef::CLOSED, r.u8());
    assert_eq!(5, r.u32());
    assert_eq!(0, r.u8());
    t.tick(3);
    let body = t.last().body;
    let mut r = rd(&body);
    r.bytes(6);
    assert_eq!(0, r.u16(), "the seat gone");
}

/// EngineWorld.java:878 and GameServer.java:663-667: the seat's close reads its player's logout end as it stands at
/// the close, one set after the seat took its player included; a close the seat knows the code of tells that.
#[test]
fn a_seats_close_tells_its_players_logout_end_as_it_stands_then() {
    both(a_seats_close_tells_its_players_logout_end_as_it_stands_then_on);
}

fn a_seats_close_tells_its_players_logout_end_as_it_stands_then_on() {
    for (closing_for, told) in [(0, 5), (9, 9)] {
        let t = T::new();
        let s = t.open(5);
        s.write(vec![0x40]);
        t.tick(1);
        let code = Arc::new(std::sync::atomic::AtomicI32::new(0));
        s.closes_with(code.clone());
        code.store(5, Ordering::SeqCst);
        s.closing_for(closing_for);
        s.write(vec![0, 3, 10]);
        s.close();
        t.tick(2);
        let body = t.last().body;
        let mut r = rd(&body);
        r.bytes(6);
        assert_eq!(1, r.u16());
        assert_eq!(5, r.u32());
        assert_eq!(0, r.u8());
        r.bytes(6);
        let n = r.u32() as usize;
        r.bytes(n);
        assert_eq!(1, r.u16());
        assert_eq!(ef::CLOSED, r.u8());
        assert_eq!(5, r.u32());
        assert_eq!(told, r.u8(), "the CLOSED code");
    }
}

#[test]
fn a_lost_link_leaves_an_open_seat_silent_and_ends_one_still_logging_in() {
    both(a_lost_link_leaves_an_open_seat_silent_and_ends_one_still_logging_in_on);
}

fn a_lost_link_leaves_an_open_seat_silent_and_ends_one_still_logging_in_on() {
    let t = T::new();
    let inside = t.open(5);
    inside.write(vec![0x40]);
    t.entry(ef::OPEN, 6, &open_body("bob"));
    let waiting = t.accepted(2);
    t.link.lost();
    assert!(!inside.closed());
    assert!(waiting.closed());
    assert!(t.last_closed());
    let before = t.sent_len();
    inside.write(vec![0, 3, 10]);
    t.tick(1);
    assert_eq!(before, t.sent_len(), "no frame to a lost link");
}

#[test]
fn a_frame_that_breaks_the_protocol_closes_the_link_after_an_error() {
    both(a_frame_that_breaks_the_protocol_closes_the_link_after_an_error_on);
}

fn a_frame_that_breaks_the_protocol_closes_the_link_after_an_error_on() {
    let t = T::new();
    t.entry(ef::OPEN, 1, &open_body("alice"));
    assert_eq!(ef::ERROR, t.last().kind);
    assert_eq!("COMMANDS before HELLO", rd(&t.last().body).str());
    assert!(t.peer_closed());
    assert_eq!(0, t.events_len());
}

/// An entry malformed two ways at once is refused for the first a field-by-field reader meets, as EngineLink.java's
/// does: a NOTES's status is read into its JSON before its log's count (EngineLink.java:324-334), each log entry before
/// the next, and the body's end is checked last; a HEARD's count is checked before its lines are read
/// (EngineLink.java:311-322).
#[test]
fn an_entry_malformed_two_ways_is_refused_for_what_a_field_by_field_read_meets_first() {
    both(an_entry_malformed_two_ways_is_refused_for_what_a_field_by_field_read_meets_first_on);
}

fn an_entry_malformed_two_ways_is_refused_for_what_a_field_by_field_read_meets_first_on() {
    // A line of template 0 whose one value is of no tag, and a log entry of a text line of the same.
    let status: [u8; 8] = [0, 1, 0, 0, 0, 0, 1, 9];
    let entry: [u8; 11] = [0, 0, 0, 1, 0, 0xff, 0xff, 0xff, 0xff, 1, 9];
    let cases: [(&str, i32, Out); 3] = [
        (
            "a status malformed, then a byte past the body's fields",
            ef::NOTES,
            out(|o| {
                o.u8(ef::NOTES_STATUS).u16(status.len() as i32).bytes(&status).u8(0).u8(0xAA);
            }),
        ),
        (
            "a log entry malformed, then one cut short",
            ef::NOTES,
            out(|o| {
                o.u8(0).u8(2).u16(entry.len() as i32).bytes(&entry).u16(50).u8(0);
            }),
        ),
        (
            "a HEARD of no lines, then a byte past them",
            ef::HEARD,
            out(|o| {
                o.u8(0).u8(0xAA);
            }),
        ),
    ];
    let wants = ["a note's value of tag 9", "a note's value of tag 9", "a HEARD of 0 lines"];
    for ((what, kind, body), want) in cases.iter().zip(wants) {
        let t = T::new();
        t.hello();
        t.entries(1, |b| entry_of(b, *kind, 5, body.as_slice()));
        assert_eq!(ef::ERROR, t.last().kind, "{what}");
        assert_eq!(want, rd(&t.last().body).str(), "{what}");
        assert!(t.peer_closed(), "{what}");
    }
}

#[test]
fn a_second_open_of_a_seat_open_is_a_protocol_error() {
    both(a_second_open_of_a_seat_open_is_a_protocol_error_on);
}

fn a_second_open_of_a_seat_open_is_a_protocol_error_on() {
    let t = T::new();
    t.open(5);
    t.entry(ef::OPEN, 5, &open_body("alice"));
    assert_eq!(ef::ERROR, t.last().kind);
    assert!(t.peer_closed());
}

#[test]
fn the_engines_frames_are_the_vectors_and_read_as_their_commands() {
    both(the_engines_frames_are_the_vectors_and_read_as_their_commands_on);
}

fn the_engines_frames_are_the_vectors_and_read_as_their_commands_on() {
    let t = T::new();
    t.feed(&vector("hello"));
    assert_eq!(vector("welcome"), ef::frame(t.last().kind, &t.last().body));
    t.feed(&vector("open"));
    let s = t.accepted(0);
    assert_eq!(7, id(&s));
    assert_eq!(hg::NPCS | hg::GROUND, s.interests());
    assert_eq!(login_payload("HostedTokenForAlice1"), t.read(1).payload);
    s.write(vec![0x40]);
    s.joined(true);
    t.feed(&vector("commands"));
    assert_eq!(5, t.events_len());
    assert_eq!(
        Inbound::Walk(inbound::Walk {
            op: Op::WalkToPoint,
            first_step: Point::new(122, 647),
            steps: vec![Point::new(3, 0), Point::new(5, -2)],
        }),
        command(&t, 2)
    );
    assert_eq!(Inbound::NoPayload(inbound::NoPayload { op: Op::Heartbeat }), command(&t, 3));
    assert_eq!(Inbound::NoPayload(inbound::NoPayload { op: Op::Logout }), command(&t, 4));
    t.feed(&vector("take"));
    assert_eq!(
        Inbound::TargetPosition(inbound::TargetPosition {
            op: Op::GroundItemTake,
            coordinate: Point::new(130, 650),
            item_id: 10,
        }),
        command(&t, 5)
    );
    t.feed(&vector("interests"));
    assert_eq!(hg::NPCS, s.interests());
    t.feed(&vector("close"));
    assert!(t.last_closed());
}

fn hosted_outbox() -> Outbox {
    let mut o = Outbox::new();
    o.plain(Framing::Custom, HostedGenerator::of(hg::ALL));
    o
}

fn send(o: &mut Outbox, p: impl Into<Outbound>) {
    o.send(&p.into()).expect("a record written");
}

fn stats() -> ob::Stats {
    ob::Stats {
        current: vec![3, 10],
        max: vec![5, 10],
        xp: vec![1000, 1154],
        quest_points: 7,
        pray_drain: false,
        influence: 0,
    }
}

fn message(text: &str) -> ob::ServerMessage {
    ob::ServerMessage { icon: 0, r#type: 0, message: text.to_string() }
}

#[test]
fn the_worlds_records_and_tick_are_the_vectors() {
    both(the_worlds_records_and_tick_are_the_vectors_on);
}

fn the_worlds_records_and_tick_are_the_vectors_on() {
    let t = T::new();
    let mut o = hosted_outbox();
    send(
        &mut o,
        ob::WorldInfo {
            server_index: 12,
            plane_width: 2304,
            plane_height: 1776,
            plane_floor: 0,
            distance_between_floors: 944,
        },
    );
    send(&mut o, message("Welcome to RuneScape \u{e9}"));
    send(
        &mut o,
        ob::Inventory {
            items: vec![
                Shown { id: 10, amount: 25, noted: false, wielded: false },
                Shown { id: 1277, amount: 1, noted: false, wielded: true },
            ],
        },
    );
    send(&mut o, ob::InventoryUpdateItem { slot: 2, item: Shown { id: 546, amount: 3, noted: true, wielded: false } });
    send(&mut o, ob::InventoryRemoveItem { slot: 4 });
    send(&mut o, stats());
    send(&mut o, ob::Stat { skill: 3, current: 4, max: 5, xp: 1000 });
    send(&mut o, ob::Experience { skill: 8, xp: 4470 });
    send(&mut o, ob::Fatigue { server_fatigue: 1500 });
    send(&mut o, ob::LogoutConfirm {});
    send(&mut o, ob::CantLogout {});
    let records = o.take();
    assert_eq!(vector("records"), records);
    let s = t.open(5);
    s.write(vec![0x40]);
    s.write(records);
    t.tick(42);
    assert_eq!(vector("tick"), ef::frame(t.last().kind, &t.last().body));
}

#[test]
fn a_status_is_worded_for_its_bots_owner() {
    both(a_status_is_worded_for_its_bots_owner_on);
}

fn a_status_is_worded_for_its_bots_owner_on() {
    let r = |state, end, code, why: &str| {
        Status { world: 1, id: 1, state, end, code, why: why.to_string(), notes: None }.reason()
    };
    assert_eq!("", r(ef::STATE_RUNNING, ef::END_NONE, 0, ""));
    assert_eq!("Waiting: character in use", r(ef::STATE_STOPPED, ef::END_REFUSED, 4, "refused: answer 4"));
    assert_eq!("Banned", r(ef::STATE_STOPPED, ef::END_REFUSED, 12, "refused: answer 12"));
    assert_eq!("Banned", r(ef::STATE_STOPPED, ef::END_REFUSED, 11, "refused: answer 11"));
    assert_eq!("Waiting: online limit", r(ef::STATE_STOPPED, ef::END_REFUSED, 6, "refused: answer 6"));
    assert_eq!("Waiting: world full", r(ef::STATE_STOPPED, ef::END_REFUSED, 14, "refused: answer 14"));
    assert_eq!("Waiting: server fault", r(ef::STATE_STOPPED, ef::END_REFUSED, 15, "refused: answer 15"));
    assert_eq!("Reconnecting", r(ef::STATE_STOPPED, ef::END_CLOSED, 3, "logged out: client time-out"));
    assert_eq!("Reconnecting", r(ef::STATE_STOPPED, ef::END_REFUSED, 16, "refused: answer 16"));
    assert_eq!(
        "Waiting: world restarting",
        r(ef::STATE_STOPPED, ef::END_CLOSED, 10, "logged out: the world restarted")
    );
    assert_eq!("Logged out", r(ef::STATE_STOPPED, ef::END_CLOSED, 1, "logged out"));
    assert_eq!("Kicked", r(ef::STATE_STOPPED, ef::END_CLOSED, 5, "logged out: kicked"));
    assert_eq!("Waiting: idle", r(ef::STATE_STOPPED, ef::END_CLOSED, 2, "logged out: idle"));
    assert_eq!("Banned", r(ef::STATE_STOPPED, ef::END_CLOSED, 6, "logged out: banned"));
    assert_eq!(
        "Logout refused: stays until it can log out",
        r(ef::STATE_STOPPED, ef::END_DETACHED, 0, "let go of, its character held in the world"),
        "a stop whose logout the world refused, its character left standing"
    );
    assert_eq!("Script error: x is undefined", r(ef::STATE_FAULTED, ef::END_NONE, 0, "tick 41: x is undefined"));
    assert_eq!(
        "Out of CPU: a loop that never ends?",
        r(ef::STATE_FAULTED, ef::END_CLOSED, 1, &format!("tick 9: {}", ef::RUNAWAY))
    );
    assert_eq!(
        "Waiting: engine error",
        r(ef::STATE_FAULTED, ef::END_NONE, 0, "tick 3: engine error: index out of bounds")
    );
    assert_eq!(
        "Stuck at bot API version 0: bot.wallAt not called",
        r(ef::STATE_FAULTED, ef::END_NONE, 0, "Stuck at bot API version 0: bot.wallAt not called"),
        "a fault of no tick as it was said"
    );
}

fn sha256(ir: &str) -> String {
    message_digest::sha256(ir.as_bytes()).iter().map(|b| format!("{b:02x}")).collect()
}

fn wanted(id: i64, ir: &str) -> Wanted {
    Wanted {
        id,
        user: "u7".to_string(),
        character: "alice".to_string(),
        token: "Token".to_string(),
        program: sha256(ir),
        ir: ir.to_string(),
        mine: vec![0x11, 0x22],
        address: String::new(),
    }
}

fn live(ir: &str) -> HashSet<String> {
    HashSet::from([sha256(ir)])
}

#[test]
fn the_bots_frame_is_the_vector_each_program_sent_once_and_forgotten_when_no_bot_runs_it() {
    both(the_bots_frame_is_the_vector_each_program_sent_once_and_forgotten_when_no_bot_runs_it_on);
}

fn the_bots_frame_is_the_vector_each_program_sent_once_and_forgotten_when_no_bot_runs_it_on() {
    let t = T::new();
    t.feed(&vector("hello"));
    t.link.bots_now(3, &[wanted(0x77, "{\"v\":0}")], &[], &live("{\"v\":0}"));
    let frames = t.link.bots_now(3, &[wanted(0x1234, "{\"v\":1}")], &[0x99], &live("{\"v\":1}"));
    assert_eq!(1, frames.len());
    assert_eq!(vector("bots"), frames[0]);
    let again = t.link.bots_now(3, &[wanted(0x1235, "{\"v\":1}")], &[], &live("{\"v\":1}"));
    let mut r = rd(&again[0]);
    r.skip(5);
    assert_eq!(3, r.u16());
    assert_eq!(1, r.u16(), "a program the link had goes again only in its RUN's hash");
    assert_eq!(ef::RUN, r.u8());
}

#[test]
fn the_bots_wanted_go_to_a_link_whole_at_its_welcome_and_then_as_they_change() {
    both(the_bots_wanted_go_to_a_link_whole_at_its_welcome_and_then_as_they_change_on);
}

fn the_bots_wanted_go_to_a_link_whole_at_its_welcome_and_then_as_they_change_on() {
    let t = T::new();
    t.hub.want(3, &[wanted(0x1234, "{\"v\":1}")]);
    t.feed(&vector("hello"));
    assert_eq!(2, t.sent_len());
    assert_eq!(ef::WELCOME, t.first().kind);
    assert_eq!(ef::BOTS, t.last().kind);
    t.hub.want(3, &[wanted(0x1234, "{\"v\":1}")]);
    assert_eq!(2, t.sent_len(), "nothing changed, nothing sent");
    t.hub.want(3, &[]);
    let body = t.last().body;
    let mut r = rd(&body);
    assert_eq!(3, r.u16());
    assert_eq!(2, r.u16());
    assert_eq!(ef::STOP, r.u8());
    assert_eq!(0x1234, r.u64());
    assert_eq!(ef::FORGET, r.u8());
}

#[test]
fn a_world_attached_or_closed_mid_link_is_told_to_the_engine_as_it_happens() {
    both(a_world_attached_or_closed_mid_link_is_told_to_the_engine_as_it_happens_on);
}

fn a_world_attached_or_closed_mid_link_is_told_to_the_engine_as_it_happens_on() {
    let t = T::new();
    t.hub.want(4, &[wanted(0x1234, "{\"v\":1}")]);
    t.feed(&vector("hello"));
    assert_eq!(1, t.sent_len(), "the WELCOME alone: world 4 is not attached yet");
    let mut four = t.attach(4, 1000, false);
    assert_eq!(3, t.sent_len(), "JOINED, then the world's bots wanted");
    assert_eq!(vector("joined"), ef::frame(t.sent_at(1).kind, &t.sent_at(1).body));
    assert_eq!(ef::BOTS, t.sent_at(2).kind);
    assert!(t.link.serves(4));
    let links = four.links();
    assert!(links.len() == 1 && Arc::ptr_eq(&links[0], &t.link));
    let open = out(|o| {
        o.str("bob").str("Token").str("").u16(0);
    });
    let commands = |join: i64| {
        let b = open.as_slice();
        out(|o| {
            o.u16(4).u32(join).u32(1).u8(ef::OPEN).u32(1).u16(b.len() as i32).bytes(b);
        })
    };
    t.feed_frame(ef::COMMANDS, &commands(1));
    assert!(matches!(t.events.lock().unwrap()[0], NetEvent::Accepted(_)), "the joined world takes the link's commands");
    four.close();
    assert_eq!(vector("left"), ef::frame(t.last().kind, &t.last().body));
    assert!(!t.link.serves(4));
    let had = t.events_len();
    t.feed_frame(ef::COMMANDS, &commands(1));
    assert_eq!(had, t.events_len(), "commands on their way to the world that left are let go");
    assert!(!t.peer_closed());
    let left = four;
    four = t.attach(4, 1000, false);
    let joined = t.sent_at(t.sent_len() - 2);
    assert_eq!(ef::JOINED, joined.kind, "a world attached again joins again");
    assert_eq!(
        out(|o| {
            o.u16(4).u32(1000).u32(2);
        })
        .as_slice(),
        joined.body,
        "as its second join"
    );
    let body = t.last().body;
    let mut bots = rd(&body);
    bots.skip(4);
    assert_eq!(ef::PROGRAM, bots.u8(), "its programs sent again: the engine's world began anew");
    // The world joined again between a command's sending and its coming: the command, of the first join, lands
    // nowhere, and the world that left writes the link nothing more.
    let frames = t.sent_len();
    t.tick_empty(&left, 99);
    t.hub.want(4, &[wanted(0x1234, "{\"v\":1}"), wanted(0x5678, "{\"v\":2}")]);
    assert_eq!(frames + 1, t.sent_len(), "no TICK of the world that left; the BOTS of the one joined");
    t.feed_frame(ef::COMMANDS, &commands(1));
    assert_eq!(had, t.events_len(), "a command of the first join is let go, not handed to the second");
    assert!(!t.peer_closed());
    t.feed_frame(ef::COMMANDS, &commands(2));
    assert!(matches!(t.events.lock().unwrap()[had], NetEvent::Accepted(_)), "the second join takes its own commands");
    t.tick_empty(&four, 100);
    assert_eq!(ef::TICK, t.last().kind, "and its ticks go");
    t.feed_frame(ef::COMMANDS, &commands(3));
    assert!(t.peer_closed(), "a join the link was never told of is a protocol error");
}

#[test]
fn the_status_entries_are_the_vector_and_reach_the_hubs_statuses() {
    both(the_status_entries_are_the_vector_and_reach_the_hubs_statuses_on);
}

fn the_status_entries_are_the_vector_and_reach_the_hubs_statuses_on() {
    let t = T::new();
    let statuses: Arc<Mutex<Vec<Status>>> = Arc::default();
    let to = statuses.clone();
    t.hub.statuses(Arc::new(move |s| to.lock().unwrap().push(s)));
    let s = t.open(5);
    s.write(vec![0x40]);
    t.feed(&vector("status"));
    assert_eq!(
        vec![
            Status {
                world: 3,
                id: 0x1234,
                state: ef::STATE_FAULTED,
                end: ef::END_NONE,
                code: 0,
                why: "fault: x is undefined".to_string(),
                notes: Some("{\"md\":true,\"lines\":[{\"parts\":[\"\",\"\"],\"v\":[3]}]}".to_string()),
            },
            Status {
                world: 3,
                id: 0x99,
                state: ef::STATE_STOPPED,
                end: ef::END_CLOSED,
                code: 10,
                why: "its program does not load".to_string(),
                notes: None,
            },
        ],
        *statuses.lock().unwrap()
    );
}

/// A watcher's events, as the watch's thread hands them over.
struct Seen {
    to: Mutex<Sender<String>>,
}

impl Viewer for Seen {
    fn event(&self, event: &str, json: &str) {
        assert_eq!("bot", event);
        self.to.lock().unwrap().send(json.to_string()).expect("the test listens");
    }
}

fn next(events: &Receiver<String>) -> serde_json::Value {
    let json = events.recv_timeout(Duration::from_secs(10)).ok();
    assert!(json.is_some(), "a part within 10 s");
    serde_json::from_str(&json.unwrap()).expect("a part's JSON")
}

fn empty(events: &Receiver<String>) -> bool {
    matches!(events.try_recv(), Err(TryRecvError::Empty))
}

/// A HEARD entry's body: its lines, each a sender and its text.
fn heard(from_and_text: &[&str]) -> Vec<u8> {
    let mut o = Out::new();
    o.u8(from_and_text.len() as i32 / 2);
    for s in from_and_text {
        o.str(s);
    }
    o.into_bytes()
}

fn entry_of(o: &mut Out, kind: i32, seat: i64, body: &[u8]) {
    o.u8(kind).u32(seat).u16(body.len() as i32).bytes(body);
}

#[test]
fn a_watched_bot_sends_its_state_cpu_lines_and_vars_as_they_change_and_its_engine_is_told() {
    both(a_watched_bot_sends_its_state_cpu_lines_and_vars_as_they_change_and_its_engine_is_told_on);
}

fn a_watched_bot_sends_its_state_cpu_lines_and_vars_as_they_change_and_its_engine_is_told_on() {
    let t = T::new();
    let s = t.open(5);
    s.write(vec![0x40]);
    t.tick(1);
    let (tx, seen) = std::sync::mpsc::channel();
    let w = t.hub.watch().watch(Arc::new(Seen { to: Mutex::new(tx) }), "login", "Alice").expect("a watcher");
    t.tick(2);
    assert!(t.last_controls().contains(&format!("{} 5 1", ef::WATCH)), "the engine is told the seat is watched");
    let first = next(&seen);
    assert_eq!("alice", first["name"].as_str().unwrap());
    assert!(first["full"].as_bool().unwrap());
    t.entries(2, |b| {
        let st = out(|o| {
            o.u64(0x1234).u8(ef::STATE_RUNNING).u8(0).u8(0).str("").u16(0);
        });
        entry_of(b, ef::STATUS, 5, st.as_slice());
        let cpu = out(|o| {
            o.u8(ef::TURN_RAN).u32(9000).u32(300000);
        });
        entry_of(b, ef::CPU, 5, cpu.as_slice());
    });
    let mut o = hosted_outbox();
    send(&mut o, stats());
    send(&mut o, message("You catch a shrimp"));
    s.write(o.take());
    t.tick(3);
    let part = next(&seen);
    assert_eq!(3, part["tick"].as_i64().unwrap());
    assert_eq!("running", part["state"].as_str().unwrap());
    assert_eq!("ran", part["cpu"]["turn"].as_str().unwrap());
    assert_eq!(9000, part["cpu"]["taken"].as_i64().unwrap());
    assert_eq!(300000, part["cpu"]["bucket"].as_i64().unwrap());
    assert_eq!("You catch a shrimp", part["lines"][0]["text"].as_str().unwrap());
    assert_eq!("game", part["lines"][0]["kind"].as_str().unwrap());
    t.tick(4);
    t.hub.watch().ask_vars(&w);
    t.tick(5);
    assert!(t.last_controls().contains(&format!("{} 5 0", ef::ASK_VARS)), "the variables asked of the engine");
    t.hub.watch().ask_vars(&w);
    t.tick(6);
    assert!(!t.last_controls().contains(&format!("{} 5 0", ef::ASK_VARS)), "asked again no sooner than a second on");
    t.entries(1, |b| {
        let v = out(|o| {
            o.str("{\"main.ts#n\":\"3\"}");
        });
        entry_of(b, ef::VARS, 5, v.as_slice());
    });
    t.tick(7);
    assert_eq!("3", next(&seen)["vars"]["main.ts#n"].as_str().unwrap());
    assert!(empty(&seen), "a tick with nothing new sends nothing");
    let hi = heard(&["Bob", "hi"]);
    t.entries(1, |b| entry_of(b, ef::HEARD, 5, &hi));
    t.tick(8);
    let chat = next(&seen)["lines"][0].clone();
    assert_eq!("public", chat["kind"].as_str().unwrap());
    assert_eq!("Bob", chat["from"].as_str().unwrap());
    assert_eq!("hi", chat["text"].as_str().unwrap());
    let long = "x".repeat(300);
    let many = heard(&["Ann", &long, "Cy", "past the bound"]);
    t.entries(1, |b| entry_of(b, ef::HEARD, 5, &many));
    let mut messages = hosted_outbox();
    for i in 0..bot_watch::LINES_A_TICK - 1 {
        send(&mut messages, message(&format!("line {i}")));
    }
    s.write(messages.take());
    t.tick(9);
    let part = next(&seen);
    let lines = part["lines"].as_array().unwrap();
    assert_eq!(bot_watch::LINES_A_TICK, lines.len(), "the records' lines and the chat heard within one bound");
    assert_eq!("game", lines[bot_watch::LINES_A_TICK - 2]["kind"].as_str().unwrap());
    assert_eq!("public", lines[bot_watch::LINES_A_TICK - 1]["kind"].as_str().unwrap());
    assert_eq!(
        bot_watch::LINE_MOST,
        lines[bot_watch::LINES_A_TICK - 1]["text"].as_str().unwrap().encode_utf16().count()
    );
    t.tick(10);
    assert!(empty(&seen), "the chat heard goes once");
    // A status of template 0, its value 3, and a log entry of tick 42 written whole: as the page reads them.
    let status: [u8; 16] = [1, 1, 0, 0, 0, 0, 1, 4, 0x40, 8, 0, 0, 0, 0, 0, 0];
    let entry: [u8; 15] = [0, 0, 0, 42, 0, 0xff, 0xff, 0xff, 0xff, 1, 5, 0, 2, b'h', b'i'];
    let whole = out(|o| {
        o.u8(ef::NOTES_STATUS | ef::NOTES_WHOLE).u16(status.len() as i32).bytes(&status).u8(1);
        o.u16(entry.len() as i32).bytes(&entry);
    });
    t.entries(1, |b| entry_of(b, ef::NOTES, 5, whole.as_slice()));
    t.tick(11);
    let noted = next(&seen);
    let json = |s: &str| serde_json::from_str::<serde_json::Value>(s).expect("JSON");
    assert_eq!(json("{\"md\":true,\"lines\":[{\"t\":0,\"v\":[3]}]}"), noted["status"]);
    assert!(noted["log"]["whole"].as_bool().unwrap());
    assert_eq!(json("{\"tick\":42,\"md\":false,\"line\":{\"text\":\"hi\"}}"), noted["log"]["entries"][0]);
    let added = out(|o| {
        o.u8(0).u8(1).u16(entry.len() as i32).bytes(&entry);
    });
    t.entries(1, |b| entry_of(b, ef::NOTES, 5, added.as_slice()));
    t.tick(12);
    let added = next(&seen);
    assert!(added.get("status").is_none(), "a status unchanged is not sent again");
    assert!(!added["log"]["whole"].as_bool().unwrap());
    assert_eq!(1, added["log"]["entries"].as_array().unwrap().len(), "only the entry added");
    t.hub.watch().unwatch(&w);
    t.tick(13);
    assert!(t.last_controls().contains(&format!("{} 5 0", ef::WATCH)), "the engine is told no one watches");
    let none = out(|o| {
        o.u8(0);
    });
    t.entries(1, |b| entry_of(b, ef::HEARD, 5, none.as_slice()));
    assert!(t.peer_closed(), "a HEARD of no lines is a protocol error");
}

/// A list's events, as the watch's thread hands them over.
struct Listed {
    to: Mutex<Sender<String>>,
}

impl Viewer for Listed {
    fn event(&self, event: &str, json: &str) {
        assert_eq!("botStatus", event);
        self.to.lock().unwrap().send(json.to_string()).expect("the test listens");
    }
}

#[test]
fn an_owners_list_is_sent_its_bots_statuses_alone_and_its_engine_told_of_the_list() {
    both(an_owners_list_is_sent_its_bots_statuses_alone_and_its_engine_told_of_the_list_on);
}

fn an_owners_list_is_sent_its_bots_statuses_alone_and_its_engine_told_of_the_list_on() {
    let t = T::new();
    let s = t.open(5);
    s.write(vec![0x40]);
    t.tick(1);
    let (tx, seen) = std::sync::mpsc::channel();
    let w = t
        .hub
        .watch()
        .watch_list(Arc::new(Listed { to: Mutex::new(tx) }), "login", &["Alice".to_string(), "alice".to_string()])
        .expect("a list's watcher");
    t.tick(2);
    assert!(
        t.last_controls().contains(&format!("{} 5 {}", ef::WATCH, ef::WATCH_LIST)),
        "the engine is told of the list"
    );
    assert!(empty(&seen), "no status yet, no event");
    let status: [u8; 16] = [1, 1, 0, 0, 0, 0, 1, 4, 0x40, 8, 0, 0, 0, 0, 0, 0];
    let entry: [u8; 15] = [0, 0, 0, 42, 0, 0xff, 0xff, 0xff, 0xff, 1, 5, 0, 2, b'h', b'i'];
    let notes = out(|o| {
        o.u8(ef::NOTES_STATUS).u16(status.len() as i32).bytes(&status).u8(1);
        o.u16(entry.len() as i32).bytes(&entry);
    });
    t.entries(1, |b| entry_of(b, ef::NOTES, 5, notes.as_slice()));
    t.tick(3);
    let got = next(&seen);
    assert_eq!("alice", got["name"].as_str().unwrap());
    assert_eq!(
        serde_json::from_str::<serde_json::Value>("{\"md\":true,\"lines\":[{\"t\":0,\"v\":[3]}]}").unwrap(),
        got["status"]
    );
    assert!(got.get("log").is_none(), "a list is sent no log");
    t.tick(4);
    assert!(empty(&seen), "a status unchanged is not sent again");
    t.hub.watch().unwatch(&w);
    t.tick(5);
    assert!(t.last_controls().contains(&format!("{} 5 0", ef::WATCH)), "the engine is told no one watches");
}

struct Nobody;

impl Viewer for Nobody {
    fn event(&self, _event: &str, _json: &str) {}
}

#[test]
fn a_login_watches_at_most_its_bound_of_bots() {
    both(a_login_watches_at_most_its_bound_of_bots_on);
}

fn a_login_watches_at_most_its_bound_of_bots_on() {
    let t = T::new();
    let watch = t.hub.watch();
    let mut ws = Vec::new();
    for i in 0..bot_watch::PER_LOGIN {
        ws.push(watch.watch(Arc::new(Nobody), "login", &format!("bot{i}")));
    }
    assert!(ws.iter().all(Option::is_some));
    assert!(watch.watch(Arc::new(Nobody), "login", "one more").is_none());
    assert!(watch.watch(Arc::new(Nobody), "another", "one more").is_some(), "another login's bound is its own");
    watch.unwatch(ws[0].as_ref().unwrap());
    assert!(watch.watch(Arc::new(Nobody), "login", "one more").is_some());
}

#[test]
fn the_memory_entries_and_records_are_the_vectors() {
    both(the_memory_entries_and_records_are_the_vectors_on);
}

fn the_memory_entries_and_records_are_the_vectors_on() {
    let t = T::new();
    let s = t.held(7, Kept::EMPTY, Kept::EMPTY);
    t.feed(&vector("memory"));
    let saved = s.take(hosted_memory::PERIODIC).expect("a save");
    assert_eq!(Vec::<u8>::new(), saved.bot.as_ref().unwrap().base);
    assert_eq!(vec![1, 2, 3], saved.bot.as_ref().unwrap().log);
    assert_eq!(0x40, saved.bot.as_ref().unwrap().kept, "what the store takes, as the engine sent it");
    assert_eq!(Vec::<u8>::new(), saved.world_memory.as_ref().unwrap().base);
    assert_eq!(0, saved.world_memory.as_ref().unwrap().kept);
    assert!(saved.user.is_none());
    let mut records = VecDeque::new();
    engine_world::memory_records(&mut records, ef::STORE_BOT, ef::PART_BASE, &[9, 8]);
    let mut o = Out::new();
    o.bytes(&records[0]);
    engine_world::save_record(&mut o, hosted_memory::DURABLE);
    records.clear();
    engine_world::memory_records(&mut records, ef::STORE_END, ef::PART_BASE, &[]);
    o.bytes(&records[0]);
    assert_eq!(vector("memory-records"), o.into_bytes());
}

#[test]
fn the_memory_asks_and_answers_are_the_vectors() {
    assert_eq!(
        vector("memory-ask"),
        ef::memory_ask(7, ef::EDIT, ef::STORE_WORLD, 3, 9, "u42", "", &[1, 2], &[], "[{\"clear\":true}]".as_bytes())
            .encode()
    );
    let f = vector("memory-answer");
    assert_eq!(ef::MEMORY_ANSWER, i32::from(f[4]));
    let Ok(ToServer::MemoryAnswer(a)) = ToServer::decode(f[4], &f[5..]) else { panic!("an answer") };
    let a = ef::memory_answer(*a).expect("an answer");
    assert_eq!(7, a.ask);
    assert_eq!(ef::MEMORY_DONE, a.outcome);
    assert_eq!(0x1122334455667788, a.version);
    assert_eq!(100, a.kept);
    assert_eq!(65536, a.cap);
    assert_eq!("", a.why);
    assert_eq!("{\"t\":\"obj\",\"id\":1,\"items\":[]}", String::from_utf8(a.tree).unwrap());
    assert_eq!(ef::MEMORY_LIVE, a.part);
    assert_eq!(vec![0], a.bytes);
}

/// The MEMORY records of `records`: store, part, last, and the bytes' length.
fn memory(records: &[Vec<u8>]) -> Vec<String> {
    records
        .iter()
        .filter(|r| i32::from(r[0]) == hg::MEMORY)
        .map(|r| format!("{} {} {} {}", r[1] as i8, r[2] as i8, r[3] as i8, r.len() - 4))
        .collect()
}

/// The bytes of the user's memory the STORE_USER records of `records` carry.
fn user_memory(records: &[Vec<u8>]) -> Vec<u8> {
    let mut out = Vec::new();
    for r in records {
        if i32::from(r[0]) == hg::MEMORY && i32::from(r[1]) == ef::STORE_USER {
            out.extend_from_slice(&r[4..]);
        }
    }
    out
}

fn user_base(version: i64, b: i32) -> Out {
    out(|o| {
        o.u8(ef::STORE_USER).u8(ef::PART_BASE).u8(1).u64(i64::from(b) + 4).u64(version).u8(b);
    })
}

#[test]
fn a_seats_memory_is_read_once_its_player_is_in_the_world_and_sent_in_chunks_its_end_last() {
    both(a_seats_memory_is_read_once_its_player_is_in_the_world_and_sent_in_chunks_its_end_last_on);
}

fn a_seats_memory_is_read_once_its_player_is_in_the_world_and_sent_in_chunks_its_end_last_on() {
    let t = T::new();
    let s = t.open(5);
    s.write(vec![0x40]);
    t.tick(1);
    assert_eq!(1, t.reads_len(), "read once its player is in the world");
    t.tick(2);
    assert_eq!(1, t.reads_len(), "once");
    t.answer(
        0,
        Some(Loaded {
            user_id: 4,
            bot: Kept { base: vec![0; 70_000], log: vec![1, 2], kept: 900 },
            world: Kept { base: vec![3], log: Vec::new(), kept: 0 },
            user: User { version: 9, bytes: vec![7], kept: 1 },
        }),
    );
    t.tick(3);
    assert_eq!(
        vec!["0 0 0 60000", "0 0 1 10000", "0 1 1 2", "1 0 1 1", "1 1 1 0", "2 0 1 9", "3 0 1 0"],
        memory(&t.records(5))
    );
    t.tick(4);
    assert_eq!(Vec::<String>::new(), memory(&t.records(5)));
}

#[test]
fn a_read_that_failed_is_asked_again_later() {
    both(a_read_that_failed_is_asked_again_later_on);
}

fn a_read_that_failed_is_asked_again_later_on() {
    let t = T::new();
    let s = t.open(5);
    s.write(vec![0x40]);
    t.tick(1);
    t.answer(0, None);
    for tick in 2..1 + engine_world::MEMORY_AGAIN {
        t.tick(tick);
    }
    assert_eq!(1, t.reads_len());
    t.tick(1 + engine_world::MEMORY_AGAIN);
    assert_eq!(2, t.reads_len());
}

#[test]
fn a_save_takes_what_changed_since_the_last_stored_and_tells_the_engine() {
    both(a_save_takes_what_changed_since_the_last_stored_and_tells_the_engine_on);
}

fn a_save_takes_what_changed_since_the_last_stored_and_tells_the_engine_on() {
    let t = T::new();
    let s = t.held(7, Kept { base: vec![5], log: Vec::new(), kept: 5 }, Kept::EMPTY);
    assert!(s.take(hosted_memory::PERIODIC).is_none(), "nothing changed since it was read");
    let part = |part: i32, last: i32, b: i32| {
        out(|o| {
            o.u8(ef::STORE_BOT).u8(part).u8(last).u64(i64::from(b) * 10).u8(b);
        })
    };
    t.entry(ef::MEMORY, 7, &part(ef::PART_LOG, 0, 1));
    assert!(s.take(hosted_memory::PERIODIC).is_none(), "a part stands once its last chunk came");
    t.entry(ef::MEMORY, 7, &part(ef::PART_LOG, 1, 2));
    assert!(s.take(hosted_memory::DURABLE).is_none(), "a durable save writes the character alone");
    let first = s.take(hosted_memory::PERIODIC).expect("a save");
    assert_eq!(vec![5], first.bot.as_ref().unwrap().base);
    assert_eq!(vec![1, 2], first.bot.as_ref().unwrap().log);
    assert_eq!(20, first.bot.as_ref().unwrap().kept, "what it takes as its last chunk said");
    assert!(first.world_memory.is_none());
    let again = s.take(hosted_memory::PERIODIC).expect("a save");
    assert_eq!(vec![1, 2], again.bot.as_ref().unwrap().log, "not stored yet: taken again");
    t.entry(ef::MEMORY, 7, &part(ef::PART_BASE, 1, 6));
    s.stored(&first);
    let base = s.take(hosted_memory::PERIODIC).expect("a save");
    assert_eq!(vec![6], base.bot.as_ref().unwrap().base, "a change since the save stored: still to write");
    assert_eq!(60, base.bot.as_ref().unwrap().kept);
    assert_eq!(Vec::<u8>::new(), base.bot.as_ref().unwrap().log, "a base empties the log");
    s.stored(&base);
    assert!(s.take(hosted_memory::FINAL).is_none());
    t.entry(ef::MEMORY, 7, &user_base(3, 9));
    let user = s.take(hosted_memory::PERIODIC).expect("a save").user.unwrap();
    assert_eq!((3, 13), (user.version, user.kept));
    t.tick(2);
    let saves: Vec<String> =
        t.records(7).iter().filter(|r| i32::from(r[0]) == hg::SAVE).map(|r| (r[1] as i8).to_string()).collect();
    assert_eq!(vec!["1", "1", "2", "1", "1", "1", "3", "1"], saves, "each save told, of its kind");
}

#[test]
fn a_users_next_bot_gets_the_memory_their_last_sent_on_any_world_while_its_save_is_held_back() {
    both(a_users_next_bot_gets_the_memory_their_last_sent_on_any_world_while_its_save_is_held_back_on);
}

fn a_users_next_bot_gets_the_memory_their_last_sent_on_any_world_while_its_save_is_held_back_on() {
    let t = T::new();
    let first = t.held(7, Kept::EMPTY, Kept::EMPTY);
    let four = t.attach(4, 640, true);
    t.in_world(4, 5);
    t.tick_of(&four, 1);
    t.answer_last(Some(Loaded { user_id: 4, bot: Kept::EMPTY, world: Kept::EMPTY, user: User::NONE }));
    t.tick_of(&four, 2);
    assert_eq!(Vec::<u8>::new(), user_memory(&t.records(5)), "none yet");

    t.entry(ef::MEMORY, 7, &user_base(3, 9));
    let last = first.take(hosted_memory::FINAL).expect("a save");
    assert_eq!(3, last.user.as_ref().unwrap().version);
    t.entry(ef::CLOSE, 7, &Out::new());
    // The final save held back, never stored: the read of the next bot's memory finds what was kept before it.
    let next = t.in_world(4, 7);
    t.tick_of(&four, 3);
    t.answer_last(Some(Loaded {
        user_id: 4,
        bot: Kept::EMPTY,
        world: Kept::EMPTY,
        user: User { version: 2, bytes: vec![1, 1], kept: 2 },
    }));
    t.tick_of(&four, 4);
    assert_eq!(
        out(|o| {
            o.u64(3).u8(9);
        })
        .into_bytes(),
        user_memory(&t.records(7)),
        "the memory the last bot sent, on another world, over the older one read and the one this world had"
    );
    let fours = next.take(hosted_memory::PERIODIC).expect("a save");
    assert_eq!(3, fours.user.unwrap().version, "and not stored yet, so this world's saves write it too");
    first.stored(&last);
    assert!(next.take(hosted_memory::PERIODIC).is_none(), "stored by the first world's save");
}

fn users(t: &T) -> usize {
    t.hub.users().lock().size()
}

#[test]
fn a_users_memory_is_freed_once_no_seat_of_theirs_stands_and_their_last_save_is_stored() {
    both(a_users_memory_is_freed_once_no_seat_of_theirs_stands_and_their_last_save_is_stored_on);
}

fn a_users_memory_is_freed_once_no_seat_of_theirs_stands_and_their_last_save_is_stored_on() {
    let t = T::new();
    let first = t.held(7, Kept::EMPTY, Kept::EMPTY);
    assert_eq!(1, users(&t));
    t.entry(ef::MEMORY, 7, &user_base(3, 9));
    t.entry(
        ef::MEMORY,
        7,
        &out(|o| {
            o.u8(ef::STORE_WORLD).u8(ef::PART_BASE).u8(1).u64(70).u8(6);
        }),
    );
    let last = first.take(hosted_memory::FINAL).expect("a save");
    t.entry(ef::CLOSE, 7, &Out::new());
    t.tick(2);
    assert_eq!(1, users(&t), "no seat of theirs stands, but their last save is not stored");
    // The next bot starts before it is: its read, asked now, may run before the save commits.
    t.in_world(3, 5);
    t.tick(3);
    first.stored(&last);
    assert_eq!(1, users(&t), "held while a read asked before their last save was stored is out");
    t.answer_last(Some(Loaded {
        user_id: 4,
        bot: Kept::EMPTY,
        world: Kept::EMPTY,
        user: User { version: 2, bytes: vec![1, 1], kept: 2 },
    }));
    t.tick(4);
    let records = t.records(5);
    assert_eq!(
        out(|o| {
            o.u64(3).u8(9);
        })
        .into_bytes(),
        user_memory(&records),
        "the read found them held"
    );
    assert_eq!(
        vec!["0 0 1 0", "0 1 1 0", "1 0 1 1", "1 1 1 0", "2 0 1 9", "3 0 1 0"],
        memory(&records),
        "their world store too"
    );
    t.entry(ef::CLOSE, 5, &Out::new());
    t.tick(5);
    assert_eq!(0, users(&t), "freed with their last seat, all of it written");
}

#[test]
fn many_users_cycling_on_two_worlds_leave_the_hub_holding_none() {
    both(many_users_cycling_on_two_worlds_leave_the_hub_holding_none_on);
}

fn many_users_cycling_on_two_worlds_leave_the_hub_holding_none_on() {
    let t = T::new();
    let four = t.attach(4, 640, true);
    t.hello();
    let mut stores = Vec::new();
    let mut tick = 1;
    for round in 0..60 {
        let number = if round % 2 == 0 { 3 } else { 4 };
        let on = if number == 3 { t.world.clone() } else { four.clone() };
        let seat = if round % 3 == 0 { 7 } else { 5 };
        let s = t.in_world(number, seat);
        t.tick_of(&on, tick);
        tick += 1;
        t.answer_last(Some(Loaded {
            user_id: 100 + i64::from(round % 7),
            bot: Kept::EMPTY,
            world: Kept::EMPTY,
            user: User::NONE,
        }));
        t.entry_on(
            number,
            ef::MEMORY,
            seat,
            &out(|o| {
                o.u8(ef::STORE_USER).u8(ef::PART_BASE).u8(1).u64(1).u64(i64::from(round) + 1).u8(round);
            }),
        );
        t.entry_on(
            number,
            ef::MEMORY,
            seat,
            &out(|o| {
                o.u8(ef::STORE_WORLD).u8(ef::PART_LOG).u8(1).u64(1).u8(round);
            }),
        );
        let saved = s.take(hosted_memory::FINAL).expect("a save");
        t.entry_on(number, ef::CLOSE, seat, &Out::new());
        t.tick_of(&on, tick);
        tick += 1;
        // Some saves stored at once, the rest only after later users came and went.
        if round % 4 == 0 {
            stores.push((s, saved));
        } else {
            s.stored(&saved);
        }
    }
    assert!(users(&t) > 0, "those whose last save is not stored are held");
    for (s, saved) in &stores {
        s.stored(saved);
    }
    assert_eq!(0, users(&t));
}

#[test]
fn a_reattach_sends_the_memory_held_again() {
    both(a_reattach_sends_the_memory_held_again_on);
}

fn a_reattach_sends_the_memory_held_again_on() {
    let t = T::new();
    let s = t.held(7, Kept::EMPTY, Kept::EMPTY);
    t.entry(
        ef::MEMORY,
        7,
        &out(|o| {
            o.u8(ef::STORE_BOT).u8(ef::PART_BASE).u8(1).u64(8).u8(4).u8(4);
        }),
    );
    t.tick(2);
    t.entry(ef::DETACH, 7, &Out::new());
    t.entry(ef::OPEN, 8, &open_body("alice"));
    assert_eq!(8, id(&s), "taken up");
    t.tick(3);
    assert_eq!(vec!["0 0 1 2", "0 1 1 0", "1 0 1 0", "1 1 1 0", "2 0 1 0", "3 0 1 0"], memory(&t.records(8)));
}

#[test]
fn memory_before_the_world_sent_its_own_breaks_the_protocol() {
    both(memory_before_the_world_sent_its_own_breaks_the_protocol_on);
}

fn memory_before_the_world_sent_its_own_breaks_the_protocol_on() {
    let t = T::new();
    let s = t.open(5);
    s.write(vec![0x40]);
    t.entry(
        ef::MEMORY,
        5,
        &out(|o| {
            o.u8(ef::STORE_BOT).u8(ef::PART_LOG).u8(1).u64(1).u8(1);
        }),
    );
    assert_eq!(ef::ERROR, t.last().kind);
    assert!(t.peer_closed());
}

#[test]
fn the_error_is_the_vector() {
    both(the_error_is_the_vector_on);
}

fn the_error_is_the_vector_on() {
    let t = T::new();
    t.entry(ef::OPEN, 1, &open_body("alice"));
    assert_eq!(vector("error"), ef::frame(t.last().kind, &t.last().body));
}

/// A wanted bot of user `user`, its character `name`.
fn wanted_of(id: i64, user: &str, name: &str, ir: &str) -> Wanted {
    Wanted { user: user.to_string(), character: name.to_string(), ..wanted(id, ir) }
}

const IR: &str = "{\"v\":1}";

#[test]
fn a_bot_whose_seat_a_stall_timed_out_is_run_again_after_a_while_and_waits_no_more_once_in() {
    both(a_bot_whose_seat_a_stall_timed_out_is_run_again_after_a_while_and_waits_no_more_once_in_on);
}

fn a_bot_whose_seat_a_stall_timed_out_is_run_again_after_a_while_and_waits_no_more_once_in_on() {
    use fastrsc_engine_link::waits::AGAIN_FIRST;
    let t = T::new();
    t.hub.want(3, &[wanted(0x1234, IR)]);
    t.hello();
    t.tick_empty(&t.world, 1);
    t.told(0x1234, ef::STATE_STOPPED, ef::END_CLOSED, 3, "logged out: client time-out");
    assert_eq!(Some((ef::el::Hold::Again, 0)), t.hub.waiting(0x1234));
    let at = t.woken_at(0x1234, 2, 200, i64::MAX).expect("run again");
    assert!((2 + AGAIN_FIRST / 2 - 1..=2 + AGAIN_FIRST).contains(&at), "after a while, not at once: tick {at}");
    assert!(t.woken_at(0x1234, at + 1, at + 50, i64::MAX).is_none(), "woken once, its login on its way");
    t.told(0x1234, ef::STATE_RUNNING, ef::END_NONE, 0, "");
    assert_eq!(None, t.hub.waiting(0x1234), "in: waiting no more");
}

#[test]
fn a_login_refused_for_a_passing_reason_is_tried_again_each_time_after_longer() {
    both(a_login_refused_for_a_passing_reason_is_tried_again_each_time_after_longer_on);
}

fn a_login_refused_for_a_passing_reason_is_tried_again_each_time_after_longer_on() {
    use fastrsc_engine_link::waits::AGAIN_MOST;
    let t = T::new();
    t.hub.want(3, &[wanted(0x1234, IR)]);
    t.hello();
    let mut tick = 1;
    let mut waits = Vec::new();
    for _ in 0..8 {
        // The login server busy (16): the database's trouble, which passes.
        t.told(0x1234, ef::STATE_STOPPED, ef::END_REFUSED, 16, "refused: answer 16");
        let at = t.woken_at(0x1234, tick, tick + 2 * AGAIN_MOST, i64::MAX).expect("tried again, never given up");
        waits.push(at - tick);
        tick = at + 1;
    }
    assert_eq!(Some((ef::el::Hold::Again, 7)), t.hub.waiting(0x1234));
    assert!(waits[7] > waits[0] * 4, "backing off: {waits:?}");
    assert!(waits.iter().all(|&w| w <= AGAIN_MOST), "to a cap: {waits:?}");
}

#[test]
fn a_bot_stopped_by_its_owner_or_for_good_is_not_run_again() {
    both(a_bot_stopped_by_its_owner_or_for_good_is_not_run_again_on);
}

fn a_bot_stopped_by_its_owner_or_for_good_is_not_run_again_on() {
    let t = T::new();
    t.hub.want(3, &[wanted(0x1, IR), wanted(0x2, IR), wanted(0x3, IR), wanted(0x4, IR)]);
    t.hello();
    t.told(0x1, ef::STATE_STOPPED, ef::END_REFUSED, 12, "refused: answer 12");
    t.told(0x2, ef::STATE_STOPPED, ef::END_CLOSED, 6, "logged out: banned");
    t.told(0x3, ef::STATE_STOPPED, ef::END_CLOSED, 1, "logged out");
    t.told(0x4, ef::STATE_FAULTED, ef::END_CLOSED, 1, "tick 9: x is not defined");
    for id in 1..=4 {
        assert_eq!(None, t.hub.waiting(id), "bot {id} stops for good");
    }
    // Its owner stops it as it waits: wanted no more, it waits no more.
    t.hub.want(3, &[wanted(0x5, IR)]);
    t.told(0x5, ef::STATE_STOPPED, ef::END_CLOSED, 4, "logged out: connection lost");
    assert!(t.hub.waiting(0x5).is_some());
    t.hub.want(3, &[]);
    assert_eq!(None, t.hub.waiting(0x5));
    let had = t.sent_len();
    for n in 1..400 {
        t.tick_free(&t.world, n, i64::MAX);
    }
    assert!(t.runs_since(had).is_empty(), "none run again: {:?}", t.runs_since(had));
}

#[test]
fn an_idle_logout_is_left_to_its_row_and_a_members_only_refusal_waits_as_the_servers_fault() {
    both(an_idle_logout_is_left_to_its_row_and_a_members_only_refusal_waits_as_the_servers_fault_on);
}

fn an_idle_logout_is_left_to_its_row_and_a_members_only_refusal_waits_as_the_servers_fault_on() {
    let t = T::new();
    t.hub.want(3, &[wanted(0x1, IR), wanted(0x2, IR)]);
    t.hello();
    t.told(0x1, ef::STATE_STOPPED, ef::END_CLOSED, 2, "logged out: idle");
    assert_eq!(None, t.hub.waiting(0x1), "its row waits out its back-off, its realm's reader runs it again");
    t.told(0x2, ef::STATE_STOPPED, ef::END_REFUSED, 15, "refused: answer 15");
    assert_eq!(Some((ef::el::Hold::Again, 0)), t.hub.waiting(0x2));
    let logged = t.logged.lock().unwrap().clone();
    assert!(
        logged.iter().any(|l| l.starts_with("SERVER FAULT: world 3 refused hosted bot 2 as members only")),
        "logged as the server's fault: {logged:?}"
    );
    let had = t.sent_len();
    for n in 1..400 {
        t.tick_free(&t.world, n, i64::MAX);
    }
    let runs = t.runs_since(had);
    assert!(runs.contains(&0x2) && !runs.contains(&0x1), "the refused one tried again, the idle one not: {runs:?}");
}

#[test]
fn a_full_worlds_freed_slots_go_round_the_waiting_owners() {
    both(a_full_worlds_freed_slots_go_round_the_waiting_owners_on);
}

fn a_full_worlds_freed_slots_go_round_the_waiting_owners_on() {
    let t = T::new();
    let many: Vec<Wanted> = (1..=3).map(|i| wanted_of(i, "u1", &format!("a{i}"), IR)).collect();
    let mut all = many.clone();
    all.push(wanted_of(101, "u2", "b1", IR));
    t.hub.want(3, &all);
    t.hello();
    for b in &all {
        t.told(b.id, ef::STATE_STOPPED, ef::END_REFUSED, 14, "refused: answer 14");
    }
    assert_eq!(Some((ef::el::Hold::Full, 0)), t.hub.waiting(1));
    // No slot free: none woken, however long.
    assert_eq!(None, t.woken_at(1, 1, 2000, 0));
    assert_eq!(None, t.woken_at(101, 2000, 2100, 0));
    // A slot a tick: round the owners, each owner's in the order they began to wait.
    let mut order = Vec::new();
    for n in 3000..3010 {
        let had = t.sent_len();
        t.tick_free(&t.world, n, 1);
        for id in t.runs_since(had) {
            t.told(id, ef::STATE_RUNNING, ef::END_NONE, 0, "");
            order.push(id);
        }
    }
    assert_eq!(vec![1, 101, 2, 3], order);
}

#[test]
fn an_owners_bot_leaving_wakes_the_one_their_online_limit_held_back() {
    both(an_owners_bot_leaving_wakes_the_one_their_online_limit_held_back_on);
}

fn an_owners_bot_leaving_wakes_the_one_their_online_limit_held_back_on() {
    let t = T::new();
    t.hub.want(3, &[wanted_of(1, "u1", "a1", IR), wanted_of(2, "u1", "a2", IR)]);
    t.hello();
    t.tick_empty(&t.world, 1);
    t.told(1, ef::STATE_RUNNING, ef::END_NONE, 0, "");
    t.told(2, ef::STATE_STOPPED, ef::END_REFUSED, 6, "refused: answer 6");
    assert_eq!(None, t.woken_at(2, 2, 10, i64::MAX), "not while its owner's limit holds");
    // Its owner's other bot stops for good: its slot frees, and the one held wakes at the next tick.
    t.told(1, ef::STATE_STOPPED, ef::END_CLOSED, 1, "logged out");
    assert_eq!(Some(10), t.woken_at(2, 10, 12, i64::MAX));
}

#[test]
fn a_realm_rebooted_runs_its_bots_again_waiting_or_not() {
    both(a_realm_rebooted_runs_its_bots_again_waiting_or_not_on);
}

fn a_realm_rebooted_runs_its_bots_again_waiting_or_not_on() {
    let t = T::new();
    t.hub.want(4, &[wanted(0x1, IR), wanted(0x2, IR)]);
    t.hello();
    let mut four = t.attach(4, 640, false);
    t.entry_on(
        4,
        ef::STATUS,
        0,
        &out(|o| {
            o.u64(0x1).u8(ef::STATE_STOPPED).u8(ef::END_CLOSED).u8(10).str("logged out: the world restarted").u16(0);
        }),
    );
    assert!(t.hub.waiting(0x1).is_some());
    // The world fails fast and boots again in the process: it leaves the link and joins it again.
    four.close();
    assert_eq!(None, t.hub.waiting(0x1), "its waiters gone with it");
    let had = t.sent_len();
    four = t.attach(4, 640, false);
    let mut runs = t.runs_since(had);
    runs.sort_unstable();
    assert_eq!(vec![0x1, 0x2], runs, "every bot it wants run again");
    drop(four);
}

#[test]
fn a_link_lost_and_another_come_runs_every_bot_wanted_again() {
    both(a_link_lost_and_another_come_runs_every_bot_wanted_again_on);
}

fn a_link_lost_and_another_come_runs_every_bot_wanted_again_on() {
    let t = T::new();
    t.hub.want(3, &[wanted(0x1, IR), wanted(0x2, IR)]);
    t.hello();
    t.told(0x2, ef::STATE_STOPPED, ef::END_CLOSED, 4, "logged out: connection lost");
    t.link.lost();
    assert!(!t.hub.served(3));
    let sent: Arc<Mutex<Vec<ef::Frame>>> = Arc::default();
    let again = t.hub.open(wire::Trusted::grant(), Box::new(TestPeer::new(sent.clone(), Arc::default())), -1, -1);
    deliver(
        &again,
        ef::HELLO,
        out(|o| {
            o.u16(ef::PROTOCOL);
        })
        .as_slice(),
        false,
    );
    assert!(t.hub.served(3));
    let mut runs: Vec<i64> = sent
        .lock()
        .unwrap()
        .iter()
        .filter(|f| f.kind == ef::BOTS)
        .flat_map(|f| match FromServer::decode(f.kind as u8, &f.body) {
            Ok(FromServer::Bots { bots, .. }) => bots,
            _ => panic!("a BOTS frame that reads"),
        })
        .filter_map(|b| if let ef::el::Wanted::Run { bot, .. } = b { Some(bot as i64) } else { None })
        .collect();
    runs.sort_unstable();
    assert_eq!(vec![0x1, 0x2], runs, "the new link told every bot wanted");
}
