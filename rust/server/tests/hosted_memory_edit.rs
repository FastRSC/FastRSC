//! `HostedMemoryEditTest`'s translation: the website's asks of kept memory (docs/hosted-engine.md §10.1) over a world
//! with no game behind it and an engine the test plays: each taken to whoever owns the store, a seat's fleet, a let-go
//! seat's copy or the rows, which are written by compare-and-write and made again on a race; a store passing between
//! owners waited for; and a bot's load during a row's edit read again.
//! A deliberate deviation (design §2, D-hosted-engine).

#![cfg(feature = "host")]

use fastrsc_engine_link::wire;
use fastrsc_map::json::Node;
use fastrsc_net::event::{Connection, NetEvent, Sink};
use fastrsc_server::net::engine_frames::{self as ef, FromServer, In, Out, ToServer};
use fastrsc_server::net::engine_link::{EngineLink, Peer};
use fastrsc_server::net::engine_links::EngineLinks;
use fastrsc_server::net::engine_world::{self, EngineWorld, Hooks};
use fastrsc_server::net::hosted_engine::TickHooks;
use fastrsc_server::net::hosted_memory_asks::{self, HostedMemoryAsks};
use fastrsc_server::net::hosted_seat::{self, HostedSeat};
use fastrsc_server::persist::character_row::RowRef;
use fastrsc_server::persist::character_store::CharacterStore;
use fastrsc_server::persist::completion::Completion;
use fastrsc_server::persist::hosted_memory::{self, Kept, Loaded, User};
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

const USER: i64 = 4;

type Done = Box<dyn FnOnce(Option<Loaded>) + Send>;

struct WorldHooks;

impl Hooks for WorldHooks {
    fn client_version(&self) -> i32 {
        10009
    }

    fn limits(&self) -> Vec<u8> {
        Vec::new()
    }

    fn reattach(&self, _seat: u32, done: Box<dyn FnOnce(bool) + Send>) {
        done(true);
    }

    fn log(&self, _line: &str) {}
}

/// A tick's hooks: every seat in the world at (130, 650), index 12; each read of a seat's memory onto `reads`.
struct Ticks {
    reads: Arc<Mutex<Vec<Option<Done>>>>,
}

impl TickHooks for Ticks {
    fn self_of(&mut self, _seat: u32, out: &mut [i32; 4]) -> bool {
        *out = [12, 130, 650, ef::WALKING];
        true
    }

    fn hidden_npcs(&mut self, _seat: u32, _out: &mut Vec<i32>) {}

    fn check_view(&mut self, _seat: u32, _records: &mut Out) {}

    fn interests(&mut self, _seat: u32, _interests: i32) {}

    fn load_memory(&mut self, _seat: u32, done: Done) {
        self.reads.lock().unwrap().push(Some(done));
    }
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
}

impl Peer for TestPeer {
    fn send(&self, m: FromServer) {
        told(&m, &self.wire, &self.sent);
    }

    fn close(&self) {}
}

/// A replace asked: character id, world, what was read, the kept store and the user's memory.
type Replaced = (i64, i32, Loaded, Kept, User);

#[derive(Default)]
struct Rows {
    now: Mutex<Option<Loaded>>,
    refuse: AtomicBool,
    replaced: Mutex<Vec<Replaced>>,
}

impl CharacterStore for Rows {
    fn load(&self, _username: &str) -> Completion<Option<RowRef>> {
        unimplemented!()
    }

    fn create(&self, _c: fastrsc_server::persist::new_character::NewCharacter) -> Completion<RowRef> {
        unimplemented!()
    }

    fn registered_since(&self, _ip: &str, _since_sec: i64) -> Completion<i32> {
        unimplemented!()
    }

    fn usernames(&self) -> Completion<Vec<String>> {
        unimplemented!()
    }

    fn accounts(&self) -> Completion<Vec<fastrsc_server::persist::character_store::Account>> {
        unimplemented!()
    }

    fn save(&self, _row: RowRef) -> Completion<()> {
        unimplemented!()
    }

    fn save_max_skill(&self, _id: i64, _skill: i32, _max: i32) -> Completion<()> {
        unimplemented!()
    }

