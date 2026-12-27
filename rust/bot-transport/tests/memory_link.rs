//! A launcher link in memory (docs/bot-transport.md §6.5): each whole frame the host feeds is handled before the feed
//! returns, and what the server writes is there to read at once, frame by frame, with no batches and no compression.
//! A deliberate deviation (design §2, D-hosted-family).

mod common;

use common::*;
use fastrsc_bot_transport::wire::{self, In, Out};
use fastrsc_bot_transport::{BotTransport, MemoryLink, Opener, Seats, World};
use fastrsc_engine_link::hosted_family::{self, COMMAND};
use fastrsc_engine_link::{IN_WORLD, WALKING};
use fastrsc_net::event::{Connection, NetEvent};
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::Duration;

const WAIT: Duration = Duration::from_secs(10);

struct Fixture {
    transport: Arc<BotTransport>,
    world: Arc<World>,
    events: Arc<Queue<NetEvent>>,
    link: Arc<MemoryLink>,
}

impl Drop for Fixture {
    fn drop(&mut self) {
        self.transport.close();
    }
}

/// A world's game with its one player at `at`.
struct Game {
    at: [i32; 4],
}

impl Seats for Game {
    fn self_of(&mut self, _ordinal: u32, out: &mut [i32; 4]) -> bool {
        *out = self.at;
        true
    }

    fn interests(&mut self, _ordinal: u32, _interests: i32) {}
}

fn fixture() -> Fixture {
    let transport = BotTransport::new(settings(64, true), "test");
    let events = Arc::new(Queue::default());
    let sink = events.clone();
    let ordinals = AtomicU32::new(3);
    let world = transport.attach(
        TestHooks::new(1, &[7, 7], |_| {}),
        Arc::new(move |e| sink.add(e)),
        Box::new(move || ordinals.fetch_add(1, Ordering::SeqCst)),
    );
    let link = transport.memory_link(2);
    Fixture { transport, world, events, link }
}

fn open(channel: u64, name: &str) -> Vec<u8> {
    control(
        wire::OPEN,
        Out::with_capacity(64).uv(channel).uv(1).uv(hosted_family::VERSION as u64).str(name).i64(0).bytes(&[0, 0xFF]),
    )
}

/// The frames the link has written since the last read.
fn read(link: &MemoryLink) -> Vec<wire::Frame> {
    frames(&link.read().expect("the link up"))
}

/// The ERROR that ended the link, its code; nothing after it.
fn error(link: &MemoryLink) -> u64 {
    let f = read(link);
    assert_eq!(vec![Some(wire::ERROR)], kinds(&f), "the ERROR alone");
    assert!(link.closing());
    assert_eq!(None, link.read(), "nothing more to read");
    In::new(&f[0].payload).uv().unwrap()
}

impl Fixture {
    /// The link's preamble and HELLO fed, signed in by a session, and its WELCOME read.
    fn welcomed(&self) -> Vec<u8> {
        self.link.feed(&hello("test/1", SESSION, 0, 0));
        let welcome = self.link.read().expect("the WELCOME");
        assert_eq!(vec![Some(wire::WELCOME)], kinds(&frames(&welcome)));
        welcome
    }
}

#[test]
fn hello_with_a_session_unknown_ends_the_link_with_error_11() {
    let f = fixture();
    f.link.feed(&hello("test/1", "not a token", 0, 0));
    assert_eq!(wire::SESSION_REJECTED, error(&f.link));
    f.link.feed(&control(wire::PING, Out::with_capacity(8).uv(1)));
    assert_eq!(None, f.link.read(), "an ended link takes nothing more");
}

#[test]
fn a_link_that_is_not_the_protocols_ends_with_its_error() {
    let f = fixture();
    f.link.feed(b"HTTP/1.1");
    assert_eq!(wire::BAD_PREAMBLE, error(&f.link));
    let f = fixture();
    f.link.feed(&wire::PREAMBLE[..3]);
    assert_eq!(Some(Vec::new()), f.link.read(), "a preamble not all there waits");
    let f = fixture();
    let mut b = hello("test/1", SESSION, 0, 0);
    b.truncate(5);
    f.link.feed(&b);
    f.link.feed(&control(wire::PING, Out::with_capacity(8).uv(1)));
    assert_eq!(wire::PROTOCOL_ERROR, error(&f.link), "HELLO first");
}

