//! The hosted family on a launcher link (docs/self-hosted-bots.md §3): an OPEN of version 20001 logs its user's
//! character in as the custom client, with the link's session, at the world's limits; its DATA is a seat's messages,
//! a SEAT a flush point and a CONTROL before its close out, COMMAND and INTEREST in, and any other type breaks the
//! link's protocol. A deliberate deviation (design §2, D-hosted-family).

mod common;

use common::*;
use fastrsc_bot_transport::wire::{self, In, Out};
use fastrsc_bot_transport::{BotChannel, BotLink, BotTransport, Seats, World};
use fastrsc_engine_link::hosted_family::{self, COMMAND, INTEREST};
use fastrsc_engine_link::{CLOSED, IN_WORLD, WALKING};
use fastrsc_net::event::{Connection, NetEvent};
use std::sync::Arc;
use std::time::Duration;

const WAIT: Duration = Duration::from_secs(10);

struct Fixture {
    /// The link's WELCOME, its body.
    welcome: Vec<u8>,
    transport: Arc<BotTransport>,
    world: Arc<World>,
    events: Arc<Queue<NetEvent>>,
    pipe: Arc<FakePipe>,
    _link: Arc<BotLink>,
}

impl Drop for Fixture {
    fn drop(&mut self) {
        self.transport.close();
    }
}

/// A world's game, its one player in the world at `at` or not.
#[derive(Default)]
struct Game {
    at: Option<[i32; 4]>,
    interests: Vec<(u32, i32)>,
}

impl Seats for Game {
    fn self_of(&mut self, _ordinal: u32, out: &mut [i32; 4]) -> bool {
        self.at.inspect(|at| *out = *at).is_some()
    }

    fn interests(&mut self, ordinal: u32, interests: i32) {
        self.interests.push((ordinal, interests));
    }
}

fn fixture() -> Fixture {
    fixture_asking(0)
}

/// A link whose HELLO asks for `capabilities`.
fn fixture_asking(capabilities: u64) -> Fixture {
    let transport = BotTransport::new(settings(64, false), "test");
    let events = Arc::new(Queue::default());
    let sink = events.clone();
    let world = transport.attach(TestHooks::new(1, &[], |_| {}), Arc::new(move |e| sink.add(e)), Box::new(|| 7));
    let pipe = FakePipe::new();
    let link = BotLink::new(&transport, Box::new(Piped(pipe.clone())), "127.0.0.1", false, false);
    link.start();
    pipe.send(hello("test/1", SESSION, capabilities, 0));
    let welcome = frames(&pipe.next_write()).swap_remove(0);
    assert_eq!(wire::WELCOME, welcome.kind());
    Fixture { welcome: welcome.payload, transport, world, events, pipe, _link: link }
}

fn open(channel: u64, version: u64, limits: &[u8]) -> Vec<u8> {
    control(wire::OPEN, Out::with_capacity(64).uv(channel).uv(1).uv(version).str("alice").i64(0).bytes(limits))
}

impl Fixture {
    /// Channel 0 opened for alice, caring about `interests`, its login read by the world and answered OK.
    fn opened(&self, interests: u16) -> Arc<BotChannel> {
        self.pipe.send(open(0, hosted_family::VERSION as u64, &interests.to_be_bytes()));
        let Some(NetEvent::Accepted(_)) = self.events.poll_within(WAIT) else { panic!("the channel accepted") };
        let Some(NetEvent::Read(_, login)) = self.events.poll_within(WAIT) else { panic!("its login read") };
        assert_eq!(
            &BotTransport::login_frame(10009, "alice", SESSION, 0, &[])[3..],
            &login.payload[..],
            "the custom client's login at the world's version and limits, with the link's session"
        );
        let c = self.world.channel("alice").expect("the channel");
        c.write(vec![0x40]);
        c.joined(true);
        let opened = frames(&self.pipe.next_write());
        assert_eq!(wire::OPENED, opened[0].kind());
        let mut p = In::new(&opened[0].payload);
        assert_eq!((0, wire::OK), (p.uv().unwrap(), p.u8().unwrap()));
        c
    }

    /// The DATA frames of the next write, by channel.
    fn data(&self) -> Vec<(i32, Vec<u8>)> {
        frames(&self.pipe.next_write()).into_iter().filter(|f| f.data()).map(|f| (f.channel(), f.payload)).collect()
    }

    /// The ERROR that ends the link, its code.
    fn error(&self) -> u64 {
        let f = frames(&self.pipe.next_write());
        let e = f.iter().find(|f| !f.data() && f.kind() == wire::ERROR).expect("an ERROR");
        In::new(&e.payload).uv().unwrap()
    }
}

