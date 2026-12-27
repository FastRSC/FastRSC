//! A hosted-family OPEN on a full world is held, not refused (docs/self-hosted-bots.md §3.3): its OPEN unanswered, it
//! waits in its world's queue, and each tick's end opens again as many as slots free, at most so many a tick, round
//! their users in turn, each user's in the order they came, each try a new connection of the world. A link closing or
//! a CLOSE lets a held one go; a world going down answers each. A deliberate deviation (design §2, D-hosted-family).

mod common;

use common::*;
use fastrsc_bot_transport::wire::{self, In, Out};
use fastrsc_bot_transport::{BotLink, BotTransport, Seats, World};
use fastrsc_engine_link::Hold;
use fastrsc_engine_link::hosted_family::VERSION;
use fastrsc_engine_link::waits::{Slots, WAKES_A_TICK, Waiter};
use fastrsc_net::event::{Connection, NetEvent};
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::Duration;

const WAIT: Duration = Duration::from_secs(10);
const FULL: u8 = 14;

/// A world's game with `free` slots and no player in it.
struct Game {
    free: i64,
}

impl Seats for Game {
    fn self_of(&mut self, _: u32, _: &mut [i32; 4]) -> bool {
        false
    }

    fn interests(&mut self, _: u32, _: i32) {}

    fn free_slots(&mut self) -> i64 {
        self.free
    }
}

struct Fixture {
    transport: Arc<BotTransport>,
    world: Arc<World>,
    events: Arc<Queue<NetEvent>>,
    links: Vec<(Arc<FakePipe>, Arc<BotLink>)>,
    tick: i32,
}

impl Drop for Fixture {
    fn drop(&mut self) {
        self.transport.close();
    }
}

/// Two users' links on one world, each signed in by a session of its own.
fn fixture() -> Fixture {
    let transport = BotTransport::new(settings(64, false), "test");
    let events = Arc::new(Queue::default());
    let sink = events.clone();
    let ordinals = AtomicU32::new(0);
    let world = transport.attach(
        TestHooks::new(1, &[], |_| {}),
        Arc::new(move |e| sink.add(e)),
        Box::new(move || ordinals.fetch_add(1, Ordering::SeqCst)),
    );
    let mut links = Vec::new();
    for session in ["Abcdefghij0123456789", "Zyxwvutsrq9876543210"] {
        let pipe = FakePipe::new();
        let link = BotLink::new(&transport, Box::new(Piped(pipe.clone())), "127.0.0.1", false, false);
        link.start();
        pipe.send(hello("test/1", session, 0, 0));
        assert_eq!(wire::WELCOME, frames(&pipe.next_write())[0].kind());
        links.push((pipe, link));
    }
    Fixture { transport, world, events, links, tick: 0 }
}

fn open(channel: u64, name: &str) -> Vec<u8> {
    control(wire::OPEN, Out::with_capacity(64).uv(channel).uv(1).uv(VERSION as u64).str(name).i64(0).bytes(&[0, 0xFF]))
}

impl Fixture {
    /// The world's next login: its connection and the name it logs in.
    fn login(&self) -> (Arc<dyn Connection>, String) {
        let Some(NetEvent::Accepted(c)) = self.events.poll_within(WAIT) else { panic!("a connection accepted") };
        let Some(NetEvent::Read(_, login)) = self.events.poll_within(WAIT) else { panic!("its login read") };
        let mut name = String::new();
        for &b in &login.payload[5..] {
            if b == b'\n' {
                break;
            }
            name.push(b as char);
        }
        (c, name)
    }

    /// Link `link` opens `name` as channel `channel`, which the world answers full and closes.
    fn held(&self, link: usize, channel: u64, name: &str) -> u32 {
        self.links[link].0.send(open(channel, name));
        let (c, got) = self.login();
        assert_eq!(name, got);
        c.write(vec![FULL]);
        c.close();
        let Some(NetEvent::Closed(_)) = self.events.poll_within(WAIT) else { panic!("its connection closed") };
        c.ordinal()
    }

    /// A tick's end with `free` slots.
    fn tick(&mut self, free: i64) {
        self.tick += 1;
        self.world.at_tick(self.tick);
        self.world.tick_started();
        self.world.flush_point_with(&mut Game { free });
    }

    /// The OPENED frames link `link` has written: each channel's status and code.
    fn opened(&self, link: usize) -> Vec<(u64, u8, u8)> {
        let pipe = &self.links[link].0;
        let mut out = Vec::new();
        while let Some(w) = pipe.writes.poll_within(Duration::from_millis(50)) {
            for f in frames(&w) {
                if !f.data() && f.kind() == wire::OPENED {
                    let mut p = In::new(&f.payload);
                    out.push((p.uv().unwrap(), p.u8().unwrap(), p.u8().unwrap()));
                }
            }
        }
        out
    }

    fn no_login(&self) {
        assert!(
            !matches!(self.events.poll_within(Duration::from_millis(100)), Some(NetEvent::Accepted(_))),
            "no login"
        );
    }
}