    fn hosted_memory_rows(
        &self,
        _user_id: i64,
        _character_id: i64,
        _character: &str,
        _world: i32,
    ) -> Completion<Loaded> {
        Completion::done(self.now.lock().unwrap().clone().expect("rows"))
    }

    fn hosted_memory_replace(
        &self,
        _user_id: i64,
        character_id: i64,
        _character: &str,
        world: i32,
        was: Loaded,
        kept: Kept,
        user: User,
    ) -> Completion<bool> {
        self.replaced.lock().unwrap().push((character_id, world, was, kept, user));
        Completion::done(!self.refuse.load(Ordering::SeqCst))
    }

    fn close(&self) {}
}

struct T {
    events: Arc<Mutex<Vec<NetEvent>>>,
    reads: Arc<Mutex<Vec<Option<Done>>>>,
    sent: Arc<Mutex<Vec<ef::Frame>>>,
    _hub: Arc<EngineLinks>,
    world: Arc<EngineWorld>,
    link: Arc<EngineLink>,
    rows: Arc<Rows>,
    memory: Arc<HostedMemoryAsks>,
    answers: Arc<Mutex<Vec<Node>>>,
}

fn rows_now() -> Loaded {
    Loaded {
        user_id: USER,
        bot: Kept::EMPTY,
        world: Kept { base: vec![1], log: vec![2], kept: 3 },
        user: User { version: 5, bytes: vec![9], kept: 1 },
    }
}

fn empty() -> Loaded {
    Loaded { user_id: USER, bot: Kept::EMPTY, world: Kept::EMPTY, user: User::NONE }
}

impl T {
    fn new() -> T {
        let events: Arc<Mutex<Vec<NetEvent>>> = Arc::default();
        let sent: Arc<Mutex<Vec<ef::Frame>>> = Arc::default();
        let ordinals = Arc::new(AtomicU32::new(7));
        let hub = EngineLinks::new(Arc::new(|_| {}));
        let to = events.clone();
        let sink: Sink = Arc::new(move |e| to.lock().unwrap().push(e));
        let world = hub
            .attach(3, 640, sink, Box::new(move || ordinals.fetch_add(1, Ordering::SeqCst)), Box::new(WorldHooks))
            .expect("a world attached");
        let peer = TestPeer {
            wire: Mutex::new((wire::ServerEnd::new(wire::Trusted::grant()), wire::EngineEnd::new())),
            sent: sent.clone(),
        };
        ENGINES.with_borrow_mut(HashMap::clear);
        let link = hub.open(wire::Trusted::grant(), Box::new(peer), -1, -1);
        let rows = Arc::new(Rows { now: Mutex::new(Some(rows_now())), ..Rows::default() });
        let memory = hub.memory(rows.clone());
        T { events, reads: Arc::default(), sent, _hub: hub, world, link, rows, memory, answers: Arc::default() }
    }

    fn feed(&self, kind: i32, body: &Out) {
        deliver(&self.link, kind, body.as_slice(), false);
    }

    fn entry(&self, kind: i32, seat: i32, body: &Out) {
        let b = body.as_slice();
        let mut o = Out::new();
        o.u16(3).u32(1).u32(1).u8(kind).u32(i64::from(seat)).u16(b.len() as i32).bytes(b);
        self.feed(ef::COMMANDS, &o);
    }

    fn hello(&self) {
        let mut o = Out::new();
        o.u16(ef::PROTOCOL);
        self.feed(ef::HELLO, &o);
    }

    fn tick(&self, tick: i32) {
        self.world.tick_end(tick, None, &mut Ticks { reads: self.reads.clone() });
    }

    /// Seat `seat`, character `name`, opened and in the world, its memory read and not yet back.
    fn seat(&self, seat: i32, name: &str, tick: i32) -> Arc<HostedSeat> {
        let mut o = Out::new();
        o.str(name).str("Token").str("").u16(0xFF);
        self.entry(ef::OPEN, seat, &o);
        let s = self
            .events
            .lock()
            .unwrap()
            .iter()
            .filter_map(|e| match e {
                NetEvent::Accepted(c) => c.opened().and_then(|o| o.downcast::<HostedSeat>().ok()),
                _ => None,
            })
            .find(|s| s.st().id == seat)
            .expect("the seat accepted");
        s.write(vec![0x40]);
        s.joined(true);
        self.tick(tick);
        s
    }