#[test]
fn a_hosted_family_channel_plays_its_users_character_as_a_seat() {
    let f = fixture();
    let c = f.opened(0xFF);
    assert!(c.hosted(), "a hosted connection to the world");
    assert_eq!(0xFF, c.interests());

    let mut game = Game { at: Some([5, 120, 648, i32::from(WALKING)]), ..Game::default() };
    f.world.at_tick(77);
    f.world.tick_started();
    c.write(vec![1, 2, 3]);
    f.world.flush_point_with(&mut game);
    assert_eq!(
        vec![(0, hosted_family::seat(77, IN_WORLD | WALKING, 5, 120, 648, &[1, 2, 3]))],
        f.data(),
        "what the world wrote in the tick, as one SEAT at its flush point"
    );
    f.world.tick_started();
    f.world.flush_point_with(&mut game);
    assert_eq!(vec![(0, hosted_family::seat(77, IN_WORLD | WALKING, 5, 120, 648, &[]))], f.data(), "one each tick");

    f.pipe.send(data(0, &hosted_family::message(COMMAND, &[9, 1, 2])));
    let Some(NetEvent::Read(_, command)) = f.events.poll_within(WAIT) else { panic!("its command read") };
    assert_eq!((9, vec![1, 2], true), (command.opcode, command.payload, command.hosted), "as a hosted seat's command");

    assert!(f.pipe.feed(data(0, &hosted_family::message(INTEREST, &[0, 0x0F]))));
    assert_eq!(0x0F, c.interests());
    f.world.tick_started();
    f.world.flush_point_with(&mut game);
    assert_eq!(vec![(7, 0x0F)], game.interests, "applied to its records at the next flush point");
    f.data();

    c.write(vec![4]);
    c.closing_for(13);
    Connection::close(c.as_ref());
    let mut out = Vec::new();
    while !out.iter().any(|f: &wire::Frame| !f.data() && f.kind() == wire::CLOSED) {
        out.extend(frames(&f.pipe.next_write()));
    }
    let data: Vec<_> = out.iter().filter(|f| f.data()).map(|f| f.payload.clone()).collect();
    assert_eq!(
        vec![hosted_family::seat(77, 0, 0, 0, 0, &[4]), hosted_family::control(CLOSED, 13)],
        data,
        "what the world wrote last, then why it closed, before the channel's CLOSED"
    );
}

#[test]
fn a_hosted_family_channel_closed_by_its_logout_is_told_the_logout_code() {
    let f = fixture();
    let c = f.opened(0xFF);
    c.closes_with(Arc::new(std::sync::atomic::AtomicI32::new(1)));
    Connection::close(c.as_ref());
    let mut out = Vec::new();
    while !out.iter().any(|f: &wire::Frame| !f.data() && f.kind() == wire::CLOSED) {
        out.extend(frames(&f.pipe.next_write()));
    }
    let data: Vec<_> = out.iter().filter(|f| f.data()).map(|f| f.payload.clone()).collect();
    assert_eq!(vec![hosted_family::control(CLOSED, 1)], data);
}

#[test]
fn the_launcher_link_takes_no_trusted_extension() {
    use fastrsc_engine_link as el;
    for kind in [
        0,
        3,
        el::SNAPSHOT,
        el::CHECK_VIEWS,
        el::DETACH,
        el::MEMORY,
        el::STATUS,
        el::CPU,
        el::VARS,
        el::HEARD,
        el::NOTES,
        255,
    ] {
        let f = fixture();
        f.opened(0xFF);
        f.pipe.send(data(0, &hosted_family::message(kind, &[0])));
        assert_eq!(wire::PROTOCOL_ERROR, f.error(), "a message of type {kind}");
    }

    let f = fixture();
    f.pipe.send(open(0, hosted_family::VERSION as u64, &[0, 0xFF, 1, 2, 3, 4]));
    assert_eq!(wire::PROTOCOL_ERROR, f.error(), "an OPEN with a trusted seat's fields");
    assert!(f.world.channel("alice").is_none(), "nothing opened");

    let f = fixture();
    f.opened(0xFF);
    f.pipe.send(data(0, &hosted_family::message(INTEREST, &[0])));
    assert_eq!(wire::PROTOCOL_ERROR, f.error(), "an INTEREST of one byte");
}

#[test]
fn the_launcher_link_grants_no_extension_and_takes_none_of_its_frames() {
    use fastrsc_engine_link::{self as el, wire as hw};
    let f = fixture_asking(hw::EXTENSION);
    let mut w = In::new(&f.welcome);
    w.uv().unwrap();
    assert_eq!(0, w.uv().unwrap() & hw::EXTENSION, "a HELLO that asks for the extension is not granted it");

    for kind in hw::TICK..=hw::MEMORY_ANSWER {
        let f = fixture();
        f.opened(0xFF);
        f.pipe.send(control(kind, Out::with_capacity(8).uv(1).uv(1).u8(0)));
        assert_eq!(wire::PROTOCOL_ERROR, f.error(), "the extension's frame {kind} of the link's own");
    }

    // A COMMANDS batch letting the seat go, as the engine writes it on the internal socket: taken there, refused here.
    let mut engine = hw::EngineEnd::new();
    let mut b = Vec::new();
    engine.write(el::HELLO, &el::PROTOCOL.to_be_bytes(), &mut b).expect("a HELLO");
    let mut internal = hw::ServerEnd::new(hw::Trusted::grant());
    let mut taken = Vec::new();
    internal.feed(&b, &mut |kind, body| taken.push((kind, body))).expect("the HELLO taken");
    let mut detach = Vec::new();
    let mut entries = el::Out::default();
    entries.u16(1).u32(1).u32(1).u8(el::DETACH).u32(0).u16(0);
    engine.write(el::COMMANDS, &entries.0, &mut detach).expect("a COMMANDS");
    internal.feed(&detach, &mut |kind, body| taken.push((kind, body))).expect("the COMMANDS taken");
    assert_eq!(vec![el::HELLO, el::COMMANDS], taken.iter().map(|t| t.0).collect::<Vec<_>>(), "on the internal socket");

    let f = fixture();
    f.opened(0xFF);
    f.pipe.send(detach);
    assert_eq!(wire::PROTOCOL_ERROR, f.error(), "on the launcher link");
}