#[test]
fn a_full_worlds_held_opens_get_its_slots_round_their_users_each_users_in_the_order_they_came() {
    let mut f = fixture();
    let first = [f.held(0, 0, "a1"), f.held(0, 1, "a2"), f.held(0, 2, "a3"), f.held(1, 0, "b1"), f.held(1, 1, "b2")];
    assert_eq!(5, f.world.held());
    assert!(f.opened(0).is_empty() && f.opened(1).is_empty(), "no OPEN answered while held");
    f.tick(0);
    f.no_login();

    let mut order = Vec::new();
    let mut ordinals = Vec::new();
    for _ in 0..5 {
        f.tick(1);
        let (c, name) = f.login();
        ordinals.push(c.ordinal());
        c.write(vec![0x40]);
        order.push(name);
    }
    assert_eq!(["a1", "b1", "a2", "b2", "a3"], &order[..], "round the users, the one with more no more often");
    assert!(ordinals.iter().all(|o| !first.contains(o)), "each try a new connection: {first:?} then {ordinals:?}");
    assert_eq!(0, f.world.held());
    let opened = |l| f.opened(l).into_iter().map(|(id, status, _)| (id, status)).collect::<Vec<_>>();
    assert_eq!(vec![(0, wire::OK), (1, wire::OK), (2, wire::OK)], opened(0), "each held OPEN answered once in");
    assert_eq!(vec![(0, wire::OK), (1, wire::OK)], opened(1));
}

#[test]
fn a_held_open_is_told_held_and_leaves_the_links_opens_in_flight() {
    let mut f = fixture();
    f.held(0, 3, "a1");
    f.tick(0);
    let mut told = Vec::new();
    while let Some(w) = f.links[0].0.writes.poll_within(Duration::from_millis(200)) {
        for fr in frames(&w) {
            assert!(fr.data() || fr.kind() != wire::OPENED, "no OPENED while held");
            if !fr.data() && fr.kind() == wire::HELD {
                told.push(In::new(&fr.payload).uv().unwrap());
            }
        }
    }
    assert_eq!(vec![3], told, "HELD of its channel, once");
    assert_eq!(0, f.links[0].1.opens_in_flight(), "out of the link's opens in flight");
    assert_eq!(1, f.world.held());
}

#[test]
fn a_held_open_refused_full_again_keeps_its_place_and_no_user_waits_for_ever() {
    let mut f = fixture();
    for n in 0..20 {
        f.held(0, n, &format!("a{n}"));
    }
    f.held(1, 0, "b1");
    // A person takes the slot first: a1 is refused full again, and keeps its place.
    f.tick(1);
    let (c, name) = f.login();
    assert_eq!("a0", name);
    c.write(vec![FULL]);
    c.close();
    let Some(NetEvent::Closed(_)) = f.events.poll_within(WAIT) else { panic!("closed") };
    assert_eq!(21, f.world.held());
    f.tick(1);
    let (c, name) = f.login();
    assert_eq!("b1", name, "the other user's turn, behind twenty of one user's");
    c.write(vec![0x40]);
    f.tick(1);
    let (_, name) = f.login();
    assert_eq!("a0", name, "then its own again, first of its user's");
}

#[test]
fn slots_open_at_most_so_many_held_opens_a_tick() {
    let mut f = fixture();
    for n in 0..(WAKES_A_TICK as u64 + 3) {
        f.held(0, n, &format!("a{n}"));
    }
    f.tick(1000);
    for _ in 0..WAKES_A_TICK {
        f.login().0.write(vec![0x40]);
    }
    f.no_login();
    f.tick(1000);
    for _ in 0..3 {
        f.login().0.write(vec![0x40]);
    }
}

#[test]
fn a_held_open_goes_with_its_link_or_its_close() {
    let mut f = fixture();
    f.held(0, 0, "a1");
    f.held(1, 0, "b1");
    f.held(1, 1, "b2");
    f.links[0].0.end();
    assert!(until(WAIT, || f.world.held() == 2), "its link's held OPEN let go");
    f.links[1].0.send(control(wire::CLOSE, Out::with_capacity(8).uv(0)));
    assert!(until(WAIT, || f.world.held() == 1), "a CLOSE lets it go");
    f.tick(10);
    let (_, name) = f.login();
    assert_eq!("b2", name, "only the one still held is opened again");
    f.no_login();
    assert!(!f.world.slots().lock().waits(Waiter::Open(1)), "out of the queue");
}

#[test]
fn a_world_going_down_answers_its_held_opens() {
    let f = fixture();
    f.held(0, 0, "a1");
    f.world.close();
    let opened = f.opened(0);
    assert_eq!(vec![(0, wire::NO_WORLD, BotTransport::code(VERSION, 24) as u8)], opened);
    assert_eq!(0, f.world.held());
}

#[test]
fn a_held_open_waits_in_the_order_its_world_shares_with_our_engines_bots() {
    let mut f = fixture();
    let slots = Arc::new(Slots::default());
    f.world.share_slots(slots.clone());
    slots.lock().wait(Waiter::Bot(7), 1, "u42", Hold::Full, 0);
    f.held(0, 0, "a1");
    // The hub's bot came first: the first slot is its, the next the held OPEN's.
    f.tick(1);
    f.no_login();
    assert_eq!(vec![Waiter::Bot(7)], slots.woken(1, f.tick, 1, Waiter::is_bot), "the hub takes its own");
    slots.lock().done(Waiter::Bot(7));
    f.tick(1);
    assert_eq!("a1", f.login().1);
}