    fn read_back(&self, m: Loaded) {
        let done = self.reads.lock().unwrap().last_mut().expect("a read").take().expect("a read not answered yet");
        done(Some(m));
    }

    fn send(&self, msg: &str) {
        let answers = self.answers.clone();
        self.memory.ask(
            &Node::parse(msg).unwrap(),
            Box::new(move |json| answers.lock().unwrap().push(Node::parse(&json).unwrap())),
        );
    }

    fn last_answer(&self) -> Node {
        self.answers.lock().unwrap().last().expect("an answer").clone()
    }

    fn outcome(&self) -> String {
        self.last_answer().path("outcome").as_string_or("").to_string()
    }

    fn outcomes(&self) -> Vec<String> {
        self.answers.lock().unwrap().iter().map(|j| j.path("outcome").as_string_or("").to_string()).collect()
    }

    fn asked(&self) -> usize {
        self.sent.lock().unwrap().iter().filter(|f| f.kind == ef::MEMORY_ASK).count()
    }

    /// The last MEMORY ask the engine was sent.
    fn last_ask(&self) -> Asked {
        let f = self.sent.lock().unwrap().last().expect("a frame sent").clone();
        assert_eq!(ef::MEMORY_ASK, f.kind);
        let mut i = In::new(&f.body);
        let ask = i.u32().unwrap() as i32;
        let op = i.u8().unwrap();
        let store = i.u8().unwrap();
        let world = i.u16().unwrap();
        let seat = i.u32().unwrap() as i32;
        let user = i.str().unwrap();
        let _character = i.str().unwrap();
        let mut bytes = || {
            let n = i.u32().unwrap() as usize;
            i.bytes(n).unwrap()
        };
        let base = bytes();
        let log = bytes();
        let edits = String::from_utf8(bytes()).unwrap();
        Asked { ask, op, store, world, seat, user, base, log, edits }
    }

    fn answer_part(&self, ask: i32, outcome: i32, version: i64, part: i32, bytes: &[u8]) {
        let tree = br#"{"t":"obj","id":1,"items":[]}"#;
        let mut o = Out::new();
        o.u32(i64::from(ask)).u8(outcome).u64(version).u32(10).u32(65536).str("");
        o.u32(tree.len() as i64).bytes(tree).u8(part).u32(bytes.len() as i64).bytes(bytes);
        self.feed(ef::MEMORY_ANSWER, &o);
    }

    fn answer(&self, ask: i32, outcome: i32, version: i64, bytes: &[u8]) {
        self.answer_part(ask, outcome, version, ef::PART_BASE, bytes);
    }

    fn replaced(&self) -> Vec<Replaced> {
        self.rows.replaced.lock().unwrap().clone()
    }
}

/// Waits, up to past the asks' own wait, for `done`.
fn wait_for(done: impl Fn() -> bool) {
    let by = Instant::now() + Duration::from_millis(2 * hosted_memory_asks::WAIT_MS);
    while !done() {
        assert!(Instant::now() < by, "waited past the asks' own wait");
        std::thread::sleep(Duration::from_millis(5));
    }
}

struct Asked {
    ask: i32,
    op: i32,
    store: i32,
    world: i32,
    seat: i32,
    user: String,
    base: Vec<u8>,
    log: Vec<u8>,
    edits: String,
}