#[test]
fn each_whole_frame_is_answered_before_the_feed_returns_in_the_order_written() {
    let f = fixture();
    let hello = hello("test/1", SESSION, 0, 0);
    let (head, tail) = hello.split_at(hello.len() - 3);
    f.link.feed(head);
    assert_eq!(Some(Vec::new()), f.link.read(), "a HELLO not all there waits");
    f.link.feed(tail);
    let welcomed = f.link.read().expect("the WELCOME");
    let mut all = welcomed.len();
    let welcome = frames(&welcomed);
    assert_eq!(vec![Some(wire::WELCOME)], kinds(&welcome));
    let mut p = In::new(&welcome[0].payload);
    assert_eq!((u64::from(wire::PROTOCOL), 0), (p.uv().unwrap(), p.uv().unwrap()), "plain, whatever the settings");

    let mut both = control(wire::PING, Out::with_capacity(8).uv(5));
    both.extend(control(wire::BATCH, Out::with_capacity(8).uv(9).uv(wire::ACK_WANTED)));
    both.extend(control(wire::BATCH, Out::with_capacity(8).uv(10)));
    let pong = control(wire::PING, Out::with_capacity(8).uv(6));
    both.extend(&pong[..2]);
    f.link.feed(&both);
    let mut want = control(wire::PONG, Out::with_capacity(8).uv(5));
    want.extend(control(wire::ACK, Out::with_capacity(8).uv(9)));
    all += want.len();
    assert_eq!(Some(want), f.link.read(), "a PONG and an ACK, each frame as made, with no BATCH of the server's");
    f.link.feed(&pong[2..]);
    let answered = control(wire::PONG, Out::with_capacity(8).uv(6));
    all += answered.len();
    assert_eq!(Some(answered), f.link.read());
    assert_eq!(all as u64, f.link.bytes_written(), "every byte written counted");

    f.link.feed(&data(4, &[1]));
    assert_eq!(wire::PROTOCOL_ERROR, error(&f.link), "DATA on a channel not open");
}

#[test]
fn a_hosted_family_channel_is_opened_after_its_worlds_answer_and_plays_its_seat() {
    let f = fixture();
    f.welcomed();
    f.link.feed(&open(0, "alice"));
    let Some(NetEvent::Accepted(c)) = f.events.poll_within(WAIT) else { panic!("the channel accepted") };
    assert_eq!(3, c.ordinal(), "the world's next accept ordinal");
    let Some(NetEvent::Read(_, login)) = f.events.poll_within(WAIT) else { panic!("its login read") };
    assert_eq!(&BotTransport::login_frame(10009, "alice", SESSION, 0, &[])[3..], &login.payload[..]);
    assert_eq!(Some(Vec::new()), f.link.read(), "no OPENED before the world answers");

    let channel = f.world.channel("alice").expect("the channel");
    channel.write(vec![0x40]);
    channel.joined(true);
    let opened = read(&f.link);
    assert_eq!(vec![Some(wire::OPENED), None], kinds(&opened), "OPENED, then the channel's RULES");
    let mut p = In::new(&opened[0].payload);
    assert_eq!((0, wire::OK), (p.uv().unwrap(), p.u8().unwrap()));
    assert_eq!((0, hosted_family::rules(300_000)), (opened[1].channel(), opened[1].payload.clone()));

    let mut game = Game { at: [5, 120, 648, i32::from(WALKING)] };
    f.world.at_tick(9);
    f.world.tick_started();
    channel.write(vec![1, 2]);
    f.world.flush_point_with(&mut game);
    let seat = read(&f.link);
    assert_eq!(
        vec![(0, hosted_family::seat(9, IN_WORLD | WALKING, 5, 120, 648, &[1, 2]))],
        seat.iter().map(|f| (f.channel(), f.payload.clone())).collect::<Vec<_>>(),
        "the tick's SEAT, as DATA of the channel, there at once"
    );

    f.link.feed(&data(0, &hosted_family::message(COMMAND, &[9, 1, 2])));
    let Some(NetEvent::Read(_, command)) = f.events.poll_within(WAIT) else { panic!("its command read") };
    assert_eq!((9, vec![1, 2]), (command.opcode, command.payload));

    f.link.feed(&control(wire::CLOSE, Out::with_capacity(8).uv(0)));
    let closed = read(&f.link);
    assert_eq!(vec![Some(wire::CLOSED)], kinds(&closed));
    let mut p = In::new(&closed[0].payload);
    assert_eq!((0, wire::ANSWER), (p.uv().unwrap(), p.u8().unwrap()));
    assert_eq!(0, f.link.channels(), "the channel let go");
}

#[test]
fn a_link_lost_detaches_its_channels_and_reads_to_its_end() {
    let f = fixture();
    f.welcomed();
    f.link.feed(&open(0, "alice"));
    let Some(NetEvent::Accepted(_)) = f.events.poll_within(WAIT) else { panic!("the channel accepted") };
    let channel = f.world.channel("alice").expect("the channel");
    channel.write(vec![0x40]);
    channel.joined(true);
    f.link.lost();
    assert_eq!(2, read(&f.link).len(), "what was written before it was lost: OPENED and RULES");
    assert_eq!(None, f.link.read(), "then its end");
    assert_eq!(fastrsc_bot_transport::State::Detached, channel.state(), "its player in the world until it leaves");
    assert!(!f.link.closing(), "lost by its client, not ended by the server");
}