fn ask(store: &str) -> String {
    let more = match store {
        "world" => r#","world":3"#,
        "bot" => r#","characterId":77,"character":"alice""#,
        _ => "",
    };
    format!(r#"{{"op":"memory","id":11,"user":{USER},"store":"{store}"{more}}}"#)
}

fn edit(store: &str) -> String {
    let a = ask(store);
    format!(r#"{},"edits":[{{"clear":true}}]}}"#, &a[..a.len() - 1])
}

#[test]
fn a_store_a_seat_holds_is_asked_of_its_fleet_and_answered_live() {
    both(a_store_a_seat_holds_is_asked_of_its_fleet_and_answered_live_on);
}

fn a_store_a_seat_holds_is_asked_of_its_fleet_and_answered_live_on() {
    let t = T::new();
    t.hello();
    t.seat(7, "alice", 1);
    t.read_back(empty());
    t.send(&edit("bot"));
    let a = t.last_ask();
    assert_eq!(ef::EDIT, a.op);
    assert_eq!(ef::STORE_BOT, a.store);
    assert_eq!(3, a.world);
    assert_eq!(7, a.seat, "the seat's");
    assert_eq!("u4", a.user);
    assert!(a.base.is_empty(), "its fleet holds the store");
    assert_eq!(r#"[{"clear":true}]"#, a.edits);
    t.answer(a.ask, ef::MEMORY_DONE, 0x1234, &[]);
    let got = t.last_answer();
    assert_eq!(11, got.path("id").as_int_or(-1));
    assert_eq!("done", got.path("outcome").as_string_or(""));
    assert_eq!("0000000000001234", got.path("version").as_string_or(""));
    assert!(got.path("live").as_boolean_or(false));
    assert_eq!("obj", got.path("tree").path("t").as_string_or(""));
    assert!(t.replaced().is_empty(), "the fleet's store is the engine's to save");
    t.send(&edit("user"));
    assert_eq!(7, t.last_ask().seat, "the user's memory too, held with the seat");
}

#[test]
fn a_fleet_that_let_go_of_the_store_since_has_it_asked_of_where_it_is_now() {
    both(a_fleet_that_let_go_of_the_store_since_has_it_asked_of_where_it_is_now_on);
}

fn a_fleet_that_let_go_of_the_store_since_has_it_asked_of_where_it_is_now_on() {
    let t = T::new();
    t.hello();
    t.seat(7, "alice", 1);
    t.read_back(empty());
    t.send(&edit("world"));
    t.answer(t.last_ask().ask, ef::MEMORY_NOT_HELD, 0, &[]);
    wait_for(|| t.asked() == 2);
    assert_eq!(7, t.last_ask().seat, "its seat's fleet, asked again");
    t.answer(t.last_ask().ask, ef::MEMORY_DONE, 2, &[]);
    assert_eq!("done", t.outcome());
}

#[test]
fn a_bot_whose_seat_is_yet_to_hold_its_memory_is_waited_for_and_then_asked_of_its_fleet() {
    both(a_bot_whose_seat_is_yet_to_hold_its_memory_is_waited_for_and_then_asked_of_its_fleet_on);
}

fn a_bot_whose_seat_is_yet_to_hold_its_memory_is_waited_for_and_then_asked_of_its_fleet_on() {
    let t = T::new();
    t.hello();
    t.seat(7, "alice", 1);
    t.send(&edit("bot"));
    assert_eq!(0, t.asked(), "not yet");
    t.read_back(empty());
    wait_for(|| t.asked() == 1);
    assert_eq!(7, t.last_ask().seat, "the seat's fleet, once it holds the store");
    t.answer(t.last_ask().ask, ef::MEMORY_DONE, 2, &[]);
    assert_eq!("done", t.outcome());
}

#[test]
fn a_store_that_does_not_settle_within_its_while_is_unavailable() {
    both(a_store_that_does_not_settle_within_its_while_is_unavailable_on);
}

fn a_store_that_does_not_settle_within_its_while_is_unavailable_on() {
    let t = T::new();
    t.hello();
    t.seat(7, "alice", 1);
    t.send(&edit("bot"));
    let at = Instant::now();
    wait_for(|| !t.answers.lock().unwrap().is_empty());
    assert_eq!("unavailable", t.outcome());
    assert!(at.elapsed() >= Duration::from_millis(hosted_memory_asks::SETTLE_MS - 100), "after its while");
    assert_eq!(0, t.asked());
}

#[test]
fn a_store_a_let_go_seat_holds_is_edited_in_its_copy_which_its_next_save_writes() {
    both(a_store_a_let_go_seat_holds_is_edited_in_its_copy_which_its_next_save_writes_on);
}

fn a_store_a_let_go_seat_holds_is_edited_in_its_copy_which_its_next_save_writes_on() {
    let t = T::new();
    t.hello();
    let s = t.seat(7, "alice", 1);
    t.read_back(Loaded {
        user_id: USER,
        bot: Kept { base: vec![3], log: vec![4], kept: 2 },
        world: Kept { base: vec![1], log: vec![], kept: 1 },
        user: User { version: 5, bytes: vec![9], kept: 1 },
    });
    t.entry(ef::DETACH, 7, &Out::new());
    assert_eq!(hosted_seat::State::Detached, s.st().state);
    t.send(&edit("bot"));
    let a = t.last_ask();
    assert_eq!(0, a.seat, "no seat: the copy, sent");
    assert_eq!(vec![3], a.base);
    assert_eq!(vec![4], a.log);
    t.answer_part(a.ask, ef::MEMORY_DONE, 6, ef::PART_LOG, &[5, 5]);
    assert_eq!("done", t.outcome());
    assert!(!t.last_answer().path("live").as_boolean_or(true));
    t.send(&edit("world"));
    t.answer_part(t.last_ask().ask, ef::MEMORY_DONE, 7, ef::PART_BASE, &[8]);
    t.send(&edit("user"));
    let a = t.last_ask();
    assert_eq!(vec![0, 0, 0, 0, 0, 0, 0, 5, 9], a.base, "the user's held, its version first");
    t.answer_part(a.ask, ef::MEMORY_DONE, 8, ef::PART_BASE, &[0, 0, 0, 0, 0, 0, 0, 6, 2]);
    assert!(t.replaced().is_empty(), "no row written");
    let saved = t.world.take(&s, hosted_memory::PERIODIC).expect("a save");
    assert_eq!(vec![3], saved.bot.as_ref().unwrap().base);
    assert_eq!(vec![4, 5, 5], saved.bot.as_ref().unwrap().log, "the edit as its log's next part");
    assert_eq!(10, saved.bot.as_ref().unwrap().kept, "what the engine's answer says it takes");
    assert_eq!(vec![8], saved.world_memory.as_ref().unwrap().base);
    assert_eq!(10, saved.world_memory.as_ref().unwrap().kept);
    assert_eq!(6, saved.user.as_ref().unwrap().version);
    assert_eq!(vec![2], saved.user.as_ref().unwrap().bytes);
    assert_eq!(10, saved.user.as_ref().unwrap().kept);
}

#[test]
fn a_bot_that_logged_out_with_its_memory_unsaved_has_its_edit_wait_for_the_save_then_made_on_the_row() {
    both(a_bot_that_logged_out_with_its_memory_unsaved_has_its_edit_wait_for_the_save_then_made_on_the_row_on);
}

fn a_bot_that_logged_out_with_its_memory_unsaved_has_its_edit_wait_for_the_save_then_made_on_the_row_on() {
    let t = T::new();
    t.hello();
    let s = t.seat(7, "alice", 1);
    t.read_back(empty());
    let mut o = Out::new();
    o.u8(ef::STORE_BOT).u8(ef::PART_BASE).u8(1).u64(8).u8(4).u8(4);
    t.entry(ef::MEMORY, 7, &o);
    t.tick(2);
    s.close();
    t.send(&edit("bot"));
    assert_eq!(0, t.asked(), "its final save is yet to be taken");
    let last = t.world.take(&s, hosted_memory::FINAL).expect("the final save");
    assert_eq!(vec![4, 4], last.bot.as_ref().unwrap().base);
    assert_eq!(8, last.bot.as_ref().unwrap().kept);
    assert_eq!(0, t.asked(), "nor stored");
    t.world.stored(&last);
    wait_for(|| t.asked() == 1);
    assert_eq!(0, t.last_ask().seat, "the row's, once its save is stored");
    t.answer_part(t.last_ask().ask, ef::MEMORY_DONE, 3, ef::PART_LOG, &[6]);
    assert_eq!("done", t.outcome());
    assert_eq!(1, t.replaced().len());
}

#[test]
fn a_store_none_holds_is_read_from_its_rows_and_shown_by_the_engine_with_no_seat() {
    both(a_store_none_holds_is_read_from_its_rows_and_shown_by_the_engine_with_no_seat_on);
}

fn a_store_none_holds_is_read_from_its_rows_and_shown_by_the_engine_with_no_seat_on() {
    let t = T::new();
    t.hello();
    t.send(&ask("user"));
    let a = t.last_ask();
    assert_eq!(ef::SHOW, a.op);
    assert_eq!(0, a.seat, "no seat");
    assert_eq!(vec![0, 0, 0, 0, 0, 0, 0, 5, 9], a.base, "the row, its version first");
    t.answer(a.ask, ef::MEMORY_DONE, 0x77, &[]);
    assert_eq!("done", t.outcome());
    assert!(!t.last_answer().path("live").as_boolean_or(true));
    t.send(&ask("world"));
    let a = t.last_ask();
    assert_eq!(vec![1], a.base);
    assert_eq!(vec![2], a.log);
}

#[test]
fn a_rows_edit_is_appended_by_compare_and_write_and_made_again_where_it_changed_since() {
    both(a_rows_edit_is_appended_by_compare_and_write_and_made_again_where_it_changed_since_on);
}

fn a_rows_edit_is_appended_by_compare_and_write_and_made_again_where_it_changed_since_on() {
    let t = T::new();
    t.hello();
    t.send(&edit("world"));
    t.answer_part(t.last_ask().ask, ef::MEMORY_DONE, 4, ef::PART_LOG, &[8, 8]);
    assert_eq!("done", t.outcome());
    {
        let replaced = t.replaced();
        let (_, world, was, kept, _) = replaced.last().expect("a replace");
        assert_eq!(3, *world);
        assert_eq!(rows_now(), *was, "over what was read");
        assert_eq!(vec![1], kept.base);
        assert_eq!(vec![2, 8, 8], kept.log, "appended to its log");
        assert_eq!(10, kept.kept, "what the engine's answer says it takes");
    }
    t.send(&edit("world"));
    t.answer_part(t.last_ask().ask, ef::MEMORY_DONE, 4, ef::PART_BASE, &[7]);
    {
        let replaced = t.replaced();
        let kept = &replaced.last().expect("a replace").3;
        assert_eq!(vec![7], kept.base, "a new base");
        assert!(kept.log.is_empty());
    }
    t.send(&edit("user"));
    t.answer(t.last_ask().ask, ef::MEMORY_DONE, 4, &[0, 0, 0, 0, 0, 0, 0, 6, 1]);
    {
        let replaced = t.replaced();
        let u = &replaced.last().expect("a replace").4;
        assert_eq!(6, u.version);
        assert_eq!(vec![1], u.bytes);
        assert_eq!(10, u.kept);
    }
    // A race: the row changed between its read and the write. Read again and made again on it, never refused.
    t.rows.refuse.store(true, Ordering::SeqCst);
    let before = t.asked();
    t.send(&edit("bot"));
    t.answer_part(t.last_ask().ask, ef::MEMORY_DONE, 4, ef::PART_LOG, &[1]);
    wait_for(|| t.asked() == before + 2);
    t.rows.refuse.store(false, Ordering::SeqCst);
    t.answer_part(t.last_ask().ask, ef::MEMORY_DONE, 5, ef::PART_LOG, &[1]);
    assert_eq!("done", t.outcome());
    assert_eq!(vec!["done"; 4], t.outcomes(), "one answer an edit, none stale");
}

#[test]
fn a_users_memory_the_engine_changed_where_it_holds_it_is_written_over_an_earlier_version_alone() {
    both(a_users_memory_the_engine_changed_where_it_holds_it_is_written_over_an_earlier_version_alone_on);
}

fn a_users_memory_the_engine_changed_where_it_holds_it_is_written_over_an_earlier_version_alone_on() {
    let t = T::new();
    t.hello();
    t.send(&edit("user"));
    t.rows.refuse.store(true, Ordering::SeqCst);
    *t.rows.now.lock().unwrap() = Some(Loaded { user: User { version: 9, bytes: vec![3], kept: 1 }, ..empty() });
    t.answer_part(t.last_ask().ask, ef::MEMORY_DONE, 4, ef::MEMORY_LIVE, &[0, 0, 0, 0, 0, 0, 0, 8, 1]);
    assert_eq!("done", t.outcome(), "the row stored past it since: done");
    assert_eq!(1, t.replaced().len(), "not made again");
    assert_eq!(1, t.asked());
}

#[test]
fn the_engines_refusal_of_an_edit_past_a_limit_is_passed_on_and_nothing_written() {
    both(the_engines_refusal_of_an_edit_past_a_limit_is_passed_on_and_nothing_written_on);
}

fn the_engines_refusal_of_an_edit_past_a_limit_is_passed_on_and_nothing_written_on() {
    let t = T::new();
    t.hello();
    t.send(&edit("user"));
    let n = t.last_ask().ask;
    let mut o = Out::new();
    o.u32(i64::from(n)).u8(ef::MEMORY_REFUSED).u64(3).u32(70_000).u32(65536).str("past MAX_SHARED").u32(0);
    o.u8(ef::PART_BASE).u32(0);
    t.feed(ef::MEMORY_ANSWER, &o);
    assert_eq!("refused", t.outcome());
    assert_eq!("past MAX_SHARED", t.last_answer().path("why").as_string_or(""));
    assert!(t.replaced().is_empty());
}

#[test]
fn an_ask_past_the_edits_limits_is_refused_before_the_engine_and_one_past_the_asks_waiting_unavailable() {
    both(an_ask_past_the_edits_limits_is_refused_before_the_engine_and_one_past_the_asks_waiting_unavailable_on);
}

fn an_ask_past_the_edits_limits_is_refused_before_the_engine_and_one_past_the_asks_waiting_unavailable_on() {
    let t = T::new();
    t.hello();
    let a = ask("user");
    let head = &a[..a.len() - 1];
    let clears = vec![r#"{"clear":true}"#; hosted_memory_asks::EDITS_MOST + 1].join(",");
    t.send(&format!(r#"{head},"edits":[{clears}]}}"#));
    assert_eq!("refused", t.outcome());
    let big = "x".repeat(hosted_memory_asks::EDIT_BYTES);
    t.send(&format!(r#"{head},"edits":[{{"set":{{"t":"text","v":"{big}"}}}}]}}"#));
    assert_eq!("refused", t.outcome());
    assert_eq!(0, t.asked());
    for _ in 0..hosted_memory_asks::MOST {
        t.send(&ask("user"));
    }
    let before = t.answers.lock().unwrap().len();
    t.send(&ask("user"));
    assert_eq!(before + 1, t.answers.lock().unwrap().len());
    assert_eq!("unavailable", t.outcome());
}

#[test]
fn a_bots_load_that_comes_back_while_its_users_rows_are_edited_is_read_again() {
    both(a_bots_load_that_comes_back_while_its_users_rows_are_edited_is_read_again_on);
}

fn a_bots_load_that_comes_back_while_its_users_rows_are_edited_is_read_again_on() {
    let t = T::new();
    t.hello();
    t.send(&edit("user"));
    let n = t.last_ask().ask;
    let s = t.seat(7, "alice", 1);
    t.read_back(Loaded { user: User { version: 5, bytes: vec![9], kept: 1 }, ..empty() });
    assert_ne!(hosted_seat::Memory::Held, s.st().memory, "read before the edit was written");
    t.answer(n, ef::MEMORY_DONE, 4, &[0, 0, 0, 0, 0, 0, 0, 6, 1]);
    assert_eq!("done", t.outcome());
    for tick in 2..=1 + engine_world::MEMORY_AGAIN {
        t.tick(tick);
    }
    assert_eq!(2, t.reads.lock().unwrap().len(), "read again");
    t.read_back(Loaded { user: User { version: 6, bytes: vec![1], kept: 1 }, ..empty() });
    assert_eq!(hosted_seat::Memory::Held, s.st().memory, "a read asked after the edit stands");
}
